# R-01 — Style resolution: cascade and precedence

> English translation of [`../regole/R-01-risoluzione-stili.md`](../regole/R-01-risoluzione-stili.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 9 Nov 2026 — derived black-box (measurements on the DOCX corpus,
> generator ground truth and `pdffonts` on the golden PDFs; the LibreOffice source was
> never read). Decisions D1–D10 (§9) are ratified.
> Used for: style resolution (crate `docx-styles`) · Tests: L1 (5 files from
> `features\` — f-01, f-02, f-03, f-06, f-07 — plus synthetic fixtures).

## 1. Purpose

Define what it means, for styles (crate `docx-styles`), "the effective properties of a paragraph and of a run":
which sources they come from (document defaults, style chain, theme, direct formatting),
in which order they apply, how they merge property by property, and how edge cases behave
(broken references, `basedOn` cycles, localized Word dialects, theme attributes without a theme).

## 2. Origin of the rule

Three sources, all bench-side (9 Nov 2026):

1. **Black-box census of the corpus** (19 files: 15 `features\`, 2 `synthetic\`, 2
   `laundered\`): complete styles.xml (docDefaults and 164 styles with `basedOn`/`link`/`next` and
   serialized pPr/rPr), theme1.xml (fontScheme), actual usage in document.xml (pStyle/rStyle
   histograms, direct formatting patterns), fontTable, `pdffonts` on the goldens.
2. **Generator ground truth** (`scenarios.py`): which styles and direct properties each
   file declares it exercises.
3. **`pdffonts` on the golden PDFs**: the fonts LibreOffice actually laid out — external
   confirmation that the cascade declared in the DOCX is the one rendering resolves.

## 3. What the standard says (ECMA-376 / ISO 29500)

The standard describes the hierarchy of formatting sources — document defaults
(`w:docDefaults`), table style, numbering style, paragraph style, character style,
direct formatting — and defines the mechanisms: `w:basedOn` (inheritance between styles),
`w:default` on a style (the default of its own type), `w:link` (paragraph ↔ character
pairing), `w:next` (style of the next paragraph while editing), the theme attributes of
`w:rFonts` (`asciiTheme` etc. that point to the fontScheme of theme1.xml), on/off types
(ST_OnOff) and units (half-point for `w:sz`). The standard does **not** cover every merge
ambiguity (for example `w:ascii` and `w:asciiTheme` together): those points become declared
decisions (§9), to be verified on the bench when the corpus exercises them.

## 4. The rule — the cascade

The merge is **property by property**: each source declares only the properties it
writes; the declaration from the highest-precedence source wins; "declared nowhere"
stays `None` (§4.6). The order is fixed and unique for the whole project.

### 4.1 Paragraph properties (`ParagraphProps`)

In increasing order of precedence:

1. `w:docDefaults` / `w:pPrDefault` / `w:pPr`;
2. *(slot reserved for the table style — outside MVP, §6)*;
3. paragraph style chain: `w:pStyle` and its `w:basedOn` chain, applied **from root
   to leaf** (the ancestor first, the style itself last);
4. the paragraph's direct `w:pPr`.

A paragraph without `w:pStyle` uses the **default style of the type** (`w:type="paragraph"` +
`w:default="1"`); if it does not exist, that level is empty and docDefaults + direct
properties remain.

### 4.2 Run properties (`RunProps`)

In increasing order of precedence:

1. `w:docDefaults` / `w:rPrDefault` / `w:rPr`;
2. *(table style — outside MVP)*;
3. **rPr of the paragraph style chain** (root → leaf): the paragraph style shapes
   runs in addition to the paragraph mark;
4. rPr of the character style chain (`w:rStyle`, root → leaf);
5. the run's direct `w:rPr`.

A run without `w:rStyle` uses the default character style (`DefaultParagraphFont` and
equivalents: normally empty).

### 4.3 The `basedOn` chain

- It is followed leaf-to-root and applied root-to-leaf.
- `w:link` and `w:next` **do not participate in resolution**: `link` serves to apply a
  style as character formatting (see D4), `next` is pure editing UI.
- **Cycle**: the chain is cut at the first already-visited style; note in the report; never
  an error, never a loop.
- `basedOn` pointing to a nonexistent style: the chain ends there; note in the report.
- `w:latentStyles` is ignored entirely (UI gallery suggestions: 137 `lsdException`
  in the python-docx template, 367 in the Word dialect of the laundered files).

### 4.4 Theme fonts (slots of `w:rFonts`)

Each slot (ascii, hAnsi, eastAsia, cs) resolves as follows:

- explicit attribute (`w:ascii`, `w:hAnsi`, `w:eastAsia`, `w:cs`) if present → that name;
- otherwise theme attribute: `majorAscii`/`majorHAnsi` → `majorFont`/`latin`,
  `minorAscii`/`minorHAnsi` → `minorFont`/`latin`, `(major|minor)EastAsia` → `(major|minor)
  Font`/`ea`, `(major|minor)Bidi` → `(major|minor)Font`/`cs`;
- both present → the explicit one wins (D1; not exercised by the corpus);
- theme part missing or `typeface` empty → the slot is undeclared at that level
  (inheritance continues) + note.

`RunProps.font_family` receives the **ascii slot** (D5); the choice of the per-script slot
belongs to shaping.

### 4.5 Value semantics (parsing, shared with the I-02 parser)

- **on/off** (`w:b`, `w:i`, `w:widowControl`, …): absent element = undeclared;
  `w:val` = `true`/`1`/`on` → on, `false`/`0`/`off` → off. "Explicitly off" is a
  value, distinct from absence.
- `w:sz`/`w:szCs`: half-point; `font_size` ← `sz` (D6).
- `w:color`: 6-digit hexadecimal `w:val`; `themeColor`/`themeTint`/`themeShade` ignored
  when `val` is present (D7); `auto` → undeclared + note.
- `w:highlight`: ST_HighlightColor name → RGB from the Word palette (the corpus exercises
  only `yellow` in f-03 → `FFFF00`).
- `w:u`: `single`/`double`/`dotted`/`dashed`/`wavy`; `none` → undeclared (D8).
- `w:jc`: `left`/`start` → Left, `center` → Center, `right`/`end` → Right, `both` →
  Justify; other values → note.
- `w:spacing`: `before`/`after` in twips; `line`+`lineRule`: `auto` →
  `Multiple(line/240)`, `atLeast` → `AtLeast(twips)`, `exact` → `Exact(twips)`.
- `w:ind`: `left`/`right`/`firstLine`/`hanging` in twips.
- `w:vertAlign`: `superscript`/`subscript`.

### 4.6 What resolution does NOT materialize

- `None` stays `None`: "declared nowhere" is information that passes forward; the
  rendering defaults (for example the body size when the document declares `sz` nowhere)
  belong to the engine/layout, not to resolution.
- Properties that are declared but not represented in the I-02 vocabulary (`w:kern`, character
  spacing, `w:pBdr`, `w:outlineLvl`, `w:keepLines`, `w:lang`, complex script variants, …)
  **do not vanish silently**: they end up, counted, in the resolution report (D9).

## 5. Declared edge cases

| Case | Behavior |
|---|---|
| `w:pStyle`/`w:rStyle` pointing to a nonexistent style | Resolved as if the reference were absent (default of the type) + note. Never an error (D2) |
| `basedOn` cycle | Cut at the first repeated style + note (D3) |
| `basedOn` pointing to a nonexistent style | Chain cut + note (D3) |
| Two defaults for the same `w:type` | The first wins (document order) + note (D3) |
| `w:pStyle` pointing to a style of a different type | Its pPr/rPr are used as if it were of the requested type + note |
| `w:ascii` and `w:asciiTheme` together | The explicit one wins (D1; not exercised, to be verified on the bench) |
| Theme part missing / `typeface` empty | Slot undeclared + note (corpus: `ea` and `cs` of the theme are empty) |
| `themeColor` without `w:val` | Color undeclared + note (D7; corpus: never — `val` is always there) |
| `w:rStyle` pointing to a paragraph style | Resolved through the character style linked by `w:link` (D4) |
| `w:rPr` of the paragraph mark (`w:pPr`/`w:rPr`) | Skipped and counted; dedicated field in the layout's I-02 (D10; corpus: 0 occurrences) |
| `w:numPr` inside a style, without `w:numId` | Ignored (evidence §7.7) |
| Localized styleIds (`Normale`, `Titolo`, …) | No matching by name: `style_id` is opaque, the default is found via `w:default` (evidence §7.1) |

## 6. What this rule does NOT cover

- **Table styles → cell properties**: the cascade reserves the slot (§4.1/§4.2) but
  table style resolution is deferred to a future rule.
- **Numbering** (numPr → numbering.xml, numbering style): future rule, post-MVP. `numPr`
  is carried into the model as a reference, not resolved here.
- **Theme colors** (clrScheme, tint/shade): D7; only when a real case demands them.
- **Font substitution**: R-10. Here only the **requested names** are resolved.
- **Choice of the per-script slot** (including `w:hint`): shaping.
- **Header/footer content**: header/footer parts use the same cascade (f-13 has
  `header1.xml`/`footer1.xml` with the Header/Footer style), but their content enters
  the model with R-09.
- **Parsing of direct properties**: that belongs to the I-02 parser (§I-03); this
  rule fixes its value semantics (§4.5) and precedences (§4).

## 7. Evidence collected (9 Nov 2026, local bench)

1. **One template, two dialects.** All 15 `features\` + 2 `synthetic\` share the
   same styles.xml (164 styles, 137 lsd, identical fingerprint). The 2 `laundered\`
   have the Word dialect (367 lsd) with **localized styleIds**: `Normale`, `Titolo`, `Sottotitolo`,
   `Carpredefinitoparagrafo`… and a document.xml that references them (`laundered/leg-01`:
   `pStyle` `Titolo`/`Sottotitolo`). The goldens of the two leg-01 use **the same fonts**
   (`pdffonts`: Calibri, Calibri-Italic, Cambria-Bold, Cambria in both): the rendering does
   not depend on the id names, only on the structure.
2. **docDefaults and theme.** rPr: theme `rFonts` (`minorHAnsi` etc.) + `sz` 22; pPr:
   `spacing after=200 line=276 auto`. Theme: `major.latin = Calibri`, `minor.latin =
   Cambria` (verified on the raw XML of theme1.xml) → body in Cambria 11 pt,
   Title/Heading in Calibri.
3. **f-01** (Title + 9 Normal paragraphs, zero direct formatting): golden `pdffonts` =
   {Calibri, Cambria} — exactly the two families the cascade predicts (Title:
   `majorHAnsi` → Calibri, sz 52, color 17365D; body: `minorHAnsi` → Cambria, sz 22). The Title
   runs have no direct rPr: the properties come from the **paragraph style** (§4.2.3).
4. **f-07** (Title/Subtitle/Heading1–4, no direct rPr): `pdffonts` = {Calibri,
   Calibri-Italic (Subtitle `i`), Calibri-Bold (H1–H3 `b`), Calibri-BoldItalic (H4 `b+i`),
   Cambria (body)} — the `basedOn=Normal` chain + the rPr of each Heading explains every font.
5. **The explicit wins over the theme.** f-02 (direct rFonts Georgia/Trebuchet MS) and f-03
   (Consolas + `highlight yellow` + vertAlign + color): those fonts appear in the `pdffonts`
   of the goldens alongside the inherited Cambria/Calibri.
6. **Zero rStyle and zero paragraph-mark rPr** across all 19 censused files: character
   styles and the mark rPr are not exercised by the corpus → synthetic L1 fixtures (D4, D10).
7. **Subtitle declares `w:numPr` with `ilvl=1` but without `w:numId`** (python-docx template):
   LibreOffice renders no marker — f-07 is in the text gate and is green (a
   marker would have appeared in the `pdftotext` stream). numPr without numId is not numbering.
8. **Per-file usage** (features, from document.xml): f-01 Title; f-02 Title + direct
   b/i/u/sz/rFonts; f-03 Title + vertAlign/highlight/color/rFonts+sz; f-04 `jc`×10; f-05
   `ind`×9; f-06 `spacing`×7 + keepNext + widowControl; f-07 Title+Subtitle+Heading1–4
   (+keepNext×3); f-08/09 ListParagraph+numPr; f-10/11/14 Caption; f-12 Heading1×2 +
   pageBreakBefore; f-13 sections only; f-15 tabs.

## 8. Minimal example

file: `features/f-01.docx` — expected (computed by hand from the XML):

- **Title** paragraph: `spacing_after = 300` twips, `line_spacing = Multiple(1.0)`
  (240/240), `contextual_spacing = true`, everything else `None`/false; `pBdr` discarded and
  counted (D9). Run: `font_family = "Calibri"`, `font_size = 52` half-point, `color = 17365D`;
  everything else `None` (`kern` 28 and character spacing 5 discarded and counted).
- the 9 **Normal** paragraphs: `spacing_after = 200` twips, `line_spacing = Multiple(1.15)`
  (276/240); run: `font_family = "Cambria"`, `font_size = 22` half-point, everything else
  `None`.

file: `features/f-03.docx` — the run with `w:highlight w:val="yellow"` resolves
`highlight = Color{FF,FF,00}`; the monospace runs resolve `font_family = "Consolas"` with
the direct `sz`, override the theme and do not inherit Cambria.

## 9. Ratified decisions (9 Nov 2026)

- **D1 — Order of the sources** (§4.1/§4.2): docDefaults → paragraph style → character
  style → direct; the paragraph style shapes runs too (proof: §7.3, §7.4). The table style
  and numbering style slots stay reserved and empty until R-08/R-07. Explicit `w:ascii`
  wins over `w:asciiTheme`.
- **D2 — Unknown style**: fallback to the default of the type + note, never an error.
- **D3 — Sick chains**: cycle → cut + note; missing `basedOn` → chain cut
  + note; double default → the first + note. Never errors, never loops.
- **D4 — rStyle on a paragraph style**: resolved via `w:link` to the linked
  character style; rStyle toward other types → ignored + note. Corpus: zero rStyle (L1 fixtures).
- **D5 — `font_family` = ascii slot**. The hAnsi/eastAsia/cs slots are resolved internally
  but the I-02 vocabulary does not expose them (extension via ADR when needed); any
  divergence from ascii is a note in the report.
- **D6 — Complex script variants** (`szCs`/`bCs`/`iCs`): discarded and counted (`font_size` ←
  `sz`, `bold` ← `b`, `italic` ← `i`). Corpus: always identical to their counterpart.
- **D7 — `w:color`**: `w:val` wins; `themeColor` without `val` → undeclared + note;
  clrScheme outside MVP.
- **D8 — `w:u val="none"`** → underline undeclared (declared conflation of
  explicit-off/absent: `UnderlineStyle` has no off variant; corpus: never).
- **D9 — Unrepresented properties** → counted in the resolution report (no silent
  disappearances); they will flow into the engine's unsupported list (I-08).
- **D10 — Paragraph-mark rPr**: skipped and counted for now; dedicated field in the layout's I-02
  (height of empty paragraphs). Corpus: 0 occurrences.
