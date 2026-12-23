package tdfiglet_test

import (
	"bytes"
	"compress/gzip"
	"encoding/binary"
	"encoding/json"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"testing"

	"github.com/kellegous/tdfiglet"
)

const (
	testFont    = "fonts/brndamgx.tdf"
	cFigletBin  = "c-impl/tdfiglet"
	compareText = "hello world"
)

// normalizeCOutput trims the leading blank line the C binary prints before
// rendered text, and any trailing newlines after the last row.
func normalizeCOutput(s string) string {
	s = strings.TrimPrefix(s, "\n")
	return strings.TrimRight(s, "\n")
}

func TestLoadFont(t *testing.T) {
	f, err := tdfiglet.LoadFontFile(testFont)
	if err != nil {
		t.Fatal(err)
	}
	if f.Name == "" {
		t.Fatal("expected font name")
	}
	if f.Height == 0 {
		t.Fatal("expected non-zero height")
	}
}

func TestCompareCImplementation(t *testing.T) {
	if _, err := os.Stat(cFigletBin); err != nil {
		t.Skipf("%s not present, skipping C comparison", cFigletBin)
	}

	entries, err := os.ReadDir("fonts")
	if err != nil {
		t.Fatal(err)
	}

	opts := tdfiglet.RenderOptions{
		Color:      tdfiglet.ColorANSI,
		Encoding:   tdfiglet.EncodingUnicode,
		Background: tdfiglet.BackgroundFromFont(),
	}

	for _, e := range entries {
		if filepath.Ext(e.Name()) != ".tdf" {
			continue
		}
		font := filepath.Join("fonts", e.Name())
		t.Run(e.Name(), func(t *testing.T) {
			cOut, err := exec.Command(cFigletBin, "-f", font, compareText).Output()
			if err != nil {
				t.Fatalf("c tdfiglet: %v", err)
			}

			f, err := tdfiglet.LoadFontFile(font)
			if err != nil {
				t.Fatal(err)
			}

			got := normalizeCOutput(f.RenderWith(compareText, opts))
			want := normalizeCOutput(string(cOut))
			if got != want {
				t.Fatal("render output differs from C implementation")
			}
		})
	}
}

func TestRenderGolden(t *testing.T) {
	fixtures, err := filepath.Glob("testdata/golden/*.json")
	if err != nil {
		t.Fatal(err)
	}
	if len(fixtures) == 0 {
		t.Fatal("no golden fixtures found")
	}

	opts := tdfiglet.RenderOptions{
		Color:      tdfiglet.ColorANSI,
		Encoding:   tdfiglet.EncodingUnicode,
		Background: tdfiglet.BackgroundFromFont(),
	}

	for _, path := range fixtures {
		t.Run(filepath.Base(path), func(t *testing.T) {
			data, err := os.ReadFile(path)
			if err != nil {
				t.Fatal(err)
			}
			var fixture struct {
				Font     string `json:"font"`
				Input    string `json:"input"`
				Expected []byte `json:"expected"`
			}
			if err := json.Unmarshal(data, &fixture); err != nil {
				t.Fatalf("decode fixture: %v", err)
			}

			zr, err := gzip.NewReader(bytes.NewReader(fixture.Expected))
			if err != nil {
				t.Fatalf("open expected output: %v", err)
			}
			defer func() {
				if err := zr.Close(); err != nil {
					t.Errorf("close expected output: %v", err)
				}
			}()
			want, err := io.ReadAll(zr)
			if err != nil {
				t.Fatalf("decompress expected output: %v", err)
			}

			font, err := tdfiglet.LoadFontFile(filepath.Join("fonts", fixture.Font))
			if err != nil {
				t.Fatal(err)
			}
			got := normalizeCOutput(font.RenderWith(fixture.Input, opts))
			if got != string(want) {
				t.Fatalf("render output differs from golden fixture for %s (got %d bytes, want %d)", fixture.Font, len(got), len(want))
			}
		})
	}
}

func TestRenderMIRC(t *testing.T) {
	f, err := tdfiglet.LoadFontFile(testFont)
	if err != nil {
		t.Fatal(err)
	}
	out := f.RenderWith("hi", tdfiglet.RenderOptions{Color: tdfiglet.ColorMIRC})
	if !strings.Contains(out, "\x03") {
		t.Fatal("expected mIRC color codes")
	}
}

