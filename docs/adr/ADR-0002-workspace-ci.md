# ADR-0002 · Workspace Cargo e CI fast lane

- **Stato**: accettata · 8 nov 2026 (T01)

## Contesto

L'architettura prevede un workspace con un crate per modulo: task piccoli, confini chiari, un task = un crate. Il repository privato `heavymanto/Manto.RustPdf` è già inizializzato con remote verificato. Il banco di prova (golden master LibreOffice, corpus) gira solo sulla macchina Windows locale (T00) e non può vivere in CI.

## Decisione

- **11 crate** come da architettura: `mrp-units`, `ooxml-pkg`, `docx-model`, `docx-styles`, `fonts`, `shaping`, `layout`, `pdf-out`, `engine`, `ffi` (cdylib), `cli` (bin). Il crate `batch` nasce a T13 con la sua ADR.
- **Edition 2024**, resolver 3, `Cargo.lock` committato (riproducibilità della CI).
- **CI fast lane** (GitHub Actions, `ubuntu-latest`, toolchain stable): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Il banco **non** entra in CI: la sua esecuzione resta un evento locale tracciato nei report TDD.
- Il **RED di T01** è una run CI rossa sul commit che aggiunge la workflow senza workspace (run #42525745638, fallita al passo `cargo fmt`); il commit successivo, col workspace completo, la rende verde.
- Intestazione **MPL 2.0** in ogni file sorgente.
- Le dipendenze esterne entrano solo con ADR al momento dell'ingresso; previste dall'architettura: `zip`, `quick-xml`, `rustybuzz`, `skrifa`/`ttf-parser`, `pdf-writer`, `subsetter`, `unicode-linebreak`, `rayon`, `thiserror`.

## Conseguenze

- Ogni commit futuro passa dal test permanente fmt/clippy/test: la CI è il test di regressione dell'infrastruttura.
- I nomi dei crate seguono l'albero dell'architettura (nessun prefisso `mrp-` dove l'architettura non lo prevede).
- La verifica del banco (`tools/bench`) resta manuale/locale: `ci_status.py` legge lo stato delle run CI col token di git, senza mai stamparlo.
