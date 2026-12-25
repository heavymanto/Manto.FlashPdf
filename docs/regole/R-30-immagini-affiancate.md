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

In una cella, un'immagine in riga che segue del testo resta sulla stessa riga se entra nello spazio rimasto a destra: parte dove
finisce il testo, spazi finali compresi, e poggia sulla sua linea di base. La riga cresce se l'immagine è più alta del testo.
Se non entra apre una riga propria.

- Riferimento: L4-086 pagina 5, icona a 126,15 pt e base a 253,3 (noi 126,15 e 253,35); L4-087 pagina 4.
- Valgono solo gli allineamenti a sinistra e giustificato; centrato, a destra e corpo del documento non sono misurati.

**Lacune dichiarate:** nel corpo uno spazio fra due immagini non occupa la sua larghezza e un'immagine che segue del testo
resta su una riga propria.

Test: `image_row.rs`. Casi reali: L5-202, L5-203, L5-208, L5-231 (da D ad A), L4-074, L6-234.
