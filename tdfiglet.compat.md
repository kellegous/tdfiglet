# `tdfiglet` Compatibility Guide for TheDraw v4.63 (`THEDRAW.EXE` / `TDFONTS.EXE`)

This document specifies all changes required across the **three `tdfiglet` implementations**—C (`c-impl/tdfiglet.c`), Go (`font.go`, `render.go`), and Rust (`rust/src/font.rs`, `rust/src/render.rs`, `rust/src/lib.rs`)—to achieve full compatibility with original TheDraw v4.63 `.tdf` files produced by `TDFONTS.EXE` and rendered by `THEDRAW.EXE`.

All binary details below were verified directly against:
- Original TheDraw v4.63 binaries and docs (`THEDRAW.EXE`, `TDFONTS.EXE`, `TDFONTS.TDF`, `THEDRAW.DOC`)
- All 1,071 `.tdf` files in `fonts/` (containing 3,474 font blocks in total)
- All three current implementations in `tdfiglet`

---

## 1. Repository & Parity Overview

### Files to Modify
- **C implementation:** `c-impl/tdfiglet.c` (built via `make -C c-impl`)
- **Go implementation:** `font.go`, `render.go`, `tdfiglet_test.go` (tested via `go test ./...`)
- **Rust implementation:** `rust/src/font.rs`, `rust/src/render.rs`, `rust/src/lib.rs`, `rust/tests/rendering.rs`, `rust/tests/golden.rs` (tested via `cargo test --manifest-path rust/Cargo.toml`)
- **Golden fixture generator & fixtures:** `etc/build-testdata/main.go`, `testdata/golden/*.json`

### Cross-Implementation Parity Invariant
`tdfiglet_test.go` (`TestCompareCImplementation` and `TestRenderGolden`) and `rust/tests/golden.rs` (`renders_golden_fixtures`) assert **byte-for-byte identical ANSI/Unicode output** across C, Go, and Rust for all 1,071 fonts in `fonts/` when rendering with `BackgroundFromFont` (`;40m`), left alignment, width 80, ANSI colors, and Unicode encoding.

**Order of operations matters:** Update C, Go, and Rust together, rebuild `c-impl/tdfiglet`, regenerate `testdata/golden/*.json` with `etc/build-testdata`, and verify all Go and Rust tests pass.

---

## 2. Authoritative TheDraw v4.63 `.tdf` Format Specification

### 2.1 File Container & Multi-Font Chaining
A `.tdf` file is a **database of one or more font blocks** concatenated sequentially:

| Offset (from file start) | Size | Description |
|---|---:|---|
| `0..19` | 20 B | File magic: `"\x13TheDraw FONTS file\x1a"` (`0x13` = Pascal length 19; `0x1A` = DOS `Ctrl-Z` EOF) |
| `20..` | variable | One or more consecutive **Font Blocks** |

Each **Font Block** starts at `pos` (first block at `pos = 20`) and consists of a **213-byte block header** followed by **`blocksize` bytes** of glyph data:

