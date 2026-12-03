# Changelog

All notable changes to this project are documented here. The format is based
on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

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
