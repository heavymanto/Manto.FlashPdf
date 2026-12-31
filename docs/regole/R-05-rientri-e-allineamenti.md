# R-05 — Rientri e allineamenti nel filo di spezzatura

> **Stato: ratificata** · 10 nov 2026 — derivata black-box con le decisioni D1–D5, su sola
> evidenza del banco (censimento + geometria x dei riferimenti; nessun sorgente LibreOffice
> letto né tradotto). Serve per: la larghezza riga in input a R-03 e l'impaginazione
> (crate `layout`), il rendering degli allineamenti (crate `pdf-out`) · Test: L1 unitari +
> L3 conteggio pagine · Da qui si cambia solo con ADR.
>
> **Errata ratificata · 13 nov 2026 (sonde probe-numbering)**: il §4.6
> aggiunge la legge di soppressione del numPr senza lista — un `w:numPr` con
> `w:numId` = 0 o non definito in `word/numbering.xml` spegne l'intero `w:ind`
> della **catena di stile** (left, firstLine, hanging); l'indent diretto sopravvive.

## 1. Scopo

Definire come `w:ind` (left, right, firstLine, hanging) restringe il filo di
spezzatura di R-03 riga per riga, e chiarire che `w:jc` non partecipa alla spezzatura.
È la regola del «quanto è larga la riga e da dove parte».

## 2. Origine della regola

Due fonti, tutte lato banco (10 nov 2026):

1. **Census + geometria x** (`probe4_indents.py` → `probe4-report.txt`): per la fetta
   text-only (26 documenti), inventory di `w:ind`/`w:jc` diretti e da stile, con la
   posizione x0/x1 reale di ogni riga del ref (f-05: unica portatrice di indent
   dirette; offset misurati 36,0 e 28,35 pt).
2. **Classi L3 delle righe** (`testbench\reports\lines-l3.txt`): 24 ¶ `hanging` + 3
   `first-line` divergenti perché la prima riga usciva dal filo — evidenza che gli
   indent devono entrare nella spezzatura (questa regola).

## 3. Che cosa dice lo standard (ECMA-376 / ISO 29500)

`w:pPr/w:ind` porta `w:left`, `w:right` (rientro del paragrafo), `w:firstLine`
(rientro addizionale della prima riga), `w:hanging` (rientro negativo della prima
riga: la prima riga sporge a sinistra). `firstLine` e `hanging` si escludono a vicenda
e `firstLine` vince se entrambi sono presenti. `w:jc` (left, center, right, both,
distribute) allinea le righe entro la larghezza disponibile. Lo standard non precisa
l'interazione con la spezzatura: la decide il golden (§4).

## 4. La regola

### 4.1 Larghezza del filo (D1)

La larghezza disponibile per la spezzatura (R-03) di una riga è:

```
larghezza_riga = larghezza_colonna − left − right        [twip]
```

con `left`/`right` risolti dalla cascata stili + dirette (contratto I-03,
`docx-styles`), per il paragrafo proprietario della riga.

### 4.2 La prima riga (D2)

Il margine sinistro effettivo della **prima riga** del paragrafo è:

```
prima_riga_left = left + firstLine        (se w:firstLine)
prima_riga_left = left − hanging          (se w:hanging)
```

`right` è invariato. Se entrambi `firstLine` e `hanging` sono presenti, vince
`firstLine` (semantica OOXML).

### 4.3 Le righe seguenti (D3)

Tutte le righe dopo la prima usano `left` (e `right`) come margini effettivi.

### 4.4 `w:jc` non spezza (D4)

L'allineamento (`left`/`both`/`right`/`center`) ridistribuisce lo spazio intra-riga
dopo la spezzatura: non cambia i punti di rottura né il numero di righe. Per il layout è
trasparente; il rendering PDF lo onora. (Evidenza indiretta: il golden L3 delle righe ha
riprodotto il flusso righe dei ref giustificati — `both`, 62 ¶ nella fetta — con la
sola larghezza.)

### 4.5 Gli indent sopravvivono ai confini di pagina (D5)

A differenza della `before` (R-12 D4), gli indent **non vengono mai azzerati** a inizio
pagina o dopo interruzioni: la prima riga di una ¶ spezzata che continua in pagina
nuova è una riga interna (usa `left`, D3); la prima riga della ¶ usa il rientro di
prima riga in qualunque pagina cada.

