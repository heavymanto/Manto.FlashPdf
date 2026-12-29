# R-50 — Cornici e righe ad altezza fissa in testate e piè di pagina

Stato: ratificata (29 dic 2026, delega del committente). Sonde `sonda553.py`–`sonda558.py`, LibreOffice 26.2.7.3, documenti con
`w:compatibilityMode` 15. Documento: L5-107.

## L-PARTFRAME: la cornice di un paragrafo (`w:framePr`)

- **Fuori dal flusso**: la cornice non occupa righe della testata, con qualunque `w:wrap` e qualunque ancoraggio. Resta invece nel flusso se
  dopo di essa non c'è nessun paragrafo o tabella, e se è un capolettera.
- **In orizzontale**: `hAnchor="page"` conta dal foglio, ogni altro valore dai margini. `xAlign` allinea la cornice in quell'area, altrimenti
  vale `x`.
- **In verticale**: `vAnchor="text"` conta dalla cima dell'elemento che segue, sopra il suo spazio «prima» (per la parte che lo spazio «dopo»
  precedente non copre già); `page` conta dal foglio; ogni altro valore dai margini. Il fondo non scende sotto il foglio.
- **Larghezza**: quella dichiarata, e il testo va a capo lì, anche a metà parola. Senza `w:w` la cornice è larga quanto il suo testo; con più
  paragrafi, quanto la colonna.
- **Cornici uguali di seguito** sono una sola cornice, con le righe impilate come nella testata.

## L-PARTLINE: l'altezza delle righe

- `exact`: la riga è alta quanto dichiarato, 80% sopra la linea di base e 20% sotto, come nel corpo.
- `atLeast`: lo spazio che manca va sopra il testo.

## Lacune dichiarate

- Il testo del corpo non scansa una cornice alta di testata che scende su di lui (`H_wpage`), e più cornici in fila non allungano la testata.
- Una cornice con altezza `exact` non taglia le righe che non ci stanno: qui restano visibili.
- `yAlign` con ancoraggio `text` è ignorato; le immagini ancorate in una cornice contano in orizzontale dal margine.

Prove: `engine/tests/part_frames.rs`, `engine/tests/framepr_footer.rs`. Sonde: 185 casi su 199 uguali entro 0,3 pt (prima 14 su 40 nella
553 e 24 su 58 nella 554).
