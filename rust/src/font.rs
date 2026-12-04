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
}

#[derive(Clone, Debug)]
pub(crate) struct Glyph {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) cells: Vec<Cell>,
}

/// A parsed TheDraw color font.
#[derive(Clone, Debug)]
pub struct Font {
    name: String,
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
    /// Loads a TheDraw color font from a file.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, FontError> {
        Self::from_bytes(&fs::read(path)?)
    }

    /// Reads a TheDraw color font from a stream.
    pub fn from_reader(mut reader: impl Read) -> Result<Self, FontError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        Self::from_bytes(&bytes)
    }

    /// Parses a TheDraw color font from memory.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, FontError> {
        let (header, data) = bytes
            .split_at_checked(DATA_START)
            .ok_or(FontError::TruncatedHeader)?;
        if !header.starts_with(MAGIC) {
            return Err(FontError::InvalidSignature);
        }
        if header[41] != 2 {
            return Err(FontError::UnsupportedFontType(header[41]));
        }

        let name_len = header[24];
        let name_field = &header[25..41];
        let name_bytes = name_field
            .get(..usize::from(name_len))
            .ok_or(FontError::InvalidNameLength(name_len))?;
        let name = name_bytes
            .iter()
            .copied()
            .map(crate::render::decode_cp437)
            .collect();

        let mut glyph_data = [None; GLYPH_COUNT];
        let mut height = 0;
        let (pairs, _) = header[OFFSETS_START..].as_chunks::<2>();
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
            height = height.max(usize::from(entry[1]));
            glyph_data[index] = Some(entry);
        }

        let mut glyphs = std::array::from_fn(|_| None);
        for (index, entry) in glyph_data.into_iter().enumerate() {
            if let Some(bytes) = entry {
                let glyph = char::from(FIRST_GLYPH + index as u8);
                glyphs[index] = Some(Glyph::parse(bytes, height, glyph)?);
            }
        }

        Ok(Self {
            name,
            spacing: usize::from(header[42]),
            height,
            glyphs,
        })
    }

    /// Returns the font name stored in the file.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the maximum height declared by any glyph, in rows.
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
    fn parse(bytes: &[u8], font_height: usize, glyph: char) -> Result<Self, FontError> {
        let width = usize::from(bytes[0]);
        let height = usize::from(bytes[1]);
        let mut cells = vec![
            Cell {
                byte: b' ',
                color: 0
            };
            width * font_height
        ];
        let mut row = 0;
        let mut col = 0;
        let mut bytes = bytes[2..].iter().copied();

        // Some fonts omit the terminator at a glyph boundary.
        while let Some(byte) = bytes.next() {
            match byte {
                0 => break,
                b'\r' => {
                    row += 1;
                    col = 0;
                }
                _ => {
                    let color = bytes.next().ok_or(FontError::MissingGlyphColor { glyph })?;
                    if row < font_height && col < width {
                        cells[row * width + col] = Cell {
                            byte: if byte < b' ' { b' ' } else { byte },
                            color,
                        };
                    }
                    col += 1;
                }
            }
        }

        Ok(Self {
            width,
            height,
            cells,
        })
    }

    pub(crate) fn row(&self, row: usize) -> &[Cell] {
        let start = row * self.width;
        &self.cells[start..start + self.width]
    }
}