### 4.6 Il numPr senza lista spegne l'indent della catena di stile (**errata 13 nov 2026**)

Quando il paragrafo porta un `w:numPr` **con** `w:numId` (dell'effettivo: diretto o
dalla catena di stile) il cui valore è **0** o un numId che `word/numbering.xml`
**non definisce**, l'intero `w:ind` della catena di stile è **soppresso** per quel
paragrafo: left, firstLine e hanging non si applicano (D1–D3 calcolano sul filo di
colonna pieno). L'indent **diretto** (`w:ind` nel `w:pPr` del paragrafo) sopravvive
intatto. Un `w:numPr` senza `w:numId` (solo `w:ilvl`, o niente) resta «nessuna
numerazione»: la catena di stile si applica normalmente (R-01 par. 5).

> **Errata ratificata · 13 nov 2026** —
> Evidenza black-box: tre sonde (report
> 13 casi, base com-03 con gli stessi stili/numbering del corpus, golden
> LibreOffice 26.2.6.3 vs build corrente, xMin per riga via `pdftotext
> -bbox-layout`). Casi chiave (Δ dal margine): ListParagraph (left=720 di stile)
> + numId 102 dangling → golden **+0,00** (noi +36,00 — la classe numbering,
> 121 ¶); ListParagraph da solo → +36,00 (la catena si applica); indent
> diretto 720 + dangling → **+36,00** (il diretto sopravvive); **stile custom**
> ind 720 + dangling → +0,00 (la soppressione è del numPr, stile-agnostica);
> stile custom **firstLine**=720 + dangling → +0,00 anche in prima riga (cade
> l'intero `w:ind` di catena); numId **0** → +0,00 (il golden lo tratta come il
> dangling — deviazione dichiarata dalla lettura ECMA «rimozione numerazione»);
> numPr **senza** numId → +36,00 (nessuna numerazione, catena normale); numId
> **definito** con livello `left=1440 hanging=360` → marcatore a +54,00
> (= left−hanging) e seguenti a +72,00 (= left): la geometria di livello
> **sostituisce** l'indent di stile — questo ramo resta fuori MVP (§6).

### 4.7 Il rientro dello stile che porta l'elenco (L-LISTIND, 25 dicembre 2026)

Per un paragrafo con un `w:numId` definito il rientro si decide **voce per voce**, in quest'ordine:

1. `w:ind` diretto del paragrafo;
2. `w:ind` dello **stile che dichiara il `w:numId`** e degli stili basati su di esso (vince il più vicino al paragrafo);
3. `w:ind` del livello di numerazione.

Conta quindi dove è scritto il `w:numId`:

- un rientro dichiarato da uno stile **più in basso** di quello che porta il `w:numId` non vale: vince il livello;
- uno stile che ridichiara il `w:numId` riparte da zero, con il solo rientro proprio;
- un `w:numId` nel paragrafo annulla il punto 2;
- un `w:numPr` con il solo `w:ilvl`, nello stile o nel paragrafo, **non** annulla nulla.

`firstLine` e `hanging` sono una voce sola: chi dichiara uno dei due cancella l'altro ereditato. Il marcatore sta a
`left − hanging` (o `left + firstLine`) con i valori così risolti. `right` si eredita sempre. La regola è la stessa nel corpo
e nelle celle.

Misura: 36 casi (sonde 89 e 90), modalità 14 e 15, tutti entro 0,3 pt. Caso reale: `L4-160`, elenchi a 425 di stile su un
livello a 360.

**Errata (28 dicembre 2026, `sonda463.py`, 88 casi su 88).** Fra il punto 2 e il punto 3 c'è un passaggio in più: le voci che mancano si prendono dagli
stili sotto quello con l'elenco e dai docDefaults, **prima** che dal livello. Succede quando:

- lo stile con l'elenco, o uno basato su di esso, dichiara `left`, `firstLine` o `hanging` (il solo `right` non basta), oppure
- il paragrafo ha un `w:ind` qualsiasi, anche con il solo `right`, e non dichiara lui il `w:numId`.

Altrimenti vale il livello, come prima. Caso reale: L6-241, dove la prima riga di `Normal` sposta il numero di un elenco.

**L-OWNLISTIND (30 dicembre 2026, `sonda564.py` e `sonda565.py`, 870 casi su 870).** Il `w:numId` nel paragrafo annulla il punto 2 solo in parte. Se il
paragrafo dichiara anche un `w:ind` con almeno una voce (un `w:ind` vuoto non conta), le voci che lui non dichiara si prendono così:

