# R-45 — Oggetti ancorati «sopra e sotto» a fondo pagina

> **Stato: ratificata** (27 dic 2026, delega del committente) · derivata in black-box (DOCX sintetici → LibreOffice 26.2.7.3 → PDF;
> nessun sorgente LibreOffice letto né tradotto). Serve per: `layout` (`document.rs`), `engine` (`compose.rs`).

Riguarda immagini e caselle con `wp:wrapTopAndBottom` e posizione verticale relativa al paragrafo. `fondo` è la fine dell'area di
testo; il **posto più basso** di un oggetto è `fondo − altezza`.

## L-SEATUP

Un oggetto che uscirebbe dalla pagina sale al suo posto più basso, se il paragrafo ancora può restare sopra:

- ancora con testo: la prima riga deve finire entro quel punto;
- ancora vuota: basta che il paragrafo cominci prima di quel punto. Il segno di paragrafo non chiede spazio sotto l'oggetto.

## L-ANCHORNEXT

Se il posto più basso non va bene, o se le righe spinte sotto l'immagine non lasciano spazio all'ancora, **tutto il paragrafo ancora**
passa alla pagina dopo con la sua immagine. Il testo che precede resta dov'era. Su una pagina nuova l'immagine non sale mai sopra
l'area di testo: uno scostamento negativo vale zero.

## L-KEEPPICTURE

Quando l'ancora passa alla pagina dopo, il paragrafo che la precede (P) e i titoli legati a P (`w:keepNext`) la seguono solo se il posto
più basso dell'immagine taglia la **prima riga** di P: titolo che finisce sopra quel punto, prima riga di P che finisce sotto. In ogni
altro caso restano.

## L-TWOREGIONS

Il testo passa sotto **tutti** gli oggetti della sua ancora, non solo sotto il primo. Una riga spinta due volte non prende la parte in
più dell'interlinea multipla (quella spinta una volta la prende, L-FLOATLEAD).

## Evidenza

`sonda326.py` (tutti i casi `tb` salvo `lungo28`), `sonda327.py` (48 casi), `sonda328.py` (92 su 92), `sonda329.py` (48 su 48).
Documento: L6-233, da 34 a 35 pagine come il riferimento. Test: `engine/tests/img_wrap_axes.rs`.

## Lacune

- Testo ai lati (`wrapSquare`): anche lì LibreOffice alza l'immagine al posto più basso e il testo le gira attorno; da noi le righe sono
  già spezzate quando si conosce la pagina.
- `wrapNone` a fondo pagina.
- Paragrafo ancora di cinque righe di cui una sola va alla pagina dopo (`lungo28`): noi ne portiamo due.
- Caselle senza posto valido: restano dove sono dichiarate.
- L-KEEPPICTURE è misurata solo con P subito prima dell'ancora e il titolo subito prima di P.

## L-ANCHORLEAD: l'oggetto parte sopra lo spazio prima

Misura del 27 dicembre 2026, LibreOffice 26.2.7.3. L'origine verticale di una figura o di una casella ancorata al proprio
paragrafo è il fondo del paragrafo precedente **più il suo `after`** (la cima dell'area in testa al documento, il fondo della
tabella dopo una tabella). Il `before` del paragrafo d'ancora e il suo bordo superiore, con la distanza, stanno **sotto**
quell'origine: spostano il testo, non l'oggetto. In testa a pagina `before` è già soppresso e non cambia nulla.

- Vale con ogni compatibilità (15, 14, assente, `doNotUseHTMLParagraphAutoSpacing`) e per ogni scorrimento del testo.
- Con lo scorrimento sopra e sotto il testo riparte dal fondo dell'oggetto più quello stesso spazio.
- Corregge la lettura precedente («la cima della prima riga»), presa su casi senza `before`.

Evidenza: `sonda414.py` 84/84, `sonda415.py` 80/84. Test: `anchor_lead.rs`. Casi reali: L5-188, L5-189, L5-190, L5-229.

**Lacune:** dopo una tabella il testo del paragrafo d'ancora di una casella non scorre attorno ad essa (i 4 casi mancanti);
senza `settings.xml` LibreOffice somma `after` e `before`, noi prendiamo il maggiore; le forme VML disegnate non sono misurate.

## L-ANCHORNEXT vale anche per i riquadri (31 dicembre 2026)

Misura: `sonda660.py` (LibreOffice 26.2.7.3), 51 su 58. Test: `engine/tests/wps_wrap.rs`. Caso reale: L6-113.

Un riquadro ancorato al paragrafo e senza posto sotto di sé porta il paragrafo alla pagina (o alla colonna) dopo, come un'immagine. Le
righe che lo precedono restano. Prima venivano spinte sotto il fondo della pagina e una andava persa.

**Lacune:** un riquadro che entra solo salendo, con il testo ai lati (i 4 casi `s_sq`); le righe spinte sotto un riquadro salito, a cui
manca una riga (i 3 casi `_8_60_0`).

## L-IMGVALIGN — l'allineamento verticale di un'immagine (31 dicembre 2026)

Misura: `sonda663.py` (LibreOffice 26.2.7.3). Test: `engine/tests/image_valign.rs`.

`top`, `center` e `bottom` contano l'altezza dell'immagine: sul foglio con `page`, sul testo della pagina con `margin`, sulle righe del
paragrafo d'ancora con `paragraph`. Il testo scorre attorno come con uno scostamento uguale. Prima l'altezza era ignorata e un'immagine
in basso usciva dalla pagina.

**Lacune:** `line`, `topMargin` e `bottomMargin`; `paragraph` con `center` o `bottom` e scorrimento sopra e sotto; `page` con `top` e
scorrimento sopra e sotto quando le righe già messe vanno spinte tutte.
