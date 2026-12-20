use std::{fs, io::Read, path::Path};

use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::read::GzDecoder;
use serde::Deserialize;
use tdfiglet::{Background, Font, RenderOptions};

#[derive(Deserialize)]
struct Fixture {
    font: String,
    input: String,
    expected: String,
}

#[test]
fn renders_golden_fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut fixtures: Vec<_> = fs::read_dir(root.join("testdata/golden"))
        .expect("open golden fixture directory")
        .map(|entry| entry.expect("read golden fixture directory entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    assert!(!fixtures.is_empty(), "no golden fixtures found");
    fixtures.sort();

    let mut mismatches = Vec::new();
    for path in fixtures {
        let data = fs::read(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
        let fixture: Fixture = serde_json::from_slice(&data)
            .unwrap_or_else(|err| panic!("{}: decode fixture: {err}", path.display()));
        let compressed = STANDARD
            .decode(fixture.expected)
            .unwrap_or_else(|err| panic!("{}: decode expected output: {err}", path.display()));
        let mut expected = Vec::new();
        GzDecoder::new(compressed.as_slice())
            .read_to_end(&mut expected)
            .unwrap_or_else(|err| panic!("{}: decompress expected output: {err}", path.display()));

        let font = Font::from_path(root.join("fonts").join(&fixture.font))
            .unwrap_or_else(|err| panic!("{}: load font: {err}", path.display()));
        let rendered = font.render_with(
            &fixture.input,
            RenderOptions {
                background: Background::FontDefined,
                ..RenderOptions::default()
            },
        );
        let actual = rendered
            .strip_prefix('\n')
            .unwrap_or(&rendered)
            .trim_end_matches('\n')
            .as_bytes();
        if actual != expected {
            let offset = actual
                .iter()
                .zip(&expected)
                .take_while(|(actual, expected)| actual == expected)
                .count();
            mismatches.push(format!(
                "{}: first difference at byte {offset} (got {} bytes, expected {})",
                fixture.font,
                actual.len(),
                expected.len()
            ));
        }
    }
    assert!(
        mismatches.is_empty(),
        "golden output mismatches:\n{}",
        mismatches.join("\n")
    );
}
