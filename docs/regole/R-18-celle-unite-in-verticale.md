# R-18 — Celle unite in verticale (`w:vMerge`): regione e altezza delle righe

> **Stato: ratificata** (24 dic 2026, ordine di merge del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici e del
> corpus → LibreOffice 26.8.3.1 → PDF → `pdftotext -bbox`; nessun sorgente LibreOffice letto né
> tradotto). Serve per: `engine` (`compose.rs`: `continues_at`, `grow_regions`) ·
> Test: `engine/tests/c3c_vmerge_valign.rs`.

## 1. L-VMERGE-COLUMN — la regione si segue per colonna

La cella che continua la regione è quella che **inizia alla stessa colonna della griglia** nella
riga sotto, non quella con lo stesso indice: con un `w:gridSpan` i due indici differiscono.

Evidenza: L3-064 (righe da 3 e 4 celle). Il confronto per indice non vedeva la regione e metteva
tutto il contenuto unito a carico della prima riga: 126,7 pt di troppo e una pagina in più.
Corretto anche L4-106 (SSIM 0,883 → 0,942) e L6-237 (0,954 → 0,979).

## 2. L-VMERGE-FLOOR — cresce l'ultima riga

Il contenuto della cella unita non allunga mai la prima riga. Se è più alto delle righe che copre,
si allunga **l'ultima** della regione, quanto basta a contenerlo.

- Spazio disponibile: somma delle righe della regione, compresi bordi e margini **intermedi**,
  esclusi bordo e margine superiori della prima e margine inferiore dell'ultima.
- Un `trHeight` «almeno» sull'ultima riga vale solo se supera l'altezza così ottenuta; è la
  «soglia 2423» misurata in passato su L3-064.
- Una riga `exact` resta come dichiarata (scelta nostra, non misurata).

Evidenza: 40 sonde con interlinea esatta (bordi 0/0,5/3 pt, margini 0/3 pt, altezza dichiarata da
400 a 1400 twip) coincidenti entro 2 twip. Sul corpus L3-064 passa da 8,6 a 0,1 pt di scarto e
L5-172 entra in classe B.

