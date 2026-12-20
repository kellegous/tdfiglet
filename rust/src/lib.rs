#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod font;
mod render;

pub use font::{Font, FontError};
pub use render::{Alignment, Background, Color, ColorFormat, RenderOptions};
