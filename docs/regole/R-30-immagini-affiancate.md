# R-30 — Immagini in riga affiancate

> **Stato: ratificata** (24 dic 2026, delega del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici → LibreOffice 26.8.3.1 → PDF →
> posizione delle immagini; nessun sorgente LibreOffice letto né tradotto). Serve per: `engine`
> (`compose.rs`, `align.rs`). Sonda: `TMP\confronto\sonde\sonda60.py`.

## L-IMGROW

- Le immagini `wp:inline` consecutive di un paragrafo stanno sulla stessa riga, con il fondo sulla linea di
  base, finché la somma delle larghezze non supera la larghezza della riga (9906 su 9906 sì, 9920 no).
- L'altezza della riga è quella dell'immagine più alta; `w:jc` sposta la fila intera.
- `distL` e `distR` non occupano spazio.

- In una cella l'interlinea sotto l'immagine è quella risolta con lo stile di tabella, come per il testo (L2-039).
  Con `docDefaults` a 276 e stile a 240 LibreOffice lascia 0,3 pt sotto l'immagine, come con 240 e 240, non 2,0 pt; con lo stile
  a 360 ne lascia 6,4 (sonda82). `cell_images.rs` fissava un valore calcolato con i `docDefaults`: corretto.
- In intestazione e piè di pagina gli spazi fra due immagini occupano la loro larghezza (L4-074: 68 spazi tra i due loghi).

## L-IMGAFTER

Un'immagine in riga che segue del testo resta sulla stessa riga se entra nello spazio rimasto a destra: parte dove finisce il
testo, spazi finali compresi, e poggia sulla sua linea di base. La riga cresce se l'immagine è più alta del testo. Se non entra
apre una riga propria. Vale in una cella e, dal 27 dicembre 2026 (LibreOffice 26.2.7.3), nel corpo del documento:

- `w:jc` centra o porta a destra testo e immagine insieme, spazi compresi;
- se prima dell'immagine ci sono **solo spazi** la riga è alta come con l'immagine da sola;
- il testo che segue l'immagine continua sulla stessa riga.

Riferimenti: L4-086 pagina 5, icona a 126,15 pt e base a 253,3 (noi 126,15 e 253,35); L4-087 pagina 4; L5-224 pagina 6.
Evidenza nel corpo: `sonda392.py`, da 27 a 97 casi su 104.

**Lacune dichiarate:** un'immagine che non entra, seguita da
altro testo o con interlinea sopra 1, resta da 1,8 a 2,5 pt fuori posto; accanto a una figura flottante e per le immagini di un
gruppo VML (L5-187, dove la riga appartiene al gruppo intero) tutto resta com'era.

Test: `image_row.rs`. Casi reali: L5-202, L5-203, L5-208, L5-231 (da D ad A), L4-074, L6-234.

## L-IMGFLOW

Testo, spazi e immagini in riga dello stesso paragrafo formano **una sola fila** (27 dicembre 2026, LibreOffice 26.2.7.3):

- ogni elemento occupa la propria larghezza, anche gli spazi fra due immagini;
- `w:jc` centra o porta a destra la fila intera: le immagini si spostano insieme al testo, anche a quello che le segue;
- un'immagine può seguire un testo che a sua volta segue un'altra immagine;
- la riga ha la discesa del testo se contiene del testo, altrimenti quella delle immagini.

**Errata di L-IMGAFTER:** la prima versione univa l'immagine al testo, ma con altro testo dopo l'immagine non la spostava con
`w:jc`. In L6-234 le coppie di figure centrate finivano da 46 a 80 punti a sinistra. La sonda di allora non aveva quel caso.

Evidenza: `sonda410.py`, da 12 a 47 casi su 51. Test: `image_row.rs`. Caso reale: L6-234 (pagine 19, 20, 30, 31, 41).

**Lacuna:** gli spazi in fondo alla riga, dopo l'ultima immagine, in LibreOffice contano come uno solo nel centrare; da noi non
contano (1,5 punti al centro, 3 a destra).

## L-IMGLABEL — il numero d'elenco accanto a un'immagine (28 dicembre 2026, LibreOffice 26.2.7.3)

