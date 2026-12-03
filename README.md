<table>
  <tr>
    <td valign="middle">
      <h1>MantoConvertPdf</h1>
      <h3>DOCX → PDF conversion at native speed, with LibreOffice-comparable output</h3>
      <p>
        <img src="https://img.shields.io/badge/115%C3%97-FASTER%20THAN%20LIBREOFFICE-e3b341?style=for-the-badge" alt="115x faster than LibreOffice" />
        <img src="https://img.shields.io/badge/PER%20DOCUMENT-20%20MILLISECONDS-e3b341?style=for-the-badge" alt="20 milliseconds per document" />
        <img src="https://img.shields.io/badge/50%20OF%2050-RASTER%20COMPARABLE-e3b341?style=for-the-badge" alt="50 of 50 documents raster-comparable" />
        <img src="https://img.shields.io/badge/OUTPUT-BYTE%20DETERMINISTIC-e3b341?style=for-the-badge" alt="byte-deterministic output" />
        <img src="https://img.shields.io/badge/GUI-REDESIGNED%202026-e3b341?style=for-the-badge" alt="GUI redesigned 2026" />
        <img src="https://img.shields.io/badge/UNSAFE-ZERO-brightgreen?style=for-the-badge" alt="zero unsafe" />
      </p>
      <p>
        <a href="https://github.com/heavymanto/Manto.ConvertPdf/actions/workflows/ci.yml"><img src="https://github.com/heavymanto/Manto.ConvertPdf/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
        <img src="https://img.shields.io/badge/license-AGPL--3.0-brightgreen" alt="AGPL-3.0" />
        <img src="https://img.shields.io/badge/status-core%20%E2%89%8896%25-orange" alt="core about 96%" />
      </p>
      <p>
        <a href="#downloads"><img src="https://img.shields.io/badge/%F0%9F%94%BD-DOWNLOADS-007ec6?style=flat-square" alt="Downloads" /></a>
        <a href="#quickstart"><img src="https://img.shields.io/badge/%F0%9F%94%A7-QUICKSTART-007ec6?style=flat-square" alt="Quickstart" /></a>
        <a href="docs/MANUAL.md"><img src="https://img.shields.io/badge/%F0%9F%93%96-MANUAL-007ec6?style=flat-square" alt="Manual" /></a>
        <a href="#architecture-one-pipeline-thirteen-crates"><img src="https://img.shields.io/badge/%E2%9A%99%EF%B8%8F-ARCHITECTURE-007ec6?style=flat-square" alt="Architecture" /></a>
        <a href="#development"><img src="https://img.shields.io/badge/%F0%9F%A7%AA-DEVELOPMENT-007ec6?style=flat-square" alt="Development" /></a>
        <a href="README.it.md"><img src="https://img.shields.io/badge/%F0%9F%87%AE%F0%9F%87%B9-LEGGILO%20IN%20ITALIANO-007ec6?style=flat-square" alt="Leggilo in italiano" /></a>
      </p>
    </td>
    <td width="25%" valign="middle" align="center">
      <a href="https://github.com/heavymanto">
        <picture>
          <source media="(max-width: 767px)" srcset="docs/img/mnt_c1_small.png" />
          <img src="docs/img/mnt_c1.png" alt="Manto, the author of MantoConvertPdf" />
        </picture>
      </a>
    </td>
  </tr>
</table>

---

## Abstract

**Convert Word documents to PDF in about 20 milliseconds per document — 115× faster than LibreOffice on the same corpus — with output that is measurably comparable, page by page, to LibreOffice's.**

A DOCX → PDF converter written in Rust from scratch, available as a **CLI**, a **desktop GUI**, a **native DLL** and (soon) a **NuGet package** — four access points, one engine. The window was redesigned in 2026 around a measured design census: calm, dark-first, two layouts, English and Italian — the speed of the terminal with the comfort of a desk app.

