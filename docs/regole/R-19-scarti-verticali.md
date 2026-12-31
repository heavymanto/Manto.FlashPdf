# R-19 — Scarti verticali: bordi, intestazioni, piè di pagina, tabulazioni

> **Stato: ratificata** (24 dic 2026, ordine di merge del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici e del
> corpus → LibreOffice 26.8.3.1 → PDF → `pdftotext -bbox`; nessun sorgente LibreOffice letto né
> tradotto). Serve per: `engine` (`compose.rs`). Sonde: `TMP\confronto\sonde\sonda5…10.py`.

Punto di partenza: a 40 dei 70 documenti di classe C mancava solo la somiglianza grafica, perché da
un certo punto della pagina il testo scivolava in verticale.

## 1. L-PENTRUNC — spessore di una linea

Una linea vale `2,5 × sz` twip, **troncati** (`sz=5` → 12, non 13). Un bordo doppio vale tre linee
troncate (`sz=5` → 36). Evidenza: 19 spessori da 1 a 24, tutti esatti.
Test: `double_border.rs`.

## 2. L-DOUBLE, ingresso della tabella

Il bordo doppio in cima alla tabella abbassa la prima riga di tre linee, come tra una riga e
l'altra. Prima ne contavamo una sola. Test: `double_border.rs`.

## 3. L-FOOTER-BEFORE — il piè di pagina comincia dal suo spazio prima

Lo `spacing before` del **primo** paragrafo del piè di pagina toglie spazio al corpo del testo. Il
testo del piè di pagina non si sposta. Test: `footer_after.rs`.

## 4. L-HEADER-BEFORE — il testo dell'intestazione scende

La prima riga dell'intestazione sta sotto lo `spacing before` del suo paragrafo, anche quando
l'intestazione è bassa e sta nel margine. Gli oggetti ancorati al primo paragrafo restano dove
erano (non misurato con `before` diverso da zero). Test: `header_floor.rs`, dove un valore fissato
senza misura passa da 176 a 276.

## 5. L-TABMARK — altezza di una riga che comincia con una tabulazione

L'altezza la dà **solo il testo**. Le tabulazioni non contano, qualunque sia il loro corpo. Il
segno di paragrafo conta solo se sulla riga non c'è testo. Test: `tab_line_height.rs`.

## 6. L-LINEFLOOR — interlinea sotto il singolo

Con `w:lineRule="auto"` e `w:line` minore di 240 la riga è alta una percentuale del singolo, `round(line·100/240)`,
ma **mai meno del 50%**: 14, 60, 100 e 120 danno la stessa altezza. Il testo sta all'80% di questa altezza.
La regola vale nel corpo, nelle celle e anche in intestazione e piè di pagina, dove prima si contava la riga
intera: un piè quasi piatto toglieva spazio al corpo.

Misure: sonda61 (18 valori tra intestazione e piè), sonda62 (corpo e celle). Test: `line_floor.rs`. Caso reale: L5-189.

## 7. L-BSTYLE — gli altri stili di bordo

Vale allo stesso modo per i filetti di paragrafo, sopra e sotto, e per le righe di tabella:

| Stile | Spazio occupato | Disegno |
|---|---|---|
| `double`, `triple`, `dashDotStroked`, `doubleWave` | tre linee | due linee, separate da una |
| `thick` | due linee | una linea spessa il doppio |
| `dashSmallGap` | la linea, mai meno di 1 pt | una linea |
| `dashed`, `dotted`, `dotDash`, `wave` | la linea | una linea |

Prima il doppio di paragrafo occupava tre linee solo sopra, e se ne disegnava una sola.
Misure: sonda77 (12 stili × 4 spessori). Test: `border_styles.rs`. Casi reali: L4-079, L4-086, L4-087, L4-103.

`dashDotStroked` e `doubleWave` sono del 31 dicembre 2026 (sonda645, sonda646; caso reale L4-94).

Misurato ma non ancora fatto (sonda645, `w` = la linea dichiarata): gli stili `…SmallGap` occupano `w` più 1,5 pt, i `…LargeGap` `w`
più 2,25 pt, i `…MediumGap` e `threeDEmboss`/`threeDEngrave` due volte `w`; hanno due o tre linee di spessore diverso, noi ne disegniamo una. Per `inset` e `outset` vedi L-RELIEF, in fondo.

## 8. Misurato ma non ancora fatto

- **Tabulazione finale oltre il margine**: in LibreOffice va a capo e apre una riga (L4-078, 19
  punti della pagina). Da noi resta sulla riga.
- **Somma degli spazi senza `compatibilityMode`**: in un file senza quella impostazione LibreOffice
  somma `after` e `before` tra i paragrafi di intestazione e piè di pagina, invece di prendere il
  maggiore. Con le modalità 12 e 15 prende il maggiore, come noi.
