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
| flottante centrata (`tblpXSpec="center"`) | 0 |
| annidata nel testo, ogni modalità | `+h` |
| annidata flottante | 0 (in modalità 15 LibreOffice la mette altrove: non coperto) |

- Il testo sta a `max(margine sinistro della cella, h)` dal centro del filetto. `h` è quello della tabella: il bordo
  delle altre celle non sposta il loro testo.
- Una flottante ignora `w:jc`.
- Una flottante senza `w:horzAnchor` che resta nel testo perché non ha posto accanto sta dove starebbe la flottante:
  `tblpX − h`, e in modalità ≤ 14 anche meno il margine sinistro della prima cella.

## Errata

Sostituisce **L-FILETTO-INSET**, che in modalità 15 spostava solo il testo, cella per cella: anche il filetto si sposta.
Le attese dei test che fissavano il filetto fermo sono corrette sulla base di queste misure. L'a capo (L-FILETTO-RSIDE)
non cambia.
