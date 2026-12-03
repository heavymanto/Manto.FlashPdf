<table>
  <tr>
    <td valign="middle">
      <h1>MantoFlashPdf</h1>
      <h3>Word to PDF in 20 milliseconds per document</h3>
      <p>
        <img src="docs/img/badges/115x-en.svg" alt="115 times faster than LibreOffice" />
        <img src="docs/img/badges/20ms-en.svg" alt="20 milliseconds per document" />
        <img src="docs/img/badges/50of50-en.svg" alt="50 of 50 documents comparable to LibreOffice" />
        <img src="docs/img/badges/unsafe.svg" alt="zero unsafe" />
        <a href="LICENSE"><img src="docs/img/badges/license.svg" alt="AGPL-3.0" /></a>
      </p>
      <p>
        <a href="#download">Download</a> ·
        <a href="docs/MANUAL.md">Manual</a> ·
        <a href="#building-from-source">Building from source</a> ·
        <a href="README.it.md">Italiano</a>
      </p>
    </td>
    <td width="25%" valign="middle" align="center">
      <a href="https://github.com/heavymanto">
        <picture>
          <source media="(max-width: 767px)" srcset="docs/img/mnt_c1_small.png" />
          <img src="docs/img/mnt_c1.png" alt="Manto, the author of MantoFlashPdf" />
        </picture>
      </a>
    </td>
  </tr>
</table>

---

## Abstract

**Converts Word documents to PDF in about 20 milliseconds each, 115 times faster than LibreOffice, with output that holds up page by page.**

MantoFlashPdf is a DOCX → PDF converter written in Rust from scratch. It needs neither Word nor LibreOffice and has no installer: you copy the executable and run it. Use it from the command line, from a desktop window, or as a DLL inside another program. All three run the same engine.