In un paragrafo d'elenco che comincia con un'immagine in linea il numero sta **sulla linea di base dell'immagine** e conta come un testo
accanto a lei: la riga scende della sua discesa e l'interlinea multipla si calcola sul suo corpo. Il testo che segue l'immagine resta sulla
stessa riga (L-IMGLINE). Prima il numero di un paragrafo con la sola immagine andava perso e il testo dopo l'immagine andava a capo.

Evidenza: `sonda491.py`, da 35 a 79 casi su 90. Documento: L6-81. Test: `engine/tests/imgline.rs`.
Lacune: immagine più bassa del testo in un run senza corpo proprio (la riga di LibreOffice scende di più); celle, testate e piè di pagina.

## Nelle celle (28 dicembre 2026, LibreOffice 26.2.7.3)

In una cella immagini e testo dello stesso paragrafo stanno sulla stessa riga come nel corpo: le leggi L-IMGROW, L-IMGFLOW,
L-IMGLINE, L-IMGAFTER e quelle dell'interlinea di R-43 valgono senza differenze. Prima il testo dopo un'immagine andava a capo e
due immagini vicine finivano una sotto l'altra.
Evidenza: `sonda498.py`, da 6 a 45 casi su 47. Documenti: L2-024, L4-086, L4-087. Test: `engine/tests/cell_images.rs`.
**Lacune:** un'immagine più bassa del testo in un run senza corpo proprio, come nel corpo; una parola senza spazi dopo
un'immagine, che LibreOffice spezza al bordo; caselle di testo non misurate.

## L-IMGJUST — righe giustificate con immagini (28 dicembre 2026, LibreOffice 26.2.7.3)

In una riga giustificata con immagini e testo, nel corpo e nelle celle:

1. lo spazio da dividere è la larghezza della riga meno i testi e meno le immagini; tutti gli spazi della riga ne prendono la stessa
   parte, anche quello che tocca un'immagine (l'immagine vale come una lettera);
2. ogni immagine, e il testo che la segue, si sposta di quanto si è allargato il testo prima;
3. se il testo entra solo stringendo gli spazi, contano quelli di tutta la riga (L-COMPR-LAST) e la riga si stringe fino al margine.

Prima le immagini restavano al posto naturale: coprivano la parola davanti e la riga finiva prima del margine.
Evidenza: `sonda501.py`, da 30 a 46 casi su 52. Documenti: L4-125, L4-131. Test: `engine/tests/cell_images.rs`.
**Lacune:** `w:jc="distribute"`; lo spazio a inizio paragrafo, che LibreOffice allarga anche lui; pochi twip quando gli spazi stanno
in run diversi.

## L-HFIMGTEXT — testate e piè di pagina (29 dicembre 2026, LibreOffice 26.2.7.3)

Nelle testate e nei piè di pagina immagini in linea e testo dello stesso paragrafo stanno sulla stessa riga, con le leggi del corpo e
delle celle (L-IMGROW, L-IMGFLOW, L-IMGLINE, L-IMGAFTER e l'interlinea di R-43). Prima ogni pezzo aveva la sua riga.

Evidenza: `sonda527.py`, da 5 a 67 casi su 74. Documento: L4-129. Test: `engine/tests/header_image_text.rs`.
**Lacune:** interlinea `atLeast` più alta dell'immagine e `exact` (la riga di LibreOffice scende o sale tutta); immagine più bassa del
testo in un run senza corpo proprio, come nel corpo. I paragrafi con note o oggetti ancorati tengono le righe separate di prima: non
misurati. Con le tabulazioni vale L-HFTABIMG.

## L-IMGDIST — distanze laterali (29 dicembre 2026, LibreOffice 26.2.7.3)

`distL` e `distR` di un'immagine in linea **non occupano spazio** accanto al testo, nel corpo, nelle celle e nelle testate: il testo
comincia al bordo dell'immagine e un paragrafo centrato conta solo la larghezza dell'immagine. Vale anche per le immagini VML, che non
dichiarano distanze e ne ricevevano 9 pt per lato.

Evidenza: `sonda529.py`, da 12 a 30 casi su 36 (gli altri 6 sono allineati a destra e distano 0,2 pt). Test: `engine/tests/imgline.rs`.

## L-CELLCLIP — immagini più grandi della cella (29 dicembre 2026, LibreOffice 26.2.7.3)

Un'immagine in linea si vede **solo dentro il riquadro della sua cella**, margini compresi: quello che esce a destra o a sinistra (rientro
negativo) è tagliato. Posizione e dimensione non cambiano, e nemmeno l'altezza della riga. Se la riga ha altezza `exact` è tagliata
anche in basso, al fondo della riga. In una tabella annidata vale la cella interna. Prima l'immagine usciva dalla tabella.