- prima riga (`firstLine`/`hanging`): dal livello se lì non è zero, altrimenti dagli stili;
- `left`: dal livello se lì non è zero, altrimenti dagli stili; se il paragrafo dichiara `firstLine`, anche zero, vincono sempre gli stili.

Uno zero scritto nel livello vale come non dichiarato. Uguale in modalità 14 e 15; `w:lvlOverride` e `w:legacy` non cambiano nulla
(`sonda563.py`, 630 casi). Caso reale: L5-104, dove il pallino andava a capo più a destra e spostava le pagine seguenti.

### 4.7-bis I rientri si fondono voce per voce (L-INDMERGE, 28 dicembre 2026)

Fra docDefaults, stili e paragrafo ogni voce di `w:ind` si eredita **da sola**: chi dichiara solo `left` conserva `right` e la prima riga ereditati.
`firstLine` e `hanging` sono una voce unica: chi dichiara uno dei due cancella l'altro, anche nel paragrafo. Prima uno stile con un `w:ind` qualsiasi
cancellava tutto il rientro degli stili sotto. Evidenza: `sonda464.py`, 240 casi su 240 (prima 112). Documenti: L6-241, L4-143. Test:
`docx-styles/tests/numbering_style_indent.rs`.

### 4.8 Lo stile del marcatore (L-MARKSTYLE, 25 dicembre 2026)

Grassetto, corsivo e colore del marcatore si leggono, ognuno per conto proprio, in quest'ordine: `w:rPr` del
livello, poi segno di paragrafo (`w:pPr/w:rPr`), poi stile di paragrafo. Un valore spento (`w:val="0"`) e il colore
`auto` sono dichiarazioni a tutti gli effetti: vincono su chi sta sotto. Le proprietà delle parole non contano.

Evidenza: `TMP\confronto\sonde\sonda134.py`, 108 combinazioni, tutte uguali a LibreOffice 26.2.7.3. Documenti:
L4-088, L4-108. Test: `engine/tests/marker_chain.rs`. Non coperto: `w:themeColor` senza `w:val`.

### 4.9 L'etichetta vuota (L-EMPTYLABEL, 26 dicembre 2026, LibreOffice 26.2.7.3)

Un livello senza testo (`w:lvlText` vuoto, o formato `none` con i soli segnaposto) non disegna nulla ma **apre lo stesso la prima riga**. Il
testo parte da dove starebbe l'etichetta, `left − hanging` o `left + firstLine`, e da lì agisce `w:suff`:

- `tab` (anche se non dichiarato): avanza **sempre**, al primo fermo **oltre** quel punto, con i fermi di L-NUMSTOP (`left` con
  geometria sporgente, fermo del livello, fermi del paragrafo, poi griglia);
- `space`: uno spazio nel font dell'etichetta;
- `nothing`: nulla;
- pallino (`bullet`) senza testo: nulla, qualunque sia `w:suff`.

Le righe seguenti stanno a `left`. Vale nel corpo e nelle celle, modalità 14 e 15.

**Rientro non dichiarato.** Quello che il livello non dichiara vale **zero**: `left` e `hanging` senza `w:ind`, `hanging` in un `w:ind` con il solo
`w:left`. Errata della sonda D di T12f (360/360), non riprodotta neppure con il livello privo di `w:pPr` e lo stile rientrato
(`sonda319.py`). Il 360 resta per un livello che l'elenco non definisce, non rimisurato.

Evidenza: `sonda316.py`, `sonda317.py`, `sonda318.py`, `sonda319.py`. Nella 316 i casi `space` sembrano scartare di uno spazio perché la
misura lo conta come inizio del testo; la 317 legge la prima lettera e coincide. Documenti: L4-105 (stili «Def Term» e «Def Level 1»),
L4-102, L5-231. Test: `engine/tests/empty_label.rs`, `docx-styles/tests/numbering_geometry.rs`.

## 5. Casi limite

- `firstLine` = `hanging` = assenti: prima riga e seguenti allo stesso filo (D1/D3).
- `hanging` ≥ `left`: la prima riga può raggiungere il margine sinistro della colonna
  (f-05: hanging 567 + left 567 → prima riga al filo, successive a +28,35 pt ✓).
