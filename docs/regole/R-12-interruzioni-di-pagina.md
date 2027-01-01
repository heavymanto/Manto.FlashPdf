# R-12 — Interruzioni di pagina

> **Stato: ratificata** · 10 nov 2026 — derivata black-box con le decisioni D1–D9
> (lacune §6 dichiarate), su sola evidenza del banco (sonde DOCX → LibreOffice 26.2.6.3 →
> PDF → poppler 25.07.0 `pdftotext -bbox-layout` + corpus leg-02/f-10/f-12/f-14; nessun
> sorgente LibreOffice letto né tradotto). Serve per: l'impaginazione (crate `layout`) ·
> Test: L1 unitari + L3 conteggio pagine della fetta text-only e stress · Da qui si cambia
> solo con ADR.

## 1. Scopo

Definire quando una riga passa alla pagina successiva: l'area di pagina, il criterio
d'ingresso, il destino della `before` a inizio pagina, il controllo vedove/orfane
(`w:widowControl`), i vincoli di `w:keepNext`/`w:keepLines`, e il comportamento delle
interruzioni esplicite (`w:br type=page`, section break). È la regola del «quando si
gira pagina».

## 2. Origine della regola

Tre fonti, tutte lato banco (10 nov 2026):

1. **probe2b** (`probe2b-report.txt`): round 1 di calibrazione — capacità pagina 54
   righe (Cambria 11 single, passo 12,90, area 70,90–771,00 pt), prima riga a
   text_top esatto.
2. **probe2c** (`probe2c-report.txt`): round 2, 17 pagine, blocchi separati da hard
   break: T1/T2 (before a inizio pagina), P1/P2 (before nel fit), W1–W4 (orphan/widow
   × widowControl on/off), K1/K2 (keepNext/keepLines).
3. **Corpus** (`probe3-report.txt`, allineamento ¶→righe 26/26): leg-02 (break
   geometrico ¶11/¶12), f-10 (widow control su ¶ a 2 righe), f-12 (br page +
   Heading1 before=480), f-14 (section break nextPage).

## 3. Che cosa dice lo standard (ECMA-376 / ISO 29500)

`w:sectPr` porta `w:pgSz` e `w:pgMar` (geometria), `w:type` (kind del salto sezione,
default `nextPage`). `w:br w:type="page"` interrompe la pagina. `w:widowControl`
attiva/disattiva il controllo vedove/orfane (default attivo). `w:keepNext` tiene il
paragrafo con il successivo, `w:keepLines` impedisce la spezzatura interna. Lo
standard non quantifica il controllo vedove/orfane né il destino della spaziatura a
inizio pagina: lo decide il golden (§4).

## 4. La regola

### 4.1 Area di pagina (D1)

Per ogni sezione: `area_testo = pgSz − pgMar` (top/bottom/left/right, twips). Header e
footer vivono nel margine e **non riducono l'area** (la fetta text-only non ha
contenuti header/footer; il traboccare dell'header nel corpo è fuori MVP).

### 4.2 Criterio d'ingresso (D2)

Una riga entra nella pagina corrente se:

```
baseline + D(riga) ≤ limite_inferiore        [twip interi]
```

La `before` del paragrafo concorre al posizionamento (e quindi al fit) della prima
riga: la prima riga entra se `baseline_ultima_precedente + D + max(after, before) +
A + D ≤ limite` (D1 di R-04 per il confine). L'extra leading delle interlinee
multiple (R-02) sta nel passo verso la riga successiva e **non** nell'ingombro della
riga corrente.

### 4.3 La riga che non entra (D3)

Apre una pagina nuova: prima baseline = `text_top + A(riga)`. Il flusso riprende
dalla riga respinta (nessuna riga si perde, nessuna riordina).

### 4.4 `before` soppressa a inizio pagina (D4)

Dopo break naturale, hard break (`w:br type=page`) e section break, la `before` della
prima ¶ che apre la pagina **non è applicata** (baseline = text_top + A). La `before`
resta invece applicata a inizio documento (R-04 D5). Simmetricamente, l'`after`
dell'ultima ¶ della pagina non consuma spazio (R-04 D6).

### 4.5 Controllo vedove/orfane (D5, `w:widowControl`, default ON)

Una ¶ spezzata deve avere **almeno 2 righe per lato**:

