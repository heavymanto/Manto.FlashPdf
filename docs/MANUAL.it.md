# MantoConvertPdf — Manuale

**Italiano** · [English](MANUAL.md)

> Il repository, i crate e gli eseguibili si chiamano **MantoConvertPdf**; la finestra e la
> scheda About chiamano l'app **MantoFlashPdf** — il nome di prodotto (T14c). Stesso programma.
> Il titolo della finestra porta la versione del guscio, il «`Ready · engine x.y.z`» del piède
> porta quella del motore.

## Come leggere questo documento

| Campo | Significato |
|---|---|
| **Entry** | Come ci si arriva: clic, tasto, trascinamento. |
| **Command** | La riga di comando che fa la stessa cosa (la CLI ha la sua sezione). |
| **Expected response** | Cosa l'interfaccia deve mostrare o fare. È ciò che un tester verifica. |
| **Must not** | Cosa non deve mai accadere (perdita di dati, blocchi, un file sbagliato scritto). |
| **Limits and edge cases** | Permessi mancanti, file esistenti, lotti enormi, finestre strette. |
| **Auto tests** | I test automatici che già la coprono, oppure *nessuno*. |

L'interfaccia parla **italiano e inglese** (il menu lingua nella barra del titolo); le stringhe
in *corsivo* qui sotto sono quelle inglesi. Il motore è lo stesso che guida la CLI: stessa
velocità, stesso output, stessa segnalazione dei fallback.

---

## Il prodotto in una pagina

**Convertire file `.docx` in PDF, in locale, senza Word né LibreOffice installati.** Una
pipeline di funzioni pure parsa l'OOXML, impagina il testo e scrive il PDF: niente modello da
editor, nessun avvio per documento — l'archivio dei font e lo shaper si riusano tra i documenti.
Sul corpus di banco: ~20 ms per documento, comparabile pagina per pagina con LibreOffice, output
byte-deterministico (stesso input, PDF identico al byte).

| Accesso | Cosa ottieni |
|---|---|
| **`MantoConvertPdf-CLI.exe`** | Terminale: un file, cartelle, glob; merge, report JSON, job paralleli. |
| **`MantoConvertPdf-GUI.exe`** | Finestra: lo stesso motore con lista, opzioni live, avanzamento e riepilogo. |
| **`mantoconvert.dll`** | ABI C per l'embedding (fuori da questo manuale). |

**La finestra parla due layout**, a un clic di distanza nella barra del titolo:

| Layout | Cos'è |
|---|---|
| **Passo per passo** | La corsa guidata: *Documents → Convert → Summary*, una schermata per passo. |
| **Schermata unica** | La fitta: lista, pannello di output e corsa condividono una sola finestra. |

Tutto è **portabile**: niente installer, niente registro, niente `%APPDATA%`. Le scelte che fai
(lingua, tema, layout, modalità di output, destinazione) vivono in `settings.txt` **accanto
all'eseguibile** — cancelli il file e l'app torna ai default di fabbrica (inglese, tema di
sistema).

---

## La GUI, scheda per scheda

### Aggiungere documenti all'elenco

