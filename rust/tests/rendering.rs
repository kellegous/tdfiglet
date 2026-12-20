use tdfiglet::{Alignment, Background, Color, ColorFormat, Font, FontError, RenderOptions};

fn test_font() -> Vec<u8> {
    let mut bytes = vec![0; 233];
    bytes[..20].copy_from_slice(b"\x13TheDraw FONTS file\x1a");
    bytes[24] = 4;
    bytes[25..29].copy_from_slice(b"Test");
    bytes[41] = 2;
    bytes[42] = 1;
    bytes[45..].fill(0xff);
    let a = 45 + usize::from(b'A' - b'!') * 2;
    bytes[a..a + 2].copy_from_slice(&0_u16.to_le_bytes());
    bytes.extend([2, 1, b'1', 0xf7, 0xdb, 0xf7, 0]);
    bytes
}

#[test]
fn renders_utf8_and_raw_cp437() {
    let bytes = test_font();
    let font = Font::from_reader(bytes.as_slice()).unwrap();
    assert_eq!((font.name(), font.height(), font.spacing()), ("Test", 1, 1));
    assert_eq!(font.render(" Aé"), "\x1b[37;47m1█\x1b[0m\x1b[0m \x1b[0m\n");
    assert_eq!(
        font.render_cp437("A", RenderOptions::default()),
        b"\x1b[37;47m1\xdb\x1b[0m\x1b[0m \x1b[0m\n"
    );
    assert!(font.render("é ").is_empty());
}

#[test]
fn aligns_using_rendered_columns() {
    let font = Font::from_bytes(&test_font()).unwrap();
    let options = RenderOptions {
        alignment: Alignment::Right,
        width: 6,
        color: ColorFormat::Mirc,
        ..RenderOptions::default()
    };
    // The two-digit background keeps the glyph's digit out of the color code.
    assert_eq!(
        font.render_with(" A", options),
        "   \x0315,001█\x03\x03 \x03\n"
    );
    assert!(
        font.render_with(
            "AA",
            RenderOptions {
                width: 1,
                ..options
            }
        )
        .starts_with('\x03')
    );
}

#[test]
fn renders_ansi_background_modes() {
    let mut bytes = test_font();
    bytes[236] = 0x07;
    let font = Font::from_bytes(&bytes).unwrap();
    assert!(font.render("A").starts_with("\x1b[37;49m1\x1b[37;47m█"));
    for (background, expected) in [
        (Background::FontDefined, "\x1b[37;40m1\x1b[37;47m█"),
        (
            Background::Custom(Color::Blue),
            "\x1b[37;48;5;4m1\x1b[37;47m█",
        ),
        (
            Background::Custom(Color::BrightCyan),
            "\x1b[37;48;5;14m1\x1b[37;47m█",
        ),
        (
            Background::Custom(Color::Indexed(123)),
            "\x1b[37;48;5;123m1\x1b[37;47m█",
        ),
    ] {
        let options = RenderOptions {
            background,
            ..RenderOptions::default()
        };
        assert!(font.render_with("A", options).starts_with(expected));
    }
}

#[test]
fn rejects_an_out_of_bounds_glyph() {
    let mut bytes = test_font();
    bytes[45..47].copy_from_slice(&999_u16.to_le_bytes());
    assert!(matches!(
        Font::from_bytes(&bytes),
        Err(FontError::InvalidGlyphOffset {
            glyph: '!',
            offset: 999
        })
    ));
}

#[test]
fn rejects_a_glyph_header_that_overlaps_the_next_glyph() {
    let mut bytes = test_font();
    bytes[45..47].copy_from_slice(&1_u16.to_le_bytes());
    assert!(matches!(
        Font::from_bytes(&bytes),
        Err(FontError::TruncatedGlyphHeader { glyph: 'A' })
    ));
}

#[test]
fn rejects_a_glyph_character_without_a_color_byte() {
    let mut bytes = test_font();
    bytes.truncate(238);
    assert!(matches!(
        Font::from_bytes(&bytes),
        Err(FontError::MissingGlyphColor { glyph: 'A' })
    ));
}
