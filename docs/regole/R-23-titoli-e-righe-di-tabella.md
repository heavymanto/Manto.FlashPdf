# R-23 — Titoli legati alle tabelle, margini di riga

> **Stato: ratificata** (24 dic 2026, delega del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici →
> LibreOffice 26.8.3.1 → PDF → `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto).
> Serve per: `layout` (`document.rs`), `engine` (`compose.rs`). Sonde: `TMP\confronto\sonde\sonda26…31.py`.

## 1. L-KEEPTBL — il titolo segue la tabella

Quando la prima riga di una tabella passa intera alla pagina seguente (non entra nemmeno una riga di
testo, oppure la riga è `w:cantSplit` o di altezza dichiarata), passano con lei i paragrafi con
`w:keepNext` che la precedono, vuoti compresi. Se la riga può spezzarsi e la sua prima riga di testo
entra, il titolo resta. La catena non svuota mai la pagina né la colonna.

Test: `keep_table.rs`. Casi reali: L4-161, L5-232, L4-110.

## 2. L-ROWMARGIN — margini sopra e sotto della riga

Il margine superiore (e così l'inferiore) di una riga è il massimo dei margini **effettivi** delle sue
celle: `w:tcMar` se lo dichiara, altrimenti `w:tblCellMar`. Una cella può quindi anche ridurlo.

Test: `row_margins.rs`. Casi reali: L5-229, L5-232.

## 3. L-ROWCHAIN — righe legate

Uguale nelle modalità 14 e 15.

- Conta solo il primo paragrafo della **prima cella**: se ha `w:keepNext`, la riga non si spezza e resta
  sulla pagina dell'**inizio** della riga successiva, a catena.
- Se la catena raggiunge l'ultima riga, si lega anche a ciò che segue la tabella.
- Una catena che non entra nel resto della pagina passa intera alla successiva; se è più lunga di una
  pagina, lì si divide normalmente e anche le sue righe tornano divisibili (L4-126). Un titolo `keepNext` davanti segue la catena.

L'informazione viaggia in `TableRowFlow::keep_with_next` (I-06, autorizzata dal committente il 24 dic
2026). Non ancora coperti: il legame dell'ultima riga con ciò che segue la tabella; le tabelle
flottanti (non misurate, restano senza legame).

Test: `row_chain.rs`. Casi reali: L4-126, L4-111, L4-110.

## 4. L-CONDKEEP — il legame scritto nello stile di tabella

`w:keepNext` dentro `w:tblStylePr` (`firstRow`, `firstCol`, …) vale per i paragrafi delle celle coperte dalla
condizione, se `w:tblLook` la accende. Vince sul `w:pPr` dello stile di tabella; perde contro lo stile di paragrafo
e contro il formato diretto. Anche il valore spento conta.

Evidenza: `TMP\confronto\sonde\sonda136.py` (50 casi, LibreOffice 26.2.7.3). Documento: L4-110 (36 pagine). Test:
`engine/tests/cond_keep_next.rs`.

**Lacuna:** `w:keepNext w:val="0"` scritto direttamente nel paragrafo non spegne il legame ereditato (3 casi su 50):
I-02 legge «spento» come «non dichiarato».
