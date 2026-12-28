# Changelog

All notable changes to this project are documented here. The format is based
on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.9.28] - 2026-12-28

The details release: line breaks, tables and pictures follow LibreOffice
more closely. On the bench of 244 real-world documents 215 now look right
(180 in v0.9.27), 240 have the same page count as LibreOffice and 232 keep
at least 99% of the words.

Packages for Windows and Linux; macOS stays at v0.9.25 for now.

### Added

- **Automatic hyphenation of English**, British and American, when the
  document or the paragraph asks for it.
- **Block arrows, line ends, round corners and flipped shapes** paint their
  measured outline, also inside table cells.
- The horizontal line of Word, line numbers and the page fields of headers
  and footers.
- Long footnotes continue on the next page.

### Changed

- **Tables**: rows split between pages, cells merged across pages, nested
  and floating tables, and the text and conditions of the table style follow
  the measured rules.
- **Pictures and boxes**: objects anchored in a paragraph, text beside and
  behind them, pictures at the end of a page and several pictures on one
  line stand where the reference puts them.
- **Lines**: justified lines, character spacing, tabs and East Asian text
  break and stretch like the reference.
- Indents of styles, lists and paragraphs merge value by value.
- Charts take their measured line widths, markers, legend and titles.

### Fixed

- A paragraph whose mark is hidden joins the next one.
- A table of contents removes the spacing only of the headings it names.
- An empty line after a content control keeps the height of its own mark.

## [0.9.27] - 2026-12-25

The layout release: tables, text boxes, headers and page breaks sit
where LibreOffice puts them. On the bench of 244 real-world documents
180 now look right (same words, lines and pictures in place), 228 have
the same page count as LibreOffice and 226 keep at least 99% of the
words.

Packages for Windows and Linux; macOS stays at v0.9.25 for now.

### Added

- **Symbols the font lacks** are drawn from the next font that has them,
  instead of an empty square.
- **Borders and fills**: header and footer tables paint theirs, shading
  patterns paint their blended colour, run shading paints, and thick,
  triple and narrow double borders follow the measured widths.
- Theme colours with a luminance change, underlined text inside a text
  box, and list numbers with the bold, italic and colour of their level.

### Changed

- **Text beside anchored boxes and floating tables**: the first line
  decides whether the text fits next to the box or goes below it, and an
  empty paragraph stays on the page of its box.
- **Tables**: tab stops work inside cells, split rows keep their margins
  and borders, column widths and automatic widths round like the
  reference, and rows chained by the table style stay together.
- **Page breaks**: a continuous section keeps the size and margins of the
  page it finds, and the space a break does not cover is kept.
- **Pictures**: inline images stand side by side, also in headers, and an
  image after the text of a cell stays on its line.
- Automatic spacing in lists, page grids, line spacing below single and
  the text scale follow the measured rules.
- A raised or lowered text grows its line, and a page break in the middle
  of a paragraph keeps the paragraph mark on the new page.
- Paragraph side borders and fills take their measured room.
- The text of a shape can sit in the middle of its box.
- In documents of recent Word versions a line that ends in italic wraps
  where the reference wraps it.

### Fixed

- An automatic colour, in a style or on the text itself, clears the
  inherited one, and turns white on a dark box.
- Text that switches the underline of its style off is no longer
  underlined.
- A document that declares no default font starts from Calibri 11.
- Neighbouring paragraphs with the same borders share one box.
- A checkbox after a tab keeps its square.

## [0.9.26] - 2026-12-24

The fidelity release: two and a half weeks of measuring real
documents against LibreOffice and closing the gaps one rule at a
time. On the bench of 244 real-world documents every file converts,
213 have the same page count as LibreOffice and 212 keep at least
99% of the words; 24 still carry serious layout differences.

Packages for Windows and Linux; macOS stays at v0.9.25 for now.

### Added

- **Right-to-left text**: Arabic and Hebrew runs follow the visual
  order, right-to-left lines lay their blocks from the right, and
  complex scripts use their own font and size.