func TestRenderBackground(t *testing.T) {
	f, err := tdfiglet.LoadFontFile("fonts/vibrntsx.tdf")
	if err != nil {
		t.Fatal(err)
	}
	defaultOutput := f.Render("twenty")
	if !strings.Contains(defaultOutput, ";49m") || !strings.Contains(defaultOutput, ";44m") {
		t.Fatal("expected default and font-defined blue backgrounds")
	}
	for _, tc := range []struct {
		mode   tdfiglet.Background
		escape string
	}{
		{tdfiglet.BackgroundFromTerminal(), ";49m"},
		{tdfiglet.BackgroundFromFont(), ";40m"},
		{tdfiglet.BackgroundColor(tdfiglet.ColorBlack), ";48;5;0m"},
		{tdfiglet.BackgroundColor(tdfiglet.ColorBlue), ";48;5;4m"},
		{tdfiglet.BackgroundColor(tdfiglet.ColorBrightCyan), ";48;5;14m"},
		{tdfiglet.BackgroundColor(tdfiglet.Color(123)), ";48;5;123m"},
	} {
		opts := tdfiglet.RenderOptions{Background: tc.mode}
		if got, want := f.RenderWith("twenty", opts), strings.ReplaceAll(defaultOutput, ";49m", tc.escape); got != want {
			t.Errorf("unexpected ANSI rendering for background mode %v", tc.mode)
		}
		opts.Color = tdfiglet.ColorMIRC
		if f.RenderWith("twenty", opts) != f.RenderWith("twenty", tdfiglet.RenderOptions{Color: tdfiglet.ColorMIRC}) {
			t.Errorf("background mode %v changed mIRC rendering", tc.mode)
		}
	}
}

// fontBlock builds one block with a glyph shared by A and B.
func fontBlock(name string, kind byte, glyph []byte) []byte {
	hdr := make([]byte, 213)
	copy(hdr, "\x55\xaa\x00\xff")
	hdr[4] = byte(len(name))
	copy(hdr[5:], name)
	hdr[21], hdr[22] = kind, 1
	binary.LittleEndian.PutUint16(hdr[23:], uint16(len(glyph)))
	for i := 25; i < len(hdr); i++ {
		hdr[i] = 0xff
	}
	for _, c := range []byte{'A', 'B'} {
		binary.LittleEndian.PutUint16(hdr[25+2*int(c-'!'):], 0)
	}
	return append(hdr, glyph...)
}

func TestTheDrawFontBlocks(t *testing.T) {
	// No terminator in the first block: it must stop before the next header.
	raw := append([]byte("\x13TheDraw FONTS file\x1a"), fontBlock("Outline", 0, []byte{4, 1, 'E', 'A', 'F', 'O', '&', '\r', 'I', 'B', 'J', 'O'})...)
	raw = append(raw, fontBlock("Block", 1, []byte{3, 1, 0xdb, 0xf7, 0xff, '&', '\r', 'X', 'Y', 'Z', 0})...)
	raw = append(raw, fontBlock("Color", 2, []byte{3, 1, '&', 0x82, 'X', 0x0f, 0xdb, 0x91, 0})...)
	fonts, err := tdfiglet.LoadFonts(bytes.NewReader(raw))
	if err != nil {
		t.Fatal(err)
	}
	if len(fonts) != 3 {
		t.Fatalf("got %d fonts", len(fonts))
	}
	if fonts[0].Type != tdfiglet.FontTypeOutline || fonts[1].Type != tdfiglet.FontTypeBlock || fonts[2].Type != tdfiglet.FontTypeColor {
		t.Fatal("incorrect font types")
	}
	if fonts[0].Height != 2 || fonts[1].Height != 2 {
		t.Fatal("descender height lost")
	}
	if got := fonts[0].Render("A"); !strings.Contains(got, "╒═╗ ") || !strings.Contains(got, "╚─╛ ") {
		t.Fatalf("default outline: %q", got)
	}
	if got := fonts[1].Render("A"); !strings.Contains(got, "█  ") || !strings.Contains(got, "XYZ") {
		t.Fatalf("block: %q", got)
	}
	if fonts[0].Render("A") != fonts[0].Render("B") {
		t.Fatal("aliased glyph differs")
	}
	path := filepath.Join(t.TempDir(), "bundle.tdf")
	if err := os.WriteFile(path, raw, 0600); err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct {
		index     int
		selection string
		args      []string
		options   tdfiglet.RenderOptions
		contains  string
	}{
		{0, "Outline", nil, tdfiglet.RenderOptions{}, "╒═╗ "},
		{0, "0", []string{"-o", "0"}, tdfiglet.RenderOptions{OutlineStyle: new(int)}, "┌─┐ "},
		{0, "0", []string{"-o", "15"}, tdfiglet.RenderOptions{OutlineStyle: intPointer(15)}, "╔═╗ "},
		{1, "1", []string{"-F", "123"}, tdfiglet.RenderOptions{Foreground: colorPointer(123)}, "\x1b[38;5;123;40m"},
		{2, "2", nil, tdfiglet.RenderOptions{}, "\x1b[32;40m&"},
		{2, "2", []string{"-b", "b"}, tdfiglet.RenderOptions{Blink: tdfiglet.BlinkANSI}, "\x1b[5;32;40m&\x1b[25m\x1b[97;40mX"},
		{2, "2", []string{"-b", "c"}, tdfiglet.RenderOptions{Blink: tdfiglet.BlinkIceColor}, "\x1b[32;100m&"},
	} {
		tc.options.Background = tdfiglet.BackgroundFromFont()
		got := fonts[tc.index].RenderWith("A", tc.options)
		if !strings.Contains(got, tc.contains) {
			t.Errorf("expected %q in %q", tc.contains, got)
		}
		if _, err := os.Stat(cFigletBin); err == nil {
			args := append([]string{"-f", path, "-n", tc.selection}, tc.args...)
			out, err := exec.Command(cFigletBin, append(args, "A")...).CombinedOutput()
			if err != nil || normalizeCOutput(string(out)) != normalizeCOutput(got) {
				t.Errorf("C parity: %v: %q vs %q", err, out, got)
			}
		}
	}
}

