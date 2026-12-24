# R-35 — Retini di sfondo delle celle (L-SHDPCT)

**Misura:** LibreOffice 26.8.3.1, black-box, sonda `s66` (18 retini × 4 coppie di colori).

Un retino (`w:shd` con `w:val` diverso da `clear` e `solid`) diventa un colore uniforme: `w:color` mescolato a `w:fill` nella percentuale dichiarata.

- `pct12`, `pct37`, `pct62` e `pct87` valgono 12,5, 37,5, 62,5 e 87,5; gli altri `pctNN` valgono NN.
- Righe e incroci (`…Stripe`, `…Cross`) valgono un terzo.
- `auto` è nero per il retino e bianco per lo sfondo.
- Ogni componente si arrotonda per difetto.

**Lacuna dichiarata:** i retini negli stili condizionali di tabella usano ancora solo `w:fill`.
