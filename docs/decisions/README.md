# docs/decisions — Architecture Decision Records

> English translation of [`../adr/README.md`](../adr/README.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

Every decision (dependencies, thresholds, spec interpretations, structure) leaves an ADR here. Approved interfaces (I-xx) change only with an ADR.

| ADR | Title | Status |
|-----|--------|-------|
| [ADR-0001](ADR-0001-mrp-units.md) | Crate `mrp-units` — typed units (I-11) | accepted 8 Nov 2026 |
| [ADR-0002](ADR-0002-workspace-ci.md) | Cargo workspace and CI fast lane | accepted 8 Nov 2026 |
| [ADR-0003](ADR-0003-ooxml-pkg-dependencies.md) | External dependencies: zip and quick-xml (extended to docx-model/docx-styles) | proposed 9 Nov 2026 |
| [ADR-0004](ADR-0004-ooxml-pkg-rels-invalid.md) | `PkgError::RelsInvalid` — unreadable `.rels` | proposed 9 Nov 2026 |
| [ADR-0005](ADR-0005-fonts-ttf-parser.md) | Fonts dependencies: ttf-parser | accepted 9 Nov 2026 |
| [ADR-0006](ADR-0006-shaping-rustybuzz.md) | Shaping dependencies: rustybuzz + unicode-linebreak | accepted 10 Nov 2026 |
| [ADR-0007](ADR-0007-pdf-out-pdf-writer-subsetter.md) | pdf-out dependencies: pdf-writer + subsetter | accepted 11 Nov 2026 |
| [ADR-0008](ADR-0008-cli-clap-serde-json.md) | cli dependencies: clap + serde_json | accepted 11 Nov 2026 |
| [ADR-0009](ADR-0009-rename-to-mantoconvertpdf.md) | Product rename to MantoConvertPdf | accepted 12 Nov 2026 |
| [ADR-0010](ADR-0010-gui-native-windows-gui.md) | GUI dependency: native-windows-gui | withdrawn 19 Nov 2026 (errata T15t) |
| [ADR-0011](ADR-0011-rayon.md) | Batch parallelism: rayon | accepted 19 Nov 2026 |
| [ADR-0012](ADR-0012-winapi-painter.md) | gui dependency: winapi (dark theme painter) | withdrawn 19 Nov 2026 (errata T15t) |
| [ADR-0013](ADR-0013-eframe-egui.md) | gui dependency: eframe 0.32 (egui) — license exception | accepted 19 Nov 2026 |
| [ADR-0014](ADR-0014-mantopad-copy-agpl.md) | Copy of the MantoPad themes | accepted 19 Nov 2026 |
| [ADR-0015](ADR-0015-gui-rfd.md) | gui dependency: rfd 0.18 (native dialogs) | accepted with deferred ratification (T15r) |
