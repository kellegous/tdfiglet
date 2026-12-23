# tdfiglet

A Go library for rendering large ASCII art text using [TheDraw](https://en.wikipedia.org/wiki/TheDraw) font (`.tdf`) files.

![ticcol](img/ticcol.png)

The [Rust version](rust/README.md) is available in `rust/`.

## Features

- Load TheDraw FONTS (`.tdf`) outline, block, and color bitmap fonts
- Per-glyph foreground and background colors
- ANSI terminal escape sequences or mIRC color codes
- CP437 to UTF-8 conversion for Unicode terminals, or raw IBM bytes
- Left, center, and right justification within a configurable width

## Installation

```bash
go get github.com/kellegous/tdfiglet@latest
```

## Usage

Load a font by path and render text with default options (left-aligned, 80 columns, ANSI colors, Unicode encoding):

[example]: # "example_test.go:ExampleLoadFontFile"

```go
import (
	"fmt"
	"log"
	"github.com/kellegous/tdfiglet"
)

font, err := tdfiglet.LoadFontFile("fonts/brndamgx.tdf")
if err != nil {
	log.Fatal(err)
}
fmt.Println(font.Render("hello"))
```

### Render options

Use `RenderWith` to control layout, colors, and encoding:

[example]: # "example_test.go:ExampleFont_RenderWith"

```go
import (
	"fmt"
	"log"
	"github.com/kellegous/tdfiglet"
)

font, err := tdfiglet.LoadFontFile("fonts/brndamgx.tdf")
if err != nil {
	log.Fatal(err)
}
fmt.Println(font.RenderWith("hello", tdfiglet.RenderOptions{
	Justify: tdfiglet.JustifyCenter,
	Width:   80,
	Color:   tdfiglet.ColorANSI,
}))
```

Zero values in `RenderOptions` use library defaults: left justify, width 80, ANSI color, Unicode encoding, and terminal default background.

ANSI rendering uses the terminal's default background for font background color
zero. Use `Background: tdfiglet.BackgroundFromTerminal()` to select this explicitly.
Set `Background: tdfiglet.BackgroundFromFont()` to preserve ANSI black,
or set `Background: tdfiglet.BackgroundColor(tdfiglet.ColorBlue)` to use a
named ANSI color. The `Color` type provides all 16 standard ANSI colors and
`tdfiglet.Color(123)` for any index from the terminal's 256-color palette.
Other font colors and mIRC rendering are unaffected.

Outline fonts default to TheDraw style 9. Set `OutlineStyle` to a pointer to an integer from 0 through 18 to select a different style. Outline and block fonts use light gray foreground by default, with an optional `Foreground` palette color for ANSI output. Set `Blink` to `BlinkANSI` or `BlinkIceColor` to interpret VGA attribute bit 7. The default `BlinkIgnore` leaves ANSI blinking disabled.

## Fonts

This library reads all three TheDraw font types. `LoadFontFile` and `LoadFont` load the first font in a bundle. Use `LoadFontsFile` or `LoadFonts` to load all fonts. Fonts are not embedded in the library, but you can copy those you want to use from the [fonts](fonts) directory.

Supported characters are the 94 printable ASCII glyphs (`!` through `~`).
Line breaks advance by the tallest glyph's declared height, so descenders can
extend into and overlap the following line, as in TheDraw.

## Acknowledgments

This library is an approximate port of the C program [tdfiglet](https://github.com/tat3r/tdfiglet). In fact, this library is currently tested against the C implementation.

## License

MIT — see [LICENSE](LICENSE).

## Thank you

Thank you to OpenAI for supporting tdfiglet and other open source projects through the [Codex for Open Source program](https://developers.openai.com/community/codex-for-oss).
