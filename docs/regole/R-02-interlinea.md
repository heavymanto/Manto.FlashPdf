# R-02 — Interlinea: il passo verticale fra le righe

> **Stato: ratificata** · 10 nov 2026 — derivata black-box con le decisioni D1–D9
> (D7 = `atLeast` ratificata su sola evidenza di sonda, lacuna §5.1 dichiarata), su sola
> evidenza del banco (sonde DOCX → LibreOffice 26.2.6.3 → PDF → poppler 25.07.0
> `pdftotext -bbox-layout`; nessun sorgente LibreOffice letto né tradotto). Serve per:
> il crate `shaping` (righe) · Test: L1 unitari + L2 golden (bascule) · Da qui si cambia
> solo con ADR.

> **Errata ratificata · 10 nov 2026**: il §6
> dichiarava «kerning assente dal corpus» — falso. Il congelamento delle baseline L3 ha
> documentato
> `w:kern val=28` presente a 26 pt sugli stili Title/Titolo di 11 ¶ del corpus (classe
> attesa `title-tracking`): `val=28` è la soglia in half-point (14 pt) sotto la quale il
> kern è disattivo — coerente con kern-off a corpo 10–11 (sonde) e kern attivo a 26
> (titoli). La politica kern-off resta valida per il corpo (evidence-based, §7); kern sopra
> soglia di corpo e tracking restano post-MVP (lacuna dichiarata nel report TDD dello shaping).

> **Nota di chiarimento ratificata · 11 nov 2026 (stadio RED del layout, sonda probe5b)**:
> l'extra «calcolato sulla riga in arrivo» (§4.4) vale **entro lo stesso paragrafo**.
> La prima prova con single diversi fra righe consecutive (transizioni 26 pt ↔ 11 pt
> nella stessa ¶, probe5b Q07/Q08) lo conferma: 18,85 e 32,45 esatti con l'extra del
> single della riga in arrivo. Al **confine fra paragrafi** l'extra che sopravvive nel
> passo è invece quello dell'**ultima riga del paragrafo che parte** (regola e single
> di A) — legge al confine in R-04 §4.1 errata. La formula intra-¶ e
> `shaping::line_advance_tw` restano **invariate**; il passo di confine ha la sua
> funzione dedicata (`shaping::boundary_advance_tw`, emendamento I-05).

> **Errata ratificata · 10 nov 2026 (scoperta trasversale)**: le sonde che
> validarono la formula misuravano **Cambria**, non Calibri: i run ereditati senza
> `w:rFonts` risolvono il tema minor del template del generatore (python-docx), che è
> Cambria (il major è Calibri; coerenza col censimento font del corpus: «Cambria 78 PDF»,
> «Calibri 65 PDF» = heading/major). La formula è per-faccia e resta **invariata e
> confermata su tre facce** con le hhea reali dei TTF del banco:
> Cambria 11 single = 12,90 pt ✓, Calibri 11 = (1536+452+512)/2048×11 = 13,43 ✓,
> Calibri Light 26 = 31,74 ✓. Nota di canale: la bbox di poppler
> (`-bbox`/`-bbox-layout`) è alta `winAsc+winDesc` (Calibri 11: 13,42 ✓), quindi la
> baseline si ricostruisce dal ref come `baseline = yMin + winAsc_pt`; il modello
> continua a usare le hhea di cui sopra. Il docDefaults del template porta
> `after=200, line=276 auto`: il corpo del corpus viaggia a interlinea 1,15 (passo
> misurato 14,80 su leg-02 ✓) — dettaglio registrato in R-04 §7.

## 1. Scopo

Definire il passo verticale fra due righe consecutive **dello stesso paragrafo**: da quali
metriche del font nascono ascesa e discesa di un run, come si costruisce la scatola di una
riga mista, quale formula lega il `lineRule` (`auto`/`atLeast`/`exact`) al passo osservato,
e dove cadono gli arrotondamenti. È la regola del «quanto scende la baseline».

