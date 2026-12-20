# tdfiglet

Render large, colorful text using TheDraw color bitmap fonts (`.tdf`, type 2).
Provide a font file from the repository's `fonts/` directory or from your
application's assets.

![ticcol](../img/ticcol.png)

```rust,no_run
use tdfiglet::{Alignment, Font, RenderOptions};

fn main() -> Result<(), tdfiglet::FontError> {
    let font = Font::from_path("fonts/brndamgx.tdf")?;
    print!("{}", font.render("hello"));

    let options = RenderOptions {
        alignment: Alignment::Center,
        width: 60,
        ..RenderOptions::default()
    };
    print!("{}", font.render_with("hello", options));
    Ok(())
}
```

Use `Font::from_bytes` for embedded assets or `Font::from_reader` for streams.
`ColorFormat::Mirc` emits mIRC color codes. The default is ANSI. The renderer
skips input characters absent from the font, including spaces. Font spacing
is applied after each rendered glyph.

ANSI rendering uses the terminal's default background for font background color
zero. Set `RenderOptions::background` to `Background::FontDefined` to preserve
ANSI black, or `Background::Custom(Color::Blue)` to use a named ANSI color.
`Color` provides all 16 standard ANSI colors and `Color::Indexed(123)` for any
index from the terminal's 256-color palette. Other font colors and mIRC rendering
are unaffected.

`Font::render` and `Font::render_with` return UTF-8 strings.
`Font::render_cp437` returns a byte vector for consumers that expect raw CP437.

Licensed under MIT.

## Thank you

Thank you to OpenAI for supporting tdfiglet and other open source projects through the [Codex for Open Source program](https://developers.openai.com/community/codex-for-oss).