- se in fondo alla pagina resterebbe una sola riga (orfana), o in cima alla pagina
  successiva ne arriverebbe una sola (vedova), il punto di rottura **arretra** finché
  entrambi i lati hanno ≥ 2 righe;
- se ciò è impossibile (residuo insufficiente per 2 passi, o ¶ di 2–3 righe), la ¶ va
  **intera** in pagina nuova (0 + n).

Con `w:widowControl w:val="0"` il break è geometrico puro (solo D2/D3).

### 4.6 `w:keepNext` (D6)

Se la prima riga della ¶ successiva non entra nella stessa pagina, la ¶ con
`w:keepNext` si sposta intera in pagina nuova, ricorsivamente su catene di ¶
keepNext.

### 4.7 `w:keepLines` (D7)

La ¶ con `w:keepLines` non si spezza mai: se non entra intera nel residuo, va intera
in pagina nuova. Prevale su D5 (il vincolo di interezza è più forte del vincolo
2+2).

### 4.8 Interruzione esplicita di pagina (D8)

`w:br type=page` chiude la pagina corrente: la riga che contiene il break termina lì;
il contenuto successivo riparte da D3 (pagina nuova, `before` soppressa per la prima
¶, D4).

### 4.9 Section break (D9)

La ¶ che porta `sectPr` nel proprio `pPr` chiude la sezione (la ¶ stessa appartiene
alla sezione che chiude). La sezione successiva inizia secondo `w:type`; assente =
`nextPage` = pagina nuova con la propria geometria (D1). Il valore modellato di
`w:cols` segue R-15 (vince il primo), ma il rendering a colonne multiple resta fuori
MVP.

#### La pagina di una sezione continua (L-CONTPAGE)

Una sezione `continuous` con lo stesso formato della precedente **resta sulla pagina
che trova**. Margini alto e basso, distanza dell'intestazione e del piè sono quelli
della sezione che ha aperto la pagina, anche sulle pagine nuove che la sezione
continua riempie; quelli scritti nel suo `sectPr` non contano. Una catena di sezioni
continue tiene la pagina della prima.

Eccezione: se la sezione porta riferimenti propri a intestazioni o piè **e** contiene
un'interruzione di pagina esplicita (`w:br w:type="page"` o `w:pageBreakBefore`), da
quell'interruzione valgono i suoi margini e le sue distanze. Senza riferimenti propri
l'interruzione non cambia nulla, e i riferimenti da soli nemmeno.

**Margini laterali (28 dicembre 2026).** Vale lo stesso per il sinistro e il destro, quindi per la larghezza di righe, colonne e tabelle. Quando la
sezione passa alla propria pagina con un'interruzione, i blocchi prima dell'interruzione vanno a capo con i margini della pagina vecchia, gli altri
con quelli nuovi. Evidenza: `sonda456.py` e `sonda457.py`, 96 casi. L4-160: 100% di righe uguali.

Lacune dichiarate: un paragrafo con l'interruzione **in mezzo** al testo va a capo tutto con i margini vecchi, anche dopo l'interruzione; una sezione
a più colonne che cambia pagina usa da subito le proprie.

Lacuna dichiarata: se il testo di una sezione che cambia pagina supera la pagina già
prima dell'interruzione, le pagine intermedie usano da subito i margini nuovi. Caso
non misurato.

Evidenza: `TMP\confronto\sonde\sonda131.py` (24 casi: margini, distanze, `titlePg`,
colonne) e `sonda133.py` (16 casi: interruzioni × riferimenti), identici in
LibreOffice 26.2.7.3 e 26.8.3.1. Documenti: L4-161, L4-160, L5-187.

#### Il lato di pagina va al formato standard (L-PAPERSIDE)

Misurato il 26 dicembre 2026. LibreOffice porta **ciascun lato** di `w:pgSz`, per conto suo, al lato di un formato standard distante al
massimo **0,43 mm** (in centesimi di millimetro arrotondati), e impagina con il lato così corretto: una pagina larga 11899
o 11920 twip è larga 11906. Larghezza e altezza usano lo stesso elenco; l'orientamento non conta.

