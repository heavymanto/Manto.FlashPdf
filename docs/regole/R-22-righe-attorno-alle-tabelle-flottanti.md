# R-22 — Righe sopra e sotto le tabelle flottanti, tabelle adiacenti

> **Stato: ratificata** (24 dic 2026, ordine di merge del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici →
> LibreOffice 26.8.3.1 → PDF → `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto).
> Serve per: `layout` (`document.rs`), `engine` (`compose.rs`). Sonde: `TMP\confronto\sonde\sonda22…25.py`.

## 1. L-FLOATBARRIER — nessuna riga attraversa la tabella

Vale per le tabelle flottanti del corpo ancorate al testo (`vertAnchor="text"`, `tblpY ≥ 0`) che **non
lasciano 300 twip liberi su nessun lato** (R-21, §1).

- Ogni riga dopo la tabella, **anche vuota**, sta al suo posto naturale finché entra tutta sopra il
  bordo superiore della tabella (basta che lo tocchi: 400 twip in 400 entrano, in 390 no).
- La prima riga che non entra riparte dal bordo inferiore; un paragrafo può dividersi tra sopra e sotto.
- Il paragrafo spinto sotto conserva di `spacing before` solo ciò che supera lo `spacing after` del
  paragrafo che lo precede.

Se invece c'è spazio a lato, i paragrafi vuoti restano al posto naturale: è il caso della lettera
013749590, che non contraddice la legge.

## 1 bis. L-FLOATUP — la tabella alzata sposta sotto le righe che incontra

Con `tblpY` negativo la tabella sale sopra il proprio punto di ancoraggio (sonda `s73`, 18 casi; L4-112).

- La tabella resta dove cade: la posizione si calcola con le righe precedenti ancora al loro posto.
- Ogni riga precedente il cui fondo supera il bordo superiore scende sotto la tabella, **anche se vuota**. Un paragrafo può dividersi, e conserva il proprio `spacing before`.
- Una riga che tocca soltanto il bordo resta sopra. Se c'è spazio a lato non si sposta nulla.

Se il lato ha tra 300 twip e 300 più `leftFromText`/`rightFromText`, le righe restano ancora sopra: lacuna.

## 1 ter. L-FLOATWIDE — senza `w:horzAnchor` e senza spazio ai lati

È una flottante ancorata al margine: valgono `tblpX`, `tblpY` e tutte le leggi di questa pagina (sonda `s83`, 12 casi; casi
reali L4-104, L5-214). Prima restava nel flusso e `tblpX`/`tblpY` erano ignorati. Se c'è spazio a lato vale R-21.

## 1 quater. L-FLOATGAP — lo spazio fra i paragrafi conta

Per decidere se una riga cade sotto la tabella conta la sua posizione naturale, **compreso** lo spazio fra i due
paragrafi. Se è già oltre il fondo della tabella la riga resta lì; prima la si riportava al fondo e lo spazio andava
perso (L2-053: 389,8 pt in LibreOffice, 381,0 da noi). Vale anche per una tabella nel flusso (L5-173: 94,9 pt contro 91,5).
Sonda `s118`.

## 2. L-FLOATLEAD — la prima riga sotto conserva l'interlinea

Con `lineRule="auto"` e `line > 240`, la prima riga sotto una tabella **flottante** aggiunge
`(line − 240) / 240` della propria altezza. Dopo una tabella nel flusso questo non accade.

Vale anche se la tabella flottante è **divisa** fra due pagine e il testo continua sotto l'ultima parte, paragrafo vuoto
compreso (27 dicembre 2026, LibreOffice 26.2.7.3). In quel caso si perde anche lo spazio `before` del paragrafo; sotto una
tabella intera lo spazio resta.

Con `lineRule="atLeast"` la prima riga sotto una tabella flottante, divisa o no, ignora l'altezza minima. Le righe dopo la
rispettano.

Evidenza: `sonda406.py`, `sonda407.py`, `sonda408.py`. Caso reale: L4-162. Test: `engine/tests/float_lead.rs`.

## 3. L-TBLADJ-SLACK — una tabella dietro l'altra

- Una tabella che segue direttamente un'altra parte dal fondo del **riquadro** dell'ultima riga, come
  farebbe un paragrafo: lo spazio che `w:trHeight` lascia sotto il testo conta.
- Una riga di altezza **esatta** inferiore al proprio testo conta per l'altezza dichiarata, anche per il
  paragrafo che segue.

Test: `float_barrier.rs` (anche L-FLOATWIDE), `adjacent_tables.rs`. Casi reali: L5-186, L4-169, L2-019, L2-020.

## 4. L-TBLADJ-PEN — il bordo fra due tabelle

31 dicembre 2026, LibreOffice 26.2.7.3. Fra due tabelle attaccate, non flottanti, c'è lo spazio del **più grosso** fra il bordo inferiore
dell'ultima riga della prima e quello superiore della prima riga della seconda, non la somma. Basta che lo abbia una sola cella.

Evidenza: `sonda647.py` (40 casi su 40). Test: `adjacent_tables.rs`. Caso reale: L4-94 (somiglianza da 0,814 a 0,973, con L-ROWJC e i
bordi `dashDotStroked` di R-19).

## Lacune dichiarate

- Tabelle ancorate alla **pagina** (`vertAnchor="page"`): la regola «resta sopra se entra» non vale; il testo va
  sempre sotto (caso reale L4-142).
