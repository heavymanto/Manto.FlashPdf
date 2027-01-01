# R-21 — Testo accanto alle tabelle flottanti

> **Stato: ratificata** (24 dic 2026, ordine di merge del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici →
> LibreOffice 26.8.3.1 → PDF → `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto).
> Serve per: `docx-model` (`table.rs`), `engine` (`compose.rs`), `layout` (`document.rs`).
> Sonde: `TMP\confronto\sonde\sonda16…21.py`. Caso reale: L5-183.

## 1. L-FLOATBESIDE — chi sta accanto e chi scende

Vale per le tabelle del corpo con `w:tblpPr`, `vertAnchor="text"`, `tblpY ≥ 0` e **senza
`w:horzAnchor`**. Prima erano trattate come tabelle normali: sono flottanti.

- **Bordo sinistro** della tabella: `tblpX` in modalità 15; `tblpX` meno il margine sinistro di cella
  in modalità 14 e precedenti.
- **Spazio a destra**: dal bordo destro più `rightFromText` alla fine della colonna.
  **Spazio a sinistra**: dall'inizio della colonna al bordo sinistro meno `leftFromText`.
  Entrambi si intersecano col riquadro del paragrafo, rientri compresi.
- Un paragrafo con testo sta accanto se vi entra la **prima parola**. Un paragrafo **vuoto** richiede
  300 twip (297 no, 300 sì; la misura non dipende dal corpo del carattere).
- Si prova prima il lato sinistro, poi il destro. Se nessuno basta, il paragrafo va **sotto** la tabella.
- Superata la fine della tabella il testo torna al margine. L'altezza delle righe comprende `w:trHeight`.
- Se nessun lato arriva a 300 twip la tabella resta nel flusso, come prima: il risultato coincide.

Test: `float_beside.rs`; `part_fldsimple.rs` fissava il comportamento smentito ed è stato aggiornato.

## 2. L-FLOATPAGE — la tabella non agisce sulla pagina dopo

Un'interruzione di pagina accanto alla tabella resta sulla pagina della tabella, e la tabella non
spinge in basso il contenuto delle pagine successive.

Test: `float_beside.rs`.

## 3. L-FLOATCONT — dopo una tabella divisa fra due pagine (27 dicembre 2026, LibreOffice 26.2.7.3)

Se accanto alla tabella restano almeno 300 twip, ciò che la segue riparte **dalla cima della pagina nuova**, accanto al pezzo
continuato: i paragrafi vuoti occupano le loro righe lì. Il primo paragrafo con testo, e la riga dopo `w:br w:clear="all"` (R-28),
vanno sotto la tabella. Senza quello spazio tutto va sotto, come prima.

Evidenza: `sonda357.py` (11 su 12), `sonda364.py` (tutti i casi con `clear` e spazio a lato). Documenti: L5-175 da D ad A, L5-179, L5-180.
Test: `float_beside.rs`.

## 4. L-FLOATMARGIN — tabella ancorata al margine (27 dicembre 2026, LibreOffice 26.2.7.3)

La legge 1 vale anche con `w:horzAnchor="margin"`, con ogni `tblpY`. Con `w:tblpXSpec="center"` il bordo sinistro è
(colonna − larghezza) / 2. Resta esclusa la tabella con `tblpY` negativo che non dichiara `horzAnchor` (L5-173).

Evidenza: `sonda364.py` (da 90 a 114 casi su 126), `sonda370.py`. Test: `float_beside.rs`.

## 5. L-FLOATTBL — una tabella normale dopo una flottante (27 dicembre 2026, LibreOffice 26.2.7.3)

Conta solo se le due tabelle si incontrano, in altezza e in larghezza.

- Se finisce entro il bordo sinistro della flottante, o comincia dopo il suo bordo destro più `rightFromText`, resta al suo posto.
- Altrimenti va a destra della flottante, a `rightFromText` dal bordo, se **bordo destro + larghezza** sta nella colonna
  (la distanza non entra nel conto).
- Altrimenti va sotto, al punto di L-FLOATEXIT: bordo inferiore e avanzo d'interlinea della flottante si sommano al bordo della
  tabella, non si fondono come fra due tabelle attaccate.
- Se però **tutta** la tabella, bordi compresi, entra sopra la flottante, resta sopra; il testo dopo incontra ancora la flottante.
- I paragrafi in mezzo fra le due non cambiano nulla.
- Se la flottante è centrata (`tblpXSpec="center"`) la tabella resta sempre al suo posto, anche sovrapposta.

Evidenza: `sonda372.py` (82 su 84; in modalità 14, 46 su 48), `sonda371.py` (da 17 a 62 su 81). Test: `float_beside.rs`.
Prima la tabella non si spostava mai di lato (L-TFFLOW-TBL).
Per gli ultimi punti, misurati dopo: `sonda440.py` (33 su 33), `sonda441.py` (31 su 33). Documenti: L2-025 e L4-120 da B ad A.

## 6. L-FLOATEXIT — dove riparte il testo sotto la tabella (27 dicembre 2026, LibreOffice 26.2.7.3)

La prima riga sotto la tabella parte dal fondo dell'ultima cella più, nell'ordine: il **bordo inferiore**, lo **spazio dopo**
dell'ultimo paragrafo, il suo **avanzo d'interlinea** proporzionale e `w:bottomFromText`. Vale sia quando la tabella comincia a
filo del paragrafo, sia quando sopra la tabella trova posto qualche riga di testo; in questo secondo caso prima contavamo
solo il fondo della cella. `w:bottomFromText` sposta allo stesso modo il testo dopo una tabella divisa fra due pagine e
la tabella normale che va sotto; non si leggeva.

Evidenza: `sonda437.py`, `sonda438.py` (29 su 31; i 2 restanti sono bordi `sz="0"`), `sonda439.py` (30 su 30).
Documenti: L4-125 e L2-020 da B ad A. Test: `float_beside.rs`.

**Lacune:** `w:topFromText` non si legge (nessun documento del corpus lo usa): se supera `tblpY` LibreOffice fa scendere il testo di
una riga in più. Per `vertAnchor="page"` vedi L-PAGEWALL (paragrafo 9).

## 7. L-FLOATCLEAR e L-FLOATPAGEX — tabelle nel margine e ancorate alla pagina (29 dicembre 2026, LibreOffice 26.2.7.3)

- **L-FLOATCLEAR.** Una tabella flottante tutta fuori dalla colonna di testo, distanze `leftFromText` e `rightFromText` comprese, non
  sposta nulla: testo, paragrafi vuoti e tabelle restano dove sarebbero senza di lei. Non è una barriera neppure per chi segue: se prima
  c'era un'altra flottante, conta ancora quella. Con `vertAnchor="margin"` la sua posizione parte dal margine superiore.
- **L-FLOATPAGEX.** Con `horzAnchor="page"` e `vertAnchor="text"` vale la legge 1: cambia solo l'origine, il bordo della pagina invece
  del margine.

Si applica nelle sezioni a una colonna. Evidenza: `sonda534.py`, da 42 a 114 casi su 172; `sonda533.py`, 10 su 10. Documento: L4-90 (testo
14,5 pt più in basso su ogni pagina, ora 0,0). Test: `float_beside.rs`.

## 8. L-FLOATSIDE — `tblpXSpec="left"` e `"right"` (29 dicembre 2026, LibreOffice 26.2.7.3)

Con `horzAnchor="margin"`, nel corpo:

- `right`: il bordo destro della griglia sta a `rightFromText` dal bordo destro della colonna;
- `left`: il bordo sinistro sta a `leftFromText` dal bordo sinistro.

`tblpXSpec` vince su `tblpX`. Modalità di compatibilità, spessore dei bordi e margini di cella non contano (niente mezza penna, R-39).
Il testo accanto segue la legge 1. Dietro a **due flottanti attaccate** nel file, il testo usa solo lo spazio che entrambe lasciano libero,
per esempio quello in mezzo; se non basta va sotto.

Evidenza: `sonda545.py`, da 6 a 26 casi su 52: nei casi `left` e `right` con una sola tabella la posizione è sempre giusta. Prima la tabella
finiva sul margine sinistro, sopra le altre. Documenti: L5-144 (nessuna parola più sovrapposta), L5-145, L5-132. Test: `float_beside.rs`.

## 9. L-PAGEWALL — la tabella fissata alla pagina è un ostacolo (31 dicembre 2026, LibreOffice 26.2.7.3)

Una tabella del corpo con `vertAnchor="page"`, senza spazio per il testo ai lati, occupa una fascia fissa della pagina: da `tblpY` al
fondo della tabella più `bottomFromText`. **Ogni riga della pagina che incontra la fascia va sotto**, che nel file stia prima o dopo la
tabella, e così i paragrafi vuoti. Le righe che finiscono sopra restano sopra. Due tabelle sono due fasce. Una tabella normale non si
sposta.

La riga che va sotto comincia al fondo della fascia, e poi:

- se apre un paragrafo tiene la parte del proprio spazio prima che supera lo spazio dopo del paragrafo sopra, e l'interlinea
  proporzionale oltre 1; se è una riga successiva dello stesso paragrafo non tiene né l'uno né l'altra;
- con interlinea «almeno» non scende dentro la propria altezza minima.

Il primo paragrafo del documento tiene il suo spazio prima anche se nel file lo precede una tabella così.

Evidenza: `sonda682.py`, da 13 a 52 casi su 62; `sonda684.py`, da 49 a 72 su 73 per l'interlinea. Documenti: L5-132, L5-145, L6-235.
Test: `page_float_wall.rs`.

**Approssimazione:** «senza spazio ai lati» vale sotto 500 twip di margine lordo per lato. LibreOffice lascia accanto anche una parola
sola, se ci entra (`sonda683.py`). **Lacune:** la tabella fissata alla pagina e stretta (con `horzAnchor="page"` il testo va ancora tutto
sotto) e `vertAnchor="margin"`, che nessun documento usa.

## 10. L-FLOATROW — una fila di tabelle flottanti (1 gennaio 2027, LibreOffice 26.2.7.3)

Il testo evita **tutte** le tabelle flottanti ancora aperte alla sua altezza, non solo l'ultima, anche quando fra l'una e l'altra ci sono
paragrafi vuoti o testo. Sta nello spazio che tutte lasciano libero; se non c'è, va sotto la più profonda. Prima si scriveva sopra
le tabelle più in alto nel file.

I paragrafi vuoti dietro due tabelle senza spazio vanno sotto; dietro tre o più restano dove sono.

Evidenza: `sonda697.py`, da 4 a 14 casi su 16. Documenti: L5-132 (da 27 a 28 pagine, come LibreOffice e Word), L5-144. Test:
`float_beside.rs`. **Lacune:** quando una tabella finisce prima delle altre LibreOffice fa ripartire il testo lì accanto, noi sotto tutte
(caso `alti_r`); due file di tabelle sovrapposte e più alte di mezza pagina distano 6,6 pt (`file2_g`).

## Lacune dichiarate

- `tblpXSpec="inside"` e `"outside"`: a pagina 1 LibreOffice le tratta come `left`; le pagine pari non sono misurate.
- **Due flottanti che si toccano**: LibreOffice sposta la seconda di lato (`sonda545.py`, casi `tre`), noi le sovrapponiamo.
- Testo accanto a `left` e `right` con bordo sottile: l'ultima riga prima del fondo della tabella scarta (`sonda545.py`, 10 casi).

- **Tabella ancorata alla pagina o al margine in verticale** che entra nella colonna: LibreOffice tiene il testo accanto, noi lo mandiamo
  sotto o, con `horzAnchor="margin"` e `vertAnchor="page"`, non lo spostiamo. Con `vertAnchor="margin"` contiamo ancora dal testo.
- **Tabella oltre il bordo sinistro della pagina**: LibreOffice la riporta al bordo, noi no.

- **Tabella centrata** che incontra una flottante staccata dal margine: LibreOffice la lascia al suo posto (`sonda372.py`, 2 casi).
- **Testo sui due lati** di una flottante centrata: LibreOffice riempie la stessa riga a sinistra e a destra (`sonda370.py`).
- **Rientro sporgente** accanto alla flottante: LibreOffice lo conserva, noi no (`sonda370.py`, casi `rien`).

- Se la prima parola entra ma una successiva no, LibreOffice manda sotto solo il resto; noi l'intero
  paragrafo.
- Testo su entrambi i lati della stessa riga: noi usiamo un lato solo.
- Spazio sotto i 300 twip con a capo nel paragrafo: LibreOffice lascia accanto la prima riga.
- Paragrafi con tabulazioni, immagini, formule o note: vanno sotto, non misurati.
