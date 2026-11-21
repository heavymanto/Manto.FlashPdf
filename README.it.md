<table>
  <tr>
    <td valign="middle">
      <h1>MantoConvertPdf</h1>
      <h3>Conversione DOCX → PDF a velocità nativa, con output comparabile a LibreOffice</h3>
      <p>
        <img src="https://img.shields.io/badge/115%C3%97-PI%C3%99%20VELOCE%20DI%20LIBREOFFICE-e3b341?style=for-the-badge" alt="115x più veloce di LibreOffice" />
        <img src="https://img.shields.io/badge/49%20SU%2050-COMPARABILI%20RASTER-e3b341?style=for-the-badge" alt="49 documenti su 50 raster-comparabili" />
        <img src="https://img.shields.io/badge/OUTPUT-DETERMINISTICO%20AL%20BYTE-e3b341?style=for-the-badge" alt="output deterministico al byte" />
        <img src="https://img.shields.io/badge/UNSAFE-ZERO-brightgreen?style=for-the-badge" alt="zero unsafe" />
      </p>
      <p>
        <a href="https://github.com/heavymanto/Manto.RustPdf/actions/workflows/ci.yml"><img src="https://github.com/heavymanto/Manto.RustPdf/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
        <img src="https://img.shields.io/badge/test-908-brightgreen" alt="908 test" />
        <img src="https://img.shields.io/badge/licenza-AGPL--3.0-brightgreen" alt="AGPL-3.0" />
        <img src="https://img.shields.io/badge/status-core%20%E2%89%8896%25-orange" alt="core circa 96%" />
      </p>
      <p>
        <a href="#download"><img src="https://img.shields.io/badge/%F0%9F%94%BD-DOWNLOAD-007ec6?style=flat-square" alt="Download" /></a>
        <a href="#quickstart"><img src="https://img.shields.io/badge/%F0%9F%94%A7-QUICKSTART-007ec6?style=flat-square" alt="Quickstart" /></a>
        <a href="#architettura-una-pipeline-tredici-crate"><img src="https://img.shields.io/badge/%E2%9A%99%EF%B8%8F-ARCHITETTURA-007ec6?style=flat-square" alt="Architettura" /></a>
        <a href="#sviluppo"><img src="https://img.shields.io/badge/%F0%9F%A7%AA-SVILUPPO-007ec6?style=flat-square" alt="Sviluppo" /></a>
        <a href="README.md"><img src="https://img.shields.io/badge/%F0%9F%87%AC%F0%9F%87%A7-READ%20IT%20IN%20ENGLISH-007ec6?style=flat-square" alt="Read it in English" /></a>
      </p>
    </td>
  </tr>
</table>

---

## Abstract

**Converte documenti Word in PDF in circa 20 millisecondi per documento — 115× più veloce di LibreOffice sullo stesso corpus — con un output misurabilmente comparabile, pagina per pagina, a quello di LibreOffice.**

Un convertitore DOCX → PDF scritto in Rust da zero, disponibile come **CLI**, **GUI desktop**, **DLL nativa** e (presto) **pacchetto NuGet** — quattro accessi, un solo motore.

## Download

