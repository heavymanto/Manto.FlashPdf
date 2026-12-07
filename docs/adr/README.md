# docs/adr — Architecture Decision Records

Ogni decisione (dipendenze, soglie, interpretazioni di specifica, struttura) lascia qui una ADR. Le interfacce approvate (I-xx) si cambiano solo con ADR.

| ADR | Titolo | Stato |
|-----|--------|-------|
| [ADR-0001](ADR-0001-mrp-units.md) | Crate `mrp-units` — unità tipizzate (I-11) | accettata 8 nov 2026 |
| [ADR-0002](ADR-0002-workspace-ci.md) | Workspace Cargo e CI fast lane | accettata 8 nov 2026 |
| [ADR-0003](ADR-0003-ooxml-pkg-dependencies.md) | Dipendenze esterne: zip e quick-xml (estesa a docx-model/docx-styles) | proposta 9 nov 2026 |
| [ADR-0004](ADR-0004-ooxml-pkg-rels-invalid.md) | `PkgError::RelsInvalid` — `.rels` illeggibili | proposta 9 nov 2026 |
| [ADR-0005](ADR-0005-fonts-ttf-parser.md) | Dipendenze fonts: ttf-parser | accettata 9 nov 2026 |
| [ADR-0006](ADR-0006-shaping-rustybuzz.md) | Dipendenze shaping: rustybuzz + unicode-linebreak | accettata 10 nov 2026 |
| [ADR-0007](ADR-0007-pdf-out-pdf-writer-subsetter.md) | Dipendenze pdf-out: pdf-writer + subsetter | accettata 11 nov 2026 |
| [ADR-0008](ADR-0008-cli-clap-serde-json.md) | Dipendenze cli: clap + serde_json | accettata 11 nov 2026 |
| [ADR-0009](ADR-0009-rinomina-mantoconvertpdf.md) | Rinomina del prodotto in MantoConvertPdf | accettata 12 nov 2026 |
| [ADR-0010](ADR-0010-gui-native-windows-gui.md) | Dipendenza GUI: native-windows-gui | ritirata 19 nov 2026 (errata T15t) |
| [ADR-0011](ADR-0011-rayon.md) | Parallelismo del batch: rayon | accettata 19 nov 2026 |
| [ADR-0012](ADR-0012-winapi-painter.md) | Dipendenza gui: winapi (pittore del tema scuro) | ritirata 19 nov 2026 (errata T15t) |
| [ADR-0013](ADR-0013-eframe-egui.md) | Dipendenza gui: eframe 0.32 (egui) — eccezione licenze | accettata 19 nov 2026 |
| [ADR-0014](ADR-0014-copia-mantopad-agpl.md) | Copia dei temi MantoPad | accettata 19 nov 2026 |
| [ADR-0015](ADR-0015-gui-rfd.md) | Dipendenza gui: rfd 0.18 (dialog nativi) | accettata con ratifica differita (T15r) |

The English translations live in [`../decisions/`](../decisions/); this directory holds the ratified Italian originals.
