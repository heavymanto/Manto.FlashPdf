<table>
  <tr>
    <td valign="middle">
      <h1>MantoFlashPdf</h1>
      <h3>Da Word a PDF in 20 millisecondi a documento</h3>
      <p>
        <img src="docs/img/badges/115x-it.svg" alt="115 volte più veloce di LibreOffice" />
        <img src="docs/img/badges/20ms-it.svg" alt="20 millisecondi per documento" />
        <img src="docs/img/badges/50of50-it.svg" alt="50 documenti su 50 comparabili a LibreOffice" />
        <img src="docs/img/badges/unsafe.svg" alt="zero unsafe" />
        <a href="LICENSE"><img src="docs/img/badges/licenza.svg" alt="AGPL-3.0" /></a>
      </p>
      <p>
        <a href="#download">Download</a> ·
        <a href="docs/MANUAL.it.md">Manuale</a> ·
        <a href="#compilare-dai-sorgenti">Compilare dai sorgenti</a> ·
        <a href="README.md">English</a>
      </p>
    </td>
    <td width="25%" valign="middle" align="center">
      <a href="https://github.com/heavymanto">
        <picture>
          <source media="(max-width: 767px)" srcset="docs/img/mnt_c1_small.png" />
          <img src="docs/img/mnt_c1.png" alt="Manto, l'autore di MantoFlashPdf" />
        </picture>
      </a>
    </td>
  </tr>
</table>

---

## Abstract

**Converte documenti Word in PDF in circa 20 millisecondi l'uno, 115 volte più in fretta di LibreOffice, con un risultato che regge il confronto pagina per pagina.**

MantoFlashPdf è un convertitore DOCX → PDF scritto in Rust da zero. Non richiede Word né LibreOffice e non si installa: è un eseguibile da copiare e lanciare. Si usa da riga di comando, da una finestra o come DLL dentro un altro programma, e in tutti e tre i casi il motore è lo stesso.

