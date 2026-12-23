# tdfiglet

Render large, colorful text using TheDraw outline, block, and color bitmap fonts (`.tdf`).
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
These loaders return the first font in a bundle. Use `Font::all_from_path`,
`Font::all_from_bytes`, or `Font::all_from_reader` to load every font.
`ColorFormat::Mirc` emits mIRC color codes. The default is ANSI. The renderer
skips input characters absent from the font, including spaces. Font spacing
is applied after each rendered glyph.
Line breaks advance by the tallest glyph's declared height, allowing its
descenders to overlap the following line as in TheDraw.

ANSI rendering uses the terminal's default background for font background color
zero. Set `RenderOptions::background` to `Background::FontDefined` to preserve
ANSI black, or `Background::Custom(Color::Blue)` to use a named ANSI color.
`Color` provides all 16 standard ANSI colors and `Color::Indexed(123)` for any
index from the terminal's 256-color palette. Other font colors and mIRC rendering
are unaffected.

Outline fonts default to TheDraw style 9. Set `RenderOptions::outline_style`
to a style from 0 through 18. Outline and block fonts use light gray foreground
by default, with an optional ANSI `foreground` palette color. `BlinkMode::Ansi`
enables VGA blinking and `BlinkMode::IceColor` enables bright backgrounds.
The default `BlinkMode::Ignore` leaves ANSI blinking disabled.

`Font::render` and `Font::render_with` return UTF-8 strings.
`Font::render_cp437` returns a byte vector for consumers that expect raw CP437.

## Multi-font example

From the repository root, run the example to render `Hello` in all seven variants
of `fonts/brndamgx.tdf`. Each rendering is labeled with the font name.

```sh
cargo run --manifest-path rust/Cargo.toml --example multi_font
cargo run --manifest-path rust/Cargo.toml --example multi_font -- --font fonts/nuklearx.tdf --text "Rust"
```

Licensed under MIT.

## Thank you

Thank you to OpenAI for supporting tdfiglet and other open source projects through the [Codex for Open Source program](https://developers.openai.com/community/codex-for-oss).
