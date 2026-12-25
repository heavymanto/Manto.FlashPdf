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

## L-PBDRSIDE — i lati (25 dicembre 2026)

1. Il lato sinistro sta fuori dal testo: dal limite sinistro del paragrafo a `w:space` c'è vuoto, poi il filo. Il
   lato destro è simmetrico. Il testo non si sposta e non va a capo prima.
2. Il limite sinistro è il minore tra rientro e prima riga, anche se il paragrafo ha una riga sola.
3. I fili vanno dal bordo esterno alto al bordo esterno basso; dentro uno stesso riquadro non si interrompono,
   nemmeno nello spazio fra i paragrafi. Se ci sono i lati, le linee alta e bassa arrivano al loro bordo esterno.
4. Per stare nello stesso riquadro devono essere uguali anche i lati.

## L-PARASHD — lo sfondo (25 dicembre 2026)

1. Lo sfondo copre il riquadro fino al bordo esterno dei fili. `before` e `after` restano scoperti.
2. Se il paragrafo sopra ha lo stesso colore, il sotto riempie anche lo spazio fra i due, a qualsiasi rientro.
   Con colori diversi lo spazio resta bianco, anche nello stesso riquadro.
3. Un lato solo, senza linea alta o bassa e senza un vicino di riquadro, non allarga lo sfondo.
4. Lo sfondo si disegna prima di tutto il resto. Un `fill` automatico diretto toglie quello dello stile;
   `w:val="nil"` no.
5. Il testo di colore automatico è bianco su un fondo scuro, con la stessa soglia delle celle (L-AUTOCONTRAST).

Evidenza: `sonda140.py` (63 casi), `sonda141.py` (23 coppie), `sonda142.py` (tagli di pagina), 17 colori.
Test: `engine/tests/para_box.rs`.

**Lacune dichiarate:** bordi laterali e sfondo valgono nel corpo del documento, non dentro note, celle,
riquadri di testo e testatine; un paragrafo **tagliato** dalla pagina non si chiude in fondo e non riapre il bordo
alto (LibreOffice sì, e il bordo occupa spazio); `w:between` non è letto e i suoi paragrafi si uniscono
senza linea in mezzo; un
bordo `nil` con `w:space` occupa spazio in LibreOffice, da noi no; il bordo inferiore non conta nella
capienza della pagina.

Test: `pbdr_box.rs`. Casi reali: L1-018, L4-136, L4-111, L4-089, L4-090, L4-094.
