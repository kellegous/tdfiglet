use clap::Parser;
use std::io::{self, Write};
use std::path::Path;
use tdfiglet::{Font, RenderOptions};

#[derive(Parser)]
struct Args {
    /// Emit raw CP437 glyph bytes.
    #[arg(long)]
    cp437: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let samples = [
        ("one", "brndamgx"),
        ("two", "ticcol"),
        ("three", "tiny"),
        ("four", "neon"),
        ("five", "traces"),
        ("six", "graffiti"),
        ("seven", "blcktrnc"),
        ("eight", "demonic"),
        ("nine", "juicex"),
        ("ten", "ghostx"),
        ("eleven", "celertyx"),
        ("twelve", "greenie"),
        ("thirteen", "hacker2"),
        ("fourteen", "inspectx"),
        ("fifteen", "speedway"),
        ("sixteen", "acidx"),
        ("seventeen", "revisiox"),
        ("eighteen", "roundx"),
        ("nineteen", "euphorix"),
        ("twenty", "vibrntsx"),
    ];

    let fonts_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
    let mut stdout = io::stdout().lock();
    for (index, (text, name)) in samples.into_iter().enumerate() {
        let font = Font::from_path(fonts_dir.join(format!("{name}.tdf")))?;
        writeln!(stdout, "{}: {name}", index + 1)?;
        if args.cp437 {
            stdout.write_all(&font.render_cp437(text, RenderOptions::default()))?;
            writeln!(stdout)?;
        } else {
            writeln!(stdout, "{}", font.render(text))?;
        }
    }

    Ok(())
}
