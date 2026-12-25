# R-35 — Retini di sfondo delle celle (L-SHDPCT)

**Misura:** LibreOffice 26.8.3.1, black-box, sonda `s66` (18 retini × 4 coppie di colori).

Un retino (`w:shd` con `w:val` diverso da `clear` e `solid`) diventa un colore uniforme: `w:color` mescolato a `w:fill` nella percentuale dichiarata.

- `pct12`, `pct37`, `pct62` e `pct87` valgono 12,5, 37,5, 62,5 e 87,5; gli altri `pctNN` valgono NN.
- Righe e incroci (`…Stripe`, `…Cross`) valgono un terzo.
- `auto` è nero per il retino e bianco per lo sfondo.
- Ogni componente si arrotonda per difetto.

**Lacuna dichiarata:** i retini negli stili condizionali di tabella usano ancora solo `w:fill`.

## Lo sfondo di un tratto di testo (L-RUNSHD, 25 dic 2026)

> Ratificata (delega permanente del committente del 24 dic 2026). Black-box, sonda `sonda116.py` (18 casi). Test: `highlight.rs`.

Un `w:shd` nelle proprietà di un tratto dipinge lo stesso riquadro di `w:highlight`, con il colore delle regole qui sopra (`solid` = `w:color`).

- Allo stesso livello vince `w:highlight`; `none` non conta.
- Un valore diretto vince su quello dello stile, qualunque dei due elementi lo porti.

**Lacune dichiarate:** un `w:fill="auto"` diretto dovrebbe spegnere lo sfondo dello stile; negli stili i retini usano solo `w:fill`.
