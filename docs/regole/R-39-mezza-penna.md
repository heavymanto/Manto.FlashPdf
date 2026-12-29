# R-39 — Mezza penna: dove sta una tabella rispetto al suo bordo

> **Stato: ratificata** (delega permanente del committente del 24 dic 2026) · 25 dic 2026 — derivata in
> black-box (DOCX sintetici → LibreOffice → PDF → misura; nessun sorgente LibreOffice letto né tradotto).
> Sonde: `TMP\confronto\sonde\sonda78.py` … `sonda84.py`. Test: `half_pen.rs`.

## L-HALFPEN

Sia `h` metà dello spessore del **bordo sinistro della prima cella della prima riga** (bordo doppio: tre penne; assente: 0).

**Tutta la tabella** (testo, filetti, sfondi) si sposta di:

| Tabella | Spostamento |
|---|---|
| nel testo, modalità ≥ 15 | `+h` |
| nel testo, modalità ≤ 14 o assente, senza rientro risolto | `−h` |
| nel testo, modalità ≤ 14 o assente, con rientro (diretto o da stile) | `−max(0, h − margine)`: il testo sta esattamente al rientro (`sonda84.py`) |
| centrata o a destra (`w:jc`) | 0 |
| flottante di primo livello, ogni modalità | `−h` |
| flottante con `tblpXSpec` `center`, `left` o `right` | 0 |
| annidata nel testo, ogni modalità | `+h` |
| annidata flottante | 0 (in modalità 15 LibreOffice la mette altrove: non coperto) |

- Il testo sta a `max(margine sinistro della cella, h)` dal centro del filetto. `h` è quello della tabella: il bordo
  delle altre celle non sposta il loro testo.
- Una flottante ignora `w:jc`.
- Una flottante senza `w:horzAnchor` e senza posto accanto segue la riga delle flottanti (L-FLOATWIDE, R-22).

## Errata

Sostituisce **L-FILETTO-INSET**, che in modalità 15 spostava solo il testo, cella per cella: anche il filetto si sposta.
Le attese dei test che fissavano il filetto fermo sono corrette sulla base di queste misure. L'a capo segue
L-CELLROOM (27 dicembre 2026).

## L-CELLROOM — quanto è larga una riga in una cella (27 dicembre 2026, LibreOffice 26.2.7.3)

Siano `ms` e `md` i margini della cella, `hs` e `hd` metà dei bordi sinistro e destro della **prima cella della prima riga** (bordo
proprio, o in mancanza quello esterno della tabella; doppio: tre penne; assente: 0). La larghezza del testo è:

    larghezza della cella − max(ms + max(md, hd), hs + hd)

- Vale per **tutte** le celle della tabella: i bordi della cella misurata, del vicino e quelli interni di tabella non contano.
- Vale in ogni modalità, per le tabelle nel testo, flottanti e annidate.
- Il testo parte a `max(ms, hs)` (L-HALFPEN): un bordo sinistro più largo del margine lo sposta senza restringerlo.

Errata di **L-FILETTO-RSIDE** (`max(ms + md, bordo sinistro/2 + 5)`, solo in modalità 15): il 5 era la metà del bordo destro da mezzo
punto dei documenti di prova.

Evidenza: `sonda320.py` (42 su 42), `sonda321.py` (24 su 24), `sonda323.py` (56 su 56), `sonda324.py` (13 su 13), `sonda325.py` (10 su 10).
Documenti: L4-105 da C a B, L4-162, L5-229. Test: `engine/tests/filetto_rside.rs`.
**Lacuna:** le celle ruotate usano ancora i soli margini.
