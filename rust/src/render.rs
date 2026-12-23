use std::io::Write as _;

use crate::{Font, FontType, font::Cell};

const ANSI_FOREGROUND: [u8; 16] = [
    30, 34, 32, 36, 31, 35, 33, 37, 90, 94, 92, 96, 91, 95, 93, 97,
];
const ANSI_BACKGROUND: [u8; 8] = [40, 44, 42, 46, 41, 45, 43, 47];
const MIRC_COLORS: [u8; 16] = [1, 2, 3, 10, 5, 6, 7, 15, 14, 12, 9, 11, 4, 13, 8, 0];

/// Horizontal alignment within the requested number of columns.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Alignment {
    #[default]
    Left,
    Center,
    Right,
}

/// Color escape sequences emitted when rendering.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ColorFormat {
    #[default]
    Ansi,
    Mirc,
}

/// A color in the ANSI 256-color palette.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Color {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
    /// An arbitrary palette index from 0 to 255.
    Indexed(u8),
}

impl Color {
    /// Returns the ANSI palette index.
    pub const fn index(self) -> u8 {
        match self {
            Self::Black => 0,
            Self::Red => 1,
            Self::Green => 2,
            Self::Yellow => 3,
            Self::Blue => 4,
            Self::Magenta => 5,
            Self::Cyan => 6,
            Self::White => 7,
            Self::BrightBlack => 8,
            Self::BrightRed => 9,
            Self::BrightGreen => 10,
            Self::BrightYellow => 11,
            Self::BrightBlue => 12,
            Self::BrightMagenta => 13,
            Self::BrightCyan => 14,
            Self::BrightWhite => 15,
            Self::Indexed(index) => index,
        }
    }
}

/// How ANSI background color zero is rendered.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Background {
    /// Use the terminal's default background.
    #[default]
    TerminalDefault,
    /// Preserve the font's original ANSI black background.
    FontDefined,
    /// Use a color from the terminal's 256-color palette.
    Custom(Color),
}

/// Interpretation of VGA attribute bit 7 in ANSI output.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BlinkMode {
    /// Ignore the blink bit and use the normal background color.
    #[default]
    Ignore,
    /// Emit ANSI blinking for cells with the blink bit set.
    Ansi,
    /// Use the blink bit to select a bright background color.
    IceColor,
}

/// Layout and color settings for rendered text.
///
/// Use [`Default::default`] to initialize options with their standard values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RenderOptions {
    /// Horizontal alignment within `width`. Defaults to [`Alignment::Left`].
    /// Center and right alignment add left padding as needed.
    pub alignment: Alignment,

    /// Target display width in columns, including glyph spacing. Defaults to
    /// 80. Wider rendered text is emitted at its full width.
    pub width: usize,

    /// Color escape sequence format. Defaults to [`ColorFormat::Ansi`].
    /// Use [`ColorFormat::Mirc`] for mIRC color codes.
    pub color: ColorFormat,

    /// Replacement for ANSI background color zero, including the background
    /// of block and outline fonts. Defaults to [`Background::TerminalDefault`].
    /// Use [`Background::FontDefined`] for black or [`Background::Custom`]
    /// for a palette color. Other background colors and mIRC output are
    /// unaffected. Bright backgrounds selected by [`BlinkMode::IceColor`]
    /// take precedence.
    pub background: Background,

    /// TheDraw outline style, from 0 to 18. Defaults to 9, and values above
    /// 18 are clamped. Style 0 uses single lines, style 15 uses double lines,
    /// and styles 16–18 use block characters. Applies only to outline fonts.
    pub outline_style: usize,

    /// ANSI foreground palette color for block and outline fonts. `None`
    /// (the default) uses light gray. Color fonts retain their own foreground
    /// colors, and mIRC output ignores this option.
    pub foreground: Option<Color>,

    /// Interpretation of VGA attribute bit 7 in ANSI color fonts. Defaults
    /// to [`BlinkMode::Ignore`]. Use [`BlinkMode::Ansi`] for blinking or
    /// [`BlinkMode::IceColor`] for bright backgrounds.
    pub blink: BlinkMode,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            alignment: Alignment::Left,
            width: 80,
            color: ColorFormat::Ansi,
            background: Background::default(),
            outline_style: 9,
            foreground: None,
            blink: BlinkMode::Ignore,
        }
    }
}

impl Font {
    /// Renders UTF-8 text with ANSI colors and left alignment.
    pub fn render(&self, text: &str) -> String {
        self.render_with(text, RenderOptions::default())
    }