## 2. Origine della regola

Quattro fonti, tutte lato banco (10 nov 2026; numeri salienti al §7):

1. **probe1** (`probe-report.txt`): matrice lineRule × corpo (9/10/11/16/26 pt) × 6 famiglie
   del banco (Calibri, Calibri Light, Cambria, Consolas, Georgia, Trebuchet MS); verifica
   kerning (`w:kern`), legature e `vertAlign`.
2. **probe3** (`probe3-report.txt`): 38 punti M1–M38 con righe **miste** per famiglia e
   corpo — verifica della formula del passo e della collocazione del gap.
3. **Censimento del corpus** (`testbench\reports\lines-census.txt`, 78 documenti; tool
   `testbench\tools\census_lines.py`, promosso da scratch): che cosa del §4 il corpus
   esercita davvero (e che cosa no).
4. **Metriche dei font** (`metrics-out.txt`, ttf-parser sulle facce di sistema del banco):
   tabella hhea/typo/win per le 6 famiglie, per decidere *quale* metrica usa il golden.

## 3. Che cosa dice lo standard (ECMA-376 / ISO 29500)

`w:pPr/w:spacing` porta `w:line` (twentieths of a point) e `w:lineRule`
(`auto` | `atLeast` | `exact`): `auto` interpreta `w:line` come multiplo dell'interlinea
singola (240 = 1×, 276 = 1,15×, 360 = 1,5×); `atLeast` come minimo assoluto in twips;
`exact` come altezza esatta della riga in twips, anche a costo di tagliare il contenuto.
Lo standard **non** dice quale metrica del font definisca l'altezza della riga né come si
combinino run diversi: questo lo decide il golden, nero su bianco al §4.

## 4. La regola

### 4.1 Metriche del run (D1, D2)

Per un run con faccia risolta da R-10 (famiglia F, upm U) a corpo `s` pt:

```
ascesa(run)  = (hhea_asc + hhea_gap) / U × s     [pt]
discesa(run) = (−hhea_desc)        / U × s       [pt]   (hhea_desc è negativo nel file)
single_tw(run) = round( (hhea_asc + hhea_gap − hhea_desc) / U × s × 20 )   [twip]
```

- la metrica è **hhea** (Horizontal Header), non OS/2 typo né win (D1);
- il **line gap va nell'ascesa**, non nella discesa e non ripartito (D2).

### 4.2 La scatola di riga (D3)

Una riga è l'insieme di run che condividono la baseline. La riga non ha altezza propria:
è una coppia

```
A(riga) = max sulle ascese dei run della riga      [pt]
D(riga) = max sulle discese dei run della riga     [pt]
```

Ogni run porta il proprio gap dentro la propria ascesa; vince il max (D3).

### 4.3 Il passo fra le righe (D4)

Fra la riga *i* e la riga *i+1* (stesso paragrafo):

```
passo(i → i+1) = round_twips( D_i + A_{i+1} ) + extra_{i+1}        [twip]
round_twips(x_pt) = round( x_pt × 20 )        (arrotondamento al twip più vicino)
```

Il termine naturale **usa l'ascesa della riga successiva**: la distanza fra baseline è
«quanto scendo sotto la riga sopra» + «quanto salgo sopra la baseline sotto», e il secondo
pezzo appartiene alla riga che arriva. `extra` dipende dal `lineRule` del paragrafo ed è
sempre calcolato con i valori della **riga successiva** (D4).

### 4.4 Il «single» di riga (D5)

```
single_tw(riga) = max sui run della riga di single_tw(run)         [twip]
```

Per righe monofonte coincide con `single_tw` dell'unico run; per righe miste vince il
run con il single più grande, non il run dominante dell'ascesa né una media (verifica M18).

### 4.5 `lineRule = auto`, `w:line = L` (D6)

```
extra_{i+1} = trunc( (L − 240) / 240 × single_tw(riga i+1) )       [twip]
```

