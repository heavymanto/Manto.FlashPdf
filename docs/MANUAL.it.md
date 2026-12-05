# MantoFlashPdf: manuale d'uso

**Italiano** · [English](MANUAL.md)

MantoFlashPdf converte documenti Word (`.docx`) in PDF. Funziona senza Word e senza LibreOffice e non va installato. Questo manuale spiega come usarlo dalla finestra e dalla riga di comando.

- [Prima di iniziare](#prima-di-iniziare)
- [La finestra](#la-finestra)
- [Riga di comando](#riga-di-comando)
- [Font](#font)
- [Fallback e limiti](#fallback-e-limiti)
- [Problemi comuni](#problemi-comuni)

---

## Prima di iniziare

**Requisiti.** Windows x64. Non servono altri programmi.

**Installazione.** Non c'è: si copiano gli eseguibili in una cartella qualsiasi e si lanciano.

| File | A cosa serve |
|---|---|
| `MantoFlashPdf-GUI.exe` | La finestra |
| `MantoFlashPdf-CLI.exe` | La riga di comando |
| `mantoflashpdf.dll` | La libreria per chi integra il convertitore in un proprio programma — **non ancora distribuita**: l'interfaccia C è in roadmap |
| `fonts\` (facoltativa) | Font aggiuntivi da usare se mancano nel sistema, vedi [Font](#font) |

**Impostazioni.** La finestra salva lingua, tema, layout e opzioni di uscita in `settings.txt`, accanto all'eseguibile. Non scrive nel registro né in `%APPDATA%`. Per tornare alle impostazioni iniziali basta cancellare il file.

---

## La finestra

La finestra è in italiano e in inglese. La lingua, il tema chiaro o scuro e il layout si cambiano dalla barra del titolo.

I layout sono due:

- **Passo per passo**: tre schermate in sequenza, *Documenti → Converti → Riepilogo*. È il modo più semplice per iniziare.
- **Schermata unica**: elenco, opzioni e avanzamento nella stessa vista. È più comodo quando si convertono spesso lotti diversi.

Si può passare da un layout all'altro in qualsiasi momento, anche durante una conversione: l'elenco e i risultati restano.

### 1. Aggiungere i documenti

![La zona dove trascinare i documenti](img/gui-01-drop.png)

Ci sono tre modi:

- trascinare file `.docx` o cartelle sulla finestra;
- premere **Aggiungi documenti** e scegliere i file;
- premere **Aggiungi cartella**. Con **Anche nelle sottocartelle** attivo vengono presi anche i documenti nelle sottocartelle, altrimenti solo quelli del primo livello.

I file che non sono `.docx`, quelli illeggibili e quelli già presenti nell'elenco vengono scartati con un messaggio.

### 2. Rivedere l'elenco

![L'elenco dei documenti con il pannello di uscita](img/gui-02-review.png)

L'elenco mostra nome, cartella e dimensione di ogni documento.

- **Filtra per nome…** nasconde le righe che non corrispondono. Il filtro accetta anche i caratteri jolly (`*`, `?`). Le righe nascoste restano nel lotto e vengono convertite.
- La **✕** a fine riga toglie un documento dall'elenco.
- **Aggiungi altri** apre di nuovo la scelta dei file.
- **Svuota elenco** toglie tutto, dopo una conferma.

### 3. Scegliere dove salvare

Il pannello **Uscita** ha tre gruppi di opzioni.

**Modalità**

- **Un PDF per documento**: ogni documento diventa un PDF con lo stesso nome.
- **Un unico PDF unito**: tutti i documenti finiscono in un solo PDF, nell'ordine dell'elenco.

**Destinazione.** La cartella in cui salvare, scelta con **Scegli…**.

**File esistenti**

- **Sovrascrivi i PDF esistenti**: un PDF con lo stesso nome viene sostituito. Se l'opzione è spenta, quel documento viene saltato e segnalato.
- **Svuota prima la cartella di destinazione**: prima di convertire sposta nel Cestino i PDF già presenti nella destinazione. Chiede sempre conferma, e non tocca sottocartelle né file di altro tipo.

### 4. Convertire

![La conversione in corso](img/gui-04-converting.png)

Il pulsante **Converti N documenti** avvia la conversione. Durante la corsa la finestra mostra:

- documenti convertiti sul totale, tempo trascorso e media per documento;
- quanti documenti hanno avuto un fallback (vedi [Fallback e limiti](#fallback-e-limiti));
- gli ultimi documenti convertiti, con il tempo di ciascuno.

La conversione usa tutti i core del computer. **Annulla** la ferma: i PDF già scritti restano sul disco.

### 5. Leggere il riepilogo

![Il riepilogo](img/gui-05-summary.png)

Alla fine compaiono il numero di PDF creati e il tempo totale. Da qui si può:

- **Apri cartella di output**: aprire la cartella con i PDF;
- consultare **Motivi di fallback**, cioè gli elementi che il motore non ha saputo rendere e in quanti documenti li ha trovati;
- consultare **Documenti più lenti**;
- **Esporta report**: salvare un report CSV con una riga per documento (tempo, pagine, fallback);
- **Torna all'elenco**, **Riconverti** lo stesso lotto oppure iniziarne uno nuovo con **Nuovo lotto**.

Se un documento non si converte, la corsa risulta con errori e il documento è indicato nel riepilogo.

### Schermata unica

![La schermata unica](img/gui-06-single.png)

Contiene le stesse funzioni in una sola vista: elenco e filtro a sinistra, pannello **Uscita** a destra, contatori in alto. Il piè di pagina mostra l'avanzamento e, alla fine, il totale.

### Finestre di conferma

Le operazioni che tolgono documenti o spostano file nel Cestino chiedono sempre conferma; **Esc** annulla. I messaggi informativi si chiudono con **Invio** o **Esc**.

### Il file `settings.txt`

Si può anche modificare a mano. Una riga per impostazione, nella forma `chiave=valore`; le righe che iniziano con `#` sono commenti.

| Chiave | Valori |
|---|---|
| `lang` | `it`, `en` |
| `theme` | `light`, `dark` (senza la riga si segue il tema di Windows) |
| `layout` | `step`, `single` |
| `output` | `per-document`, `merged` |
| `destination` | percorso della cartella |
| `overwrite` | `on`, `off` |
| `clear` | `on`, `off` |

Una riga sbagliata non blocca l'avvio: viene ignorata e per quella chiave vale il valore iniziale.

---

## Riga di comando

```
MantoFlashPdf-CLI.exe [OPZIONI] <ingresso> [uscita]
```

`<ingresso>` può essere:

- un file `.docx`;
- una cartella: si convertono i `.docx` che contiene;
- un glob, ad esempio `C:\documenti\*.docx`.

**Dove finiscono i PDF.** Ogni PDF prende il nome del documento (`relazione.docx` → `relazione.pdf`) e va nella cartella di ingresso, o in quella indicata con `--out-dir`. Con `--recursive` anche i PDF dei documenti nelle sottocartelle finiscono tutti nella stessa cartella: due documenti con lo stesso nome in sottocartelle diverse producono lo stesso PDF.

**Percorsi relativi.** I percorsi relativi passati a `--out-dir`, `--merge` e `--report` partono dalla cartella di ingresso, non dalla cartella corrente. `--merge unito.pdf` su `C:\documenti` scrive `C:\documenti\unito.pdf`.

**Forma breve.** `MantoFlashPdf-CLI.exe relazione.docx relazione.pdf` converte un solo documento nel PDF indicato. In questa forma non si possono aggiungere opzioni.

| Opzione | Effetto |
|---|---|
| `--out-dir <CARTELLA>` | Scrive i PDF in questa cartella |
| `--merge <PDF>` | Unisce tutti i documenti in un solo PDF |
| `--report <JSON>` | Scrive un report JSON con l'esito di ogni documento |
| `--pattern <GLOB>` | Con una cartella, converte solo i file il cui nome corrisponde |
| `--recursive` | Con una cartella, scende anche nelle sottocartelle |
| `--overwrite` | Sostituisce i PDF già esistenti |
| `--skip` | Salta i documenti il cui PDF esiste già |
| `--jobs <N>` | Numero di thread (predefinito: tutti i core) |
| `--dry-run` | Mostra cosa verrebbe convertito, senza scrivere nulla |

Senza `--overwrite` né `--skip`, un PDF già esistente è un errore per quel documento.

**Codici di uscita**

| Codice | Significato |
|---|---|
| `0` | Tutti i documenti convertiti |
| `1` | Almeno un documento non convertito |
| `2` | Comando scritto male (opzione sconosciuta, argomenti mancanti) |

**Esempi**

```bat
:: un documento, PDF con nome scelto
MantoFlashPdf-CLI.exe relazione.docx relazione.pdf

:: un albero di cartelle, tutti i PDF in C:\pdf, 8 thread
MantoFlashPdf-CLI.exe C:\documenti --recursive --out-dir C:\pdf --jobs 8

:: solo i file che iniziano con "fattura", sovrascrivendo
MantoFlashPdf-CLI.exe C:\documenti --pattern "fattura*.docx" --overwrite

:: tutto in un PDF unico, con report (entrambi scritti in C:\documenti)
MantoFlashPdf-CLI.exe C:\documenti\*.docx --merge unito.pdf --report report.json

:: controllare cosa verrebbe convertito
MantoFlashPdf-CLI.exe C:\documenti --recursive --dry-run
```

---

## Font

Per ogni testo MantoFlashPdf cerca il font in quest'ordine:

1. il font indicato nel documento, se è installato;
2. il suo equivalente metrico, se è installato. Ha le stesse larghezze, quindi le righe vanno a capo negli stessi punti:

   | Nel documento | Equivalente |
   |---|---|
   | Calibri | Carlito |
   | Cambria | Caladea |
   | Arial | Liberation Sans |
   | Times New Roman | Liberation Serif |
   | Courier New | Liberation Mono |

3. i font nella cartella `fonts\` accanto all'eseguibile (la distribuzione include OpenSymbol, usato per simboli e formule).

Se un PDF ha un aspetto diverso dall'originale, la causa più frequente è un font mancante. Installare il font del documento, o il suo equivalente, di solito risolve. Ogni sostituzione compare nel report.

---

## Fallback e limiti

Quando il motore incontra un elemento che non sa rendere, converte comunque il documento e registra l'elemento nel report. Nella finestra questi casi sono contati come **fallback** e descritti in **Motivi di fallback**; da riga di comando sono nel report JSON.

Oggi non sono supportati:

- formati diversi da `.docx` (`.doc`, `.odt`, Excel, PowerPoint);
- immagini ancorate con il testo che scorre intorno (`square`, `tight`);
- grafici OLE e disegni Visio incorporati;
- campi modulo e commenti.

Alcuni campi, come `DATE`, mostrano il valore salvato nel documento invece di ricalcolarlo.

---

## Problemi comuni

**Un documento risulta «Saltato» o in errore perché il PDF esiste già.**
Nella finestra attivare **Sovrascrivi i PDF esistenti**. Da riga di comando usare `--overwrite`, oppure `--skip` per lasciare i PDF esistenti come sono.

**Il testo va a capo in punti diversi rispetto a Word.**
Quasi sempre manca un font. Vedi [Font](#font).

**Un file viene rifiutato quando lo aggiungo.**
L'elenco accetta solo file con estensione `.docx`. I `.doc` vanno prima salvati come `.docx` da Word. Un `.docx` danneggiato viene invece accettato e risulta in errore nel riepilogo.

**La finestra si è aperta in inglese.**
Cambiare lingua dalla barra del titolo: la scelta resta salvata in `settings.txt`.
