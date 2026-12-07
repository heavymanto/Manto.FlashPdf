# R-15 — Duplicate `w:cols` in the `sectPr`: the first one wins

> English translation of [`../regole/R-15-cols-duplicato-nel-sectPr.md`](../regole/R-15-cols-duplicato-nel-sectPr.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 10 Nov 2026 — derived on bench evidence alone (corpus DOCX
> → LibreOffice 26.2.6.3 → PDF → poppler 25.07.0 `pdftotext -bbox`; no LibreOffice
> source read or translated). Serves: the `docx-model` parser ·
> Tests: L1 unit + regression cases already in the corpus (`shaping` L3 gate) ·
> From here one changes only with an ADR.

## 1. Purpose

Define how the parser reads a `w:sectPr` that contains **more than one `w:cols`
element**: which of the two determines the section's column layout. It is the rule
of «which `w:cols` do I count».

## 2. Origin of the rule

The freezing of the L3 baselines (class `columns`,
12 divergent ¶) found three documents of the corpus — `synthetic/mkt-09`,
`synthetic/mkt-10`, `synthetic/tec-10` — whose final `sectPr` carries the pair:

```xml
<w:cols w:num="2" w:space="425"/>
<w:cols w:space="720"/>
```

Census of 10 Nov 2026 (78 documents over 4 tiers):
the shape is identical in the three documents; duplicate `w:cols` appears nowhere else
in the corpus.

## 3. What the standard says

ECMA-376 defines `w:cols` as a child of `w:sectPr` (number of columns, gap, widths).
It does not say what to do when the element appears twice in the same `sectPr`: XML
valid per schema, semantically ambiguous. The golden decides it, in black and white
in §4.

## 4. The rule (D1)

When a `w:sectPr` contains multiple `w:cols` elements, **the first** wins; the
following ones are ignored. For the three corpus documents the modeled value of the
final section is therefore `Multiple { count: 2 }` with gap 425 twips.

## 5. What this rule does NOT cover

- **Column rendering**: `MultiColumn` stays among the unsupported
  features of the MVP: the text breaks at page width. This rule changes only the
  modeled value (and therefore the feature flag), not the way text breaks.
- **Generalization to other duplicate children of `w:sectPr`** (`w:pgSz`, `w:pgMar`,
  …): not measured; the rule holds for `w:cols` and nothing else. Generalizing is a
  deliberate future decision, on evidence.
- **Duplicates of other document elements** (outside the `sectPr`): out of scope.
- `w:cols` with `w:equalWidth="0"`, explicit widths per column: not present in the
  corpus, not measured.

## 6. Evidence collected (10 Nov 2026, local bench)

| Artifact (bench script) | What it proves |
|---|---|
| `rawsect.py` (dump of the final `sectPr`s) | the three documents carry the pair (`num=2 space=425`, then `space=720`), identical shape |
| `colgeom.py` (`pdftotext -bbox`, mkt-09 p. 4) | the golden renders **2 columns** with all the text in the left column: x0 = 42.60 (margin), x1 ≈ 286.7 → column width ≈ 244.1 pt = usable page − gap 425 twips (21.25 pt) |
| `colcensus.py` | unique shape in the 3 documents, no other duplicate `w:cols` in the corpus |
| L3 gate `corpus_lines.rs` | the model (which applies the last → `Single`) breaks at the page edge → 12 divergent ¶ frozen with reason `columns` |

The gap declared by the second element (720 twips) appears in no measurement: the
golden does not apply it at all.

## 7. Ratified decisions (10 Nov 2026)

| # | Decision | Rejected alternative |
|---|---|---|
| D1 | Duplicate `w:cols` in the same `sectPr`: the first wins, the following ones are ignored | the last wins (the model's current behavior, disproven by the bench); merging the attributes of the two elements |
