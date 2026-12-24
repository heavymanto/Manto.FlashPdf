# R-36 — Colore automatico del testo (L-AUTOCOLOR)

**Misura:** LibreOffice 26.8.3.1, black-box, sui documenti L5-214, L5-216 (stile) e L4-074 (testo diretto).

`w:color w:val="auto"` in uno stile è una dichiarazione vera: annulla il colore ereditato dallo stile padre. Il testo torna automatico, cioè nero, o bianco su sfondo scuro.

**Lacuna dichiarata:** lo stesso valore scritto direttamente sul testo (L4-074) è ancora ignorato: serve un campo nuovo nell'interfaccia I-02.
