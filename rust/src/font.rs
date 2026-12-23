use std::{
    error::Error,
    fmt, fs,
    io::{self, Read},
    path::Path,
};

const MAGIC: &[u8] = b"\x13TheDraw FONTS file\x1a";
const FIRST_GLYPH: u8 = b'!';
const GLYPH_COUNT: usize = 94;
const OFFSETS_START: usize = 45;
const DATA_START: usize = OFFSETS_START + GLYPH_COUNT * 2;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cell {
    pub(crate) byte: u8,
    pub(crate) color: u8,
    pub(crate) opaque: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Glyph {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) baseline_height: usize,
    pub(crate) cells: Vec<Cell>,
}

/// The glyph encoding used by a TheDraw font.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FontType {
    Outline,
    Block,
    Color,
}

/// A parsed TheDraw font.
#[derive(Clone, Debug)]
pub struct Font {
    name: String,
    kind: FontType,
    pub(crate) spacing: usize,
    height: usize,
    glyphs: [Option<Glyph>; GLYPH_COUNT],
}

/// An error reading or decoding a TheDraw font.
#[derive(Debug)]
#[non_exhaustive]
pub enum FontError {
    Io(io::Error),
    TruncatedHeader,
    InvalidSignature,
    UnsupportedFontType(u8),
    InvalidNameLength(u8),
    InvalidGlyphOffset { glyph: char, offset: u16 },
    TruncatedGlyphHeader { glyph: char },
    MissingGlyphColor { glyph: char },
    GlyphTooTall { glyph: char },
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "could not read font: {err}"),
            Self::TruncatedHeader => f.write_str("truncated TheDraw font header"),
            Self::InvalidSignature => f.write_str("invalid TheDraw font signature"),
            Self::UnsupportedFontType(kind) => write!(f, "unsupported TheDraw font type {kind}"),
            Self::InvalidNameLength(len) => write!(f, "invalid TheDraw font name length {len}"),
            Self::InvalidGlyphOffset { glyph, offset } => {
                write!(f, "glyph {glyph:?} has an invalid data offset of {offset}")
            }
            Self::TruncatedGlyphHeader { glyph } => {
                write!(f, "glyph {glyph:?} has a truncated header")
            }
            Self::GlyphTooTall { glyph } => write!(f, "glyph {glyph:?} exceeds 255 rows"),
            Self::MissingGlyphColor { glyph } => {
                write!(f, "glyph {glyph:?} is missing a color byte")
            }
        }
    }
}

