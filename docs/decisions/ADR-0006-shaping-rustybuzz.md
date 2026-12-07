# ADR-0006 · External dependencies of `shaping`: rustybuzz and unicode-linebreak

> English translation of [`../adr/ADR-0006-shaping-rustybuzz.md`](../adr/ADR-0006-shaping-rustybuzz.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (10 Nov 2026, T10 step 0 session) — ratified by the human reviewer
together with R-02, R-03 and I-05, as proposed. **Amended in the T10 RED session** (same
day): tree at the RED recorded and Unicode-3.0 clause accepted (§ «Amendment»).
**Task**: T10 · **Interface**: I-05 (`DOC/Interfacce/I-05-shaping.md`, approved) ·
**Rules**: R-02, R-03 (ratified)

## Context

The `shaping` crate (I-05) must produce the **real glyph advances** (ligatures, clusters,
script itemization) — R-03 compares widths at sub-point precision, and T12 will embed
glyphs, not characters — and break the lines according to the reconstructed law R-03. The
TDD plan (T10) already indicates «rustybuzz + unicode-linebreak + greedy». Sacra 9 admits
only permissive dependencies (MIT, Apache 2.0, BSD, Zlib, MPL) registered with an ADR and
approved in review.

## Decision

| Crate | Version | License | Use |
|---|---|---|---|
| `rustybuzz` | 0.20.1 (pin: committed `Cargo.lock`, ADR-0002) | MIT | Full shaping (Rust port of the harfbuzz algorithm): glyphs, clusters, advances — the engine of I-05 |
| `unicode-linebreak` | 0.1.5 (same pin) | Apache-2.0 | UAX #14 opportunity classifier, **filtered** according to R-03 |

- **rustybuzz** (repo `harfbuzz/rustybuzz`, 39.7 M downloads, 0.20.1 of 12 Nov 2024):
  pure Rust, standard `default-features` (`std`). Direct dependencies declared on
  crates.io (verified 10 Nov 2026): `bitflags ^2.4.1`, `bytemuck ^1.5`,
  `core_maths ^0.1`, `log ^0.4.22`, `smallvec ^1.6`, `ttf-parser ^0.25`,
  `unicode-bidi-mirroring ^0.4`, `unicode-ccc ^0.4`, `unicode-properties ^0.1.3`,
  `unicode-script ^0.5.2`; `wasmi` only behind the `wasm-shaper` feature (never activated);
  `libc`/`pico-args` dev only. All permissive: point verification of the licenses and
  of the tree with `cargo tree -p shaping` at the RED (ADR-0003/0005 practice).
- **ttf-parser unified**: rustybuzz requires `ttf-parser ^0.25` — the same major as the
  0.25.1 pinned in ADR-0005: one copy in the graph, zero conflicts, and the features
  (`opentype-layout`, `variable-fonts`) that ADR-0005 declared in advance are
  re-enabled here without surprises.
- **unicode-linebreak** (repo `axelf4/unicode-linebreak`, 119 M downloads, 0.1.5 of
  25 Jul 2023): **zero transitive dependencies**. A note of principle: the golden law
  is **not** UAX #14 (R-03: periods, slashes and NBSP are not opportunities; division
  after a hyphen has the `run + c` threshold) — the crate enters as a base classifier
  to filter, never as a legislator. Q1 of I-05 was confirmed in session (10 Nov 2026):
  the line stays.

## Alternatives considered

1. **Native harfbuzz** via FFI bindings: rejected — the product is pure Rust (native DLL
   without additional runtimes), heavier licensing and cross-platform build.
2. **Hand-written shaping**: rejected — GSUB/GPOS, script itemization and clusters are an
   enormous surface, and the advances must match the golden at sub-point precision.
3. **`swash`** (MIT OR Apache-2.0): shaping + rasterization; the raster is not needed and
   its adherence to harfbuzz is lower than a declared complete port.
4. **ICU4X segmenter / `swash` for line breaking**: rejected — the law is R-03, not UAX
   #14; a lightweight classifier (or `std`) is enough.
5. **`std` only** (`char::is_alphabetic`): valid for the MVP slice (ASCII corpus +
   Italian accents); remained open as Q1 of I-05.

## Consequences

- Two direct dependencies in `shaping`; rustybuzz is the project's first dependency with
  a non-trivial transitive tree (10 crates): at the RED, `cargo tree -p shaping`
  is recorded in the TDD report and the declared licenses of each node are verified.
- `wasmi` never enters the graph (feature never activated).
- No double copy of `ttf-parser` (major 0.25 shared with `fonts`).
- Tuning constants (`K_HYPHEN_DIVISION` = 1.85, R-03 D5) stay in our code,
  not in the library: the law remains ours, the engine is replaceable.

## Amendment · 10 Nov 2026 (T10 RED session): tree at the RED, Unicode-3.0 clause

The RED of T10 (commit `88903a2`) performed the verification foreseen in «Consequences».
`cargo tree -p shaping`: 13 reachable third-party crates, `ttf-parser` **unified** at
0.25.1 (a single copy in the graph, shared with `fonts`: the pin of ADR-0005 holds),
`unicode-linebreak` without transitives. Declared licenses verified via
`cargo metadata`: all permissive, except one finding.

**Finding**: `unicode-properties` 0.1.5 — a hard transitive of rustybuzz, no feature
flag excludes it — declares `(MIT OR Apache-2.0) AND Unicode-3.0`: the crate embeds the
Unicode consortium's data tables, which carry the **Unicode License V3**. The MIT/Apache
choice covers the code, not the embedded data: the AND cannot be circumvented. Having read
the text (`LICENSE-UNICODE` in the local registry copy): permissive in BSD style — use,
copy, modify, merge, publish, distribute and sell «without restriction»; the sole
condition being the copyright/permission notice with copies or in the accompanying
documentation; no copyleft, no source-release obligation; the «Unicode» name is not
used in advertising without written authorization.

**Related fact emerged from the gate**: the same clause was already present in the
resolved graph since T05, invisible to builds: `unicode-ident` 1.0.27 (via
`zip` → `arbitrary` → `derive_arbitrary` → `proc-macro2`), where `arbitrary` is
a zip dependency behind `cfg(fuzzing)` — a cfg never activated by us, therefore never
compiled: lock only. With `unicode-properties` the clause instead enters the
binaries for the first time (a hard dependency of rustybuzz).

**Decision ratified by the human reviewer (10 Nov 2026, «ratify the acceptance»)**:
the Sacra 9 whitelist is extended with **Unicode-3.0**, limited to Unicode data
embedded in crates of the dependency graph (the two cases above). The GPL/AGPL veto is
untouched; this ADR is the registration vehicle foreseen by Sacra 9 («approved in
review and registered with an ADR»).

**Check tightened and made repeatable**: `tools/check_licenses.py` verifies the declared
licenses of every third-party crate of the multi-platform resolve (a superset of every
real build: it also covers target-gated dependencies) with correct AND semantics — every
conjunct of the SPDX expression must be satisfied by the whitelist; that is how the
Unicode clause is caught, not just the OR branches. Expressions with `WITH` are not
interpreted: they fail loudly and the human decides. Output at the RED: 34 third-party
crates in the workspace graph, 34 admitted, 0 rejected.
