# TheDraw 4.63 compatibility in tdfiglet

This document records the changes to the original C `tdfiglet` program and the capabilities of the Go and Rust libraries as of commit `a93cf1d`. The comparison starts at commit `f5d3fe0d659ba12f574158ce51f89df954e0d3fd`, which imported the original C implementation into this repository.

The compatibility target is the font format and glyph rendering behavior of TheDraw v4.63. The original C program already supported color bitmap fonts, ANSI and mIRC color sequences, Unicode and raw CP437 output, configurable width and justification, and random font selection. The changes below extend that foundation to the other font types and correct several rendering and parsing errors.

[tdfiglet.compat.md](tdfiglet.compat.md) contains the detailed format analysis, including the outline tables extracted from `THEDRAW.EXE` v4.63 and the test plan.

## 1. Changes to the original C implementation

### Font loading and parsing

- **Multi-font files.** A `.tdf` file can contain successive font blocks after its 20-byte file signature. The original program read one font from fixed offsets. The current loader walks 213-byte font headers and their associated glyph data, recognizing subsequent blocks by their `55 AA 00 FF` marker.
- **Correct block size.** The glyph data length is a 16-bit little-endian value. The original implementation read only its low byte and did not use it to bound glyph data. The current loader uses both bytes and limits the data to the lesser of the declared block size and the remaining file length. This also prevents a glyph from consuming bytes from the next font block.
- **Font selection.** `-n index|name` selects a font by its zero-based index or exact name within the file. The first block remains the default. An unavailable selection produces an error.
- **Font listing.** `-i` now reports the file path and each font's index, name, numeric type and spacing. It can be used without input text. The previous output showed the first font's name and character list. Font names are now read from their length-delimited field and decoded from CP437 to UTF-8 for listing and name selection.
- **All three font types.** The original loader accepted only color fonts (type 2). It now supports outline fonts (type 0), block fonts (type 1) and color fonts (type 2). Outline and block glyphs use one byte per cell, while color glyphs use character/attribute pairs.
- **Portable offset decoding.** Each of the 94 glyph offsets is now read explicitly as a little-endian 16-bit value into an aligned array. The original C code cast the file's potentially unaligned offset table directly to a `uint16_t *`, relying on native byte order.
- **Compatibility with incomplete legacy headers.** The first block is accepted without checking its block marker. A zero block size in that first block uses the remaining file as its glyph data. Subsequent blocks require the marker and a nonzero size.

### Bounds checking and memory handling

- Reject files shorter than the minimum 233-byte header before accessing header fields, and compare the full 20-byte file signature.
- Test `mmap()` against `MAP_FAILED`, the actual failure return value.
- Validate the font's type and name length before reading its metadata. A name may occupy up to 16 bytes.
- Validate defined glyph offsets against the selected font's data size, including the two-byte glyph header. The original check inadvertently used the ASCII character value in place of the glyph offset.
- Bound each glyph record by the next strictly greater defined offset or the end of the font's data. This allows multiple characters to share one record and accommodates fonts with missing glyph terminators.
- Report a truncated glyph header or a missing color attribute instead of reading past the record boundary.
- Limit cell writes to the declared glyph width. Excess columns in malformed glyph streams are consumed without writing outside the allocated row.
- Determine the actual glyph height before allocating its C cell buffer, reject heights above 255 rows, and handle zero-sized glyphs safely. Glyph buffers are subsequently padded with blank cells to the maximum height of the loaded font. This prevents shorter glyph buffers from being read beyond their allocation when rendered next to taller glyphs.
- Check allocation results before use and replace font-path `sprintf` calls with size-bounded `snprintf` calls. Unmap the font file once its glyphs have been decoded, then free the glyph buffers and font structure before normal program exit.

These changes build on the initial bounds fixes in `d881692` and the expanded compatibility decoder in `15d5ff7`.

### Glyph and outline rendering