    /// Renders text using the requested layout and color format.
    ///
    /// Unsupported input characters are skipped. Line breaks advance by the
    /// declared glyph height, allowing descenders to overlap the next line.
    /// Each rendered row ends in a newline.
    pub fn render_with(&self, text: &str, options: RenderOptions) -> String {
        let bytes = self.render_bytes(text, options, |out, byte| {
            out.extend_from_slice(decode_cp437(byte).encode_utf8(&mut [0; 4]).as_bytes());
        });
        String::from_utf8(bytes).expect("renderer emits only valid UTF-8")
    }

    /// Renders text with glyphs emitted as their original CP437 bytes.
    ///
    /// Color escapes, padding, and newlines are emitted as ASCII bytes.
    pub fn render_cp437(&self, text: &str, options: RenderOptions) -> Vec<u8> {
        self.render_bytes(text, options, Vec::push)
    }

    fn render_bytes(
        &self,
        text: &str,
        options: RenderOptions,
        mut write_glyph_byte: impl FnMut(&mut Vec<u8>, u8),
    ) -> Vec<u8> {
        if text.contains(['\r', '\n']) {
            return self.render_lines(text, options, write_glyph_byte);
        }
        let glyphs: Vec<_> = text.bytes().filter_map(|byte| self.glyph(byte)).collect();
        let height = glyphs.iter().map(|glyph| glyph.height).max().unwrap_or(0);
        let width = glyphs.iter().map(|glyph| glyph.width + self.spacing).sum();
        let available = options.width.saturating_sub(width);
        let padding = match options.alignment {
            Alignment::Left => 0,
            Alignment::Center => available / 2,
            Alignment::Right => available,
        };
        let reset = options.color.reset();

        let mut output = Vec::new();
        for row in 0..height {
            output.resize(output.len() + padding, b' ');
            for glyph in &glyphs {
                self.write_cells(glyph.row(row), options, &mut output, &mut write_glyph_byte);
                output.extend_from_slice(reset);
                output.resize(output.len() + self.spacing, b' ');
            }
            output.extend_from_slice(reset);
            output.push(b'\n');
        }
        output
    }

    fn write_cells(
        &self,
        cells: &[Cell],
        options: RenderOptions,
        output: &mut Vec<u8>,
        write_glyph_byte: &mut impl FnMut(&mut Vec<u8>, u8),
    ) {
        let mut last_color = None;
        for cell in cells {
            if last_color != Some(cell.color) {
                if self.font_type() == FontType::Color
                    && options.color == ColorFormat::Ansi
                    && options.blink == BlinkMode::Ansi
                    && last_color.is_some_and(|color| color & 0x80 != 0)
                    && cell.color & 0x80 == 0
                {
                    output.extend_from_slice(b"\x1b[25m");
                }
                options
                    .color
                    .write_escape(output, cell.color, options, self.font_type());
                last_color = Some(cell.color);
            }
            let byte =
                if self.font_type() == FontType::Outline && (b'@'..=b'O').contains(&cell.byte) {
                    OUTLINE_STYLES[options.outline_style.min(18)][usize::from(cell.byte - b'@')]
                } else {
                    cell.byte
                };
            write_glyph_byte(output, byte);
        }
        // Preserve the original renderer’s reset after each nonempty glyph.
        if last_color.is_some() {
            output.extend_from_slice(options.color.reset());
        }
    }

    // A carriage return advances by the declared height, so the next line
    // can overlap the previous line's descender rows.
    fn render_lines(
        &self,
        text: &str,
        options: RenderOptions,
        mut write_glyph_byte: impl FnMut(&mut Vec<u8>, u8),
    ) -> Vec<u8> {
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let blank = Cell {
            byte: b' ',
            color: 0,
            opaque: false,
        };
        let mut canvas: Vec<Vec<Cell>> = Vec::new();
        let mut y = 0;
        for line in normalized.split('\n') {
            let glyphs: Vec<_> = line.bytes().filter_map(|byte| self.glyph(byte)).collect();
            let width: usize = glyphs.iter().map(|g| g.width + self.spacing).sum();
            let height = glyphs.iter().map(|g| g.height).max().unwrap_or(0);
            let baseline = glyphs.iter().map(|g| g.baseline_height).max().unwrap_or(0);
            let available = options.width.saturating_sub(width);
            let padding = match options.alignment {
                Alignment::Left => 0,
                Alignment::Center => available / 2,
                Alignment::Right => available,
            };
            canvas.resize_with(canvas.len().max(y + height), Vec::new);
            for row in &mut canvas[y..y + height] {
                row.resize(row.len().max(padding + width), blank);
            }
            let mut x = padding;
            for glyph in glyphs {
                for row in 0..glyph.height {
                    for (col, &cell) in glyph.row(row).iter().enumerate() {
                        if cell.opaque {
                            canvas[y + row][x + col] = cell;
                        }
                    }
                }
                x += glyph.width + self.spacing;
            }
            y += baseline.max(1);
        }
        let mut output = Vec::new();
        for row in canvas {
            for run in row.chunk_by(|a, b| a.opaque == b.opaque) {
                if run[0].opaque {
                    self.write_cells(run, options, &mut output, &mut write_glyph_byte);
                } else {
                    output.resize(output.len() + run.len(), b' ');
                }
            }
            output.extend_from_slice(options.color.reset());
            output.push(b'\n');
        }
        output
    }
}