- Riga di continuazione dopo `w:br` di riga: è una riga interna (D3), il rientro di
  prima riga non si riapplica.
- Larghezza residua nulla o negativa dopo gli indent: scatta il taglio d'emergenza di
  R-03 D7 (rete di sicurezza; assente nel corpus).

## 6. Non copre (fuori MVP / lacune dichiarate)

- Indent negativi che sconfinano nel margine della pagina (assenti nel corpus).
- `w:ind` risolto dal numbering con **numId definito** (`w:ind` in `w:lvl`): la
  geometria di livello sostituisce l'indent di stile nel golden (sonda F:
  marcatore a left−hanging, testo a left) e il marcatore viene renderizzato —
  il numbering rendering resta post-MVP; il corpus ha **zero** ¶ con numId
  definito (lacuna dichiarata della numerazione). Il ramo **dangling** è invece coperto
  dal §4.6 (errata 13 nov 2026): la classe L3 delle righe `numbering` (121 ¶) nasceva
  dall'indent di stile che il golden non applica.
- `w:jc` distribute/justify-kashida e allineamenti verticali: post-MVP.
- Indent dentro tabelle/celle (fuori dal perimetro del gate di paginazione).

## 7. Evidenza (black-box, 10 nov 2026)

- **f-05** (unica ¶ della fetta con indent dirette): `left=720` ×3, `firstLine=567`
  ×3, `hanging=567`+`left=567` ×3. Nel ref (`probe4-report.txt`): offset sinistri
  36,0 pt (= 720 twips) ×8 e 28,35 pt (= 567) ×8; delta prima-vs-precedente
  −28,4 ×5 e +28,4 ×4 → **firstLine sposta solo la prima riga (+28,35),
  hanging porta la prima riga a left−hanging** (prima riga al filo = 0, successive a
  +28,35) ✓ D2/D3.
- Stili con indent definiti nei template (List/List2/List3, ListParagraph left=720,
  IntenseQuote left=right=936): presenti in tutti i 16 template synthetic+features e
  nei 10 laundered (nomi localizzati), ma **non referenziati da alcun ¶ della fetta
  text-only** — lo sono nei documenti 03–10 (fuori dal perimetro del gate di paginazione, classi L3 delle righe).
- `w:jc` diretti nella fetta: `both` ×62, `right` ×5, `center` ×3 (probabili leg-01/02
  e features); nessun effetto sul flusso righe rispetto alla sola larghezza ✓ D4.
- **Censimento della numerazione (13 nov 2026)**: 319 ¶ numerate
  nel corpus, **tutte** con numId dangling (101 ×45, 102 ×255, 103 ×19), tutte
  `pStyle=ListParagraph` con catena `ind left=720` e nessun indent diretto, 37
  documenti; `numbering.xml` definisce 1–9 (senza ind di livello) mai
  referenziati. Sonde `probe_numbering_indent{,2,3}.py` (13 casi): tabella del
  §4.6. Nel corpus zero ¶ con numId definito e zero numId=0 (la legge li copre
  per completezza, sonda round 3).

## L-INDCHARS — rientri in caratteri (26 dicembre 2026)

`w:leftChars`, `w:firstLineChars` e `w:hangingChars` del paragrafo, in centesimi di carattere:

- un carattere è largo quanto il corpo dello **stile di paragrafo predefinito**, qualunque sia quello del testo;
- vincono sui valori in twip; zero li lascia valere;
- con `hangingChars` il margine sinistro è `leftChars + hangingChars`: quello in twip non conta;
- in un elenco, `leftChars="0"` senza `w:left` toglie il margine del livello (vale quello dello stile, o 0) e
  `firstLineChars="0"` o `hangingChars="0"` toglie il rientro del livello. Se `w:left` c'è, non fanno nulla;
- **(28 dicembre 2026, `sonda493.py`, L2-17)** tolto il rientro di prima riga del livello torna quello dello stile
  (`firstLine` o `hanging`), o 0 se lo stile non ne ha. Con `w:right` sul paragrafo, anche zero, la prima riga resta
  quella del livello; `leftChars="0"` continua a valere.

Evidenza: `sonda169.py`, `sonda169b.py`, `sonda169c.py`. Documenti: L4-089, L4-090, L6-235.
Test: `docx-styles/tests/numbering_style_indent.rs`.
**Lacuna:** quelli scritti in uno stile non sono letti; in LibreOffice vincono anche sul `w:left` diretto.

