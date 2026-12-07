# ADR-0019: lopdf as the parser of embedded PDF images

> English translation of [`../adr/ADR-0019-lopdf-immagini-pdf-incorporate.md`](../adr/ADR-0019-lopdf-immagini-pdf-incorporate.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted in session (weekend campaign 28 Nov 2026,
ratification deferred to the T31 series review)
**Date**: 28 Nov 2026
**Context**: T31 series (paper quality), micro-task T31h — the
embedded PDF images in the papers' DOCX (12 in 2512.07533v1,
3 in 2608.30231v1) are vector graphics that LibreOffice imports
as vector with text; the converter rejected them
(`png: not a PNG stream`).

## Decision

Add the dependency **`lopdf` 0.47.0** to the `pdf-out` crate,
with `default-features = false`, **for the reading side only**:
load the embedded PDF, resolve the first page (content,
`/Resources`, MediaBox with inheritance) and walk its object graph
for the raw copy into pdf-writer (reference remapping, streams
verbatim with their own filter). No output byte is produced by
lopdf: writing remains entirely pdf-writer 0.15 (ADR-0007).

## Rationale

- The reading side requires classic xref, **xref streams** and
  **object streams** (both present in the real papers): a
  home-made mini-parser would duplicate ~1000 lines of matured
  code.
- License **MIT** — Sacred 9 point 2 whitelist.
- Pure Rust, MSRV 1.88 ≤ bench 1.99.1. **Actual census**
  (cargo metadata + tree, 28 Nov 2026): the `pdf-out` graph goes
  from ~13 to **62 crates**; the 60 external ones are all
  permissive (MIT / Apache-2.0 / BSD / Unlicense-OR-MIT) — the two
  AGPL ones are our own `pdf-out` and `mantoconvert-units`. lopdf
  brings 19 non-optional direct dependencies even with
  `default-features = false`
  (aes/cbc/ecb crypto for encrypted PDFs, encoding_rs, nom, rand,
  rangemap, weezl LZW, brotli-decompressor, stringprep, thiserror
  and similar): the set is stable across all recent versions
  (0.36–0.47 censused), none viral.
- Confinement: the dependency lives in `pdf-out` only; the
  `engine` crate uses it indirectly through the validation
  function `pdf_out::validate_pdf_form` (law L2 of the T31h
  minutes).

## Rejected alternatives

- **Internal mini-parser**: ~1 extra session of cost, the risk of
  badly handled xref streams/object streams; no licensing benefit
  (internal AGPL, MIT permissive anyway compatible incoming).
- **Rasterization**: would require poppler on the client side (out
  of the product) or an internal rasterizer (out of scale).
- **Rejecting PDF images** (status quo): the dominant residue of
  07533 remains, campaign goal missed.

## Consequences

- The `pdf-out` dependency graph gains lopdf
  (`cargo tree -p pdf-out` clean, zero transitives with the
  defaults off).
- The public surface of `pdf-out` gains
  `validate_pdf_form(bytes) -> Result<(), String>` (law L2).
- Determinism preserved: objects allocated in DFS order, no
  dates (I-07).