| `MantoConvertPdf-CLI` — in the terminal | `MantoConvertPdf-GUI` — in a window |
|:---:|:---:|
| <a href="#quickstart"><img src="docs/img/cli-demo.gif" alt="MantoConvertPdf-CLI in motion: a folder of documents, one line each, milliseconds per document" /></a> | <a href="#four-access-points-one-engine"><img src="docs/img/gui-demo.gif" alt="MantoConvertPdf-GUI in motion: the documents land in the window, one click, all converted" /></a> |

## Downloads

Current release: **v0.1.0 — early access** (November 2026). Nothing to install: the CLI and the GUI are portable executables, the DLL is for embedding. Windows x64 for now; elsewhere you build from source — two commands, in the [Quickstart](#quickstart).

<div align="center">
<details>
<summary><h3>💚 ⬇️ DOWNLOAD ⬇️ 💚</h3></summary>
<br/>
<p align="center">
  <b>We give you the software. You give us a star.</b> ⭐<br/>
  <i>Stars make dreams — and for a young project they are the proof<br/>
  it matters. They fuel what comes next.</i>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf"><img src="https://img.shields.io/badge/%E2%AD%90-GIVE%20US%20A%20STAR-e3b341?style=for-the-badge" alt="Give us a star" /></a>
  <br/>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf/stargazers"><img src="https://img.shields.io/github/stars/heavymanto/Manto.ConvertPdf?style=flat-square&label=stars" alt="stars" /></a>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf/releases"><img src="https://img.shields.io/github/downloads/heavymanto/Manto.ConvertPdf/total?style=flat-square&label=downloads" alt="downloads" /></a>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf/releases/download/v0.1.0/MantoConvertPdf-CLI.exe"><img src="https://img.shields.io/badge/%E2%AC%87-CLI-2ea44f?style=for-the-badge" alt="CLI" /></a>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf/releases/download/v0.1.0/MantoConvertPdf-GUI.exe"><img src="https://img.shields.io/badge/%E2%AC%87-GUI-2ea44f?style=for-the-badge" alt="GUI" /></a>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf/releases/download/v0.1.0/mantoconvert.dll"><img src="https://img.shields.io/badge/%E2%AC%87-DLL-2ea44f?style=for-the-badge" alt="DLL" /></a>
</p>
</details>
</div>

The CLI turns one document or a whole folder into PDFs (`--recursive`, `--merge`, `--report`, `--jobs`); the GUI is the same engine with a window, in English and Italian; the DLL speaks C to whatever language you embed it in. Release notes and every build live in [Releases](https://github.com/heavymanto/Manto.ConvertPdf/releases).

## Why it exists

Converting many `.docx` files to PDF today means choosing between two bad options:

- **LibreOffice** — excellent fidelity, but it is a full document *editor*: every invocation pays process startup, font scanning and an editable document model it then throws away (≈ 2.9 s per document on our bench machine, batch mode).
- **Fast converters** — quicker, but their output visibly drifts from what Word and LibreOffice render: different line breaks, different pagination, different look.

**MantoConvertPdf** is built as a *one-way renderer*: it parses OOXML, lays text out and writes PDF. No editor model, no UNO, no per-invocation startup — a pipeline of pure functions that reuses its font store and shaper across documents. The speed comes from the architecture, not from cutting corners on fidelity.

## Measurements

One bench machine, a corpus of documents, LibreOffice 26.2 as the golden master:

| | A folder of documents | The pages |
|---|---|---|
| LibreOffice, batch mode | ~3 seconds per document | the reference |
| The quick converters | fast | line breaks, pagination and look drift away from the reference |
| **MantoConvertPdf** | **~20 milliseconds per document** | page by page comparable to the reference - every document of the campaign, equations included |

None of this is an impression: every claim is a row of a report generated by a script, the baselines are frozen, and a change that worsens any single document does not get merged. Same input, byte-identical PDF — no timestamps, no hidden dates, no `unsafe` in the shipped product.

**How the numbers are made.** The way Word documents behave was learned the honest way: measured black-box against LibreOffice, never read from its source. Every document of the corpus is converted by both, rendered to images, and compared page by page — the raster comparison the badge counts. The timings come from the same bench machine, the same corpus, LibreOffice 26.2 in batch mode as the reference. And every rule the engine obeys — the line breaking, the spacing, the tables, the font substitution — is written down in [`docs/regole/`](docs/regole/), each one a measurement, not a guess.

## Four access points, one engine

| Access | What you get |
|---|---|
| **`MantoConvertPdf-CLI.exe`** | Single-document and batch conversion: folders, globs, `--recursive`, `--merge`, `--report` (JSON), `--jobs`, `--dry-run`, `--overwrite`. Exit codes: 0 ok, 1 conversion failures, 2 usage error. |
| **`MantoConvertPdf-GUI.exe`** | Desktop app (egui/eframe): two layouts — a step-by-step wizard and a single-screen view — file list with live filter, live output settings, per-document progress, a summary with the fallback report; English/Italian UI, light/dark themes. |
| **`mantoconvert.dll`** | C ABI (`cdylib`) for embedding from any language that speaks C. |
| **NuGet package** | Planned — see the [roadmap](#roadmap). |

The engine converts **without Word or LibreOffice installed** on the machine; the font cascade falls back from the document's fonts to system fonts to a bundled OFL set (Carlito/Caladea/Liberation).

## The GUI: two layouts, one engine

**The 2026 redesign.** The whole window was rebuilt around a measured design census: every door, tile and column speaks a rule, not a hand-copied pixel. The result is a calm, dark-first interface — the light theme and the Italian UI are one click away — that stays out of the way and lets the numbers speak: the tiles tick the real per-document milliseconds as they land.

The window speaks two layouts, one click apart in the title bar:

| Step by step — the guided run | Single screen — everything at once |
|:---:|:---:|
| <img src="docs/img/gui-01-drop.png" alt="Step by step: the drop zone with Add documents and Add folder" /> | <img src="docs/img/gui-06-single.png" alt="Single screen: the document list, the output panel and the live conversion share one window" /> |

**Step by step** walks the run:

| 1 · Drop the documents | 2 · Convert | 3 · Summary |
|:---:|:---:|:---:|
| <img src="docs/img/gui-02-review.png" alt="The review screen: the file list with the filter, and the output panel — one PDF per document or one merged PDF, destination, overwrite" /> | <img src="docs/img/gui-04-converting.png" alt="The converting screen: progress tiles with elapsed and average per document, and the just-converted rows" /> | <img src="docs/img/gui-05-summary.png" alt="The summary screen: totals, open the output folder, the fallback reasons and the slowest documents" /> |

Review the list and the output options — one PDF per document or one merged PDF, destination folder, overwrite — then convert with live per-document progress, and land on a summary with the fallback report and the slowest-document breakdown.

**Single screen** is the dense one: file list with live filter, output settings and the run share one window — start converting and keep working the list; the footer keeps the live total.

Every panel choice is a CLI flag in disguise (`--merge`, `--overwrite`, the destination folder): the GUI drives the very same engine, at the same milliseconds-per-document speed — the tiles tick the real per-document times as they land. English and Italian, light and dark, one portable executable.


## What is supported

Text with the full style cascade (docDefaults, basedOn chains, themes), font substitution and metrics, kerning and tracking, Unicode line breaking and hyphenation, `exact`/`atLeast` line spacing, paragraph spacing and indents, widow/orphan control and keep rules, page and section breaks, multi-column sections, numbered lists, tables (including nested), headers and footers with live `PAGE`/`NUMPAGES` fields, footnotes and endnotes, inline and anchored images (PNG), VML text boxes, text highlight, right-aligned tab stops with dot leaders, superscript/subscript, underlines, paragraph borders.

## Not yet supported

Honesty first — the converter reports every unsupported feature it meets instead of silently degrading:

- **OMML equations beyond the minimum perimeter** (fractions, superscripts and subscripts render; matrices, delimiters, limits and the like are post-MVP)
- Floating images with `square`/`tight` text wrap (`wrapNone` anchors are supported)
- Some field types render from the document's cached value (e.g. `DATE`) rather than being re-evaluated
- Form fields, comments rendering, table autofit

## Architecture: one pipeline, thirteen crates

```text
ooxml-pkg ─→ docx-model ─→ docx-styles ─┐
                                        ├─→ fonts ─→ shaping ─→ layout ─→ pdf-out
                                        └──────────── engine (orchestration + fallback reporting)
                                                            ↑
                                        batch · cli · gui · ffi
```

| Crate | Role |
|---|---|
| `mantoconvert-units` | Typed units: `Twips`, `HalfPoints`, `Emu` |
| `ooxml-pkg` | OOXML package: ZIP reading, content types, relationships, zip-bomb limits |
| `docx-model` | Streaming WordprocessingML parser (quick-xml), document model |
| `docx-styles` | Style cascade, docDefaults, numbering, theme resolution |
| `fonts` | Font discovery (system + bundled OFL), substitution cascade, hhea/OS/2 metrics |
| `shaping` | Shaping (rustybuzz), kerning/tracking, line breaking, hyphenation |
| `layout` | Pagination as a pure function: pages, tables, notes, columns |
| `pdf-out` | Deterministic PDF writer: CID fonts, subsetting, merge |
| `engine` | Orchestration, typed fallback reporting |
| `batch` | Batch planning and parallel execution (rayon) |
| `ffi` · `cli` · `gui` | The three shipped frontends (DLL, CLI, GUI) |

## Quickstart

Build from source (Rust ≥ 1.85):

```bash
cargo build --release
```

Single document:

```bash
target\release\MantoConvertPdf-CLI.exe input.docx output.pdf
```

Batch — a folder tree, one PDF per document, in parallel:

```bash
target\release\MantoConvertPdf-CLI.exe C:\docs --recursive --jobs 8
```

Batch — a glob, everything merged into one PDF, with a JSON report:

```bash
target\release\MantoConvertPdf-CLI.exe C:\docs\*.docx --merge combined.pdf --report report.json
```

## Development

The project grows test-first: every feature starts from a failing test, lands as the smallest change that makes it pass, and leaves a written report behind it. The way Word documents behave was learned the honest way — measured black-box against LibreOffice, never read from its source — and every rule is written down in [`docs/regole/`](docs/regole/). The test bench (corpus, golden-master references, page-by-page comparisons) stays out of the repository for privacy; the tools that drive it are in [`tools/bench/`](tools/bench/).

Code and comments are in English. The method documentation — the rules and the design decisions — stays in Italian: the language it was drafted and ratified in. A translation would be a second, unratified copy of laws that are deliberately verbatim; machine translation reads them well, since they are mostly measurements, formulas and XML. The product was called «MRP» until November 2026 — the dated records in [`docs/adr/`](docs/adr/) keep the name of the time.

```sh
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Roadmap

| Area | Content | Status |
|---|---|---|
| Core engine | text → layout → PDF pipeline | ✅ |
| Quality parity | page-by-page parity with LibreOffice on the bench corpus | ✅ |
| CLI + batch | parallel, merge, JSON report | ✅ |
| Desktop GUI | egui app, en/it UI | ✅ MVP |
| C API | `mantoconvert.dll` | ✅ |
| Real-world validation | G3 tier: real anonymized documents | 🔄 in progress |
| OMML equations | Word math rendering | ☐ post-MVP |
| Packaging | installer, NuGet package, pinned OFL font bundle | ☐ |

## License

**AGPL-3.0-only** — the full license text ships as [`LICENSE`](LICENSE); every source file carries the SPDX header. If you embed MantoConvertPdf in a product or offer it as a network service, your project must be AGPL-compatible; the author (sole copyright holder) reserves the right to grant commercial licenses. All dependencies stay permissively licensed (MIT / Apache-2.0 / BSD / Zlib / MPL / BSL-1.0).
