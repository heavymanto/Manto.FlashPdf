# R-40 — Che cosa resta dello spazio dopo un salto pagina

> **Stato: ratificata** (delega permanente del committente del 24 dic 2026) · 25 dic 2026 — derivata in
> black-box (DOCX sintetici → LibreOffice → PDF → misura; nessun sorgente LibreOffice letto né tradotto).
> Sonde: `TMP\confronto\sonde\sonda85.py` … `sonda87.py` (45 casi). Test: `page_break_spacing.rs`.

## L-BREAKSPACE — il paragrafo che porta il proprio salto

Vale per `w:pageBreakBefore` e per il salto (`w:br w:type="page"`) in testa allo stesso paragrafo del testo.

- Modalità ≤ 14 o assente: in cima alla pagina resta `max(0, before − after del paragrafo precedente)`; dopo una tabella
  resta tutto il `before`.
- Modalità ≥ 15: non resta nulla.
- Se il salto sta in un paragrafo **precedente**, non resta nulla in nessuna modalità.

All'inizio di una sezione che apre una pagina, in **ogni** modalità, resta `max(0, before − after del paragrafo precedente)`,
con le stesse eccezioni di un confine normale (`w:contextualSpacing`). Se il paragrafo che porta il `w:sectPr` è vuoto e segue
una tabella non toglie nulla: resta tutto il `before` (sonda 112, 160 inizi di sezione).

Se il paragrafo vuoto che porta il `w:sectPr` non entra nella pagina non apre una pagina propria, ma il **suo** `after` conta lo
stesso, non quello del paragrafo sopra (`sonda685.py`, 36 casi su 36). Test: `page_float_wall.rs`.

Risolve l'enigma lasciato aperto da L-DIAG-201 (ritirata perché L5-205 conserva lo spazio e L5-186 no): sono entrambi in
modalità 14, li distingue lo spazio `after` del paragrafo precedente.

## L-BREAKTABLE — la tabella dopo un salto

Se il paragrafo prima della tabella finisce con un salto pagina, il **primo paragrafo della prima cella** perde il `before`, in
ogni modalità. Le altre celle e i paragrafi successivi lo conservano. Caso reale: L5-203.

## L-TABLEPBB — `w:pageBreakBefore` nella prima cella

Nel primo paragrafo della prima cella porta tutta la tabella su una pagina nuova, e il `before` resta. In ogni altra cella è inerte.
Coperto quando la tabella segue un paragrafo.

## L-CELLBREAK — il salto dentro una cella

Un `w:br w:type="page"` in una cella non esiste: non chiude la pagina e non va a capo.

## L-SPLITBREAK — `w:splitPgBreakAndParaMark`

Se il paragrafo finisce con un salto pagina, il suo segno di paragrafo di norma non occupa spazio. Con l'impostazione accesa
resta come riga vuota in cima alla pagina nuova, alta quanto il carattere del segno, e porta con sé lo spazio `after`. In fondo
al documento apre quindi una pagina in più. Il salto in testa o in mezzo al testo non cambia. Vale in ogni modalità
(`sonda152.py`, 56 casi). Caso reale: L3-067.

## L-TWOBREAKS — due salti di fila

Due salti pagina consecutivi nello stesso paragrafo aprono una sola pagina; in due paragrafi diversi ne aprono due.

## Lacune dichiarate

- Sezione continua il cui primo paragrafo porta `w:pageBreakBefore`, dopo un paragrafo vuoto: il nostro `before` resta intero.