L = 240 → extra = 0 (interlinea singola); L = 276 (default del corpus) → extra =
trunc(0,15 × single); L = 360 → extra = trunc(0,5 × single).

### 4.6 `lineRule = atLeast`, `w:line = N` (D7)

```
extra_{i+1} = max( 0, N − single_tw(riga i+1) )                    [twip]
```

Il confronto è fra `N` e il single della riga che arriva, non col passo naturale: se la
riga mista è già più alta del suo single, il passo resta quello naturale.

### 4.7 `lineRule = exact`, `w:line = N` (D8; **errata 12 nov 2026**)

```
extra_{i+1} = N − round_twips( D_i + A_{i+1} )                     [twip]
```

Il passo è `N` esatto: il contenuto non conta, `extra` può essere negativo (righe
attaccate o sovrapposte, glifi che si toccano).

> **Errata ratificata · 12 nov 2026 (sonda probe-exact)** — Il
> passo intra-¶ resta `N` (invariato). In più, il **box verticale della riga**
> è `N` con la baseline all'80%: `a = round(0,8·N)`, `d = round(0,2·N)` in
> twip (la somma dà esattamente N: `0,8N` e `0,2N` non cadono mai su un
> pareggio). Le parti di box **sostituiscono** A e D della riga in ogni uso
> verticale: termine naturale del confine di ¶ (R-04 §4.1 errata), ancora a
> cima pagina, test di capienza, box di render. Split **piatto**: indipendente
> dalla faccia (Cambria e Calibri verificati), da N (280/400/700/200 tw) e
> **senza clamp** quando N < single (la riga taglia il contenuto, D8; N=200 su
> Cambria 11: passi 10,00 esatti). `single_tw` della riga resta quello font
> (mai consumato dalle regole exact). Evidenza: 16/16 confini + 3/3 ancore a
> cima pagina + 19/19 passi intra-¶ esatti ≤ 0,03 pt
> (report della sonda sul banco). Lacune dichiarate: capienza a
> fondo pagina con discesa di box (modello box-coerente, non sondata), ancora
> a inizio documento con `before` + exact (composizione delle leggi, non
> sondata), ¶ vuota exact (per costruzione), pBdr sotto ¶ exact (non sondato).

### 4.8 `vertAlign` apice/pedice (D9)

`w:vertAlign` = `superscript`/`subscript` sposta e riduce il glifo renderizzato ma **non
modifica** ascesa/discesa/single che il run contribuisce alla riga: il run continua a
contare con la metrica del suo font al suo corpo (verifica probe1: nessun effetto
misurabile).

### 4.9 Unità e arrotondamenti

