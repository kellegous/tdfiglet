package tdfiglet

import (
	"encoding/binary"
	"io"
	"os"

	"github.com/kellegous/poop"
	"golang.org/x/text/encoding/charmap"
)

const (
	NumChars        = 94
	fontMarker      = "\x55\xaa\x00\xff"
	blockHeaderSize = 213
)

var (
	fontMagic    = []byte("\x13TheDraw FONTS file\x1a")
	asciiCharSet = []byte("!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~")
)

type FontType uint8

const (
	FontTypeOutline FontType = iota
	FontTypeBlock
	FontTypeColor
)

// Font is a loaded TheDraw (.tdf) font.
type Font struct {
	Name    string
	Type    FontType
	Spacing uint8
	Height  uint8
	glyphs  [NumChars]*Glyph
}

// Glyph is one character's bitmap from a font file.
type Glyph struct {
	Width          uint8
	Height         uint8
	Cells          []Cell
	baselineHeight uint8
	opaque         []bool
}

// Cell is one character position in a glyph row.
type Cell struct {
	Ch    byte
	Color uint8
}

// LoadFontFile reads a TheDraw FONTS (.tdf) file.
func LoadFontFile(path string) (*Font, error) {
	raw, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	return parseFont(raw)
}

// LoadFont reads a TheDraw FONTS (.tdf) file from a reader.
func LoadFont(r io.Reader) (*Font, error) {
	raw, err := io.ReadAll(r)
	if err != nil {
		return nil, err
	}
	return parseFont(raw)
}

// LoadFontsFile reads every font block in a TheDraw file.
func LoadFontsFile(path string) ([]*Font, error) {
	raw, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	return parseFonts(raw, false)
}

// LoadFonts reads every font block from a reader.
func LoadFonts(r io.Reader) ([]*Font, error) {
	raw, err := io.ReadAll(r)
	if err != nil {
		return nil, err
	}
	return parseFonts(raw, false)
}

func parseFont(raw []byte) (*Font, error) {
	fonts, err := parseFonts(raw, true)
	if err != nil {
		return nil, err
	}
	return fonts[0], nil
}

func parseFonts(raw []byte, firstOnly bool) ([]*Font, error) {
	if len(raw) < 20+blockHeaderSize {
		return nil, poop.New("tdfiglet: font file too small")
	}
	if !bytesHasPrefix(raw, fontMagic) {
		return nil, poop.New("tdfiglet: invalid font magic")
	}
	var fonts []*Font
	for pos := 20; pos+blockHeaderSize <= len(raw); {
		hdr := raw[pos : pos+blockHeaderSize]
		size := int(binary.LittleEndian.Uint16(hdr[23:25]))
		if pos != 20 && (!bytesHasPrefix(hdr, []byte(fontMarker)) || size == 0) {
			break
		}
		end := min(len(raw), pos+blockHeaderSize+size)
		if pos == 20 && size == 0 {
			end = len(raw)
		}
		f, err := parseBlock(hdr, raw[pos+blockHeaderSize:end])
		if err != nil {
			return nil, err
		}
		fonts = append(fonts, f)
		if firstOnly {
			break
		}
		pos = end
	}
	return fonts, nil
}

func parseBlock(hdr, data []byte) (*Font, error) {
	kind := FontType(hdr[21])
	if kind > FontTypeColor {
		return nil, poop.Newf("tdfiglet: unsupported font type %d", kind)
	}
	nameLen := int(hdr[4])
	if nameLen > 16 {
		return nil, poop.New("tdfiglet: invalid font name length")
	}
	name, _ := charmap.CodePage437.NewDecoder().Bytes(hdr[5 : 5+nameLen])
	f := &Font{Name: string(name), Spacing: hdr[22], Type: kind}
	var offsets [NumChars]uint16
	for i := range offsets {
		offsets[i] = binary.LittleEndian.Uint16(hdr[25+i*2:])
	}
	for i, offset := range offsets {
		if offset == 0xffff {
			continue
		}
		start := int(offset)
		if start+2 > len(data) {
			return nil, poop.Newf("tdfiglet: glyph %q out of range", asciiCharSet[i])
		}
		end := len(data)
		for _, next := range offsets {
			if next != 0xffff && next > offset && int(next) < end {
				end = int(next)
			}
		}
		g, err := readGlyph(data[start:end], kind)
		if err != nil {
			return nil, poop.ChainWithf(err, "glyph %q", asciiCharSet[i])
		}
		f.glyphs[i] = g
		f.Height = max(f.Height, g.Height)
	}
	for _, g := range f.glyphs {
		if g != nil {
			g.Cells = padCells(g.Cells, int(g.Width)*int(f.Height))
		}
	}
	return f, nil
}

func padCells(cells []Cell, size int) []Cell {
	for len(cells) < size {
		cells = append(cells, Cell{Ch: ' '})
	}
	return cells
}

func readGlyph(data []byte, kind FontType) (*Glyph, error) {
	if len(data) < 2 {
		return nil, poop.New("truncated glyph header")
	}
	width, height := int(data[0]), int(data[1])
	var cells []Cell
	var opaque []bool
	row, col := 0, 0
	p := data[2:]
	for len(p) > 0 && p[0] != 0 {
		ch := p[0]
		p = p[1:]
		if ch == '\r' {
			row++
			col = 0
			continue
		}
		if ch == '&' && len(p) > 0 && (p[0] == '\r' || p[0] == 0) {
			continue
		}
		var color uint8
		if kind == FontTypeColor {
			if len(p) == 0 {
				return nil, poop.New("missing glyph color byte")
			}
			color, p = p[0], p[1:]
		}
		isOpaque := ch > ' '
		if ch < 0x20 || ch == 0xf7 || (kind != FontTypeColor && ch == 0xff) {
			ch = ' '
		}
		height = max(height, row+1)
		if height > 255 {
			return nil, poop.New("glyph height exceeds 255 rows")
		}
		if col < width {
			cells = padCells(cells, width*(row+1))
			cells[row*width+col] = Cell{Ch: ch, Color: color}
			opaque = append(opaque, make([]bool, len(cells)-len(opaque))...)
			opaque[row*width+col] = isOpaque
		}
		col++
	}
	return &Glyph{Width: uint8(width), Height: uint8(height), Cells: padCells(cells, width*height), baselineHeight: data[1], opaque: opaque}, nil
}

func (f *Font) glyphAt(c byte) *Glyph {
	for i := range NumChars {
		if asciiCharSet[i] == c {
			return f.glyphs[i]
		}
	}
	return nil
}

func bytesHasPrefix(b, prefix []byte) bool {
	return len(b) >= len(prefix) && string(b[:len(prefix)]) == string(prefix)
}