func intPointer(v int) *int                         { return &v }
func colorPointer(v tdfiglet.Color) *tdfiglet.Color { return &v }

func TestTheDrawDescenders(t *testing.T) {
	for _, tc := range []struct {
		font, glyph string
		height      int
	}{
		{"fraktur", "g", 15}, {"fraktur", "i", 12}, {"fraktur", "k", 12}, {"fraktur", "x", 11},
		{"smat", "Q", 6}, {"metal", ",", 7},
	} {
		f, err := tdfiglet.LoadFontFile(filepath.Join("fonts", tc.font+".tdf"))
		if err != nil {
			t.Fatal(err)
		}
		out := f.Render(tc.glyph)
		if strings.Count(out, "\n") != tc.height || strings.Contains(out, "&") {
			t.Errorf("%s %q: %q", tc.font, tc.glyph, out)
		}
	}
}

func TestAmpersandKeycaps(t *testing.T) {
	for _, name := range []string{"kevin1", "keys"} {
		font, err := tdfiglet.LoadFontFile(filepath.Join("fonts", name+".tdf"))
		if err != nil {
			t.Fatal(err)
		}
		for _, suffix := range []string{"", "\nA"} {
			want := strings.ReplaceAll(font.Render("%"+suffix), "%", "&")
			if got := font.Render("&" + suffix); got != want {
				t.Errorf("%s: ampersand keycap differs from percent keycap: %q", name, got)
			}
		}
	}
}

func TestTheDrawDescenderCarriageReturn(t *testing.T) {
	// TheDraw advances one row for A, leaving ABC on the following row.
	// B's transparent space preserves A, its solid space erases B, and X
	// replaces C.
	first := []byte{3, 1, 'T', 'O', 'P', '\r', 'A', 'B', 'C', '&', 0}
	second := []byte{3, 1, ' ', 0xff, 'X', 0}
	block := fontBlock("Overlap", 1, append(first, second...))
	binary.LittleEndian.PutUint16(block[25+2*int('B'-'!'):], uint16(len(first)))
	raw := append([]byte("\x13TheDraw FONTS file\x1a"), block...)
	font, err := tdfiglet.LoadFont(bytes.NewReader(raw))
	if err != nil {
		t.Fatal(err)
	}
	strip := regexp.MustCompile("\x1b\\[[0-9;]*m")
	options := tdfiglet.RenderOptions{Background: tdfiglet.BackgroundFromFont()}
	for _, input := range []string{"A\nB", "A\r\nB", "A\rB"} {
		got := font.RenderWith(input, options)
		if plain := strip.ReplaceAllString(got, ""); plain != "TOP \nA X \n" {
			t.Fatalf("unexpected carriage return output: %q", plain)
		}
		if _, err := os.Stat(cFigletBin); err == nil {
			path := filepath.Join(t.TempDir(), "overlap.tdf")
			if err := os.WriteFile(path, raw, 0600); err != nil {
				t.Fatal(err)
			}
			out, err := exec.Command(cFigletBin, "-f", path, input).CombinedOutput()
			if err != nil || normalizeCOutput(got) != normalizeCOutput(string(out)) {
				t.Fatalf("C parity: %v: %q vs %q", err, out, got)
			}
		}
	}
	fraktur, err := tdfiglet.LoadFontFile("fonts/fraktur.tdf")
	if err != nil {
		t.Fatal(err)
	}
	rows := strings.Split(strip.ReplaceAllString(fraktur.Render("tag"), ""), "\n")
	if len(rows) != 16 || !strings.Contains(rows[3], "uL") || !strings.Contains(rows[14], "^\"===*\"") {
		t.Fatalf("incorrect Fraktur alignment: %q", rows)
	}
}

