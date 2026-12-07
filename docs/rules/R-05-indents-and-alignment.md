# R-05 — Indents and alignment in the line-breaking thread

> English translation of [`../regole/R-05-rientri-e-allineamenti.md`](../regole/R-05-rientri-e-allineamenti.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 10 Nov 2026 — derived black-box with decisions D1–D5, on bench
> evidence alone (census + x geometry of the refs; no LibreOffice source read or
> translated). Serves: the line width fed into R-03 and the layout (crate `layout`),
> the rendering of alignment (crate `pdf-out`) · Tests: L1 unit + L3 page count ·
> Changes here only via ADR.
>
> **Ratified errata · 13 Nov 2026 (probe-numbering probes)**: §4.6
> adds the suppression law for numPr without a list — a `w:numPr` with
> `w:numId` = 0 or not defined in `word/numbering.xml` switches off the entire `w:ind`
> of the **style chain** (left, firstLine, hanging); the direct indent survives.

## 1. Purpose

Define how `w:ind` (left, right, firstLine, hanging) narrows the R-03 line-breaking
thread line by line, and clarify that `w:jc` does not take part in line breaking.
It is the rule of "how wide the line is and where it starts".

## 2. Origin of the rule

Two sources, all bench-side (10 Nov 2026):

1. **Census + x geometry** (`probe4_indents.py` → `probe4-report.txt`): for the
   text-only slice (26 documents), inventory of direct and style-derived `w:ind`/`w:jc`,
   with the real x0/x1 position of every line of the ref (f-05: the only bearer of
   direct indents; measured offsets 36.0 and 28.35 pt).
2. **L3 line classes** (`testbench\reports\lines-l3.txt`): 24 ¶ `hanging` + 3
   `first-line` diverging because the first line fell outside the thread — evidence
   that indents must enter line breaking (this rule).

## 3. What the standard says (ECMA-376 / ISO 29500)

`w:pPr/w:ind` carries `w:left`, `w:right` (paragraph indent), `w:firstLine`
(additional indent of the first line), `w:hanging` (negative indent of the first
line: the first line sticks out to the left). `firstLine` and `hanging` are mutually
exclusive and `firstLine` wins if both are present. `w:jc` (left, center, right, both,
distribute) aligns the lines within the available width. The standard does not spell
out the interaction with line breaking: the golden decides it (§4).

## 4. The rule

### 4.1 Thread width (D1)

The width available for the line breaking (R-03) of a line is:

```
line_width = column_width − left − right        [twip]
```

with `left`/`right` resolved from the style cascade + direct values (contract I-03,
`docx-styles`), for the paragraph owning the line.

### 4.2 The first line (D2)

The effective left margin of the **first line** of the paragraph is:

```
first_line_left = left + firstLine        (if w:firstLine)
first_line_left = left − hanging          (if w:hanging)
```

`right` is unchanged. If both `firstLine` and `hanging` are present, `firstLine`
wins (OOXML semantics).

### 4.3 The following lines (D3)

All lines after the first use `left` (and `right`) as effective margins.

### 4.4 `w:jc` does not break (D4)

Alignment (`left`/`both`/`right`/`center`) redistributes the intra-line space
after line breaking: it changes neither the break points nor the number of lines. It is
transparent to the layout; the PDF rendering honors it. (Indirect evidence: the L3
golden of the lines reproduced the line flow of the justified refs — `both`, 62 ¶ in
the slice — with width alone.)

### 4.5 Indents survive page boundaries (D5)

Unlike `before` (R-12 D4), indents are **never zeroed** at the top of a page or after
breaks: the first line of a ¶ split across pages that continues on a new page is an
internal line (uses `left`, D3); the ¶'s first line uses the first-line indent
whichever page it lands on.

### 4.6 numPr without a list switches off the style-chain indent (**errata 13 Nov 2026**)

When the paragraph carries a `w:numPr` **with** `w:numId` (from the effective one:
direct or from the style chain) whose value is **0** or a numId that
`word/numbering.xml` does **not** define, the entire `w:ind` of the style chain is
**suppressed** for that paragraph: left, firstLine and hanging do not apply (D1–D3
compute on the full column thread). The **direct** indent (`w:ind` in the
paragraph's `w:pPr`) survives intact. A `w:numPr` without `w:numId` (only
`w:ilvl`, or nothing) remains "no numbering": the style chain applies normally
(R-01 par. 5).

> **Ratified errata · 13 Nov 2026** —
> Black-box evidence: three probes (report
> 13 cases, base com-03 with the same styles/numbering as the corpus, golden
> LibreOffice 26.2.6.3 vs current build, xMin per line via `pdftotext
> -bbox-layout`). Key cases (Δ from the margin): ListParagraph (style left=720)
> + dangling numId 102 → golden **+0.00** (us +36.00 — the numbering class,
> 121 ¶); ListParagraph alone → +36.00 (the chain applies); direct
> indent 720 + dangling → **+36.00** (the direct one survives); **custom style**
> ind 720 + dangling → +0.00 (the suppression belongs to the numPr,
> style-agnostic); custom style **firstLine**=720 + dangling → +0.00 on the first
> line too (the entire chain `w:ind` falls); numId **0** → +0.00 (the golden
> treats it like the dangling one — a declared deviation from the ECMA reading
> "numbering removal"); numPr **without** numId → +36.00 (no numbering, normal
> chain); numId **defined** with level `left=1440 hanging=360` → marker at
> +54.00 (= left−hanging) and the following ones at +72.00 (= left): the level
> geometry **replaces** the style indent — this branch stays outside MVP (§6).

## 5. Edge cases

- `firstLine` = `hanging` = absent: first line and following at the same thread (D1/D3).
- `hanging` ≥ `left`: the first line can reach the column's left margin
  (f-05: hanging 567 + left 567 → first line flush, following at +28.35 pt ✓).
- Continuation line after a line `w:br`: it is an internal line (D3), the first-line
  indent does not reapply.
- Zero or negative residual width after the indents: R-03 D7's emergency cut fires
  (safety net; absent in the corpus).

## 6. Not covered (outside MVP / declared gaps)

- Negative indents that spill into the page margin (absent in the corpus).
- `w:ind` resolved from numbering with a **defined numId** (`w:ind` in `w:lvl`): the
  level geometry replaces the style indent in the golden (probe F:
  marker at left−hanging, text at left) and the marker is rendered —
  numbering rendering stays post-MVP; the corpus has **zero** ¶ with a defined
  numId (declared gap of numbering). The **dangling** branch is instead covered
  by §4.6 (errata 13 Nov 2026): the `numbering` L3 class of the lines (121 ¶) was
  born from the style indent that the golden does not apply.
- `w:jc` distribute/justify-kashida and vertical alignment: post-MVP.
- Indents inside tables/cells (outside the pagination gate's scope).

## 7. Evidence (black-box, 10 Nov 2026)

- **f-05** (the only ¶ of the slice with direct indents): `left=720` ×3, `firstLine=567`
  ×3, `hanging=567`+`left=567` ×3. In the ref (`probe4-report.txt`): left
  offsets 36.0 pt (= 720 twips) ×8 and 28.35 pt (= 567) ×8; first-vs-previous
  delta −28.4 ×5 and +28.4 ×4 → **firstLine moves only the first line (+28.35),
  hanging brings the first line to left−hanging** (first line flush = 0, following at
  +28.35) ✓ D2/D3.
- Styles with indents defined in the templates (List/List2/List3, ListParagraph left=720,
  IntenseQuote left=right=936): present in all 16 synthetic+features templates and
  in the 10 laundered ones (localized names), but **not referenced by any ¶ of the
  text-only slice** — they are in documents 03–10 (outside the pagination gate's
  scope, L3 line classes).
- Direct `w:jc` in the slice: `both` ×62, `right` ×5, `center` ×3 (probable leg-01/02
  and features); no effect on the line flow compared to width alone ✓ D4.
- **Numbering census (13 Nov 2026)**: 319 numbered ¶
  in the corpus, **all** with a dangling numId (101 ×45, 102 ×255, 103 ×19), all
  `pStyle=ListParagraph` with chain `ind left=720` and no direct indent, 37
  documents; `numbering.xml` defines 1–9 (without level ind) never
  referenced. Probes `probe_numbering_indent{,2,3}.py` (13 cases): table in
  §4.6. In the corpus zero ¶ with a defined numId and zero numId=0 (the law covers
  them for completeness, round 3 probe).
