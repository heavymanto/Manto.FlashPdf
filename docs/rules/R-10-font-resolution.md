# R-10 — Font resolution and substitution: the cascade

> English translation of [`../regole/R-10-risoluzione-font.md`](../regole/R-10-risoluzione-font.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

> **Status: ratified** · 9 Nov 2026 — derived black-box with decisions D1–D10
> (D3 = 5-row table), on bench evidence alone (corpus font census,
> `pdffonts`/`pdftohtml` on the golden PDFs, Windows registry, environment
> manifest, generator truth; no LibreOffice source read). Serves: the `fonts` crate ·
> Tests: L1 (fixtures) + L3 corpus (full font report, `bench` feature).

## 1. Purpose

Define what it means, for font resolution, that "the font requested by the document is
available": in which sources the files are searched and in what order (the cascade), how a
family is identified inside a file (name table, not registry or file name), when
substitution fires and with which table, what happens when nothing resolves (final
fallback), which metrics of the file serve shaping, layout and PDF rendering, and what
ends up in the transparency report. The rule resolves **families and faces**, not
glyphs: the choice of the per-script slot for a character belongs to shaping, embedding
in the PDF belongs to PDF rendering.

## 2. Origin of the rule

Four sources, all bench-side (9 Nov 2026; the script was
promoted to a repeatable bench tool — `testbench\tools\census_fonts.py`, report in
`testbench\reports\font-census.txt` — and the headline numbers are reported in §7):

1. **Black-box census of the full corpus** (78 DOCX × 4 tiers + 78 golden PDFs):
   fontTable, explicit `w:rFonts` in all `word/*.xml` parts, theme fontScheme,
   `pdffonts` on every golden, `pdftohtml -xml` for the anomalous case.
2. **Windows registry + environment manifest** (463 font files in `C:\Windows\Fonts` with
   hashes): which families actually exist on the bench machine.
3. **Generator truth** (`GIT\tools\gen-corpus\scenarios.py`/`builders.py`): which
   fonts each scenario declares it exercises.
4. **Targeted registry experiment**: how `cambria.ttc` is registered vs how the
   family names itself in the file.

## 3. What the standard says (ECMA-376 / ISO 29500, TrueType/OpenType format)

OOXML names fonts **by family** (`w:rFonts` and its theme attributes, fontScheme of
`theme1.xml`, `word/fontTable.xml` which is only a declarative registry) and defines
neither where to look for the files nor how to substitute them: that is renderer
territory. The font file format instead is standard (TrueType/OpenType): the family's
identity lives in the **name table** (nameID 1 = family, nameID 16 = typographic
family, nameID 2/17 = subfamily), the face's style in `OS/2` (`fsSelection`) and
`head` (`macStyle`), the vertical metrics in `hhea` and `OS/2`, the glyphs' advance
in `hmtx`. A `.ttc` file is a **collection**: each face has its own tables and its own
index. The conclusion that drives the whole rule: **identity is read from the file's
name table**, not from the file name or the registry (proof in §7.3).

## 4. The rule — the cascade

### 4.1 The sources, in order (decision already taken §13.2-17 of the plan, formalized here)

For every requested family, the sources are searched in this order and **the first one
that contains it wins**:

1. **configured folders** (`FontStoreConfig::extra_dirs`, in declaration order);
2. **system fonts**: directory scan of the canonical Windows folders
   (`C:\Windows\Fonts` always; the per-user folder
   `%LOCALAPPDATA%\Microsoft\Windows\Fonts` if it exists). The registry is **not**
   consulted for identity (§7.3); fonts registered outside the canonical folders are not
   indexed (edge case §5);
3. **guaranteed OFL bundle** shipped with the product (Carlito/Caladea/Liberation,
   versions pinned with a dedicated ADR, §9-D9).

The origin of every resolution is recorded in the report. Parity with the bench:
LibreOffice on the bench has no bundles of its own (`share\fonts\truetype` empty,
§7.4) and uses system fonts — source 2 is the one the golden master exercises.

### 4.2 Family identity

- The family name is read from the name table: **both nameID 1 and nameID 16** are
  indexed (when 16 exists it is the typographic family, more correct; 1 remains for
  fonts that do not declare it).
- **Case-insensitive comparison with trim** on outer spaces. For the corpus all
  families are ASCII; no Unicode normalization beyond this (declared
  decision, §9-D2).
- A `.ttc` contributes **one index entry per face**, each with its own index:
  `cambria.ttc` exposes "Cambria" and "Cambria Math" as distinct families.

### 4.3 The substitution table (metrics-compatible, OFL bundle)

Substitution fires **only** if the requested family is present in **none** of the
three sources (§9-D4). The substitute is in turn searched in the same cascade
(normally it lives in the bundle; on the bench also in the system). Ratified table
(D3):

| Requested | Substitute | Nature |
|---|---|---|
| Calibri | Carlito | metrics-compatible (font resolution guarantee) |
| Cambria | Caladea | metrics-compatible (font resolution guarantee) |
| Arial | Liberation Sans | metrics-compatible (font resolution guarantee) |
| Times New Roman | Liberation Serif | metrics-compatible (additional row, D3) |
| Courier New | Liberation Mono | metrics-compatible (additional row, D3) |
| Arial MT | Arial | legacy name alias (T28b) |
| ArialMT | Arial | legacy name alias (T28b) |
| Courier | Courier New | legacy name alias (T28b) |

Every applied substitution is a typed entry in the report. Honesty note: **on the
bench substitution never fires** (all the families requested by the corpus are
installed, §7.2) — the table is exercised only by the L1 fixtures, which build stores
without the original families.

> **Ratified errata · 23 Nov 2026 (T28b)**: three **legacy name alias**
> rows added to the table: "Arial MT"/"ArialMT" → Arial (spellings from the
> PostScript era of the same font: the LibreOffice golden master resolves "Arial MT"
> by embedding real Arial, DOCK-ADV evidence
> `TMP\dock-adv\fontprobe-after.txt`) and "Courier" → Courier New
> (the GDI map). Unlike the OFL rows, the substitute is a family that typically
> exists **in the system**: the row exists because real documents drive whole styles
> with these names. The firing condition does not change (D4: only if the requested
> name is absent from every source — a machine that actually installs "Arial MT" as
> a family wins directly). The honesty note above should be read as updated: the
> alias rows **do fire on the bench** on real documents (DOCK-ADV), not on the
> certified corpus.

### 4.4 Face selection within the family

The run properties (I-03) carry `bold`/`italic`. The face is chosen among the
family's indexed ones using `OS/2::fsSelection` + `head::macStyle`:

> **Ratified errata · 10 Nov 2026**: `head::macStyle` is not consultable —
> ttf-parser 0.25 does not expose it (ADR-0005). The effective source of the style
> flags is ttf-parser's `is_bold()`/`is_italic()`: OS/2 `fsSelection`, with
> `is_italic()` also honoring a non-zero `post.italicAngle`. The divergent case
> (italicAngle ≠ 0 with non-italic fsSelection) exists neither in the corpus nor in
> the L1 fixtures (which do not write the `post` table).

- exact match (regular/bold/italic/bold-italic) → that face;
- missing face → the **closest real face** (regular for a bold run on a
  regular-only family, etc.) + typed note `FaceApproximated` in the report.

> **Ratified errata · 23 Nov 2026 (T28a)**: the selection above runs on a bucket
> that can be **fused** by the double indexing of §4.2: a face whose nameID 1 is
> "Arial Narrow" but whose nameID 16 is "Arial" also ends up in the "arial" bucket.
> Without precedence, the deterministic ordering of paths (byte-lexicographic:
> `ARIALN.TTF` < `arial.ttf`) made the wrong face win **with a match believed
> exact** — on the bench every "Arial" request returned Arial Narrow (DOCK-ADV
> evidence: `TMP\dock-adv\fontprobe-output.txt`, `nametables.txt`). Law: faces
> registered under their **own nameID 1** (primary) have absolute precedence in
> bucket selection; the nameID 16 aliases only make it **findable** and never
> compete — neither for the family nor for the style (a missing style is
> approximated on the primary faces, not borrowed from the alias). An
> **alias-only** bucket (no primary face: the "Carlito Display"/"Carlito" case of
> §5) resolves on its aliases.

In MVP **no synthesis** of bold/italic (no artificial embolden/oblique): a real
face is used and the divergence is declared (§9-D6).

### 4.5 Final fallback

If family and substitute resolve in no source:

- resolution **does not fail and does not stop**: deterministic `LastResort` = the
  Regular face of Carlito if present, otherwise the first available face in scan
  order; typed note `MissingFont { family }` in the report;
- in parallel the strict API `FontStore::require(families)` (I-04) exists: it fails
  with `MissingFonts` listing **all** the families that ended up in LastResort. It is
  the channel through which the CLI and the bench verify the font resolution
  guarantee and it is the subject of the RED "resolution that fails listing the
  fonts not found".

### 4.6 Exposed metrics

The `fonts` crate exposes for every face (in **font units**, i.e. fractions of an em;
the conversion to points is the layout's, with the formula of R-06 §4.7):

- `units_per_em` (`head`);
- `hhea`: ascender, descender, line_gap;
- `OS/2` typo: ascender, descender, line_gap; `OS/2` win: ascent, descent;
- `OS/2` v2+: `cap_height` (optional).

> **Confirmation · 10 Nov 2026**: `usWinDescent` is the **raw table value, without
> sign** (positive, e.g. 700), per the OS/2 specification. ttf-parser exposes it
> negated (`windows_descender()`, for its internal arithmetic) and the code puts the
> sign back: "from the file" = unsigned table value.

**All** the vertical-metric families are exposed: which one governs line height is a
decision of the line-height rule, on bench evidence, and must not be burned here
(§9-D7).

### 4.7 The report (transparency, `StyleReport` pattern)

`FontReport` aggregates per resolution (family+style): request, effective family,
origin (Configured/System/Bundle/LastResort), applied substitution, selected
face and notes (approximated face, font skipped because corrupt, missing folder),
with counts. The bench saves it as an artifact of the font resolution guarantee.

### 4.8 Determinism

Scan with stable order (paths sorted lexicographically per source, faces in
index order): same `FontStoreConfig` → same index → same report.

## 5. Declared edge cases

| Case | Behavior |
|---|---|
| Requested face missing (bold on a regular-only family) | Closest face + note `FaceApproximated` (§4.4) |
| `.ttc` with multiple faces | One index entry per face, with its own index (§4.2) |
| nameID 16 ≠ nameID 1 | Both indexed; "Cambria" and "Cambria Math" coexist. In the fused bucket the face with the exact nameID 1 wins (errata §4.4, T28a) |
| Same family in configured and system | The configured folder wins (cascade order) |
| Non-font file or corrupt font in a source | Skipped and counted (`SkippedInvalidFont`), never an error |
| Configured folder missing or empty | The cascade continues + note |
| Font registered in the registry but outside the canonical folders | Not indexed (MVP: directory scan, §4.1) |
| Family unresolvable in any source | LastResort + note `MissingFont`; `require` fails listing it (§4.5) |
| Requested family name empty | Not this rule's business: the default when the ascii slot is `None` belongs to a layout rule |
| Requested family with different caps/spaces ("calibri ", "CALIBRI") | Case-insensitive match with trim (§4.2) |

> **Homologation · 10 Nov 2026**: only files with extension `.ttf`/`.otf`/`.ttc` are
> candidates for indexing; every other file is ignored **silently** (no note),
> even if the content were a valid font — avoids spurious notes in system folders
> (eula.txt, readme…). A font with an atypical extension must be exposed with the
> right extension in a configured folder.

## 6. What this rule does NOT cover

- **Shaping and per-script slot choice** (ascii/hAnsi/eastAsia/cs per character,
  `w:hint`): shaping. Here the family requested by the I-03 cascade is resolved (ascii
  slot, R-01 D5).
- **Embedding and subsetting in the PDF**: PDF rendering.
- **OMML equations** (`m:oMath`): post-MVP (plan, tag `sci-`). On the bench LibreOffice
  renders them with its Math engine using LiberationSerif±Italic (observed in
  `sci-10`, §7.5): it is not a family substitution and does not bind MantoConvertPdf.
  Consequence: `sci-10` is a candidate **expected class "different"** in the class
  registry (R-14 §4.3) when the bench compares MantoConvertPdf's PDFs (§9-D10).
- **Symbol font for numbering** (Symbol in `numbering.xml` markers): a future
  rule, post-MVP.
- **Variable fonts**: the default instance is read; no variation control
  (post-MVP).
- **Hinting and rasterization**: not our concern (the PDF carries the glyphs, the
  viewer rasterizes).
- **Fonts embedded in the DOCX package** (obfuscated `word/fonts/*.odttf`):
  post-MVP; the corpus does not exercise them.
- **Color fonts** (COLR/CBDT), effects: out.

## 7. Evidence collected (9 Nov 2026, local bench)

1. **Declared vs used.** fontTable declares 10 families but half is python-docx
   template noise: Courier (2 styles never applied), Times New Roman, Symbol, ＭＳ 明朝,
   ＭＳ ゴシック, MS Mincho, MS Gothic appear in **no** golden (0/78 PDFs).
   Operative are only: theme (major.latin = Calibri, minor.latin = Cambria on all
   78), Consolas (10 docs: `sci-01..08` + `f-03` + `stress/sci-long`), Georgia and
   Trebuchet MS (`f-02`).
2. **Golden (`pdffonts`, 78 PDFs):** Cambria 78, Calibri 65, Cambria-Bold 59,
   Calibri-Italic 51, Calibri-Bold 36, Cambria-Italic 28, Consolas 10, Georgia 1,
   TrebuchetMS 1, Calibri-BoldItalic 1. All the operatively requested families are
   installed on the bench: **LibreOffice never substituted a family on the corpus** —
   the table §4.3 is L1-fixture territory.
3. **Registry ≠ name table.** `cambria.ttc` is registered as the value "Cambria &
   Cambria Math (TrueType)": the registry value's name is not the family name.
   Identity is read from the file's name table (a direct argument for the ttf-parser
   dependency, ADR-0005 accepted).
4. **LibreOffice without bundles of its own.** `C:\Program Files\LibreOffice\share\fonts\
   truetype` contains 0 files: the golden master uses system fonts. The cascade's
   "system" source is the one that guarantees parity with the bench; the product's
   OFL bundle must be distributed and registered separately (and on the bench it is
   never needed).
5. **`sci-10` is the only golden with LiberationSerif±Italic.** In the DOCX the only
   `<m:oMath>` of the entire corpus (2 equations: `x=-b±√Δ/2a` and `E=mc²`, injected
   by the generator, `scenarios.py:367-369`). `pdftohtml -xml` shows those lines
   rendered in LiberationSerif: it is the Math engine's font, not a substitution.
   OMML = post-MVP → expected class "different" for `sci-10` (§9-D10). Channel
   caveat: the text of those lines comes out of `pdftohtml` as mojibake (imperfect
   ToUnicode of the subset) — the same kind of artifacts censused on the pdftotext
   channel.
6. **Installed on the bench** (environment manifest, hash): Calibri, Carlito, Caladea,
   Cambria (TTC), Georgia, Consolas, Liberation, Courier New, Times New Roman — 463
   files. The bench machine is the complete "system" source for the corpus.
7. **Census caveats** (declared): the regex on `w:rFonts` also captured the values
   of `w:lang` ("ja-JP", "en-US": artifacts, not fonts); the `pdffonts` names are
   PostScript ("TrebuchetMS" = family "Trebuchet MS"); `fontTable.xml` is a
   declarative registry, not the operative source (runs count, it does not).

## 8. Minimal example

- `features/f-01.docx`: the I-03 cascade requests Calibri (Title) and Cambria (body) →
  both in `C:\Windows\Fonts` (Cambria = face of the TTC) → origin System, zero
  substitutions, zero notes; report: 2 families resolved.
- Machine without Calibri (L1 fixture): Calibri absent from every source, Carlito
  present in the bundle → resolution `Substituted { Calibri → Carlito }`; bold run →
  Carlito's Bold face.
- Document asking for "Fantasy Serif" (nonexistent everywhere): LastResort (Carlito) +
  note `MissingFont { "Fantasy Serif" }`; `require(["Fantasy Serif"])` →
  `Err(MissingFonts { families: ["Fantasy Serif"] })`.
- `synthetic/sci-10.docx`: requested families = the usual ones (Cambria/Cambia, no
  Consolas); the OMML equations do not pass through R-10 in MVP — expected and
  declared difference.

## 9. Ratified decisions (9 Nov 2026)

- **D1 — Cascade** (formalizes the decision §13.2-17 already taken): configured →
  system → OFL bundle; the first source that contains the family wins; origin always
  in the report. System = scan of the canonical folders, registry never consulted
  for identity.
- **D2 — Family identity**: name table (nameID 1 and 16 both indexed),
  case-insensitive match + trim; TTC indexed per face.
- **D3 — Substitution table**: the three guarantee rows (Calibri→Carlito,
  Cambria→Caladea, Arial→Liberation Sans) **plus** the two additional rows (Times New
  Roman→Liberation Serif, Courier New→Liberation Mono, same Liberation set). Ratified
  scope: **5 rows**.
- **D4 — When it fires**: only when a family is entirely absent from the three
  sources; the substitute is searched in the same cascade; always in the report.
- **D5 — Final fallback**: deterministic LastResort (Carlito if present, otherwise
  first available face) + note; rendering never stops. The strict API
  `require` fails listing the families in LastResort (subject of the font-resolution
  RED).
- **D6 — Face selection**: exact match on fsSelection/macStyle, otherwise closest
  real face + note; no synthesis in MVP. *(Errata 10 Nov 2026 on the flags
  consulted: see §4.4.)*
- **D7 — Metrics**: units_per_em + hhea + OS/2 (typo and win) + cap_height; the
  line-height choice is deferred to the line-height rule on bench evidence.
- **D8 — Report**: aggregated per resolution (family+style) with counts and typed
  notes, `StyleReport` pattern.
- **D9 — Bundle pinning**: OFL bundle versions pinned with a dedicated ADR
  (a project-conventions requirement). Proposal: the **same versions installed on the
  bench and hashed in the environment manifest**, so bench and product coincide;
  acquisition from official channels when the bundle becomes a deliverable (the
  bench never exercises it: the system source covers everything).
- **D10 — OMML/`sci-10`**: post-MVP confirmed; expected class "different" for
  `sci-10` to be recorded in the class registry (R-14 §4.3) when MantoConvertPdf's
  PDF comparison is activated.