- **Descender markers.** A bare `&` (`0x26`) immediately followed by a row separator (`0x0D`) or glyph terminator (`0x00`) marks a descender row. Skip the marker without consuming a color attribute. A literal `&` followed by an ordinary color byte is still rendered, as required for fonts such as `dolcex.tdf`.
- **Actual glyph heights.** The header's height describes the rows above the baseline. The renderer now uses the greater of that declared height and the last row containing a cell, including descenders. A final row separator alone does not add an extra row. This also corrects the original C height calculation, which read the first glyph-data byte at offset `+2` instead of the height at `+1`.
- **Baseline alignment and carriage returns.** TheDraw 4.63 draws every glyph at the current line's top, preserving the stored leading row separators. The tallest declared glyph height on the line determines the carriage-return advance, while actual glyph heights determine the visible artwork. Go, Rust and C retain both heights and render multiline input on a shared canvas, allowing the next line to overlap descenders. Ordinary spaces are transparent during overlap and solid spaces erase underlying cells. This behavior was verified by running `THEDRAW.EXE` in DOSBox-X with a synthetic font containing mixed declared and actual heights.
- **Fraktur repair.** The original Fraktur TDF used literal ampersands from Philip Menke's [1995 FIGlet font](https://github.com/patorjk/figlet.js/blob/main/fonts/Fraktur.flf) as descender markers during conversion, and several glyphs lost their original vertical placement or trailing rows. Restored the artwork for `F f g h i j k p q x y z`, including the three missing leading rows of `g`. The normal body is 12 rows, with real descenders tagged below it. Five literal ampersands are represented as `8` in the repaired TDF because the original executable treats an ampersand as a marker even when followed by a color byte.
- **Ampersand keycap repairs.** In `kevin1.tdf` and `keys.tdf`, the ampersand keycap lost its label and acquired two erroneous descender markers. The repaired glyphs use the same three-row geometry and color attributes as the percent keycap, with a literal colored ampersand at the center. Go, Rust and C support this encoding. The original DOS executable treats the literal ampersand as a reserved marker.
- **Outline styles.** Map the outline codes `@` through `O` through one of the 19 original TheDraw CP437 tables. `-o 0..18` selects a style, with style 9 as the default. Style 0 uses single lines, style 15 uses double lines, and styles 16–18 use block characters.
- **Solid spaces.** Normalize `0xF7` to ordinary space in all font types and `0xFF` to space in outline and block fonts. Outline code `O` also maps to ordinary space. Color-font `0xFF` retains its CP437 meaning (a nonbreaking space in Unicode output). Other character bytes below `0x20` are rendered as spaces, except for stream control bytes. Debug builds now use the same character normalization as release builds instead of displaying diagnostic `T` or `?` characters.
- **Block and outline colors.** These fonts use light gray foreground on black by default in the C program. `-F 0..255` supplies an ANSI 256-color foreground palette index. The font's own foreground attributes continue to determine colors in color fonts.

### VGA color attributes, alignment and output

- **ANSI background lookup.** The original code used all four high bits of the VGA attribute to index an eight-element ANSI background table, causing an out-of-bounds read when bit 7 was set. Commit `1d47566` fixed the index by masking it with `0x07`. ANSI output now ignores the blink bit by default while preserving the three-bit background color.
- **Blink and iCE color options.** `-b i` ignores bit 7 (the default), `-b b` emits ANSI SGR 5 for blinking cells, and `-b c` interprets bit 7 as background intensity, selecting ANSI bright background colors 100–107. SGR 25 turns blinking off when moving from a blinking cell to a steady cell in the same glyph row. These options affect ANSI rendering. mIRC retains its original 16-entry background palette behavior.
- **Correct justification.** The original width calculation compared the running number of display columns with the input's character count to decide whether to add spacing. The current calculation adds each rendered glyph's width and the font's spacing, matching the spaces actually emitted. This corrects right and center justification, including when input contains unsupported characters.
- **Empty glyphs.** Omit the per-glyph-row color reset for a zero-width glyph. The normal reset and spacing emitted by the surrounding renderer still apply.
- **CLI help.** Recognize `-h` explicitly in the option parser and document the new flags. Invalid outline styles, foreground palette indices and blink options produce usage output.

The original options `-f`, `-w`, `-j`, `-c`, `-e` and `-r` continue to provide font selection by file, display width, justification, color format, character encoding and random file selection respectively.

### Build and repository changes

- The macOS debug build now enables AddressSanitizer and UndefinedBehaviorSanitizer. The original Makefile appended sanitizer flags to the misspelled, unused variable `DLAGS`. The corrected `DFLAGS` uses the sanitizers supported by the macOS toolchain.
- [c-impl/README.md](c-impl/README.md) documents the current CLI and uses the local screenshot rather than an external image URL.
- The BSD 3-Clause license for the original C implementation and bundled fonts is included in [c-impl/LICENSE](c-impl/LICENSE) and [fonts/LICENSE](fonts/LICENSE).

