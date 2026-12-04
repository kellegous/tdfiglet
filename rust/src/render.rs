use std::io::Write as _;

use crate::Font;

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

/// Layout and color settings for rendered text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RenderOptions {
    pub alignment: Alignment,
    /// Target width in columns. Overlong output is rendered at its full width.
    pub width: usize,
    pub color: ColorFormat,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            alignment: Alignment::Left,
            width: 80,
            color: ColorFormat::Ansi,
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
    /// Unsupported input characters are skipped. Each rendered row ends in a newline.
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
                let mut last_color = None;
                for cell in glyph.row(row) {
                    if last_color != Some(cell.color) {
                        options.color.write_escape(&mut output, cell.color);
                        last_color = Some(cell.color);
                    }
                    write_glyph_byte(&mut output, cell.byte);
                }
                // Preserve the original renderer’s reset after each nonempty glyph.
                if last_color.is_some() {
                    output.extend_from_slice(reset);
                }
                output.extend_from_slice(reset);
                output.resize(output.len() + self.spacing, b' ');
            }
            output.extend_from_slice(reset);
            output.push(b'\n');
        }
        output
    }
}

impl ColorFormat {
    fn write_escape(self, output: &mut Vec<u8>, color: u8) {
        let fg = usize::from(color & 0x0f);
        let bg = usize::from(color >> 4);
        match self {
            Self::Ansi => {
                let blink = if bg >= 8 { ";5" } else { "" };
                write!(
                    output,
                    "\x1b[{};{}{blink}m",
                    ANSI_FOREGROUND[fg],
                    ANSI_BACKGROUND[bg & 7]
                )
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
