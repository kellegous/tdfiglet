package tdfiglet

import (
	"fmt"
	"strings"

	"golang.org/x/text/encoding/charmap"
)

const defaultWidth = 80

// Justify controls horizontal alignment of rendered text.
type Justify int

const (
	JustifyLeft Justify = iota
	JustifyRight
	JustifyCenter
)

// ColorFormat selects ANSI escape sequences or mIRC color codes.
type ColorFormat int

const (
	ColorANSI ColorFormat = iota
	ColorMIRC
)

// Color is an index in the ANSI 256-color palette.
type Color uint8

// Standard ANSI palette colors.
const (
	ColorBlack Color = iota
	ColorRed
	ColorGreen
	ColorYellow
	ColorBlue
	ColorMagenta
	ColorCyan
	ColorWhite
	ColorBrightBlack
	ColorBrightRed
	ColorBrightGreen
	ColorBrightYellow
	ColorBrightBlue
	ColorBrightMagenta
	ColorBrightCyan
	ColorBrightWhite
)

// Background controls how ANSI background color zero is rendered.
// The zero value uses the terminal's default background.
type Background struct {
	ansi string
}

// BackgroundFromTerminal uses the terminal's default background.
func BackgroundFromTerminal() Background {
	return Background{}
}

// BackgroundFromFont preserves the font's original ANSI black.
func BackgroundFromFont() Background {
	return Background{ansi: "40"}
}

// BackgroundColor uses an index from the terminal's 256-color palette.
func BackgroundColor(color Color) Background {
	return Background{ansi: fmt.Sprintf("48;5;%d", color)}
}

// Encoding selects Unicode (CP437 → UTF-8) or raw IBM bytes for glyphs.
type Encoding int

const (
	EncodingUnicode Encoding = iota
	EncodingASCII
)

// BlinkMode interprets VGA attribute bit 7 in ANSI output.
type BlinkMode int

const (
	// BlinkIgnore ignores the blink bit and uses the normal background color.
	BlinkIgnore BlinkMode = iota
	// BlinkANSI emits ANSI blinking for cells with the blink bit set.
	BlinkANSI
	// BlinkIceColor uses the blink bit to select a bright background color.
	BlinkIceColor
)

// RenderOptions configures text output. Zero values use library defaults
// (left justify, width 80, ANSI color, Unicode encoding, terminal background).
type RenderOptions struct {
	// OutlineStyle selects one of the 19 TheDraw outline styles, from 0 to 18.
	// Nil selects style 9, and values outside the range are clamped.
	// Style 0 uses single lines, style 15 uses double lines, and styles
	// 16–18 use block characters. Applies only to outline fonts.
	OutlineStyle *int

	// Foreground sets the ANSI foreground to a 256-color palette index for
	// block and outline fonts. Nil uses light gray. Color fonts retain their
	// own foreground colors, and mIRC output ignores this option.
	Foreground *Color

	// Blink controls the interpretation of VGA attribute bit 7 in ANSI color
	// fonts. The default is [BlinkIgnore]. Use [BlinkANSI] for blinking or
	// [BlinkIceColor] for bright backgrounds.
	Blink BlinkMode

	// Justify controls horizontal alignment within Width. The default is
	// [JustifyLeft]. Use [JustifyCenter] or [JustifyRight] to add left padding.
	Justify Justify

	// Width is the target display width in columns, including glyph spacing.
	// Zero selects 80 columns. Wider rendered text is emitted at its full width.
	Width int

	// Color selects the color escape sequence format. The default is
	// [ColorANSI]. Use [ColorMIRC] for mIRC color codes.
	Color ColorFormat

	// Encoding selects the glyph output encoding. The default is
	// [EncodingUnicode] (UTF-8). [EncodingASCII] emits raw CP437 bytes.
	Encoding Encoding

	// Background controls ANSI background color zero, including the background
	// of block and outline fonts. The default uses the terminal's background.
	// Use [BackgroundFromFont] for black or [BackgroundColor] for a custom
	// palette color. Other background colors and mIRC output are unaffected.
	// Bright backgrounds selected by [BlinkIceColor] take precedence.
	Background Background
}

