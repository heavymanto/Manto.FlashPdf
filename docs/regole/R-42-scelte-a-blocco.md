# R-42 — Le scelte che racchiudono un paragrafo (L-CHOICEBLOCK)

> **Stato: ratificata** (delega permanente del committente del 24 dic 2026) · 25 dic 2026 — derivata in
> black-box (DOCX sintetici → LibreOffice → PDF → misura; nessun sorgente LibreOffice letto né tradotto).
> Sonde: `TMP\confronto\sonde\sonda116.py` e `sonda117.py`. Test: `choice_control.rs`.

Un controllo `w:sdt` con `w:dropDownList` o `w:comboBox` il cui contenuto è un **paragrafo intero** perde tutte le proprietà
dei suoi tratti: carattere, corpo, grassetto, corsivo, colore, sottolineato, maiuscole, evidenziazione e stile di carattere.
Resta ciò che viene dallo stile del paragrafo.

- Vale per tutti i tratti del paragrafo, con o senza `w:showingPlcHdr`; il `w:rPr` del controllo non conta.
- Lo stesso controllo **dentro** un paragrafo conserva le proprietà.
- Date, testo semplice e testo formattato le conservano sempre.

Casi reali: L4-083 (40 tendine), L4-085, L4-104, L5-229, L5-232.

**Non misurato:** una scelta attorno a una cella o a una riga (non toccata), o a più paragrafi (trattata allo stesso modo).
