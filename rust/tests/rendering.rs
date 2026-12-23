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

fn font_block(name: &str, kind: u8, glyph: &[u8]) -> Vec<u8> {
    let mut header = vec![0; 213];
    header[..4].copy_from_slice(b"\x55\xaa\x00\xff");
    header[4] = name.len() as u8;
    header[5..5 + name.len()].copy_from_slice(name.as_bytes());
    header[21] = kind;
    header[22] = 1;
    header[23..25].copy_from_slice(&(glyph.len() as u16).to_le_bytes());
    header[25..].fill(0xff);
    for ch in *b"AB" {
        let offset = 25 + 2 * usize::from(ch - b'!');
        header[offset..offset + 2].fill(0);
    }
    header.extend(glyph);
    header
}

#[test]
fn renders_thedraw_font_types_and_blink() {
    use tdfiglet::{BlinkMode, FontType};
    let mut data = b"\x13TheDraw FONTS file\x1a".to_vec();
    data.extend(font_block("Outline", 0, b"\x04\x01EAFO&\rIBJO"));
    data.extend(font_block("Block", 1, b"\x03\x01\xdb\xf7\xff&\rXYZ\0"));
    data.extend(font_block("Color", 2, b"\x03\x01&\x82X\x0f\xdb\x91\0"));
    let fonts = Font::all_from_reader(data.as_slice()).unwrap();
    assert_eq!(fonts.len(), 3);
    assert_eq!(fonts[0].font_type(), FontType::Outline);
    assert_eq!(fonts[1].font_type(), FontType::Block);
    assert_eq!(fonts[2].font_type(), FontType::Color);
    assert_eq!(fonts[0].height(), 2);
    assert_eq!(fonts[1].height(), 2);
    assert_eq!(fonts[0].render("A"), fonts[0].render("B"));
    assert_eq!(
        Font::from_bytes(&data).unwrap().render("A"),
        fonts[0].render("A")
    );
    for (style, expected) in [(0, "┌─┐ "), (9, "╒═╗ "), (15, "╔═╗ ")] {
        assert!(
            fonts[0]
                .render_with(
                    "A",
                    RenderOptions {
                        outline_style: style,
                        ..Default::default()
                    }
                )
                .contains(expected)
        );
    }
    assert!(fonts[1].render("A").contains("█  "));
    assert!(fonts[1].render("A").contains("XYZ"));
    assert!(
        fonts[1]
            .render_with(
                "A",
                RenderOptions {
                    foreground: Some(Color::Indexed(123)),
                    ..Default::default()
                }
            )
            .contains("\x1b[38;5;123;49m")
    );
    for (blink, expected) in [
        (BlinkMode::Ignore, "\x1b[32;49m&"),
        (BlinkMode::Ansi, "\x1b[5;32;49m&\x1b[25m\x1b[97;49mX"),
        (BlinkMode::IceColor, "\x1b[32;100m&"),
    ] {
        assert!(
            fonts[2]
                .render_with(
                    "A",
                    RenderOptions {
                        blink,
                        ..Default::default()
                    }
                )
                .contains(expected)
        );
    }
}

#[test]
fn renders_descenders_at_actual_height() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    for (name, glyph, height) in [
        ("fraktur", "g", 15),
        ("fraktur", "i", 12),
        ("fraktur", "k", 12),
        ("fraktur", "x", 11),
        ("smat", "Q", 6),
        ("metal", ",", 7),
    ] {
        let font = Font::from_path(root.join(format!("{name}.tdf"))).unwrap();
        let rendered = font.render(glyph);
        assert_eq!(rendered.lines().count(), height, "{name} {glyph}");
        assert!(!rendered.contains('&'), "{name} {glyph}");
    }
}

#[test]
fn renders_ampersand_keycaps() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    for name in ["kevin1", "keys"] {
        let font = Font::from_path(root.join(format!("{name}.tdf"))).unwrap();
        for suffix in ["", "\nA"] {
            assert_eq!(
                font.render(&format!("&{suffix}")),
                font.render(&format!("%{suffix}")).replace('%', "&"),
                "{name}"
            );
        }
    }
}

