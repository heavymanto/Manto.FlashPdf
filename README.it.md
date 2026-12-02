<table>
  <tr>
    <td valign="middle">
      <h1>MantoConvertPdf</h1>
      <h3>Conversione DOCX → PDF a velocità nativa, con output comparabile a LibreOffice</h3>
      <p>
        <img src="https://img.shields.io/badge/115%C3%97-PI%C3%99%20VELOCE%20DI%20LIBREOFFICE-e3b341?style=for-the-badge" alt="115x più veloce di LibreOffice" />
        <img src="https://img.shields.io/badge/PER%20DOCUMENTO-20%20MILLISECONDI-e3b341?style=for-the-badge" alt="20 millisecondi per documento" />
        <img src="https://img.shields.io/badge/50%20SU%2050-COMPARABILI%20RASTER-e3b341?style=for-the-badge" alt="50 documenti su 50 raster-comparabili" />
        <img src="https://img.shields.io/badge/OUTPUT-DETERMINISTICO%20AL%20BYTE-e3b341?style=for-the-badge" alt="output deterministico al byte" />
        <img src="https://img.shields.io/badge/GUI-RIDESIGNATA%202026-e3b341?style=for-the-badge" alt="GUI ridesignata nel 2026" />
        <img src="https://img.shields.io/badge/UNSAFE-ZERO-brightgreen?style=for-the-badge" alt="zero unsafe" />
      </p>
      <p>
        <a href="https://github.com/heavymanto/Manto.ConvertPdf/actions/workflows/ci.yml"><img src="https://github.com/heavymanto/Manto.ConvertPdf/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
        <img src="https://img.shields.io/badge/licenza-AGPL--3.0-brightgreen" alt="AGPL-3.0" />
        <img src="https://img.shields.io/badge/status-core%20%E2%89%8896%25-orange" alt="core circa 96%" />
      </p>
      <p>
        <a href="#download"><img src="https://img.shields.io/badge/%F0%9F%94%BD-DOWNLOAD-007ec6?style=flat-square" alt="Download" /></a>
        <a href="#quickstart"><img src="https://img.shields.io/badge/%F0%9F%94%A7-QUICKSTART-007ec6?style=flat-square" alt="Quickstart" /></a>
        <a href="docs/MANUAL.it.md"><img src="https://img.shields.io/badge/%F0%9F%93%96-MANUALE-007ec6?style=flat-square" alt="Manuale" /></a>
        <a href="#architettura-una-pipeline-tredici-crate"><img src="https://img.shields.io/badge/%E2%9A%99%EF%B8%8F-ARCHITETTURA-007ec6?style=flat-square" alt="Architettura" /></a>
        <a href="#sviluppo"><img src="https://img.shields.io/badge/%F0%9F%A7%AA-SVILUPPO-007ec6?style=flat-square" alt="Sviluppo" /></a>
        <a href="README.md"><img src="https://img.shields.io/badge/%F0%9F%87%AC%F0%9F%87%A7-READ%20IT%20IN%20ENGLISH-007ec6?style=flat-square" alt="Read it in English" /></a>
      </p>
    </td>
    <td width="25%" valign="middle" align="center">
      <a href="https://github.com/heavymanto">
        <picture>
          <source media="(max-width: 767px)" srcset="docs/img/mnt_c1_small.png" />
          <img src="docs/img/mnt_c1.png" alt="Manto, l'autore di MantoConvertPdf" />
        </picture>
      </a>
    </td>
  </tr>
</table>

---

## Abstract

**Converte documenti Word in PDF in circa 20 millisecondi per documento — 115× più veloce di LibreOffice sullo stesso corpus — con un output misurabilmente comparabile, pagina per pagina, a quello di LibreOffice.**

Un convertitore DOCX → PDF scritto in Rust da zero, disponibile come **CLI**, **GUI desktop**, **DLL nativa** e (presto) **pacchetto NuGet** — quattro accessi, un solo motore. La finestra è stata ridesignata nel 2026 attorno a un census di design misurato: calma, dark-first, due layout, italiano e inglese — la velocità del terminale con la comodità di un'app da scrivania.