**Residuo noto**: con le metriche naturali dei font l'arrotondamento può aggiungere 2-3 twip
(L4-077, L4-087: 0,2 pt sotto l'intestazione della tabella, SSIM −0,01/−0,02).

## 2-bis. L-VMERGE-PAGES — il testo unito passa di pagina con le righe

Il testo della cella unita è un flusso a sé, che scorre accanto alle righe della regione:

- non trattiene mai la prima riga: le righe seguenti si dispongono accanto, nella stessa pagina;
- si ferma dove si fermano le righe della pagina (anche quando la riga seguente scende intera,
  per esempio con `w:cantSplit`) e riprende in cima alla parte di regione della pagina dopo;
- se è più lungo, l'**ultima** riga della regione si allunga e si divide con lui, anche con
  `w:cantSplit`; ogni parte si chiude sotto l'ultima riga di testo;
- una riga «almeno» che sfora la pagina mentre il testo unito prosegue si divide, non scende intera.

Evidenza: `sonda250.py`, 16 casi su 17 uguali a LibreOffice 26.2.7.3. Sul corpus L5-173 da C ad A,
L4-150 da B ad A, L5-214 da 28 a 27 pagine come il riferimento.

**Residui**: con `w:cantSplit` e la prima riga più alta della pagina LibreOffice divide anche
l'ultima riga (caso `j`); celle unite che contengono tabelle e celle ruotate restano nella loro riga.

## 2-ter. L-BTLR-BOX — il testo ruotato (`w:textDirection btLr`)

`sonda255.py` … `sonda258.py`: 72 casi, nessuno scarto oltre 0,15 pt.

- La cella ruotata non dà altezza alla riga. Il suo testo si spezza sull'altezza delle righe che copre, meno il bordo e i
  margini, e scorre dal pavimento verso l'alto; `w:jc` e i rientri agiscono in quel verso.
- Le linee si dispongono da sinistra a destra nella larghezza della cella, secondo `w:vAlign`.
- Ogni paragrafo è specchiato: ciò che una cella diritta tiene sotto l'ultimo paragrafo (`after`, interlinea in più) sta a
  sinistra delle linee; ciò che tiene sopra (`before`, più `after` e interlinea del precedente, sommati) sta a destra.
- Non si disegna un paragrafo le cui spaziature non lasciano posto, né una linea che senza lo spazio alla sua sinistra
  comincerebbe oltre il bordo.

Casi reali: L5-214 da C a B, L5-219 con tutte le parole. **Residui**: immagini e formule restano diritte; nelle
intestazioni il testo resta orizzontale (dichiarato in `FallbackDecision`).

**Cella ruotata divisa fra due pagine: misurata, non fatta** (`sonda453.py`, 54 casi, solo L5-219). LibreOffice spezza il testo sull'altezza
delle righe della prima pagina; se lì non entra nella larghezza della cella, lo porta tutto sulla seconda e lo spezza di nuovo. Noi lo spezziamo
sull'altezza dell'intera unione e lo lasciamo sulla prima. I pezzi di una riga ruotata sono scritti nel PDF nell'ordine di lettura.

## 2-ter-A. L-TBRL — il testo che scende (`w:textDirection tbRl`)

`sonda547.py`, 77 casi su 77 (gli stessi delle sonde 255-258, girati in `tbRl`). **Non** è lo specchio di `btLr` (14 casi su 77): è la
cella diritta normale ruotata di 90° in senso orario.

- Il testo si spezza sull'altezza delle righe che la cella copre, meno bordo e margini, e scorre dal soffitto verso il basso; la
  cella non dà altezza alla riga.
- Le linee vanno da destra a sinistra; `vAlign` in alto è il lato destro, in basso il sinistro.
- `before`, `after` e interlinea agiscono come in una cella diritta (nessuna specchiatura).
- Le linee **non contano il line gap** del carattere: in Liberation Serif 10 il passo è 222 tw e non 231.
- Non si disegna una linea che comincia oltre il bordo sinistro, né un paragrafo le cui spaziature non lasciano posto.
- Sottolineatura, barrature di revisione ed evidenziatura girano con la riga, anche in `btLr` (prima restavano orizzontali).

Una cella `tbRl` con testo cinese, giapponese o coreano (i caratteri stanno in piedi nella colonna) o con una tabella dentro resta
orizzontale, con il motivo «vertical cell text». `tbRlV`, `lrTbV` e `tbLrV` non sono misurati.

## 2-ter-B. L-TBRLPAGE — la sezione che scende (`w:sectPr/w:textDirection tbRl`)

`sonda548.py`, 27 casi. La pagina è quella diritta con i **lati scambiati**, ruotata in senso orario: il margine alto del testo è il
destro della pagina, il sinistro è l'alto, il destro il basso, il basso il sinistro. Le righe non contano il line gap; con
`docGrid` il passo è quello della griglia. Una sezione che cambia verso apre sempre una pagina.

Noi la giriamo solo se contiene puro testo e il documento non ha testate: 22 casi su 27 uguali. **Lacune**: tabelle, bordi, sfondi, immagini,
note e caratteri orientali (la sezione resta orizzontale e lo dichiara con «w:textDirection»); testate e piè di pagina, che LibreOffice lascia
orizzontali sulla pagina vera; Calibri a 10,5 pt senza altri caratteri nella riga, 0,75 pt di passo in meno del riferimento.

Casi reali: L5-109 (cella) e L5-108 (sezione), righe allo stesso posto entro 0,15 pt. Test: `engine/tests/cell_tbrl.rs`,
`engine/tests/section_tbrl.rs`, `pdf-out/tests/underline.rs`.

## 2-quater. L-VALIGN-EACHPIECE — `vAlign` nelle righe divise fra due pagine

Quando una riga passa di pagina, **ogni pezzo è una scatola a sé**: le linee che una cella ha su quella pagina si allineano
al centro o in basso dentro il pezzo, sia che la cella prosegua sia che finisca lì. Il primo pezzo di una riga con altezza
minima arriva al fondo della pagina; l'ultimo tiene ciò che resta dell'altezza dichiarata. Supera la regola precedente
(«una cella che prosegue resta in cima»), ricavata da un solo documento in cui non c'era spazio da distribuire.

`sonda264.py`, `sonda265.py`, `sonda266.py`: 49 casi su 49. Casi reali: L3-070 e L4-145 al 100% di righe. Test:
`layout/tests/tvalign.rs`.

## 3. Ipotesi smentita

Un paragrafo che contiene solo un'interruzione di pagina e non sta nella pagina **apre una pagina
vuota anche in LibreOffice** (12 sonde). La pagina in più di L5-183 ha un'altra causa: la tabella
prima dell'interruzione è **flottante** (`w:tblpPr`, `vertAnchor="text"`). LibreOffice fa scorrere
accanto alla tabella il paragrafo seguente (y 644 pt, con la tabella che arriva a circa 755); noi lo
mettiamo sotto, dove non c'è più spazio. Riguarda le tabelle flottanti, non le celle unite.

## L-EMPTYCELL-BOX, errata — le celle vuote con interlinea multipla (26 dicembre 2026, LibreOffice 26.2.7.3)

Con `w:line = N > 240` (auto) un paragrafo vuoto di cella è alto la sua riga singola più `trunc((N − 240) / 240 × q)`:

- per l'**ultimo** paragrafo della cella `q` è la riga **standard** (2355/2048 em) al corpo del segno di paragrafo, qualunque sia
  il carattere;
- per quelli sopra `q` è la riga singola del proprio carattere.

La prima misura usava solo Times New Roman, in cui le due quote coincidono. Evidenza: `sonda271.py` e `sonda275.py`, 72 righe per
tre caratteri, scarto massimo 2 tw. Documenti: L4-074, L4-089, L4-090 e L5-206, tutti da B ad A. Test: `engine/tests/emptycell_box.rs`.
