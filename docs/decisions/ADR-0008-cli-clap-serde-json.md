# ADR-0008 · External dependencies of `cli`: clap and serde_json

> English translation of [`../adr/ADR-0008-cli-clap-serde-json.md`](../adr/ADR-0008-cli-clap-serde-json.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (11 Nov 2026 — Q2 and Q4 of the T14 step 0 ratified by the human reviewer,
«proceed with your proposals»; registration at the T14 RED per plan v1.49).
**Task**: T14 · **Interface**: I-12 (`DOC/Interfacce/I-12-cli.md`, approved) ·
**Evidence**: `TMP/t14/passo0/deps-tree.txt`, `clap-minimal-tree.txt`,
`clap-default-tree.txt` (step 0 probe)

## Context

The full CLI (I-12) has two needs the project has not yet met: argument
parsing (an unchanged single-document form plus a batch form with
~7 flags, polymorphic positionals `file|folder|glob`, mutual exclusions, conditional
defaults) and JSON report serialization (Q5: arbitrary Windows
paths, timings, fallback reasons). Sacra 9 admits only permissive dependencies registered
with an ADR and approved in review. Precedents of frugality: the glob is hand-written (I-09
Q7), the PDF numbers are ours (R-06, ADR-0007).

## Decision

Both dependencies live **only in the `cli` crate** (Q4: never in library
crates; the T15 GUI will use `batch` directly and will see neither clap nor serde_json).

| Crate | Version | License | Use |
|---|---|---|---|
| `clap` | 4.6.7 (pin: committed `Cargo.lock`, ADR-0002) | MIT OR Apache-2.0 | Argument parsing, **Builder API** |
| `serde_json` | 1.0.154 (same pin) | MIT OR Apache-2.0 | JSON report serialization |

**clap — ratified constraint (Q2)**: `default-features = false` with only the features
`std`, `help`, `usage`, `error-context`. The tree measured by the step 0 probe:
**4 crates** (`clap`, `clap_builder`, `anstyle`, `clap_lex`). The default features
(ANSI color, fuzzy suggestions) would bring the tree to **15 crates** (anstream,
windows-sys, once_cell_polyfill, strsim…): rejected — the MRP CLI is a
scripting tool, color is not worth eleven crates.

**serde_json**: a tree of **5 crates** (`serde_json`, `serde_core`, `zmij`, `itoa`,
`memchr` — the same number formatting stack already admitted by the ADR-0007 errata).
`memchr` is `Unlicense OR MIT`: **MIT** is elected (OR-license rule, Sacra 9).
No active features: the report is pure serialization, no `preserve_order`
nor `raw_value`.

**MSRV**: clap 4.6 and serde_json 1.0.154 declare MSRV 1.74/1.61 ≤ bench toolchain
(1.99.1).

## Alternatives considered

1. **Hand-written parsing** (like the glob of I-09 Q7): rejected for Q2 — the T14 surface
   (two forms, polymorphic positionals, three mutual exclusions, conditional defaults,
   uniform help/usage) is the point where hand-written parsing generates boundary bugs;
   the glob was a 40-line subset with semantics frozen in tests.
2. **clap with default features**: rejected — 15 crates for color and suggestions on
   a headless CLI (see above).
3. **clap derive** (macros): rejected — it brings `clap_derive` (proc-macro, `syn`,
   `quote`) into the tree; the Builder API is explicit and adds no dependencies.
4. **Hand-written JSON writer** (precedent: `numbers.rs` in `pdf-out`): rejected for Q4 —
   the report contains Windows file paths with arbitrary characters and fallback
   reasons with document text: hand-made Unicode/UTF-16 escaping is the
   fragile point; `numbers.rs` encodes a numeric law (R-06), not arbitrary
   escaping.
5. **`serde` + derive**: rejected — the report is built by hand from the
   typed `BatchReport` (I-09) into `serde_json::Value`/builder: no domain
   type carries serialization derives; `serde_derive` does not enter
   the tree (only `serde_core`, runtime).

## Consequences

- Two direct dependencies in `cli` (dev-side too, for tests: `serde_json` is needed
   by the suite to verify the report schema); no other workspace crate
   sees them. At the RED `cargo tree -p cli` is recorded and the license
   check (`tools/check_licenses.py`, ADR-0006/0007) runs on the updated graph.
- The **report law remains ours** (Q5): the field order, the conditional fields
   (`reasons` only on fallback, `merged` only in merge) and the paths relative to
   the plan root are decided by `cli`, not by derive; `serde_json` serializes what
   `cli` composes.
- Determinism: same batch → same report **except for the `ms` field** (per-file
   timing, non-repeatable by nature); no timestamp or date in the report. Incoherence
   of the I-12 draft («byte for byte») spotted at the T14 RED and brought to the reviewer
   for the errata.
- The fallback to hand-written parsing stays documented: if clap ever became a
   burden (license, MSRV, surface), the T14 form is small enough to be
   rewritten by hand with the same tests.