- **`w:tcMar` di tipo `pct`**: LibreOffice usa il numero come twip, noi lo ignoriamo.
- **Riga con sola tabulazione e arresto centrato**: LibreOffice usa il segno di paragrafo, noi no.

## 9. L-VMERGE-BOTTOM — il bordo inferiore di una cella unita

La cella che apre un'unione verticale presenta alla riga sotto il bordo inferiore dell'**ultima** cella unita, non il
proprio. Un bordo doppio in fondo all'unione pesa quindi due volte: alla fine e sotto la prima riga. Il bordo inferiore
dichiarato dalla prima cella non conta mai; quello delle celle intermedie conta dove si trova.

Misure: sonda120 (108 tabelle), sonda121 (108 tabelle, unioni di 2, 3 e 4 righe). Test: `double_border.rs`.
Caso reale: L2-057.

## 10. L-SHORTROW — righe che coprono meno colonne della griglia (27 dicembre 2026, LibreOffice 26.2.7.3)

Una riga può coprire meno colonne di `w:tblGrid`. Ci sono due casi, con esiti diversi.

1. **Riga corta dichiarata** (`w:gridBefore`, `w:gridAfter`). Le colonne mancanti restano vuote:
   - con `gridBefore` le celle stanno nelle loro colonne, non in quelle a sinistra;
   - la cella accanto al vuoto è una cella esterna: senza un bordo proprio prende il bordo sinistro o destro della
     tabella, non quello interno;
   - sopra e sotto il vuoto resta il bordo della riga che lì una cella ce l'ha; il bordo alto o basso della tabella
     manca, se la riga corta è la prima o l'ultima;
   - il bordo verticale della tabella si interrompe accanto alla riga corta.
2. **Riga corta senza dirlo.** L'ultima cella si allarga fino all'ultima colonna, bordi compresi.

La larghezza del vuoto è quella della griglia; `w:wBefore` e `w:wAfter` non sono usati (nelle sonde coincidono sempre con
la griglia: un valore diverso non è misurato).

Prima `gridBefore` e `gridAfter` non erano letti: le celle finivano a sinistra e una riga corta in cima o in fondo perdeva
tutto il suo bordo esterno.

Evidenza: `sonda403.py` 32/32, `sonda404.py` 14/18, `sonda405.py` (17 casi: fili orizzontali, colonne e testo coincidono; i
verticali che cambiano spessore finiscono mezzo punto prima, sotto un altro filo). Documenti: L2-020, L2-022, L4-105, L4-162,
L4-163. Test: `engine/tests/short_row.rs`.

**Lacune:** se è la prima riga ad avere `gridBefore`, LibreOffice sposta la tabella a destra di mezzo bordo sinistro e noi no.
In una colonna larga 6 twip LibreOffice non manda a capo il testo e noi sì.

## 11. L-EMPTYROW-H, errata — altezza minima e bordo della riga sopra (28 dicembre 2026, LibreOffice 26.2.7.3)

Una riga con altezza minima (`w:trHeight`, regola `atLeast`) è alta quanto il **maggiore** fra:

- il bordo alto **proprio** delle sue celle più il minimo dichiarato (la legge già nota);
- il bordo che ha **davvero** sopra, compreso quello basso della riga precedente, più il testo.

Prima usavamo il bordo proprio in tutti e due i casi: sotto una riga con il bordo basso, una riga dal testo più alto del minimo era più corta
dello spessore del bordo, e lo scarto si sommava a ogni riga.

`w:vAlign` distribuisce lo spazio fra il bordo che c'è davvero sopra e il fondo della riga, anche con altezza esatta e nel primo pezzo di una
riga divisa fra due pagine. Le stesse leggi valgono in intestazione e piè di pagina.

Evidenza, tutta uguale a LibreOffice: `sonda446.py` (144), `sonda447.py` (192), `sonda448.py` (192, in intestazione), `sonda449.py` (112),
`sonda450.py` (112, in intestazione), `sonda451.py` (48, altezza esatta); `sonda452.py` (105 su 108, riga divisa).
Documenti: L4-085 e L4-137 da B ad A; meglio anche L4-149, L4-156, L5-172, L5-232. Test: `engine/tests/emptyrow_height.rs`.

**Lacuna:** se il testo sta nella pagina per meno dello spessore del bordo sotto, LibreOffice porta giù la riga intera e noi la dividiamo.

## L-RELIEF — bordi `outset` e `inset` di tabella (30 dicembre 2026, LibreOffice 26.2.7.3)

Stato: ratificata (30 dic 2026, delega del committente).

