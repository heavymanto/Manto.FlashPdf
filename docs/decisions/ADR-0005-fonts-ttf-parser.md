# ADR-0005 · External dependency of `fonts`: ttf-parser

> English translation of [`../adr/ADR-0005-fonts-ttf-parser.md`](../adr/ADR-0005-fonts-ttf-parser.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (9 Nov 2026, T09 step 0 session) — ratified by the human reviewer
together with R-10 and I-04, as proposed.
**Task**: T09 · **Interface**: I-04 (`DOC/Interfacce/I-04-fonts.md`, approved) ·
**Rule**: R-10 (ratified)

## Context

The `fonts` crate (I-04) must read from the TTF/OTF/TTC files of the cascade sources
(R-10): name table (family identity), vertical metrics (`hhea`, `OS/2`), face style
flags (`fsSelection`, `macStyle`) — and deliver the bytes to shaping
(T10) and to embedding (T12). The bench evidence makes parsing non-optional: the Windows
registry records `cambria.ttc` as «Cambria & Cambria Math (TrueType)», so **the family name
must be read from the file's name table**, not from the registry nor from the file name
(R-10 §7.3). Sacra 9 admits only dependencies with permissive licenses (MIT, Apache 2.0,
BSD, Zlib, MPL), registered with an ADR and approved in review.

## Decision

| Crate | Version | License | Use | Feature |
|---|---|---|---|---|
| `ttf-parser` | 0.25.1 (pin: committed `Cargo.lock`, ADR-0002) | MIT OR Apache-2.0 (both in the whitelist) | Name table (nameID 1/16/2/17), `head` (unitsPerEm, macStyle), `hhea`/`OS/2` (vertical metrics, fsSelection, sCapHeight), `Face::parse(&bytes, index)` for TTC faces | `default-features = false`, `features = ["std", "opentype-layout", "variable-fonts"]` |

- Repo: `harfbuzz/ttf-parser`. Pure Rust, **zero transitive dependencies**, allocation-free
  parsing; optional `no_std` (not used). 134 M+ total downloads.
- `opentype-layout` is not needed for T09 (GSUB/GPOS) but is not disabled: T10 (rustybuzz)
  will require it and feature unification in the graph would re-enable it anyway —
  better to declare it.
- `variable-fonts` is needed to index without errors the variable fonts present in
  system folders; no instantiation in the MVP.
- `glyph-names` and `apple-layout` stay out: not needed.
- License verified on crates.io on 9 Nov 2026: field `license = "MIT OR Apache-2.0"`
  (published by the user under both, one is honored of choice — both admitted
  by Sacra 9).

## Alternatives considered

1. **Hand-written parsing** (name/OS/2/hhea/head are simple tables): rejected with the
   same logic as ADR-0003 for XML: TTC collections (offset table), UTF-16BE
   strings with multiple nameIDs, OS/2 versions 0–5, big-endian everywhere — a free
   bug surface against a standard. And the format will be needed anyway by T10/T12: the
   boundary is best cut once, on a battle-tested library.
2. **`ab_glyph`** (MIT OR Apache-2.0): parser + rasterizer; the raster is not needed
   (the PDF carries glyphs, the viewer rasterizes) and the API is oriented to drawing, not
   to table introspection.
3. **`skrifa`/`read-fonts`** (fontations, Google; Apache-2.0/MIT): a modern and
   complete stack, but designed for systematic analysis; it brings `font-types` and a bigger
   tree for needs we do not have.
4. **`font-kit`**: rejected — tied to fontconfig/FreeType with native system
   dependencies, out of scope and out of the whitelist in practice.

## Consequences

- One direct dependency in `fonts`; **zero new transitive dependencies** (to be verified
  with `cargo tree -p fonts` at the RED, per ADR-0003 practice).
- Future alignment: `rustybuzz` (T10 candidate, its own ADR when the time comes)
  is built on ttf-parser — the choice anticipates the shaping stack and feature
  unification will not be a surprise.
- The crate does not touch the filesystem with ttf-parser: the bytes are carried by
  `FontStore` (I-04); `ttf-parser` works only on in-memory slices (no data leaves the
  process).
- Ratified by the reviewer (9 Nov 2026): crate, version, feature set and the
   name-table rationale (`cambria.ttc` evidence), as proposed.
