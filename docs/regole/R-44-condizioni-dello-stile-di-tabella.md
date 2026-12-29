# R-44 — Condizioni dello stile di tabella (26 dicembre 2026, LibreOffice 26.2.7.3)

## L-CONDORDER — chi vince fra riga, colonna e bande

Quando più condizioni `w:tblStylePr` coprono la stessa cella, **ogni proprietà del testo** viene dalla prima che la dichiara:

1. prima riga o ultima riga;
2. prima colonna o ultima colonna;
3. banda verticale;
4. banda orizzontale.

Una proprietà spenta (`w:b w:val="0"`) è una dichiarazione come le altre. Contano solo le condizioni accese da `w:tblLook`:

- le bande orizzontali saltano la prima e l'ultima riga **accese**, quelle verticali la prima e l'ultima colonna **accese**, anche se lo
  stile lì non dichiara nulla;
- l'alternanza comincia da `band1` subito dopo la prima riga (o colonna) accesa;
- l'unica riga di una tabella non è mai la sua ultima riga, e così l'unica colonna.

Lo stile di paragrafo, quello di carattere e le proprietà dirette vincono sulla condizione, come prima.

Errata della nota C5b, che dava ragione alla colonna contro la riga e non leggeva le bande verticali, il corsivo e le maiuscole.

Evidenza: `sonda306.py` (150 coppie di condizioni, tutte uguali salvo il corpo) e `sonda307.py` (200 tabelle a caso su 200).
Documento: L4-110, da C ad A. Test: `cond_priority.rs`.
**Lacune:** della condizione si leggono grassetto, corsivo, maiuscole, colore, corpo e carattere (L-TBLSTYLETEXT), non le altre proprietà
(L4-161); i colori di sfondo seguono
ancora la legge L-SHD-SET, che dà alla sola riga di una tabella la condizione dell'ultima.

## L-TBLSTYLETEXT — il testo dello stile di tabella (28 dicembre 2026, LibreOffice 26.2.7.3)

Il `w:rPr` dello stile di tabella vale per il testo di tutte le celle: corpo, carattere, grassetto, corsivo, maiuscole, colore, spaziatura.
L'ordine, dal più debole: valori predefiniti del documento, **stile di tabella**, condizioni (L-CONDORDER), stile di paragrafo (`Normal`
compreso), stile di carattere, proprietà dirette. Vale anche per il segno di paragrafo e per il corpo da cui dipende lo spazio
sotto l'ultima riga di una cella (L-CELLTAIL, R-02).

Contano solo le dichiarazioni dello stile nominato da `w:tblStyle`:

- non quelle dello stile da cui deriva (`w:basedOn`);
- non quelle dello stile di tabella predefinito, se la tabella non nomina nessuno stile;
- nessuna, se lo stile non ha `w:name` (L4-076, L5-172);
- una tabella annidata senza stile non prende quello della tabella che la contiene.

Evidenza: `sonda442.py` (43 su 45), `sonda443.py` (33 su 35), `sonda444.py` (49 su 62), `sonda445.py` (27 su 28); i casi mancanti sono tutti la prima
lacuna. Documenti: L2-027 da B ad A, L2-050. Test: `table_style_text.rs`.

**L-NORMALSIZE (29 dic 2026, da L2-19):** se le impostazioni non dichiarano `overrideTableStyleFontSizeAndJustification` a 1 (assente o 0), e
`Normal` dichiara proprio 11 o 12 punti, nelle celle di una tabella che nomina uno stile il corpo di `Normal` non conta: vale
quello dello stile di tabella, altrimenti quello di docDefaults, altrimenti 10 punti. Non cambia nulla per ogni altro corpo di
`Normal` (anche 11,5), per gli stili di paragrafo derivati da `Normal`, per le tabelle senza stile e per il corpo scritto sul testo.
Il modo di compatibilità non conta. Evidenza: `sonda525.py` (da 67 a 91 casi uguali su 91). Test: `table_style_text.rs`.

**Lacune:** lo stesso con lo stile di carattere predefinito a 12 punti.
