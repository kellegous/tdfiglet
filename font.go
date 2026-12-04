package tdfiglet

import (
	"encoding/binary"
	"io"
	"os"

	"github.com/kellegous/poop"
)

const (
	NumChars    = 94
	colorFont   = 2
	dataOffset  = 233
	charListOff = 45
)

var (
	fontMagic    = []byte("\x13TheDraw FONTS file\x1a")
	asciiCharSet = []byte("!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~")
)

// Font is a loaded TheDraw color (.tdf) font.
type Font struct {
	Name    string
	Spacing uint8
	Height  uint8
	glyphs  [NumChars]*Glyph
}

// Glyph is one character's bitmap from a font file.
type Glyph struct {
	Width  uint8
	Height uint8
	Cells  []Cell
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

func parseFont(raw []byte) (*Font, error) {
	if len(raw) < dataOffset {
		return nil, poop.New("tdfiglet: font file too small")
	}
	if !bytesHasPrefix(raw, fontMagic) {
		return nil, poop.New("tdfiglet: invalid font magic")
	}

	if raw[41] != colorFont {
		return nil, poop.Newf("tdfiglet: unsupported font type %d", raw[41])
	}

	nameLen := int(raw[24])
	if 25+nameLen > len(raw) {
		return nil, poop.New("tdfiglet: invalid font name length")
	}

	charOffsets := make([]uint16, NumChars)
	for i := 0; i < NumChars; i++ {
		charOffsets[i] = binary.LittleEndian.Uint16(raw[charListOff+i*2:])
	}

	data := raw[dataOffset:]
	f := &Font{
		Name:    string(raw[25 : 25+nameLen]),
		Spacing: raw[42],
	}

	for i := 0; i < NumChars; i++ {
		if charOffsets[i] == 0xffff {
			continue
		}
		off := int(charOffsets[i])
		if off+2 > len(data) {
			return nil, poop.Newf("tdfiglet: glyph %q out of range", asciiCharSet[i])
		}
		if int(data[off+1]) > int(f.Height) {
			f.Height = data[off+1]
		}
	}

	for i := 0; i < NumChars; i++ {
		if charOffsets[i] == 0xffff {
			continue
		}
		start := int(charOffsets[i])
		end := len(data)
		for _, offset := range charOffsets {
			if offset != 0xffff && int(offset) > start && int(offset) < end {
				end = int(offset)
			}
		}
		g, err := readGlyph(data[start:end], f.Height)
		if err != nil {
			return nil, poop.ChainWithf(err, "glyph %q", asciiCharSet[i])
		}
		f.glyphs[i] = g
	}

	return f, nil
}

func readGlyph(data []byte, fontHeight uint8) (*Glyph, error) {
	if len(data) < 2 {
		return nil, poop.New("truncated glyph header")
	}

	width := int(data[0])
	height := data[1]
	p := data[2:]

	cells := make([]Cell, width*int(fontHeight))
	for i := range cells {
		cells[i] = Cell{Ch: ' ', Color: 0}
	}
	row, col := 0, 0

	for len(p) > 0 && p[0] != 0 {
		ch := p[0]
		p = p[1:]

		if ch == '\r' {
			row++
			col = 0
			continue
		}
		if len(p) == 0 {
			return nil, poop.New("missing glyph color byte")
		}
		color := p[0]
		p = p[1:]

		if ch < 0x20 {
			ch = ' '
		}
		if row < int(fontHeight) && col < width {
			cells[row*width+col] = Cell{Ch: ch, Color: color}
		}
		col++
	}

	return &Glyph{
		Width:  uint8(width),
		Height: height,
		Cells:  cells,
	}, nil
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
