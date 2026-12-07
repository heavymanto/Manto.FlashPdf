# R-06 — Units of measure, conversions and rounding

> English translation of [`../regole/R-06-unita-di-misura.md`](../regole/R-06-unita-di-misura.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 9 Nov 2026 — derived from the ECMA-376 standard, with the existing
> implementation of the units crate (9 L1 tests) and the ADR-0001 errata corrige. No LibreOffice
> source read. Serves: the parser (already applied de facto), font metrics and the
> layout (**that is where visual fidelity is decided**) · Tests: L1 (factors pinned in the
> tests) · The code already exists and stays valid.

## 1. Purpose

The project's single vocabulary of units: what OOXML measures (twips, half-points,
EMU and the minor units), what the PDF measures (points), which **exact integer
factors** link the two ends, which Rust type the values travel in inside the layout,
and **where and how rounding happens**. Goal: no conversion scattered through the code, no
factor eyeballed, deterministic rounding declared once and for all.

## 2. Origin of the rule

1. **ECMA-376 / ISO 29500**: the definitions of the simple types `ST_*` (units and ranges).
2. **`mantoconvert-units`**: the `Twips`/`HalfPoints`/`Emu` types already in production with
   factors pinned by 9 L1 tests; the ADR-0001 errata corrige (half-point→EMU factor
   127 → 6 350) was discovered by the crate's cross-consistency test — proof that
   the method (factors in one place only, pinned) works.
3. **PDF specification**: the user space is in points (1 pt = 1/72 in), real numbers are
   textual with no digit limit declared by the standard.
4. **Bench**: the comparator rasterizes at 100 dpi in grayscale (environment
   manifest):
   1 pt ≈ 1.39 px — the reference scale for judging whether an error is visible.

## 3. What the standard says (ECMA-376) and what it leaves open

OOXML measures everything in **unit-specific integers**:

| OOXML attributes (examples) | Type | Unit |
|---|---|---|
| `w:pgSz`, `w:pgMar`, `w:ind`, `w:spacing before/after`, `w:tblCellMar`, `w:gridCol` | ST_(Signed)TwipsMeasure | twentieths of a point (twips, "dxa") |
| `w:sz`/`w:szCs` (body), `w:kern`, `w:position` | ST_HpsMeasure (position: signed) | half-points |
| `w:extent`, drawing positions | ST_PositiveCoordinate / ST_Coordinate | EMU (English Metric Units) |
| `w:spacing` of `w:rPr` (character spacing) | signed ST_TwipsMeasure | twentieths of a point |
| `w:sz` of borders (`w:pBdr`/`w:tblBorders`/…) | ST_EighthPointMeasure | eighths of a point |
| `w:line` with `lineRule="auto"` | — | 240ths of a line (240 = single) |
| `w:w` of tables in percentage | ST_MeasurementOrPercent | fiftieths of a percent point (5000 = 100%) |

The PDF point is the natural destination unit (1 pt = 1/72 in). The standard does
**not** say how to convert to floating point or where to round: that is our policy (§4).

## 4. The rule

### 4.1 The exact factors (integers; already pinned in I-11, ratified here)

- 20 twips = 1 pt · 2 half-points = 1 pt · 12 700 EMU = 1 pt;
- 635 EMU = 1 twip · 6 350 EMU = 1 half-point (errata ADR-0001);
- 914 400 EMU = 1 in = 72 pt · 360 000 EMU = 1 cm.

Units **not yet** in I-11: they are added to the crate when a task requires them (layout:
`EighthsOfPoint` for borders, `Pct50` for percentage widths; the 240ths-of-a-line
fraction is already represented by `Multiple(line/240)` in R-01 §4.5). Every addition is a
RED/GREEN cycle on I-11, not a scattered modification.

### 4.2 Internal layout representation

- OOXML values travel **as typed integers for as long as possible** (`Twips`,
  `HalfPoints`, `Emu`: no implicit conversion, I-11).
- The layout computes in **`f64` points** (consistent with I-11's `to_points()`,
  already f64). Alternative considered and rejected for the MVP: fixed-point i32 in
  1/65 536 pt — determinism already guaranteed by a single conversion point, a real
  migration cost, no visible benefit at the bench's resolution (§7); to be reassessed
  with an ADR if the bench shows drift.

### 4.3 Where rounding happens (and where never)

- **Never in the layout**: full precision up to the PDF boundary.
- **Never in test comparisons**: L1/L2 tests compare exact values (the starting
  integers) or declared epsilons; never round to make an assert pass.
