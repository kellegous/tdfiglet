use clap::Parser;
use std::{path::PathBuf, process::ExitCode};
use tdfiglet::Font;

/// Render text in every font variant in a TheDraw font file.
#[derive(Parser)]
struct Args {
    /// TDF file to load. Defaults to the repository's fonts/brndamgx.tdf.
    #[arg(long, value_name = "PATH")]
    font: Option<PathBuf>,

    /// Text to render.
    #[arg(long, default_value = "Hello")]
    text: String,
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

    for (index, font) in fonts.iter().enumerate() {
        println!("{}. {}", index + 1, font.name());
        println!("{}", font.render(&args.text));
    }

    ExitCode::SUCCESS
}