func (o *RenderOptions) applyDefaults() {
	if o.Width == 0 {
		o.Width = defaultWidth
	}
}

// Render draws text using default options (left, width 80, ANSI, Unicode).
func (f *Font) Render(text string) string {
	return f.RenderWith(text, RenderOptions{})
}

// RenderWith draws text using the given options. Line breaks advance by the
// declared glyph height, allowing descenders to overlap the next line.
func (f *Font) RenderWith(text string, opt RenderOptions) string {
	opt.applyDefaults()
	return renderString(text, f, opt)
}

var (
	fgANSI = [16]int{30, 34, 32, 36, 31, 35, 33, 37, 90, 94, 92, 96, 91, 95, 93, 97}
	bgANSI = [8]int{40, 44, 42, 46, 41, 45, 43, 47}
	fgMIRC = [16]int{1, 2, 3, 10, 5, 6, 7, 15, 14, 12, 9, 11, 4, 13, 8, 0}
	bgMIRC = [16]int{1, 2, 3, 10, 5, 6, 7, 15, 14, 12, 9, 11, 4, 13, 8, 0}
)

func ibmToUTF8(ch byte) string {
	return string(charmap.CodePage437.DecodeByte(ch))
}

func cellChar(ch byte, enc Encoding) string {
	if ch < 0x20 {
		ch = ' '
	}
	if enc == EncodingUnicode {
		return ibmToUTF8(ch)
	}
	return string([]byte{ch})
}

// TheDraw 4.63 outline tables, with the solid-space entry normalized.
var outlineStyles = [19][16]byte{
	{0x20, 0xc4, 0xc4, 0xb3, 0xb3, 0xda, 0xbf, 0xda, 0xbf, 0xc0, 0xd9, 0xc0, 0xd9, 0xb4, 0xc3, 0x20},
	{0x20, 0xcd, 0xc4, 0xb3, 0xb3, 0xd5, 0xb8, 0xda, 0xbf, 0xd4, 0xbe, 0xc0, 0xd9, 0xb5, 0xc3, 0x20},
	{0x20, 0xc4, 0xcd, 0xb3, 0xb3, 0xda, 0xbf, 0xd5, 0xb8, 0xc0, 0xd9, 0xd4, 0xbe, 0xb4, 0xc6, 0x20},
	{0x20, 0xcd, 0xcd, 0xb3, 0xb3, 0xd5, 0xb8, 0xd5, 0xb8, 0xd4, 0xbe, 0xd4, 0xbe, 0xb5, 0xc6, 0x20},
	{0x20, 0xc4, 0xc4, 0xba, 0xb3, 0xd6, 0xbf, 0xda, 0xb7, 0xc0, 0xbd, 0xd3, 0xd9, 0xb6, 0xc3, 0x20},
	{0x20, 0xcd, 0xc4, 0xba, 0xb3, 0xc9, 0xb8, 0xda, 0xb7, 0xd4, 0xbc, 0xd3, 0xd9, 0xb9, 0xc3, 0x20},
	{0x20, 0xc4, 0xcd, 0xba, 0xb3, 0xd6, 0xbf, 0xd5, 0xbb, 0xc0, 0xbd, 0xc8, 0xbe, 0xb6, 0xc6, 0x20},
	{0x20, 0xcd, 0xcd, 0xba, 0xb3, 0xc9, 0xb8, 0xd5, 0xbb, 0xd4, 0xbc, 0xc8, 0xbe, 0xb9, 0xc6, 0x20},
	{0x20, 0xc4, 0xc4, 0xb3, 0xba, 0xda, 0xb7, 0xd6, 0xbf, 0xd3, 0xd9, 0xc0, 0xbd, 0xb4, 0xc7, 0x20},
	{0x20, 0xcd, 0xc4, 0xb3, 0xba, 0xd5, 0xbb, 0xd6, 0xbf, 0xc8, 0xbe, 0xc0, 0xbd, 0xb5, 0xc7, 0x20},
	{0x20, 0xc4, 0xcd, 0xb3, 0xba, 0xda, 0xb7, 0xc9, 0xb8, 0xd3, 0xd9, 0xd4, 0xbc, 0xb4, 0xcc, 0x20},
	{0x20, 0xcd, 0xcd, 0xb3, 0xba, 0xd5, 0xbb, 0xc9, 0xb8, 0xc8, 0xbe, 0xd4, 0xbc, 0xb5, 0xcc, 0x20},
	{0x20, 0xc4, 0xc4, 0xba, 0xba, 0xd6, 0xb7, 0xd6, 0xb7, 0xd3, 0xbd, 0xd3, 0xbd, 0xb6, 0xc7, 0x20},
	{0x20, 0xcd, 0xc4, 0xba, 0xba, 0xc9, 0xbb, 0xd6, 0xb7, 0xc8, 0xbc, 0xd3, 0xbd, 0xb9, 0xc7, 0x20},
	{0x20, 0xc4, 0xcd, 0xba, 0xba, 0xd6, 0xb7, 0xc9, 0xbb, 0xd3, 0xbd, 0xc8, 0xbc, 0xb6, 0xcc, 0x20},
	{0x20, 0xcd, 0xcd, 0xba, 0xba, 0xc9, 0xbb, 0xc9, 0xbb, 0xc8, 0xbc, 0xc8, 0xbc, 0xb9, 0xcc, 0x20},
	{0x20, 0xdc, 0xdc, 0xdb, 0xdb, 0xdc, 0xdc, 0xdc, 0xdc, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb, 0x20},
	{0x20, 0xdf, 0xdf, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb, 0xdf, 0xdf, 0xdf, 0xdf, 0xdb, 0xdb, 0x20},
	{0x20, 0xdf, 0xdc, 0xde, 0xdd, 0xde, 0xdd, 0xdc, 0xdc, 0xdf, 0xdf, 0xde, 0xdd, 0xdb, 0xdb, 0x20},
}

