# ADR-0017 — `flate2` for RGBA inflate and the deflate of the split planes

> English translation of [`../adr/ADR-0017-flate2-rgba.md`](../adr/ADR-0017-flate2-rgba.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: proposed (24 Nov 2026, DOCK-ADV series / T28e — ratification
deferred to the T28 series review).
**Task**: T28e (RGBA SMask) — **Interface**: I-07 amendment
(`RenderImagePixels`, ratification deferred) — **Evidence**:
`TMP\t28\t28e\passo0\` (minutes, colortype census, alpha census
of the DOCK-ADV media).

## Context

T19 brought inline images with the verbatim passthrough of the
IDAT: the RGB PNGs (colortype 2) of the corpus and the campaign are
exactly RFC-1950 zlib streams that a PDF `/FlateDecode` with the
PNG predictors consumes as they are — zero decoding, zero
dependencies. The three DOCK-ADV acts (`SAMPLES\DOCK-ADV`) break
that assumption: the 9 media are all **colortype 6** (RGBA,
`census-colortype.txt`), out of vocabulary → honest rejection
`png: color type 6` on every header.

T28e (read laws L1–L7 of the minutes) brings RGBA into the
vocabulary: the IDAT must be **inflated** (engine, `image.rs`), the
five PNG row filters must be unfiltered, and the planes (RGB rows +
alpha plane) must be re-**deflated** in `pdf-out` as their own
streams (DeviceRGB XObject + DeviceGray `/SMask`, no predictors).

So an zlib deflate/inflate is needed in two places: `engine`
(decode) and `pdf-out` (emission).

## Decision

**`flate2` 1.1** (default feature = `rust_backend`):

- direct on `engine` — the RGBA IDAT inflate (`ZlibDecoder` in
  `decode_rgba`);
- direct on `pdf-out` — the deterministic deflate of the split
  planes (`ZlibEncoder` at fixed default level 6 in `render.rs`).

### Why flate2

- **It is already in the tree**: `zip` 2.6.1 (ooxml-pkg, ADR-0003)
  has always used it — `cargo tree -i flate2` already shows it
  invertible on `engine`/`pdf-out`/`zip` before this decision.
  **Zero new crates in the graph**, just two more direct edges.
- **Pure rust backend**: default feature `rust_backend` =
  `miniz_oxide` 0.9.1, MIT OR Apache-2.0 OR Zlib — no system zlib
  linkage (the bench's gnu toolchain stays serene).
- **Determinism**: encoder at fixed level → same bytes in, same
  bytes out. The batch merge parity (gate 82/82) and the
  determinism tests pin the property.
- **The T19 passthrough does not change**: colortype 2 continues to
  not touch flate2 (the IDAT travels verbatim); the dependency lives
  only on the new branch.

### License (Sacred 9)

`flate2` 1.1.11: **MIT OR Apache-2.0** — whitelisted.
`miniz_oxide` 0.9.1: **MIT OR Apache-2.0 OR Zlib** — whitelisted
(the same triad already registered for `zip` in ADR-0003).
No new transitives (`miniz_oxide` was already present via `zip`;
`adler2` does not appear: miniz 0.9 does not require it — verified
with `cargo tree -p pdf-out`).

## Consequences

- The emission of the split planes is compressed (FlateDecode
  level 6): PDFs with RGBA images stay of reasonable size (the raw
  planes of the 2183×341 banner would be ~3 MB).
- The engine-side inflate is exposed to hostile input
  decompression: the L2 anti-bomb guard (`MAX_DECODED_BYTES` =
  512 MiB on the expected `H·(1+W·4)` from the IHDR, **before**
  allocating) protects the boundary; the rejection is honest and
  typed (`png: image data too large`), never a panic.
- Whoever reads `RenderImagePixels::SplitPlanes` sees **raw**
  planes: compression remains an emission detail of `pdf-out`
  (the I-07 interface does not commit to the on-the-wire byte
  format).