## L-SUFFGLUE — testo incollato al numero (26 dicembre 2026)

Con `w:suff="space"` il testo comincia uno spazio dopo il numero, con `nothing` subito dopo, anche quando il numero
finisce prima del rientro. Solo la tabulazione porta al rientro. Le righe seguenti restano al rientro.
Vale nel corpo, nelle celle, nelle caselle e nelle note. Evidenza: `sonda282.py`, 18 casi su 18.

## L-LVLJC — allineamento del numero (26 dicembre 2026)

La posizione del numero (`left − hanging`, o `left + firstLine`) è il suo inizio, la sua metà con `center`, la sua fine
con `right` o `end`. La larghezza comprende lo spazio di `w:suff="space"`. Il numero può uscire dal margine. Dopo una
tabulazione il testo segue la legge di sempre (L-NUMSTOP), misurata dalla nuova fine del numero.
Evidenza: `sonda282.py`, `sonda283.py`. Documento: L4-105 (righe corrette da 67% a 87%).
**Lacuna:** se il numero a destra finisce esattamente sul rientro (`hanging` zero) il riferimento salta alla
tabulazione seguente, da noi il testo resta al rientro.

Test: `engine/tests/numbering_tab.rs`.

## L-PICBULLET — pallino d'elenco con un'immagine (28 dicembre 2026, LibreOffice 26.2.7.3)

Un livello con `w:lvlPicBulletId` disegna l'immagine del `w:numPicBullet` al posto del testo del livello:

- è alta **sempre 2,78 mm** (158 twip) e larga in proporzione alla misura dichiarata, che non conta per altro;
- poggia sulla linea di base, con 10 twip di margine sopra, a sinistra e a destra: la larghezza con i margini vale come larghezza del
  numero per L-NUMTAB e L-LVLJC;
- il corpo del livello e quello del segno di paragrafo non entrano nell'altezza della riga.

Un'immagine dichiarata ma non usata da nessun paragrafo resta fuori dal PDF. Un'immagine che non si legge lascia il testo del livello e dichiara il motivo. Vale nel corpo, nelle celle, nei riquadri e nelle note.
Evidenza: `sonda492.py`, da 0 a 31 casi su 35. Documenti: L2-17, L4-95, L5-132, L5-144, L5-145. Test: `engine/tests/picture_bullet.rs`.
Lacune: con `w:suff="space"` la riga di LibreOffice scende di altri 57 twip; senza `w:defaultTabStop` la griglia del riferimento è di
720 twip, da noi di 709.

## L-SKIPLVL — livelli saltati e ripartenze (28 dicembre 2026, LibreOffice 26.2.7.3)

1. Quando il primo paragrafo di un elenco sta a un livello profondo, i livelli sopra mai usati prendono il loro `w:start` e contano
   come già usati: dopo «1.1.» il livello superiore dà «2.», non «1.»; dopo «1.1.1.» il secondo livello dà «1.2.».
2. Un `w:num` riparte una volta sola: al suo primo paragrafo di un livello che ha `w:startOverride`. Gli altri `startOverride` dello
   stesso `w:num` non agiscono mai, e i livelli sopra riempiti dalla voce 1 prendono il `w:start` del livello, non l'override.
3. Un livello a pallino conta come gli altri: riempie i livelli sopra e azzera quelli sotto. Un `%N` che lo richiama è vuoto («1..1.»).

Evidenza: `sonda499.py` (164 casi) e `sonda500.py` (80 casi). Documento: L2-23. Test: `engine/tests/list_overrides.rs`.
**Lacune:** un pallino senza testo (`w:lvlText` vuoto) e un `%N` verso un livello più profondo mai usato non sono misurati.

## L-NUMFMT — formati di numero (28 dicembre 2026, LibreOffice 26.2.7.3)

- `decimalZero` scrive almeno due cifre: «01», «10», «100».
- `custom` con `w:format` «001, 002, 003, ...», «0001, 0002, 0003, ...» o «00001, 00002, 00003, ...» scrive almeno 3, 4 o 5 cifre.
- Ogni altro `custom`, anche senza `w:format`, fa **scartare il livello**: da lì in giù l'elenco ha i livelli predefiniti, cioè testo
  «%N.» in decimale, inizio 1, `left` = 720 + 360 × livello e `hanging` = 360, qualunque cosa dichiari il file. Vale anche per un
  livello sostituito da `w:lvlOverride`. I livelli sopra restano quelli dichiarati.
