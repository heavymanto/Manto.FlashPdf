# R-18 — Celle unite in verticale (`w:vMerge`): regione e altezza delle righe

> **Stato: ratificata** (24 dic 2026, ordine di merge del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici e del
> corpus → LibreOffice 26.2.6.3 → PDF → `pdftotext -bbox`; nessun sorgente LibreOffice letto né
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

## 3. Ipotesi smentita

Un paragrafo che contiene solo un'interruzione di pagina e non sta nella pagina **apre una pagina
vuota anche in LibreOffice** (12 sonde). La pagina in più di L5-183 ha un'altra causa: la tabella
prima dell'interruzione è **flottante** (`w:tblpPr`, `vertAnchor="text"`). LibreOffice fa scorrere
accanto alla tabella il paragrafo seguente (y 644 pt, con la tabella che arriva a circa 755); noi lo
mettiamo sotto, dove non c'è più spazio. Riguarda le tabelle flottanti, non le celle unite.
