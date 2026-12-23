#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod font;
mod render;

pub use font::{Font, FontError, FontType};
pub use render::{Alignment, Background, BlinkMode, Color, ColorFormat, RenderOptions};
