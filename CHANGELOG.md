# Changelog

All notable changes to this project are documented here. The format is based
on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Changed

- The project is renamed MantoFlashPdf (repository `Manto.FlashPdf`,
  executables `MantoFlashPdf-CLI.exe` and `MantoFlashPdf-GUI.exe`, library
  `mantoflashpdf.dll`). Version 0.1.0 below keeps the names it shipped with.
- README and manual rewritten; the manual is now a user guide.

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