Il calcolo avviene in f64 pt (R-06: arrotondamento a 4 decimali solo all'emissione PDF);
`round_twips` arrotonda al twip più vicino (half-away-from-zero assunto, nessun punto
verificato cade sul pareggio); `trunc` tronca verso zero; `extra` è sempre un twip intero.
**Errata 26 dicembre 2026:** ascesa e altezza del carattere sono già twip interi (L-FONTBOX, in fondo).

## 5. Casi limite dichiarati

1. **`atLeast` non è esercitata dal corpus** (0 occorrenze su 78 documenti): la D7 poggia
   sola sulla sonda probe1.
2. **`exact` nel corpus** compare solo in f-06 (3 paragrafi, `line=280`): verificata lì e
   sulle sonde.
3. **`vertAlign`**: «nessun effetto» e «effetto sotto la soglia dell'arrotondamento al
   twip» sono indistinguibili con questo canale di misura; si ratifica la lettura semplice.
4. **`w:line` senza `w:lineRule`**: non presente nel corpus né nelle sonde — comportamento
   non misurato, dichiarato aperto.
5. **`L < 240`** (interlinea compressa): la formula auto darebbe extra negativo; non
   esercitato da corpus né sonde — dichiarato aperto.
6. **Gap di famiglie diverse sulla stessa riga**: verificato che il gap sta nell'ascesa
   (M38); il confronto incrociato fra gap di famiglie diverse non è separabile con le
   sonde fatte — si assume il max delle ascese già includente i rispettivi gap (D3).

## 6. Che cosa questa regola NON copre

- **Gap fra paragrafi** (`w:before`/`w:after`, `contextualSpacing`, prima baseline del
  paragrafo, `w:id` del fratello precedente): è una regola separata.
- **Kerning**: assente dalle sonde e dal corpo del corpus, ma presente a 26 pt sugli stili
  Title (`w:kern val=28`, soglia 14 pt in half-point — errata del 10 nov 2026 in testa al
  file; classe L3 `title-tracking`); kern sopra soglia e tracking fuori dal perimetro MVP.
- **Legature**: metricamente neutre (±0,02 pt sulle sonde); appartengono allo shaping I-05.
- Tabelle, campi, `w:snapToGrid`, griglia del documento.

## 7. Evidenza raccolta (10 nov 2026, banco locale)

| Artefatto (sonde del banco) | Che cosa dimostra |
|---|---|
| `probe-report.txt` (probe1) | matrice lineRule × corpo × 6 famiglie; hhea scelta (Georgia 11: hhea 12,50 vs typo 11,75; Trebuchet 11: 12,75 vs 10,35); `w:kern` assente; legature ±0,02 pt; `vertAlign` senza effetto |
| `probe3-report.txt` (probe3) | 38/38 punti M1–M38: formula §4.3 verificata (scarto ≤ 0,05 pt); M18: single di riga mista = max sui run; M38 (Calibri Light 26 sopra, Cambria 11 sotto): passo 16,95 = 6,50 + 10,45 → il gap sta nell'ascesa |
| `testbench\reports\lines-census.txt` (tool `testbench\tools\census_lines.py`) | corpus: docDefaults `line=276 auto`, stili Header/Footer/Title/Caption `line=240 auto`, f-06 `exact 280` ×3 + `auto 360` ×1; `atLeast` 0 occorrenze; 7 901 paragrafi, 1 405 403 caratteri |
| `metrics-out.txt` | hhea/typo/win delle 6 famiglie (es. Cambria: asc 1946, desc −455, gap 0, upm 2048) |

Metriche di riferimento (Cambria 11 pt): ascesa 10,45 pt, discesa 2,45 pt, single 258 tw
(12,90 pt).

## 8. Esempio minimo

Paragrafo Cambria 11, `lineRule=auto L=360` (1,5 righe). Ogni riga: A = 10,45, D = 2,45,
single_tw = 258.

```
passo = round_twips(2,45 + 10,45) + trunc((360−240)/240 × 258)
      = round(258,0) + trunc(129,0) = 258 + 129 = 387 tw = 19,35 pt
```

Stesso paragrafo con `exact 280`: passo = 280 tw fissi (extra = 280 − 258 = 22).

## 9. Decisioni ratificate (10 nov 2026)

| # | Decisione | Alternativa scartata |
|---|---|---|
| D1 | metrica hhea per ascesa/discesa/single | OS/2 typo (Georgia/Trebuchet smentiscono), OS/2 win |
| D2 | line gap nell'ascesa | nella discesa, ripartito (M38) |
| D3 | scatola di riga = max ascese / max discese | run dominante unico, media |
| D4 | passo = round_twips(D_i + A_{i+1}) + extra, ascesa della riga successiva | ascesa della riga sopra; extra sulla riga sopra |
| D5 | single di riga mista = max dei single dei run | single del run dominante, media (M18) |
| D6 | auto: extra = trunc((L−240)/240 × single_tw(riga successiva)) | round invece di trunc; single della riga sopra |
| D7 | atLeast: extra = max(0, N − single_tw(riga successiva)) | confronto col passo naturale |
| D8 | exact: passo = N, extra può essere negativo | clamp a 0 |
| D9 | vertAlign sup/sub senza effetto sui metrici di riga | metrica ridotta del glifo apice/pedice |

## L-CJKLINE — i font dell'Asia orientale sono più alti (26 dicembre 2026)

Se il font dichiara una code page dell'Asia orientale (`OS/2`, `ulCodePageRange1`, bit 17-21: giapponese, cinese semplificato,
coreano, cinese tradizionale, johab), **ascendente e discendente `hhea` valgono 1,27 volte tanto; l'interlinea del font resta
com'è**. Vale per ogni testo scritto con quel font, anche latino.

