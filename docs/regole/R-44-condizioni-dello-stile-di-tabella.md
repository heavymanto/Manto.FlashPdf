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
**Lacune:** il corpo (`w:sz`), il font e le altre proprietà della condizione non sono letti (L4-161); i colori di sfondo seguono
ancora la legge L-SHD-SET, che dà alla sola riga di una tabella la condizione dell'ultima.
