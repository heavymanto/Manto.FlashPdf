# R-43 — Altezza della riga con sola immagine

> **Stato: ratificata** (25 dic 2026, delega del committente) · 25 dic 2026 — derivata in black-box (DOCX sintetici →
> LibreOffice 26.8.3.1 → PDF; nessun sorgente LibreOffice letto né tradotto). Serve per: `engine` (`compose.rs`).

## L-IMGSTRUT

Una riga che contiene solo immagini in linea (`wp:inline`):

- è alta almeno quanto la riga singola del carattere dello **stile** del paragrafo; il segno di paragrafo non conta;
- un'immagine più bassa sta in cima alla riga e il vuoto resta sotto;
- con interlinea multipla lascia sotto `(multiplo − 1) × riga singola dello stile`;
- con interlinea sotto il singolo è alta `rapporto × altezza dell'immagine`, mai meno del 50%. Prima era alta zero.

Se sulla riga c'è testo, l'altezza la danno il testo e l'immagine: lo stile non aggiunge nulla.

Misure: sonda122 (144 casi), sonda123 (216), sonda124 (120). Test: `imgline.rs`. Caso reale: L2-024.

## Errata

`imgline.rs` fissava l'eccesso dell'interlinea multipla sul segno di paragrafo (66 twip con un segno di 22 pt). Era
un'estrapolazione: in sonda123 l'eccesso segue lo stile (27 twip a 276 con uno stile Arial 8, qualunque sia il segno).

## Misurato ma non ancora fatto

- Se dopo l'immagine ci sono solo spazi, conta anche il carattere degli spazi, sia per l'altezza minima sia per l'eccesso.
- In una **cella**, il testo dopo un'immagine da noi va a capo; in LibreOffice sta sulla stessa riga.
- Con interlinea sotto il singolo e immagine più bassa della riga, LibreOffice stringe anche il minimo (da 281 a 70 twip
  al 50%), con una curva non lineare.
