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
5. Nelle voci di elenco il limite sinistro è il segno: conta la sporgenza del livello di numerazione quando il paragrafo non
   ne dichiara una (26 dicembre 2026, LibreOffice 26.2.7.3, `sonda201.py`, 24 casi). Documento: L4-111.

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

**Lacune dichiarate:** bordi laterali e sfondo valgono nel corpo del documento e nelle celle (L-CELLBOX), non dentro note,
riquadri di testo e testatine; un paragrafo **tagliato** dalla pagina non si chiude in fondo e non riapre il bordo
alto (LibreOffice sì, e il bordo occupa spazio); per `w:between` vedi L-PBDRBETWEEN; un
bordo `nil` con `w:space` occupa spazio in LibreOffice, da noi no; il bordo inferiore non conta nella
capienza della pagina.

Test: `pbdr_box.rs`. Casi reali: L1-018, L4-136, L4-111, L4-089, L4-090, L4-094.

## L-PBDRBETWEEN — `w:between` dichiarato (26 dicembre 2026)

Vale quando `w:between` è scritto, anche `nil` o `none`:

1. fra due vicini che lo dichiarano entrambi resta solo la `w:space` del bordo inferiore di chi sta sopra, senza
   spessore, anche se i bordi dei due sono diversi o tutti nulli; il bordo alto non occupa spazio, nemmeno in cima
   alla pagina;
2. se lo dichiara uno solo dei due, i riquadri sono separati.

Evidenza: `sonda168.py`, `sonda168b.py`. Documenti: L4-089, L4-090 (da C a B). Test: `engine/tests/para_box.rs`.

**Scelta diversa dal riferimento, voluta:** accanto a un vicino senza bordi LibreOffice non disegna le linee alta e
bassa del riquadro; il documento le dichiara e da noi si vedono.
**Estensione (27 dicembre 2026), `w:between` ereditato** da uno stile o dai valori predefiniti (tipico dei documenti
esportati da Google Docs). Conta così, per ogni coppia di vicini:

| Chi sta sopra | Chi sta sotto | Riquadri |
|---|---|---|
| non lo ha | non lo scrive (anche se lo eredita) | uno solo (L-PBDRBOX) |
| non lo ha | lo scrive | separati |
| lo scrive o lo eredita | lo scrive | aperti: solo la `w:space` del bordo inferiore di chi sta sopra |
| lo scrive o lo eredita | non lo scrive (anche se lo eredita) | separati, ciascuno con i propri bordi |

Uno stile più vicino al paragrafo, con un suo `w:pBdr` senza `w:between`, non cancella quello ereditato. Evidenza:
`sonda435.py`, `sonda436.py`. Documento: L4-106.

**Lacune:** un `w:between` vero (`single`…) scritto dal paragrafo non si disegna e il suo spazio (`w:space` più
spessore) non si conta: nel corpus non c'è. Nelle celle di tabella non è stato misurato: vi applichiamo la tabella qui sopra. Prima riga della tabella: se un terzo paragrafo lo scrive subito sotto chi lo eredita, LibreOffice separa anche i primi due; noi no.

## L-CELLBOX — riquadri dentro le celle (29 dicembre 2026, LibreOffice 26.2.7.3)

In una cella valgono le stesse leggi del corpo: L-PBDRBOX, L-PBDRSIDE e L-PARASHD. Prima si contava solo lo spazio del bordo inferiore
fra due paragrafi e non si disegnava niente.

1. Il bordo alto e quello basso occupano `w:space + spessore` anche contro i bordi della cella: il primo paragrafo scende, l'ultimo
   allunga la riga. Con `w:vAlign` si centra il contenuto, bordi compresi.
2. Tra due paragrafi resta fuori dal riquadro il maggiore fra `after` e `before`; due riquadri uguali e vicini ne formano uno solo.
3. I lati stanno fuori dal testo, nel margine della cella: il testo non si sposta e non va a capo prima.
4. Lo sfondo del paragrafo sta sopra quello della cella e decide lui il colore del testo automatico.

Evidenza: `sonda535.py`, da 0 a 44 casi su 45 (nell'ultimo i lati sono spezzati in altri punti, il disegno è lo stesso). Test:
`engine/tests/cell_box.rs`. Documenti: L4-91, L5-60.
**Lacune:** riquadri nelle tabelle di testate e piè di pagina (lo spazio si conta, i fili non si disegnano) e nelle celle con testo ruotato;
due paragrafi di uno stile con `w:contextualSpacing` e bordi diversi; la prosecuzione su un'altra pagina, come nel corpo.