I lati, in centesimi di millimetro:
5700 6200 7400 8100 8800 9208 9842 10000 10478 10500 11000 11400 11430 12065 12500 12800
13000 13970 14000 14288 14800 15750 15875 16200 16510 17500 17600 18000 18200 18415 19050 19500
19700 20000 20300 21000 21519 21590 22000 22542 22700 22860 22900 23000 24130 25000 25400 25700
26000 26352 26670 27000 27300 27517 27940 28000 29210 29700 30480 30500 32233 32400 33000 33020
33867 35300 35560 35600 36400 37782 38100 42000 43180 45720 45800 48700 50000 55880.

Quando due lati sono a portata vince un ordine fisso, non la distanza: 140 su 139,7; 229 su 228,6; 114 su 114,3; 215,9 su 215,2;
279,4 su 280; 458 su 457,2. Perdono contro ogni vicino 105, 304,8, 330 e 356.

Evidenza: `sonda177.py` (55 sezioni su 55), `sonda178.py` (2391 misure da 3000 a 31680 twip, tutte riprodotte). Fuori da
questo intervallo il lato resta quello dichiarato (**lacuna**). Test: `engine/tests/page_format_canonical.rs`.

## 5. Casi limite

- **Prima pagina**: il flusso inizia a `text_top + before(prima ¶) + A` (R-04 D5).
- **¶ che apre pagina con keepNext × keepLines**: entrambi i vincoli si cumulano
  (l'intero blocco si sposta).
- **¶ vuota a fine pagina**: avanza di un passo (R-04 D3); se non entra, chiude la
  pagina senza aprirne contenuto visibile.
- **Documento che finisce esattamente al limite**: nessuna pagina vuota finale
  (l'ultima pagina è quella che contiene l'ultima riga).
- **¶ di una riga sola che non entra**: pagina nuova, nessun coinvolgimento di D5
  (una ¶ di 1 riga non si spezza).

## 6. Non copre (fuori MVP / lacune dichiarate)

- Colonne multiple, `w:type continuous`, oggetti floating, note a piè di pagina,
  tabelle come ancore di impaginazione: post-MVP.
- Header/footer che traboccano nel corpo (fetta pulita, zero contenuti).
- Interazione keepNext × widow control simultanei sullo stesso confine: il caso
  semplice è coperto da K1; la catena lunga con spezzatura interna è lacuna
  dichiarata.
- `w:br type=column` e interruzioni di colonna: fuori MVP (R-15).

## 7. Evidenza (black-box, 10 nov 2026)

Sonda `probe2c` (A4 com/tec: area 70,90–771,00 pt; Cambria 11 single, passo 12,90;
capacità 54 righe — `probe2b-report.txt` round 1):

| prova | caso | risultato |
|---|---|---|
| capacità | 54 mono-riga | yMax 54ª = 767,49 ≤ 771 ✓; 55ª 780,99 > 771 ✗ (D2) |
| T1 | before=240, prima ¶ dopo break naturale | yMin = 70,90 esatto → **before soppressa** (D4) |
| T2 | before=240 dopo `w:br type=page` | yMin = 70,90 → **before soppressa** (D4, D8) |
| P1 | before=3, residuo 16,41 | entra: 754,59 + 3 + 12,90 = 770,49 ≤ 771 ✓ al centesimo (D2: il before concorre) |
| P2 | before=300, residuo 16,41 | pagina nuova (D2/D3) |
| W1 | orphan (1 riga in fondo), control ON | **0+5**: ¶ intera in pagina nuova (D5) |
| W2 | widow (1 riga in cima), control ON | **3+2**: rottura arretrata (D5) |
| W3 | orphan, control OFF | **1+4**: geometrico puro |
| W4 | widow, control OFF | **4+1**: geometrico puro |
| K1 | keepNext (heading che entrerebbe) | **tirata in pagina nuova** col ¶ seguente (D6) |
| K2 | keepLines (split 2+3 permesso) | **0+5**: ¶ intera in pagina nuova (D7) |

Corpus (`probe3-report.txt`, allineamento ¶→righe 26/26 sulla fetta):

- **leg-02** (synthetic e laundered, 2 pagine): break geometrico fra ¶11 e ¶12
  (¶12-L1 avrebbe baseline+D ≈ 767 > limite 756,85); ¶12 intera in pagina 2 dal top
  85,05 (D2/D3). Gap inter-¶ = passo 14,80 + after 10 (docDefaults) — R-04 ✓.
- **f-10** (2 pagine, nessun br): ¶08 (2 righe) intera in pagina 2 — lo split sarebbe
  stato 1+1, vietato da D5; lo spazio residuo (26,01) avrebbe fatto entrare la prima
  riga (10 + 12,90 ≤ 26,01) ✓ D5 su caso reale.
- **f-12** (brPage=2): Heading1 `before=480` a inizio pagina dopo `br type=page` →
  yMin = top + 0,26 (solo Δ A−winAsc del Calibri 14 del canale) → **before soppressa
  anche qui** ✓ D4/D8; le ¶ vuote con br chiudono la pagina senza consumarne una
  nuova.
- **f-14** (2 sezioni): `sectPr` nel pPr di una ¶ vuota → sezione 2 (formato ridotto,
  limite inferiore 524,40) inizia a pagina nuova dal top ✓ D9/D1.

## 8. L-CHAINTOP — una catena più lunga della pagina (30 dicembre 2026, LibreOffice 26.2.7.3)

Precisa D6 (§4.6) su pagine a una colonna:

- La catena di paragrafi `w:keepNext` che non entra va **intera** in pagina nuova, qualunque sia la sua lunghezza.
- Una catena che **apre già la pagina** non si sposta più, nemmeno in parte: riempie la pagina e continua su quelle dopo.
- Un paragrafo `w:keepNext` non si spezza mai tra due pagine, come se avesse `w:keepLines`, con o senza controllo vedove. Fa eccezione
  quello che apre la pagina e da solo non ci sta.

Errata: prima la catena in cima si spostava lasciando il solo primo paragrafo, e lo ripeteva a ogni pagina.

Evidenza: `sonda599.py` (156 casi su 156, prima 58) e `sonda600.py` (102 su 112, prima 57), modalità 14 e 15. Documento: L5-60, da 180 a
178 pagine come LibreOffice. Test: `layout/tests/keepnext_chain.rs`.

**Lacune:**
- con più colonne resta la regola precedente (ADV1-C, L-KEEPCOL);
- se in `styles.xml` manca del tutto `w:pPrDefault` e nessuno dichiara `w:widowControl`, LibreOffice non applica il controllo vedove
  (`sonda602.py`, 140 casi su 144); noi sì. È la causa dei 10 scarti della `sonda600.py`. Tra i documenti reali: L6-86 e L6-87, di una pagina.

## 9. L-PAGESIDE — il lato della pagina e i fogli bianchi (1 gennaio 2027, LibreOffice 26.2.7.3)

Una sezione `oddPage` o `evenPage` comincia su un foglio dispari o pari. Il foglio bianco che serve non si stampa ma **conta**: avanza il
numero di pagina e rovescia il lato di quelle dopo. Il lato sceglie la testata pari o dispari, gli spazi fra paragrafi di inizio pagina e i
margini speculari:

- la prima pagina del documento sta sul lato dispari, qualunque sia il suo numero;
- poi decide la parità di `w:pgNumType w:start`, se la sezione lo dichiara e non è continua; altrimenti il lato si alterna.

Evidenza: `sonda693.py`. **Differenze volute:** `NUMPAGES` conta solo le pagine stampate (LibreOffice anche i fogli bianchi); `w:start` di
una sezione continua vale dalla pagina seguente (LibreOffice lo ignora); con `w:titlePg` una prima testata ereditata si mostra
(LibreOffice mostra quella normale). Documenti: L4-52, L5-118, L2-25. Test: `engine/tests/page_side.rs`.

## 10. L-MIRROR — i margini speculari (1 gennaio 2027, LibreOffice 26.2.7.3)

Con `w:mirrorMargins` nelle impostazioni, le pagine del lato pari (L-PAGESIDE) scambiano il margine sinistro, rilegatura compresa, con il
destro. Il testo resta largo uguale: tutta la pagina, testata e piè compresi, si sposta di `destro - sinistro`. Restano fermi gli oggetti
ancorati alla pagina (`relativeFrom="page"`).

Evidenza: `sonda695.py`, margini diversi con e senza rilegatura. Documenti: L5-118, L4-52, L4-160, L4-161. Test:
`engine/tests/mirror_margins.rs`. **Lacuna:** i riquadri nelle celle ancorati alla pagina si spostano con la cella; `leftMargin` e
`rightMargin` valgono ancora come `margin`.