func colorSeq(color uint8, opt RenderOptions, kind FontType) string {
	fg := int(color & 0x0f)
	bg := int((color & 0xf0) >> 4)
	if kind != FontTypeColor {
		fg = 7
		bg = 0
	}
	if opt.Color == ColorANSI {
		foreground := fmt.Sprint(fgANSI[fg])
		if kind != FontTypeColor && opt.Foreground != nil {
			foreground = fmt.Sprintf("38;5;%d", *opt.Foreground)
		}
		background := fmt.Sprint(bgANSI[bg&7])
		if bg&7 == 0 {
			background = opt.Background.ansi
			if background == "" {
				background = "49"
			}
		}
		if bg&8 != 0 && opt.Blink == BlinkIceColor {
			background = fmt.Sprint(bgANSI[bg&7] + 60)
		}
		blink := ""
		if opt.Blink == BlinkANSI && bg&8 != 0 {
			blink = "5;"
		}
		return fmt.Sprintf("\x1b[%s%s;%sm", blink, foreground, background)
	}
	return fmt.Sprintf("\x03%d,%d", fgMIRC[fg], bgMIRC[bg])
}

func colorReset(format ColorFormat) string {
	if format == ColorANSI {
		return "\x1b[0m"
	}
	return "\x03"
}

func renderRow(g *Glyph, row int, opt RenderOptions, kind FontType, b *strings.Builder) {
	if g == nil || g.Width == 0 {
		return
	}
	rows := len(g.Cells) / int(g.Width)
	if row >= rows {
		return
	}
	renderCells(g.Cells[int(g.Width)*row:int(g.Width)*(row+1)], opt, kind, b)
}

