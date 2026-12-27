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

## L-IMGNEXT: l'interlinea fra una figura in riga e le righe del suo paragrafo

27 dicembre 2026, LibreOffice 26.2.7.3. Vale nel corpo, quando figure in riga (`wp:inline`) e testo stanno nello stesso paragrafo:

- **multipla sopra 1**: lo spazio in più sta sopra ogni riga tranne la prima, figura o testo che sia. Sotto una figura seguita da
  un'altra riga non si aggiunge niente; prima lo contavamo due volte (mezza riga o una riga di troppo sotto la figura);
- **figura e testo sulla stessa riga**: sotto resta solo la discesa del testo;
- **minima** N: conta l'altezza della riga intera, figura compresa. Una riga più alta di N non riceve altro;
- **sotto 1** (rapporto r): la prima riga del paragrafo è alta `r × altezza`, figura compresa; le successive
  `altezza − (1 − r) × riga singola dello stile`. Prima una riga con figura e testo ignorava la figura (fino a 74 punti);
- **sotto 1 con una figura bassa**: il minimo della riga è `r² × riga singola` (chiude la curva non lineare annotata sopra).

Resta com'era la figura sola nel suo paragrafo, che lascia lo spazio in più sotto di sé.

Evidenza: `sonda425.py` da 40 a 69 su 70, `sonda427.py` da 32 a 55 su 56, `sonda428.py` da 30 a 55 su 56 (i tre casi rimasti,
tutti sotto 1, distano al massimo 0,35 punti). Test: `imgline.rs`. Caso reale: L4-148, pagine 11-15.

**Lacuna:** celle, caselle di testo, intestazioni e piè di pagina non sono stati misurati e restano com'erano.
