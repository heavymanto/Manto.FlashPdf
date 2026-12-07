# R-03 — Line breaking: opportunities, greedy, the hyphen threshold, emergency cut

> English translation of [`../regole/R-03-spezzatura-righe.md`](../regole/R-03-spezzatura-righe.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 10 Nov 2026 — derived black-box with decisions D1–D7
> (D5: c = k × body size with k = 1,85 em at the center of the measured bracket [1,83; 1,87]), on bench
> evidence alone (DOCX probes → LibreOffice 26.2.6.3 → PDF → poppler 25.07.0; no
> LibreOffice source read or translated). Used for: the `shaping` crate (lines) · Tests:
> L1 unit + L2 golden (break points) · From here changes happen only via ADR.

> **Ratified errata · 10 Nov 2026**: §2 and
> §6 declared kerning "absent" from the corpus — false. The L3 baseline freeze
> documented `w:kern val=28` (threshold 14 pt in half-point) present at 26 pt on the
> Title/Titolo styles of 11 ¶ (expected class `title-tracking`). Line breaking does not
> change: the kern-off policy remains (evidence-based for the body, where the threshold is
> never exceeded);
> kern above threshold and tracking are post-MVP (shaping TDD report).

## 1. Purpose

Define where a line ends inside a paragraph of given width: which points of the text are
**break opportunities**, in which order they are chosen (greedy), when a division
after a hyphen that *would fit* is nevertheless **rejected** (threshold), and what the
golden does when nothing fits (emergency cut). This is the "where the line breaks" rule.

## 2. Origin of the rule

Five black-box probe chains (9–10 Nov 2026; numbers in §7):

1. **probe2** (width scale, 1 871 lines): series U (URL), H (multi-hyphen),
   P/D (periods), S (slash), N (NBSP).
2. **probe4** (hypothesis discriminators): F1/F2 (long word, fixed piece), F4 (short
   piece), F7 (URL-end transition).
3. **probe5** (structural driver): V1/V2/V3 (period in the piece / in the rest / never),
   V4 ('aa-' at high slack), V5 (multi-hyphen).
4. **probe6** (pinning the constant): 5 Cambria 11 families (runs varying in width and
   number of characters), Georgia 11, Cambria 22.
5. **probe1 + census** (context: kerning absent at normal body size — errata of 10 Nov 2026:
   present at 26 pt on the Title styles, see §6 —, neutral ligatures, corpus body).

## 3. What the standard says

ECMA-376 does not define the line-breaking algorithm: layout is left to the
implementation. The standard only supplies the tokens (space U+0020, NBSP U+00A0,
hyphen U+002D, `w:wordWrap`, `w:autoHyphenation`). The law below is therefore a
**reconstruction of the golden**, not a transcription of the standard. The Unicode
algorithm (UAX #14) is not the golden's law: periods and slashes are not opportunities
for LO in these contexts (series P/D/S).

## 4. The rule

Let the "edge" be the right border of the paragraph's text area (margins − indents).

### 4.1 Break opportunities (D1)

- **after every space** U+0020 (the space stays at the end of the line and does not count
  toward the edge);
- **after every hyphen** U+002D internal to a word (the hyphen stays at the end of the line).

NOT opportunities: NBSP U+00A0, period `.`, slash `/`, and any point internal to a word
other than the hyphen. The cut inside words exists only as an emergency (§4.4).

### 4.2 Greedy on the rightmost eligible opportunity (D2)

The line closes on the **rightmost eligible opportunity** whose piece fits within the
edge. Breaks from spaces are always eligible; divisions after a hyphen are eligible only
if they pass the threshold §4.3. If the rightmost opportunity is not eligible, one falls
back to the next one toward the left (even a space break: the whole word drops down).

### 4.3 Eligibility of the division after a hyphen (D3)

A division after a hyphen, whose piece fits within the edge, is **eligible** iff:

```
slack ≤ run + c
slack = edge − end of the piece on the current line            [pt]
run   = width of the first run of letters of the rest          [pt]
        (maximal sequence of letters following the hyphen,
         up to the first non-letter or end of word)
c     = k × body size,  k ∈ [1,83; 1,87] em  (measured ≈ 1,85)   [pt]
```

The comparison uses the **structure of the rest**, not of the piece: a period in the piece
is irrelevant (V1), a period in the space after the first run of letters lowers the
threshold (V2). Equivalent formulation: one divides iff `piece + run + c ≥ edge`.

### 4.4 Emergency cut (D4)

If **no** eligible opportunity fits and the word overflows the edge: the line is cut at
the **last character that fits**. The cut can leave even a single character on the line
(no minimum width); on the remaining line one does not re-cut if a usable opportunity
exists (the next word that fits, an eligible division).

### 4.5 The constant c (D5)

- Cambria 11: **c ∈ [20,1; 20,6) pt** (intersection of 5 run families + URL; ≈ 20,3 pt);
- c is **constant as the run's width and number of characters vary** (q×6/10/14,
  i×10/20: same c; D vs B = same characters, different threshold → not a per-character
  law);
- c **scales with body size**: Cambria 22 → c ∈ [34,3; 42,3) pt, consistent with
  2 × 20,3 (an absolute c would be refuted already at W244);
- Georgia 11: c ∈ [19,4; 25,4) pt — consistent, but not separable from a different
  family k.

Owner of c for words with runs **mixed by body size**: assumed the body size of the run
containing the first character after the hyphen (not measured, gap §5.4).

### 4.6 NBSP (D6)

U+00A0 is not an opportunity and advances like a space: the pair of words stays joined; in
overflow the emergency cut mid-word applies (series N).

## 5. Declared edge cases

1. **Exact value of k**: bracket [1,83; 1,87] em (scan step 2 pt = ±1 pt on c).
   The central value is ratified: 1,85 em. If the L2 bench shows divergences on
   transition cases, a refinement probe at 1 pt step.
2. **Georgia**: bracket compatible with k ≈ 1,85 but wide (step 6 pt): dependence on the
   family not excluded nor proven.
3. **"Letter" for the run**: probes made with [a-z]; proposal: ASCII letters and digits;
   Unicode extension (accented letters, CJK) to be verified only if the corpus exercises
   it.
4. **Mixed body size on the cut word**: owner of c not measured (§4.5).
5. **Multi-hyphen words**: "run of letters up to the first non-letter" and "run extended
   to the end of the rest" are **observationally equivalent** when c > the hyphen's
   advance (if the piece up to the next hyphen overflows, the previous piece's slack
   is < run₁ + hyphen < run₁ + c → always eligible). Residual case not exercised: piece₂
   fits but is not eligible, and piece₁ with slack above threshold — requires artificial
   widths.
6. **Double hyphen** (`aa--bb`, empty run) and word-final hyphen: not tested.
7. **Automatic hyphenation** (`w:autoHyphenation`): outside the MVP perimeter.
8. **Right-to-left text, CJK, `w:wordWrap=false`**: out of scope.

## 6. What this rule does NOT cover

- **Justification** (`w:jc = both`): stretches spaces after line breaking — separate
  rule, post-MVP.
- Tabs, `w:br` (explicit return), text frames.
- Glyph shaping (ligatures, kerning) and character advance: I-05 contract; the probes
   say ligatures are metrically neutral (±0,02 pt) and kerning absent at normal body size — errata
   of 10 Nov 2026: `w:kern val=28` present at 26 pt on the Title styles (L3 class
   `title-tracking`); kern above threshold and tracking post-MVP.
- Edge width: it comes from margins and indents (I-05 / layout).

## 7. Evidence collected (9–10 Nov 2026, local bench)

Reference measurements (Cambria 11): piece `www.sito-` 48,8 pt · tail
`.it/negozio/categoria` 99,9 pt · whole URL 188,4 pt · rest 139,6 pt · run `esempio`
39,7 pt (= 139,6 − 99,9; **correction**: the 34,7–34,9 of the first notes was a
measurement error — with 39,7 the URL gives c ∈ [19,4; 21,4), consistent with probe6) ·
`q`×10 = 60,1 · `i`×10 = 30,6 · `i`×20 = 61,1 · Georgia: piece 49,1, `q`×10 = 61,5 ·
Cambria 22: piece 97,5, `q`×10 = 120,2.

| Probe | Key outcome |
|---|---|
| probe2 U (URL) | division rejected beyond threshold; the rejection is an emergency cut at the edge |
| probe2 H / F4 | pure greedy: rightmost opportunity that fits, always used |
| probe2 S, N, P/D | `/` never an opportunity; NBSP never an opportunity (cuts mid-word); periods never |
| probe4 F1, F2 | 328 pt word: rejections at slack 64,6/76,8 → word/3 threshold dead; piece fixed at 48,8 |
| probe4 F4 | 'aa-' (piece 14,3) used at slack 125,6 → 1,25×piece threshold dead |
| probe4 F7 | URL transition: used at slack 59,1 (W108), rejected at 61,1 (W110) |
| probe5 V1/V3 | all-letter rest (run 126,5): used up to slack 101,1/103,4 |
| probe5 V2 | periods/slashes in the rest: rejected ≥ 63,4, used ≤ 58,4 → the driver is the first run |
| probe5 V4 | 'aa-' used at slack 155,6 and 175,6 (run 180,3 → T ≈ 200) |
| probe5 V5 | multi-hyphen: rightmost greedy confirmed (W150 → second hyphen) |
| probe6 A–E | Cambria 11: T = run + c with c ∈ [20,1; 20,6) pt; per-character law dead (D vs B); c constant in width (E vs B) |
| probe6 G, Z | Georgia c ∈ [19,4; 25,4); Cambria 22 c ∈ [34,3; 42,3) → c ∝ body size |

probe6 transitions (used → rejected, slack = W − piece): A(q6) 55,2→57,2 · B(q10)
79,2→81,2 · C(q14) 103,2→105,2 · D(i10) 49,2→51,2 · E(i20) 81,2→83,2 · G(Georgia)
80,9→86,9 · Z(22pt) 154,5→162,5.

## 8. Minimal example

Word `www.sito-esempio.it/negozio/categoria` (188,4 pt), Cambria 11, fresh line:

- **W = 108**: piece 48,8 → slack 59,2; threshold = 39,7 + 20,3 = 60,0 ≥ 59,2 → **division
  used**, line = `www.sito-`.
- **W = 110**: slack 61,2 > 60,0 → **not eligible**; no opportunity to the left →
  emergency cut: `www.sito-esempio.it/n` at the edge.

## 9. Ratified decisions (10 Nov 2026)

| # | Decision | Rejected alternative |
|---|---|---|
| D1 | opportunities: space and after-hyphen; never NBSP, period, slash | UAX #14 (periods/slashes are not opportunities for the golden) |
| D2 | greedy on the rightmost eligible that fits; fall back left if not eligible | Knuth; first-fit; global optimum |
| D3 | hyphen eligibility: slack ≤ run + c (structure of the rest) | absolute slack; fraction of word/piece (probe4); whole rest; per-character threshold (probe6) |
| D4 | emergency: last character that fits, even 1 character left; no re-cut if an opportunity exists | minimum piece width; always re-cut |
| D5 | c = k × body size, k = 1,85 em (bracket [1,83; 1,87]) | absolute c in pt (refuted at 22 pt); per-character c |
| D6 | NBSP not an opportunity, advances like a space | NBSP an opportunity |
| D7 | "letter" = ASCII letters and digits (Unicode extension only on corpus evidence) | complete UAX #14 classes |