Evidenza: `sonda531.py`, da 3 a 39 casi su 39. Documento: L4-114 pag. 7, segnalato dall'utente. Test: `engine/tests/cell_images.rs`.
**Lacuna:** tabelle nelle testate e nei piè di pagina, immagini ancorate.

## L-HFTABIMG — immagini alle tabulazioni di testate e piè di pagina (29 dicembre 2026, LibreOffice 26.2.7.3)

In una testata o in un piè di pagina le immagini in linea stanno alle fermate **come le parole**. Tra due tabulazioni testi e immagini
formano un solo blocco: comincia a una fermata sinistra, sta a cavallo di una centrata, finisce a una destra, anche se questa è poco oltre
il margine. L'altezza della riga segue L-IMGROW e L-IMGLINE. Se dopo l'ultima fermata dichiarata non c'è più posto prima del margine, la
tabulazione va a capo con quello che segue in `compatibilityMode` 15; nelle modalità precedenti, o senza, resta sulla riga anche oltre il
margine. Prima ogni immagine aveva la sua riga, al margine sinistro.

Evidenza: `sonda530.py`, da 16 a 52 casi su 93; con fermate dichiarate 36 testate e piè su 37; `sonda532.py`, 22 su 48 (18 testate su 24; gli altri casi sono nelle lacune). Documento: L4-71
(0,606 → 0,992). Test:
`engine/tests/header_image_text.rs`.
**Lacune:** blocchi che non entrano nella riga (LibreOffice manda a capo l'ultimo, noi teniamo le righe separate di prima); paragrafi
allineati al centro o a destra; la griglia senza fermate dichiarate, 709 contro 720 twip; nel corpo, immagini a fermate centrate, immagine e
testo nello stesso blocco, tabulazione finale oltre il margine in modalità 15 (anche nelle testate di solo testo).

## L-VMLAFTER — lo spazio sotto un'immagine VML in linea (29 dicembre 2026, LibreOffice 26.2.7.3)

Da L4-129. Un'immagine VML in linea (`v:shape` con `v:imagedata`, dentro `w:pict` o `w:object`) tiene sotto di sé il `w:after` che il suo
paragrafo **dichiara direttamente**: l'immagine sta in cima al proprio riquadro e il testo accanto scende di quella distanza. Lo spazio
dopo il paragrafo resta com'è, quindi il paragrafo seguente scende del doppio. Vale nel corpo, nelle celle, nelle testate, dentro un
collegamento e con ogni interlinea.

Non contano: `w:before`; la spaziatura che viene da uno stile o dai valori predefiniti; i membri di un gruppo VML; le immagini `w:drawing`.
Non dipende dalla presenza di `v:shapetype` (prima ipotesi, smentita da `sonda539.py`).

Evidenza: `sonda540.py` (67 casi uguali su 80, controllando anche la posizione dell'immagine), `sonda541.py` (34 su 34) e `sonda541c.py`
per le celle (8 su 8; prima della correzione 2). Test: `engine/tests/vml_image_space.rs`.

**Lacune:** con la spaziatura automatica (`w:beforeAutospacing`, `w:afterAutospacing`) LibreOffice mette i 14 pt sotto l'immagine e non
sopra, qui il contrario: nel corpo il testo torna, l'immagine no, e nelle testate mancano. `w:contextualSpacing` nelle testate non è
applicato. Un'immagine sola, più bassa del segno di paragrafo, in una testata: LibreOffice non conta l'altezza del segno (3,3 pt).