Sia `w` la linea dichiarata in twip (L-PENTRUNC) e `g = max(w − 7, 1)`. Il bordo occupa `15 + 2g` twip: una linea **scura** di 15, un
vuoto di `g` e una linea **chiara** di `g`. Tutto lo spazio conta nell'altezza delle righe, sotto la tabella e nel confronto fra due bordi
sullo stesso lato (vince il più largo).

- **Colori**: la chiara ha il colore dichiarato, la scura la metà di ogni componente. Con `auto` sono nere tutte e due.
- **Ordine**: `outset` mette la scura prima (sopra, a sinistra), `inset` la chiara. Le verticali **interne** sono al contrario.
- **Posto della tabella**: la mezza penna di L-HALFPEN e di L-CELLROOM (R-39) vale metà dello spazio **più 7 twip**, in ogni modalità.
- `w:tblCellSpacing` non cambia nulla.

Evidenza: `sonda580.py`, `sonda581.py` (modalità 15) e `sonda586.py` (modalità 14), nove spessori ciascuna, scarto massimo 0,15 pt per
`sz=2`, zero da `sz=4` in su; `sonda583.py` (colori). Test: `border_styles.rs`. Codice: `engine/src/relief.rs`. Documenti: L4-48, L4-105,
L4-108.
**Lacune:** i filetti di **paragrafo** `outset` e `inset` restano una linea sola; un bordo singolo accanto a celle in rilievo in LibreOffice
non si vede col proprio colore, da noi sì.

## L-ROWEXCEPT — le proprietà di tabella ridefinite da una riga

Misura: `sonda607.py` (60 su 60) e `sonda608.py` (31 su 31), LibreOffice 26.2.7.3.

Una riga può portare un `w:tblPrEx` con bordi e margini diversi da quelli della tabella.

- I lati `top`, `left`, `bottom` e `right` valgono per **ogni cella** della riga, anche per quelle interne:
  `left` è il bordo sinistro di tutte, non solo della prima. Anche `none` conta, come in `w:tcBorders`.
- `insideH` e `insideV` non disegnano nulla.
- Un bordo dichiarato dalla cella (`w:tcBorders`) vince.
- I margini (`w:tblCellMar`) vanno alle celle della riga lato per lato; vince `w:tcMar`.
- Larghezza, allineamento e rientro (`w:tblW`, `w:jc`, `w:tblInd`) della sola riga non cambiano nulla.

Ogni altra proprietà dell'eccezione (per esempio `w:tblCellSpacing`) resta segnalata come non supportata.
Non misurato: la precedenza sui bordi condizionali dello stile di tabella (oggi vince l'eccezione).

## L-WIDEBELOW — una cella larga sotto celle strette

Misura: `sonda609.py`, forme `larga`, `due`, `due2` e `grid` (54 su 54).

Il confine tra due righe si risolve colonna per colonna: ogni cella di sopra confronta il suo bordo basso
con quello alto della cella che ha sotto. La riga lascia lo spazio del bordo più spesso tra tutti; ogni
tratto si disegna solo sulle sue colonne, e i tratti partono dalla stessa altezza.

## L-DOUBLEV — i bordi doppi verticali

Misura: `sonda609.py`, forme `dfuori`, `dtutto`, `ddentro`, `dcella` e `dmisto` (30 su 30).

Un bordo verticale doppio ha due tratti, ciascuno a una penna intera dal filo della colonna. Negli angoli di
una cornice doppia il tratto esterno incontra l'esterno e l'interno l'interno; le linee interne della tabella
si fermano al tratto interno.

Lacuna dichiarata: dove si incrociano due bordi doppi **interni** LibreOffice interrompe i tratti nel
quadratino dell'incrocio, noi li disegniamo continui (`dgriglia`: testo uguale, linee diverse di 1-2 pt).

## L-ROWJC — l'allineamento scritto nelle righe

31 dicembre 2026, LibreOffice 26.2.7.3. `w:jc` può stare anche nelle proprietà di riga (`w:trPr`). In LibreOffice una riga non si
allinea da sola: se `w:tblPr` non dichiara un allineamento, **tutta la tabella** prende quello dell'**ultima** riga che ne dichiara uno,
con gli stessi effetti di L-TBLJC (`w:tblInd` compreso, che al centro e a destra non conta). Se `w:tblPr` lo dichiara, vince quello.
Vale anche per le tabelle annidate; una flottante resta dove la mette `w:tblpPr`.

La vecchia nota «ininfluente» (L-TBLJC-BENIGN, misurata su L4-92) descriveva il secondo caso: quella tabella dichiara il proprio.

Evidenza: `sonda644.py` (43 casi su 43), `sonda646.py`. Test: `docx-model/tests/tables.rs`. Caso reale: L4-94.