| Offset (from `pos`) | Offset (block #0, from file start) | Size | Type | Description |
|---:|---:|---:|---|---|
| `0..3` | `20..23` | 4 B | magic | Block marker: `0x55 0xAA 0x00 0xFF` |
| `4` | `24` | 1 B | `uint8` | `nameLen` (`0..12`, clamped/validated against `16`-byte field) |
| `5..20` | `25..40` | 16 B | `[16]byte` | Font name (CP437 bytes, zero-padded; `TDFONTS.EXE` limits names to 12 chars + 4 reserved zero bytes) |
| `21` | `41` | 1 B | `uint8` | `fontType`: `0` = Outline, `1` = Block, `2` = Color |
| `22` | `42` | 1 B | `uint8` | `spacing`: inter-character spacing in columns (`0..40`) |
| `23..24` | `43..44` | 2 B | `uint16` LE | `blocksize`: length in bytes of the glyph data section that follows the offset table |
| `25..212` | `45..232` | 188 B | `[94]uint16` LE | Character offset table for ASCII `'!'` (`0x21`) through `'~'` (`0x7E`), relative to `pos + 213`. `0xFFFF` means glyph is undefined. |
| `213..213+blocksize-1` | `233..233+blocksize-1` | `blocksize` B | `[]byte` | Packed glyph data block |

The next font block (if any) starts immediately at:
```text
next_pos = pos + 213 + blocksize
```
Stop iterating when `next_pos >= len(raw)` or `raw[next_pos : next_pos+4] != "\x55\xAA\x00\xFF"`.

> **Corpus fact:** Of the 1,071 `.tdf` files in `fonts/`, **550** contain multiple font blocks (3,474 font blocks total; up to 15 colorways per file in `nuklearx.tdf`, 12 in `font84x.tdf`, 7 in `brndamgx.tdf`). `TDFONTS.TDF` from TheDraw v4.63 contains 11 fonts across all three font types (2 Outline, 8 Block, 1 Color).

### 2.2 Glyph Slice Bounding
For each defined character index `i` (`offsets[i] != 0xFFFF`):
- `start = offsets[i]` (must satisfy `start + 2 <= len(data)`, where `data = raw[pos+213 : min(len(raw), pos+213+blocksize)]`).
- `end = min({ offsets[j] | offsets[j] != 0xFFFF && offsets[j] > start } ∪ { len(data) })`.
- Note: Multiple character slots may alias the **exact same offset** (e.g., `freak-2.tdf` aliases `g`/`G` and `@`/`&`/`|`, `freak-10.tdf` aliases 9 punctuation slots to offset `1227`). Because `end` uses strict `>` (`offsets[j] > start`), aliased slots share the same non-empty slice `[start, end)`.
- Bounding `data` by `blocksize` prevents the final glyph of block `k` from bleeding into block `k+1`'s `55 AA 00 FF` marker if a glyph lacks a trailing `0x00`.

### 2.3 Glyph Record Format & Reserved Control Characters
Every glyph slice begins with a 2-byte header:
- `slice[0]`: `width` (`uint8`) — glyph width in columns
- `slice[1]`: `baselineHeight` (`uint8`) — declared height **above the baseline** (i.e., rows *not* marked with `&`; see §2.4!)
- `slice[2..]`: variable-length stream ending at `0x00` or `end`.

#### The Three Font Types

1. **Type `2` — Color Font:**
   - `0x00`: End of glyph.
   - `0x0D` (`\r`): End of row (1 byte, **no color byte**); increments `row`, resets `col = 0`.
   - `0x26` (`&`) **when immediately followed by `0x0D` or `0x00`**: **Descender line marker** (1 byte, **no color byte**; see §2.4). Skip this byte so the following `0x0D` or `0x00` is processed normally!
   - Any other byte `ch` (including `0x26` when NOT followed by `0x0D` or `0x00`): Consumes a **2-byte pair `(ch, color)`**.
     - `ch` is a CP437 byte (`< 0x20` → `' '`; `0xF7` solid space → `' '`, see §2.5).
     - `color` is an 8-bit IBM VGA text-mode attribute (`fg = color & 0x0F`, `bg = (color >> 4) & 0x07`, `blink = (color & 0x80) != 0`).

2. **Type `1` — Block Font:**
   - **1 byte per cell** (no color bytes in the stream).
   - `0x00`: End of glyph.
   - `0x0D` (`\r`): End of row; increments `row`, resets `col = 0`.
   - `0x26` (`&`) **when immediately followed by `0x0D` or `0x00`**: Descender line marker; skip.
   - Any other byte `ch`: Single CP437 cell character (`< 0x20` → `' '`; `0xF7` or `0xFF` solid space → `' '`). Colored using a caller-specified foreground/background color (defaulting to terminal default or bright white on default background).

3. **Type `0` — Outline Font:**
   - **1 byte per cell** (no color bytes in the stream).
   - `0x00`: End of glyph.
   - `0x0D` (`\r`): End of row; increments `row`, resets `col = 0`.
   - `0x26` (`&`) **when immediately followed by `0x0D` or `0x00`**: Descender line marker; skip.
   - `0x40..0x4F` (`'@'` through `'O'`): Structural outline code mapped through one of **TheDraw's 19 official Outline Style tables** (see §2.6).
     - `'@'` (`0x40`) = transparent background space (`0x20`).
     - `'A'..'N'` (`0x41..0x4E`) = the 14 outline line/corner/junction roles.
     - `'O'` (`0x4F`) = interior solid space (`0xFF` in table, rendered as `' '`).
   - Any other byte: treated as literal CP437 (`< 0x20` → `' '`).

### 2.4 Descender Line Marker (`0x26` / `&`) & Height Semantics
Per `THEDRAW.DOC` (page 114, *RESERVED CHARACTERS*):
- In `TDFONTS.EXE`, `&` (`0x26`) marks descender lines (typically on `$ , ; _ Q g j p q y`).
- When `TDFONTS.EXE` encodes a glyph, **lines marked with `&` are excluded from the glyph header's `height` byte (`slice[1]`)**, and each descender line ends with a bare single byte `0x26` immediately before `0x0D` (or `0x00` on the final line).
- **Why lookahead (`next == 0x0D || next == 0x00`) is required:**
  - Four color font files in `fonts/` use bare `0x26` before `0x0D`/`0x00`:
    - `metal.tdf` (`,`, `;`) — intentional descenders
    - `smat.tdf` (`$`, `,`, `Q`, `q`) — intentional descenders
    - `atlansmx.tdf` (`Q`, `q`) — intentional descenders
    - `fraktur.tdf` — the original conversion marked literal ampersands in `g`, `i`, `k`, and `x`. The repaired file tags actual descenders beneath the 12-row body.
  - The color font `dolcex.tdf` contains 8 literal `&` cells paired with real color bytes (neither `0x0D` nor `0x00`). The repaired `kevin1.tdf` and `keys.tdf` each encode a centered literal ampersand with attribute `0x1F`, restoring the three-row keycap. Checking `ch == 0x26 && hasNext && (next == 0x0D || next == 0x00)` handles **both** cases cleanly without corrupting literal ampersands.
- **Actual height calculation (CRITICAL):**
  - Because `slice[1]` excludes descender rows, the true row count of a glyph is:
    ```text
    actualHeight = max(declaredHeight, maxRowSeen + 1)
    ```
    (If the stream has no tokens at all, `actualHeight = declaredHeight`.)
  - Example: repaired `fraktur.tdf`'s `'g'` declares `width = 11, height = 12`, yet encodes **15 rows** (`row = 0..14`). `smat.tdf`'s `'Q'` declares `height = 5`, yet encodes **6 rows**.
  - **Two-pass or dynamic allocation is required:** You must compute each glyph's `actualHeight` (and therefore `Font.Height = max(glyph.actualHeight)`) *before* allocating fixed `width * Font.Height` cell buffers, OR parse each glyph into dynamically grown rows and then pad all glyphs to `Font.Height`.
  - `Glyph.Height` MUST store `actualHeight` (not just `slice[1]`), because `renderString` / `render_bytes` computes `maxHeight = max(g.Height)` over the rendered string's glyphs. If `Glyph.Height` remained `slice[1]`, rendering `"g"` in `fraktur.tdf` or `"Q"` in `smat.tdf` alone would clip off every descender row.
  - **Baseline alignment and carriage returns:** `THEDRAW.EXE` 4.63 was tested directly in DOSBox-X. Glyphs start at row 0 relative to the current line, regardless of their declared height. Retain the declared height independently of the actual height and advance a carriage return by the maximum declared height of the glyphs on that line. Draw subsequent lines over the existing canvas, preserving descenders through transparent spaces and overwriting them with solid spaces or visible glyph cells. See [463-compat.md](463-compat.md) for the Fraktur font repair.

### 2.5 Solid Space Normalization (`0xF7` and `0xFF`)
- `THEDRAW.DOC` (page 114) documents `0xF7` (`≈` in CP437) as the solid/opaque space character entered with `Shift-Space` in `TDFONTS.EXE`.
- `TDFONTS.TDF` (`ThickOutline` type 1, and all 19 Outline tables' `'O'` entry) stores `0xFF` (CP437 NBSP `\u00A0`) for solid spaces.
- When rendering to modern terminals, normalize `0xF7` → `0x20` (`' '`) in Block/Outline fonts (and optionally Color fonts—0 fonts in `fonts/` use `0xF7` as `≈`). Keep `0xFF` either as `' '` or `\u00A0` consistently across C/Go/Rust (note: `iconv("UTF-8", "CP437")` and Go/Rust CP437 tables already decode `0xFF` as U+00A0 `\u00a0`; keep `0xFF` → `\u00a0` in color fonts so existing golden fixtures like `freak-10`'s `@` don't churn unnecessarily, and map `'O'` in outline styles to `' '` `0x20`!).

### 2.6 Official Outline Font Style Tables (Extracted Verbatim from `THEDRAW.EXE`)
In `THEDRAW.EXE` v4.63 (file offsets `0x2300A..0x23139`), there are **19** 16-byte tables mapping bytes `0x40..0x4F` (`'@'` through `'O'`) to CP437 bytes. Index `9` (`0x2309A`, 0-based) is the default style used by `TDFONTS.EXE` (`0x06FFA`).

Index `0` (`'@'`) is always `0x20` (`' '`). Index `15` (`'O'`) is `0xFF` in the binary (render as `' '` `0x20` for clean terminal output).

```text
Style  0 (all single):       {0x20, 0xC4, 0xC4, 0xB3, 0xB3, 0xDA, 0xBF, 0xDA, 0xBF, 0xC0, 0xD9, 0xC0, 0xD9, 0xB4, 0xC3, 0x20}
Style  1 (top dbl):          {0x20, 0xCD, 0xC4, 0xB3, 0xB3, 0xD5, 0xB8, 0xDA, 0xBF, 0xD4, 0xBE, 0xC0, 0xD9, 0xB5, 0xC3, 0x20}
Style  2 (bot dbl):          {0x20, 0xC4, 0xCD, 0xB3, 0xB3, 0xDA, 0xBF, 0xD5, 0xB8, 0xC0, 0xD9, 0xD4, 0xBE, 0xB4, 0xC6, 0x20}
Style  3 (horiz dbl):        {0x20, 0xCD, 0xCD, 0xB3, 0xB3, 0xD5, 0xB8, 0xD5, 0xB8, 0xD4, 0xBE, 0xD4, 0xBE, 0xB5, 0xC6, 0x20}
Style  4 (left dbl):         {0x20, 0xC4, 0xC4, 0xBA, 0xB3, 0xD6, 0xBF, 0xDA, 0xB7, 0xC0, 0xBD, 0xD3, 0xD9, 0xB6, 0xC3, 0x20}
Style  5 (top+left dbl):     {0x20, 0xCD, 0xC4, 0xBA, 0xB3, 0xC9, 0xB8, 0xDA, 0xB7, 0xD4, 0xBC, 0xD3, 0xD9, 0xB9, 0xC3, 0x20}
Style  6 (bot+left dbl):     {0x20, 0xC4, 0xCD, 0xBA, 0xB3, 0xD6, 0xBF, 0xD5, 0xBB, 0xC0, 0xBD, 0xC8, 0xBE, 0xB6, 0xC6, 0x20}
Style  7 (top+bot+left dbl): {0x20, 0xCD, 0xCD, 0xBA, 0xB3, 0xC9, 0xB8, 0xD5, 0xBB, 0xD4, 0xBC, 0xC8, 0xBE, 0xB9, 0xC6, 0x20}
Style  8 (right dbl):        {0x20, 0xC4, 0xC4, 0xB3, 0xBA, 0xDA, 0xB7, 0xD6, 0xBF, 0xD3, 0xD9, 0xC0, 0xBD, 0xB4, 0xC7, 0x20}
Style  9 (DEFAULT top+rt):   {0x20, 0xCD, 0xC4, 0xB3, 0xBA, 0xD5, 0xBB, 0xD6, 0xBF, 0xC8, 0xBE, 0xC0, 0xBD, 0xB5, 0xC7, 0x20}
Style 10 (bot+right dbl):    {0x20, 0xC4, 0xCD, 0xB3, 0xBA, 0xDA, 0xB7, 0xC9, 0xB8, 0xD3, 0xD9, 0xD4, 0xBC, 0xB4, 0xCC, 0x20}
Style 11 (top+bot+rt dbl):   {0x20, 0xCD, 0xCD, 0xB3, 0xBA, 0xD5, 0xBB, 0xC9, 0xB8, 0xC8, 0xBE, 0xD4, 0xBC, 0xB5, 0xCC, 0x20}
Style 12 (vert dbl):         {0x20, 0xC4, 0xC4, 0xBA, 0xBA, 0xD6, 0xB7, 0xD6, 0xB7, 0xD3, 0xBD, 0xD3, 0xBD, 0xB6, 0xC7, 0x20}
Style 13 (top+vert dbl):     {0x20, 0xCD, 0xC4, 0xBA, 0xBA, 0xC9, 0xBB, 0xD6, 0xB7, 0xC8, 0xBC, 0xD3, 0xBD, 0xB9, 0xC7, 0x20}
Style 14 (bot+vert dbl):     {0x20, 0xC4, 0xCD, 0xBA, 0xBA, 0xD6, 0xB7, 0xC9, 0xBB, 0xD3, 0xBD, 0xC8, 0xBC, 0xB6, 0xCC, 0x20}
Style 15 (all double):       {0x20, 0xCD, 0xCD, 0xBA, 0xBA, 0xC9, 0xBB, 0xC9, 0xBB, 0xC8, 0xBC, 0xC8, 0xBC, 0xB9, 0xCC, 0x20}
Style 16 (block lower):      {0x20, 0xDC, 0xDC, 0xDB, 0xDB, 0xDC, 0xDC, 0xDC, 0xDC, 0xDB, 0xDB, 0xDB, 0xDB, 0xDB, 0xDB, 0x20}
Style 17 (block upper):      {0x20, 0xDF, 0xDF, 0xDB, 0xDB, 0xDB, 0xDB, 0xDB, 0xDB, 0xDF, 0xDF, 0xDF, 0xDF, 0xDB, 0xDB, 0x20}
Style 18 (block half):       {0x20, 0xDF, 0xDC, 0xDE, 0xDD, 0xDE, 0xDD, 0xDC, 0xDC, 0xDF, 0xDF, 0xDE, 0xDD, 0xDB, 0xDB, 0x20}
```

### 2.7 VGA Bit 7 (`0x80`) — Blink vs. iCE Color
In Color (`type 2`) fonts, bit 7 (`color & 0x80`) is the IBM VGA hardware blink flag (used on hidden artist/BBS credit glyphs in `freak-2`, `freak-4`, `freak-5`, `freak-10`, `freak-11`, `kevin2`, `metal`, `smat`, and `weird`).
- **Default behavior (preserve backward compatibility):** Mask `bg = (color >> 4) & 0x07` and ignore bit 7 so existing output doesn't flash unexpectedly in modern terminals.
- **Optional compatibility modes (opt-in via render options / CLI flag):**
  - `BlinkModeIgnore` / `BlinkMode::Ignore` (default): current behavior (`\x1b[fg;bgm` with `bg & 0x07`).
  - `BlinkModeBlink` / `BlinkMode::Blink`: when `(color & 0x80) != 0`, emit SGR `5` (`\x1b[5;fg;bgm`).
  - `BlinkModeIceColor` / `BlinkMode::IceColor`: when `(color & 0x80) != 0`, map `bg` (`8..15`) to ANSI bright background codes `[100, 104, 102, 106, 101, 105, 103, 107]` (using VGA BGR→RGB order).

---

## 3. Concrete Implementation Changes

Apply the following five changes across **all three** implementations.

---

### Change A: Fix `blocksize` & Add Multi-Font `.tdf` Loading

#### C (`c-impl/tdfiglet.c`)
1. **Fix `blocksize` parsing bug** (currently `font->blocksize = (uint16_t)map[43];` at line 364—this truncates to 1 byte!):
   ```c
   uint16_t blocksize = (uint16_t)hdr[23] | ((uint16_t)hdr[24] << 8);
   ```
   Bound each font block's `data_size` to `min(remaining_bytes, (size_t)blocksize)`.
2. **Add multi-font iteration and selection:**
   - Walk blocks starting at `pos = 20` while `pos + 213 <= file_len` and `memcmp(map + pos, "\x55\xaa\x00\xff", 4) == 0`.
   - Advance `pos += 213 + blocksize`.
   - Add a `-n <index|name>` CLI flag (default `0`, first font) to select a font within a multi-font `.tdf` file, and update `-i` (`opt.info`) to list all fonts in the file (index, name respecting `namelen`, type, spacing).
   - Fix `printf("font: %.*s\n", font->namelen, font->name);` (currently uses `%s` on an unterminated byte slice).

#### Go (`font.go`)
1. Add a constant `fontMarker = "\x55\xaa\x00\xff"` and `blockHeaderSize = 213`.
2. Add exported multi-font loaders while preserving existing `LoadFont` / `LoadFontFile` (which return the first font block, `fonts[0]`):
   ```go
   func LoadFontsFile(path string) ([]*Font, error)
   func LoadFonts(r io.Reader) ([]*Font, error)
   ```
3. In `parseFonts(raw []byte) ([]*Font, error)`:
   - Validate `len(raw) >= 20` and `bytesHasPrefix(raw, fontMagic)`.
   - Loop from `pos := 20`:
     - Break if `pos + blockHeaderSize > len(raw)` or `!bytesHasPrefix(raw[pos:], fontMarker)` (return an error if `len(fonts) == 0` so truncated/malformed single-font files still fail cleanly).
     - Parse `blockSize := int(binary.LittleEndian.Uint16(hdr[23:25]))`.
     - Slice `dataEnd := min(len(raw), pos + blockHeaderSize + blockSize)` and `data := raw[pos+blockHeaderSize : dataEnd]`.
     - Parse the font block and append to `fonts`.
     - Advance `pos = dataEnd`.
4. Note on `test_font()` / synthetic single-font files where `blocksize == 0`:
   - Some minimal synthetic test fonts leave `bytes[43..44] == 0x00 0x00` and `bytes[20..23] == 0x00 0x00 0x00 0x00`!
   - **Compatibility rule for block #0:** For the first block (`pos == 20`), do **not** require `55 AA 00 FF` (synthetic test fixtures in `rust/tests/rendering.rs` zero-fill `bytes[20..24]`), and if `blockSize == 0`, fall back to `data = raw[233:]` and stop after block #0. For subsequent blocks (`pos > 20`), require `55 AA 00 FF` and `blockSize > 0`.

#### Rust (`rust/src/font.rs`, `rust/src/lib.rs`)
1. Mirror Go's exact behavior:
   - Keep `Font::from_path`, `Font::from_reader`, `Font::from_bytes` returning the first font (`Ok(fonts.into_iter().next()...)`).
   - Add `Font::all_from_path`, `Font::all_from_reader`, `Font::all_from_bytes` returning `Result<Vec<Font>, FontError>`.
   - Apply the same block-#0 fallback when `block_size == 0` so existing unit tests in `rust/tests/rendering.rs` (`test_font()`) continue to pass unchanged.

---

### Change B: Descender Marker (`0x26`) & Actual Glyph Height

Apply this exact algorithm to **C (`readchar` / `loadfont`)**, **Go (`parseFont` / `readGlyph`)**, and **Rust (`Font::from_bytes` / `Glyph::parse`)**:

1. **Decoding rule for `0x26` (`&`) inside glyph streams:**
   - **Type `2` (Color):**
     ```go
     if ch == '&' && len(p) > 0 && (p[0] == '\r' || p[0] == 0) {
         continue
     }
     ```
   - **Type `0` (Outline) and Type `1` (Block):**
     ```go
     if ch == '&' && len(p) > 0 && (p[0] == '\r' || p[0] == 0) {
         continue
     }
     ```
     (Check `ch == 0x00` → break, `ch == 0x0D` → `row++; col = 0; continue`, `ch == '&' && next in {0x0D, 0x00}` → `continue`, then read cell.)
2. **Dynamic row sizing & height calculation:**
   - Do **not** assume `glyph.Height == data[start+1]` or that `Font.Height == max(data[start+1])`.
   - Instead, decode each glyph's rows first (or run a quick pre-scan of each glyph slice to compute `actualRows`):
     - Track `row` starting at `0`, incrementing on every `0x0D` (after skipping `0x26` descender markers).
     - Track whether any cell was written on `row` (or simply `actualHeight = max(declaredHeight, row + 1)` — wait: check trailing `0x0D` before `0x00`!).
     - **Edge case check for trailing `0x0D` before `0x00`:** If a glyph ends with `0x0D 0x00` (a trailing carriage return right before EOF with no cells written on that final empty row), `actualHeight` should be `max(declaredHeight, lastRowWithCellsOrNonTrailing + 1)`. Concretely: track `maxRow := 0`; whenever a cell is written at `row` (before `col` overflow clipping or within `col < width`), set `if row+1 > maxRow { maxRow = row + 1 }`; then `glyphHeight = max(declaredHeight, maxRow)`.
       - Verify on repaired `fraktur.tdf` `'g'`: `declaredHeight = 12`, cells written on `row = 3..14` → `maxRow = 15` → `glyphHeight = 15`.
       - Verify on `smat.tdf` `'Q'`: `declaredHeight = 5`, cells written on `row = 0..5` → `maxRow = 6` → `glyphHeight = 6`.
       - Verify on blank/space-like glyphs: `maxRow = 0` → `glyphHeight = declaredHeight`.
   - Set `Font.Height = max(glyph.Height)` across all defined glyphs, and ensure every glyph's `Cells` buffer has `width * Font.Height` cells (pre-filled with blank spaces `(' ', 0)`).
   - Keep `col < width` bounds check in C, Go, and Rust (already present in all three since commit `d881692`).

---

### Change C: Support Font Types `0` (Outline) and `1` (Block)

#### Data Model Updates
- **Go (`font.go`):**
  ```go
  type FontType uint8

  const (
      FontTypeOutline FontType = 0
      FontTypeBlock   FontType = 1
      FontTypeColor   FontType = 2
  )
  ```
  Add `Type FontType` to `Font`. For Block and Outline fonts, store the decoded glyph bytes in `Glyph.Cells` with a sentinel/default color (e.g., `Color: 0x07` light gray on black, or `hasColor = (font.Type == FontTypeColor)` so Block/Outline glyphs can be colored at render time without losing the Outline code bytes `'@'..'O'`!).
  **Recommended design (cleanest for Outline styles):**
  - Store `Cells` identically for all 3 font types (`Cell{Ch byte, Color uint8}`).
  - For `FontTypeOutline`: store the raw outline code byte (`0x40..0x4F`) in `Cell.Ch` during parsing, and map through `outlineStyles[opt.OutlineStyle][ch - 0x40]` during rendering! That way the caller can switch among all 19 outline styles at render time without re-parsing the font.
  - For `FontTypeBlock`: store the CP437 byte in `Cell.Ch` (normalizing `0xF7` → `' '`), with `Cell.Color = 0`.
  - For `FontTypeColor`: unchanged (`Cell.Ch` = CP437 byte, `Cell.Color` = VGA attribute byte).

- **Rust (`rust/src/font.rs`, `rust/src/render.rs`, `rust/src/lib.rs`):**
  - Add `#[derive(Clone, Copy, Debug, Eq, PartialEq)] pub enum FontType { Outline, Block, Color }` and `pub fn font_type(&self) -> FontType` on `Font`.
  - Add `pub outline_style: usize` (default `9`, clamped/validated to `0..19`) and `pub foreground: Option<Color>` (used for Outline/Block fonts; defaults to terminal default / bright white when `None`) to `RenderOptions`.

- **C (`c-impl/tdfiglet.c`):**
  - Accept `OUTLN_FNT` (`0`), `BLOCK_FNT` (`1`), and `COLOR_FNT` (`2`) in `loadfont`.
  - Add CLI flag `-o <0..18>` for outline style (default `9`).
  - In `readchar`:
    - For `COLOR_FNT`: existing 2-byte `(ch, color)` loop + `0x26` descender marker check.
    - For `BLOCK_FNT`: 1-byte `ch` loop + `0x26` check + `0xF7` → `' '`, `color = 0x07` (or flag no-color).
    - For `OUTLN_FNT`: 1-byte `ch` loop + `0x26` check + map `0x40..0x4F` through `outline_styles[opt.outline_style][ch - 0x40]`, `color = 0x07`.

- **Rendering color for Type `0` and Type `1` fonts:**
  - When rendering `FontTypeBlock` or `FontTypeOutline`:
    - If no explicit foreground/background color override is configured, either emit no SGR foreground color (using terminal default foreground/background) or use a consistent default across C, Go, and Rust—**pick one rule and enforce it identically across all three** (recommended: default to terminal foreground + configured `Background`, i.e., emit no SGR sequence when `Background` is `TerminalDefault` and no foreground is set, or emit `\x1b[39;40m` / `\x1b[37;40m` if matching C's `0x07` color byte). Document the exact choice in Go/Rust doc comments and test it across C, Go, and Rust.

---

### Change D: Optional VGA Bit-7 (`0x80`) Blink / iCE Color Support

1. **Go (`render.go`):**
   ```go
   type BlinkMode int

   const (
       BlinkIgnore   BlinkMode = iota // default: mask bg & 0x07 (current behavior)
       BlinkANSI                      // emit SGR 5 (\x1b[5;fg;bgm) when color&0x80 != 0
       BlinkIceColor                  // map bg 8..15 to bright ANSI bg 100..107
   )
   ```
   Add `Blink BlinkMode` to `RenderOptions` (zero value = `BlinkIgnore`, preserving 100% backward compatibility).
   Bright ANSI background table (VGA BGR→RGB order):
   ```go
   bgBrightANSI = [8]int{100, 104, 102, 106, 101, 105, 103, 107}
   ```
   In `colorSeq`:
   - `BlinkIgnore`: unchanged.
   - `BlinkANSI`: if `(color & 0x80) != 0`, prepend `5;` to the SGR sequence (`\x1b[5;%d;%sm`).
   - `BlinkIceColor`: if `(color & 0x80) != 0`, use `bgBrightANSI[bg&0x07]` (note: `bg = 8` is dark gray `100`, NOT `BackgroundFromTerminal` `49`!).

2. **Rust (`rust/src/render.rs`, `rust/src/lib.rs`):**
   - Add `#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)] pub enum BlinkMode { #[default] Ignore, Ansi, IceColor }` and `pub blink: BlinkMode` to `RenderOptions` (default `BlinkMode::Ignore`).
   - Use identical `ANSI_BRIGHT_BACKGROUND: [u8; 8] = [100, 104, 102, 106, 101, 105, 103, 107]`.

3. **C (`c-impl/tdfiglet.c`):**
   - Add CLI flag `-b i|b|c` (ignore / blink / iCE color; default `i`).
   - Update `printcolor` to mirror Go/Rust identically.

---

### Change E: Note on Pre-existing `lineWidth` Bug in C and Go

While auditing `c-impl/tdfiglet.c` (lines 601–603) and `render.go` (lines 186–188), note a pre-existing width calculation discrepancy vs. Rust (`rust/src/render.rs` line 138):
- C and Go currently compute:
  ```go
  lineWidth += int(g.Width)
  if lineWidth+1 < length {
      lineWidth += int(font.Spacing)
  }
  ```
  (`lineWidth` in columns is mistakenly compared against `length` in characters, causing Center/Right justification padding to diverge from Rust.)
- Rust computes:
  ```rust
  let width = glyphs.iter().map(|glyph| glyph.width + self.spacing).sum();
  ```
- **Action:** Check whether aligning C and Go's `lineWidth` to match Rust (or `sum(g.Width + spacing)`) breaks any golden fixtures (golden fixtures use Left alignment where `padding == 0`, so it will NOT break golden fixtures, and will make Center/Right alignment consistent across all three implementations!).

---

## 4. Test & Verification Plan

### 4.1 Regenerating Golden Fixtures
Because Change B (`0x26` descender markers + actual glyph heights) fixes output for 6 existing fonts in `fonts/`, regenerate golden fixtures after updating `c-impl/tdfiglet.c`, Go, and Rust:

```bash
make -C c-impl
go run ./etc/build-testdata
```

Verify via `git diff --stat testdata/golden/` that **only** the 6 fonts with `0x26` descender markers changed:
- `testdata/golden/atlansmx.json`
- `testdata/golden/fraktur.json`
- `testdata/golden/kevin1.json`
- `testdata/golden/keys.json`
- `testdata/golden/metal.json`
- `testdata/golden/smat.json`

If any of the other 1,065 golden fixtures changed, stop and investigate—it indicates an unintended regression (for example, failing to check lookahead on `dolcex.tdf` or accidentally altering `0xFF` decoding).

### 4.2 Run Existing Full Suites
```bash
go test -v ./...
cargo test --manifest-path rust/Cargo.toml
```
Both `TestCompareCImplementation` (1,071 fonts live against `c-impl/tdfiglet`) and `TestRenderGolden` / `renders_golden_fixtures` (1,071 gzipped full-ASCII fixtures) must pass with zero mismatches.

### 4.3 New Unit & Integration Tests to Add (Go & Rust)

1. **Descender marker & height tests:**
   - `fraktur.tdf` `'g'`: `Glyph.Height == 15`, the artwork begins at row 3, and the final three rows are tagged descenders.
   - `fraktur.tdf` `'i'`, `'k'`, `'x'`: render full heights (`12`, `12`, `11`) with no stray `&`.
   - Repaired `kevin1.tdf` and `keys.tdf`: `'&'` declares and renders three rows (`┌───┐`, `│ & │`, `└───┘`), with the same colors and carriage-return advance as the percent keycap.
   - `smat.tdf` `'Q'` and `metal.tdf` `','`: descender row renders when rendering `"Q"` or `","` alone.
   - `dolcex.tdf`: literal `&` cells with normal color bytes remain intact (regression test for lookahead).

2. **Multi-font bundle tests:**
   - `brndamgx.tdf`: `LoadFontsFile` / `Font::all_from_path` returns **7** fonts (`BrainDmgBlu`, `BrainDmgBrn`, `BrainDmgCyn`, `BrainDmgGrn`, `BrainDmgOrg`, `BrainDmgPpl`, `BrainDmgRed`).
   - `nuklearx.tdf`: returns **15** fonts.
   - Single-font file (e.g. `ticcol.tdf`): returns **1** font matching `LoadFontFile` / `Font::from_path`.
   - `blocksize` boundary test: synthetic 2-font buffer where font #0's last glyph omits `0x00`—verify font #0 stops cleanly at `blocksize` without reading font #1's `55 AA 00 FF` header.

3. **Outline (`type 0`) & Block (`type 1`) tests:**
   - Synthetic Outline (`type 0`) glyph using `'@'..'O'` and `'&'` descender marker: verify default Style `9` produces `╒══════╗` / `└─╜` box drawing, Style `0` produces single lines `┌──────┐`, Style `15` produces double lines `╔══════╗`, and `'O'` renders as space `' '`.
   - Synthetic Block (`type 1`) glyph containing `0xF7` solid space and `0x26` descender marker: verify `0xF7` renders as `' '` and descender row renders cleanly.
   - If `TDFONTS.TDF` is available locally during development, manually smoke-test loading all 11 fonts from it (`2` Outline, `8` Block, `1` Color) across C, Go, and Rust.

4. **Bit-7 blink / iCE color tests:**
   - Load `freak-2.tdf` and render `"@"`:
     - `BlinkIgnore`: contains `\x1b[32;49m` (or `40m` with `BackgroundFromFont`), no `\x1b[5;` and no `;100m`.
     - `BlinkANSI`: contains `\x1b[5;32;` on blinking cells (`0x82`) and omits `5;` on non-blinking cells (`0x0F`).
     - `BlinkIceColor`: contains `;100m` (dark gray bright background) for `0x82` cells, unaffected by `BackgroundFromTerminal`.
   - Load `kevin2.tdf` and render `"!"`: verify only the 2 bit-7 cells (`0x89`, including `²`) receive SGR `5` / `100` while the rest stay steady.

### 4.4 Final Verification Checklist
- [ ] `make -C c-impl clean && make -C c-impl` builds cleanly with `-Wall` and zero warnings (also verify `make -C c-impl debug` under ASan/UBSan on macOS!).
- [ ] `go run ./etc/build-testdata` regenerates golden fixtures cleanly; only the 6 descender-marker fonts change.
- [ ] `go test ./...` passes completely (including `TestCompareCImplementation` and `TestRenderGolden`).
- [ ] `cargo test --manifest-path rust/Cargo.toml` passes completely (including `renders_golden_fixtures` and `#![forbid(unsafe_code)]`).
- [ ] `cargo clippy --manifest-path rust/Cargo.toml --all-targets` reports zero warnings.
- [ ] Existing public APIs (`LoadFont`, `LoadFontFile`, `Font::from_path`, `Font::from_bytes`, `Render`, `RenderOptions` zero-value defaults) remain 100% backward compatible.