| Font | hhea asc / disc / gap | Atteso asc / disc | LibreOffice 26.2.7.3 |
|---|---|---|---|
| SimSun | 0,8594 / 0,1406 / 0,1406 | 1,2320 / 0,1786 | 1,2320 / 0,1785 |
| Yu Gothic | 0,8799 / 0,2222 / 0,5 | 1,6175 / 0,2822 | 1,6175 / 0,2820 |
| Microsoft YaHei | 1,0581 / 0,2617 / 0 | 1,3438 / 0,3324 | 1,3435 / 0,3325 |
| Arial Unicode MS | 1,0688 / 0,2710 / 0 | 1,3574 / 0,3442 | 1,3575 / 0,3440 |

- **Arrotondamento** (`sonda276.py`, sei caratteri per 52 corpi, 312 misure senza scarti): il fattore si applica ad ascesa e
  altezza **già arrotondate** secondo L-FONTBOX, senza il gap, e il risultato si **tronca** al twip; poi si somma il gap.
- **Decide la dichiarazione, non i caratteri:** su 230 font installati la regola non ha eccezioni; `MingLiU-ExtB` cresce
  senza avere nessuno degli ideogrammi di base, `Nirmala UI` (indiano) no.
- **Dipende dalla versione:** LibreOffice 26.8.3.1 mette tutto sopra la riga, 0,27 × (ascendente + discendente + gap). Si segue
  la 26.2.7.3, quella dei riferimenti: in L5-175 le due differiscono di 3,7 pt a riga.
- **Il carattere sostitutivo** preso da un altro font per i segni mancanti non alza la riga (Arial con ideogrammi: 55,2 pt).

Test: `shaping/tests/line_metrics.rs`; sonde 181-184. **Lacune:** caselle ed equazioni usano
ancora le metriche del font senza il fattore.

**Apici, pedici e `w:position`** (31 dicembre 2026, `sonda671.py` 144 su 144, `sonda672.py`): lo spostamento segue le stesse
ascesa e discesa moltiplicate per 1,27. Un segno preso in prestito da un altro font si sposta secondo il font **chiesto dal
run**, non quello che lo disegna. Test: `engine/tests/run_position.rs`. Documento: L5-146.

## L-BLANKLEAD — lo spazio alto dentro la riga (26 dicembre 2026)

Un run di soli spazi non alza la riga (T30c), ma con interlinea proporzionale **sopra 240** LibreOffice 26.2.7.3 conta il
suo font nella parte aggiunta **dopo l'ultima riga del paragrafo** (`sonda210.py`, `sonda211.py`, `sonda212.py`):

    extra = trunc((L - 240) / 240 × max(altezza del testo, altezza degli spazi interni))

- vale per lo spazio di un altro font (quello orientale di `w:hint="eastAsia"`) come per uno spazio di corpo maggiore;
- **non** vale per gli spazi che chiudono la riga, per i passi tra righe dello stesso paragrafo, né con interlinea fino a 240.

`LineMetrics::blank_single_tw` (I-05) porta la misura. Documenti: L6-235, L5-189, L4-097, L4-098.

**Lacuna.** A interlinea doppia l'altezza dei
font orientali è corta di 0,4 pt a corpo 10,5.

Test: `shaping/tests/boundary_advance.rs`, `shaping/tests/line_metrics.rs`.

## L-TABLEAD — la tabulazione di font più alto (26 dicembre 2026, LibreOffice 26.2.7.3)