- **More image formats**: interlaced PNG (palette, grayscale and
  truecolor), LZW-compressed TIFF, single-frame GIF, and cropped
  pictures.
- **More of what Word draws**: straight connectors with their
  arrowheads, grouped shapes, pictures and text boxes, VML freeforms,
  rectangles and lines, and the preview picture of embedded OLE
  objects.
- **Page furniture**: page borders, line numbers, framed paragraphs
  (`w:framePr`), columns of different widths and explicit column
  breaks.
- **Table cells**: text rotated bottom-to-top, footnotes referenced
  from a cell, and the declared border colours.
- Checkbox form fields, the `FILENAME` field, text scaling (`w:w`)
  and automatic white text on dark cells.

### Changed

- **Pagination is closer to LibreOffice**: many measured rules now
  govern spacing between paragraphs, rows split across pages,
  vertically merged cells, floating tables, tab stops, text boxes,
  headers and footers.
- Line breaking handles dashes, hyphens, non-breaking spaces and
  justified lines the way the reference does.
- **Smaller PDFs**: the page content is now compressed (one long test
  document went from 16.2 MB to 2.7 MB).

### Fixed

- **Memory safety**: the grayscale, low-bit-depth and truecolor PNG
  decoders now honour the pixel limit and stop inflating at the
  declared size, like the other image paths. A crafted picture is
  refused instead of exhausting the memory.
- A crash on some documents with right-to-left text.

## [0.9.25] - 2026-12-07

The window ships everywhere (v0.9.24's news, told late) and the
Linux package learns to start.

### Fixed

- **The v0.9.24 Linux package carried a GUI that did not start**
  on most real distros: the CI built it on a bleeding-edge runner
  and the binary asked for glibc 2.43 - Debian 13 speaks 2.41,
  Ubuntu 24.04 LTS speaks 2.39. The Linux job now builds on
  Ubuntu 22.04 (glibc 2.35): the package runs on Debian 12+,
  Ubuntu 22.04+ and friends. The CLI was never affected - it
  asked for nothing but the C library all along.

- The Linux build stops pretending to need gtk3: the file
  dialogs ride the rfd defaults (xdg-desktop-portal + wayland) -
  nothing to apt-install, nothing extra at runtime. The
  libgtk-3-dev step was dead weight in the workflows.

### Added

- **install.sh rides the Linux archive** (optional): it copies
  the executables and the guaranteed font bundle into
  ~/.local/bin and warns when the system's glibc is older than
  the binaries. No root, no daemon - delete the folder and it is
  gone.

- **The window in every package**: the Linux and macOS tar.gz
  carry the GUI next to the CLI - the same archive, the same
  fonts (the v0.9.24 news; its release notes came out empty
  because the changelog section was missing, this one carries
  both).

- The README says what the product is: a batch tool born to
  convert unattended, two faces - the GUI and the command line -
  and a command line built for workflows (deterministic output,
  JSON report, exit codes that tell the truth). The bench is
  told by category, not by count; the download section carries
  the honest platform label (developed on Windows, tested on
  Linux in a virtual machine, compiled-only on macOS);
  docs/rules/ and docs/decisions/ open the rules and the
  decisions to English readers - the Italian originals stay the
  ratified texts.

## [0.9.23] - 2026-12-06

The safety release: the runaway-conversion incident, the dependency
advisories, and the window that speaks two more platforms.

### Fixed

- **The memory incident of 6 dic** (a conversion may fail, never the
  machine): a page-taller table row with a repeating header restarted
  from its top on every continuation page - an infinite pagination
  loop that grew a conversion to 72,7 GB and exhausted the machine.
  The header copy never clears the pending row's resume anymore; the
  regression test rides along.

### Added

- **The process memory wall**: the CLI and the GUI put themselves in
  a Windows Job Object with a 4 GB limit (`--max-memory <MB>`, the
  `MANTOFLASHPDF_MAX_MEMORY` environment variable) - a runaway
  conversion dies with the process, never the machine; a watchdog
  thread speaks the converting file before the clean exit. The
  pagination carries a 100 000-page backstop (a typed error, never an
  OOM) and the PNG inflate is capped at its declared size (an IDAT
  bomb under a truthful IHDR rejects before the allocation).

- **The security jump zip 2 to 9** (six RustSec advisories closed,
  one CRITICAL): the same miniz_oxide deflate engine, one line of
  API, and zip 9's own mendacious-size guard mapped to the package's
  typed errors - the thirteen security tests stay green exactly as
  they were.

- **The list paints what the view holds** (B5, the virtualized rows):
  the document list hands the window's total count and row height to
  the toolkit and paints only the visible range - a thousand files
  cost what fifteen do, and the list stays flat under any load.

- **The window on macOS and Linux**: the port is complete - the
  system font discovery (three macOS directories, four Linux ones,
  the deterministic cascade order), the native file dialogs, the
  Finder Trash and the reveals, the wayland and x11 backends. The CI
  compiles the window on both platforms at every push; the Linux
  build is collaudata end-to-end on a real Debian (window, dialogs,
  conversion, export, reveal), while macOS stays honestly labeled:
  compiled by the CI, not tested on hardware.

- **Engine stability (the C1/C3a/C3b campaign)**: five real documents
  that did not convert now do - the zero tab-stop panic, the
  size-less textbox cascade, the orphan glyphs without ToUnicode
  (U+FFFD), and the header-copy pagination loop of the incident
  above (a typed conversion failure, never the machine). The line
  numbers of manuscripts (`w:lnNumType`) render - 13/13 scientific
  documents improved (up to +46% aligned lines). Multiple textboxes
  in one host paragraph no longer duplicate the first's text (up to
  +73% aligned lines on 60-field forms).

