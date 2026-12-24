use clap::{Parser, ValueEnum};
use std::{path::PathBuf, process::ExitCode};
use tdfiglet::{BlinkMode, Font, RenderOptions};

#[derive(Clone, Copy, ValueEnum)]
enum Blink {
    Ignore,
    Ansi,
    IceColor,
}

/// Render text in every font variant in a TheDraw font file.
#[derive(Parser)]
struct Args {
    /// TDF file to load. Defaults to the repository's fonts/brndamgx.tdf.
    #[arg(long, value_name = "PATH")]
    font: Option<PathBuf>,

    /// Text to render.
    #[arg(long, default_value = "Hello")]
    text: String,

    /// Interpret the VGA blink bit in color fonts.
    #[arg(long, value_enum, default_value = "ignore")]
    blink: Blink,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let font_path = args
        .font
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fonts/brndamgx.tdf"));
    let fonts = match Font::all_from_path(&font_path) {
        Ok(fonts) => fonts,
        Err(error) => {
            eprintln!("{}: {error}", font_path.display());
            return ExitCode::FAILURE;
        }
    };

    let options = RenderOptions {
        blink: match args.blink {
            Blink::Ignore => BlinkMode::Ignore,
            Blink::Ansi => BlinkMode::Ansi,
            Blink::IceColor => BlinkMode::IceColor,
        },
        ..RenderOptions::default()
    };
    for (index, font) in fonts.iter().enumerate() {
        println!("{}. {}", index + 1, font.name());
        println!("{}", font.render_with(&args.text, options));
    }

    ExitCode::SUCCESS
}