impl ColorFormat {
    fn write_escape(self, output: &mut Vec<u8>, color: u8, options: RenderOptions, kind: FontType) {
        let (fg, bg) = if kind == FontType::Color {
            (usize::from(color & 15), usize::from(color >> 4))
        } else {
            (7, 0)
        };
        match self {
            Self::Ansi => {
                output.extend_from_slice(b"\x1b[");
                if options.blink == BlinkMode::Ansi && bg & 8 != 0 {
                    output.extend_from_slice(b"5;");
                }
                if let Some(color) = options.foreground.filter(|_| kind != FontType::Color) {
                    write!(output, "38;5;{};", color.index()).unwrap();
                } else {
                    write!(output, "{};", ANSI_FOREGROUND[fg]).unwrap();
                }
                if options.blink == BlinkMode::IceColor && bg & 8 != 0 {
                    write!(output, "{}m", ANSI_BACKGROUND[bg & 7] + 60)
                } else if bg & 7 == 0 {
                    match options.background {
                        Background::TerminalDefault => write!(output, "49m"),
                        Background::FontDefined => write!(output, "40m"),
                        Background::Custom(color) => write!(output, "48;5;{}m", color.index()),
                    }
                } else {
                    write!(output, "{}m", ANSI_BACKGROUND[bg & 7])
                }
            }
            Self::Mirc => write!(output, "\x03{},{:02}", MIRC_COLORS[fg], MIRC_COLORS[bg]),
        }
        .expect("writing to a Vec cannot fail");
    }

    fn reset(self) -> &'static [u8] {
        match self {
            Self::Ansi => b"\x1b[0m",
            Self::Mirc => b"\x03",
        }
    }
}

pub(crate) fn decode_cp437(byte: u8) -> char {
    if byte.is_ascii() {
        char::from(byte)
    } else {
        CP437_HIGH[usize::from(byte - 128)]
    }
}

const CP437_HIGH: [char; 128] = [
    'Ç', 'ü', 'é', 'â', 'ä', 'à', 'å', 'ç', 'ê', 'ë', 'è', 'ï', 'î', 'ì', 'Ä', 'Å', 'É', 'æ', 'Æ',
    'ô', 'ö', 'ò', 'û', 'ù', 'ÿ', 'Ö', 'Ü', '¢', '£', '¥', '₧', 'ƒ', 'á', 'í', 'ó', 'ú', 'ñ', 'Ñ',
    'ª', 'º', '¿', '⌐', '¬', '½', '¼', '¡', '«', '»', '░', '▒', '▓', '│', '┤', '╡', '╢', '╖', '╕',
    '╣', '║', '╗', '╝', '╜', '╛', '┐', '└', '┴', '┬', '├', '─', '┼', '╞', '╟', '╚', '╔', '╩', '╦',
    '╠', '═', '╬', '╧', '╨', '╤', '╥', '╙', '╘', '╒', '╓', '╫', '╪', '┘', '┌', '█', '▄', '▌', '▐',
    '▀', 'α', 'ß', 'Γ', 'π', 'Σ', 'σ', 'µ', 'τ', 'Φ', 'Θ', 'Ω', 'δ', '∞', 'φ', 'ε', '∩', '≡', '±',
    '≥', '≤', '⌠', '⌡', '÷', '≈', '°', '∙', '·', '√', 'ⁿ', '²', '■', '\u{a0}',
];

