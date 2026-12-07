# ADR-0007 · External dependencies of `pdf-out`: pdf-writer and subsetter

> English translation of [`../adr/ADR-0007-pdf-out-pdf-writer-subsetter.md`](../adr/ADR-0007-pdf-out-pdf-writer-subsetter.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (11 Nov 2026, T12 step 0 session) — ratified by the human reviewer
together with I-07, as proposed (Q3). **Task**: T12 · **Interface**: I-07
(`DOC/Interfacce/I-07-pdf-out.md`, approved) · **Rules**: R-06 (rounding
at emission), R-10 (fonts embedded as subsets)

## Context

The `pdf-out` crate (I-07) must emit the PDF: document structure (objects,
xref, content stream, resource dict), **subset** font embedding with
ToUnicode (the symmetric pdftotext channel of R-14 demands it), Info dict metadata.
The TDD plan and the architecture already indicate `pdf-writer` + `subsetter` as the
planned pair. Sacra 9 admits only permissive dependencies (MIT, Apache 2.0, BSD,
Zlib, MPL, plus Unicode-3.0 for embedded data, ADR-0006) registered with an ADR
and approved in review.

## Decision

| Crate | Version | License | Use |
|---|---|---|---|
| `pdf-writer` | 0.15.0 (pin: committed `Cargo.lock`, ADR-0002) | MIT OR Apache-2.0 | PDF structure: objects, pages, content stream, Type0/CID fonts, ToUnicode |
| `subsetter` | 0.2.6 (same pin) | MIT OR Apache-2.0 | Subsetting of embedded fonts (R-10) |

- **pdf-writer** (repo `typst/pdf-writer`, 7.9 M downloads, 0.15.0 of 27 May
  2026): pure Rust, **zero declared dependencies**, no features. Writes the PDF
  step-by-step without building the tree in memory (in line with the project's
  performance profile). Verify `cargo tree -p pdf-out` at the RED: the node
  must have no children.
- **subsetter** (repo `typst/subsetter`, 9.9 M downloads, 0.2.6 of 4 Jun 2026):
  pure Rust. **Ratified constraint**: `default-features = false` — the default
  `variable-fonts` feature drags in `skrifa`, `write-fonts` and `kurbo`, which are not
  needed (variable fonts are out of the MVP: I-04 «variable fonts (default instance
  only)»); without default features the crate has no dependencies. Declared MSRV
  1.85 ≤ bench toolchain (1.99.1, verified in session).
- Both crates are from the typst project (Laorenz/Martin Haug): active
  maintenance, used in production by typst as the writer+subsetter pair — the
  same integration MRP needs (glyph ids → CID Identity-H).

## Alternatives considered

1. **Hand-written PDF writing** (our own serializer): rejected — the PDF
   surface (xref, streams, dicts, escaping, CID fonts, ToUnicode CMap) is wide and
   standardized; the project's value lies in the layout rules, not
   in the serializer.
2. **`lopdf`** (MIT): manipulation of existing PDFs, in-memory object
   model; wrong profile (we generate, we do not edit) and multiple
   dependencies.
3. **`krilla`** (MIT OR Apache-2.0): high-level writer with a built-in
   subsetter; a heavier abstraction than needed and less control over the
   content operators (MRP needs explicit BT/Td/TJ for the R-06 number
   law).
4. **Hand-written subsetting** (TTF tables rewritten by us): rejected — GSUB/GPOS/
   glyph-reordering are an enormous surface; subsetter is the ecosystem's
   reference point.

## Consequences

- Two direct dependencies in `pdf-out`, no transitives expected: at the RED
  `cargo tree -p pdf-out` is recorded and `tools/check_licenses.py` (ADR-0006) runs
  on the updated graph.
- The **number law remains ours** (R-06): half-away-from-zero rounding
  to 4 decimals computed by us before handing over to pdf-writer; the
  RED of T12 contains the assert «no number beyond 4 decimals» on the parsing of
  the emitted bytes.
- subsetter without `variable-fonts`: variable fonts (if ever modeled,
  post-MVP) will require an amendment to this ADR.

## Amendment (errata on the tree, proposed at the RED of T12 · 11 Nov 2026 —
## ratified by the reviewer at the T12 close, same day, as recommended)

The tree recorded at the RED (`cargo tree -p pdf-out`, commit of the T12 RED)
contradicts two statements of the Decision section: `pdf-writer` 0.15.0
**brings four dependencies** (bitflags 2.13.2, itoa 1.0.19, memchr 2.8.3,
ryu 1.0.23 — the number formatting stack) and `subsetter` 0.2.6 without
default features **brings `rustc-hash` 2.1.3**. The decision **does not change**:
all the transitives are permissive and admissible by license
choice (Sacra 9, OR licenses — the whitelisted member is elected):

| Crate | Version | License | Elected member |
|---|---|---|---|
| `bitflags` | 2.13.2 | MIT OR Apache-2.0 | MIT |
| `itoa` | 1.0.19 | MIT OR Apache-2.0 | MIT |
| `memchr` | 2.8.3 | Unlicense OR MIT | MIT |
| `ryu` | 1.0.23 | Apache-2.0 OR BSL-1.0 | Apache-2.0 |
| `rustc-hash` | 2.1.3 | Apache-2.0 OR MIT | Apache-2.0 |

No GPL/AGPL, no copyleft license in the tree. The `default-features = false`
constraint on subsetter stays (it avoids skrifa/write-fonts/
kurbo); the pin stays the committed `Cargo.lock`.