The source changes are recorded in `1d47566` (ANSI background lookup, December 4), `d881692` (malformed glyph records, December 4), and `15d5ff7` (TheDraw v4.63 compatibility, December 22). The licensing and screenshot changes are recorded in `7b5a98d` and `fcee427`.

## 2. Go and Rust library capabilities

Both libraries expose the same font-format and rendering improvements described above through a reusable, in-process API. They also provide the following capabilities beyond the original command-line program.

| Capability | Go | Rust |
| --- | --- | --- |
| Load the first font from a file | `LoadFontFile(path)` | `Font::from_path(path)` |
| Load the first font from a reader | `LoadFont(io.Reader)` | `Font::from_reader(impl Read)` |
| Load the first font from memory | `LoadFont(bytes.NewReader(data))` | `Font::from_bytes(&data)` |
| Load every font from a file or reader | `LoadFontsFile`, `LoadFonts` | `Font::all_from_path`, `Font::all_from_reader` |
| Load every font from memory | `LoadFonts(bytes.NewReader(data))` | `Font::all_from_bytes(&data)` |
| Access a font's metadata | `Name`, `Type`, `Spacing`, `Height` | `name()`, `font_type()`, `spacing()`, `height()` |
| Render to an application string | `font.Render`, `font.RenderWith` | `font.render`, `font.render_with` |
| Render raw CP437 bytes | `EncodingASCII` in `RenderOptions` | `font.render_cp437` returns `Vec<u8>` |
| Handle font-loading failures | Go `error` return values | `Result<_, FontError>` |

Loaded fonts can be reused across rendering calls with different options without reparsing or reopening the file. The all-font loaders return fonts in file order, so callers can index them or search their metadata by name. The first-font loaders preserve their existing signatures and behavior.

Rust additionally supports loading embedded assets directly through `Font::from_bytes` and `Font::all_from_bytes`, uses a structured `FontError` enum implementing `std::error::Error`, and forbids unsafe code at the crate level. The library has no runtime dependencies outside the Rust standard library.

The Go and Rust libraries use an optional foreground palette color for outline and block fonts and can select an outline style at render time. The C program applies its selected outline style while decoding the glyphs.

### Render options

| Setting | C CLI | Go `RenderOptions` | Rust `RenderOptions` |
| --- | --- | --- | --- |
| Alignment | `-j l\|c\|r` | `Justify` | `alignment` |
| Target width | `-w n` | `Width` | `width` |
| Color format | `-c a\|m` | `Color` | `color` |
| Glyph encoding | `-e u\|a` | `Encoding` | Choice of `render_with` or `render_cp437` |
| Replacement for ANSI background zero | Fixed black | `Background` | `background` |
| Outline style | `-o 0..18` | `OutlineStyle *int` | `outline_style: usize` |
| Outline/block ANSI foreground | `-F 0..255` | `Foreground *Color` | `foreground: Option<Color>` |
| VGA bit 7 | `-b i\|b\|c` | `Blink` | `blink` |

Both libraries default to left justification, 80 columns, ANSI output, UTF-8 text, outline style 9, light gray foreground for block/outline fonts and ignored VGA blinking. Go uses zero-value options and Rust provides `RenderOptions::default()`. The libraries accept display widths beyond the C program's 8-bit width field. Go uses `Width == 0` to select the default width of 80, while Rust treats an explicitly supplied zero as zero available columns for alignment.

Go accepts a pointer to an outline-style index so that an omitted value selects style 9 and an explicit zero selects style 0. Indices outside the range are clamped to 0–18. Rust defaults to style 9 and clamps values above 18. The C CLI rejects indices outside that range.

Rust's mIRC formatter emits a two-digit background color index to prevent an immediately following digit in the glyph from being interpreted as part of the color code. Go and C retain their unpadded mIRC background codes.

### Configurable ANSI backgrounds

The original C program always rendered VGA background color zero as ANSI black (`SGR 40`). Both libraries provide additional choices for modern terminals.

| Behavior | Go | Rust |
| --- | --- | --- |
| Use the terminal's configured background (`SGR 49`, default) | `BackgroundFromTerminal()` | `Background::TerminalDefault` |
| Preserve the font's original black background (`SGR 40`) | `BackgroundFromFont()` | `Background::FontDefined` |
| Replace black with a 256-color palette index (`SGR 48;5;n`) | `BackgroundColor(ColorBlue)` or `BackgroundColor(Color(123))` | `Background::Custom(Color::Blue)` or `Background::Custom(Color::Indexed(123))` |