- **Only at PDF writing**, on the real numbers emitted (coordinates, lengths): round
  to **4 decimal places** (0.0001 pt ≈ 0.00014 px at 100 dpi: ~10⁴ times below
  the bench's resolution), round-**half-away-from-zero**, trailing zeros removed
  ("595.3", not "595.3000").

### 4.4 The rounding formula (deterministic, declared)

`round4(x) = copysign(trunc(|x|·10⁴ + 0.5), x) / 10⁴`, emitted with the minimal
formatting that represents the rounded value. A single mechanism in `pdf-out`;
no other point of the project rounds.

### 4.5 DPI: not a unit of the product

The PDF is vector: user space in points, no DPI. DPI exists only on the bench
(the comparator's 100 dpi gray raster, environment manifest) and in the viewer.
**No DPI conversion in the MVP production code**; images go from EMU to points with the
exact factors (§4.1).

### 4.6 Limits and signs

- `Twips` signed i32 (legitimate negative indents), `HalfPoints` u32, `Emu` i64: ranges
  already pinned by the I-11 tests (overflow and limit values).
- The conversion to pt does not overflow: `i32::MAX` twips ≈ 1.07 × 10⁸ pt, ample in f64.

### 4.7 Font metrics → points (boundary with R-10)

The name table/metrics values are in **font units** (fractions of an em). The
conversion is a single formula, the layout's: `pt = font_units × body_pt /
units_per_em`. `fonts` (I-04) exposes the raw values and does not convert.

## 5. Declared edge cases

| Case | Behavior |
|---|---|
| 0.5 tie (e.g. 11.00005 pt → 4 decimals) | Round half-**away-from-zero**: 11.0001 (and −11.00005 → −11.0001) |
| Integers that come back as integers (1440 twips = 72 pt) | Emitted "72", no decimals |
| Negative values (indents, character spacing) | Sign preserved; symmetric rounding (§4.4) |
| `i32::MAX` twips | Ample conversion in f64, no overflow (§4.6) |
| Percentages (2500 = 50%) | Integers up to the point of use; fraction computed once only |
| 240ths of a line (276 → 1.15) | The quotient is not exact in binary: deterministic because computed in a single point (§4.2), rounded only at emission |

## 6. What this rule does NOT cover

- **Colors** (RGB, theme): they are not measurements; clrScheme outside MVP (R-01 D7).
- **Images**: rescaling and sampling belong to PDF rendering; here only EMU → pt.
- **Kerning/glyph advances**: the values arrive from shaping already in font
  units and convert with the formula §4.7.
- **Bench comparison thresholds** (pixels, tolerated differences): they are R-14's, not
  the conversion's.
- **PDF metadata and text**: no rounding involved.

## 7. Evidence collected

1. The factors §4.1 are pinned by the 9 L1 tests of `mantoconvert-units`, including the
   twips↔half-points↔EMU cross-consistency test that **discovered** the ADR-0001
   errata (127 → 6 350): the wrong factor did not go unnoticed because it lives in one
   place only.
2. Recheck against the ECMA-376 definitions of the `ST_*` types (table §3).
3. Resolution of the yardstick: 100 dpi → 1 pt ≈ 1.389 px; rounding to 4
   decimals (0.0001 pt) sits ~10⁴ times below: invisible to the bench, useful only to
   keep the PDF text compact and comparable byte for byte across runs.

## 8. Minimal example

- A4 = `w:pgSz w=11906 h=16838` → 595.3 × 841.9 pt (emitted "595.3" "841.9").
- `w:sz=22` → 11 pt; `w:szCs=22` discarded and counted (R-01 D6).
- `w:spacing after=200 line=276 lineRule=auto` → after = 10 pt; line spacing = 276/240 =
  1.15 (a single point of computation, full precision up to emission).
- Margin `w:left=1440` → 72 pt.
- `w:sz=8` on a border → 1 pt (eighths: 8/8).

## 9. Ratified decisions (9 Nov 2026)

- **D1 — Factors table**: ratifies the exact I-11 factors (§4.1) as the single source;
  new units (`EighthsOfPoint`, `Pct50`) only in the layout, with a RED/GREEN cycle on I-11.
- **D2 — Representation**: typed integers as long as possible, **f64 pt** in the layout;
  fixed-point rejected for the MVP (restorable with an ADR on evidence of drift on the bench).
- **D3 — Rounding**: only at PDF emission, 4 decimals, half-away-from-zero,
  trailing zeros removed; a single mechanism in `pdf-out`.
- **D4 — DPI**: bench only; no DPI conversion in production (MVP).
- **D5 — Font metrics formula** (§4.7): `pt = font_units × body_pt / units_per_em`,
  the layout's, a single point of conversion.