func TestLoadAllFontBlocks(t *testing.T) {
	paths, err := filepath.Glob("fonts/*.tdf")
	if err != nil {
		t.Fatal(err)
	}
	count := 0
	for _, path := range paths {
		fonts, err := tdfiglet.LoadFontsFile(path)
		if err != nil {
			t.Fatalf("%s: %v", path, err)
		}
		count += len(fonts)
		switch filepath.Base(path) {
		case "brndamgx.tdf":
			if len(fonts) != 7 || fonts[6].Name != "BrainDmgRed" {
				t.Fatal("incorrect BrainDmg bundle")
			}
		case "nuklearx.tdf":
			if len(fonts) != 15 {
				t.Fatal("incorrect Nuclear bundle")
			}
		case "ticcol.tdf":
			if len(fonts) != 1 {
				t.Fatal("incorrect single font")
			}
		}
	}
	t.Logf("loaded %d font blocks", count)
}

func TestTheDrawColorAttributes(t *testing.T) {
	f, err := tdfiglet.LoadFontFile("fonts/dolcex.tdf")
	if err != nil {
		t.Fatal(err)
	}
	if strings.Count(f.Render("OUVWouvw"), "&") != 8 {
		t.Fatal("literal ampersand lost")
	}
	for _, tc := range []struct{ font, glyph, blink, ice string }{
		{"freak-2", "@", "\x1b[5;32;49m", ";100m"},
		{"kevin2", "!", "\x1b[5;94;49m", ";100m"},
	} {
		f, err := tdfiglet.LoadFontFile(filepath.Join("fonts", tc.font+".tdf"))
		if err != nil {
			t.Fatal(err)
		}
		if out := f.Render(tc.glyph); strings.Contains(out, "\x1b[5;") || strings.Contains(out, tc.ice) {
			t.Fatal("default output changed")
		}
		if out := f.RenderWith(tc.glyph, tdfiglet.RenderOptions{Blink: tdfiglet.BlinkANSI}); !strings.Contains(out, tc.blink) {
			t.Errorf("missing blink: %q", out)
		}
		if out := f.RenderWith(tc.glyph, tdfiglet.RenderOptions{Blink: tdfiglet.BlinkIceColor}); !strings.Contains(out, tc.ice) {
			t.Errorf("missing bright background: %q", out)
		}
	}
}

// TDRAW_FONTS can point to the original TheDraw 4.63 TDFONTS.TDF locally.
func TestOriginalTheDrawBundle(t *testing.T) {
	path := os.Getenv("TDRAW_FONTS")
	if path == "" {
		t.Skip("set TDRAW_FONTS to the original TDFONTS.TDF")
	}
	fonts, err := tdfiglet.LoadFontsFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if len(fonts) != 11 {
		t.Fatalf("got %d original fonts", len(fonts))
	}
	var types [3]int
	for index, font := range fonts {
		types[font.Type]++
		styles := 1
		if font.Type == tdfiglet.FontTypeOutline {
			styles = 19
		}
		for style := 0; style < styles; style++ {
			options := tdfiglet.RenderOptions{Background: tdfiglet.BackgroundFromFont(), OutlineStyle: &style, Justify: tdfiglet.JustifyRight, Width: 200}
			input := "TheDraw 4.63! Qg,;"
			got := font.RenderWith(input, options)
			if got == "" {
				t.Fatalf("empty output from %s", font.Name)
			}
			if _, err := os.Stat(cFigletBin); err == nil {
				out, err := exec.Command(cFigletBin, "-f", path, "-n", strconv.Itoa(index), "-o", strconv.Itoa(style), "-j", "r", "-w", "200", input).CombinedOutput()
				if err != nil || normalizeCOutput(string(out)) != normalizeCOutput(got) {
					t.Fatalf("original %s style %d C parity: %v", font.Name, style, err)
				}
			}
		}
	}
	if types != [3]int{2, 8, 1} {
		t.Fatalf("unexpected types %v", types)
	}
}