| `MantoConvertPdf-CLI` — nel terminale | `MantoConvertPdf-GUI` — in una finestra |
|:---:|:---:|
| <a href="#quickstart"><img src="docs/img/cli-demo.gif" alt="MantoConvertPdf-CLI in movimento: una cartella di documenti, una riga ciascuno, millisecondi per documento" /></a> | <a href="#quattro-accessi-un-solo-motore"><img src="docs/img/gui-demo.gif" alt="MantoConvertPdf-GUI in movimento: i documenti arrivano nella finestra, un clic, tutti convertiti" /></a> |

## Download

Versione attuale: **v0.1.0 — early access** (novembre 2026). Niente da installare: CLI e GUI sono eseguibili portabili, la DLL è per l'embedding. Per ora Windows x64; sulle altre piattaforme si costruisce da sorgente — due comandi, nel [Quickstart](#quickstart).

<div align="center">
<details>
<summary><h3>💚 ⬇️ DOWNLOAD ⬇️ 💚</h3></summary>
<br/>
<p align="center">
  <b>Noi ti doniamo il software. Tu donaci una stella.</b> ⭐<br/>
  <i>Le stelle fanno sognare — e per un progetto giovane sono la prova<br/>
  che serve. Sono il carburante di ciò che verrà.</i>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf"><img src="https://img.shields.io/badge/%E2%AD%90-LASCIA%20UNA%20STELLA-e3b341?style=for-the-badge" alt="Lascia una stella" /></a>
  <br/>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf/stargazers"><img src="https://img.shields.io/github/stars/heavymanto/Manto.ConvertPdf?style=flat-square&label=stelle" alt="stelle" /></a>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf/releases"><img src="https://img.shields.io/github/downloads/heavymanto/Manto.ConvertPdf/total?style=flat-square&label=download" alt="download" /></a>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf/releases/download/v0.1.0/MantoConvertPdf-CLI.exe"><img src="https://img.shields.io/badge/%E2%AC%87-CLI-2ea44f?style=for-the-badge" alt="CLI" /></a>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf/releases/download/v0.1.0/MantoConvertPdf-GUI.exe"><img src="https://img.shields.io/badge/%E2%AC%87-GUI-2ea44f?style=for-the-badge" alt="GUI" /></a>
  <a href="https://github.com/heavymanto/Manto.ConvertPdf/releases/download/v0.1.0/mantoconvert.dll"><img src="https://img.shields.io/badge/%E2%AC%87-DLL-2ea44f?style=for-the-badge" alt="DLL" /></a>
</p>
</details>
</div>

La CLI trasforma un documento o un'intera cartella in PDF (`--recursive`, `--merge`, `--report`, `--jobs`); la GUI è lo stesso motore con una finestra, in italiano e inglese; la DLL parla C con qualunque linguaggio la incorpori. Note di release e ogni build vivono in [Releases](https://github.com/heavymanto/Manto.ConvertPdf/releases).

## Perché esiste

Convertire molti file `.docx` in PDF oggi significa scegliere tra due opzioni cattive:

- **LibreOffice** — fedeltà eccellente, ma è un *editor* di documenti completo: ogni invocazione paga l'avvio del processo, la scansione dei font e un modello modificabile che poi butta via (≈ 2,9 s per documento sulla nostra macchina di banco, in batch).
- **I convertitori veloci** — più rapidi, ma il loro output deriva visibilmente da ciò che Word e LibreOffice rendono: a-capo diversi, impaginazione diversa, aspetto diverso.

**MantoConvertPdf** è costruito come *renderizzatore a senso unico*: legge OOXML, compone il testo e scrive PDF. Niente modello da editor, niente UNO, niente avvio per invocazione — una pipeline di funzioni pure che riusa lo store dei font e lo shaper tra i documenti. La velocità nasce dall'architettura, non dal tagliare gli angoli sulla fedeltà.

## Misure

Una macchina di banco, un corpus di documenti, LibreOffice 26.2 come golden master:

| | Una cartella di documenti | Le pagine |
|---|---|---|
| LibreOffice, in batch | ~3 secondi per documento | il riferimento |
| I convertitori veloci | rapidi | a-capo, impaginazione e aspetto se ne vanno per conto loro |
| **MantoConvertPdf** | **~20 millisecondi per documento** | comparabile al riferimento pagina per pagina - tutti i documenti della campagna, equazioni comprese |

Nulla di tutto questo è un'impressione: ogni affermazione è una riga di report generata da uno script, le baseline sono congelate, e una modifica che peggiora anche un solo documento non viene integrata. Stesso input, PDF byte-identico — nessun timestamp, nessuna data nascosta, nessun `unsafe` nel prodotto.

**Come nascono i numeri.** Il comportamento dei documenti Word è stato imparato nel modo onesto: misurato black-box contro LibreOffice, mai letto dal suo codice. Ogni documento del corpus viene convertito da entrambi, renderizzato in immagini e confrontato pagina per pagina — la comparazione raster che conta il badge. I tempi arrivano dalla stessa macchina di banco, stesso corpus, LibreOffice 26.2 in batch come riferimento. E ogni regola che il motore rispetta — la spezzatura di riga, la spaziatura, le tabelle, la sostituzione dei font — è scritta in [`docs/regole/`](docs/regole/), ciascuna una misura, non un'ipotesi.

## Quattro accessi, un solo motore