- In `mc:AlternateContent` conta il ramo `mc:Choice` con `Requires="w14"`; senza, `mc:Fallback`.
- Senza `w:numFmt`, e con `hex`, `numberInDash`, `decimalEnclosedParen`, `decimalEnclosedFullstop`, `decimalHalfWidth`,
  `decimalFullWidth`, `bahtText`, `dollarText`, `thaiNumbers`, `hindiNumbers`, il livello conta in cifre normali.

Sostituisce la lettura precedente (un formato avvolto sposta il riquadro a destra di `hanging`): la sonda di allora dichiarava
360/360, dove i due effetti coincidono.
Evidenza: `sonda502.py`–`sonda505.py`. Documenti: L2-14, L2-23. Test: `docx-styles/tests/number_formats.rs`,
`engine/tests/list_overrides.rs`.
**Lacune:** `ordinal`, `ordinalText`, `cardinalText` (seguono la lingua), `chicago`, `russianLower`, `russianUpper` e i formati
asiatici, ebraici e arabi sono misurati ma non resi: restano dichiarati fra i motivi. Un valore inventato conta in cifre normali
in LibreOffice, da noi resta un motivo.

## L-CENTERTAB — tabulazioni centrate nel corpo del testo (29 dicembre 2026, LibreOffice 26.2.7.3)

1. Il testo dopo la tabulazione si centra sulla fermata `center`, misurata dal margine della colonna e non dal rientro. Gli spazi
   prima della tabulazione seguente contano nella larghezza; quelli in fondo al paragrafo no, salvo nei giustificati.
2. Se così coprirebbe il testo che precede, gli si accoda. La tabulazione seguente parte da dove quel testo finisce.
3. Serve sempre la fermata più vicina a destra, di qualunque tipo; dopo l'ultima dichiarata vale la griglia di 720 twip.
4. Se il testo è più largo dello spazio rimasto va a capo a parole, e le righe seguenti usano tutta la larghezza del paragrafo.
5. L'allineamento del paragrafo si applica dopo e sposta la riga intera: in un paragrafo centrato, metà dello spazio che resta a
   destra dell'ultimo testo.

Prima la tabulazione valeva uno spazio, e con una fermata a destra il testo finiva su quella.

Evidenza: `sonda522.py` 151 su 248 (prima 29), `sonda523.py` 113 su 160 (prima 8). Documento: L4-137.
Test: `engine/tests/tab_stops.rs`.
**Lacune:** fermate `decimal`; puntini guida davanti a un testo centrato; fermate sul margine destro o oltre; una tabulazione che
non sta sulla riga e riparte su quella nuova, se le fermate sono anche a destra o centrate; lo spazio dell'a capo, che LibreOffice
conta nel centrare la prima riga (1,3 pt); i paragrafi con immagini o formule in linea, che conservano lo spazio semplice.

## L-ENDHANG e L-SLANTPLACE — dove finisce una riga a destra o al centro (30 dicembre 2026)

Sonde `567`, `570`, `571` (LibreOffice 26.2.7.3), nel corpo, nelle celle e in testata; caso reale L4-141.

- **L-ENDHANG.** Gli spazi in fondo alla riga non contano: la riga a destra finisce col suo ultimo carattere visibile, come
  già quella centrata. Vale per uno o più spazi, anche in un tratto a parte, prima di un a capo manuale, e per il testo che
  chiude il paragrafo dopo una tabulazione a destra. Lo spazio fisso (U+00A0) invece conta.
- **L-SLANTPLACE.** Con `compatibilityMode` ≥ 15 il margine di L-SLANTFIT (R-03: un dodicesimo dell'altezza naturale di riga,
  in twip interi) vale anche per il posto: se l'ultimo carattere visibile è corsivo, la riga a destra si ferma prima di quel
  margine e quella centrata si sposta della metà. Uguale dopo una tabulazione a destra o al centro. A sinistra non cambia nulla.

- **Righe con tabulazioni** (sonda `573`, caso reale L4-118): le tabulazioni contano sempre nella larghezza, anche in fondo alla
  riga. Spazi e corsivo dopo l'ultima tabulazione seguono le due leggi qui sopra; gli spazi contano solo se dopo la tabulazione
  non c'è altro. Prima le righe centrate con una tabulazione in fondo si centravano sul solo testo.

