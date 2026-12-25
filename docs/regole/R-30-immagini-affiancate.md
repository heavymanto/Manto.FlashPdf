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
- In intestazione e piè di pagina gli spazi fra due immagini occupano la loro larghezza (L4-074: 68 spazi tra i due loghi).

**Lacune dichiarate:** nel corpo uno spazio fra due immagini non occupa la sua larghezza; un'immagine che segue del testo
resta su una riga propria.

Test: `image_row.rs`. Casi reali: L5-202, L5-203, L5-208, L5-231 (da D ad A), L4-074, L6-234.
