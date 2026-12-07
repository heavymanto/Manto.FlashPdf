# R-02 — Line spacing: the vertical step between lines

> English translation of [`../regole/R-02-interlinea.md`](../regole/R-02-interlinea.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 10 Nov 2026 — derived black-box with decisions D1–D9
> (D7 = `atLeast` ratified on probe evidence alone, gap §5.1 declared), on bench
> evidence alone (DOCX probes → LibreOffice 26.2.6.3 → PDF → poppler 25.07.0
> `pdftotext -bbox-layout`; no LibreOffice source read or translated). Used for:
> the `shaping` crate (lines) · Tests: L1 unit + L2 golden (seesaws) · From here
> changes happen only via ADR.

> **Ratified errata · 10 Nov 2026**: §6
> declared "kerning absent from the corpus" — false. The L3 baseline freeze
> documented
> `w:kern val=28` present at 26 pt on the Title/Titolo styles of 11 ¶ of the corpus (expected
> class `title-tracking`): `val=28` is the threshold in half-point (14 pt) below which
> kern is inactive — consistent with kern-off at body 10–11 (probes) and kern active at 26
> (titles). The kern-off policy remains valid for the body (evidence-based, §7); kern above
> the body threshold and tracking remain post-MVP (gap declared in the shaping TDD report).

> **Ratified clarification note · 11 Nov 2026 (layout RED stage, probe5b probe)**:
> the extra "computed on the incoming line" (§4.4) holds **within the same paragraph**.
> The first test with different singles between consecutive lines (26 pt ↔ 11 pt
> transitions within the same ¶, probe5b Q07/Q08) confirms it: 18,85 and 32,45 exact with
> the extra of the single of the incoming line. At the **boundary between paragraphs** the
> extra that survives in the step is instead the one of the **last line of the departing
> paragraph** (rule and single
> of A) — boundary law in R-04 §4.1 errata. The intra-¶ formula and
> `shaping::line_advance_tw` remain **unchanged**; the boundary step has its own
> dedicated function (`shaping::boundary_advance_tw`, I-05 amendment).

> **Ratified errata · 10 Nov 2026 (cross-cutting discovery)**: the probes that
> validated the formula were measuring **Cambria**, not Calibri: runs inherited without
> `w:rFonts` resolve the minor theme of the generator's template (python-docx), which is
> Cambria (the major is Calibri; consistent with the corpus font census: "Cambria 78 PDF",
> "Calibri 65 PDF" = heading/major). The formula is per-face and remains **unchanged and
> confirmed on three faces** with the real hhea of the bench's TTFs:
> Cambria 11 single = 12,90 pt ✓, Calibri 11 = (1536+452+512)/2048×11 = 13,43 ✓,
> Calibri Light 26 = 31,74 ✓. Channel note: poppler's
> bbox (`-bbox`/`-bbox-layout`) is `winAsc+winDesc` tall (Calibri 11: 13,42 ✓), so the
> baseline is reconstructed from the ref as `baseline = yMin + winAsc_pt`; the model
> keeps using the hhea above. The template's docDefaults carries
> `after=200, line=276 auto`: the corpus body travels at 1.15 line spacing (measured
> step 14,80 on leg-02 ✓) — detail recorded in R-04 §7.

## 1. Purpose

Define the vertical step between two consecutive lines **of the same paragraph**: from which
font metrics a run's ascent and descent are born, how the box of a mixed line is built,
which formula links `lineRule` (`auto`/`atLeast`/`exact`) to the observed step,
and where the roundings fall. This is the "how far the baseline drops" rule.

## 2. Origin of the rule

Four sources, all bench-side (10 Nov 2026; key numbers in §7):

1. **probe1** (`probe-report.txt`): lineRule × body size matrix (9/10/11/16/26 pt) × 6 bench
   families (Calibri, Calibri Light, Cambria, Consolas, Georgia, Trebuchet MS); checks
   kerning (`w:kern`), ligatures and `vertAlign`.
2. **probe3** (`probe3-report.txt`): 38 points M1–M38 with **mixed** lines per family and
   body size — verification of the step formula and of the placement of the gap.
3. **Corpus census** (`testbench\reports\lines-census.txt`, 78 documents; tool
   `testbench\tools\census_lines.py`, promoted from scratch): what of §4 the corpus
   actually exercises (and what it does not).
4. **Font metrics** (`metrics-out.txt`, ttf-parser on the bench's system faces):
   hhea/typo/win table for the 6 families, to decide *which* metric the golden uses.

## 3. What the standard says (ECMA-376 / ISO 29500)

`w:pPr/w:spacing` carries `w:line` (twentieths of a point) and `w:lineRule`
(`auto` | `atLeast` | `exact`): `auto` interprets `w:line` as a multiple of single
line spacing (240 = 1×, 276 = 1,15×, 360 = 1,5×); `atLeast` as an absolute minimum in twips;
`exact` as the exact height of the line in twips, even at the cost of clipping the content.
The standard does **not** say which font metric defines the line height nor how different
runs combine: the golden decides that, in black and white in §4.

## 4. The rule

### 4.1 Run metrics (D1, D2)

For a run with a face resolved by R-10 (family F, upm U) at body size `s` pt:

```
ascent(run)  = (hhea_asc + hhea_gap) / U × s     [pt]
descent(run) = (−hhea_desc)        / U × s       [pt]   (hhea_desc is negative in the file)
single_tw(run) = round( (hhea_asc + hhea_gap − hhea_desc) / U × s × 20 )   [twip]
```

- the metric is **hhea** (Horizontal Header), not OS/2 typo nor win (D1);
- the **line gap goes into the ascent**, not into the descent and not split (D2).

### 4.2 The line box (D3)

A line is the set of runs that share the baseline. The line has no height of its own:
it is a pair

```
A(line) = max over the ascents of the runs of the line      [pt]
D(line) = max over the descents of the runs of the line     [pt]
```

Each run carries its own gap inside its own ascent; the max wins (D3).

### 4.3 The step between lines (D4)

Between line *i* and line *i+1* (same paragraph):

```
step(i → i+1) = round_twips( D_i + A_{i+1} ) + extra_{i+1}        [twip]
round_twips(x_pt) = round( x_pt × 20 )        (rounding to the nearest twip)
```

The natural term **uses the ascent of the next line**: the distance between baselines is
"how far I drop below the line above" + "how far I rise above the baseline below", and the
second piece belongs to the arriving line. `extra` depends on the paragraph's `lineRule` and is
always computed with the values of the **next line** (D4).

### 4.4 The line "single" (D5)

```
single_tw(line) = max over the runs of the line of single_tw(run)         [twip]
```

For single-font lines it coincides with `single_tw` of the only run; for mixed lines the
run with the largest single wins, not the ascent-dominant run nor an average (check M18).

### 4.5 `lineRule = auto`, `w:line = L` (D6)

```
extra_{i+1} = trunc( (L − 240) / 240 × single_tw(line i+1) )       [twip]
```

L = 240 → extra = 0 (single line spacing); L = 276 (corpus default) → extra =
trunc(0,15 × single); L = 360 → extra = trunc(0,5 × single).

### 4.6 `lineRule = atLeast`, `w:line = N` (D7)

```
extra_{i+1} = max( 0, N − single_tw(line i+1) )                    [twip]
```

The comparison is between `N` and the single of the arriving line, not with the natural
step: if the mixed line is already taller than its single, the step stays the natural one.

### 4.7 `lineRule = exact`, `w:line = N` (D8; **errata 12 Nov 2026**)

```
extra_{i+1} = N − round_twips( D_i + A_{i+1} )                     [twip]
```

The step is exactly `N`: the content does not count, `extra` can be negative (tight or
overlapping lines, touching glyphs).

> **Ratified errata · 12 Nov 2026 (probe-exact probe)** — The
> intra-¶ step stays `N` (unchanged). In addition, the **vertical box of the line**
> is `N` with the baseline at 80%: `a = round(0,8·N)`, `d = round(0,2·N)` in
> twips (the sum gives exactly N: `0,8N` and `0,2N` never land on a
> tie). The box parts **replace** the line's A and D in every vertical
> use: natural term of the ¶ boundary (R-04 §4.1 errata), page-top anchor,
> capacity tests, render box. **Flat** split: independent of
> the face (Cambria and Calibri verified), of N (280/400/700/200 tw) and
> **without clamp** when N < single (the line clips the content, D8; N=200 on
> Cambria 11: steps exactly 10,00). The line's `single_tw` stays the font
> one (never consumed by the exact rules). Evidence: 16/16 boundaries + 3/3
> page-top anchors + 19/19 exact intra-¶ steps ≤ 0,03 pt
> (probe report on the bench). Declared gaps: capacity at
> page bottom with box descent (box-coherent model, not probed), page-top
> anchor at document start with `before` + exact (composition of the laws, not
> probed), empty exact ¶ (by construction), pBdr under an exact ¶ (not probed).

### 4.8 `vertAlign` super/subscript (D9)

`w:vertAlign` = `superscript`/`subscript` shifts and shrinks the rendered glyph but does
**not modify** the ascent/descent/single the run contributes to the line: the run keeps
counting with its font's metric at its body size (probe1 check: no measurable effect).

### 4.9 Units and roundings

The computation happens in f64 pt (R-06: rounding to 4 decimals only at PDF emission);
`round_twips` rounds to the nearest twip (half-away-from-zero assumed, no verified
point lands on the tie); `trunc` truncates toward zero; `extra` is always an integer twip.

## 5. Declared edge cases

1. **`atLeast` is not exercised by the corpus** (0 occurrences over 78 documents): D7 rests
   solely on the probe1 probe.
2. **`exact` in the corpus** appears only in f-06 (3 paragraphs, `line=280`): verified there
   and on the probes.
3. **`vertAlign`**: "no effect" and "effect below the rounding-to-twip threshold" are
   indistinguishable with this measurement channel; the simple reading is ratified.
4. **`w:line` without `w:lineRule`**: not present in the corpus nor in the probes — behavior
   not measured, declared open.
5. **`L < 240`** (compressed line spacing): the auto formula would give a negative extra;
   not exercised by corpus nor probes — declared open.
6. **Gap of different families on the same line**: verified that the gap sits in the
   ascent (M38); the cross-comparison between gaps of different families is not separable
   with the probes made — the max of the ascents is assumed to already include the
   respective gaps (D3).

## 6. What this rule does NOT cover

- **Gap between paragraphs** (`w:before`/`w:after`, `contextualSpacing`, first baseline of
  the paragraph, `w:id` of the previous sibling): that is a separate rule.
- **Kerning**: absent from the probes and from the corpus body, but present at 26 pt on the
  Title styles (`w:kern val=28`, threshold 14 pt in half-point — errata of 10 Nov 2026 at
  the top of the file; L3 class `title-tracking`); kern above threshold and tracking are
  outside the MVP perimeter.
- **Ligatures**: metrically neutral (±0,02 pt on the probes); they belong to shaping I-05.
- Tables, fields, `w:snapToGrid`, document grid.

## 7. Evidence collected (10 Nov 2026, local bench)

| Artifact (bench probes) | What it proves |
|---|---|
| `probe-report.txt` (probe1) | lineRule × body × 6 families matrix; hhea chosen (Georgia 11: hhea 12,50 vs typo 11,75; Trebuchet 11: 12,75 vs 10,35); `w:kern` absent; ligatures ±0,02 pt; `vertAlign` no effect |
| `probe3-report.txt` (probe3) | 38/38 points M1–M38: §4.3 formula verified (deviation ≤ 0,05 pt); M18: single of mixed line = max over runs; M38 (Calibri Light 26 above, Cambria 11 below): step 16,95 = 6,50 + 10,45 → the gap sits in the ascent |
| `testbench\reports\lines-census.txt` (tool `testbench\tools\census_lines.py`) | corpus: docDefaults `line=276 auto`, Header/Footer/Title/Caption styles `line=240 auto`, f-06 `exact 280` ×3 + `auto 360` ×1; `atLeast` 0 occurrences; 7 901 paragraphs, 1 405 403 characters |
| `metrics-out.txt` | hhea/typo/win of the 6 families (e.g. Cambria: asc 1946, desc −455, gap 0, upm 2048) |

Reference metrics (Cambria 11 pt): ascent 10,45 pt, descent 2,45 pt, single 258 tw
(12,90 pt).

## 8. Minimal example

Cambria 11 paragraph, `lineRule=auto L=360` (1,5 lines). Each line: A = 10,45, D = 2,45,
single_tw = 258.

```
step = round_twips(2,45 + 10,45) + trunc((360−240)/240 × 258)
     = round(258,0) + trunc(129,0) = 258 + 129 = 387 tw = 19,35 pt
```

Same paragraph with `exact 280`: step = 280 tw fixed (extra = 280 − 258 = 22).

## 9. Ratified decisions (10 Nov 2026)

| # | Decision | Rejected alternative |
|---|---|---|
| D1 | hhea metric for ascent/descent/single | OS/2 typo (Georgia/Trebuchet refute it), OS/2 win |
| D2 | line gap in the ascent | in the descent, split (M38) |
| D3 | line box = max ascents / max descents | single dominant run, average |
| D4 | step = round_twips(D_i + A_{i+1}) + extra, ascent of the next line | ascent of the line above; extra on the line above |
| D5 | single of mixed line = max of the runs' singles | single of the dominant run, average (M18) |
| D6 | auto: extra = trunc((L−240)/240 × single_tw(next line)) | round instead of trunc; single of the line above |
| D7 | atLeast: extra = max(0, N − single_tw(next line)) | comparison with the natural step |
| D8 | exact: step = N, extra can be negative | clamp to 0 |
| D9 | vertAlign sup/sub without effect on line metrics | reduced metric of the super/subscript glyph |
