<table>
  <tr>
    <td valign="middle">
      <h1>MantoFlashPdf</h1>
      <h3>Word to PDF in 20 milliseconds per document</h3>
      <p>
        <img src="docs/img/badges/115x-en.svg" alt="115 times faster than LibreOffice" />
        <img src="docs/img/badges/20ms-en.svg" alt="20 milliseconds per document" />
        <img src="docs/img/badges/bench-en.svg" alt="measured on hundreds of real documents" />
        <img src="docs/img/badges/unsafe.svg" alt="zero unsafe" />
        <a href="LICENSE"><img src="docs/img/badges/license.svg" alt="AGPL-3.0" /></a>
      </p>
      <p>
        <a href="#download">Download</a> ·
        <a href="docs/MANUAL.md">Manual</a> ·
        <a href="#building-from-source">Building from source</a> ·
        <a href="#other-projects">Other projects</a> ·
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

MantoFlashPdf is a DOCX → PDF converter written in Rust from scratch, born as a batch tool: a file, a folder, a whole tree of documents, converted unattended. It needs neither Word nor LibreOffice and has no installer: you copy the executable and run it. The window and the command line are two faces of the same engine - and the command line is built to live inside workflows: deterministic output, JSON report, exit codes that tell the truth.

| From the command line | From the window |
|:---:|:---:|
| [![The CLI converts a folder: one line per document, with the time in milliseconds](docs/img/cli-demo.gif)](#from-the-command-line) | [![The window: drop the documents, one click, all converted](docs/img/gui-demo.gif)](#from-the-window) |

## Why it exists

I had to convert thousands of Word documents to PDF, and the solutions around did not convince me.

- **LibreOffice** makes high-quality PDFs, but it is slow: about three seconds per document. A thousand documents, almost an hour of waiting.
- **The quality converters** are born as SDKs for developers, not as tools to put in the hands of the people who use the documents. One that was fast, faithful and simply ready to run was not there - or not with the quality I expected.

So I wrote MantoFlashPdf, which takes the best of both: **fast** (about 20 milliseconds per document, 115× faster than LibreOffice) and **faithful** (the bench documents compared page by page against LibreOffice's output, equations included).

The secret is the architecture. MantoFlashPdf is not an editor: it reads the document, lays out the text and writes the PDF, nothing else. The fonts stay loaded from one document to the next, and the files of a folder convert in parallel.

## Measurements

| | Speed | Output |
|---|---|---|
| LibreOffice 26.2, batch mode | 1× | the reference |
| **MantoFlashPdf** | **115×**, i.e. 0.020 s per document | the bench documents comparable to the reference, equations included |

The bench: hundreds of real documents sorted by category - text and styles; lists, tables and images; headers and footers, footnotes, fields and forms; business, technical and thesis documents; complex and editorial layouts; scientific papers with equations; down to stress tests - with LibreOffice 26.2.6.3 as the reference, the same machine for both. Each document is converted by both programs, the pages are rasterized at 100 dpi and compared one by one with SSIM. Timings and comparisons come from scripts (in [`tools/bench/`](tools/bench/)), not from eyeballing. The bench documents are not public for confidentiality reasons.

Two more properties are checked on every change:

- **deterministic output**: the same DOCX gives the same PDF, byte for byte. No dates or timestamps end up in the file;
- **no `unsafe` blocks** in the product code.

Word's behavior was reconstructed by measurement, without reading LibreOffice's source: document in, PDF out, measure. Every rule the engine applies (line spacing, line breaking, tables, font substitution, equations) is written down in [`docs/rules/`](docs/rules/) together with the measurements behind it.

## Download

Every platform has the window and the command line: Windows x64 in the ZIP, Linux x64 and macOS in the tar.gz archives (macOS stays at v0.9.25 for now). Nothing to install: extract and run.

The honest label: developed on Windows, tested on Linux inside a virtual machine, on macOS only compiled - never run on real hardware.

On Linux the archive carries `install.sh` (optional): it copies the executables and the font bundle into `~/.local/bin` and speaks up if the system is too old. The CLI needs nothing but the C library (glibc 2.35 or newer); the GUI wants a desktop session, X11 or Wayland - the file dialogs speak xdg-desktop-portal, which every mainstream desktop carries.

<div align="center">
<details>
<summary><h3>💚 ⬇️ DOWNLOAD ⬇️ 💚</h3></summary>
<br/>
<p align="center">
  <a href="https://github.com/heavymanto/Manto.FlashPdf"><img src="docs/img/star.png" alt="Star" width="120" /></a>
  <br/><br/>
  <b>We give you the software. You give us a star.</b> ⭐<br/>
  <i>Stars make dreams — and for a young project they are the proof<br/>
  it matters. They fuel what comes next.</i>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf"><img src="https://img.shields.io/badge/%E2%AD%90-GIVE%20US%20A%20STAR-e3b341?style=for-the-badge" alt="Give us a star" /></a>
  <br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/stargazers"><img src="https://img.shields.io/github/stars/heavymanto/Manto.FlashPdf?style=flat-square&label=stars" alt="stars" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases"><img src="https://img.shields.io/github/downloads/heavymanto/Manto.FlashPdf/total?style=flat-square&label=downloads" alt="downloads" /></a>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/download/v0.9.28/MantoFlashPdf-0.9.28-win-x64.zip"><img src="https://img.shields.io/badge/%E2%AC%87-Windows%20x64-2ea44f?style=for-the-badge" alt="Windows x64" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/download/v0.9.28/MantoFlashPdf-0.9.28-linux-x64.tar.gz"><img src="https://img.shields.io/badge/%E2%AC%87-Linux%20x64-2ea44f?style=for-the-badge" alt="Linux x64" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/download/v0.9.25/MantoFlashPdf-0.9.25-macos-aarch64.tar.gz"><img src="https://img.shields.io/badge/%E2%AC%87-macOS-2ea44f?style=for-the-badge" alt="macOS" /></a>
</p>
</details>
</div>

On Windows you can also take the single executables: [MantoFlashPdf-CLI.exe](https://github.com/heavymanto/Manto.FlashPdf/releases/latest/download/MantoFlashPdf-CLI.exe) · [MantoFlashPdf-GUI.exe](https://github.com/heavymanto/Manto.FlashPdf/releases/latest/download/MantoFlashPdf-GUI.exe). Release notes and earlier builds are in [Releases](https://github.com/heavymanto/Manto.FlashPdf/releases).

## Two ways to use it

| | What it does |
|---|---|
| **`MantoFlashPdf-CLI.exe`** | Converts a file, a folder (subfolders included if you want) or a glob. One PDF per document or a single merged PDF, JSON report, thread count of your choice. |
| **`MantoFlashPdf-GUI.exe`** | The same conversion from a window: drop the documents, choose where to save them, convert. English and Italian, light and dark theme. |

Both faces drive the same batch engine. Point the CLI at a folder from a script, a scheduled task or a pipeline: the same DOCX always gives the same PDF, byte for byte; the JSON report says what happened, the exit code says how it ended - safe to automate, safe to chain.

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
| `ffi` · `cli` · `gui` | The planned C ABI, the command line, the window |

## Building from source

You need Rust 1.85 or later.

```sh
cargo build --release
```

The executables end up in `target/release/`. The window (`gui`) builds on Windows, Linux and macOS; on Linux the gtk3 development libraries are needed (`libgtk-3-dev`), the same ones the CI installs.

## Development

Every feature starts from a failing test and ends with the smallest change that makes it pass. A change that makes even one bench document worse does not get merged.

```sh
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

Code and comments are in English. The rules ([`docs/rules/`](docs/rules/)) and the design decisions ([`docs/decisions/`](docs/decisions/)) are translated here; the Italian originals ([`docs/regole/`](docs/regole/), [`docs/adr/`](docs/adr/)) stay the ratified texts. The project was called «MRP» until November 2026 and then MantoConvertPdf: the dated records keep the name of their time. To contribute, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Roadmap

The done things live in the [changelog](CHANGELOG.md) - the document list of v0.9.17, the safety release v0.9.23, the window everywhere of v0.9.24, the fidelity release v0.9.26, the layout release v0.9.27, the details release v0.9.28. What is not done yet:

- **The conversion engine, always**: the steady grind - more documents right, fewer rough edges.
- **Other features**: the ones the users will ask for, when they ask.
- **A real Mac**: the window compiled up to v0.9.25 and the macOS package is paused there; no human eye has ever seen it on real hardware - the day a Mac lands on the bench, it gets tested for real.

## Other projects

- [Manto.RustPad](https://mantox.it/showcase/rustpad) — a log viewer for files that don't fit in RAM, written in Rust · [code](https://github.com/heavymanto/Manto.RustPad)
- [MantoFreeDisk](https://mantox.it/showcase/freedisk) — "Where did my disk space go?": the Rust disk-space analyzer · [code](https://github.com/heavymanto/Manto.FreeDisk)
- [MantoX](https://mantox.it) — the blog, and the person behind all of this

## License

**AGPL-3.0-only**: the full text is in [`LICENSE`](LICENSE) and every source file carries the SPDX header. If you embed MantoFlashPdf in a product or offer it as a network service, your project must be distributed under a compatible license. The author, sole copyright holder, can grant commercial licenses. All dependencies use permissive licenses (MIT, Apache-2.0, BSD, Zlib, MPL, BSL-1.0).

---

Written by [Manto](https://github.com/heavymanto).