// TheDraw 4.63 outline tables, with solid space normalized.
const OUTLINE_STYLES: [[u8; 16]; 19] = [
    [
        0x20, 0xc4, 0xc4, 0xb3, 0xb3, 0xda, 0xbf, 0xda, 0xbf, 0xc0, 0xd9, 0xc0, 0xd9, 0xb4, 0xc3,
        0x20,
    ],
    [
        0x20, 0xcd, 0xc4, 0xb3, 0xb3, 0xd5, 0xb8, 0xda, 0xbf, 0xd4, 0xbe, 0xc0, 0xd9, 0xb5, 0xc3,
        0x20,
    ],
    [
        0x20, 0xc4, 0xcd, 0xb3, 0xb3, 0xda, 0xbf, 0xd5, 0xb8, 0xc0, 0xd9, 0xd4, 0xbe, 0xb4, 0xc6,
        0x20,
    ],
    [
        0x20, 0xcd, 0xcd, 0xb3, 0xb3, 0xd5, 0xb8, 0xd5, 0xb8, 0xd4, 0xbe, 0xd4, 0xbe, 0xb5, 0xc6,
        0x20,
    ],
    [
        0x20, 0xc4, 0xc4, 0xba, 0xb3, 0xd6, 0xbf, 0xda, 0xb7, 0xc0, 0xbd, 0xd3, 0xd9, 0xb6, 0xc3,
        0x20,
    ],
    [
        0x20, 0xcd, 0xc4, 0xba, 0xb3, 0xc9, 0xb8, 0xda, 0xb7, 0xd4, 0xbc, 0xd3, 0xd9, 0xb9, 0xc3,
        0x20,
    ],
    [
        0x20, 0xc4, 0xcd, 0xba, 0xb3, 0xd6, 0xbf, 0xd5, 0xbb, 0xc0, 0xbd, 0xc8, 0xbe, 0xb6, 0xc6,
        0x20,
    ],
    [
        0x20, 0xcd, 0xcd, 0xba, 0xb3, 0xc9, 0xb8, 0xd5, 0xbb, 0xd4, 0xbc, 0xc8, 0xbe, 0xb9, 0xc6,
        0x20,
    ],
    [
        0x20, 0xc4, 0xc4, 0xb3, 0xba, 0xda, 0xb7, 0xd6, 0xbf, 0xd3, 0xd9, 0xc0, 0xbd, 0xb4, 0xc7,
        0x20,
    ],
    [
        0x20, 0xcd, 0xc4, 0xb3, 0xba, 0xd5, 0xbb, 0xd6, 0xbf, 0xc8, 0xbe, 0xc0, 0xbd, 0xb5, 0xc7,
        0x20,
    ],
    [
        0x20, 0xc4, 0xcd, 0xb3, 0xba, 0xda, 0xb7, 0xc9, 0xb8, 0xd3, 0xd9, 0xd4, 0xbc, 0xb4, 0xcc,
        0x20,
    ],
    [
        0x20, 0xcd, 0xcd, 0xb3, 0xba, 0xd5, 0xbb, 0xc9, 0xb8, 0xc8, 0xbe, 0xd4, 0xbc, 0xb5, 0xcc,
        0x20,
    ],
    [
        0x20, 0xc4, 0xc4, 0xba, 0xba, 0xd6, 0xb7, 0xd6, 0xb7, 0xd3, 0xbd, 0xd3, 0xbd, 0xb6, 0xc7,
        0x20,
    ],
    [
        0x20, 0xcd, 0xc4, 0xba, 0xba, 0xc9, 0xbb, 0xd6, 0xb7, 0xc8, 0xbc, 0xd3, 0xbd, 0xb9, 0xc7,
        0x20,
    ],
    [
        0x20, 0xc4, 0xcd, 0xba, 0xba, 0xd6, 0xb7, 0xc9, 0xbb, 0xd3, 0xbd, 0xc8, 0xbc, 0xb6, 0xcc,
        0x20,
    ],
    [
        0x20, 0xcd, 0xcd, 0xba, 0xba, 0xc9, 0xbb, 0xc9, 0xbb, 0xc8, 0xbc, 0xc8, 0xbc, 0xb9, 0xcc,
        0x20,
    ],
    [
        0x20, 0xdc, 0xdc, 0xdb, 0xdb, 0xdc, 0xdc, 0xdc, 0xdc, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb,
        0x20,
    ],
    [
        0x20, 0xdf, 0xdf, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb, 0xdf, 0xdf, 0xdf, 0xdf, 0xdb, 0xdb,
        0x20,
    ],
    [
        0x20, 0xdf, 0xdc, 0xde, 0xdd, 0xde, 0xdd, 0xdc, 0xdc, 0xdf, 0xdf, 0xde, 0xdd, 0xdb, 0xdb,
        0x20,
    ],
];