## [0.9.17] - 2026-12-06

The quality release: the converter's fidelity on hard documents, the
guaranteed font bundle, and the two-row window.

### Added

- **The guaranteed OFL font bundle ships with every package**
  (ADR-0021): Carlito, Caladea and Liberation (Regular, Bold, Italic,
  BoldItalic each) pinned to the exact versions the quality gates ran
  on, plus OpenSymbol — as a `fonts\` folder next to the executables.
  A machine without the right fonts keeps the certified layout
  fidelity instead of falling back to unrelated metrics.
- **The window grows a second row and the virtual habits of the
  development line** (the UX list, verbatim from the design line):
  - **Two-row list with the filter drawer**: the actions above (Add
    documents, Add folder, the Include-subfolders flag), the search
    and the Filters button below; the pill drawer (All / Done /
    Fallback / Queued / Failed) stays closed by default and opens
    with the button; with a filter active and the drawer closed, the
    button says so (the pill name and its count).
  - **The run auto-scrolls**: during conversion the list follows the
    processing front; the user's hand (wheel or bar) suspends the
    chase, which resumes when the front comes back into view.
  - **The Output panel carries Sources**: one Include-subfolders
    flag for the whole app, next to Add folder, persisted in
    settings.txt.
  - **Every column sorts** (position, name, folder, size, status,
    time, reason) and **the columns resize under the payer law**
    (the dragged border pays, the neighbor only collects up to its
    default).
  - **The wizard's 1b review becomes the Single**: two rows per
    document (name + ellipsized path), 50 rows, 100 px renewal per
    column.
  - **The executable icon** (the window's M now travels on the task
    bar too).
  - **Tooltips on the four post-conversion buttons** (New batch,
    Reconvert, Open folder, Export report).
  - **The user's touch wins over the run-end automations**: touching
    the Filters button or a pill during conversion means the drawer
    does not open and the filter does not move at the end (the
    designer's verdict on the Fallback-filter rule).
- The campaign engines (this release carries hundreds of measured
  fidelity fixes): field-driven tables of contents, conditional table
  formatting (band shading, header and first-column emphasis, the
  suppressed inner rules), embedded fonts (`.odttf` deobfuscation),
  page-number restarts, continuous section breaks, text wrapping
  around anchored images, revision marks, and the table splitting
  laws — a row that fits the page now splits exactly where the
  reference splits it, empty continuation slot included.

### Fixed

- The long-document family: page counts now follow the reference
  (the table split thresholds — the trailing spacing, the border
  band, the empty-cell exception — measured to the twip on the
  reference output).
- The window keeps its DPI manifest (0.9.1) and gains the resizable
  columns, the drag reordering and the live search the development
  line built since.

### Notes

- The sample-files.com campaign closes at 100% of its measurable
  documents in class A or B (0 documents failing, 1 outside the
  measurement: a tracked-changes file the reference itself cannot
  load — this converter processes it).
- The full license text of the SIL Open Font License 1.1 ships in
  the package's `fonts\` folder.

## [0.9.2] - 2026-12-04

The multi-platform release (the Manto.RustPad packaging pattern):

- **Linux x64 and macOS (aarch64)**: the command line ships as a
  tar.gz with its SHA256. The window stays a Windows program for now —
  the font engine knows the Windows directories and the port is on the
  roadmap — so those packages carry the CLI only.
- The download page speaks three platforms: Windows x64 (CLI and GUI),
  Linux x64, macOS.

## [0.9.1] - 2026-12-03

Released within the hour of 0.9.0, which was pulled: its CI build used a
toolchain the bench never validated and shipped a GUI without the DPI
manifest, plus a DLL with no interface.

- The release pipeline builds the BENCH toolchain (the gnu target) on CI:
  the published binaries are the same family the quality gates ran on,
  DPI manifest included.
- The native DLL leaves the download page until its C interface exists
  (the `ffi` crate is a placeholder); it returns the day the ABI lands.

### Changed

- The project is renamed MantoFlashPdf (repository `Manto.FlashPdf`,
  executables `MantoFlashPdf-CLI.exe` and `MantoFlashPdf-GUI.exe`, library
  `mantoflashpdf.dll`). Version 0.1.0 below keeps the names it shipped with.
- README and manual rewritten; the manual is now a user guide
  ([docs/MANUAL.md](docs/MANUAL.md), English and Italian).
- The GUI is rebuilt around a measured design system: every size follows a
  rule, not a hand-copied number. Two layouts, one click apart in the title
  bar — a step-by-step wizard (drop → review → convert → summary) and a
  single-screen view with live tiles; light and dark themes, English and
  Italian. The file lists and the output panel wear visible floating
  scrollbars; the window keeps a sane minimum size (960×640).

### Added

- The summary screen reports the fallback reasons and the slowest documents;
  every run exports a CSV report.
- Message windows (errors, merge discards) share the classic modal design;
  destructive actions always ask.

### Fixed

- The destination choice survives a wipe; the confirm modal shares the
  loader window geometry (no jump).
- Detail cards follow the tile grid; the converting headline is one run
  (correct in Italian too); labels never overflow the Italian UI.

## [0.1.0] - 2026-11-27

First public early-access release: DOCX → PDF conversion at native speed,
with LibreOffice-comparable output.

Measured on the certified bench (78-document corpus + 50-document campaign,
golden master LibreOffice 26.2.6.3):

- 115.5× faster than LibreOffice in batch (0.020 s/document)
- 50/50 campaign documents raster-comparable to LibreOffice (SSIM,
  symmetric 100 dpi), equations included
- byte-deterministic output, zero unsafe code

### Added

- `MantoConvertPdf-CLI.exe` — single document and batch conversion
  (folders, globs, `--merge`, `--report` JSON, `--jobs`)
- `MantoConvertPdf-GUI.exe` — desktop app (English/Italian UI, light/dark
  themes, portable settings)
- `mantoconvert.dll` — C ABI for embedding
- clean-room behavior rules in Italian ([docs/regole/](docs/regole/)) and
  dated design decisions ([docs/adr/](docs/adr/))

### Known limits (reported honestly by the engine, never silently degraded)

- OMML equations are not rendered yet
- floating images with square/tight text wrap (`wrapNone` anchors work)
- some field types (e.g. DATE) render from the document's cached value
- fonts come from the system cascade; the bundled OFL set ships with the
  installer (roadmap)