**Lacune:** spazio fisso in fondo a una cella in modalità 14 o precedente (in LibreOffice lì non conta); righe con immagini o
equazioni dopo il testo; soli spazi dopo una tabulazione al centro; due tabulazioni con una sola fermata a destra, nel corpo;
testo da destra a sinistra non misurato.

### L-ENDFIELD — lo spazio subito dopo un campo (30 dicembre 2026)

Sonda 576. Se l'ultimo testo della riga che chiude il paragrafo è il valore
di un campo (numero di pagina, totale delle pagine, data), il **primo** spazio
che lo segue conta nella larghezza letta dall'allineamento a destra e al
centro; gli altri sporgono come al solito. In quel caso il margine corsivo di
L-SLANTPLACE non si aggiunge. Vale in modalità 14 e 15, anche dopo una
tabulazione. Un segnalibro, un collegamento o un controllo di contenuto non
hanno questo effetto; testo dopo il campo riporta alla regola generale.

**Lacune.** La regola è applicata nelle testate e nei piè di pagina, dove il
campo è riconoscibile nel modello. Nel corpo il risultato memorizzato arriva
come testo comune e lo spazio sporge (uno spazio di differenza). Le righe
interne di un paragrafo non sono state misurate.

## L-TABWALK — il testo di una riga con tabulazioni (31 dicembre 2026)

In LibreOffice il testo prima e dopo una tabulazione si posa come quello di ogni altra riga: due ventesimi di punto a destra della sua
origine, poi un passo intero per lettera. Da noi seguiva ancora il vecchio calcolo in virgola mobile, senza i due ventesimi: la prima
lettera stava 0,1 pt a sinistra e lo scarto cambiava lungo la riga. Misura (`TMP\handover\mossi.py`, i caratteri di 387 documenti
che si sono mossi, contro il riferimento): circa 120 000 più vicini, quasi tutti esatti; circa 9 000 più lontani, per lo più in righe
già spostate per altre cause.

Il testo allineato a destra finisce sulla tabulazione con la sua larghezza troncata al ventesimo di punto, non arrotondata: inizio riga e
numero di pagina sono esatti in 674 righe d'indice su 674 (24 documenti, escluso L4-52 che è già spostato per altro). Vale anche per
il testo accanto a un'immagine sulla stessa riga (`sonda498.py`, 526 parole su 579 esatte, le altre entro due ventesimi).

I puntini di una tabulazione fanno eccezione: partono dalla penna senza i due ventesimi, troncata, e tengono il passo che riempie il
posto. In L3-35 il numero di pagina torna così staccato dai puntini.

Test: `engine/tests/tab_walk.rs`.

## L-SHIFTRETURN — la riga prima di un a capo manuale

Sonda `sonda677.py` (62 casi, LibreOffice 26.2.7.3), dal caso L1-11.

- In un paragrafo giustificato la riga chiusa da un a capo manuale (`w:br`) **riempie la casella** come una riga spezzata: vale nel corpo, nelle celle, nei riquadri, con rientri e con spazi unificatori.
- Lo spazio prima dell'a capo non prende parte.
- Una parola sola resta dov'è.
- La riga prima di un salto di pagina resta naturale, come l'ultima del paragrafo.
- Se le impostazioni del documento hanno `w:compat/w:doNotExpandShiftReturn`, la riga resta naturale. L'impostazione vale con `compatibilityMode` 14 e 15.

Dichiarazione: note e testate seguono la stessa legge per coerenza, senza misura. Il motore legge l'impostazione da solo (`shift_return.rs`): non compare nel modello pubblico.

## L-LASTTAB — la riga giustificata con tabulazioni

Sonda `sonda678.py` (14 casi, 13 esatti).

- Si allargano **solo gli spazi dopo l'ultima tabulazione**, che si dividono tutto il posto fino al margine. Quello che sta prima resta naturale.
- Gli spazi subito dopo la tabulazione prendono la loro parte.
- Se l'ultima tabulazione è destra o centrata, o se dopo non c'è testo, la riga resta naturale.

Lacune: il passo predefinito nelle celle senza `w:defaultTabStop` (709 contro 720 twip, nessun documento); le righe compresse con tabulazioni, non misurate a parte.