La tabulazione non alza la riga, neppure con i **puntini**: ascendente, discendente e altezza vengono dal testo, e i puntini di corpo
maggiore pendono dalla stessa base. Con interlinea proporzionale **sopra 240** il suo font entra però nella parte aggiunta dopo
l'ultima riga del paragrafo, con la formula di L-BLANKLEAD. A differenza degli spazi:

- conta anche quando **chiude** la riga;
- conta nella riga di sole tabulazioni, che per il resto prende l'altezza dal segno di paragrafo.

Evidenza: `sonda313.py` (120 su 120), `sonda314.py` (64 su 64: celle, segno più alto, a capo prima e dopo, puntini), `sonda315.py`
(36 su 40). Documento: L4-105, indice con il numero in Arial 10 e la tabulazione in Calibri 11.
Test: `engine/tests/tab_line_height.rs`.

**Lacuna:** in un paragrafo con sole tabulazioni centrate, quella che chiude la riga da noi non conta (`sonda315.py`, `centroFine`).

## L-LNSHRINK — il corpo dei numeri di riga (26 dicembre 2026, LibreOffice 26.2.7.3)

Il numero di riga (`w:lnNumType`) usa font e corpo predefiniti del documento. Detta **H** l'altezza della riga in punti:

- H ≥ corpo del numero: il numero resta al suo corpo;
- H < corpo del numero: il numero scende a **0,85 · H**, arrotondato al decimo di punto.

H è l'altezza naturale della riga (interlinea del font compresa): un'interlinea multipla oltre 1 non conta, una sotto 1 la riduce,
`exact` la fissa, `atLeast` ne è il minimo. Vale nel corpo, nell'intestazione e nel piè di pagina. Base e bordo destro non cambiano.

Evidenza: `sonda246.py`, 4 documenti da 51 righe, coincidenza completa. Documenti: L6-236, L4-144, L6-238.
Test: `engine/tests/c3_line_numbers.rs`.

**Lacuna:** LibreOffice legge il corpo anche dallo stile di carattere «line number»; nessun documento del corpus lo personalizza.

## L-LNMARK e L-LNFLOAT — quali righe si contano (26 dicembre 2026, LibreOffice 26.2.7.3)

`sonda263.py`. Con `w:lnNumType`:

- **L-LNMARK**: il paragrafo vuoto che porta solo l'interruzione di sezione non si conta. Un altro paragrafo vuoto sì, e
  sì anche l'ultimo della sezione quando contiene testo.
- **L-LNFLOAT**: la riga d'ancora di una tabella flottante si ripete su ogni pagina da cui la tabella prosegue, e ogni
  volta prende un numero. Sta sotto le righe della tabella; se lì finisce il corpo della pagina il numero è speso ma non si
  disegna. Se accanto alla tabella c'è posto sta in cima (nella prima pagina al suo posto naturale). Se la tabella supera
  entrambi i margini del testo sta sotto l'ultima riga intera.

Evidenza reale: L5-214 (91,5% → 98,4% di righe uguali, classe A), L5-216 (89,9% → 96,2%, classe B).

**Residui**: la larghezza minima del posto accanto (1134 twip) è una stima; dopo una tabella flottante divisa LibreOffice non
applica il `before` del paragrafo d'ancora (noi sì, 12 pt in `sonda263`), e se c'è posto accanto riprende il testo in cima.

## L-FONTBOX — la scatola del carattere sta su twip interi (26 dicembre 2026, LibreOffice 26.2.7.3)

Ascendente, discendente e line gap si arrotondano **prima** di formare la riga, in due passi: al sesto di twip
(1/120 di punto) e poi al twip. Con `u(x) = round(round(x × corpo × 120 / upem) / 6)`:

- `gap = u(lineGap)`;
- ascesa della riga = `u(ascender) + gap`;
- altezza della riga = `round((s(ascender) + s(descender)) / 6) + gap`, dove `s` è il valore in sesti di twip;
- la discesa è la differenza fra le due.