Nonzero VGA background colors keep their font-defined values. Bright backgrounds selected by iCE color mode take precedence over the background replacement. mIRC output is unaffected by these options. The C implementation continues to use black for ordinary background zero.

### Selecting a font from a multi-font file

For example, `fonts/brndamgx.tdf` contains seven fonts. The font `BrainDmgCyn` is at index 2.

```sh
# List fonts and select the third one by index or name.
c-impl/tdfiglet -f fonts/brndamgx.tdf -i
c-impl/tdfiglet -f fonts/brndamgx.tdf -n 2 'Hello'
c-impl/tdfiglet -f fonts/brndamgx.tdf -n BrainDmgCyn 'Hello'
```

```go
fonts, err := tdfiglet.LoadFontsFile("fonts/brndamgx.tdf")
if err != nil {
    return err
}
// This particular file is known to contain seven fonts.
output := fonts[2].Render("Hello")
```

```rust
let fonts = Font::all_from_path("fonts/brndamgx.tdf")?;
let output = fonts[2].render("Hello");
```

See the [Go README](README.md), [Rust README](rust/README.md) and [Rust multi-font example](rust/examples/multi_font.rs) for additional usage examples. The individual fields and their defaults are documented in [render.go](render.go) and [rust/src/render.rs](rust/src/render.rs).

## 3. Verification and compatibility scope

The repository contains 1,071 `.tdf` files holding 3,474 font blocks. Both libraries have tests that load the entire collection, including the 7-font BrainDmg and 15-font Nuclear bundles. The original `TDFONTS.TDF` shipped with TheDraw v4.63 contains 11 fonts (2 outline, 8 block and 1 color). Optional integration tests load all 11 fonts and compare their ANSI output against the modified C program, exercising all 19 outline styles and right justification. These tests passed with the original bundle during development.

The shared golden fixtures exercise the first font in each of the 1,071 repository files with an input covering the printable ASCII glyph range. They compare rendered UTF-8/ANSI output with the C implementation using the font-defined black background, after removing the C program's surrounding blank lines. The Go suite also compares itself directly against the built C executable for all 1,071 files. Additional regression tests cover glyph aliases, block boundaries, malformed records, descenders, literal ampersands, blink/iCE color attributes, solid spaces, and raw CP437 output.

Thirteen golden fixtures have changed since `f5d3fe0`, including corrections from the earlier ANSI-background and malformed-record fixes. They are `atlansmx`, `fraktur`, `freak-10`, `freak-11`, `freak-2`, `freak-4`, `freak-5`, `kevin1`, `kevin2`, `keys`, `metal`, `smat` and `weird`. The v4.63 compatibility commit itself updated five fixtures (`atlansmx`, `fraktur`, `kevin1`, `keys`, `smat`). The corrected descender height for an isolated comma in `metal.tdf` is covered by a dedicated test and its full-alphabet golden output was already correct at that point.

To reproduce the tests from the repository root, build the C executable before running the libraries' tests. Set `TDRAW_FONTS` to the original `TDFONTS.TDF` file to include the optional original-bundle tests.

```sh
make -C c-impl
go test ./...
cargo test --manifest-path rust/Cargo.toml
cargo clippy --manifest-path rust/Cargo.toml --all-targets
```

```sh
export TDRAW_FONTS=/path/to/TDRAW463/TDFONTS.TDF
go test ./...
cargo test --manifest-path rust/Cargo.toml
```

The golden fixtures can be regenerated with `go run ./etc/build-testdata` after building C. The fixture generator now closes each output file as soon as it has been written to avoid accumulating open files across the font corpus. A sanitized C build is available through `make -C c-impl debug` on macOS.

### Rendering scope

The font-format support covers the 94 printable ASCII character slots (`!` through `~`). The renderers skip unsupported input, including ordinary spaces, and emit a newline after every rendered row. Font spacing is applied after every rendered glyph. Unicode output maps the CP437 glyph artwork to UTF-8. The selected outline styles and optional terminal color modes are rendering features, while TheDraw's interactive drawing editor and its other file formats fall outside this font renderer's scope.

Compatibility has been established against the original v4.63 font bundle and the outline tables in the original executable, the bundled corpus, and the modified C renderer. Direct screen-output comparison against a running copy of `THEDRAW.EXE` remains unverified. Byte-for-byte parity testing across all three implementations covers the ANSI/UTF-8 configuration described above. The library background defaults, CLI blank lines and mIRC formatting differences account for other output variations.
