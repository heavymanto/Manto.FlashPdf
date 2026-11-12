# MantoConvertPdf

Convertitore **DOCX → PDF** in Rust: più veloce di LibreOffice di ordini di grandezza, qualità visiva comparabile, distribuito come **DLL nativa, pacchetto NuGet, CLI e piccola GUI desktop** — quattro accessi, un solo motore.

> Il prodotto era chiamato «MRP» fino al 12 novembre 2026: le menzioni nei report storici (`docs/tdd/`, ADR, regole) restano quelle di allora.

Licenza: **MPL 2.0** (intestazione in ogni file sorgente).

## Struttura del repository

```text
crates/
├── mantoconvert-units/  # unità tipizzate: Twips, HalfPoints, Emu (I-11)
├── ooxml-pkg/     # pacchetto OOXML: ZIP, content types, relazioni (I-01)
├── docx-model/    # modello interno + parser WordprocessingML (I-02)
├── docx-styles/   # risoluzione stili, numerazione, tema
├── fonts/         # caricamento font, fallback, metriche, subsetting
├── shaping/       # shaping e interruzione di riga
├── layout/        # impaginazione: paragrafi, tabelle, pagine
├── pdf-out/       # scrittura PDF
├── engine/        # orchestrazione + controllo fallback
├── ffi/           # API C → DLL (cdylib)
└── cli/           # eseguibile a riga di comando
docs/
├── regole/        # regole LibreOffice riscritte in italiano (clean-room)
├── adr/           # decisioni architetturali
└── tdd/           # report TDD per task (T00, T01, …)
tools/
├── bench/         # strumenti del banco di prova (Python)
├── gen-corpus/    # generatore del corpus sintetico (Python)
└── ci_status.py   # stato delle run CI (token da git, mai stampato)
```

## Sviluppo

Fast lane locale — gli stessi comandi della CI:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Il **banco di prova** (corpus, riferimenti golden master LibreOffice 26.2.6.3, confronto SSIM) vive **fuori dal repo**, in `<radice progetto>\testbench`, e gira solo sulla macchina Windows locale: ambiente registrato in `testbench\manifest-ambiente.json` (T00). Gli strumenti del banco sono in `tools\bench`.

I **documenti di verità** (architettura, piano TDD, specifiche e interfacce) sono in `<radice progetto>\DOC`, fuori dal repo.

## Convenzioni

- Codice e commenti in **inglese**; documentazione di progetto (regole, ADR, report) in **italiano**.
- Commit in stile conventional, uno per stadio del ciclo TDD: `test:` (RED) → `fix:` (GREEN) → `refactor:`.
- Ogni task lascia un report in `docs/tdd/<task>.tdd.md`.
- Le interfacce approvate (I-xx) si cambiano solo con ADR.
- **Clean-room sacro**: nessun codice LibreOffice qui dentro — il sapere LO passa solo da `docs/regole/` scritte dal revisore umano.

> Repo **privato** `heavymanto/MantoConvertPdf`. Il progetto vive in `D:\SVILUPPO\MantoConvertPdf`; le regole per gli agenti sono in `AGENTS.md` alla radice.
