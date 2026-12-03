# MantoConvertPdf — Manual

**English** · [Italiano](MANUAL.it.md)

> The repository, the crates and the executables are called **MantoConvertPdf**; the window and
> the About card call the app **MantoFlashPdf** — the product name (T14c). Same program.
> The window title carries the shell version, the footer's `Ready · engine x.y.z` carries the
> engine version.

## How to read this document

| Field | Meaning |
|---|---|
| **Entry** | How you reach it: click, key, drag. |
| **Command** | The command line that does the same (the CLI has its own section). |
| **Expected response** | What the interface must show or do. This is what a tester checks. |
| **Must not** | What must never happen (data loss, freezes, a wrong file written). |
| **Limits and edge cases** | Missing permissions, existing files, huge batches, narrow windows. |
| **Auto tests** | The automated tests that already cover it, or *none*. |

The interface speaks **English and Italian** (the language menu in the title bar); the strings in
*italics* below are the English ones. The engine is the same one the CLI drives: same speed,
same output, same fallback reporting.

---

## The product in one page

**Convert `.docx` files to PDF, locally, without Word or LibreOffice installed.** One pipeline of
pure functions parses OOXML, lays the text out and writes the PDF: no editor model, no
per-invocation startup — the font store and the shaper are reused across documents. On the bench
corpus: ~20 ms per document, page-by-page comparable to LibreOffice, byte-deterministic output
(same input, byte-identical PDF).

| Access | What you get |
|---|---|
| **`MantoConvertPdf-CLI.exe`** | Terminal: one file, folders, globs; merge, JSON report, parallel jobs. |
| **`MantoConvertPdf-GUI.exe`** | Window: the same engine with a list, live options, progress and summary. |
| **`mantoconvert.dll`** | C ABI for embedding (outside this manual). |

**The window speaks two layouts**, one click apart in the title bar:

| Layout | What it is |
|---|---|
| **Step by step** | The guided run: *Documents → Convert → Summary*, one screen per step. |
| **Single screen** | The dense one: list, output panel and the run share one window. |

Everything is **portable**: no installer, no registry, no `%APPDATA%`. The choices you make
(language, theme, layout, output mode, destination) live in `settings.txt` **next to the
executable** — delete the file and the app returns to the factory defaults (English, system
theme).

---

## The GUI, card by card

### Add documents to the list

| | |
|---|---|
| **Entry** | Drag `.docx` files (or a folder) anywhere on the window; or the *Add documents* door; or *Add folder* + *Include subfolders* for the tree. |
| **Expected response** | The list fills: one row per document with *Document*, *Folder*, *Size*; the footer counts (`Ready · engine x.y.z · N documents`); *Next* wakes up at the first document. |
| **Must not** | A non-`.docx`, an unreadable or a duplicated path must not crash or silently vanish: it is refused with a message window. |
| **Limits** | The *Folder* column truncates long paths. Adding a folder with the subfolder flag off reads only its first level. |
| **Auto tests** | `gui/tests/fonti.rs` (the sources), `gui/tests/lista.rs` (the list), NRT census screens 01–02. |

![The drop zone](img/gui-01-drop.png)

### Review the list

| | |
|---|---|
| **Entry** | *Filter by name…* (live), the ✕ on each row (*Remove from list*), *Add more*, *Clear all*. |
| **Expected response** | The filter narrows the rows as you type; removing a row re-counts the footer; *Clear all* **always asks** (confirmation modal) before emptying the list. |
| **Must not** | The filter must not touch the batch — it only hides rows; *Clear all* must not fire without the confirmation. |
| **Limits** | The filter speaks glob (an invalid pattern is refused with a message, not applied). |
| **Auto tests** | `gui/tests/lista.rs`, `gui/tests/wizard.rs` (the 1b screen), NRT screens 02 and 09. |

![The review screen](img/gui-02-review.png)

### Choose the output