#[test]
fn renders_thedraw_descender_carriage_returns() {
    let first = b"\x03\x01TOP\rABC&\0";
    let second = b"\x03\x01 \xffX\0";
    let mut glyphs = first.to_vec();
    glyphs.extend(second);
    let mut block = font_block("Overlap", 1, &glyphs);
    let b = 25 + 2 * usize::from(b'B' - b'!');
    block[b..b + 2].copy_from_slice(&(first.len() as u16).to_le_bytes());
    let mut bytes = b"\x13TheDraw FONTS file\x1a".to_vec();
    bytes.extend(block);
    let font = Font::from_bytes(&bytes).unwrap();
    for input in ["A\nB", "A\r\nB", "A\rB"] {
        // Ordinary space preserves the previous A, solid space erases B,
        // and X replaces C on the overlapping descender row.
        assert_eq!(
            font.render(input),
            "\x1b[37;49mTOP\x1b[0m \x1b[0m\n\x1b[37;49mA X\x1b[0m \x1b[0m\n"
        );
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    let font = Font::from_path(root.join("fraktur.tdf")).unwrap();
    let rendered = font.render("tag");
    let rows: Vec<_> = rendered.lines().collect();
    assert_eq!(rows.len(), 15);
    assert!(rows[3].contains("uL"));
    assert!(rows[14].contains("^\"===*\""));
}

#[test]
fn loads_every_font_block() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    for entry in std::fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "tdf") {
            continue;
        }
        let fonts =
            Font::all_from_path(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
        match path.file_stem().unwrap().to_str().unwrap() {
            "brndamgx" => {
                assert_eq!(fonts.len(), 7);
                assert_eq!(fonts[6].name(), "BrainDmgRed");
            }
            "nuklearx" => assert_eq!(fonts.len(), 15),
            "ticcol" => assert_eq!(fonts.len(), 1),
            _ => assert!(!fonts.is_empty()),
        }
    }
}

#[test]
fn renders_real_color_attributes() {
    use tdfiglet::BlinkMode;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    let font = Font::from_path(root.join("dolcex.tdf")).unwrap();
    assert_eq!(font.render("OUVWouvw").matches('&').count(), 8);
    for (name, glyph, blink) in [
        ("freak-2", "@", "\x1b[5;32;49m"),
        ("kevin2", "!", "\x1b[5;94;49m"),
    ] {
        let font = Font::from_path(root.join(format!("{name}.tdf"))).unwrap();
        let default = font.render(glyph);
        assert!(!default.contains("\x1b[5;") && !default.contains(";100m"));
        assert!(
            font.render_with(
                glyph,
                RenderOptions {
                    blink: BlinkMode::Ansi,
                    ..Default::default()
                }
            )
            .contains(blink)
        );
        assert!(
            font.render_with(
                glyph,
                RenderOptions {
                    blink: BlinkMode::IceColor,
                    ..Default::default()
                }
            )
            .contains(";100m")
        );
    }
}

#[test]
fn original_thedraw_bundle() {
    use tdfiglet::FontType;
    let Some(path) = std::env::var_os("TDRAW_FONTS") else {
        return;
    };
    let fonts = Font::all_from_path(&path).unwrap();
    assert_eq!(fonts.len(), 11);
    let c = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../c-impl/tdfiglet");
    let mut types = [0; 3];
    for (index, font) in fonts.iter().enumerate() {
        types[font.font_type() as usize] += 1;
        let styles = if font.font_type() == FontType::Outline {
            19
        } else {
            1
        };
        for style in 0..styles {
            let input = "TheDraw 4.63! Qg,;";
            let output = font.render_with(
                input,
                RenderOptions {
                    background: Background::FontDefined,
                    outline_style: style,
                    alignment: Alignment::Right,
                    width: 200,
                    ..Default::default()
                },
            );
            assert!(!output.is_empty());
            if c.exists() {
                let result = std::process::Command::new(&c)
                    .arg("-f")
                    .arg(&path)
                    .args([
                        "-n",
                        &index.to_string(),
                        "-o",
                        &style.to_string(),
                        "-j",
                        "r",
                        "-w",
                        "200",
                        input,
                    ])
                    .output()
                    .unwrap();
                assert!(result.status.success());
                let actual = String::from_utf8(result.stdout).unwrap();
                assert_eq!(
                    actual.trim_matches('\n'),
                    output.trim_matches('\n'),
                    "{} style {style}",
                    font.name()
                );
            }
        }
    }
    assert_eq!(types, [2, 8, 1]);
}
