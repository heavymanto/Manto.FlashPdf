# R-29 — Riquadri di testo ancorati

> **Stato: ratificata** (24 dic 2026, delega del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici → LibreOffice 26.8.3.1 → PDF →
> `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto). Serve per: `docx-model` (lettura di
> `wps:spPr`), `engine` (`compose.rs`). Sonde: `TMP\confronto\sonde\sonda51.py`, `sonda52.py`, `sonda54.py`-`sonda57.py`.

## L-ANCBOX

Per un riquadro di testo DrawingML (`wps`) ancorato con `wp:wrapSquare`:

1. sfondo e contorno dichiarati in `wps:spPr` si disegnano, come per i riquadri in riga;
2. `wp:posOffset` si conta dal margine della colonna, non dal rientro del paragrafo che lo ospita;
3. se ai lati non resta spazio per la prima riga del paragrafo che lo ospita, il paragrafo scende sotto il
   riquadro, come con `wp:wrapTopAndBottom`. Lo spazio a destra si conta togliendo di nuovo il rientro della prima
   riga; bastano 30 twip, 20 no;
4. a fondo pagina, se il riquadro con la sua distanza inferiore entra nella pagina e l'ospite è vuoto, restano
   entrambi lì anche se sotto non c'è posto per la riga vuota (sonda `sonda57.py`; vale anche per `topAndBottom`).

5. una parola che non entra nello spazio laterale scende sotto il riquadro con la sua riga. Perciò un ospite con
   testo e meno di 200 twip accanto si tratta come al punto 3; i 30 twip valgono solo per l'ospite vuoto (sonda
   `sonda135.py`, LibreOffice 26.2.7.3: 20, 40, 120 e 220 twip, testo sopra o accanto al riquadro).

6. i punti 3 e 5 valgono anche se la posizione verticale si conta dalla pagina o dal margine
   (26 dicembre 2026, `sonda179.py`: 98 casi su 175; i 77 restanti sono le lacune qui sotto). Documenti: L5-217, L5-218, L5-222.

**Stato del codice:** 1-6 implementati (il 4 con `empty_box_hosts`, I-06).

7. i punti 3 e 5 valgono anche per le **immagini** ancorate (26 dicembre 2026, `sonda195.py`: 39 casi su 56). Documento: L5-230.

**Lacune dichiarate:** oltre i 200 twip una parola più larga dello spazio viene spezzata, in LibreOffice scende sotto;
un ospite con testo il cui riquadro non entra nella pagina in LibreOffice passa alla pagina seguente, da noi no; con posto
su entrambi i lati LibreOffice riempie prima il sinistro e poi il destro della stessa riga (dal giro 41 anche noi, L-BOTHSIDES)
(`sonda193.py`, casi «pieno»).

## L-BESIDEINDENT — i rientri accanto a un ostacolo (26 dicembre 2026, LibreOffice 26.2.7.3)

Accanto a un'immagine o a un riquadro ancorati (`wrapSquare`, `wrapTight`) **ogni riga applica il rientro del suo paragrafo a
partire dal bordo dell'ostacolo**, non solo dal margine:

- a destra dell'ostacolo la riga comincia a *bordo destro + distanza + rientro* (di prima riga o sporgente per la prima);
- a sinistra comincia al rientro e finisce al bordo sinistro meno la distanza; il rientro destro conta dalla colonna;
- vale per il paragrafo che ospita l'ancora e per tutti quelli che incontrano l'ostacolo, ognuno coi propri rientri;
- il testo dopo un'immagine ancorata apre il paragrafo e ha il rientro di prima riga;
- un allineamento (`wp:align`) sull'asse `margin` conta dalla colonna, sull'asse `column` dai rientri del paragrafo.

Se così resta meno di 200 twip il rientro si applica una volta sola (LibreOffice manderebbe la riga sotto). Le tabelle
flottanti seguono invece R-21. Lacuna: asse `column` con rientro sporgente, l'immagine parte dal rientro della prima riga.

**L-BESIDEPAGE:** un'interruzione di pagina (`w:br` o `w:pageBreakBefore`) chiude la zona accanto all'ostacolo: il testo della
pagina nuova ha tutta la larghezza (L5-230, pagina 14). Lacuna: un cambio di pagina naturale.

Sonde: `sonda194.py` (189 casi su 192, erano 6 su 60), `sonda193.py`. Documenti: L5-175 (6 pagine, erano 7), L5-185.
Test: `wrap_beside.rs`, `anchored_box.rs`.

## L-BOXINK

Nei colori di sfondo e contorno `lt1`/`bg1` è bianco e `dk1`/`tx1` è nero (valore di tutti i temi del corpus).
`a:lumMod` moltiplica la luminosità e `a:lumOff` la somma, nell'ordine del file; il livello si arrotonda
all'intero: bianco al 95% = 242, all'85% = 217, nero 65% + 35% = 89 (sonda `sonda59.py`).
Non coperti: gli altri colori del tema (`accent1`…, `tx2`), i temi con altri bianco e nero. Per gli altri modificatori: L-INKMOD.

## L-BOXUNDER

Il testo sottolineato dentro un riquadro segue la stessa legge del corpo pagina (spessore e distanza arrotondati
al decimo di punto: Arial 11 → 0,9 e 1,6; Arial 9 → 0,7 e 1,3, misurati su L5-203 e L5-172).
Test: `pdf-out/tests/textbox.rs`.

**L-BOXANCHOR** (`wps:bodyPr/@anchor`, sonda `TMP\confronto\sonde\sonda148.py`, 36 casi). Lo spazio libero è `altezza − bIns − fondo del testo`, dove il testo parte da `tIns` e lo spazio dopo l’ultimo paragrafo non conta. `t` = 0, `ctr` = metà, `b` = tutto. Se il testo è più alto del riquadro lo spazio è 0: il testo parte sempre da `tIns`. Con `a:spAutoFit` il riquadro si adatta al testo e non c’è spazio da dividere. Vale anche per le caselle **in linea** (31 dicembre 2026, `sonda649.py`; test `g3_inlinewps.rs`; caso reale L5-146). **Lacuna:** in linea la casella con `a:spAutoFit` non cambia altezza, in LibreOffice sì.

**Testo automatico su sfondo scuro** (sonda `sonda150.py`): vale la soglia di L-AUTOCONTRAST delle celle (9E9E9E bianco, 9F9F9F nero), anche con `w:color="auto"` scritto sul testo.

**Lacuna:** L5-173: il testo centrato resta 4,4 pt più in alto in LibreOffice, come se seguisse un paragrafo vuoto; causa non trovata (`s149`, 25 varianti).

Test: `anchored_box.rs`. Casi reali: L5-182, L5-202, L5-203, L5-229.

## L-ROUNDBOX, L-LINEEND, L-BLOCKARROW (25 dic 2026, sonda `sonda164.py`)

**Angoli tondi.** `roundRect` e `flowChartAlternateProcess`: raggio = `adj` / 100000 del lato corto, al massimo metà
(`adj` assente = 16667). Sfondo e contorno seguono lo stesso tracciato. Il testo rientra di `r × (1 − √½)` su tutti i
lati, quindi va a capo prima (L5-196: da 34,6% a 100% di righe uguali).

**Estremità delle linee** (`a:headEnd`, `a:tailEnd`). Lunghezza e larghezza sono 2, 3 o 5 volte lo spessore (`sm`, `med`,
`lg`); sotto 1,98 pt lo spessore conta 1,98. Triangolo e `stealth` finiscono sull'estremo e la linea si ferma
a lunghezza meno 1/15 della larghezza (`sonda562.py`); rombo e ovale sono centrati sull'estremo. `flipH` e `flipV` scelgono la diagonale. Senza `a:ln/@w` lo spessore
è quello della linea `a:lnRef/@idx` del tema: L5-201 è a 2 pt; i 2,5 pt fissi di prima comprendevano l'ombra.

**Frecce a blocco** (`downArrow`, `upArrow`, `leftArrow`, `rightArrow`, senza testo e senza rotazione): asta larga `adj1`
del lato trasversale, punta lunga `adj2` del lato corto, entrambi 50000 se assenti. Misurata `downArrow` (L5-196); le altre
tre sono la stessa forma girata, come nella definizione ECMA-376.

**Dentro le celle** linee e frecce stanno al posto delle altre forme ancorate (prima riga del paragrafo ospite). Con
`relativeFrom="margin"` il margine è quello della cella: bordo sinistro e cima del contenuto, senza superare il bordo
destro (L5-230: 490,2 + 9,2 = 499,4 pt; 115,0 + 11,95 = 126,95 pt). Un `wp:align` conserva il suo motivo.

**Lacune dichiarate:** punta aperta `arrow` (nessun caso nel corpus), ombre, ordine di sovrapposizione
`relativeHeight` tra riquadri (L5-196), riquadri ruotati e `bentConnector3` (L5-204), contorno preso da `a:lnRef` con `shade` (L5-230).

Test: `wps_connector_paint.rs`, `cell_anchor_shape.rs`, `roundrect_inset.rs`, `pdf-out/tests/textbox.rs`.

## L-BOXCLIP — righe oltre il fondo (26 dicembre 2026)

In un riquadro di altezza fissa la riga che **comincia** oltre il bordo inferiore, tolto il margine interno, non
si scrive. Un riquadro che si adatta al testo (`a:spAutoFit`, `mso-fit-shape-to-text:t`) le tiene tutte.
**Lacuna:** LibreOffice ritaglia anche la riga che sporge solo in parte, da noi resta intera.
Evidenza: `sonda165.py`, `sonda165b.py`, `sonda165c.py`, letti con `pdftotext` (PyMuPDF nasconde il testo ritagliato).

## L-BOXSTEP — passo tra paragrafi di corpo diverso (26 dicembre 2026)

Con interlinea multipla da 1 in su, tra due paragrafi del riquadro si aggiunge la differenza fra l'ascendente di
chi arriva e quello di chi parte, anche se uno dei due è vuoto. Evidenza: L5-170 (da C a B).

## L-BOXEFFECT — `wp:effectExtent` (26 dicembre 2026)

Le distanze dal testo (`distT`, `distB`, `distL`, `distR`) si allargano di `wp:effectExtent` del loro lato.
La posizione del riquadro non cambia. Evidenza: `sonda166c.py`.

## L-BOXOUTLINE — il contorno conta nel testo sopra e sotto (31 dicembre 2026, LibreOffice 26.2.7.3)

Con il testo solo sopra e sotto, la distanza dal riquadro è la **maggiore** fra quella scritta (con `wp:effectExtent`) e **metà
dello spessore del contorno**. Con il testo ai lati il contorno non conta. Evidenza: `sonda673.py`, da 21 a 38 su 38.
Test: `wps_wrap.rs`.

## L-BOXPREV — paragrafo vuoto sopra il riquadro (26 dicembre 2026)

Un paragrafo vuoto che precede l'ospite scende sotto il riquadro se la sua riga **più il suo spazio dopo** arriva
al riquadro, anche quando `contextualSpacing` toglie quello spazio dal testo. Se ha testo lo spazio non conta.
Evidenza: `sonda166e.py`, `sonda166f.py`. Documento: L5-182 (da C ad A).
**Lacuna:** se la riga dell'ospite sta appena sopra il riquadro (scarto di 250000 EMU, corpo 14) LibreOffice la
lascia lì, da noi scende sotto; con 300000 EMU coincidono.

Test: `engine/tests/{textbox,txbx_after,anchored_box}.rs`.

## L-BESIDEBEFORE — lo spazio sotto un ostacolo (26 dicembre 2026, LibreOffice 26.2.7.3)

Quando un'immagine o un riquadro ancorati spingono sotto di sé una riga (`wrapTopAndBottom`, o nessun posto ai lati):

1. la **prima riga di un paragrafo successivo** all'ospite conserva sotto l'ostacolo la parte di `spacing before` che supera
   lo `spacing after` del paragrafo precedente;
2. il paragrafo che ospita l'ancora non la riaggiunge: l'ostacolo parte già sotto il suo spazio;
3. la **prima riga di un paragrafo** conserva la sua interlinea proporzionale (anche l'ospite, anche in cima alla pagina),
   come L-FLOATLEAD; una riga interna del paragrafo spinta sotto non la riceve.

Sonde: `sonda196.py` 48/48, `sonda199.py` 24/24, `sonda207.py` 48/48, `sonda208.py`, `sonda198.py` 20/24. Documento: L5-230 (titolo «6. Loans», 12 pt).
Il punto 3 corregge i valori attesi di `wrap_beside.rs`, `wps_wrap.rs`, `vml_txbx_barrier.rs` e `vml_line_barrier.rs`, che erano
calcolati (fondo + 176), non misurati.

**Lacune dichiarate:** un ospite con `spacing before` e l'ostacolo spostato in basso (20 pt) in LibreOffice scende sotto anche
se la riga entrerebbe sopra, da noi resta sopra (i 4 casi mancanti). Nei file **senza `word/settings.xml`** LibreOffice somma
gli spazi prima e dopo invece di prendere il maggiore, noi prendiamo sempre il maggiore (`sonda197.py`; nessun documento del
corpus è in questo stato).

## L-BOXGROW — altezza di un riquadro che si adatta al testo (27 dicembre 2026, LibreOffice 26.2.7.3)

Un riquadro con `a:spAutoFit` è alto **quanto il suo testo più `tIns` e `bIns`**, qualunque altezza dichiari: cresce e si riduce. Lo spazio
dopo l'ultimo paragrafo non conta. L'altezza vale per il fondo, per il bordo e per il testo che passa sotto. Un riquadro fisso
(`a:noAutofit`) tiene l'altezza dichiarata.

Evidenza: `sonda330.py`. Test: `engine/tests/wps_wrap.rs`. Documenti: L6-233, L6-241.
**Lacune:** un riquadro che contiene immagini ancorate, equazioni, tabelle o altre forme può solo crescere (con immagini in linea: L-BOXIMAGE); il testo ai lati usa ancora l'altezza
dichiarata; la variante VML (`mso-fit-shape-to-text:t`) segue la stessa legge ma non è misurata a parte.

## L-WORDBELOW, L-WRAPIMAGELINE, L-WRAPTHROUGH — testo accanto a un'immagine (27 dicembre 2026, LibreOffice 26.2.7.3)

**L-WORDBELOW.** Se accanto a un'immagine ancorata resta posto, ma la prossima parola non ci sta intera, LibreOffice non la
spezza: la riga scende sotto l'immagine e riprende a tutta larghezza. Le righe già messe accanto restano dove sono.

- `wrapSquare`: il testo della riga comincia **esattamente al fondo** della zona (immagine più `distB`);
- `wrapTight`: la riga scende **a passi della propria altezza naturale** (senza interlinea) dal suo posto, fino al primo passo che non
  tocca più la zona (tolleranza 0,2 pt). La prima riga di un paragrafo con interlinea multipla conta i passi senza quella interlinea.

**L-WRAPIMAGELINE.** Un'immagine in linea nel paragrafo che ospita l'ancora, sopra la zona, prende la sua altezza e non chiude
la zona: il testo che segue continua a girare attorno all'immagine ancorata.

**L-WRAPTHROUGH.** `wrapThrough` con il suo `wrapPolygon` si comporta come `wrapTight` (rettangolo dell'immagine).

Sonde: `sonda342.py` (90 casi su 90: due tipi, cinque interlinee, parola a inizio o a metà paragrafo, tre altezze), `sonda343.py` (66 su 68: interlinee
miste fra ancora e testo), `sonda340.py` (42 su 48,
erano 0). Documento: L2-038. Test: `engine/tests/wrap_beside.rs`, `docx-model/tests/wrap_anchor.rs`.
**Lacune:** una riga con interlinea «almeno» che tocca il bordo alto della zona solo con lo spazio aggiunto sopra il testo (`sonda343.py`, 2 casi);
testo su **entrambi** i lati dell'immagine quando a sinistra restano pochi punti (i 6 casi mancanti); un'immagine in linea che tocca
la zona la chiude; `wrapThrough` senza poligono; i riquadri di testo e le celle.

## L-BANDGAP, L-BANDPAGE — quali righe stanno accanto a un oggetto (27 dicembre 2026, LibreOffice 26.2.7.3)

**L-BANDGAP.** Una riga sta accanto all'oggetto secondo la sua posizione vera sulla pagina, quindi con gli spazi fra paragrafi di R-04:
lo spazio dopo è quello del paragrafo che **finisce**, e fra due paragrafi dello stesso stile `w:contextualSpacing` lo toglie.
Prima si contava lo spazio del paragrafo che comincia, e `contextualSpacing` era ignorato.

**L-BANDPAGE.** L'oggetto agisce solo sulla propria pagina. Le righe che cadono nella pagina seguente sono piene, anche quelle di un
paragrafo cominciato accanto all'oggetto. Il salto pagina si conosce solo dopo l'impaginazione: quando serve, e solo allora, la
composizione si ripete una volta.

Evidenza: `sonda365.py` (15 su 15), `sonda368.py` (spazi 32 su 32, pagine 18 su 20). Documento: L5-179 da B ad A.
Test: `wrap_beside.rs`.
**Lacuna:** quando accanto all'oggetto entra una sola riga del paragrafo, LibreOffice la lascia in fondo alla pagina; noi ne vogliamo due.

## L-SHADOW — l'ombra di una linea (27 dicembre 2026, LibreOffice 26.2.7.3)

Una linea dritta con un'ombra esterna (`a:outerShdw`) la disegna come **una sola immagine sfumata** sotto la linea.

- **Da dove viene**: dall'`a:effectLst` della forma oppure, se lì non c'è, dall'effetto del tema che `a:effectRef/@idx` indica (si conta da 1; 0 è nessuno). Un `a:effectLst` vuoto non toglie quella del tema.
- **Dove**: il riquadro della linea, allargato di metà spessore e di `blurRad` per lato, spostato di `dist` nella direzione `dir`. Le punte di freccia entrano per il loro contorno esatto.
- **Sfumatura**: la sagoma allargata con pesi che calano in linea retta fino a `blurRad`; poi l'opacità di `a:alpha`.
- **Finezza**: circa 4,1 pixel per punto, al massimo 250.000 pixel; oltre, l'immagine diventa più grossolana.

**Lacune dichiarate**: colore preso dal tema (`a:schemeClr`: LibreOffice disegna l'ombra, qui manca); con `blurRad="0"` LibreOffice usa un tracciato e non un'immagine; con sfocature di circa 1 pt è più fitto (10 pixel per punto); ombre di rettangoli e altre forme (misurate in `sonda377.py`, nessun caso nel corpus).

Evidenza: `sonda377.py`; `s378` (varianti di L5-201). Test: `line_shadow.rs`. Caso reale: L5-201 (da D ad A).

## L-BOTHSIDES: il testo sui due lati

Misura del 27 dicembre 2026, LibreOffice 26.2.7.3. Quando l'oggetto comincia a destra del rientro del paragrafo e finisce prima
del suo margine destro, ogni riga riempie **prima il lato sinistro, poi il destro**, sulla stessa linea di base:

- il lato sinistro va dal rientro (quello di prima riga sulla prima) al bordo dell'oggetto meno la distanza, il destro dal
  bordo più la distanza al margine del paragrafo; a destra il rientro **non** si aggiunge;
- ciascun pezzo si allinea o si giustifica nel proprio spazio;
- non c'è una larghezza minima: un lato resta vuoto solo se la parola successiva non ci entra;
- la riga è alta quanto il più alto dei due pezzi;
- un oggetto tutto a sinistra del rientro non sposta nulla.

Evidenza: `sonda417.py`, da 6 a 28 su 33. Test: `wrap_beside.rs`, `img_wrap_axes.rs` (il valore precedente, solo a destra, era
calcolato con la regola del lato più largo).

## L-ANCHORFIRST: il punto della frase non conta

Un oggetto ancorato in mezzo o in fondo a una frase si comporta come se fosse in testa al paragrafo: la frase non si spezza e
il testo gli scorre attorno dalla prima riga. Prima il testo dopo l'ancora andava a capo. Non si passa oltre un'interruzione di
pagina o di colonna. Un paragrafo con tabulazioni non chiude più la fascia: i paragrafi seguenti restano accanto all'oggetto.

Evidenza: `sonda418.py` da 18 a 36 su 42, `sonda416.py` da 5 a 30 su 40. Test: `anchor_lead.rs`. Caso reale: L5-206 pagina 1
(l'indirizzo della licenza copriva il logo).

**Lacune:** le righe con tabulazioni del paragrafo d'ancora usano ancora tutta la larghezza; una riga divisa in due conta due
volte per vedove e orfane.

**Celle di tabella** (`sonda419.py`): anche lì l'oggetto in mezzo o in fondo alla frase non la spezza e non aggiunge righe.
Lacuna: nelle celle il testo non gira ancora attorno all'oggetto (nessun documento del corpus ha testo e un oggetto da aggirare
nella stessa cella).

## L-FRAMEBOX: la cornice di paragrafo (`w:framePr`) nel corpo

Misura del 27 dicembre 2026, LibreOffice 26.2.7.3. Una cornice è una casella di testo senza margini interni, ancorata al
paragrafo che la segue:

- paragrafi consecutivi con la stessa cornice (diretta più stile) stanno in **una sola** casella, uno sotto l'altro;
- il testo: `none` passa attraverso; `around`, `auto` e `through` scorre accanto; ogni altro valore, o nessuno, sta sotto;
- senza ancora vale il margine, in orizzontale e in verticale; `text` in verticale è la cima del paragrafo seguente;
- `w:h` con `hRule="exact"` è fissa e nasconde il testo in più, altrimenti è un minimo;
- `hSpace` e `vSpace` allontanano il testo, non spostano la cornice.

La vecchia lettura «una cornice ancorata al margine resta nel flusso» non regge alla misura (`sonda421.py`, caso `vecchia`).

Evidenza: `sonda420.py` da 0 a 67 su 82. Test: `framepr.rs`. Caso reale: L5-210.

**Lacune:** il capolettera (`w:dropCap`) segue L-DROPCAP; senza `w:w` la cornice è larga quanto il testo, in LibreOffice si
stringe sul contenuto; i bordi del paragrafo non allargano la cornice; `auto` e `through` in LibreOffice usano solo il lato più
largo; una cornice senza un paragrafo dopo di sé resta come prima; intestazioni e piè di pagina seguono la loro regola.

## L-FRAMESTACK: cornici diverse una dopo l'altra

31 dicembre 2026, LibreOffice 26.2.7.3. Due o più cornici **diverse** di seguito, ancorate in verticale al **testo** e con `w:y`
sotto i 20 twip (misurato fra 10 e 20), non si coprono: occupano ognuna la propria altezza, senza lo spazio dopo né `vSpace` fra
l'una e l'altra, e il testo comincia sotto l'ultima. Con `w:y` maggiore o negativo, o con un paragrafo fra le due, ognuna sta al
proprio posto come prima.

**Differenza voluta: l'ordine.** LibreOffice mette in cima l'**ultima** cornice e sotto le altre in ordine: in L5-110 il titolo
finisce sotto gli autori. Qui restano nell'ordine del documento; l'ingombro totale è lo stesso e il testo che segue cade alla
stessa altezza.

Un `w:x` scritto nel paragrafo vince sul `w:xAlign` ereditato dallo stile (gli autori di L5-110).

Evidenza: `sonda636.py`, `sonda642.py`. Test: `framepr.rs`. **Lacuna:** in due colonne LibreOffice aggiunge fra le cornici anche
`vSpace` più l'altezza del testo che le precede nella colonna, se quel testo sta a meno di `vSpace`.

## L-WIDEOBJECT: un oggetto largo su più colonne

31 dicembre 2026, LibreOffice 26.2.7.3. Un'immagine, un riquadro o una cornice che tiene il testo sopra e sotto di sé lo fa in
**ogni colonna che tocca in orizzontale**, alla stessa altezza della pagina: con l'oggetto in cima alle due colonne anche la
seconda comincia sotto; con l'oggetto più in basso la seconda si interrompe alla stessa altezza. Una colonna che l'oggetto non
tocca resta intera, **anche quella del paragrafo che lo ospita**.

Evidenza: `sonda669.py`, da 6 a 12 su 23 esatti (con L-BOXOUTLINE); gli altri per come si divide un paragrafo o per L-FRAMESTACK. Test: `wide_object.rs`.
Caso reale: L5-110.

**Lacune:** le righe delle tabelle nella colonna accanto non si spostano; un oggetto ancorato nella seconda colonna non sposta la prima.

## L-DROPCAP: il capolettera

31 dicembre 2026, LibreOffice 26.2.7.3. Il paragrafo con `w:framePr w:dropCap="drop"` (o `margin`, che LibreOffice disegna allo
stesso modo) mette le sue lettere all'inizio del paragrafo che segue, accanto alle prime N righe:

- la **linea di base** è quella dell'ultima delle N righe;
- il **corpo** è quello con cui l'inchiostro più alto sta a 0,978 volte la distanza fra quella base e la cima della prima riga:
  una `x` diventa più grande di una `L`, una `Á` più piccola. Corpo, `w:position` e interlinea scritti nel file non contano;
- le N righe cominciano dopo la larghezza delle lettere, troncata al twip, più `w:hSpace`;
- il rientro della prima riga sposta le lettere, e con loro tutte e N le righe.

Evidenza: `sonda643.py`, `an643.py`. Test: `framepr.rs`. Caso reale: L5-106 (somiglianza da 0,855 a 0,999).

N è `w:lines`; se manca, si ricava dall'altezza esatta che Word dà al paragrafo delle lettere (che è quella delle N righe),
altrimenti vale 3, il valore di Word.

**Lacune:** un paragrafo più corto di N righe (LibreOffice rimpicciolisce le lettere);
testo centrato; capilettera nelle celle, in testata e senza un paragrafo dopo di sé, che restano nel flusso.

## L-PAGEWRAP: un oggetto posto sulla pagina incontra le righe alla sua altezza

27 dicembre 2026, LibreOffice 26.2.7.3. Con la posizione verticale dalla **pagina** o dal **margine** il testo che scorre accanto
si stringe all'altezza dell'oggetto, ovunque stia il paragrafo d'ancora. Prima il calcolo presumeva il paragrafo in cima alla
pagina e stringeva le righe sbagliate, tanto più in basso quanto più in basso stava il paragrafo. Dove cade la sua prima riga lo
dice una prima impaginazione, dopo la quale il testo si ricompone una volta.

Evidenza: `sonda420.py` da 67 a 73 su 82, `sonda421.py` da 4 a 12 su 22. Test: `img_wrap_axes.rs`. Caso reale: L5-210 (righe
uguali dall'87 al 100%, una pagina invece di due). **Lacuna:** le righe dei paragrafi **precedenti** l'ancora non si stringono.

## L-BOXLINE: l'interlinea di ogni riga nella casella

27 dicembre 2026, LibreOffice 26.2.7.3. Dentro una casella ogni riga sta nella propria fascia come nel corpo, anche la prima:

- **esatta** N: linea di base a 0,8 N dalla cima della fascia, qualunque sia il carattere;
- **minima** N: lo spazio in più sta tutto sopra la riga;
- **multipla sotto 1**: la fascia si accorcia da sopra; da 1 in su nulla cambia;
- il testo centrato o in basso conta l'altezza delle fasce, non quella dei caratteri.

Prima la riga stava dove la metteva il carattere, con scarti fino a 10 punti; i passi fra le righe erano già giusti.

Evidenza: `sonda422.py` 39 su 39, `sonda423.py` 30 su 30 (regole diverse fra i paragrafi; prima 2), `sonda424.py` 26 su 26
(testo al centro e in basso; prima 12), `sonda426.py` 5 su 5 (i casi di `txbx_after.rs` in una casella VML:
lì la prima riga era attesa senza lo spazio in più, un valore calcolato e non misurato, ora corretto). Test: `anchor_lead.rs`. Caso reale: L5-210, L5-227, L5-170.

## L-BOXALIGN: una casella allineata alla pagina o ai margini

29 dicembre 2026, LibreOffice 26.2.7.3. Quando l'ancora nomina un allineamento (`wp:align`) invece di una distanza:

- la casella sta fra i bordi della **pagina** o dei **margini** di pagina, con la misura che ha davvero (se si adatta al testo,
  quella del testo più i rientri interni), nel corpo, in testata e a piè di pagina;
- in alto o in basso il **testo** si scosta dal bordo di altri **114 twip** (2 mm), mentre il riquadro disegnato resta sul bordo;
  al centro o con una distanza nessuno scarto;
- nel corpo lo scarto c'è solo se la casella si adatta al testo (`a:spAutoFit`), in testata e a piè di pagina sempre.

Lo scarto non dipende da carattere, righe, rientri interni, distanze dell'ancora, bordo, formato di pagina.

Se la forma ha anche il gemello VML, gli allineamenti sono quelli della forma moderna: il gemello scrive solo quello orizzontale.

**Errata: le etichette di classificazione.** Una casella col marchio `aclsh:classification` si vede come ogni altra. La vecchia
legge L-CLASSSKIP la scartava, dedotta da documenti dove il testo stava in parti che nessuna pagina mostra; L4-137 lo mostra.

Evidenza: `sonda519.py` 81 su 81 (prima 2), `sonda520.py` 40 su 40 (prima 2), `sonda521.py` 36 su 36 (prima 4), `sonda509.py`
38 su 50 (prima 3). **Lacune:** un gemello VML con distanze, rientri o adattamento diversi dalla forma moderna (i 12 casi della
509; Word li scrive uguali); caselle allineate dentro le celle, che conservano il loro motivo.
Test: `box_align.rs`, `docx-model/tests/class_skip.rs`.

## L-BOXNOWRAP: la casella che non va a capo

Stato: ratificata (29 dic 2026, delega del committente). Sonda `sonda549.py`, LibreOffice 26.2.7.3.

Con `wps:bodyPr/@wrap="none"` il testo non va a capo alla larghezza della casella: la casella prende la larghezza della riga più lunga
più i margini interni, se è maggiore di quella dichiarata, e il testo va a capo solo alla larghezza del testo della pagina. Il lato
sinistro resta fermo e l'allineamento vale nella casella allargata.

**Lacuna dichiarata**: con `a:spAutoFit` anche il testo accanto dovrebbe vedere la casella allargata; qui vede quella dichiarata, e il
riquadro disegnato resta quello dichiarato.

## L-BOXSYSCLR — colori di sistema

Un fondo `a:sysClr` si dipinge col valore salvato nel file (`lastClr`), come un `a:srgbClr` con lo stesso esadecimale. Misura: L5-217,
pagina 5, riquadro con `window`/`FFFFFF`: LibreOffice lo riempie di bianco e la filigrana dietro non si vede. Prova:
`engine/tests/anchored_box.rs::a_system_colour_reads_its_last_value`.

## L-ROUNDBOTTOM: gli angoli tondi e il testo centrato o in basso

Stato: ratificata (29 dic 2026, delega del committente). Sonde `sonda559.py` e `sonda560.py`, LibreOffice 26.2.7.3.

Il margine dell'angolo, `r * (1 - sqrt(1/2))`, vale anche in basso: il testo centrato sta dove starebbe in un rettangolo, quello in basso
sale di un margine. Documento: L5-107 (il diagramma di pagina 1). Prova: `engine/tests/roundrect_inset.rs`.

## L-INKMOD, L-LINETURN e le frecce a due punte

Stato: ratificata (30 dic 2026, delega del committente). Sonde `sonda561.py` e `sonda562.py`, LibreOffice 26.2.7.3.

**Colori.** I figli di `a:srgbClr`, `a:sysClr` e del bianco/nero del tema agiscono nell'ordine del file, su sfondo, contorno e linee.
`lumMod` moltiplica la luminosità HSL, `lumOff` la somma, `satMod` moltiplica la saturazione, ogni volta entro 0–1. `shade` moltiplica i canali
elevati a 2,3; `tint` fa lo stesso e aggiunge il complemento; poi si torna indietro e si tronca al livello intero. Alla fine si arrotonda.
93 colori su 96 esatti, gli altri a un livello (2,3 è ricavato dalle misure: 2,2 e 2,4 sbagliano fino a 3 livelli). Gli altri modificatori non cambiano nulla.

**Linee ruotate.** `a:xfrm/@rot` gira la linea in senso orario attorno al centro del suo riquadro, dopo i ribaltamenti: 105 casi su 108.
Lacuna: linee con `cx="0"`, ribaltate e ruotate di un angolo non multiplo di 45° (spostate fino a 6 pt).

**Frecce a due punte.** `leftRightArrow` e `upDownArrow` come le altre frecce a blocco, con una punta per lato lunga al massimo metà freccia.

Documento: L5-107. Prova: `engine/tests/wps_connector_paint.rs`.

## L-DASH: le linee tratteggiate dei disegni (30 dicembre 2026, LibreOffice 26.2.7.3)

`a:ln/a:prstDash` dà una sequenza di tratti e vuoti misurata in spessori della linea. Il primo pezzo comincia all'inizio della linea.

| `val` | Tratti e vuoti |
|---|---|
| `dot` | 1 3 |
| `dash` | 4 3 |
| `lgDash` | 8 3 |
| `dashDot` | 4 3 1 3 |
| `lgDashDot` | 8 3 1 3 |
| `lgDashDotDot` | 8 3 1 3 1 3 |
| `sysDash` | 3 1 |
| `sysDot` | 1 1 |
| `sysDashDot` | 3 1 1 1 |
| `sysDashDotDot` | 3 1 1 1 1 1 |

- `solid` e i valori sconosciuti danno una linea continua.
- `a:custDash`: ogni `a:ds` è un tratto (`d`) e un vuoto (`sp`), in centomillesimi dello spessore.
- Con `cap="rnd"` o `cap="sq"` ogni tratto perde 0,99 spessori e ogni vuoto li guadagna; le estremità sono tonde o quadre.
- Vale per le linee, per il contorno dei riquadri e per le linee delle serie dei grafici, legenda compresa.
- Una linea aperta tratteggiata non va richiusa: il ritorno riempirebbe i vuoti.

Evidenza: `sonda592.py`, 90 casi, 66 uguali (gli altri sono le lacune qui sotto). Documenti: L5-107 (cinque tratteggi uguali a LibreOffice),
L5-119, L5-207. Test: `docx-model/tests/line_dash.rs`, `pdf-out/tests/vml_freeform.rs`, `engine/tests/wps_connector_paint.rs`,
`engine/tests/chart.rs`. Interfacce: I-02 (`LineDash`, `LineCap`, `TextboxPosition::line_dash`) e I-07 (`StrokeDash`, `DashCap`, `dash`).

**Lacune:**

- linee di spessore zero: LibreOffice usa 1,3475 pt come misura del tratteggio, noi le disegniamo continue;
- `v:stroke/@dashstyle` senza la metà DrawingML: LibreOffice riconosce solo `dash`, `dot` e le sequenze di numeri, e di queste conta solo
  quanti sono;
- linee dentro un gruppo, griglie, assi e bordi dei grafici: sempre continue;
- `cap` di una linea continua: sempre estremità piatte;
- un riquadro senza testo e senza la metà VML non viene disegnato, tratteggiato o no.

## Errata a L-TBLROW-112: i riquadri sopra il testo non allungano la riga (30 dicembre 2026)

Un oggetto in una cella, ancorato in verticale ai margini, allunga una riga con altezza minima solo se il testo gli gira attorno (L4-112,
una figura `wrapSquare`). Un riquadro o un disegno senza testo attorno la lascia com'è, con `layoutInCell` acceso o spento.

Misure: `sonda596.py`, LibreOffice 26.2.7.3. Casi reali: L5-132 e L5-145, dove la scritta di sfondo apriva un buco di 288 pt.
Test: `g3_inlinewps.rs`.

## L-CELLBOXTEXT — il testo di un riquadro ancorato in una cella (30 dicembre 2026)

Il testo di un riquadro ancorato dentro una cella si compone come quello di un riquadro del corpo: stessi margini interni, stessa
larghezza, stessa prima linea di base. Il riquadro resta dove lo mette L-ANCSHAPE-CELL e cresce con L-BOXGROW.

Misure: `sonda596.py`, LibreOffice 26.2.7.3. Casi reali: L4-72, L5-132, L5-145, L7-66. Test: `cell_anchor_shape.rs`.

**Lacune:** riquadri allineati con una parola chiave o in linea nella cella (L5-75); riquadri nelle celle di testate e piè di pagina (le immagini sì, R-33 L-HFCELLIMG);
ancora verticale alla pagina in un riquadro moderno, che LibreOffice conta dal margine, e con `layoutInCell` acceso anche
l'orizzontale dalla cella; margine interno sinistro di un riquadro VML senza bordo, 2,9 pt più stretto; riquadri inclinati; in L5-132 e
L5-145 la scritta sta da 3 a 18 pt più in alto che in LibreOffice.

## L-TALLMARGIN — il margine di una pagina con la testata alta

Misura: `sonda604.py` e `sonda605.py` (LibreOffice 26.2.7.3).

Una forma ancorata al **margine** (`relativeFrom="margin"`, `mso-position-vertical-relative:margin`) conta
lo scostamento verticale da dove comincia davvero il testo della pagina: il margine dichiarato, oppure il
fondo della testata quando questa è più alta. Lo stesso vale in basso con il piè di pagina.

- Con uno scostamento la forma scende quanto il testo.
- Allineata in alto scende quanto il testo; al centro della metà; in basso non si muove per la testata e
  sale quanto il piè di pagina alto.
- Il testo attorno (quadrato, sopra e sotto) segue la posizione vera della forma.
- Vale allo stesso modo per le forme con scostamento dentro le celle di una tabella.
- Conta la testata della pagina: prima, pari o normale.
- Le forme ancorate alla **pagina** o al **paragrafo** non cambiano.

Esito: `sonda605` 32 su 32; in `sonda604` tutte le forme moderne (`wps`) del corpo e quelle con scostamento
dal margine nelle celle.

Lacune dichiarate: una forma allineata (centro, basso) su una pagina con testate proprie (prima o pari) usa
la testata normale; restano come prima le forme allineate dentro le celle, quelle ancorate alla pagina
dentro le celle e le forme VML della sonda senza un `v:shapetype` (4,25 pt di differenza costante, e
allineamento verticale non letto), che non dipendono dalla testata.

## L-BOXIMAGE — le immagini in linea in un riquadro (31 dicembre 2026)

Misura: `sonda658.py` (LibreOffice 26.2.7.3), 20 su 20. Test: `engine/tests/box_image.rs`. Caso reale: L6-113.

Un'immagine in linea è una riga del riquadro come nel corpo: alta quanto l'immagine, allineata come il suo paragrafo, con il testo
vicino appoggiato al suo fondo. Un riquadro che si adatta al testo la conta nella propria altezza. Il paragrafo dopo parte dal fondo
dell'immagine, senza l'interlinea multipla.

**Lacune:** immagini ancorate dentro un riquadro e immagini in un paragrafo con tabulazioni: non si disegnano, con un motivo dichiarato.

## L-ANCHORCOLUMN — la colonna di un oggetto ancorato (31 dicembre 2026)

Misura: `sonda661.py` (LibreOffice 26.2.7.3), 53 su 56. Test: `engine/tests/anchor_column.rs`. Caso reale: L6-113.

Vale per riquadri, forme e immagini, con uno scostamento o con una parola chiave.

- `relativeFrom="column"`: la colonna dove sta la prima riga del paragrafo d'ancora, con la larghezza che ha nella **sezione del
  paragrafo**, anche se la pagina è cominciata con un'altra sezione.
- `relativeFrom="margin"`: tutto il testo fra i margini, qualunque sia il numero di colonne.
- `relativeFrom="page"`: il foglio.

**Lacuna:** un oggetto allineato ai margini che cade sull'altra colonna: LibreOffice sposta il testo di quella, noi quello della colonna
dell'ancora (i 3 casi mancanti).

## L-BOXTABLE — una tabella in un riquadro (31 dicembre 2026)

Misura: `sonda662.py` (LibreOffice 26.2.7.3), 34 su 36. Test: `engine/tests/box_table.rs`. Casi reali: L6-113, L5-58.

- La tabella comincia sotto il paragrafo che la precede, la sua interlinea multipla e il suo spazio dopo.
- Il paragrafo che la segue comincia sotto l'ultimo bordo, più il proprio spazio prima.
- Bordi e sfondi delle celle si disegnano, sopra lo sfondo del riquadro.

**Lacune, con un motivo dichiarato:** sfondi delle celle in un riquadro con il proprio sfondo (i 2 casi mancanti: noi li disegniamo
sotto); bordi e sfondi in un riquadro ruotato o ancorato in una cella; immagini ancorate nelle celle di quella tabella.

## L-GROUPTWIN — i riquadri di testo di un gruppo (31 dicembre 2026)

Misura: L5-147 contro il riferimento, parole della prima pagina tutte al loro posto. Test: `docx-model/tests/group_images.rs`.

- Un gruppo (`wpg:wgp`) con figure e testo ha anche una copia VML di ripiego con lo stesso testo: si scrive **una volta sola**, al posto
  del gruppo. Della copia restano sfondo e bordo. Prima il testo usciva doppio.
- Il riquadro di un gruppo legge i propri margini interni (`wps:bodyPr`, 7,2 e 3,6 pt se assenti) e l'ancora del testo come un riquadro
  da solo.
- La figura di un gruppo tiene il proprio ritaglio (`a:srcRect`, L-SRCRECT).

**Lacuna:** un riquadro ancorato dentro una cella della testata non si scrive (L5-147, pagina 2).

## L-FIXMARGIN — i margini negativi (1 gennaio 2027)

Misura: `sonda696.py` (LibreOffice 26.2.7.3), 24 casi su 24 (prima 6). Test: `engine/tests/fixed_margin.rs`. Casi reali: L2-25, L5-55,
L5-56, L5-76.

Un `w:top` o un `w:bottom` negativo è una **distanza esatta**: il testo comincia (o finisce) a quella distanza dal bordo, anche se la
testata o il piè sono più alti e gli finiscono sotto. Se la testata comincia oltre il margine, il testo parte un millimetro sotto il suo
inizio; lo stesso vale per il piè. Lo stesso valore, senza segno, vale per il bordo di pagina e per gli oggetti ancorati al margine.

## L-THEMEINK — colori delle forme presi dal tema (1 gennaio 2027, LibreOffice 26.2.7.3)

- `a:schemeClr` prende il colore dal tema del documento: `dk1`, `lt1`, `dk2`, `lt2`, `accent1-6`, `hlink`, `folHlink`; `tx1`, `bg1`,
  `tx2`, `bg2` valgono `dk1`, `lt1`, `dk2`, `lt2`. I modificatori (L-INKMOD) si applicano dopo.
- Se `wps:spPr` non dichiara il riempimento, lo dà `a:fillRef`: lo stile numero `idx` del tema sul colore del riferimento. `idx` 0 = nulla;
  oltre la fine dell'elenco vale l'ultimo.
- Se `a:ln` non dichiara il colore, lo dà `a:lnRef` allo stesso modo; anche la larghezza e il tratteggio, se mancano. `a:noFill` toglie.
- Un `a:alpha` di 0 vuol dire nessun colore.
- I colori della `mc:Choice` vincono su quelli ripetuti nella copia VML, tranne quando il riempimento è di un tipo che non disegniamo.
- Un rettangolo ancorato senza testo e senza copia VML si disegna, se ha un colore.

Evidenza: `sonda702.py` (62 casi su 67, prima 5). Documenti: L4-72, L4-52, L5-191, L5-192, L5-230.
**Lacune:** sfumature, motivi e immagini come riempimento; le trasparenze parziali; un documento senza tema (LibreOffice usa il nero).
