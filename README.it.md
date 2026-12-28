<table>
  <tr>
    <td valign="middle">
      <h1>MantoFlashPdf</h1>
      <h3>Da Word a PDF in 20 millisecondi a documento</h3>
      <p>
        <img src="docs/img/badges/115x-it.svg" alt="115 volte più veloce di LibreOffice" />
        <img src="docs/img/badges/20ms-it.svg" alt="20 millisecondi per documento" />
        <img src="docs/img/badges/bench-it.svg" alt="misurato su centinaia di documenti reali" />
        <img src="docs/img/badges/unsafe.svg" alt="zero unsafe" />
        <a href="LICENSE"><img src="docs/img/badges/licenza.svg" alt="AGPL-3.0" /></a>
      </p>
      <p>
        <a href="#download">Download</a> ·
        <a href="docs/MANUAL.it.md">Manuale</a> ·
        <a href="#compilare-dai-sorgenti">Compilare dai sorgenti</a> ·
        <a href="#altri-progetti">Altri progetti</a> ·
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

MantoFlashPdf è un convertitore DOCX → PDF scritto in Rust da zero, nato come tool batch: un file, una cartella, un intero albero di documenti, convertiti senza assistenza. Non richiede Word né LibreOffice e non si installa: è un eseguibile da copiare e lanciare. La GUI e la riga di comando sono due facce dello stesso motore - e la riga di comando è fatta per vivere dentro i workflow: output deterministico, report JSON, codici d'uscita che dicono la verità.

