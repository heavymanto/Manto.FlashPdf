# R-13 — Text extraction from the model and comparison against the golden

> English translation of [`../regole/R-13-estrazione-testo.md`](../regole/R-13-estrazione-testo.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 9 Nov 2026 — derived with decisions D1–D4, each with
> evidence from the bench (§7). Assigned number: R-13, first free slot in the inventory
> (after R-12).

## 1. Purpose

Define what it means, for the parser (`docx-model`) and for the subsequent gates, that «the text extracted from the model
matches `pdftotext` of the reference»: how the extract from the model is born, how it is compared
with the output of `pdftotext` on the golden PDFs, and how the edge cases behave.

## 2. Origin of the rule

Not from the LibreOffice source: from observation of the **bench output** (golden PDF →
`pdftotext` 25.07.0) and the **generator's ground truth**, verified this way on 9 Nov 2026:

1. `pdftotext` breaks lines at **layout**: where it wraps depends on font, margins,
   justification — not on the document structure. Shaping's territory (R-03), not the parser's.
2. `pdftotext` **does not mark paragraph boundaries** reliably: adjacent paragraphs
   with no vertical space come out fused into a single block; blank lines appear only where
   there is real space (typically before headings). A paragraph-by-paragraph comparison
   against `pdftotext` would fail even for LibreOffice against itself.
3. The **content** instead passes intact: words, order, typographic characters (U+2013/U+2014
   verified identical at codepoint level between XML and `pdftotext`).

## 3. The extract from the model

- The extract is the **sequence of the `w:body` paragraphs in document order**; each element
  carries **(style, text)**, where the style is the paragraph's `w:pStyle` (or its absence).
- **Paragraph text** = concatenation, in document order, of the run contents:
  - `w:t` → the characters **as-is**: no trim, `xml:space="preserve"` honored
    (spaces at run edges are significant: «Oggetto: » + «Preventivo…»);
  - `w:tab` → **one space**;
  - `w:br` and `w:cr` → **one space**;
  - I-02 decision 8 allowlist (`w:rsid*`, `w:proofErr`, `w:bookmarkStart/End`, …) →
    skipped and counted, zero text contribution;
  - unknown elements → `Feature::Other`, never an error.
- The extract is a **documented public API** of the parser: the RED uses it, shaping and layout
  will reuse it for diagnostics (the visible behavior is the pipeline's extract).

## 4. The comparison protocol

Two independent checks, both mandatory:

1. **Word flow.** MantoConvertPdf side: the paragraph texts joined by a space. Golden side:
   `pdftotext` (without `-layout`) of the reference PDF. Both sides normalized:
   every run of **ASCII whitespace** (U+0020, U+0009, U+000A, U+000D, U+000C, U+000B)
   collapsed to a single U+0020; trim of the ends; **no** Unicode normalization
   (no NFC/NFD), punctuation and typographic characters compared as-is. Expected outcome:
   exact equality.
2. **Structural counts** (against the generator's ground truth, which knows the structure —
   not against `pdftotext`, which cannot see it):
   - total number of body paragraphs = `body_paragraphs` (headings and Title/Subtitle included:
     verified, it counts all the `w:p` of the body);
   - histogram of `HeadingN` styles = `headings` (Title/Subtitle **not** counted as
     headings: they are styles, not levels).

The fixtures are generated once from the references and pinned in the repo (the work plan).

### 4.1 Measurement-channel tolerances — **ratified amendment, 9 Nov 2026**

> Found by the parser's L2 gate on 9 Nov 2026, measured before deciding. The fixtures on disk
> stay intact and the MantoConvertPdf flow stays verified to the character in the exact
> comparison (pre-fallback): a document that truly contained these patterns would diverge anyway.
>
> **Errata corrige of 9 Nov (parser revision)**: the original heading said
> «the mitigation lives only on the golden side» (in the comparison normalization,
> `tests/golden.rs`). True for tolerance 1 — the strip is applied to the golden flow only —,
> **false for tolerance 2**: the multiset fallback is symmetric by construction, the
> sentence split is applied to both sides (as the text of the tolerance itself already
> said). Corrected before ratification.

1. **Spurious space before punctuation.** LibreOffice leaves ~1.2 pt between an accented
   glyph and the following period, and pdftotext 25.07 classifies as a word separator
   any gap above ~1 pt: the golden contains «invalidità .» where the document says
   «invalidità.». Measured with `pdftotext -bbox` on `refs/synthetic/leg-01.pdf` (gap
   1.21/1.16 pt, versus ~2.4 pt between words). **Census over the slice: 10 golden
   occurrences, 0 real in the DOCX** — all of them the clause «a pena di invalidità.» of
   the 4 legal documents (synthetic + laundered leg-01/02). Mitigation:
   `strip_spaces_before_punctuation` on the golden flow only, before the punctuation
   `.,;:!?`.
2. **Reordering of whole sentences.** Runs of different sizes on the same visual line
   produce boxes with different heights, and pdftotext's line heuristic emits the smaller
   run as a separate line, after the subsequent ones: the golden of `features/f-02` reads «…
   centralina. Corpo 16 pt. L'installazione … abilitazione. Corpo 9 pt. Georgia.» where the
   document (and the extract) say «… centralina. Corpo 9 pt. Corpo 16 pt.
   L'installazione … abilitazione. Georgia.» (measured on `refs/features/f-02.pdf`:
   «Corpo 9 pt.» at y=215.45 migrates after the sentence at y=213.55). Replication of the
   comparison over all 26 files: **only f-02 diverges** for this reason, and the reordering
   moves intact sentences. Mitigation: when the exact flow diverges, a fallback requires that
   the two sides have **the same multiset of sentences** (deterministic split on `.!?`,
   applied to both) — the word-by-word content stays verified for every document; only the
   order of the sentences is tolerated, and only where the exact flow has already
   failed. A lost, duplicated or altered sentence fails the gate anyway; fallback
   activation is visible in the log (`--nocapture`).

   **Clarification and tightening (parser revision, 9 Nov — part of the ratified
   amendment).** The current split trims every sentence and the trim **absorbs one
   spurious space of MantoConvertPdf before `.!?`**: inside the fallback, divergence is
   guaranteed only for `,;:`. Tightening: (a) **explicit allowlist** of the documents
   admitted to the fallback (today: only `features/f-02`); (b) split **without trim**.
   Verified feasible on 9 Nov over all 26 files of the slice: f-02 stays tolerated, the
   other 25 stay in the exact comparison, a synthetic spurious space is caught. Dedicated
   RED/GREEN implementation (9 Nov).

## 5. Declared edge cases (outside the slice)

None of these is exercised by the 26 files of the gate (§7): they are declared defaults.

| Case | Behavior |
|---|---|
| Non-breaking space U+00A0 and the like | **As-is**: normalization touches only ASCII whitespace; U+00A0 is a significant character |
| Text inside `w:hyperlink` | **Enters** the flow (the runs render); never an error — see the amendment §5.1 on counting |
| Fields (`w:fldChar`/`w:instrText`) | `Feature::Field` with the instruction preserved, zero text — see amendments §5.1 and §5.2; documents with fields stay outside the text gate (LibreOffice renders the result, which the parser does not evaluate) |
| Revisions (`w:ins`/`w:del`/`w:delText`) | `Feature::Other`, outside the text gate (LibreOffice renders the accepted state) |
| `w:cr` | Like `w:br`: one space |
| `w:sym` | `Feature::Other` (no text invented) |
| Soft hyphen / no-break hyphen | As-is |

### 5.1 Amendment to feature counting — **ratified, 9 Nov 2026**

> 9 Nov 2026, found while implementing the parser against the ratified I-02 vocabulary. Two
> rows of the table above were corrected in the course of work; the original text is
> quoted here for traceability.

1. **Fields** (`w:fldChar`/`w:instrText`/`w:fldSimple`): reported as **`Feature::Field`**
   — a dedicated variant of the I-02 vocabulary («Dynamic fields (PAGE, TOC, …)») — and not
   as `Feature::Other` (original text). The instruction is preserved in the model as
   `RunContent::Field(FieldRef { instruction })` (tests: `simple_field_is_reported_…`,
   `complex_field_instruction_…`); the text contribution stays zero in every case, even
   for the cached result between `separate` and `end`. Reason: `Feature::Other` loses
   the information about what is not supported; the variant exists precisely for this,
   and the engine's fallback will be able to decide on its own (e.g. page numbers).
2. **Hyperlink**: **not** counted as a feature (original text: «hyperlink counted
   as a feature»). The I-02 vocabulary has no `Feature::Hyperlink` variant because
   the hyperlink is **structurally supported**: the model carries it as
   `RunContent::Hyperlink` with the runs and the resolved target (decision 10); the text
   flows. Rendering as a clickable link is post-MVP and would at most be an output
   feature, not a parsing feature.

### 5.2 Amendment: the cached result of body fields flows

> 15 Nov 2026, found while bringing the documents of the «50 uguali» campaign to the
> expected class (diagnosis report). Point 1 of §5.1 («the text contribution stays
> zero in every case, even for the cached result between `separate` and `end`») was
> the parser's law: the golden master, measured on the text channel over the PDFs
> already on disk, renders the cached result of body fields. The current text for the
> **body** is the following; §5.1 remains quoted for traceability.

1. **Complex field in the body with `w:fldChar separate`** (law C1): the runs between
   `separate` and `end` are the **cached result** and **flow as text**, with their
   own run properties (`w:noProof` included, benign allowlist) and `xml:space`. The
   instruction region (`begin`→`separate`) never renders.
2. **`w:fldSimple` in the body** (law C2): the child runs are the cached result and
   flow as ordinary runs; a `w:fldSimple` with no child runs has no cached result.
3. **Honest reason**: `Feature::Field` on «body» stays **only** for complex fields
   without `separate` or with a cached region with no visible content, and for
   `w:fldSimple` without child runs. Even a `w:instrText` instruction outside every
   field keeps the reason.
4. **Nesting** (zero instances in the corpus and the campaign, airtight law): a text
   flows if and only if **every** open field has seen its own `separate` — the
   instruction region of an outer field hides the cached result of an inner field.
5. **Unchanged parts** (header/footer perimeter): in headers/footers the complex PAGE/
   NUMPAGES field stays `RunContent::Field(FieldRef)` evaluated per page by the engine;
   every other instruction and every `w:fldSimple` keep the honest reason at the part's
   location and do not render.
6. **Declared semantic gap**: the golden **evaluates** the dynamic fields (DATE shows the
   conversion date, with the month names of its own locale), we render the cache —
   binary determinism (I-07) forbids dates. Measured: campaign `8 November 2026`
   (cache) vs `12 November 2026` (golden of 12 Nov); synthetic `8 novembre 2026`
   (cache) vs `8 November 2026` (golden of 8 Nov). The TOC is covered exactly: the
   headless golden generates no entries and renders the cache «Indice del documento».

## 6. What this rule does NOT cover

- **Layout line wraps and line breaking** → shaping, rule R-03 (gate with `pdftotext -layout`).
- **Page count** → layout, rules R-04/R-05/R-12.
- **Visual appearance** (pixels) → the bench's SSIM comparator.
- **Metadata** (title, author from `core.xml`) → PDF rendering.

## 7. Evidence collected (9 Nov 2026, local bench)

1. `sci-01` (grade 1, 9 `w:p` = 9 `body_paragraphs`, `headings {1: 2}`): heading split over
   3 lines by `pdftotext`; the 3 body paragraphs after «Introduzione» fused into a single
   block; blank lines only before headings.
2. `com-01` (12 `w:p`): `«Oggetto: »` with `xml:space="preserve"` followed by a second run
   — a parser that trims the edges would fuse «Oggetto:Preventivo»; `{n}` is literal text
   (zero `fldChar`/`instrText` in the XML).
3. U+2014/U+2013 dashes: identical codepoints between XML and `pdftotext` (the console's
   on-screen rendering showed them differently — verified at codepoint level, not by eye).
4. `com-02`: the only `w:br` of the slice falls **between two words** (signature);
   `w:tab` = 0 across the whole slice.
5. Scan of the 26 files of the slice: **zero** exotic elements (`w:hyperlink`,
   `w:instrText`, `w:delText`, `w:sym`, `w:cr`, `w:fldChar`); non-ASCII only è/à, ±, °,
   en/em dash, «».
6. Text-only slice = **26 files**: 10 synthetic (grades 01–02: com/sci/tec/leg/mkt ×
   01-02) + 6 features (f-01, f-02, f-04, f-05, f-06, f-07) + 10 laundered canaries
   (the same ids, tier `laundered`: real Word XML, rsid on every paragraph — the test
   bench of the allowlist).