Sostituisce L-LINEQ, una tabella di casi con «un twip in più» che la formula spiega per intero, e precisa §4.1 e §4.9: la
scatola non è più in virgola mobile. La scala asiatica si applica dopo (L-CJKLINE).

Evidenza: `sonda270.py`, 12 caratteri per 52 corpi, 624 misure e nessuno scarto. Nel corpus le righe del testo coincidono con
LibreOffice al twip in quasi tutte le pagine. Test: `shaping/tests/lineq.rs`, `shaping/tests/line_metrics.rs`.

## L-MIXBOX — riga con caratteri di forma diversa (26 dicembre 2026)

L'altezza singola di una riga è l'ascesa più grande **più** la discesa più grande fra i suoi tratti di testo: può superare
quella di ciascun carattere preso da solo (MS Gothic e Arial a 12 pt: 313 twip, non 305). Su questa altezza si calcola
l'interlinea multipla, sopra e sotto 1. Con interlinea singola non cambia nulla, perché ascesa e discesa erano già
prese separatamente. Errata del par. 4.2: prima si prendeva la più alta delle altezze singole.
Il numero di un elenco e il testo della sua riga seguono la stessa legge.
Evidenza: `sonda287.py` (396 righe su 396) e `sonda288.py` (660 su 660). Documenti: L5-223 (da B ad A), L1-009, L5-218.
Test: `shaping/tests/line_metrics.rs`.

## L-CELLTAIL — lo spazio sotto l'ultima riga di una cella (27 dicembre 2026, LibreOffice 26.2.7.3)

Con `w:lineRule="auto"` e `w:line` sopra 240, l'ultima riga di una cella lascia sotto di sé uno spazio che dipende solo da
`w:line` e dalla dimensione del carattere nello **stile** del paragrafo, non dal tipo di carattere né dal testo:

1. `w:line` e 240 passano ai centesimi di millimetro interi (240 → 423); la percentuale è il loro rapporto, arrotondato
   all'intero: 259 → 108 %, 260 → 109 %.
2. Lo spazio è `dimensione × 1,15 × (percentuale − 100) / 100`, troncato al twip.
3. Se quel prodotto è già un numero intero di twip, a volte ne manca uno. Il prodotto è allora `23 × k`: portato `k` fra 16 e
   31 moltiplicandolo o dividendolo per due, il twip manca quando `k` va da 21 a 28.

Esempi con lo stile a 12 punti: 1,5 righe → 137 twip, 2 righe → 275, 2,5 righe → 414.

Le righe interne alla cella e il corpo del documento seguono la legge del par. 4.4. Evidenza: `sonda394.py` … `sonda396.py`,
5182 valori su 5182. Documenti: L2-042, L2-045, L4-124. Test: `shaping/tests/cell_tail.rs`.

**Lacune:** lo spazio sotto un'immagine in riga usa ancora il prodotto semplice; i valori di `k` sopra 40 non sono misurati.

## L-SDTEMPTY — il paragrafo vuoto dopo un controllo contenuto (28 dicembre 2026, LibreOffice 26.2.7.3)

La fine di un controllo contenuto (`w:sdt`) sopra un paragrafo vuoto, anche dentro un altro controllo, lo lascia **vuoto**: la sua altezza e lo
spazio sotto l'ultima riga di cella (L-CELLTAIL) vengono dal corpo del **segno di paragrafo**, non da quello dello stile. Prima il bordo del
controllo contava come testo e, per un segno a 10 punti con lo stile a 12, la riga di tabella cresceva di 7 twip.

Evidenza: `sonda481.py`, `sonda482.py` in cella e `sonda483.py` nel corpo (38 casi su 42 ciascuna). Documenti: L5-232 da B ad A, L5-229. Test:
`docx-model/tests/sdt_empty.rs`.

**Lacuna:** un controllo che contiene solo il paragrafo vuoto, o aperto e chiuso dentro di esso, dà la riga al corpo dello **stile**
(4 casi per sonda); nessun documento del corpus è in questo caso.
