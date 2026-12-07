# ADR-0001 · Crate `mrp-units` — typed units

> English translation of [`../adr/ADR-0001-mrp-units.md`](../adr/ADR-0001-mrp-units.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

- **Status**: accepted · 8 Nov 2026 (T01) · **errata corrige** 9 Nov 2026 (T06): the factor «1 half-point = 127 EMU» was wrong by 50× — the correct one is **6 350 EMU** (1 point = 12 700 EMU); discovered by the crate's cross-consistency test during the GREEN of T06. **Errata ratified by the reviewer · 10 Nov 2026.**
- **Interface**: I-11 (approved by the reviewer on 8 Nov 2026; decision I-02/1)

## Context

OOXML measures everything in distinct typed units: twips for layout, half-points for body text sizes, EMU for images and shapes. Mixing them is the classic source of silent layout bugs (1 twip = 635 EMU; 1 half-point = 6350 EMU). `docx-model`, `fonts` and `layout` all need the same units: without a shared crate, each would define its own types and its own conversions.

## Decision

- Crate **`mrp-units`**, no external dependencies, created empty in T01.
- The types `Twips`, `HalfPoints`, `Emu` (R-06) arrive in **T06** with their compile-time RED, against interface I-11, which is not touched without an ADR.
- Distinct types, **no implicit conversion** between units: explicit conversions live in a single place.

## Consequences

- A unit error becomes a compile error, not a visual defect discovered on the bench.
- Single source of truth for conversion factors.
- Cost: one more crate in the workspace, paid back by the first unit bug that never reaches production.