| Da riga di comando | Dalla GUI |
|:---:|:---:|
| [![La CLI converte una cartella: una riga per documento, con il tempo in millisecondi](docs/img/cli-demo.gif)](#da-riga-di-comando) | [![La GUI: si trascinano i documenti, un clic, tutti convertiti](docs/img/gui-demo.gif)](#dalla-gui) |

## Perché esiste

Dovevo convertire a PDF migliaia di documenti Word, e le soluzioni che c'erano non mi andavano bene.

- **LibreOffice** fa PDF di grande qualità, ma è lento: circa tre secondi per ogni documento. Mille documenti, quasi un'ora di attesa.
- **I convertitori di qualità** nascono come SDK per lo sviluppo, non come strumenti da mettere in mano a chi usa i documenti. Uno che fosse veloce, fedele e semplicemente da avviare, non c'era - o non con la qualità che mi aspettavo.

Così ho scritto MantoFlashPdf, che prende il meglio delle due cose: **veloce** (circa 20 millisecondi per documento, 115 volte più veloce di LibreOffice) e **fedele** (i documenti del banco confrontati pagina per pagina con l'output di LibreOffice, formule comprese).

Il segreto è l'architettura. MantoFlashPdf non è un editor: legge il documento, impagina il testo e scrive il PDF, nient'altro. I font restano caricati da un documento all'altro e i file di una cartella vengono convertiti in parallelo.

## Misure

| | Velocità | Resa |
|---|---|---|
| LibreOffice 26.2, modalità batch | 1× | è il riferimento |
| **MantoFlashPdf** | **115×**, cioè 0,020 s a documento | i documenti del banco comparabili al riferimento, formule comprese |

Il banco: centinaia di documenti reali suddivisi per categoria - testo e stili; liste, tabelle e immagini; intestazioni e piè di pagina, note, campi e moduli; documenti aziendali, tecnici e tesi; layout complessi ed editoriali; scientifici con formule; fino agli stress test - con LibreOffice 26.2.6.3 come riferimento, la stessa macchina per entrambi. Ogni documento viene convertito dai due programmi, le pagine vengono rasterizzate a 100 dpi e confrontate una per una con l'indice SSIM. I tempi e i confronti escono da script (in [`tools/bench/`](tools/bench/)), non da prove a occhio. I documenti del banco non sono pubblici per motivi di riservatezza.

Altre due proprietà verificate a ogni modifica:

- **output deterministico**: lo stesso DOCX produce lo stesso PDF, byte per byte. Dentro il file non finiscono date né timestamp;
- **nessun blocco `unsafe`** nel codice del prodotto.

Il comportamento di Word è stato ricostruito misurando, senza leggere il codice di LibreOffice: documento in ingresso, PDF in uscita, misure. Ogni regola che il motore applica (interlinea, spezzatura delle righe, tabelle, sostituzione dei font, formule) è scritta in [`docs/regole/`](docs/regole/) con le misure da cui deriva.

## Download

Ogni piattaforma ha la GUI e la riga di comando: Windows x64 nello ZIP, Linux x64 e macOS nei tar.gz (macOS per ora resta alla v0.9.25). Niente da installare: si estrae e si lancia.

L'etichetta onesta: sviluppato su Windows, collaudato su Linux dentro una macchina virtuale, su macOS solo compilato - mai eseguito su hardware vero.

Su Linux l'archivio porta `install.sh` (facoltativo): copia gli eseguibili e il pacchetto dei font in `~/.local/bin` e avverte se il sistema è troppo vecchio. La CLI non chiede nulla oltre alla libreria C (glibc 2.35 o più recente); la GUI vuole una sessione desktop, X11 o Wayland - i dialoghi dei file parlano xdg-desktop-portal, che ogni desktop diffuso porta con sé.

<div align="center">
<details>
<summary><h3>💚 ⬇️ DOWNLOAD ⬇️ 💚</h3></summary>
<br/>
<p align="center">
  <a href="https://github.com/heavymanto/Manto.FlashPdf"><img src="docs/img/star.png" alt="Stella" width="120" /></a>
  <br/><br/>
  <b>Noi ti doniamo il software. Tu donaci una stella.</b> ⭐<br/>
  <i>Le stelle fanno sognare — e per un progetto giovane sono la prova<br/>
  che serve. Sono il carburante di ciò che verrà.</i>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf"><img src="https://img.shields.io/badge/%E2%AD%90-LASCIA%20UNA%20STELLA-e3b341?style=for-the-badge" alt="Lascia una stella" /></a>
  <br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/stargazers"><img src="https://img.shields.io/github/stars/heavymanto/Manto.FlashPdf?style=flat-square&label=stelle" alt="stelle" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases"><img src="https://img.shields.io/github/downloads/heavymanto/Manto.FlashPdf/total?style=flat-square&label=download" alt="download" /></a>
  <br/><br/>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/download/v0.9.28/MantoFlashPdf-0.9.28-win-x64.zip"><img src="https://img.shields.io/badge/%E2%AC%87-Windows%20x64-2ea44f?style=for-the-badge" alt="Windows x64" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/download/v0.9.28/MantoFlashPdf-0.9.28-linux-x64.tar.gz"><img src="https://img.shields.io/badge/%E2%AC%87-Linux%20x64-2ea44f?style=for-the-badge" alt="Linux x64" /></a>
  <a href="https://github.com/heavymanto/Manto.FlashPdf/releases/download/v0.9.25/MantoFlashPdf-0.9.25-macos-aarch64.tar.gz"><img src="https://img.shields.io/badge/%E2%AC%87-macOS-2ea44f?style=for-the-badge" alt="macOS" /></a>
</p>
</details>
</div>

Su Windows puoi prendere anche i singoli eseguibili: [MantoFlashPdf-CLI.exe](https://github.com/heavymanto/Manto.FlashPdf/releases/latest/download/MantoFlashPdf-CLI.exe) · [MantoFlashPdf-GUI.exe](https://github.com/heavymanto/Manto.FlashPdf/releases/latest/download/MantoFlashPdf-GUI.exe). Note di versione e build precedenti sono in [Releases](https://github.com/heavymanto/Manto.FlashPdf/releases).

## Due modi di usarlo

| | Cosa fa |
|---|---|
| **`MantoFlashPdf-CLI.exe`** | Converte un file, una cartella (anche con le sottocartelle) o un glob. Un PDF per documento oppure un unico PDF unito, report JSON, numero di thread a scelta. |
| **`MantoFlashPdf-GUI.exe`** | La stessa conversione dalla GUI: si trascinano i documenti, si sceglie dove salvarli, si converte. Italiano e inglese, tema chiaro e scuro. |

Le due facce guidano lo stesso motore batch. Punti la CLI su una cartella da uno script, un'attività pianificata o una pipeline: lo stesso DOCX dà sempre lo stesso PDF, byte per byte; il report JSON racconta cos'è successo, il codice d'uscita dice com'è finita - sicuro da automatizzare, sicuro da concatenare.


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

### Dalla GUI

La GUI ha due layout, che si scambiano dalla barra del titolo. **Passo per passo** guida la conversione in tre schermate: documenti, conversione, riepilogo. **Schermata unica** mette elenco, opzioni e avanzamento nella stessa vista.

| Passo per passo | Schermata unica |
|:---:|:---:|
| ![Passo per passo: la zona dove trascinare i documenti](docs/img/gui-01-drop.png) | ![Schermata unica: elenco, opzioni di uscita e avanzamento nella stessa vista](docs/img/gui-06-single.png) |

| Rivedere l'elenco | Convertire | Riepilogo |
|:---:|:---:|:---:|
| ![L'elenco dei documenti con il filtro e il pannello delle opzioni di uscita](docs/img/gui-02-review.png) | ![La conversione in corso: documenti convertiti, tempo trascorso, media per documento](docs/img/gui-04-converting.png) | ![Il riepilogo: totali, motivi di fallback, documenti più lenti](docs/img/gui-05-summary.png) |

Durante la conversione la GUI mostra il tempo reale di ogni documento. Alla fine il riepilogo elenca gli eventuali fallback e i documenti più lenti, ed esporta un report CSV.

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
| `ffi` · `cli` · `gui` | L'ABI C prevista, la riga di comando, la GUI |

## Compilare dai sorgenti

Serve Rust 1.85 o successivo.

```sh
cargo build --release
```

Gli eseguibili finiscono in `target/release/`. La GUI (`gui`) si compila su Windows, Linux e macOS; su Linux servono le librerie di sviluppo gtk3 (`libgtk-3-dev`), le stesse che installa la CI.

## Sviluppo

Ogni funzione nasce da un test che fallisce e si chiude con la modifica più piccola che lo fa passare. Una modifica che peggiora anche un solo documento del banco non entra.

```sh
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

Codice e commenti sono in inglese; le regole ([`docs/regole/`](docs/regole/)) e le decisioni di progetto ([`docs/adr/`](docs/adr/)) sono in italiano, la lingua in cui sono state scritte e approvate - le traduzioni inglesi vivono in [`docs/rules/`](docs/rules/) e [`docs/decisions/`](docs/decisions/). Il progetto si chiamava «MRP» fino a novembre 2026 e poi MantoConvertPdf: i documenti datati conservano il nome dell'epoca. Per contribuire, vedi [CONTRIBUTING.it.md](CONTRIBUTING.it.md).

## Roadmap

Le cose fatte stanno nel changelog ([CHANGELOG.md](CHANGELOG.md), in inglese) - l'elenco documenti della v0.9.17, la safety release v0.9.23, la GUI ovunque della v0.9.24, la release della fedeltà v0.9.26, la release dell'impaginazione v0.9.27, la release dei dettagli v0.9.28. Cosa non è ancora fatto:

- **Il motore di conversione, sempre**: il lavoro costante - più documenti giusti, meno spigoli.
- **Altre funzionalità**: quelle che chiederanno gli utenti, quando le chiederanno.
- **Un Mac vero**: la GUI è stata compilata fino alla v0.9.25 e il pacchetto macOS è fermo lì; nessun occhio umano l'ha mai vista su hardware vero - il giorno in cui un Mac capita sul banco, viene collaudata per davvero.

## Altri progetti

- [Manto.RustPad](https://mantox.it/showcase/rustpad) — un visualizzatore di log per file che non entrano nella RAM, scritto in Rust · [codice](https://github.com/heavymanto/Manto.RustPad)
- [MantoFreeDisk](https://mantox.it/showcase/freedisk) — «Dove è finito lo spazio su disco?»: l'analizzatore di spazio disco in Rust · [codice](https://github.com/heavymanto/Manto.FreeDisk)
- [MantoX](https://mantox.it) — il blog, e la persona dietro tutto questo

## Licenza

**AGPL-3.0-only**: il testo completo è in [`LICENSE`](LICENSE) e ogni file sorgente porta l'intestazione SPDX. Chi incorpora MantoFlashPdf in un prodotto, o lo offre come servizio in rete, deve distribuire il proprio progetto con una licenza compatibile. L'autore, unico titolare dei diritti, può concedere licenze commerciali. Le dipendenze sono tutte con licenze permissive (MIT, Apache-2.0, BSD, Zlib, MPL, BSL-1.0).

---

Scritto da [Manto](https://github.com/heavymanto).