| Accesso | Cosa ottieni |
|---|---|
| **`MantoConvertPdf-CLI.exe`** | Conversione mono-documento e batch: cartelle, glob, `--recursive`, `--merge`, `--report` (JSON), `--jobs`, `--dry-run`, `--overwrite`. Codici di uscita: 0 ok, 1 fallimenti di conversione, 2 errore d'uso. |
| **`MantoConvertPdf-GUI.exe`** | App desktop (egui/eframe): due layout — la procedura guidata passo-passo e la vista a schermata singola — lista file con filtro live, impostazioni di output live, avanzamento per documento, riepilogo con il report dei fallback; interfaccia italiano/inglese, temi chiaro/scuro. |
| **`mantoconvert.dll`** | ABI C (`cdylib`) per l'embedding da qualunque linguaggio che parli C. |
| **Pacchetto NuGet** | Previsto — vedi la [roadmap](#roadmap). |

Il motore converte **senza Word né LibreOffice installati** sulla macchina; la cascata dei font scende dai font del documento ai font di sistema fino a un set OFL distribuito col prodotto (Carlito/Caladea/Liberation).

## La GUI: due layout, un solo motore

**La ridesignata del 2026.** L'intera finestra è stata ricostruita attorno a un census di design misurato: ogni porta, tile e colonna parla una regola, non un pixel copiato a mano. Il risultato è un'interfaccia calma e dark-first — tema chiaro e italiano a un clic di distanza — che non si mette in mezzo e lascia parlare i numeri: le tile segnano i millisecondi reali di ogni documento che atterra.

La finestra parla due layout, a un clic di distanza nella barra del titolo:

| Passo-passo — la corsa guidata | Schermata singola — tutto insieme |
|:---:|:---:|
| <img src="docs/img/gui-01-drop.png" alt="Passo-passo: la zona di drop con Aggiungi documenti e Aggiungi cartella" /> | <img src="docs/img/gui-06-single.png" alt="Schermata singola: la lista dei documenti, il pannello di output e la conversione dal vivo condividono una sola finestra" /> |

**Passo-passo** accompagna la corsa:

| 1 · Trascina i documenti | 2 · Converti | 3 · Riepilogo |
|:---:|:---:|:---:|
| <img src="docs/img/gui-02-review.png" alt="La revisione: la lista dei file col filtro e il pannello di output — un PDF per documento o un PDF unico, destinazione, sovrascrittura" /> | <img src="docs/img/gui-04-converting.png" alt="La conversione: le tile con tempo trascorso e media per documento, e le righe appena convertite" /> | <img src="docs/img/gui-05-summary.png" alt="Il riepilogo: i totali, l'apertura della cartella di output, i motivi di fallback e i documenti più lenti" /> |

Rivedi la lista e le opzioni di output — un PDF per documento o un PDF unico di merge, cartella di destinazione, sovrascrittura — poi converti con l'avanzamento per documento dal vivo, e atterra su un riepilogo col report dei fallback e la classifica dei documenti più lenti.

**Schermata singola** è la vista fitta: lista file con filtro live, impostazioni di output e corsa condividono una sola finestra — avvia la conversione e continua a lavorare sulla lista; il piède tiene il totale dal vivo.

Ogni scelta dei pannelli è una bandiera della CLI travestita (`--merge`, `--overwrite`, la cartella di destinazione): la GUI guida lo stesso identico motore, alla stessa velocità di millisecondi-per-documento — le tile segnano i tempi reali di ogni documento che atterra. Italiano e inglese, chiaro e scuro, un eseguibile portabile.


## Cosa è supportato

Testo con la cascata completa degli stili (docDefaults, catene basedOn, temi), sostituzione e metriche dei font, crenatura e tracking, spezzatura di riga Unicode e sillabazione, interlinea `exact`/`atLeast`, spaziatura e rientri di paragrafo, controllo vedove/orfane e regole keep, interruzioni di pagina e sezione, sezioni multi-colonna, liste numerate, tabelle (incluse quelle annidate), intestazioni e piè di pagina con campi `PAGE`/`NUMPAGES` vivi, note a piè di pagina e di chiusura, immagini inline e ancorate (PNG), caselle di testo VML, evidenziazione del testo, tab stop destri con puntini di guida, apici/pedici, sottolineature, bordi di paragrafo.

## Non ancora supportato

Prima l'onestà — il convertitore **dichiara** ogni funzione non supportata che incontra invece di degradare in silenzio:

- **Equazioni OMML oltre il perimetro minimo** (frazioni, apici e pedici rendono; matrici, delimitatori, limiti e simili sono post-MVP)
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

Il progetto cresce test-first: ogni funzione parte da un test che fallisce, arriva come la modifica più piccola che lo fa passare, e lascia un report scritto dietro di sé. Il modo in cui i documenti Word si comportano è stato imparato nella maniera onesta — misurato in black-box contro LibreOffice, mai letto dal suo sorgente — e ogni regola è scritta in [`docs/regole/`](docs/regole/). Il banco di prova (corpus, riferimenti golden master, confronti pagina per pagina) resta fuori dal repository per privacy; nel repo vivono gli strumenti che lo pilotano ([`tools/bench/`](tools/bench/)).

Codice e commenti in inglese. La documentazione di metodo — regole e decisioni di design — resta in italiano: la lingua in cui è stata scritta e ratificata. Una traduzione sarebbe una seconda copia non ratificata di leggi volutamente verbatim; il traduttore automatico le legge bene, perché sono soprattutto misure, formule e XML. Il prodotto si chiamava «MRP» fino a novembre 2026 — le decisioni datate in [`docs/adr/`](docs/adr/) conservano il nome dell'epoca.

```sh
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Roadmap

| Area | Contenuto | Stato |
|---|---|---|
| Motore core | pipeline testo → layout → PDF | ✅ |
| Parità di qualità | parità pagina per pagina con LibreOffice sul corpus del banco | ✅ |
| CLI + batch | parallelo, fusione, report JSON | ✅ |
| GUI desktop | app egui, UI en/it | ✅ MVP |
| API C | `mantoconvert.dll` | ✅ |
| Validazione sul reale | tier G3: documenti reali anonimizzati | 🔄 in corso |
| Equazioni OMML | resa della matematica di Word | ☐ post-MVP |
| Packaging | installer, pacchetto NuGet, bundle OFL pinnato | ☐ |

## Licenza

**AGPL-3.0-only** — il testo integrale della licenza è in [`LICENSE`](LICENSE); ogni file sorgente porta l'intestazione SPDX. Chi incorpora MantoConvertPdf in un prodotto o lo offre come servizio di rete deve rilasciare il proprio progetto in forma compatibile con l'AGPL; l'autore (unico detentore del copyright) si riserva la facoltà di concedere licenze commerciali. Le dipendenze restano tutte a licenza permissiva (MIT / Apache-2.0 / BSD / Zlib / MPL / BSL-1.0).