| | |
|---|---|
| **Entry** | Trascina i `.docx` (o una cartella) ovunque sulla finestra; oppure la porta *Add documents*; oppure *Add folder* + *Include subfolders* per l'albero. |
| **Expected response** | L'elenco si riempie: una riga per documento con *Document*, *Folder*, *Size*; il piède conta («Ready · engine x.y.z · N documenti»); *Next* si sveglia al primo documento. |
| **Must not** | Un non-`.docx`, un percorso illeggibile o duplicato non deve bloccare né sparire in silenzio: viene rifiutato con una finestra di messaggio. |
| **Limits** | La colonna *Folder* tronca i percorsi lunghi. Aggiungere una cartella senza il flag sottocartelle legge solo il suo primo livello. |
| **Auto tests** | `gui/tests/fonti.rs` (le fonti), `gui/tests/lista.rs` (l'elenco), census NRT schermate 01–02. |

![La zona di drop](img/gui-01-drop.png)

### Rivedere l'elenco

| | |
|---|---|
| **Entry** | *Filter by name…* (live), la ✕ di ogni riga (*Remove from list*), *Add more*, *Clear all*. |
| **Expected response** | Il filtro restringe le righe mentre scrivi; togliere una riga riconteggia il piède; *Clear all* **chiede sempre** (modale di conferma) prima di svuotare l'elenco. |
| **Must not** | Il filtro non tocca il lotto — nasconde solo le righe; *Clear all* non scatta mai senza conferma. |
| **Limits** | Il filtro parla glob (un pattern non valido viene rifiutato con un messaggio, non applicato). |
| **Auto tests** | `gui/tests/lista.rs`, `gui/tests/wizard.rs` (la 1b), census NRT schermate 02 e 09. |

![La revisione](img/gui-02-review.png)

### Scegliere l'output

| | |
|---|---|
| **Entry** | Il pannello **Output**: *Mode* → *One PDF per document* / *One merged PDF*; *Destination* → *Choose…*; *Existing files* → *Overwrite existing PDFs* / *Clear destination folder first*. |
| **Expected response** | La destinazione scelta è mostrata per intero; *Clear destination folder first* avverte che **sposta nel Cestino i PDF esistenti** di quella cartella (con la sua modale di conferma). |
| **Must not** | La pulizia non tocca mai niente all'infuori dei PDF nella destinazione scelta, e mai senza conferma. |
| **Limits** | Una destinazione non creabile viene rifiutata con un messaggio. |
| **Auto tests** | `gui/tests/merge.rs`, `gui/tests/cestino.rs` (il percorso Cestino), census NRT schermata 03. |

### Far partire la conversione (Passo per passo)

| | |
|---|---|
| **Entry** | *Convert N documents* (la porta del piède della 1b). |
| **Command** | `MantoConvertPdf-CLI.exe <cartella> --recursive --jobs N` fa lo stesso lotto senza finestra. |
| **Expected response** | La schermata di conversione: le tile contano (*Converted n/N*, *Elapsed*, *Avg per document*, *With fallback*), *Just converted* mostra le ultime righe con i tempi, il piède offre *Cancel*. |
| **Must not** | La finestra non si blocca mai: la corsa vive su thread di lavoro, l'interfaccia continua a dipingersi. *Cancel* ferma il lotto pulito — ciò che è già convertito resta sul disco. |
| **Limits** | L'etichetta «Converting with N threads…» riporta la dimensione del pool (tutti i core logici in mancanza di scelta). |
| **Auto tests** | `gui/tests/azioni.rs`, `gui/tests/wizard.rs`, census NRT schermata 04. |

![La conversione](img/gui-04-converting.png)

### Leggere il riepilogo

| | |
|---|---|
| **Entry** | La schermata di riepilogo, alla fine di ogni corsa. |
| **Expected response** | «Conversion complete · N PDFs in X.XX s»; *Open output folder*; la scheda **Fallback reasons** (quali funzioni sono andate in fallback, quante volte) e la scheda **Slowest documents**; il piède: *Back to list*, *Export report* (CSV), *Convert again*, *New batch*. |
| **Must not** | Un fallback non è mai silenzioso: se il motore ha sostituito un font o saltato una funzione, qui è contato. Un documento fallito rende la corsa *Failed*, mai un successo finto. |
| **Limits** | Il report CSV porta una riga per documento (tempi, pagine, fallback). |
| **Auto tests** | `gui/tests/wizard.rs`, `gui/tests/parity.rs`, census NRT schermata 05. |

![Il riepilogo](img/gui-05-summary.png)

### La schermata unica

| | |
|---|---|
| **Entry** | Il selettore di layout nella barra del titolo → *Single screen*. |
| **Expected response** | Elenco, filtro, pannello di output e corsa condividono una finestra; le tile stanno in alto (*Documents*, *Converted*, *Elapsed*, *Avg per document*); il piède tiene il totale dal vivo («Converting… · n%» poi «Completed · N PDFs in X.XX s»). |
| **Must not** | Cambiare layout a corsa in corso non perde il lotto né i risultati; un toast lo dice la prima volta. |
| **Limits** | A larghezze strette le colonne troncano (i nomi interi stanno nei tooltip/riepilogo). |
| **Auto tests** | `gui/tests/singola.rs`, census NRT schermate 06 e 11. |

![La schermata unica](img/gui-06-single.png)

### Le modali

| | |
|---|---|
| **Entry** | Le conferme (*Clear all*, *Clear destination folder first*, *Remove from list*), l'avanzamento verso il Cestino e la **finestra di messaggio** (errori, esiti del merge). |
| **Expected response** | Ogni modale è la stessa finestra classica: velo, testata con icona e nome dell'app, corpo, piède con le porte (*OK* / *Cancel*). `Esc` e `Invio` la chiudono. L'avanzamento verso il Cestino porta lo spinner. |
| **Must not** | Un'azione distruttiva non scatta mai senza la sua modale di conferma. |
| **Auto tests** | `gui/tests/cestino.rs`, `gui/tests/finestra.rs`, census NRT schermate 03, 09, 10. |

### La barra del titolo

| | |
|---|---|
| **Entry** | Il chrome dell'app (la finestra non ha le decorazioni di sistema). |
| **Expected response** | A sinistra: logo e nome dell'app. Al centro: il **selettore di layout** (*Step by step* / *Single screen*). A destra: il **menu lingua** (EN/IT), il **interruttore tema** (chiaro/scuro), **About** e i controlli finestra (riduci, ingrandisci, chiudi). *About* apre un popover: versione, licenza (AGPL-3.0), *Source code*, *Third-party licenses*. |
| **Must not** | La barra non nasconde mai l'indicatore dei passi nei layout guidati. |
| **Auto tests** | `gui/tests/barra.rs`, `gui/tests/lang.rs`, `gui/tests/tema.rs`, census NRT schermata 08. |

### Impostazioni e portabilità

| | |
|---|---|
| **Entry** | `settings.txt` accanto all'eseguibile — modificabile a mano, o da cancellare per i default di fabbrica. |
| **Expected response** | Una `chiave=valore` per riga: `lang` (`en`/`it`), `theme` (`light`/`dark`), `tint`, `layout` (`step`/`single`), `output` (`per-document`/`merged`), `destination`, `overwrite` (`on`/`off`), `clear` (`on`/`off`), `toast`. |
| **Must not** | Una riga rotta o sconosciuta non rompe mai l'avvio: il lettore tollerante la ignora e tiene il default di quella chiave. |
| **Auto tests** | `gui/tests/settings.rs`. |

---

## La riga di comando

```
MantoConvertPdf-CLI.exe [OPTIONS] <input> [output]
```

`<input>` è un file `.docx`, una directory o un pattern glob. Con un solo file, l'`[output]`
opzionale è il PDF da scrivere; directory e glob scrivono un PDF per documento (nella cartella
di origine, o in `--out-dir`).

| Opzione | Significato |
|---|---|
| `--out-dir <DIR>` | Scrive un PDF per input in questa directory |
| `--merge <PDF>` | Fonde ogni input in un unico PDF, nell'ordine di piano |
| `--report <JSON>` | Scrive qui il report JSON |
| `--pattern <GLOB>` | Filtra gli input directory per nome file |
| `--recursive` | Attraversa anche le sottodirectory (solo input directory) |
| `--dry-run` | Solo piano: non converte, non scrive |
| `--overwrite` | Sostituisce gli output esistenti |
| `--skip` | Lascia stare gli output esistenti |
| `--jobs <N>` | Numero di lavoratori del pool (default: tutti i core logici) |

**Codici di uscita:** `0` tutto convertito · `1` fallimenti di conversione · `2` errore d'uso.

```bash
# un documento
MantoConvertPdf-CLI.exe input.docx output.pdf

# un albero di cartelle, un PDF per documento, in parallelo
MantoConvertPdf-CLI.exe C:\docs --recursive --jobs 8

# un glob, tutto fuso in un PDF unico, con report JSON
MantoConvertPdf-CLI.exe C:\docs\*.docx --merge unito.pdf --report report.json

# cosa girerebbe, senza girarlo
MantoConvertPdf-CLI.exe C:\docs --recursive --dry-run
```

**Auto tests:** `cli/tests/cli_surface.rs` (uso, codici di uscita), `cli/tests/jobs.rs` (il
pool), `cli/tests/composition.rs`.

---

## Sotto il cofano

- **Niente Word, niente LibreOffice** — il motore è un renderer a senso unico: OOXML in entrata,
  PDF in uscita. La cascata dei font scende dai font del documento ai font di sistema fino a un
  set OFL distribuito col prodotto (Carlito/Caladea/Liberation).
- **Fallback onesti** — ogni funzione non supportata che il motore incontra viene segnalata
  (per documento, nella scheda del riepilogo e nei report), mai degradata in silenzio. Il
  perimetro attuale sta nel README, sezione *Cosa è supportato*.
- **Deterministico** — stesso input, PDF identico al byte: niente timestamp, niente date
  nascoste. Conteggio `unsafe` nel prodotto: zero.
- **La GUI è un guscio sulla stessa sessione che guida la CLI** — le scelte dei pannelli sono le
  bandiere della CLI travestite (`--merge`, `--overwrite`, la destinazione).

---

## Foglio di collaudo UX

Un giro sulle schede, a mano, su una build di release:

| # | Passo | Atteso |
|---|---|---|
| 1 | Avvia la GUI | La zona di drop, «Ready · engine x.y.z», *Next* disabilitato |
| 2 | Trascina una cartella di `.docx` | Righe con Document/Folder/Size; conteggio nel piède |
| 3 | Trascina un `.txt` | Rifiutato con la finestra di messaggio, elenco intatto |
| 4 | Scrivi nel filtro | Le righe si restringono live; il piède conta il lotto intero |
| 5 | *Clear all* | Compare la modale di conferma (ogni volta) |
| 6 | *Clear destination folder first* + Converti | La modale Cestino con spinner; vanno solo i PDF |
| 7 | Converti | Le tile contano; *Cancel* ferma pulito |
| 8 | Riepilogo | Fallback reasons / Slowest documents; *Export report* scrive il CSV |
| 9 | Barra del titolo → *Single screen* | Il layout cambia, il lotto è intatto, toast la prima volta |
| 10 | Lingua → IT, tema → chiaro | Tutte le etichette cambiano; il layout tiene (niente sforamenti) |
| 11 | `settings.txt` con riga rotta | L'app parte lo stesso col default di quella chiave |
| 12 | CLI: `--dry-run` su una cartella | Il piano si stampa, niente scritto, uscita 0 |