| From the command line | From the window |
|:---:|:---:|
| [![The CLI converts a folder: one line per document, with the time in milliseconds](docs/img/cli-demo.gif)](#from-the-command-line) | [![The window: drop the documents, one click, all converted](docs/img/gui-demo.gif)](#from-the-window) |

## Why it exists

This project was born from a daily chore: convert a thousand Word documents to PDF, and find yourself waiting most of an hour.

The two roads I knew did not convince me:

- **LibreOffice** makes excellent PDFs, but it is a whole program: every conversion starts it from scratch and makes it read every font again. About three seconds a document; a thousand documents, most of an hour.
- **The fast converters** skip the very work that makes text look right: the line breaks, the pagination, the whole look drift away from what Word shows.

**MantoFlashPdf** takes both: about **20 milliseconds per document** — 115× faster than LibreOffice, same corpus, same machine — and an output that stays comparable to it page by page (50 of 50 documents of the measurement campaign, equations included). The difference is the architecture: LibreOffice is an editor, and for every document it builds an editable model it then throws away. MantoFlashPdf does one thing — it reads the DOCX, lays out the text, writes the PDF — keeps its fonts in memory from one document to the next, and converts the documents of a batch in parallel on every core.

## Measurements

| | Speed | Output |
|---|---|---|
| LibreOffice 26.2, batch mode | 1× | the reference |
| **MantoFlashPdf** | **115×**, i.e. 0.020 s per document | 50 of 50 documents comparable to the reference, equations included |

The bench: a corpus of 78 documents plus a campaign of 50, LibreOffice 26.2.6.3 as the reference, the same machine for both. Each document is converted by both programs, the pages are rasterized at 100 dpi and compared one by one with SSIM. Timings and comparisons come from scripts (in [`tools/bench/`](tools/bench/)), not from eyeballing. The bench documents are not public for confidentiality reasons.

Two more properties are checked on every change:

- **deterministic output**: the same DOCX gives the same PDF, byte for byte. No dates or timestamps end up in the file;
- **no `unsafe` blocks** in the product code.

Word's behavior was reconstructed by measurement, without reading LibreOffice's source: document in, PDF out, measure. Every rule the engine applies (line spacing, line breaking, tables, font substitution, equations) is written down in [`docs/regole/`](docs/regole/) (in Italian) together with the measurements behind it.

## Download

Windows x64 for now. Nothing to install: download the executable and run it.

<div align="center">
<details>
<summary><h3>💚 ⬇️ DOWNLOAD ⬇️ 💚</h3></summary>
<br/>
<p align="center">
  <b>We give you the software. You give us a star.</b> ⭐<br/>
  <i>Stars make dreams — and for a young project they are the proof<br/>
  it matters. They fuel what comes next.</i>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf"><img src="https://img.shields.io/badge/%E2%AD%90-GIVE%20US%20A%20STAR-e3b341?style=for-the-badge" alt="Give us a star" /></a>
  <br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/stargazers"><img src="https://img.shields.io/github/stars/heavymanto/Manto.FlashPdf?style=flat-square&label=stars" alt="stars" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases"><img src="https://img.shields.io/github/downloads/heavymanto/Manto.FlashPdf/total?style=flat-square&label=downloads" alt="downloads" /></a>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/latest/download/MantoFlashPdf-CLI.exe"><img src="docs/img/badges/dl-cli.svg" alt="Download the CLI" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/latest/download/MantoFlashPdf-GUI.exe"><img src="docs/img/badges/dl-gui.svg" alt="Download the GUI" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/latest/download/mantoflashpdf.dll"><img src="docs/img/badges/dl-dll.svg" alt="Download the DLL" /></a>
</p>
</details>
</div>

Release notes and earlier builds are in [Releases](https://github.com/heavymanto/Manto.FlashPdf/releases).

## Three ways to use it

| | What it does |
|---|---|
| **`MantoFlashPdf-CLI.exe`** | Converts a file, a folder (subfolders included if you want) or a glob. One PDF per document or a single merged PDF, JSON report, thread count of your choice. |
| **`MantoFlashPdf-GUI.exe`** | The same conversion from a window: drop the documents, choose where to save them, convert. English and Italian, light and dark theme. |
| **`mantoflashpdf.dll`** | C interface to call the converter from other languages. |

### From the command line

```bat
:: one document
MantoFlashPdf-CLI.exe report.docx report.pdf

:: a folder and its subfolders, the PDFs in C:\pdf
MantoFlashPdf-CLI.exe C:\documents --recursive --out-dir C:\pdf

:: every .docx in a folder into one PDF, with a JSON report
MantoFlashPdf-CLI.exe C:\documents\*.docx --merge merged.pdf --report report.json
```

Every option is in the [manual](docs/MANUAL.md#command-line).

### From the window

The window has two layouts, switched from the title bar. **Step by step** walks you through three screens: documents, conversion, summary. **Single screen** keeps the list, the options and the progress in one view.

| Step by step | Single screen |
|:---:|:---:|
| ![Step by step: the area where you drop the documents](docs/img/gui-01-drop.png) | ![Single screen: list, output options and progress in one window](docs/img/gui-06-single.png) |

| Review the list | Convert | Summary |
|:---:|:---:|:---:|
| ![The document list with the filter and the output options panel](docs/img/gui-02-review.png) | ![Conversion in progress: documents converted, elapsed time, average per document](docs/img/gui-04-converting.png) | ![The summary: totals, fallback reasons, slowest documents](docs/img/gui-05-summary.png) |

During the conversion the window shows the real time of each document. At the end the summary lists any fallbacks and the slowest documents, and exports a CSV report.

## What it supports

- Styles with the full inheritance chain (docDefaults, basedOn, themes), numbered and bulleted lists.
- Line spacing, paragraph spacing, indents, tab stops with dot leaders, paragraph borders, highlighting, superscript and subscript, underlines.
- Unicode line breaking with hyphenation, widow and orphan control, keep-together rules.
- Page and section breaks, multi-column sections.
- Tables, nested ones included.
- Headers and footers with computed `PAGE` and `NUMPAGES` fields, footnotes and endnotes.
- PNG and JPEG images, inline or anchored without text wrapping; VML text boxes.
- Equations (OMML): fractions, superscripts and subscripts, radicals, delimiters, matrices, sums and integrals, limits, accents, functions.
- Fonts: when a document font is not installed, its metric-compatible equivalent is used (Calibri → Carlito, Cambria → Caladea, Arial → Liberation Sans, Times New Roman → Liberation Serif, Courier New → Liberation Mono).

## Not supported yet

When the engine meets something it cannot render, it records it in the document's report instead of skipping it silently.

- `.docx` only: no `.doc`, `.odt`, Excel or PowerPoint.
- Anchored images with text wrapping around them (`square`, `tight`).
- Embedded OLE charts and Visio drawings.
- Some fields, such as `DATE`, show the value saved in the document instead of being recomputed.
- Form fields and comments.

## Architecture

One pipeline, split into thirteen crates. Each stage is a pure function of the previous one.

```text
ooxml-pkg → docx-model → docx-styles → fonts → shaping → layout → pdf-out
                                     engine (orchestration and fallback report)
                                     batch · cli · gui · ffi
```

| Crate | Job |
|---|---|
| `mantoflashpdf-units` | Typed units: `Twips`, `HalfPoints`, `Emu` |
| `ooxml-pkg` | OOXML package reading: ZIP, content types, relationships, zip-bomb limits |
| `docx-model` | Streaming WordprocessingML parser (quick-xml) and document model |
| `docx-styles` | Style cascade, numbering, themes |
| `fonts` | System font discovery, substitutions, metrics |
| `shaping` | Shaping (rustybuzz), kerning, line breaking, hyphenation |
| `layout` | Pagination: pages, tables, notes, columns |
| `pdf-out` | PDF writing: CID fonts, subsetting, merging |
| `engine` | Orchestration and fallback report |
| `batch` | Batch planning and parallel execution (rayon) |
| `ffi` · `cli` · `gui` | DLL, command line, window |

## Building from source

You need Rust 1.85 or later.

```sh
cargo build --release
```

The executables end up in `target/release/`. The window (`gui`) builds on Windows only; the CLI and the DLL also build on Linux, where the CI runs.

## Development

Every feature starts from a failing test and ends with the smallest change that makes it pass. A change that makes even one bench document worse does not get merged.

```sh
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

Code and comments are in English. The rules ([`docs/regole/`](docs/regole/)) and the design decisions ([`docs/adr/`](docs/adr/)) are in Italian, the language they were written and approved in. The project was called «MRP» until November 2026 and then MantoConvertPdf: the dated records keep the name of their time. To contribute, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Roadmap

The next features are about the document list in the window:

- **Drag-and-drop ordering**: rows can be moved with the mouse. With **One merged PDF**, the list order is the page order of the final PDF.
- **Sort by column**: clicking a header sorts by name, folder or size, ascending or descending.
- **Resizable columns**: each column's width is set by dragging its edge, with a minimum width so that none disappears.

## License

**AGPL-3.0-only**: the full text is in [`LICENSE`](LICENSE) and every source file carries the SPDX header. If you embed MantoFlashPdf in a product or offer it as a network service, your project must be distributed under a compatible license. The author, sole copyright holder, can grant commercial licenses. All dependencies use permissive licenses (MIT, Apache-2.0, BSD, Zlib, MPL, BSL-1.0).

---

Written by [Manto](https://github.com/heavymanto). See also [Manto.RustPad](https://github.com/heavymanto/Manto.RustPad).
