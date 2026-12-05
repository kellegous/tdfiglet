use std::path::Path;
use tdfiglet::{Font, FontError};

fn main() -> Result<(), FontError> {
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
    for (index, (text, name)) in samples.into_iter().enumerate() {
        let font = Font::from_path(fonts_dir.join(format!("{name}.tdf")))?;
        println!("{}: {name}", index + 1);
        println!("{}", font.render(text));
    }

    Ok(())
}
