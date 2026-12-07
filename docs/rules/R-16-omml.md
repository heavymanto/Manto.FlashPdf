# R-16 — OMML (math equations): font map, geometry and spacing

> English translation of [`../regole/R-16-omml.md`](../regole/R-16-omml.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 22 Nov 2026 — derived on bench evidence alone (corpus and
> campaign DOCX → LibreOffice 26.2.6.3 → PDF → interpreted content stream,
> ToUnicode, `/Widths`, TTF bbox, `pdftotext -bbox`; no LibreOffice source read
> or translated). Serves: the `docx-model` parser (`MathZone` vocabulary) ·
> `engine` (equation box composition) · `layout` (line-box) · `pdf-out` (emission) ·
> Tests: L1 unit per stage + slow-lane gate with deliberate re-freezes ·
> From here one changes only with an ADR.

## 1. Purpose

Define how LibreOffice renders the OMML equations (`m:oMath`) of the **ratified minimal
perimeter**: text runs `m:r`/`m:t`, fraction `m:f`, superscript `m:sSup`, subscript
`m:sSub`, wrapper `m:oMathPara`. It is the rule of «how an equation is drawn»:
which font, which size, where baseline, bar and scripts sit, how much space
there is between one atom and the next.

## 2. Origin of the rule

The last `diverso` residual of the quality campaign (sci-10, SSIM 0.7677) is the only
OMML carrier over 128 documents (78 corpus + 50 campaign). The bench's repeatable
census (`census_omml.py` → `testbench\reports\omml-census.txt`) counted:
2 carriers, both sci-10 (corpus: 2 bare `m:oMath`; campaign: the same equations
re-normalized by Word into `m:oMathPara` + `m:ctrlPr` + `w:rPr/w:rFonts` inside the
`m:r`, identical content). All the rest of OMML (`m:d`, `m:rad`, `m:nary`,
`m:mat`, `m:func`, `m:bar`, …) is absent from the corpus and the campaign.

The step-0 probes measured the complete vocabulary of the perimeter and beyond
(subscript, style no-op, wrapper), on hand-crafted documents converted with the golden
master and measured in the content stream.

## 3. What the standard says

ECMA-376 defines the OMML grammar (Office Math Markup Language): zones `m:oMath`,
runs `m:r` with text `m:t`, structures `m:f`/`m:sSup`/`m:sSub`/`m:d`/`m:rad`/….
The standard defines **no** rendering metric: fonts, sizes, positions and
spacing are the renderer's decisions. The golden decides them, in black and white
in §4.

## 4. The rule (L1–L12)

Units: em = math size (12 pt by default); hhea metrics of LiberationSerif-Italic:
asc 0.8911, desc 0.2163 (LSI); true hmtx side bearings per glyph.

### L1 — font map (fixed, ignores the ¶ size)

The host ¶'s font (Cambria 11 in the corpus) **does not apply**. Mapping
measured run by run in the golden and in the probes:

- Latin and Greek letters (x, b, E, m, c, a, Δ, α, β, …) → **LiberationSerif-Italic**;
- digits and `=`, `+`, `-` → **LiberationSerif** (upright);
- `±`, `√` → **LiberationSerif-Italic** (empirical);
- `×`, `≤` → **LiberationSerif-Italic** (pair probe: LSI run);
- parentheses `( ) [ ] { } |` → **OpenSymbol** (the golden's font, outside the
  minimal perimeter: the carriers' equations contain none).

Not sampled: `÷`, `≥`, `\` (expected LSI by family, gap §5.2).

### L2 — size

- Math size = **12.00 pt** fixed (LO Math default): independent of the ¶'s
  size (Q14: the ¶'s `w:rPr sz` does not scale), of `w:rPr/w:sz` inside `m:r`
  (F10: no-op) and of `m:sty` (F08 `p`, F09 `bi`: no-op — the L1 map always
  wins).
- Superscript/subscript: size **0.60 ×** the parent's; recursive when nested
  (0.597 ≈ 0.60).
- Nested fractions: **full size, no scaling** (F03: a, b, c all 12.00 —
  different from the Word/TeX convention).
- LO emission: script structures reduce the main run's size to
  11.88–11.92 with compensating hscale 1.006–1.0075 (product ≈ 12.00 ± 0.05):
  a channel artifact (L11); the implementation emits exactly 12.00, hscale 1.

### L3 — fraction, vertical geometry (em at 12 pt, main baseline = baseline of the preceding text)

- **Axis**: bottom of the bar = main baseline **+ 0.2533 em** (3.04 pt);
  bar thickness **0.05 em** (0.598 pt), fill `f*` (existing rules channel).
- num baseline = bar top + desc(LSI) + **0.05 em** (ink-to-ink gap bar↔num).
- den baseline = bar bottom − (asc(LSI) + **0.05 em**).
- Checks: sci-10 equation 1 (3.189/11.26 pt), F02 (3.20/11.30), F03 nested
  (both bars), oMathPara and inline (same constants).
- **The fraction as an atom sits on its own den's baseline** (F03: the
  inner fraction in num has baseline = its own den's baseline, and the outer
  one's num inherits it: 679.54 = 676.34 + 3.20 ✓).

### L4 — fraction, horizontal box

- Bar width = **ink box of num∪den padded by G/2 per side**
  (G = 5/24 em, see L7): F02 left pad 1.242 pt / right pad 1.235 pt
  (G/2 = 1.25); F07 `( b/a )`: the fraction's bar and box start at G from the
  parenthesis's ink. The large rects (h 13–43) in the content stream are
  invisible clips, not ink.

**Errata (22 Nov 2026, probe `probe_frac_num.py`, ratification deferred to the
T27 series review):** the formulation above covers only the case of num and
den both centered. The complete law of the horizontal box (13 R cases + three
controlled copies of the golden, analysis in `probe-fracnum-analysis.txt`):

- **Bar**: `x0 = slot`, `width = max(ink_w(num), ink_w(den)) + G`
  (slot = ink_end(previous atom) + G, law L7).
- **Num and den, independent**: if the first glyph of the chain is an **ASCII
  sign `+` or `-`**, its ink starts **flush** with the bar
  (`ink_x0 = x0(bar)`); otherwise the ink is **centered** in the
  bar.
- Evidence: flush with a leading sign in R02/R03/R06/R09/R11/R12 and on the
  golden itself (g00 intact; g02 num `-b`); centered for letters, digits, `±`,
  `√` (R01/R04/R05/R07/R08/R13) and on **g01 = sci-10 with the minus removed
  from the num, which switches to centered** — the cause is the content, not
  the template. Identities: centered `numC = 0` (≤ 0.016 pt); flush
  `numC = −(Rpad−Lpad)/2` to the decimal digit; both flush
  `bar = num∪den + G` (R11: −0.004 pt); den with the sign flush too
  (R10/R11: denC = −G/2).
- Unexplained systematic residual: Lpad of the flush cases +0.045–0.050 pt
  (≈ 1 tw, the same on num and den, on `+` and `-`; verified for consistency
  on R11's denC: −1.208 predicted versus −1.203 measured); modeled law at
  0, deviation below the channel tolerance (L11).

### L5 — superscript/subscript

- Superscript: baseline = base baseline **+ 0.5 em**, size 0.60×.
- Subscript: baseline = base baseline **− 0.2333 em**, size 0.60×.
- Horizontal attachment: pen-gap 0.583–0.756 pt at 12 pt (≈ 0.05–0.063 em
  from the base's ink; superscript measured 1/16 em ink-to-ink on F04).
- Checks: F04 (+5.96 pt = 0.4997 em), F05 (−2.80 pt = 0.2333 em), F06
  sub+sup coexisting (−2.784 / +5.964), sci-02 `mc²` (+6.00 pt, 7.20).

**Errata (22 Nov 2026, probe `probe_frac_num.py`, ratification deferred to the
T27 series review):** the horizontal attachment is **ink-to-ink, constant
0.144 em × script size** — the «pen-gap 0.583–0.756 pt / 1/16 em» above
was the pen reading of the same law, and it is refuted:

```
ink_x0(script) = ink_x1(base) + 0.144 em × S(script)
pen(script)    = ink_x0(script) − lsb(script) × S(script)
```

- Ten lvl1 measurements (S01–S09 + golden `mc²`): gap 1.019–1.054 pt =
  20.4–21.1 tw at S_sup 7.18–7.25; prediction 0.144 × 7.20 = 20.7 tw; wobble
  ±0.4 tw, consistent with the quantization of the emitted sizes (7.20/7.25 =
  144/145 tw).
- **Ink-anchored** positioning on the script side, proven glyph by glyph:
  `pen = ink_x0 − lsb × S` exact on sup `2` (lsb 0.0439 em), `c` (0.0308),
  `m`, `i`. The base's **advance** anchor is refuted: with rsb(`m`) =
  0.0420 em the advance-anchored gap would rise to 0.216 em_sup versus 0.139
  for the `d` cases (rsb −0.0024) — a 0.55 pt spread, unusable; ink-to-ink
  stands.
- **Script size**: `S = round_twips(0.60 × S_parent)` — from 12.00 pt: 144 tw
  exact; from 7.20: 86.4 → 86 tw = 4.30 pt (measured 4.30 in S08/S09, with
  uniform hsc 0.99730 over the whole zone = L11 wobble).
- Level ≥ 2: gap §5.9 (Δ ≈ 1 tw, no instance in the corpus).

### L6 — parentheses

OpenSymbol glyph **static at 12 pt on the main baseline, no adaptive
stretching** (F07: parentheses 13.2 pt tall on a 28 pt tall fraction — LO
does not stretch). Collected OpenSymbol metrics: `(` lsb 0.0840 / rsb 0.0601,
bbox y −0.2358..0.8628 em; `[`, `]`, `{`, `}`, `|` in the bench metrics
report.

### L7 — inter-atom horizontal spacing (key law)

**Constant ink-to-ink gap G = 5/24 em (0.2083; 2.5 pt at 12)** between
consecutive atoms, universal across classes and fonts (LSI, LS, OpenSymbol):

```
x0(c2) = ink_end(c1) + G − lsb(c2)        (lsb/rsb = true hmtx side bearings)
```

- Check: ~40 pairs of the report with true metrics, residuals ≤ ±0.004 em
  (e.g. `m2` 0.2097, `7x` 0.2083, `+a` 0.2083, `√a` 0.2080, `f(f` 0.2071,
  `(a`+OpenSymbol correction 0.209).
- **Two regimes**: (a) consecutive characters **of the same `m:t`** in the same
  literal class (Latin/Greek LSI, digits LS) **merge** into a single run
  with text advance and kern ≈ 0 (|kern| ≤ 0.013 em: `aa`, `xα`, `Δα`, `22`);
  (b) every other boundary — class/font change, operators and symbols (`±`,
  `√`, `×`, `≤`), parentheses, structures (fraction, scripts), m:r/m:r
  boundary — is a **separate atom** spaced with G. Additivity verified on
  triples (`a=a`, `2a2`, `-a-`, `a+2`, `(a)`, `x≤x`, `a×b`, `f(f`, `g)g`).
- The gap does not depend on the class pair (refutation of the
  ord/rel/bin/rad hypothesis): just side bearing + G.

### L8 — the math ¶'s line (vertical)

A math ¶'s line = **ink box of the whole equation + pad ≈ 1 pt per
side** (for flat lines the box coincides with hhea LSI: asc 0.891 / desc 0.216
em):

```
pitch = below_box(prev) + R-04 boundary (after ¶, 10 pt in the corpus) + above_box(next) + ~2 pt
```

Verified on 11 transitions of the F01–F11 probes + oMathPara + inline, residuals
≤ ±0.05 pt (e.g. F01→F02: 2.596 + 10 + 10.69 + 2 = 25.29 versus 25.274
measured; F10→inline with fractions: 40.36 versus 40.377).

> **Errata T27c (first, 22 Nov 2026 — ratification deferred to the T27 series
> review).** The «ink box» reading is falsified by the pitch between the
> two equation ¶s of sci-10 p.5 (golden 35.209 pt; the ink reading predicts
> 31.04, the lines law 35.23 — `TMP\t27\t27c\`). The box is the **union of:
> ink, the flat hhea of EVERY row of the zone at its own baseline and at its
> own size** (num/sup upward: `row_baseline + asc × S_row`; den/sub downward:
> `row_baseline + desc × S_row`) **and the main hhea floor** (asc
> 0.891 / desc 0.216 em at 12 pt).
>
> **Errata T27c (second, 22 Nov 2026 — ratification deferred to the T27 series
> review).** Deliberate probe on the golden master (`TMP\t27\t27c\loprobe2\`:
> DOCX from the sci-10 template, zones of every shape framed by body ¶s, all
> first instances, LO 26.2.6.3 conversion, 10 clean transitions closed within
> ±0.08 pt):
>
> 1. **No pad**: the exit of the flat zone from a ¶ to rule `single` measures
>    D = desc × 12 = 2.596 pt exact to the twip (2.598 measured); every
>    transition closes within 1–2 twips with no additional term.
> 2. **The exit boundary is measured from the zone's MAIN baseline** (not
>    from the den row): frac→body = D_zone(10.849) + A_body + extra + after.
> 3. **The math ¶ inherits the document's line rule**: the extra at the
>    R-04 boundary (276-auto → `trunc(0.15 × single)`) applies on entry and
>    on exit with the host ¶'s single (Cambria 11 → 1.90 pt measured).
>    The math row therefore carries the pilcrow's `single_tw`, not zero.
>
> Diagnosis of the MCP defects that the two errata close (sci-10 p.5): entry
> +0.96 pt = pad on the ascent; exit −0.90 pt = pad on the descent minus the
> missing rule extra; the intra-equation pitch came back from an almost exact
> compensation of the two errors (+2 pad − 1.9 extra).

### L9 — oMathPara

`m:oMathPara` is a **transparent wrapper**: no additional vertical spacing
with respect to inline `oMath` (identical pitch 25.2–25.3), centering
from the host ¶'s `w:jc` (verified jc=center on all the F). Its own
`m:jc` not sampled (gap §5.5).

### L10 — inline math in text

- Main math baseline = text baseline **+ 0.60 pt** (measured once,
  text size 11 / math 12; scaling law to other sizes not sampled — gap).
- Lateral box↔text gaps: 0.666 pt (text→math, includes the word's trailing
  space) and 1.596 pt (math→text) — single measurement, pure constant not
  isolated.
- The math box participates in the line-box with its own ink (L8).

### L11 — LO emission channel artifacts

Math runs emitted in separate BT/ET blocks with explicit Tm; size sometimes
11.88–11.92 with compensating hscale > 1 (product ≈ 12); kern only inside
merged runs. For the implementation: exact size, hscale 1, one run per
(font, class, baseline) — the pen positions come back within ±0.05 pt.

### L12 — declared no-ops (minimal perimeter)

`m:sty` (p/bi measured; the other values expected to be no-ops too),
`w:rPr` inside `m:r` (sz measured; rFonts present in the laundered),
`m:ctrlPr`, `m:fPr`, `m:sSupPr` (property containers, ignored), wrapper
`m:oMathPara`.

## 5. What this rule does NOT cover (declared gaps)

1. **Size/hscale wobble** (L2/L11): compensated, not explained — irrelevant
   if one emits exactly 12.00 (delta ≤ 0.05 pt).
2. The constants **G = 5/24** and **pad ≈ 1 pt**: empirical, no derivation;
   confirmation at the first wider sampling (G3).
3. **Subscript**: exact horizontal attachment (0.05–0.063 em) less precise
   than the superscript's.
4. **Inline** (L10): baseline +0.60 pt and lateral gaps measured at a single
   point; scaling to other sizes unknown.
5. **m:jc** of oMathPara not sampled; `÷`, `≥` not sampled (expected LSI).
6. **Parentheses**: no stretching verified on a 28 pt fraction; extreme cases
   (very tall fractions) not sampled.
7. Nested fractions at full size: a single case (F03); `m:rad` with a degree,
   `m:d` with begChr/endChr, `m:nary`, `m:mat` outside the minimal perimeter.
8. `m:argPr`/`m:scr`/`m:aln` never seen in the corpus (zero instances over
   128).
9. **Nested scripts (level ≥ 2)** (probe `probe_frac_num.py`, 22 Nov,
   L5 errata): attachment measured 13.4 tw = 0.1558 em × S_lvl2 versus 12.4 tw
   predicted by the lvl1 law — Δ ≈ 1 tw on a single measurement (S08/S09,
   identical content); recursive size round_twips(0.6×) verified
   (4.30 pt from 7.20); zero instances in the corpus and the campaign. To be
   pinned with a dedicated probe if the G3 census brings nested scripts.

## 6. Evidence collected (22 Nov 2026, local bench)

| Artifact (bench script) | What it proves |
|---|---|
| `census_omml.py` (repeatable instrument) | 128 documents, 2 carriers (sci-10 corpus + campaign), effective vocabulary of the perimeter |
| `probe_stream.py` / `probe_tounicode.py` + golden report sci-10 | run/codepoint/baseline/rect of the golden: font per run, num/den baseline, bar |
| `probe_bbox.py` (`pdftotext -bbox`) | word-boxes of the golden's equations: num/den at full size, superscript at h 7.97 |
| `probe_math_cases.py` + `probe-math-report.txt` | cases Q01–Q19: fraction, scripts, classes, size inheritance, inline, pitch |
| `probe_font_metrics.py` + metrics report | TTF advance/lsb/rsb/bbox (LSI, LS, OpenSymbol) + hhea; with the true metrics the G outliers disappear |
| `probe_pairs.py` + `probe-pairs-report.txt` | 150 pairs + triples: merging, kern, gap → law L7 |
| `probe_lines.py` + `probe-lines-report.txt` | F01–F11 + oMathPara + inline: pitch, box, style no-op |
| `probe_frac_num.py` + `probe-fracnum-analysis.txt` | num/den placement in the bar (leading ASCII sign → flush, otherwise centered; L4 errata), script attachment 0.144 em ink-to-ink (L5 errata), script size round_twips(0.6×); controlled copies g00/g01/g02 of the golden |

Report of step 0 and probes: bench session folder (T27 step 0), documented
black-box method.

## 7. Ratified decisions (22 Nov 2026, Q1–Q8 all as recommended)

| # | Decision | Rejected alternative |
|---|---|---|
| Q1 | **Minimal** perimeter: oMath/oMathPara + m:r/m:t (L1 map) + m:f + m:sSup + m:sSub; T27a series (parser) → T27b (composition/layout) → T27c (render+gates); extension decided by the G3 census | minimal + parentheses/m:d; realistic subset (m:rad, m:nary, m:func) |
| Q2 | Sub-layout as a **box in the engine** (pattern T22f): the engine emits the box's advance + ink-box, the layout sees it as an atom of the line flow and uses the ink-box for the line-box (L8) | math structures as new block types of the paginator |
| Q3 | I-02 vocabulary: typed `RunContent::Math(MathZone)` (TextRun with L1 map, Fraction{num,den}, Sup{base,sup}, Sub{base,sub}) + **dedicated variant `Feature::Math(String)`** for the constructs outside the perimeter, reason localized to the host ¶ body[i], once per kind | reuse of `Feature::Other(String)` |
| Q4 | **No new font**: minimal perimeter = Liberation only (parity with the golden by construction); OpenSymbol decision deferred to the G3 census (upfront license check + pinning ADR if the real documents have parentheses) | pinning OpenSymbol now; parentheses on Liberation |
| Q5 | Math text **flows in the R-13 channel**; golden mirror extended to `m:t` (pattern T22c); regeneration of lines-golden + deliberate re-freeze of lines-L3 (protocol T12a); same protocol on pages-L3 if the line height moves sci-10 | channel without math («empty vs empty» gate by coincidence) |
| Q6 | Gate: base (airtight L1 + slow lane + expected fallback census 6/78 → 5/78 + campaign remeasure) **+ bbox probe promoted** to a bench instrument (point-by-point geometric proof citable in the TDD report) | base only |
| Q7 | Campaign **50/50 as an aim, not a promise**: Sacra 5 gate = zero worsened + sci-10 improved; residual < 0.93 → class `diverso` with numerical diagnosis, no threshold touched | 50/50 as a go/no-go criterion |
| Q8 | Rule number **R-16**, this file | another number |
