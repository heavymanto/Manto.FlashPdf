# R-36 — Colore automatico del testo (L-AUTOCOLOR)

**Misura:** LibreOffice 26.8.3.1, black-box, sui documenti L5-214, L5-216 (stile) e L4-074 (testo diretto).

`w:color w:val="auto"` in uno stile è una dichiarazione vera: annulla il colore ereditato dallo stile padre. Il testo torna automatico, cioè nero, o bianco su sfondo scuro.


**L-AUTOCOLOR, testo diretto.** `w:color w:val="auto"` scritto sul testo toglie il colore dello stile di paragrafo e di quello di carattere (30 documenti del corpus su 30, `TMP\confronto\sonde\auto_diretto.py`): il testo torna nero, o bianco su sfondo scuro.