| | |
|---|---|
| **Entry** | The **Output** panel: *Mode* → *One PDF per document* / *One merged PDF*; *Destination* → *Choose…*; *Existing files* → *Overwrite existing PDFs* / *Clear destination folder first*. |
| **Expected response** | The chosen destination is shown in full; *Clear destination folder first* warns that it **moves the existing PDFs of that folder to the Recycle Bin** (its own confirmation modal). |
| **Must not** | The wipe must never touch anything but PDFs in the chosen destination, and never without the confirmation. |
| **Limits** | A destination that cannot be created is refused with a message. |
| **Auto tests** | `gui/tests/merge.rs`, `gui/tests/cestino.rs` (the recycle-bin path), NRT screen 03. |

### Run the conversion (Step by step)

| | |
|---|---|
| **Entry** | *Convert N documents* (the footer door of step 1b). |
| **Command** | `MantoConvertPdf-CLI.exe <folder> --recursive --jobs N` does the same batch without the window. |
| **Expected response** | The converting screen: the tiles tick (*Converted n/N*, *Elapsed*, *Avg per document*, *With fallback*), *Just converted* shows the last rows with their times, the footer offers *Cancel*. |
| **Must not** | The window must never freeze: the run lives on worker threads, the UI keeps painting. *Cancel* stops the batch cleanly — what is already converted stays on disk. |
| **Limits** | The *Converting with N threads…* label reports the pool size (every logical core by default). |
| **Auto tests** | `gui/tests/azioni.rs`, `gui/tests/wizard.rs`, NRT screen 04. |

![The converting screen](img/gui-04-converting.png)

### Read the summary

| | |
|---|---|
| **Entry** | The summary screen, at the end of every run. |
| **Expected response** | *Conversion complete · N PDFs in X.XX s*; *Open output folder*; the **Fallback reasons** card (which features fell back, how many times) and the **Slowest documents** card; the footer: *Back to list*, *Export report* (CSV), *Convert again*, *New batch*. |
| **Must not** | A fallback must never be silent: if the engine substituted a font or skipped a feature, it is counted here. A failed document makes the run report *Failed*, never pretend success. |
| **Limits** | The CSV report carries one row per document (times, pages, fallbacks). |
| **Auto tests** | `gui/tests/wizard.rs`, `gui/tests/parity.rs`, NRT screen 05. |

![The summary screen](img/gui-05-summary.png)

### The single screen

| | |
|---|---|
| **Entry** | The layout switch in the title bar → *Single screen*. |
| **Expected response** | List, filter, output panel and the run share one window; the tiles sit on top (*Documents*, *Converted*, *Elapsed*, *Avg per document*); the footer keeps the live total (`Converting… · n%` then `Completed · N PDFs in X.XX s`). |
| **Must not** | Switching layout mid-run must not lose the batch or the results; a toast says so the first time. |
| **Limits** | At narrow widths the columns truncate (the full names ride the tooltips/summary). |
| **Auto tests** | `gui/tests/singola.rs`, NRT screens 06 and 11. |

![The single screen](img/gui-06-single.png)

### The modals

| | |
|---|---|
| **Entry** | Confirmations (*Clear all*, *Clear destination folder first*, *Remove from list*), the Recycle-Bin progress, and the **message window** (errors, merge reports). |
| **Expected response** | Every modal is the same classic window: veil, header with icon and app name, body, footer with the doors (*OK* / *Cancel*). `Esc` and `Enter` close it. The Recycle-Bin progress wears a spinner. |
| **Must not** | A destructive action must ever fire without its confirmation modal. |
| **Auto tests** | `gui/tests/cestino.rs`, `gui/tests/finestra.rs`, NRT screens 03, 09, 10. |

### The title bar

| | |
|---|---|
| **Entry** | The app's own chrome (the window has no system decorations). |
| **Expected response** | Left: the logo and the app name. Center: the **layout switch** (*Step by step* / *Single screen*). Right: the **language menu** (EN/IT), the **theme toggle** (light/dark), **About** and the window controls (minimize, maximize, close). *About* opens a popover: version, license (AGPL-3.0), *Source code*, *Third-party licenses*. |
| **Must not** | The bar must never hide the steps indicator in the wizard layouts. |
| **Auto tests** | `gui/tests/barra.rs`, `gui/tests/lang.rs`, `gui/tests/tema.rs`, NRT screen 08. |

### Settings and portability