func renderCells(cells []Cell, opt RenderOptions, kind FontType, b *strings.Builder) {
	var lastColor uint8
	for col, cell := range cells {
		if col == 0 || cell.Color != lastColor {
			if kind == FontTypeColor && opt.Color == ColorANSI && opt.Blink == BlinkANSI && col > 0 && lastColor&0x80 != 0 && cell.Color&0x80 == 0 {
				b.WriteString("\x1b[25m")
			}
			b.WriteString(colorSeq(cell.Color, opt, kind))
			lastColor = cell.Color
		}
		ch := cell.Ch
		if kind == FontTypeOutline && ch >= '@' && ch <= 'O' {
			style := 9
			if opt.OutlineStyle != nil {
				style = min(18, max(0, *opt.OutlineStyle))
			}
			ch = outlineStyles[style][ch-'@']
		}
		b.WriteString(cellChar(ch, opt.Encoding))
	}
	b.WriteString(colorReset(opt.Color))
}

func renderString(text string, font *Font, opt RenderOptions) string {
	if strings.ContainsAny(text, "\r\n") {
		return renderLines(text, font, opt)
	}
	maxHeight := 0
	lineWidth := 0
	bytes := []byte(text)
	length := len(bytes)

	for i := range length {
		g := font.glyphAt(bytes[i])
		if g == nil {
			continue
		}
		if int(g.Height) > maxHeight {
			maxHeight = int(g.Height)
		}
		lineWidth += int(g.Width) + int(font.Spacing)
	}

	padding := 0
	switch opt.Justify {
	case JustifyCenter:
		padding = (opt.Width - lineWidth) / 2
	case JustifyRight:
		padding = opt.Width - lineWidth
	}
	if padding < 0 {
		padding = 0
	}

	var b strings.Builder
	for row := 0; row < maxHeight; row++ {
		b.WriteString(strings.Repeat(" ", padding))
		for i := range length {
			g := font.glyphAt(bytes[i])
			if g == nil {
				continue
			}
			renderRow(g, row, opt, font.Type, &b)
			b.WriteString(colorReset(opt.Color))
			b.WriteString(strings.Repeat(" ", int(font.Spacing)))
		}
		b.WriteString(colorReset(opt.Color))
		b.WriteByte('\n')
	}
	return b.String()
}

// TheDraw draws glyphs from their stored top row and advances a carriage
// return by the tallest declared glyph height, excluding descenders.
func renderLines(text string, font *Font, opt RenderOptions) string {
	text = strings.ReplaceAll(strings.ReplaceAll(text, "\r\n", "\n"), "\r", "\n")
	var canvas [][]Cell
	y := 0
	for _, line := range strings.Split(text, "\n") {
		width, height, baseline := 0, 0, 0
		for i := range len(line) {
			if g := font.glyphAt(line[i]); g != nil {
				width += int(g.Width) + int(font.Spacing)
				height = max(height, int(g.Height))
				baseline = max(baseline, int(g.baselineHeight))
			}
		}
		padding := 0
		switch opt.Justify {
		case JustifyCenter:
			padding = max(0, (opt.Width-width)/2)
		case JustifyRight:
			padding = max(0, opt.Width-width)
		}
		for len(canvas) < y+height {
			canvas = append(canvas, nil)
		}
		for row := y; row < y+height; row++ {
			if len(canvas[row]) < padding+width {
				canvas[row] = append(canvas[row], make([]Cell, padding+width-len(canvas[row]))...)
			}
		}
		x := padding
		for i := range len(line) {
			g := font.glyphAt(line[i])
			if g == nil {
				continue
			}
			for index, opaque := range g.opaque {
				if opaque {
					canvas[y+index/int(g.Width)][x+index%int(g.Width)] = g.Cells[index]
				}
			}
			x += int(g.Width) + int(font.Spacing)
		}
		y += max(1, baseline)
	}
	var b strings.Builder
	for _, row := range canvas {
		for start := 0; start < len(row); {
			if row[start].Ch == 0 {
				b.WriteByte(' ')
				start++
				continue
			}
			end := start + 1
			for end < len(row) && row[end].Ch != 0 {
				end++
			}
			renderCells(row[start:end], opt, font.Type, &b)
			start = end
		}
		b.WriteString(colorReset(opt.Color))
		b.WriteByte('\n')
	}
	return b.String()
}