impl Error for FontError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for FontError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl Font {
    /// Loads a TheDraw font from a file.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, FontError> {
        Self::from_bytes(&fs::read(path)?)
    }

    /// Reads a TheDraw font from a stream.
    pub fn from_reader(mut reader: impl Read) -> Result<Self, FontError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        Self::from_bytes(&bytes)
    }

    /// Parses a TheDraw font from memory.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, FontError> {
        Self::parse_fonts(bytes, true).map(|mut fonts| fonts.remove(0))
    }

    /// Loads every font in a TheDraw file.
    pub fn all_from_path(path: impl AsRef<Path>) -> Result<Vec<Self>, FontError> {
        Self::all_from_bytes(&fs::read(path)?)
    }

    /// Reads every font in a TheDraw stream.
    pub fn all_from_reader(mut reader: impl Read) -> Result<Vec<Self>, FontError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        Self::all_from_bytes(&bytes)
    }

    /// Parses every font block from memory.
    pub fn all_from_bytes(bytes: &[u8]) -> Result<Vec<Self>, FontError> {
        Self::parse_fonts(bytes, false)
    }

    fn parse_fonts(bytes: &[u8], first_only: bool) -> Result<Vec<Self>, FontError> {
        if bytes.len() < DATA_START {
            return Err(FontError::TruncatedHeader);
        }
        if !bytes.starts_with(MAGIC) {
            return Err(FontError::InvalidSignature);
        }
        let mut fonts = Vec::new();
        let mut pos = 20;
        while pos + 213 <= bytes.len() {
            let header = &bytes[pos..pos + 213];
            let size = usize::from(u16::from_le_bytes([header[23], header[24]]));
            if pos != 20 && (!header.starts_with(b"\x55\xaa\x00\xff") || size == 0) {
                break;
            }
            let end = if pos == 20 && size == 0 {
                bytes.len()
            } else {
                (pos + 213 + size).min(bytes.len())
            };
            fonts.push(Self::parse_block(header, &bytes[pos + 213..end])?);
            if first_only {
                break;
            }
            pos = end;
        }
        Ok(fonts)
    }

    fn parse_block(header: &[u8], data: &[u8]) -> Result<Self, FontError> {
        let kind = match header[21] {
            0 => FontType::Outline,
            1 => FontType::Block,
            2 => FontType::Color,
            other => return Err(FontError::UnsupportedFontType(other)),
        };
        let name_len = header[4];
        let name_field = &header[5..21];
        let name_bytes = name_field
            .get(..usize::from(name_len))
            .ok_or(FontError::InvalidNameLength(name_len))?;
        let name = name_bytes
            .iter()
            .copied()
            .map(crate::render::decode_cp437)
            .collect();

        let mut glyphs = std::array::from_fn(|_| None);
        let mut height = 0;
        let (pairs, _) = header[25..].as_chunks::<2>();
        let offsets: [u16; GLYPH_COUNT] = std::array::from_fn(|i| u16::from_le_bytes(pairs[i]));
        for (index, &offset) in offsets.iter().enumerate() {
            if offset == u16::MAX {
                continue;
            }
            let glyph = char::from(FIRST_GLYPH + index as u8);
            let start = usize::from(offset);
            if start >= data.len() {
                return Err(FontError::InvalidGlyphOffset { glyph, offset });
            }
            let end = offsets
                .iter()
                .copied()
                .filter(|&next| next != u16::MAX && next > offset)
                .map(usize::from)
                .min()
                .unwrap_or(data.len())
                .min(data.len());
            let entry = &data[start..end];
            if entry.len() < 2 {
                return Err(FontError::TruncatedGlyphHeader { glyph });
            }
            let parsed = Glyph::parse(entry, kind, glyph)?;
            height = height.max(parsed.height);
            glyphs[index] = Some(parsed);
        }
        for glyph in glyphs.iter_mut().flatten() {
            glyph.cells.resize(
                glyph.width * height,
                Cell {
                    byte: b' ',
                    color: 0,
                    opaque: false,
                },
            );
        }

        Ok(Self {
            name,
            kind,
            spacing: usize::from(header[22]),
            height,
            glyphs,
        })
    }

    /// Returns the font name stored in the file.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the font encoding.
    pub fn font_type(&self) -> FontType {
        self.kind
    }

    /// Returns the maximum actual glyph height, in rows.
    pub fn height(&self) -> usize {
        self.height
    }

    /// Returns the spacing stored in the font, in columns.
    pub fn spacing(&self) -> usize {
        self.spacing
    }

    pub(crate) fn glyph(&self, byte: u8) -> Option<&Glyph> {
        let index = usize::from(byte.checked_sub(FIRST_GLYPH)?);
        self.glyphs.get(index)?.as_ref()
    }
}

impl Glyph {
    fn parse(bytes: &[u8], kind: FontType, glyph: char) -> Result<Self, FontError> {
        let width = usize::from(bytes[0]);
        let baseline_height = usize::from(bytes[1]);
        let mut height = baseline_height;
        let mut cells = Vec::new();
        let blank = Cell {
            byte: b' ',
            color: 0,
            opaque: false,
        };
        let mut row = 0;
        let mut col = 0;
        let mut bytes = bytes[2..].iter().copied().peekable();
        while let Some(byte) = bytes.next() {
            match byte {
                0 => break,
                b'\r' => {
                    row += 1;
                    col = 0;
                }
                b'&' if matches!(bytes.peek(), Some(b'\r' | 0)) => {}
                _ => {
                    let color = if kind == FontType::Color {
                        bytes.next().ok_or(FontError::MissingGlyphColor { glyph })?
                    } else {
                        0
                    };
                    height = height.max(row + 1);
                    if height > 255 {
                        return Err(FontError::GlyphTooTall { glyph });
                    }
                    if col < width {
                        cells.resize(width * (row + 1), blank);
                        cells[row * width + col] = Cell {
                            byte: if byte < b' '
                                || byte == 0xf7
                                || (kind != FontType::Color && byte == 0xff)
                            {
                                b' '
                            } else {
                                byte
                            },
                            color,
                            opaque: byte > b' ',
                        };
                    }
                    col += 1;
                }
            }
        }
        cells.resize(width * height, blank);
        Ok(Self {
            width,
            height,
            baseline_height,
            cells,
        })
    }

    pub(crate) fn row(&self, row: usize) -> &[Cell] {
        let start = row * self.width;
        &self.cells[start..start + self.width]
    }
}