| | |
|---|---|
| **Entry** | `settings.txt` next to the executable — hand-editable, or delete it for the factory defaults. |
| **Expected response** | One `key=value` per line: `lang` (`en`/`it`), `theme` (`light`/`dark`), `tint`, `layout` (`step`/`single`), `output` (`per-document`/`merged`), `destination`, `overwrite` (`on`/`off`), `clear` (`on`/`off`), `toast`. |
| **Must not** | A broken or unknown line must never break the start: the tolerant reader ignores it and keeps that key's default. |
| **Auto tests** | `gui/tests/settings.rs`. |

---

## The command line

```
MantoConvertPdf-CLI.exe [OPTIONS] <input> [output]
```

`<input>` is a `.docx` file, a directory, or a glob pattern. With one file, the optional
`[output]` is the PDF to write; directories and globs write one PDF per document (into the
source folder, or `--out-dir`).

| Option | Meaning |
|---|---|
| `--out-dir <DIR>` | Write one PDF per input into this directory |
| `--merge <PDF>` | Fuse every input into one PDF, in plan order |
| `--report <JSON>` | Write the JSON report here |
| `--pattern <GLOB>` | Filter directory inputs by file name |
| `--recursive` | Walk subdirectories too (directory inputs only) |
| `--dry-run` | Plan only: convert nothing, write nothing |
| `--overwrite` | Replace existing outputs |
| `--skip` | Leave existing outputs alone |
| `--jobs <N>` | Worker count of the batch pool (default: every logical core) |

**Exit codes:** `0` all converted · `1` conversion failures · `2` usage error.

```bash
# one document
MantoConvertPdf-CLI.exe input.docx output.pdf

# a folder tree, one PDF per document, in parallel
MantoConvertPdf-CLI.exe C:\docs --recursive --jobs 8

# a glob, everything merged into one PDF, with a JSON report
MantoConvertPdf-CLI.exe C:\docs\*.docx --merge combined.pdf --report report.json

# what would run, without running it
MantoConvertPdf-CLI.exe C:\docs --recursive --dry-run
```

**Auto tests:** `cli/tests/cli_surface.rs` (usage, exit codes), `cli/tests/jobs.rs` (the pool),
`cli/tests/composition.rs`.

---

## Under the hood

- **No Word, no LibreOffice** — the engine is a one-way renderer: OOXML in, PDF out. The font
  cascade falls back from the document's fonts to system fonts to a bundled OFL set
  (Carlito/Caladea/Liberation).
- **Honest fallbacks** — every unsupported feature the engine meets is reported (per document,
  in the summary card and in the reports), never silently degraded. The current perimeter is in
  the README's *What is supported*.
- **Deterministic** — same input, byte-identical PDF: no timestamps, no hidden dates. `unsafe`
  count in the shipped product: zero.
- **The GUI is a shell over the same session the CLI drives** — the panel choices are the CLI
  flags in disguise (`--merge`, `--overwrite`, the destination).

---

## UX test sheet

A pass over the cards, by hand, on a release build:

| # | Step | Expected |
|---|---|---|
| 1 | Launch the GUI | The drop zone, `Ready · engine x.y.z`, *Next* disabled |
| 2 | Drag a folder of `.docx` | Rows with Document/Folder/Size; footer count |
| 3 | Drag a `.txt` | Refused with the message window, list untouched |
| 4 | Type in the filter | Rows narrow live; footer count of the whole batch |
| 5 | *Clear all* | The confirmation modal appears (every time) |
| 6 | *Clear destination folder first* + Convert | The Recycle-Bin modal with spinner; only PDFs go |
| 7 | Convert | Tiles tick; *Cancel* stops cleanly |
| 8 | Summary | Fallback reasons / Slowest documents; *Export report* writes the CSV |
| 9 | Title bar → *Single screen* | Layout changes, batch intact, toast the first time |
| 10 | Language → IT, theme → light | Every label flips; the layout holds (nothing overflows) |
| 11 | `settings.txt` broken line | The app starts anyway with that key's default |
| 12 | CLI: `--dry-run` on a folder | The plan prints, nothing written, exit 0 |
