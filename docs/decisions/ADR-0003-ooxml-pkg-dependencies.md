# ADR-0003 · External dependencies of `ooxml-pkg`: zip and quick-xml

> English translation of [`../adr/ADR-0003-ooxml-pkg-dependencies.md`](../adr/ADR-0003-ooxml-pkg-dependencies.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: **ratified by the human reviewer** · 10 Nov 2026 — original (T05), T07/T08 extension and T09 note ratified together in session, as recommended
**Task**: T05 · **Interface**: I-01 (`DOC/Interfacce/I-01-ooxml-pkg.md`, approved)

## Context

`ooxml-pkg` (I-01) must open OOXML packages: ZIP container reading, parsing of
`[Content_Types].xml` and the `*.rels` (small-sized XML). So we need a ZIP library and a
pull-based XML parser. Sacra 9 admits only dependencies with permissive licenses (MIT, Apache 2.0,
BSD, Zlib, MPL), registered with an ADR and approved in review.

## Decision

| Crate | Version (Cargo.lock) | License | Use | Feature |
|---|---|---|---|---|
| `zip` | 2.6.1 | MIT | ZIP container reading: part index, declared sizes, decompression | `deflate-miniz` (default-features disabled: no AES encryption, bzip2, zstd, timestamp) |
| `quick-xml` | 0.42.0 | MIT | Pull parser of `[Content_Types].xml` and `*.rels` | default (none) |

- Versions pinned by the committed `Cargo.lock` (ADR-0002: lock in the repo).
- ZIP writing in **L1 tests** (`ZipWriter`): same `zip` dependency, nothing added.
- Tree verified with `cargo tree -p ooxml-pkg`: no transitive dependency that is copyleft or
  windows-specific on the bench (flate2 → miniz_oxide, all pure Rust).

## Alternatives considered

1. **`zip` 9.4.2** (latest major, Nov 2026): rejected. On Windows it declares **unconditional**
   `windows-sys` and `getrandom` dependencies; their build scripts invoke `dlltool`/`as` from a
   full mingw, absent from the bench's local GNU toolchain (`stable-x86_64-pc-windows-gnu` with
   self-contained only: `dlltool.exe` exists, `as.exe` does not → build failed). The upgrade carries
   zero functional risk (APIs substantially unchanged) and is to be re-evaluated when the reviewer
   decides the local toolchain (full mingw via winget, or MSVC + Build Tools). CI (ubuntu) is
   unaffected: the choice is constrained only by the bench.
2. **Hand-written XML parsing** (no dependency): rejected — `.rels` are XML with namespaces and
   escaping; a hand-written parser would be a free bug surface against a standard.
3. **`serde` + `quick-xml` serde**: rejected for now — the format is small and heterogeneous; the
   direct pull parser is more explicit and adds no dependencies.

## Consequences

- Two direct MIT dependencies; the transitive tree stays 100% permissive.
- The «encrypted entry» and «unsupported compression» behaviors of zip 2.6 are mapped to
  `PkgError::Encrypted` / `UnsupportedCompression` (match on the `PASSWORD_REQUIRED` constant and
  explicit check of `CompressionMethod` at open time).
- Ratified with the reviewer on 10 Nov 2026: (a) the two dependencies and versions; (b) the non-adoption of zip 9 and
  the local toolchain question (mingw/MSVC) that motivates it.

## Extension T07/T08 — same crates, new consumers (9 Nov 2026)

**Status**: **ratified** · 10 Nov 2026, together with the rest of the ADR.

Starting from T07 (`docx-model`) and T08 (`docx-styles`) the same two dependencies are also needed
outside `ooxml-pkg`. No new versions, no new tree: the scope of the ADR is extended.

| Crate | Version (Cargo.lock) | Extended scope | Use |
|---|---|---|---|
| `quick-xml` | 0.42.0 | dependency also of `docx-model` (T07) and `docx-styles` (T08) | Pull parser of `word/document.xml`, `word/styles.xml` and `word/theme/theme1.xml`: same scanning pattern (depth limit 256, typed errors with byte position) |
| `zip` | 2.6.1 | **dev-dependency** of `docx-model` (T07) and `docx-styles` (T08) | In-memory L1 fixtures: complete docx packages built with `ZipWriter` without touching the disk |

- Same pin as the committed `Cargo.lock`: a single version of each crate in the workspace graph.
- Licenses unchanged (MIT/MIT), transitive tree unchanged (no new binaries).
- A coherence choice: the three parsers (ooxml-pkg, docx-model, docx-styles) share **the semantics**
  of the quick-xml 0.42 scan (I-02 conventions: `element.name().as_ref() → &str`,
  `attribute.normalized_value(version)`, `buffer_position() → u64`), not the code: each crate has its
  own private scanner, sized for the part it reads (clean-room and modularity, Sacra 1/8).
- `docx-styles` reads the parts already opened by `ooxml-pkg` (`styles_part`, `theme_part`,
  `document_part`): its direct dependency is only quick-xml, plus the internal `mrp-units`/`docx-model`.
- Content approved in session (I-03 Q4, 9 Nov 2026); the present text is its formalization.
- **T09 note (10 Nov 2026, ratified in session)**: also the `bench` lane of the `fonts` crate uses
  internal workspace crates (`ooxml-pkg`, `docx-model`, `docx-styles`) as dev-dependencies behind
  the `bench` feature (test side only, cfg-gated). No new external dependency: the only external
  dependency of `fonts` remains ttf-parser (ADR-0005). The extension therefore also governs the
  **internal** dev-dependencies of the crates' test lanes, in addition to the two external dependencies.