| Da riga di comando | Dalla finestra |
|:---:|:---:|
| [![La CLI converte una cartella: una riga per documento, con il tempo in millisecondi](docs/img/cli-demo.gif)](#da-riga-di-comando) | [![La finestra: si trascinano i documenti, un clic, tutti convertiti](docs/img/gui-demo.gif)](#dalla-finestra) |

## Perché esiste

Questo progetto nasce da una seccatura quotidiana: convertire a PDF mille documenti Word e ritrovarsi ad aspettare la buona parte di un'ora.

Le due strade che conoscevo non mi convincevano:

- **LibreOffice** fa PDF eccellenti, ma è un programma intero: ogni conversione lo fa partire da zero e gli fa rileggere tutti i font. Circa tre secondi a documento; mille documenti, la buona parte di un'ora.
- **I convertitori veloci** saltano proprio il lavoro che rende bene il testo: a fine pagina le righe spezzate, la paginazione e l'aspetto non sono più quelli che Word mostra.

**MantoFlashPdf** prende entrambe le cose: circa **20 millisecondi a documento** — 115 volte più veloce di LibreOffice, stesso corpus, stessa macchina — e un risultato che regge il confronto pagina per pagina con il suo (50 documenti su 50 della campagna di misura, formule comprese). La differenza la fa l'architettura: LibreOffice è un editor, e per ogni documento costruisce un modello modificabile che poi butta via. MantoFlashPdf fa una cosa sola — legge il DOCX, impagina il testo, scrive il PDF — tiene i font in memoria da un documento all'altro e converte i documenti di un lotto in parallelo su tutti i core.

## Misure

| | Velocità | Resa |
|---|---|---|
| LibreOffice 26.2, modalità batch | 1× | è il riferimento |
| **MantoFlashPdf** | **115×**, cioè 0,020 s a documento | 50 documenti su 50 comparabili al riferimento, formule comprese |

Il banco: un corpus di 78 documenti più una campagna di 50, LibreOffice 26.2.6.3 come riferimento, la stessa macchina per entrambi. Ogni documento viene convertito dai due programmi, le pagine vengono rasterizzate a 100 dpi e confrontate una per una con l'indice SSIM. I tempi e i confronti escono da script (in [`tools/bench/`](tools/bench/)), non da prove a occhio. I documenti del banco non sono pubblici per motivi di riservatezza.

Altre due proprietà verificate a ogni modifica:

- **output deterministico**: lo stesso DOCX produce lo stesso PDF, byte per byte. Dentro il file non finiscono date né timestamp;
- **nessun blocco `unsafe`** nel codice del prodotto.

Il comportamento di Word è stato ricostruito misurando, senza leggere il codice di LibreOffice: documento in ingresso, PDF in uscita, misure. Ogni regola che il motore applica (interlinea, spezzatura delle righe, tabelle, sostituzione dei font, formule) è scritta in [`docs/regole/`](docs/regole/) con le misure da cui deriva.

## Download

Per ora Windows x64. Non c'è niente da installare: si scarica l'eseguibile e si lancia.

<div align="center">
<details>
<summary><h3>💚 ⬇️ SCARICA ⬇️ 💚</h3></summary>
<br/>
<p align="center">
  <b>Noi ti diamo il programma. Tu ci dai una stella.</b> ⭐<br/>
  <i>Le stelle fanno i sogni — e per un progetto giovane sono la prova<br/>
  che conta. Alimentano quello che arriva dopo.</i>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf"><img src="https://img.shields.io/badge/%E2%AD%90-DACCI%20UNA%20STELLA-e3b341?style=for-the-badge" alt="Dacci una stella" /></a>
  <br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/stargazers"><img src="https://img.shields.io/github/stars/heavymanto/Manto.FlashPdf?style=flat-square&label=stelle" alt="stelle" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases"><img src="https://img.shields.io/github/downloads/heavymanto/Manto.FlashPdf/total?style=flat-square&label=download" alt="download" /></a>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/latest/download/MantoFlashPdf-CLI.exe"><img src="docs/img/badges/dl-cli.svg" alt="Scarica la CLI" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/latest/download/MantoFlashPdf-GUI.exe"><img src="docs/img/badges/dl-gui.svg" alt="Scarica la GUI" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/latest/download/mantoflashpdf.dll"><img src="docs/img/badges/dl-dll.svg" alt="Scarica la DLL" /></a>
</p>
</details>
</div>

Note di versione e build precedenti sono in [Releases](https://github.com/heavymanto/Manto.FlashPdf/releases).

## Tre modi di usarlo

| | Cosa fa |
|---|---|
| **`MantoFlashPdf-CLI.exe`** | Converte un file, una cartella (anche con le sottocartelle) o un glob. Un PDF per documento oppure un unico PDF unito, report JSON, numero di thread a scelta. |
| **`MantoFlashPdf-GUI.exe`** | La stessa conversione da una finestra: si trascinano i documenti, si sceglie dove salvarli, si converte. Italiano e inglese, tema chiaro e scuro. |
| **`mantoflashpdf.dll`** | Interfaccia C per chiamare il convertitore da altri linguaggi. |

### Da riga di comando

```bat
:: un documento
MantoFlashPdf-CLI.exe relazione.docx relazione.pdf

:: una cartella e le sue sottocartelle, i PDF in C:\pdf
MantoFlashPdf-CLI.exe C:\documenti --recursive --out-dir C:\pdf

:: tutti i .docx di una cartella in un unico PDF, con report JSON
MantoFlashPdf-CLI.exe C:\documenti\*.docx --merge unito.pdf --report report.json
```

Tutte le opzioni sono nel [manuale](docs/MANUAL.it.md#riga-di-comando).

### Dalla finestra

La finestra ha due layout, che si scambiano dalla barra del titolo. **Passo per passo** guida la conversione in tre schermate: documenti, conversione, riepilogo. **Schermata unica** mette elenco, opzioni e avanzamento nella stessa vista.

| Passo per passo | Schermata unica |
|:---:|:---:|
| ![Passo per passo: la zona dove trascinare i documenti](docs/img/gui-01-drop.png) | ![Schermata unica: elenco, opzioni di uscita e avanzamento nella stessa finestra](docs/img/gui-06-single.png) |

| Rivedere l'elenco | Convertire | Riepilogo |
|:---:|:---:|:---:|
| ![L'elenco dei documenti con il filtro e il pannello delle opzioni di uscita](docs/img/gui-02-review.png) | ![La conversione in corso: documenti convertiti, tempo trascorso, media per documento](docs/img/gui-04-converting.png) | ![Il riepilogo: totali, motivi di fallback, documenti più lenti](docs/img/gui-05-summary.png) |

Durante la conversione la finestra mostra il tempo reale di ogni documento. Alla fine il riepilogo elenca gli eventuali fallback e i documenti più lenti, ed esporta un report CSV.

## Cosa supporta

- Stili con la catena completa di ereditarietà (docDefaults, basedOn, temi), elenchi numerati e puntati.
- Interlinea, spaziature, rientri, tabulazioni con riempimento a puntini, bordi di paragrafo, evidenziazione, apici e pedici, sottolineature.
- Spezzatura delle righe Unicode con sillabazione, controllo di righe vedove e orfane, paragrafi da tenere insieme.
- Interruzioni di pagina e di sezione, sezioni a più colonne.
- Tabelle, anche annidate.
- Intestazioni e piè di pagina con i campi `PAGE` e `NUMPAGES` calcolati, note a piè di pagina e di chiusura.
- Immagini PNG e JPEG, in linea o ancorate senza testo intorno; caselle di testo VML.
- Formule (OMML): frazioni, apici e pedici, radici, delimitatori, matrici, sommatorie e integrali, limiti, accenti, funzioni.
- Font: se un font del documento non è installato, si usa il suo equivalente metrico (Calibri → Carlito, Cambria → Caladea, Arial → Liberation Sans, Times New Roman → Liberation Serif, Courier New → Liberation Mono).

## Cosa non supporta ancora

Quando il motore incontra qualcosa che non sa rendere lo segnala nel report del documento, invece di saltarlo in silenzio.

- Solo `.docx`: niente `.doc`, `.odt`, Excel o PowerPoint.
- Immagini ancorate con il testo che scorre intorno (`square`, `tight`).
- Grafici OLE e disegni Visio incorporati.
- Alcuni campi, come `DATE`, mostrano il valore salvato nel documento invece di ricalcolarlo.
- Campi modulo e commenti.

## Architettura

Una sola pipeline, divisa in tredici crate. Ogni stadio è una funzione pura del precedente.

```text
ooxml-pkg → docx-model → docx-styles → fonts → shaping → layout → pdf-out
                                     engine (orchestrazione e report dei fallback)
                                     batch · cli · gui · ffi
```

| Crate | Compito |
|---|---|
| `mantoflashpdf-units` | Unità tipizzate: `Twips`, `HalfPoints`, `Emu` |
| `ooxml-pkg` | Lettura del pacchetto OOXML: ZIP, content types, relazioni, limiti contro le zip bomb |
| `docx-model` | Parser WordprocessingML in streaming (quick-xml) e modello del documento |
| `docx-styles` | Cascata degli stili, numerazioni, temi |
| `fonts` | Ricerca dei font di sistema, sostituzioni, metriche |
| `shaping` | Shaping (rustybuzz), crenatura, spezzatura delle righe, sillabazione |
| `layout` | Impaginazione: pagine, tabelle, note, colonne |
| `pdf-out` | Scrittura del PDF: font CID, subsetting, unione |
| `engine` | Orchestrazione e report dei fallback |
| `batch` | Pianificazione ed esecuzione in parallelo (rayon) |
| `ffi` · `cli` · `gui` | DLL, riga di comando, finestra |

## Compilare dai sorgenti

Serve Rust 1.85 o successivo.

```sh
cargo build --release
```

Gli eseguibili finiscono in `target/release/`. La finestra (`gui`) si compila solo su Windows; CLI e DLL si compilano anche su Linux, dove gira la CI.

## Sviluppo

Ogni funzione nasce da un test che fallisce e si chiude con la modifica più piccola che lo fa passare. Una modifica che peggiora anche un solo documento del banco non entra.

```sh
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

Codice e commenti sono in inglese. Le regole ([`docs/regole/`](docs/regole/)) e le decisioni di progetto ([`docs/adr/`](docs/adr/)) sono in italiano, la lingua in cui sono state scritte e approvate. Il progetto si chiamava «MRP» fino a novembre 2026 e poi MantoConvertPdf: i documenti datati conservano il nome dell'epoca. Per contribuire, vedi [CONTRIBUTING.md](CONTRIBUTING.md).

## Roadmap

Le prossime novità riguardano l'elenco dei documenti nella finestra:

- **Ordine a trascinamento**: le righe si spostano col mouse. Con **Un unico PDF unito** l'ordine dell'elenco è l'ordine delle pagine nel PDF finale.
- **Ordinamento per colonna**: un clic sull'intestazione ordina per nome, cartella o dimensione, in senso crescente o decrescente.
- **Colonne ridimensionabili**: la larghezza di ogni colonna si regola trascinandone il bordo, con una larghezza minima perché nessuna sparisca.

## Licenza

**AGPL-3.0-only**: il testo completo è in [`LICENSE`](LICENSE) e ogni file sorgente porta l'intestazione SPDX. Chi incorpora MantoFlashPdf in un prodotto, o lo offre come servizio in rete, deve distribuire il proprio progetto con una licenza compatibile. L'autore, unico titolare dei diritti, può concedere licenze commerciali. Le dipendenze sono tutte con licenze permissive (MIT, Apache-2.0, BSD, Zlib, MPL, BSL-1.0).

---

Scritto da [Manto](https://github.com/heavymanto). Vedi anche [Manto.RustPad](https://github.com/heavymanto/Manto.RustPad).
