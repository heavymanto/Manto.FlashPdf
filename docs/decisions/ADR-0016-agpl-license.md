# ADR-0016 · Product license: AGPL-3.0-only (was MPL 2.0)

> English translation of [`../adr/ADR-0016-licenza-agpl.md`](../adr/ADR-0016-licenza-agpl.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (21 Nov 2026 — decision by the human reviewer in
session, after a comparison of AGPL/GPL/MIT/MPL; RED/GREEN sweep on
the T14c pattern, cycle `75641fa` → GREEN).
**Task**: license micro-task (no campaign: a surface operation) ·
**Interface**: none touched · **Evidence**:
`TMP\agpl-sweep\` (RED output, sweep script, logs of the two passes).

## Context

The product had been MPL 2.0 since foundation (T01). In preparation
for the first public push (1 Dec 2026) the reviewer raised the
decisive concern: **"it annoys me that companies could copy it and
profit off it"**. Under MPL 2.0 a company can embed the unmodified
engine in a closed product or a paid service without owing anything:
the MPL obliges the return only of *modifications* to MPL files, not
of their *use*.

A complete census of the dependency graph (same day,
`cargo metadata`, ~200 crates): no incoming copyleft license —
all MIT OR Apache-2.0 and permissive variants (BSD, Zlib, ISC, 0BSD,
Unlicense, BSL-1.0, Unicode-3.0, OFL for the bundled fonts); the two
`r-efi` offer an LGPL-2.1 option never used (it resolves to MIT).
No dependency prevents the relicense.

ADR-0014 (ports of the themes from Manto.RustPad, AGPL-3.0-only,
same author): the copy was authorized by the reviewer as sole
copyright holder, via the personal re-license-to-MPL device. The
move to AGPL **dissolves the special case**: the ported portions
return homogeneous with their license of origin and the
"relicense to MPL" authorization loses any residual role (the
provenance request in the header comments remains).

## Decision

1. The product moves to **AGPL-3.0-only** (SPDX
   `AGPL-3.0-only`): it blocks both encapsulation in closed products
   and profit via network service (art. 13). GPL-3.0 rejected:
   same wall on products but an open SaaS hole. MIT rejected:
   it gives away the moat (the clean-room rules) with nothing in
   return. MPL 2.0 rejected: it protects modifications, not use.
2. `only` and not `or-later`: the terms stay frozen at those read
   today; the FSF receives no delegation over future versions —
   otherwise, one day, the commercial license (the reservation in
   point 3) would be muddled.
3. The reviewer, sole copyright holder, **reserves the right to
   grant commercial licenses** (dual licensing, the iText/Qt model).
   Operational condition for the reservation to hold: future
   external contributions must arrive as "AGPL-3.0-only OR
   commercial license" or with a micro-CLA, never as plain AGPL
   from third-party holders.
4. Sacred 9 point 2 remains unchanged in spirit: **never GPL or
   AGPL incoming** (dependencies). Only the whitelist is amended:
   **BSL-1.0** (Boost) added for `clipboard-win`/`error-code`
   (transitives of rfd, ADR-0015), surfaced by the census.

## Implementation (T14c-style sweep)

- RED `75641fa`: suite `crates\cli\tests\license.rs`, 4 tests pinning
  the license surface (AGPL header on every `.rs` under
  `crates\`, the workspace `license` field, the official `LICENSE`
  at the root, the AGPL badge in the two READMEs). RED 4/4 for the
  expected reasons, evidence `TMP\agpl-sweep\red-output.txt`.
- GREEN: official `LICENSE` from gnu.org (34 523 bytes, the canonical
  English version); sweep in two passes (204 files with the exact MPL
  header + 9 files with MPL headers **mutated** by historical
  transcription errors — "License, as v. 2.0", "was distributed",
  broken variants — normalized with the canonical block; logs in
  `TMP\agpl-sweep\`); `license = "AGPL-3.0-only"` in the workspace's
  Cargo.toml; badge and license section in the two READMEs; AGENTS.md
  (product header + Sacred 9).

## Consequences

- The public repo presents a consistent AGPL-3.0-only across all
  surfaces; no binary in the graph changes (zero lines of logic
  touched: only header comments, manifests, markdown).
- Anyone wanting to embed the engine in a closed product must go
  through the reviewer's commercial license: the DLL/NuGet channel
  stays open to AGPL-compatible parties and customers.
- A registered collateral discovery: 9 source files had badly
  transcribed license headers (never noticed by reviews because no
  test pinned the header's shape — now one does, forever).