Binari precompilati **Windows x64** dalla [**v0.1.0 — early access**](https://github.com/heavymanto/Manto.RustPdf/releases/tag/v0.1.0):

| File | Cosa |
|---|---|
| [`MantoConvertPdf-CLI.exe`](https://github.com/heavymanto/Manto.RustPdf/releases/download/v0.1.0/MantoConvertPdf-CLI.exe) | CLI — conversione mono-documento e batch |
| [`MantoConvertPdf-GUI.exe`](https://github.com/heavymanto/Manto.RustPdf/releases/download/v0.1.0/MantoConvertPdf-GUI.exe) | App desktop (UI inglese/italiana, temi chiaro/scuro) |
| [`mantoconvert.dll`](https://github.com/heavymanto/Manto.RustPdf/releases/download/v0.1.0/mantoconvert.dll) | ABI C per l'embedding |

Tutte le release e le loro note sono in [Releases](https://github.com/heavymanto/Manto.RustPdf/releases); i binari sono costruiti dal tag della release. Per le altre piattaforme, build da sorgente — vedi il [Quickstart](#quickstart).

## Perché esiste

Convertire molti file `.docx` in PDF oggi significa scegliere tra due opzioni cattive:

- **LibreOffice** — fedeltà eccellente, ma è un *editor* di documenti completo: ogni invocazione paga l'avvio del processo, la scansione dei font e un modello modificabile che poi butta via (≈ 2,9 s per documento sulla nostra macchina di banco, in batch).
- **I convertitori veloci** — più rapidi, ma il loro output deriva visibilmente da ciò che Word e LibreOffice rendono: a-capo diversi, impaginazione diversa, aspetto diverso.

**MantoConvertPdf** è costruito come *renderizzatore a senso unico*: legge OOXML, compone il testo e scrive PDF. Niente modello da editor, niente UNO, niente avvio per invocazione — una pipeline di funzioni pure che riusa lo store dei font e lo shaper tra i documenti. La velocità nasce dall'architettura, non dal tagliare gli angoli sulla fedeltà.

## Misurato, non dichiarato

Ogni affermazione di qualità e prestazioni in questo README è una riga di report generata da uno script sul [banco di prova certificato](#sviluppo), mai un'impressione.

| Misura | Risultato |
|---|---|
| Velocità in batch, corpus di 78 documenti | **1,574 s totali (0,020 s/doc)** contro LibreOffice 26.2.6.3 a 226,6 s (2,905 s/doc) → **115,5×** |
| Parità visiva, campagna di 50 documenti vs LibreOffice | **49/50 raster-comparabili** (SSIM su raster simmetrici a 100 dpi: 2 identici ≥ 0,98, 47 accettabili ≥ 0,93; l'unico fuori porta equazioni OMML, [post-MVP](#non-ancora-supportato)) |
| Determinismo dell'output | stesso input → **PDF byte-identico**, nessun timestamp, nessuna data nascosta |
| Codice `unsafe` nel prodotto | **zero blocchi** |

Il golden master è LibreOffice 26.2.6.3, invocato headless con profilo dedicato; i confronti sono simmetrici (entrambi i lati rasterizzati allo stesso modo) e le baseline del corpus sono congelate — una modifica che peggiora *un qualunque* documento non può essere integrata.

## Quattro accessi, un solo motore

| Accesso | Cosa ottieni |
|---|---|
| **`MantoConvertPdf-CLI.exe`** | Conversione mono-documento e batch: cartelle, glob, `--recursive`, `--merge`, `--report` (JSON), `--jobs`, `--dry-run`, `--overwrite`. Codici di uscita: 0 ok, 1 fallimenti di conversione, 2 errore d'uso. |
| **`MantoConvertPdf-GUI.exe`** | App desktop (egui/eframe): lista file con filtro live, stato per conversione, impostazioni live, interfaccia inglese/italiana, temi chiaro/scuro. |
| **`mantoconvert.dll`** | ABI C (`cdylib`) per l'embedding da qualunque linguaggio che parli C. |
| **Pacchetto NuGet** | Previsto — vedi la [roadmap](#roadmap). |

Il motore converte **senza Word né LibreOffice installati** sulla macchina; la cascata dei font scende dai font del documento ai font di sistema fino a un set OFL distribuito col prodotto (Carlito/Caladea/Liberation).

## Cosa è supportato

Testo con la cascata completa degli stili (docDefaults, catene basedOn, temi), sostituzione e metriche dei font, crenatura e tracking, spezzatura di riga Unicode e sillabazione, interlinea `exact`/`atLeast`, spaziatura e rientri di paragrafo, controllo vedove/orfane e regole keep, interruzioni di pagina e sezione, sezioni multi-colonna, liste numerate, tabelle (incluse quelle annidate), intestazioni e piè di pagina con campi `PAGE`/`NUMPAGES` vivi, note a piè di pagina e di chiusura, immagini inline e ancorate (PNG), caselle di testo VML, evidenziazione del testo, tab stop destri con puntini di guida, apici/pedici, sottolineature, bordi di paragrafo.

## Non ancora supportato

Prima l'onestà — il convertitore **dichiara** ogni funzione non supportata che incontra invece di degradare in silenzio:

- **Equazioni OMML** (l'unico fuori saglia della campagna; post-MVP)
- Immagini flottanti con wrap del testo `square`/`tight` (le ancore `wrapNone` sono supportate)
- Alcuni tipi di campo rendono dal valore in cache nel documento (es. `DATE`) invece di essere rivalutati
- Campi modulo, resa dei commenti, autofit delle tabelle

## Architettura: una pipeline, tredici crate

```text
ooxml-pkg ─→ docx-model ─→ docx-styles ─┐
                                        ├─→ fonts ─→ shaping ─→ layout ─→ pdf-out
                                        └──────────── engine (orchestrazione + reporting dei fallback)
                                                            ↑
                                        batch · cli · gui · ffi
```

| Crate | Ruolo |
|---|---|
| `mantoconvert-units` | Unità tipizzate: `Twips`, `HalfPoints`, `Emu` |
| `ooxml-pkg` | Pacchetto OOXML: lettura ZIP, content types, relazioni, limiti anti zip-bomb |
| `docx-model` | Parser WordprocessingML in streaming (quick-xml), modello del documento |
| `docx-styles` | Cascata degli stili, docDefaults, numerazione, risoluzione del tema |
| `fonts` | Scoperta dei font (sistema + bundle OFL), cascata di sostituzione, metriche hhea/OS/2 |
| `shaping` | Shaping (rustybuzz), crenatura/tracking, spezzatura di riga, sillabazione |
| `layout` | Impaginazione come funzione pura: pagine, tabelle, note, colonne |
| `pdf-out` | Scrittore PDF deterministico: font CID, subsetting, fusione |
| `engine` | Orchestrazione, reporting tipizzato dei fallback |
| `batch` | Pianificazione ed esecuzione parallela del batch (rayon) |
| `ffi` · `cli` · `gui` | I tre frontend distribuiti (DLL, CLI, GUI) |

## Quickstart

Build da sorgente (Rust ≥ 1.85):

```bash
cargo build --release
```

Documento singolo:

```bash
target\release\MantoConvertPdf-CLI.exe input.docx output.pdf
```

Batch — un albero di cartelle, un PDF per documento, in parallelo:

```bash
target\release\MantoConvertPdf-CLI.exe C:\docs --recursive --jobs 8
```

Batch — un glob, tutto fuso in un solo PDF, con report JSON:

```bash
target\release\MantoConvertPdf-CLI.exe C:\docs\*.docx --merge combined.pdf --report report.json
```

## Sviluppo

- **TDD, rigidamente**: ogni funzione parte da un test che fallisce (`test:` RED), riceve la modifica più piccola che lo fa passare (`fix:` GREEN) e si rifattorizza solo a verde (`refactor:`). Ogni task lascia un report in [`docs/tdd/`](docs/tdd/).
- **Clean-room**: nessun sorgente LibreOffice è mai stato letto o tradotto per costruire questo prodotto. Ogni regola di comportamento è stata dedotta in black-box, per misura, ed è scritta (in italiano, per convenzione) in [`docs/regole/`](docs/regole/) — è il firewall sia di licenza sia di design.
- **Banco di prova**: il corpus (78 documenti certificati in 4 tier, riferimenti golden master, confronto SSIM) vive *fuori* dal repository per privacy; nel repo restano gli strumenti ([`tools/bench/`](tools/bench/)) e i riepiloghi dei report. 908 test in fast lane girano in secondi; i gate in slow lane eseguono il corpus contro le baseline congelate.
- **Convenzioni**: codice e commenti in inglese; documentazione di progetto (regole, ADR, report TDD) in italiano; le interfacce si cambiano solo tramite ADR ([`docs/adr/`](docs/adr/)).
- Il prodotto si chiamava «MRP» fino al 12 novembre 2026: le menzioni storiche nei report e negli ADR conservano il vecchio nome.

## Roadmap

| Area | Contenuto | Stato |
|---|---|---|
| Motore core | pipeline testo → layout → PDF | ✅ |
| Parità di qualità | corpus certificato + campagna 50 documenti vs LibreOffice | ✅ 49/50 |
| CLI + batch | parallelo, fusione, report JSON | ✅ |
| GUI desktop | app egui, UI en/it | ✅ MVP |
| API C | `mantoconvert.dll` | ✅ |
| Validazione sul reale | tier G3: documenti reali anonimizzati | 🔄 in corso |
| Equazioni OMML | resa della matematica di Word | ☐ post-MVP |
| Packaging | installer, pacchetto NuGet, bundle OFL pinnato | ☐ |

## Licenza

**AGPL-3.0-only** — il testo integrale della licenza è in [`LICENSE`](LICENSE); ogni file sorgente porta l'intestazione SPDX. Chi incorpora MantoConvertPdf in un prodotto o lo offre come servizio di rete deve rilasciare il proprio progetto in forma compatibile con l'AGPL; l'autore (unico detentore del copyright) si riserva la facoltà di concedere licenze commerciali. Le dipendenze restano tutte a licenza permissiva (MIT / Apache-2.0 / BSD / Zlib / MPL / BSL-1.0).
