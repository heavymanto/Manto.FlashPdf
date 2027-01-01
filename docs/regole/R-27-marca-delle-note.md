# R-27 — Carattere della marca nelle note

> **Stato: ratificata** (24 dic 2026, delega del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici → LibreOffice 26.8.3.1 → PDF →
> `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto). Serve per: `engine` (`compose.rs`).
> Sonde: `TMP\confronto\sonde\sonda44.py`, `sonda45.py`.

## L-NOTEMARK

- Il numero in testa alla nota prende l'aspetto dagli **stili**: quello del paragrafo, poi lo stile di carattere che
  si **chiama** «footnote reference» (o «endnote reference»), con qualunque identificativo. Se manca, il numero è
  scritto come il paragrafo.
- Non conta nulla di ciò che dichiara il `w:r` del numero: né il suo stile, né apice, corpo, colore o grassetto
  (errata del 26 dicembre 2026: prima valeva lo stile della singola marca; `sonda284.py`, `sonda285.py`, `sonda286.py`).
- Nella prima riga della nota conta l'altezza **intera** di quel carattere, non quella del numero rialzato.

| Stile | Testo della nota | Passo misurato (twip) |
|---|---|---|
| Arial 11 | Arial 10 diretto | 253 (riga da 11 pt) |
| Arial 20 | Arial 10 diretto | 460 (riga da 20 pt) |
| Arial 10 (`FootnoteText`) | Arial 10 | 230 |
| marca con stile da 5 pt | Arial 10 | 230 |

Test: `notes.rs`. Caso reale: L4-094.
**Lacuna:** nel riferimento lo stesso stile vale anche per il richiamo **nel corpo**; da noi il richiamo segue il suo `w:r`.

## L-NOTEINDENT — rientri nelle note (26 dicembre 2026)

`w:firstLine` e `w:hanging` valgono nelle note come nel corpo. Il numero della nota sta all'inizio della prima riga.
Evidenza: `sonda281.py`. Documento: L4-110.

## L-NOTENUM — paragrafi numerati nelle note (26 dicembre 2026)

- I paragrafi numerati di una nota portano il loro numero, con le leggi del corpo.
- Nel primo paragrafo il numero della nota **prende il posto** del numero dell'elenco, che però conta: il paragrafo
  seguente ha «2.». Il testo comincia al rientro, o subito dopo il numero della nota se questo è più lungo.
- Le note condividono un solo conteggio, separato da quello del corpo.

Evidenza: `sonda281.py`. Documento: L4-108 (da D a C). Le note di chiusura hanno un'unica sequenza con quelle a piè di
pagina: scelta non misurata. Test: `engine/tests/notes.rs`.

## L-SEPLINE — la linea sopra le note (27 dicembre 2026, LibreOffice 26.2.7.3)

Sopra le note di una pagina (o in testa alle note di chiusura) la linea di separazione occupa **una riga dello stile di paragrafo
predefinito**: altezza *H* del carattere di Normal, senza la sua interlinea né i suoi spazi. Non contano il carattere e gli spazi
dichiarati nella voce `separator`.

- La linea sta a **0,407 · H** sopra la prima riga di nota.
- Il **fondo** dell'ultima riga del testo (o dell'ultima riga di tabella) deve stare almeno *H* sopra la prima riga di nota.

| Normal | H (pt) | Linea sopra la nota (pt) |
|---|---|---|
| Arial 5 | 5,75 | 2,35 |
| Arial 11 | 12,65 | 5,15 |
| Times New Roman 12 | 13,8 | 5,6 |
| Calibri 11 | 13,43 | 5,47 |
| Arial 16 | 18,4 | 7,5 |

Sostituisce due valori fissi (104 e 178 twip) e la prova sulla linea di base (L-NOTEFLOOR, L-SEPASCENT), tarati su un solo documento.
Evidenza: `sonda347.py` (20 soglie su 20), `sonda348.py` (note di chiusura). Documenti: L4-088 e L5-194 (da B ad A).

Le **note di chiusura** cominciano a distanza *H* dal fondo dell'ultima riga del testo, qualunque sia la loro prima riga (carattere,
interlinea, immagine): sostituisce la legge L7 di T21b, che usava l'altezza della prima riga di nota. Se il testo finisce con una riga
di sole immagini, l'aria che l'interlinea multipla lascia sotto l'immagine non conta. Evidenza: `sonda348.py` (10 su 10),
`sonda699.py` (22 casi di chiusura), `sonda700.py` (54 su 54). Documenti: L3-32, L4-69, L4-70.

## L-NOTEIMAGE — immagini nel testo di una nota (1 gennaio 2027, LibreOffice 26.2.7.3)

Un'immagine in linea (`wp:inline` o VML) dentro una nota, a piè di pagina o di chiusura, segue le regole del testo: sta nella riga, col
fondo sulla linea di base, e la riga diventa alta quanto lei; se non ci sta va a capo; l'interlinea esatta non cresce.

Evidenza: `sonda699.py` (42 casi su 44, prima 0). Documenti: L4-69, L4-70.
**Lacuna:** un paragrafo di nota con una tabulazione e un'immagine non disegna l'immagine (i 2 casi `tab`; nessun documento).

## L-NOTESPLIT — note divise fra due pagine (27 dicembre 2026, LibreOffice 26.2.7.3)

In una sezione a **una colonna**:

1. la riga con il richiamo resta sulla pagina se sotto di lei entra **almeno una riga** della sua nota; altrimenti passa alla pagina
   dopo, con le regole di vedove e orfane;
2. la nota riempie il posto che c'è e il resto apre l'area note della pagina dopo, sotto la sua linea;
3. se una riga ha più richiami, le note prima dell'ultima devono entrare **intere**; solo l'ultima si divide;
4. le righe che precedono il richiamo non aspettano la nota: il paragrafo non si sposta in anticipo;
5. dopo una nota divisa sulla pagina non entra altro testo.

Evidenza: `sonda341.py` (192 casi su 192), `sonda344.py` (192 su 192), `sonda345.py` (29 su 31). Documento: L4-094.
Test: `layout/tests/notes.rs`, `engine/tests/note_continuation.rs` (chiedeva la terza nota intera a pagina 2: LibreOffice non lo fa).
**Lacune:** sezioni a più colonne (restano le regole misurate su 07725); note richiamate dalle celle di tabella, che non si dividono;
un resto di nota più alto della pagina dopo. In L4-094 (pagina 14) una tabella passa alla pagina dopo pur entrando: LibreOffice la
sposta per un richiamo che la segue e che alla fine sta a pagina 15 (`sonda349.py`: senza quel richiamo la tabella resta). Dipende
dall'ordine in cui impagina, non da una misura: non riprodotto.

## L-NOTECUSTOM — il segno scelto dall'autore (31 dicembre 2026)

Sonda `sonda668.py` (LibreOffice 26.2.7.3), testi uguali in 10 casi su 14. Test: `engine/tests/notes.rs`,
`docx-model/tests/footnotes.rs`. Casi reali: L5-110, L6-234.

- Con `w:customMarkFollows` il testo che segue il riferimento, nello stesso tratto, è il segno della nota: sta nel testo e in testa alla
  nota al posto del numero. La nota non conta nella numerazione.
- Se nello stesso tratto non segue niente, la nota prende il suo numero.

**Scelte diverse da LibreOffice:** un segno di più lettere non si raddoppia; `w:customMarkFollows="0"` vale come assente.
