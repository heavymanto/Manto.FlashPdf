# MantoFlashPdf: user manual

[Italiano](MANUAL.it.md) · **English**

MantoFlashPdf converts Word documents (`.docx`) to PDF. It works without Word or LibreOffice and needs no installation. This manual explains how to use it from the window and from the command line.

- [Before you start](#before-you-start)
- [The window](#the-window)
- [Command line](#command-line)
- [Fonts](#fonts)
- [Fallbacks and limits](#fallbacks-and-limits)
- [Common problems](#common-problems)

---

## Before you start

**Requirements.** Windows x64. No other software needed.

**Installation.** There is none: copy the executables to any folder and run them.

| File | What it is for |
|---|---|
| `MantoFlashPdf-GUI.exe` | The window |
| `MantoFlashPdf-CLI.exe` | The command line |
| `mantoflashpdf.dll` | The library, for embedding the converter in your own program — **not shipped yet**: the C interface is on the roadmap |
| `fonts\` (optional) | Extra fonts used when the system lacks them, see [Fonts](#fonts) |

**Settings.** The window saves language, theme, layout and output options in `settings.txt`, next to the executable. It writes nothing to the registry or to `%APPDATA%`. Delete the file to go back to the initial settings.

---

## The window

The window is in English and Italian. Language, light or dark theme, and layout are changed from the title bar.

There are two layouts:

- **Step by step**: three screens in sequence, *Documents → Convert → Summary*. The easiest way to start.
- **Single screen**: list, options and progress in one view. Handier when you convert different batches often.

You can switch layout at any time, even during a conversion: the list and the results stay.

### 1. Add the documents

![The area where you drop the documents](img/gui-01-drop.png)

There are three ways:

- drop `.docx` files or folders on the window;
- press **Add documents** and pick the files;
- press **Add folder**. With **Include subfolders** on, documents in subfolders are added too; otherwise only the first level.

Files that are not `.docx`, unreadable files and files already in the list are rejected with a message.

### 2. Review the list

![The document list with the output panel](img/gui-02-review.png)

The list shows the name, folder and size of each document.

- **Filter by name…** hides the rows that do not match. Wildcards (`*`, `?`) work too. Hidden rows stay in the batch and are converted.
- The **✕** at the end of a row removes that document from the list.
- **Add more** opens the file picker again.
- **Clear all** removes everything, after a confirmation.

### 3. Choose where to save

The **Output** panel has three groups of options.

**Mode**

- **One PDF per document**: each document becomes a PDF with the same name.
- **One merged PDF**: all documents end up in a single PDF, in list order.

**Destination.** The folder to save into, chosen with **Choose…**.

**Existing files**

- **Overwrite existing PDFs**: a PDF with the same name is replaced. When this is off, that document is skipped and reported.
- **Clear destination folder first**: before converting, moves the PDFs already in the destination to the Recycle Bin. It always asks for confirmation and never touches subfolders or other file types.

### 4. Convert

![Conversion in progress](img/gui-04-converting.png)

The **Convert N documents** button starts the conversion. While it runs, the window shows:

- documents converted out of the total, elapsed time and average per document;
- how many documents had a fallback (see [Fallbacks and limits](#fallbacks-and-limits));
- the most recently converted documents, with the time of each.

The conversion uses every core of the computer. **Cancel** stops it: the PDFs already written stay on disk.

### 5. Read the summary

![The summary](img/gui-05-summary.png)

At the end you see the number of PDFs created and the total time. From here you can:

- **Open output folder**: open the folder with the PDFs;
- check **Fallback reasons**, the elements the engine could not render and how many documents contained them;
- check **Slowest documents**;
- **Export report**: save a CSV report with one row per document (time, pages, fallbacks);
- go **Back to list**, **Convert again** the same batch, or start a **New batch**.

If a document fails to convert, the run is marked as having errors and the document is listed in the summary.

### Single screen

![The single screen](img/gui-06-single.png)

The same functions in one view: list and filter on the left, the **Output** panel on the right, counters at the top. The footer shows the progress and, at the end, the total.

### Confirmation dialogs

Actions that remove documents or move files to the Recycle Bin always ask for confirmation; **Esc** cancels. Information messages close with **Enter** or **Esc**.

### The `settings.txt` file

You can also edit it by hand. One setting per line, as `key=value`; lines starting with `#` are comments.

| Key | Values |
|---|---|
| `lang` | `en`, `it` |
| `theme` | `light`, `dark` (without the line, the Windows theme is followed) |
| `layout` | `step`, `single` |
| `output` | `per-document`, `merged` |
| `destination` | folder path |
| `overwrite` | `on`, `off` |
| `clear` | `on`, `off` |

A wrong line does not block startup: it is ignored and that key keeps its initial value.

---

## Command line

```
MantoFlashPdf-CLI.exe [OPTIONS] <input> [output]
```

`<input>` can be:

- a `.docx` file;
- a folder: the `.docx` files it contains are converted;
- a glob, for example `C:\documents\*.docx`.

**Where the PDFs go.** Each PDF takes the document's name (`report.docx` → `report.pdf`) and goes into the input folder, or into the folder given with `--out-dir`. With `--recursive`, the PDFs of documents in subfolders also all end up in that same folder: two documents with the same name in different subfolders produce the same PDF.

**Relative paths.** Relative paths given to `--out-dir`, `--merge` and `--report` start from the input folder, not from the current directory. `--merge merged.pdf` on `C:\documents` writes `C:\documents\merged.pdf`.

**Short form.** `MantoFlashPdf-CLI.exe report.docx report.pdf` converts one document into the given PDF. No options can be added in this form.

| Option | Effect |
|---|---|
| `--out-dir <FOLDER>` | Writes the PDFs into this folder |
| `--merge <PDF>` | Merges all documents into one PDF |
| `--report <JSON>` | Writes a JSON report with the outcome of each document |
| `--pattern <GLOB>` | With a folder, converts only the files whose name matches |
| `--recursive` | With a folder, goes into subfolders too |
| `--overwrite` | Replaces existing PDFs |
| `--skip` | Skips documents whose PDF already exists |
| `--jobs <N>` | Number of threads (default: every core) |
| `--dry-run` | Shows what would be converted, writes nothing |

Without `--overwrite` or `--skip`, an existing PDF is an error for that document.

**Exit codes**

| Code | Meaning |
|---|---|
| `0` | Every document converted |
| `1` | At least one document not converted |
| `2` | Malformed command (unknown option, missing arguments) |

**Examples**

```bat
:: one document, PDF with a chosen name
MantoFlashPdf-CLI.exe report.docx report.pdf

:: a folder tree, every PDF in C:\pdf, 8 threads
MantoFlashPdf-CLI.exe C:\documents --recursive --out-dir C:\pdf --jobs 8

:: only the files starting with "invoice", overwriting
MantoFlashPdf-CLI.exe C:\documents --pattern "invoice*.docx" --overwrite

:: everything in one PDF, with a report (both written to C:\documents)
MantoFlashPdf-CLI.exe C:\documents\*.docx --merge merged.pdf --report report.json

:: check what would be converted
MantoFlashPdf-CLI.exe C:\documents --recursive --dry-run
```

---

## Fonts

For each piece of text MantoFlashPdf looks for the font in this order:

1. the font named in the document, if installed;
2. its metric-compatible equivalent, if installed. It has the same widths, so lines break at the same points:

   | In the document | Equivalent |
   |---|---|
   | Calibri | Carlito |
   | Cambria | Caladea |
   | Arial | Liberation Sans |
   | Times New Roman | Liberation Serif |
   | Courier New | Liberation Mono |

3. the fonts in the `fonts\` folder next to the executable (the distribution includes OpenSymbol, used for symbols and equations).

If a PDF looks different from the original, the most common cause is a missing font. Installing the document's font, or its equivalent, usually fixes it. Every substitution appears in the report.

---

## Fallbacks and limits

When the engine meets an element it cannot render, it still converts the document and records the element in the report. In the window these cases are counted as **fallbacks** and described under **Fallback reasons**; on the command line they are in the JSON report.

Not supported today:

- formats other than `.docx` (`.doc`, `.odt`, Excel, PowerPoint);
- anchored images with text wrapping around them (`square`, `tight`);
- embedded OLE charts and Visio drawings;
- form fields and comments.

Some fields, such as `DATE`, show the value saved in the document instead of being recomputed.

---

## Common problems

**A document shows as «Skipped» or failed because the PDF already exists.**
In the window, turn on **Overwrite existing PDFs**. On the command line use `--overwrite`, or `--skip` to leave existing PDFs as they are.

**Lines break at different points than in Word.**
Almost always a missing font. See [Fonts](#fonts).

**A file is rejected when I add it.**
The list only accepts files with the `.docx` extension. Save `.doc` files as `.docx` from Word first. A damaged `.docx` is accepted instead, and shows as failed in the summary.

**The window opened in the wrong language.**
Change it from the title bar: the choice is saved in `settings.txt`.
