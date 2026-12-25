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
| `double`, `triple` | tre linee | due linee, separate da una |
| `thick` | due linee | una linea spessa il doppio |
| `dashSmallGap` | la linea, mai meno di 1 pt | una linea |
| `dashed`, `dotted`, `dotDash`, `wave` | la linea | una linea |

Prima il doppio di paragrafo occupava tre linee solo sopra, e se ne disegnava una sola.
Misure: sonda77 (12 stili × 4 spessori). Test: `border_styles.rs`. Casi reali: L4-079, L4-086, L4-087, L4-103.

Misurati ma non ancora fatti (tre documenti): `thinThickSmallGap` occupa la linea più 1,5 pt; `inset` e `outset`
occupano due linee più 0,05 pt, una da 0,75 pt e l'altra di 0,35 pt più sottile della linea dichiarata.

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
