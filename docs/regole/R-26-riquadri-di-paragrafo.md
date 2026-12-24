# R-26 — Riquadri di paragrafo

> **Stato: ratificata** (24 dic 2026, delega del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici → LibreOffice 26.8.3.1 → PDF →
> `pdftotext -bbox` e raster; nessun sorgente LibreOffice letto né tradotto), confermata sui riferimenti G3
> (26.2.7.3). Serve per: `layout` (`document.rs`). Sonda: `TMP\confronto\sonde\sonda43.py`, `casi43b.py`.

## L-PBDRBOX

1. Due paragrafi vicini stanno nello **stesso riquadro** quando hanno gli stessi bordi (stile, spessore,
   colore; la distanza `w:space` non conta) e la stessa larghezza: stesso limite sinistro (il minore tra
   rientro e prima riga) e stesso rientro destro. Tra i due non c'è linea né spazio dei bordi; la distanza
   fra paragrafi (`before`/`after`) resta.
2. Il bordo superiore si disegna: il suo filo alto sta a `w:space + spessore` sopra il riquadro della prima
   riga, sotto l'eventuale `before`.
3. In cima alla pagina il bordo superiore occupa comunque il suo spazio.
4. Un riquadro tagliato dalla pagina si chiude in fondo e si riapre in cima alla successiva.

**Lacune dichiarate:** i lati sinistro e destro non si disegnano e non allargano le linee (serve portarli
negli stili risolti: interfaccia da concordare); `w:between` non è letto e i suoi paragrafi si uniscono
senza linea in mezzo; un paragrafo di una sola riga con `w:firstLine` risulta più stretto del suo riquadro; un
bordo `nil` con `w:space` occupa spazio in LibreOffice, da noi no; il bordo inferiore non conta nella
capienza della pagina.

Test: `pbdr_box.rs`. Casi reali: L1-018, L4-136, L4-111, L4-089, L4-090, L4-094.
