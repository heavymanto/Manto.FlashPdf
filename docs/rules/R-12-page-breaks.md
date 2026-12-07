# R-12 — Page breaks

> English translation of [`../regole/R-12-interruzioni-di-pagina.md`](../regole/R-12-interruzioni-di-pagina.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 10 Nov 2026 — derived black-box with decisions D1–D9
> (gaps §6 declared), on bench evidence alone (DOCX probes → LibreOffice 26.2.6.3 →
> PDF → poppler 25.07.0 `pdftotext -bbox-layout` + corpus leg-02/f-10/f-12/f-14; no
> LibreOffice source read or translated). Serves: the layout (crate `layout`) ·
> Tests: L1 unit + L3 page count of the text-only slice and stress · Changes here
> only via ADR.

## 1. Purpose

Define when a line moves to the next page: the page area, the entry criterion, the
fate of `before` at the top of a page, widow/orphan control
(`w:widowControl`), the `w:keepNext`/`w:keepLines` constraints, and the behavior of
explicit breaks (`w:br type=page`, section break). It is the rule of "when the
page turns".

## 2. Origin of the rule

Three sources, all bench-side (10 Nov 2026):

1. **probe2b** (`probe2b-report.txt`): calibration round 1 — page capacity 54
   lines (Cambria 11 single, pitch 12.90, area 70.90–771.00 pt), first line at
   exact text_top.
2. **probe2c** (`probe2c-report.txt`): round 2, 17 pages, blocks separated by hard
   breaks: T1/T2 (before at the top of a page), P1/P2 (before in the fit), W1–W4
   (orphan/widow × widowControl on/off), K1/K2 (keepNext/keepLines).
3. **Corpus** (`probe3-report.txt`, ¶→lines alignment 26/26): leg-02 (geometric
   break ¶11/¶12), f-10 (widow control on a 2-line ¶), f-12 (br page +
   Heading1 before=480), f-14 (section break nextPage).

## 3. What the standard says (ECMA-376 / ISO 29500)

`w:sectPr` carries `w:pgSz` and `w:pgMar` (geometry), `w:type` (kind of the section
jump, default `nextPage`). `w:br w:type="page"` interrupts the page.
`w:widowControl` switches widow/orphan control on/off (default on). `w:keepNext`
keeps the paragraph with the next one, `w:keepLines` forbids internal splitting. The
standard does not quantify widow/orphan control nor the fate of spacing at the top of
a page: the golden decides it (§4).

## 4. The rule

### 4.1 Page area (D1)

For every section: `text_area = pgSz − pgMar` (top/bottom/left/right, twips). Header and
footer live in the margin and **do not reduce the area** (the text-only slice has no
header/footer content; header overflow into the body is outside MVP).

### 4.2 Entry criterion (D2)

A line enters the current page if:

```
baseline + D(line) ≤ lower_limit        [integer twips]
```

The paragraph's `before` contributes to the positioning (and therefore the fit) of
the first line: the first line enters if `last_previous_baseline + D +
max(after, before) + A + D ≤ limit` (R-04's D1 for the boundary). The extra leading
of multiple line spacings (R-02) sits in the pitch toward the next line and
**not** in the current line's footprint.

### 4.3 The line that does not fit (D3)

It opens a new page: first baseline = `text_top + A(line)`. The flow resumes
from the rejected line (no line is lost, none is reordered).

### 4.4 `before` suppressed at the top of a page (D4)

After a natural break, hard break (`w:br type=page`) and section break, the `before`
of the first ¶ opening the page **is not applied** (baseline = text_top + A).
`before` instead stays applied at the start of the document (R-04 D5).
Symmetrically, the `after` of the page's last ¶ does not consume space (R-04 D6).

### 4.5 Widow/orphan control (D5, `w:widowControl`, default ON)

A split ¶ must have **at least 2 lines per side**:

- if a single line would remain at the bottom of the page (orphan), or a single
  one would arrive at the top of the next page (widow), the break point
  **moves back** until both sides have ≥ 2 lines;
- if that is impossible (residual insufficient for 2 pitches, or a ¶ of 2–3
  lines), the ¶ goes **whole** to the new page (0 + n).

With `w:widowControl w:val="0"` the break is purely geometric (D2/D3 only).

### 4.6 `w:keepNext` (D6)

If the first line of the next ¶ does not fit on the same page, the ¶ with
`w:keepNext` moves whole to a new page, recursively over chains of keepNext
¶s.

### 4.7 `w:keepLines` (D7)

A ¶ with `w:keepLines` is never split: if it does not fit whole in the residual, it
goes whole to a new page. It prevails over D5 (the wholeness constraint is stronger
than the 2+2 constraint).

### 4.8 Explicit page break (D8)

`w:br type=page` closes the current page: the line containing the break ends
there; the following content restarts from D3 (new page, `before` suppressed for the
first ¶, D4).

### 4.9 Section break (D9)

The ¶ carrying `sectPr` in its own `pPr` closes the section (the ¶ itself belongs
to the section it closes). The next section starts according to `w:type`; absent =
`nextPage` = new page with its own geometry (D1). The modeled value of
`w:cols` follows R-15 (the first wins), but multi-column rendering stays outside
MVP.

## 5. Edge cases

- **First page**: the flow starts at `text_top + before(first ¶) + A` (R-04 D5).
- **¶ opening a page with keepNext × keepLines**: both constraints accumulate
  (the whole block moves).
- **Empty ¶ at the end of a page**: it advances by one pitch (R-04 D3); if it does
  not fit, it closes the page without opening any visible content.
- **Document ending exactly at the limit**: no final empty page (the last page is
  the one containing the last line).
- **One-line ¶ that does not fit**: new page, no involvement of D5 (a 1-line
  ¶ is not split).

## 6. Not covered (outside MVP / declared gaps)

- Multiple columns, `w:type continuous`, floating objects, footnotes,
  tables as layout anchors: post-MVP.
- Headers/footers overflowing into the body (clean slice, zero content).
- keepNext × widow control interaction, simultaneous on the same boundary: the
  simple case is covered by K1; the long chain with internal splitting is a
  declared gap.
- `w:br type=column` and column breaks: outside MVP (R-15).

## 7. Evidence (black-box, 10 Nov 2026)

Probe `probe2c` (A4 com/tec: area 70.90–771.00 pt; Cambria 11 single, pitch 12.90;
capacity 54 lines — `probe2b-report.txt` round 1):

| test | case | result |
|---|---|---|
| capacity | 54 single-line | 54th yMax = 767.49 ≤ 771 ✓; 55th 780.99 > 771 ✗ (D2) |
| T1 | before=240, first ¶ after natural break | yMin = 70.90 exact → **before suppressed** (D4) |
| T2 | before=240 after `w:br type=page` | yMin = 70.90 → **before suppressed** (D4, D8) |
| P1 | before=3, residual 16.41 | fits: 754.59 + 3 + 12.90 = 770.49 ≤ 771 ✓ to the hundredth (D2: before contributes) |
| P2 | before=300, residual 16.41 | new page (D2/D3) |
| W1 | orphan (1 line at bottom), control ON | **0+5**: ¶ whole on new page (D5) |
| W2 | widow (1 line at top), control ON | **3+2**: break moved back (D5) |
| W3 | orphan, control OFF | **1+4**: purely geometric |
| W4 | widow, control OFF | **4+1**: purely geometric |
| K1 | keepNext (heading that would fit) | **pulled to a new page** with the following ¶ (D6) |
| K2 | keepLines (2+3 split allowed) | **0+5**: ¶ whole on new page (D7) |

Corpus (`probe3-report.txt`, ¶→lines alignment 26/26 on the slice):

- **leg-02** (synthetic and laundered, 2 pages): geometric break between ¶11 and ¶12
  (¶12-L1 would have baseline+D ≈ 767 > limit 756.85); ¶12 whole on page 2 from
  top 85.05 (D2/D3). Inter-¶ gap = pitch 14.80 + after 10 (docDefaults) — R-04 ✓.
- **f-10** (2 pages, no br): ¶08 (2 lines) whole on page 2 — the split would have
  been 1+1, forbidden by D5; the residual space (26.01) would have let the first
  line in (10 + 12.90 ≤ 26.01) ✓ D5 on a real case.
- **f-12** (brPage=2): Heading1 `before=480` at the top of a page after
  `br type=page` → yMin = top + 0.26 (only the Δ A−winAsc of the channel's
  Calibri 14) → **before suppressed here too** ✓ D4/D8; the empty ¶s with br
  close the page without consuming a new one.
- **f-14** (2 sections): `sectPr` in the pPr of an empty ¶ → section 2 (reduced
  format, lower limit 524.40) starts on a new page from the top ✓ D9/D1.
