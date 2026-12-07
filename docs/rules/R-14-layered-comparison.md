# R-14 — Layered comparison of the test bench

> English translation of [`../regole/R-14-confronto-a-livelli.md`](../regole/R-14-confronto-a-livelli.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 9 Nov 2026 — accepted without changes. Origin: the project
> question «when do we say that two PDFs are equal?» has no single answer, but **three
> levels**: after the PDFs the pure text is extracted — there is no case in which the two
> texts must differ; second level the formatting; third the pagination, above all the
> tables; if the empirical rule is not enough, the analysis of the residual differences is
> human. Every factual claim is measured (§9).

## 1. Purpose

Define what it means, on the test bench, that «the MantoConvertPdf PDF is equal to the
LibreOffice golden PDF»: not one rule, but **three independent levels**, each with its own
measurement channel, its own calibration and its own adjudication. The golden
rule applies per level: no document of the corpus gets worse at any level.

## 2. The principle: symmetric, post-PDF comparison, same extractor

The engine quality comparison happens between things extracted **at the same stage**: the
golden PDF and the MantoConvertPdf PDF both pass through the **same extractor** (pdftotext
25.07 of the environment manifest, or the level's calibrated extractor). This is the
structural correction of R-13's asymmetry, which compared the parser's pre-PDF extract with
the golden's post-PDF text: that remains legitimate as a **parser development gate**, not as
a measure of the engine's quality.

The parser fixtures (pdftotext of the frozen refs, 26-file slice) are the «sample already
made with the extraction»: one channel, two readings — normalized for
level 1, raw for line-level 3. The golden-side determinism check is already done
(§9.1): fresh LibreOffice re-render → byte-identical to the fixtures.

## 3. The levels

### Level 1 — Pure text

- **Channel**: `pdftotext` (without `-layout`) of both PDFs.
- **Comparison**: text **whitespace-normalized** (every run of ASCII whitespace collapsed
  to a single U+0020, trim of the ends — the normalization of R-13 §4): the words, in
  order, as-is — characters, case, punctuation, no Unicode normalization.
- **Expected outcome**: exact equality. The project invariant: «there is no case in
  which the two texts must differ».
- Line wrapping is **not** part of L1 (it is level 3): two PDFs with the same words
  broken into different lines do not fail L1.

### Level 2 — Formatting

- **Channel**: per-word extraction of the typographic properties (font, size,
  bold/italic, color) from both PDFs, with the same extractor — chosen and calibrated
  when the level is activated (the tool choice is part of the calibration, not of
  this rule).
- **Comparison**: per word, aligned through L1 (word offset); the properties must
  match, with thresholds calibrated on the level's noise floor (§5).

### Level 3 — Pagination

Two steps, in the order the engine produces them:

- **L3-line — the text per line.** The channel of L1 read **raw** (line breaks
  included), compared line by line. Line breaking is a deterministic function of four
  variables — the usable line width, the exact glyph advances, the breaking rules,
  justification/hyphenation — and given the same rules the lines must match (verified
  on 9 Nov). Design note: parity requires deliberate
  alignment on all four variables — same font file (R-10), same shaper
  (HarfBuzz lineage), same break rules, same position quantization (Writer's
  layout works in integer twips, 1/20 pt): the choice belongs to R-03.
- **L3-page — pages and tables.** Page count (already a hard gate of the comparator),
  position of the page breaks (which word falls on which page), line geometry
  (bbox), table structure (rows × columns, text per cell). Tables are the
  hard point of the level: the natural ground of escalation (§6).

## 4. Adjudication of the differences

1. Every level is a **strict** gate: every difference fails the run and blocks
   integration (golden rule). No preventive tolerance: thresholds and classes are not
   touched to make a document pass.
2. Failed differences are **reviewed in human adjudication**, case by case:
   **real error** — it gets fixed and the defect enters the corpus as a regression
   case — or **tolerable noise** — it becomes a census entry.
3. A census entry is: enumerated (document, level, channel), **measured** (e.g. gap in
   pt via `-bbox`), **with a cause** (why both renders are legitimate), ratified
   with a date. The census is a versioned register in the repo, readable by the gate;
   the active entries are declared in the report of every run, never silent.
4. Ground truth of the adjudication: the DOCX (the R-13 extract, already verified) and
   the direct measurement on the PDFs (`-bbox`, L2/L3 extractors).
5. Tolerances are born **only** this way: from a human review of a concrete case, never
   before the case. The R-13 §4.1 census (two entries, parser gate) is the first
   nucleus of the method.

## 5. Metrological method: the noise floor per level

For every level and metric, **before** fixing thresholds: fresh LibreOffice re-render
(dedicated cold profile, refs intact — never touched) → same extractor → comparison with
the frozen ref. What varies is the instrument's noise; the threshold sits above the
noise. It is the extension of the calibration method to every channel.

Measured on 9 Nov (§9.1): **L1 and L3-line have zero noise floor** — LibreOffice against
its own fixtures is byte-identical, line breaks included. To be measured at activation:
L2 (per-word properties) and L3-page (bbox, counts, tables).

## 6. Escalation (when the empirical rule is not enough)

1. **Empirical rule**: this rule — levels with scripted metrics.
2. **Assisted analysis**: **diagnostics**, never a verdict — the verdict stays with a
   script; the findings become a rule in `docs/rules/` or a regression case
   in the corpus, the decision stays human.
3. **docling hybrid** (docling.ai, MIT license, compatible with the project's license
   whitelist): a **bench-only** tool for
   the semantic extraction of layout and tables (L2/L3). Adoption only with ratification
   + ADR (heavy Python dependencies, to be registered).

## 7. Activation and mapping onto the plan

- **Development (font, shaping, layout)**: every stage has its development gate **on
  the model** — font: resolved style/font properties against the expected values;
  shaping: lines computed by the engine against the golden lines of the pdftotext
  channel; layout: pages and tables against the golden. Asymmetric by nature (model
  vs PDF), like R-13 for the parser: legitimate in development, shared census.
- **PDF rendering (the first MantoConvertPdf PDF)**: the three levels trigger in the
  symmetric post-PDF form of this rule, on corpus and slice chosen at calibration;
  L2 and L3-page get calibrated with the noise floor on that occasion.
- The SSIM comparator (§4.3/§4.4 of the plan) remains the bench's visual synthesis;
  how the levels weigh on the final class is a calibration decision with an ADR, not
  of this rule.
- R-13 remains the parser's gate: this rule accompanies it, it does not replace it.

## 8. What this rule does NOT cover

- Pixel-level visual appearance → SSIM comparator.
- DOCX-extract-vs-golden comparison → R-13 (parser gate).
- Performance and timings → the bench's timing channel (from PDF rendering onward).
- Metadata (`core.xml`) → PDF rendering.
- **Hyphenation**: out of the MVP by decision of 8 Nov (R-03); a real document with
  `autoHyphenation` active is a declared open case — the corpus does not exercise it
  (0/78, §9.3).

## 9. Evidence collected (9 Nov 2026, local bench)

1. **LO check as the engine under test**: fresh re-render of 6
   files (synthetic com-01/leg-01, features f-01/f-02, laundered com-01/leg-01) with
   dedicated cold profiles, refs intact, same `pdftotext` as the fixtures: **6/6
   byte-identical to the frozen fixtures** (raw, line breaks included). The artifacts
   censused in R-13 §4.1 reproduce identically (spurious space ×2 on leg-01 and
   laundered/leg-01; sentence reordering in f-02): they are deterministic LO rendering
   behaviors, not noise. Bench check script (to be promoted to a tool at activation).
2. **Golden determinism already ascertained by the bench**: refs-vs-refs *identical*
   on every tier, min SSIM 1.000000 over 78 PDFs / 524 pages.
3. **Line-breaking factors exercised by the corpus** (78 docx scanned):
   `autoHyphenation` 0/78; `jc="both"` 4,325 occurrences; `w:kern w:val="28"`
   (14 pt threshold) 156 occurrences, all in `styles.xml` (headings/titles).
   Consequence: kerning and justification are live factors of line parity; hyphenation
   is not (declared out of the MVP).
