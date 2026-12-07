# R-04 — Vertical spacing between paragraphs

> English translation of [`../regole/R-04-spaziatura-paragrafi.md`](../regole/R-04-spaziatura-paragrafi.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 10 Nov 2026 — derived black-box with decisions D1–D7, on bench
> evidence alone (DOCX probes → LibreOffice 26.2.6.3 → PDF → poppler 25.07.0
> `pdftotext -bbox-layout` + corpus; no LibreOffice source read or translated).
> Used for: layout (crate `layout`) · Tests: L1 unit + L3 page counting
> of the text-only slice · From here changes happen only via ADR.

> **Ratified errata · 11 Nov 2026 (probe5b probe)**: §4.1 as
> ratified was internally inconsistent — the leg-02 evidence (boundary = step 14,80 +
> 10 of after, both ¶ at 1,15) demonstrated that an extra term enters at the boundary,
> but the formula did not include it. The discriminating probe on the corpus
> separated the three contributions: (1) the `lineRule` extra present at the boundary is
> **that of the departing line** — A's rule computed on the single of A's last line
> — not that of the arriving line (intra-¶ stays "incoming", see the note of the
> same name in R-02; the two are distinguishable only with different singles, absent in
> the corpus's uniform body); (2) `max(after, before)` now confirmed non-degenerate too
> (max(300,100) = 300, the rejected sum of −5,00); (3) the exact +5,00 pt residual of the
> corpus's Title→X boundaries is the **paragraph bottom border** of the Title style
> (`w:pBdr`/`w:bottom`: `w:space` 4 pt + `w:sz 8/8` = 1 pt), which adds below the extra
> of the last line and before the spacing. Formula amended in §4.1; probe5b evidence
> (15/15 boundaries and 25/25 intra-¶ steps exact, tolerance ≤ 0,02 pt) in §7. The border
> enters the model with the parsing of `w:pBdr` (I-02 amendment).

> **Second ratified errata · 12 Nov 2026 (probe-exact probe)**:
> in the formula, `D_ultimaA` and `A_primaB` are the **effective parts** of the
> lines — the box parts of the R-02 §4.7 errata (`a = round(0,8·N)`,
> `d = round(0,2·N)`) when the line belongs to an `exact` ¶, the font parts
> otherwise. `exact` ¶s **carry no extra term** at the boundary: their
> contribution is entirely in the box. `max(after, before)` and `bordo_sotto(A)`
> are unchanged (proof E12→E13: max(300,100) = 15,00 also with exact).
> Amended formula:
>
> ```
> baseline_prima(B) = baseline_ultima(A) + d_eff(last line of A)
>                                       + a_eff(first line of B)
>                                       + extra(rule of A, single of A's last line)   [0 if exact]
>                                       + max( after(A), before(B) )
>                                       + bordo_sotto(A)
> ```
>
> Evidence: 16/16 exact boundaries ≤ 0,03 pt on the com-01 base (Cambria 11 /
> Calibri 26 faces, N = 280/400/700/200 tw, boundaries mixed by rule and face;
> probe report on the bench). The initial hypothesis
> ("extra = `exact − single` of the departing line") is refuted: the extra splits
> between the departing line and the arriving line, and the sum of the parts gives N.


## 1. Purpose

Define the vertical space between two consecutive paragraphs: how `w:after`
of A and `w:before` of B combine, how far an empty paragraph advances, where the space
sits relative to the ascent and descent of the boundary lines, and what happens at
document start and at page end. This is the "how much space there is between two
paragraphs" rule.

## 2. Origin of the rule

Three sources, all bench-side (10 Nov 2026; key numbers in §7):

1. **probe2a** (`probe2a-report.txt`): single A4 page, after/before matrix with the
   discriminating max/sum/before-wins cases (18/6, 6/18, 12/12, 24/6), simple empty ¶s
   and with spacing, S26/empty/S28 chain, cross-size transitions 11→26 and 26→11 pt,
   first ¶ of the document with `before=18`.
2. **G-series** (bench probes): 7 confirmation pairs (template's
   Cambria body, 12,90 step).
3. **Corpus** (probe3 probe): gap ¶04→¶05 of leg-02 = step 14,80 +
   10,00 (`after=200` of the docDefaults, 1,15 line spacing).

## 3. What the standard says (ECMA-376 / ISO 29500)

`w:pPr/w:spacing` carries `w:before` and `w:after` (twentieths of a point), plus
`w:beforeAutospacing`/`w:afterAutospacing` and `w:contextualSpacing` (cancels the spacing
between ¶s of the same style). The standard **does not say** whether the before and after
of adjacent ¶s add up, which of the two prevails, nor how much a ¶ without runs occupies:
the golden decides that, in black and white in §4.

## 4. The rule

### 4.1 The boundary between two paragraphs (D1, D4; **errata 11 Nov 2026 and 12 Nov 2026**)

Between the last line of A and the first line of B:

```
baseline_prima(B) = baseline_ultima(A) + d_eff(last line of A)
                                  + extra( rule of A, single of A's last line )
                                  + max( after(A), before(B) )    [twip]
                                  + bordo_sotto(A)                [twip]
                                  + a_eff(first line of B)
```

with `d_eff`/`a_eff` the effective parts of the lines (second errata: box
parts of the R-02 §4.7 errata for lines of `exact` ¶s, font descent/ascent
otherwise). The space between the paragraphs
is the **maximum** between `after(A)` and `before(B)`, not the sum (D1); the complete
formula (D4) places that space **above** the ascent of B's first line and **below**
the descent of A's last line.

The **extra** is the same function as R-02 §4.4 (for `auto`: `trunc((L−240)/240 ×
single)`; for `atLeast`: `max(0, N − single)`; for `exact`: **0**, the contribution
is in the box — second errata) applied however to the rule of the paragraph that
**departs** and to the single of its **last line**: at the boundary the
extra of A's last line survives, while B's first line arrives without its own (probe5b
Q02→Q03 and Q03→Q04: the single is A's in both directions). Intra-¶ the
rule stays "extra on the incoming line" (note in R-02).

A's **bottom border** is worth `w:space + w:sz/8` pt (twip in layout) of A's resolved
`w:pBdr/w:bottom`, 0 if absent; it sits below the extra of the last line and
before the `max(after, before)` spacing. In the corpus it lives in the Title style
(parsing and cascade).

### 4.2 Every boundary is independent (D2)

The maximum is computed only between the two ¶s that touch. Spaces do not propagate:
a chain A(after=18) → empty(0/0) → B(before=6) produces 18 + 6 of total space, not
max(18, 0, 6) = 18 (evidence S26/S27/S28: 50,35 = 13,45 + 12,90 + 18 + 6 ✓).

### 4.3 The empty paragraph (D3)

A ¶ without visible runs advances by **one step** (R-02) computed on the font and
line spacing of the ¶ mark (pPr/rPr cascade as for any line); its
boundaries participate in D1/D2 like all the others. In the corpus the pilcrow inherits
the docDefaults (Cambria 11): an empty ¶ without an override advances with the
docDefaults step, not with the font of the neighboring ¶s.

### 4.4 Document start (D5)

The `before` of the first ¶ of the flow **is applied**: baseline = text_top + before + A
(evidence F01: 70,90 + 18,00 exact on Cambria).

### 4.5 Page end (D6, deferred to R-12)

The `after` of the ¶ that closes a page consumes no space: the page ends there. The
behavior of `before` at page start is governed by R-12 D4 (suppressed).

### 4.6 Units (D7)

`w:before`/`w:after` are twips; the layout computes in integer twips (`round_twips`,
R-06). The boundary between paragraphs is an integer number of twips.

## 5. Edge cases

- **after and before both absent**: space = 0, the boundary lines touch
  (baseline_prima(B) = baseline_ultima(A) + D(A) + A(B), as between lines of the same
  paragraph — consistency with R-02).
- **after = before**: the value wins once only (12/12 → 12, not 24).
- **Empty ¶ straddling a page end**: advances one step and participates in the
  boundaries;
  if it does not fit, the page closes (R-12).
- **First line of the document with before**: applied (D5).

## 6. Not covered (outside MVP / declared gaps)

- `contextualSpacing`, `beforeAutospacing`/`afterAutospacing`: **zero occurrences in the
  corpus** (census of 78 documents) → not modeled.
- Spacing between ¶s inside tables or around floating objects: outside the MVP
  perimeter.
- Interaction with keepNext/keepLines at page end: governed by R-12 D6/D7.
- **Border at page end/fit**: the contribution of `bordo_sotto` in the capacity test
  (`baseline + D + extra + bordo ≤ limit`) is not measured — in the corpus the Title is
  always ¶00 with a wide margin. Model: the border enters the ¶'s box and contributes
  to the fit; to be verified with a dedicated probe if a real document exercises it.
- **Border on the last ¶ of the document** and **border × widow/keep interaction**: not
  tested. Side/top borders and `w:between`: outside MVP (in the corpus only
  `bottom` appears, on the Title style).

## 7. Evidence (black-box, 10 Nov 2026)

Probe `probe2a` (A4, Cambria/Calibri, reference step 13,45 pt for the Calibri
pairs): measured extra space = top-delta − step:

| pair | after_A | before_B | measured extra | expected (max) | sum |
|---|---|---|---|---|---|
| S03→S04 | 18 | 6 | **18,03** | 18 ✓ | 24 ✗ |
| S05→S06 | 6 | 18 | **18,03** | 18 ✓ | 24 ✗ |
| S07→S08 | 12 | 12 | **12,03** | 12 ✓ | 24 ✗ |
| S09→S10 | 24 | 6 | **24,03** | 24 ✓ | 30 ✗ |

- empty ¶ (Calibri around, Cambria pilcrow): S11/[empty]/S13 = 26,35 = 13,45 + 12,90 ✓
  (D3: pilcrow step).
- Pairwise collapse: S26(18)/[empty]/S28(6) → total extra 24 = 18 + 6 ✓ (D2).
- Cross-size 26 pt Calibri Light → 11 pt with before=24: baseline-delta 55,75 =
  6,50 + 24 + 25,22 ✓; 11→26 without spacing: 28,03 = 2,75 + 25,22 ✓ (D4, with
  baseline reconstruction via the channel's `winAsc`, R-02 errata).
- Document start: F01 before=18 → 70,90 + 18,00 exact (`probe2b-report.txt`, Cambria) ✓ (D5).
- Corpus: leg-02 ¶04→¶05 gap 24,80 = step 14,80 + after 10,00 of the docDefaults ✓.

### 7.1 Evidence of the errata (probe5b, 11 Nov 2026)

Probe `probe5b_boundary.py` (report on the bench): control document
on the com-01 base (corpus template, direct formatting), 21 ¶ over 2 pages —
replicas of the Title→body boundary without border, mixed ¶s 26↔11 pt, non-degenerate
max test,
anchors, pBdr replicas. **15/15 boundaries and 25/25 intra-¶ steps exact (≤ 0,02 pt).**

| test | measured | amended law | rejected alternative |
|---|---|---|---|
| Q01→Q02 replica of f-01 without border | 31,95 | 31,95 ✓ | extra of B: 33,85 (−1,90) |
| Q02→Q03 A=Cambria 276, B=Calibri 276 | 29,60 | extra on A's single 1,90 ✓ | single of B 4,75 → 32,43 |
| Q03→Q04 A=Calibri 276, B=Cambria 276 | 36,70 | extra on A's single 4,75 ✓ | single of B 1,90 → 33,85 |
| Q05→Q06 Cambria 240→276 (same face) | 27,90 | extra of A (240) = 0 ✓ | extra of B → 29,80 |
| Q14→Q15 max(300,100) | 29,80 | max = 300tw ✓ | sum 400tw → 34,80 (−5,00) |
| Q17→Q18 pBdr space=4 sz=8 | 36,95 | +5,00 ✓ | — |
| Q19→Q20 pBdr space=0 sz=8 | 32,95 | +1,00 ✓ | — |
| Q07 intra-¶ transition 26→11 | 18,85 | extra of incoming line ✓ | departing → 21,70 |
| Q08 intra-¶ transition 11→26 | 32,45 | extra of incoming line ✓ | departing → 29,59 |
| Q00/Q11 doc-start/page anchors | 81,35/96,15 | `text_top (+before) + A` ✓ | winAsc → 95,66 |

Cross-confirmation on the corpus (probe_boundary.py): Subtitle→body 25,60 ✓, Heading1→body
16,50 ✓, Title→body 36,95 = 31,95 + 5,00 of the border ✓, Title→Subtitle 38,15 ✓, body→body
24,80 ✓ — all exact with the amended formula.
