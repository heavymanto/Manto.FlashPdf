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
- ~~In una **cella**, il testo dopo un'immagine da noi va a capo~~: chiusa il 28 dicembre 2026 (R-30).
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

## L-SHAPELINE: forme e gruppi di forme in linea

28 dicembre 2026, LibreOffice 26.2.7.3. Una forma (`wps:wsp`) o un gruppo (`wpg:wgp`) dentro `wp:inline` sta nella riga come
un'immagine in linea:

- occupa la sua misura **più `wp:effectExtent`** dei quattro lati; il disegno comincia dopo i margini di sinistra e di sopra;
- `distT`, `distB`, `distL`, `distR` e lo spessore del bordo non contano;
- la riga segue L-IMGSTRUT: è alta almeno quanto la riga dello stile e l'interlinea multipla lascia sotto il suo eccesso;
- segue l'allineamento del paragrafo e sta a destra del testo che la precede. Il testo che la segue comincia al suo bordo destro.

**Errata a INLINE-WPS (L-IW1)**: le costanti 0,90, 1,95 e 14,50 pt non sono una legge. Le 22 varianti di allora venivano da un
solo documento, tutte con `b="10795"` (17 twip) e interlinea 1,08: 18 era il margine di sotto, 39 il margine più l'eccesso.

Misure: `sonda487` 40/40, `sonda489` 72/72, `sonda488`. Test: `g3_inlinewps.rs`. Caso reale: L5-227 (0,939 → 0,980).

**Lacune**: forma dopo una tabulazione (L5-177), da noi va a capo; forma più bassa della riga seguita da testo, dove LibreOffice
tiene l'altezza dello stile; membri di un gruppo centrato o dopo un testo, che restano a sinistra; celle, testate e piè di pagina.

**Nelle caselle** (1 gennaio 2027): un rettangolo, anche arrotondato, senza testo segue la stessa legge in una casella, nel corpo e nei
piè di pagina: resta nella riga del testo, con le sue sporgenze. Misura: `sonda701.py` 32 su 32. Caso reale: L4-72. Lacune dichiarate:
le forme con testo e gli altri contorni in una casella; il colore preso dal tema (`wps:style`), che lascia il posto ma non disegna.

## L-VMLINLINE: riquadri VML in linea

30 dicembre 2026, LibreOffice 26.2.7.3. Una forma VML con testo che nello stile non dichiara `position` (o dichiara `static`) è un
carattere della riga, nel corpo, nelle testate e nei piè di pagina:

- occupa l'altezza dichiarata, almeno la riga dello stile, e la larghezza dichiarata più 9 pt per lato, come le immagini VML;
- il riquadro comincia 9 pt dopo l'inizio del suo posto; segue l'allineamento del paragrafo e il suo `before`;
- `mso-fit-shape-to-text`, `w10:anchorlock`, riempimento e bordo non cambiano il posto.

La copia VML di una forma con `mc:Choice` non c'entra: decide la `Choice`. Con `position:relative` vale la regola delle ancorate.

Misure: `sonda594.py` (testate e piè di pagina) 0→54 su 78, `sonda595.py` (corpo) 2→13 su 16. Casi reali: L5-132, L5-144, L5-145.
Test: `hf_textbox.rs`, `g3_inlinewps.rs`.

**Lacune**: testo accanto al riquadro in testate e piè di pagina (resta la regola delle ancorate); celle, dove il testo del riquadro
si perde come prima; segno di paragrafo più alto del riquadro; bordo spesso, che in LibreOffice abbassa il testo; testo che non entra,
che LibreOffice nasconde; angoli tondi (0,6 pt).
