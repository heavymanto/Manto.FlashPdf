# R-04 — Spaziatura verticale fra paragrafi

> **Stato: ratificata** · 10 nov 2026 — derivata black-box con le decisioni D1–D7, su sola
> evidenza del banco (sonde DOCX → LibreOffice 26.2.6.3 → PDF → poppler 25.07.0
> `pdftotext -bbox-layout` + corpus; nessun sorgente LibreOffice letto né tradotto).
> Serve per: l'impaginazione (crate `layout`) · Test: L1 unitari + L3 conteggio
> pagine della fetta text-only · Da qui si cambia solo con ADR.

> **Errata ratificata · 11 nov 2026 (sonda probe5b)**: il §4.1 come
> ratificato era internamente incoerente — l'evidenza leg-02 (confine = passo 14,80 +
> 10 di after, entrambe le ¶ a 1,15) dimostrava che al confine entra un termine extra,
> ma la formula non lo prevedeva. La sonda discriminante sul corpus
> ha separato i tre contributi: (1) l'extra del `lineRule` presente al confine è
> **quello della riga che parte** — regola di A calcolata sul single dell'ultima riga
> di A — non quello della riga che arriva (intra-¶ resta «in arrivo», vedi la nota
> omonima in R-02; le due si distinguono solo su single diversi, assenti nel corpo
> uniforme del corpus); (2) `max(after, before)` confermato ora anche non degenere
> (max(300,100) = 300, la somma scartata di −5,00); (3) il residuo +5,00 pt esatto dei
> confini Title→X del corpus è il **bordo inferiore di paragrafo** dello stile Title
> (`w:pBdr`/`w:bottom`: `w:space` 4 pt + `w:sz 8/8` = 1 pt), che somma sotto l'extra
> dell'ultima riga e prima dello spacing. Formula emendata al §4.1; evidenza probe5b
> (15/15 confini e 25/25 passi intra-¶ esatti, tolleranza ≤ 0,02 pt) al §7. Il bordo
> entra nel modello col parsing di `w:pBdr` (emendamento I-02).

> **Seconda errata ratificata · 12 nov 2026 (sonda probe-exact)**:
> nella formula, `D_ultimaA` e `A_primaB` sono le **parti effettive** delle
> righe — le parti di box della errata R-02 §4.7 (`a = round(0,8·N)`,
> `d = round(0,2·N)`) quando la riga appartiene a una ¶ `exact`, le parti font
> altrimenti. Le ¶ `exact` **non portano termine extra** al confine: il loro
> contributo è interamente nel box. `max(after, before)` e `bordo_sotto(A)`
> sono invariati (prova E12→E13: max(300,100) = 15,00 anche con exact).
> Formula emendata:
>
> ```
> baseline_prima(B) = baseline_ultima(A) + d_eff(ultima riga di A)
>                                       + a_eff(prima riga di B)
>                                       + extra(regola di A, single dell'ultima riga di A)   [0 se exact]
>                                       + max( after(A), before(B) )
>                                       + bordo_sotto(A)
> ```
>
> Evidenza: 16/16 confini esatti ≤ 0,03 pt su base com-01 (facce Cambria 11 /
> Calibri 26, N = 280/400/700/200 tw, confini misti per regola e faccia;
> report della sonda sul banco). L'ipotesi iniziale
> («extra = `exact − single` della riga che parte») è confutata: l'extra si
> spezza fra riga che parte e riga che arriva, e la somma delle parti dà N.


## 1. Scopo

Definire lo spazio verticale fra due paragrafi consecutivi: come si combinano `w:after`
di A e `w:before` di B, quanto avanza un paragrafo vuoto, dove cade lo spazio rispetto
ad ascesa e discesa delle righe di confine, e cosa succede a inizio documento e a fine
pagina. È la regola del «quanto spazio c'è fra due paragrafi».

## 2. Origine della regola

Tre fonti, tutte lato banco (10 nov 2026; numeri salienti al §7):

1. **probe2a** (`probe2a-report.txt`): pagina singola A4, matrice after/before con i
   casi discriminanti max/somma/before-wins (18/6, 6/18, 12/12, 24/6), ¶ vuote semplici
   e con spacing, catena S26/vuota/S28, transizioni cross-size 11→26 e 26→11 pt,
   prima ¶ del documento con `before=18`.
2. **G-series** (sonde del banco): 7 coppie di conferma (corpo
   Cambria del template, 12,90 di passo).
3. **Corpus** (sonda probe3): gap ¶04→¶05 di leg-02 = passo 14,80 +
   10,00 (`after=200` del docDefaults, interlinea 1,15).

## 3. Che cosa dice lo standard (ECMA-376 / ISO 29500)

`w:pPr/w:spacing` porta `w:before` e `w:after` (twentieths of a point), più
`w:beforeAutospacing`/`w:afterAutospacing` e `w:contextualSpacing` (annulla lo spacing
fra ¶ dello stesso stile). Lo standard **non dice** se before e after di ¶ adiacenti si
sommino, quale dei due prevalga, né quanto occupi una ¶ senza run: questo lo decide il
golden, nero su bianco al §4.

## 4. La regola

### 4.1 Il confine fra due paragrafi (D1, D4; **errate 11 nov 2026 e 12 nov 2026**)

Fra la riga ultima di A e la riga prima di B:

```
baseline_prima(B) = baseline_ultima(A) + d_eff(riga ultima di A)
                                  + extra( regola di A, single dell'ultima riga di A )
                                  + max( after(A), before(B) )    [twip]
                                  + bordo_sotto(A)                [twip]
                                  + a_eff(riga prima di B)
```

con `d_eff`/`a_eff` le parti effettive delle righe (seconda errata: parti di
box della errata R-02 §4.7 per le righe di ¶ `exact`, discesa/ascesa font
altrimenti). Lo spazio fra i paragrafi
è il **massimo** fra `after(A)` e `before(B)`, non la somma (D1); la formula completa
(D4) colloca quello spazio **sopra** l'ascesa della prima riga di B e **sotto** la
discesa dell'ultima riga di A.

L'**extra** è la stessa funzione di R-02 §4.4 (per `auto`: `trunc((L−240)/240 ×
single)`; per `atLeast`: `max(0, N − single)`; per `exact`: **0**, il contributo
è nel box — seconda errata) applicata però alla regola del paragrafo che
**parte** e al single della sua **ultima riga**: al confine sopravvive
l'extra dell'ultima riga di A, mentre la prima riga di B arriva senza il suo (probe5b
Q02→Q03 e Q03→Q04: il single è quello di A in entrambe le direzioni). Intra-¶ la
regola resta «extra sulla riga in arrivo» (nota in R-02).

Il **bordo sotto** di A vale `w:space + w:sz/8` pt (twip in layout) del
`w:pBdr/w:bottom` risolto di A, 0 se assente; sta sotto l'extra dell'ultima riga e
prima dello spacing `max(after, before)`. Nel corpus vive nello stile Title
(parsing e cascata).

### 4.2 Ogni confine è indipendente (D2)

Il massimo è calcolato solo fra le due ¶ che si toccano. Gli spazi non si propagano:
una catena A(after=18) → vuota(0/0) → B(before=6) produce 18 + 6 di spazio totale, non
max(18, 0, 6) = 18 (evidenza S26/S27/S28: 50,35 = 13,45 + 12,90 + 18 + 6 ✓).

### 4.3 Il paragrafo vuoto (D3)

Una ¶ senza run visibili avanza di **un passo** (R-02) calcolato sul font e
sull'interlinea del segno ¶ (cascata pPr/rPr come per una riga qualunque); i suoi
confini partecipano a D1/D2 come tutti gli altri. Nel corpus il pilcrow eredita il
docDefaults (Cambria 11): una ¶ vuota senza override avanza col passo del docDefaults,
non col font delle ¶ vicine.

### 4.4 Inizio documento (D5)

La `before` della prima ¶ del flusso **è applicata**: baseline = text_top + before + A
(evidenza F01: 70,90 + 18,00 esatto su Cambria).

### 4.5 Fine pagina (D6, rinvio a R-12)

L'`after` della ¶ che chiude una pagina non consuma spazio: la pagina finisce lì. Il
comportamento della `before` a inizio pagina è governato da R-12 D4 (soppressa).

### 4.6 Unità (D7)

`w:before`/`w:after` sono twips; il layout calcola in twips interi (`round_twips`,
R-06). Il confine fra paragrafi è un numero intero di twip.

### 4.7 Lo spazio automatico (L-AUTOSPACE)

Un `w:beforeAutospacing`/`w:afterAutospacing` attivo mette 280 twip (100 con `w:doNotUseHTMLParagraphAutoSpacing`) al posto
del valore dichiarato; l'evidenza è nei commenti di `layout::document`. Fra due voci dello stesso elenco vale il par. 4.8.

#### La vista Web (L-WEBSPACE, 26 dic 2026)

In un documento salvato con `<w:view w:val="web"/>` lo spazio automatico vale **49 twip** (2,45 pt). Gli altri valori di
`w:view` non cambiano nulla, e `w:doNotUseHTMLParagraphAutoSpacing` vince sulla vista. `sonda259.py` … `sonda261.py`. Caso
reale: L5-216, SSIM da 0,754 a 0,935.

### 4.8 Due voci dello stesso elenco (L-LISTAUTO, 25 dic 2026)

> Ratificata (delega permanente del committente del 24 dic 2026). Sonde black-box `TMP\confronto\sonde\sonda107.py` …
> `sonda111.py`: 1035 coppie, nessun errore. Test: `list_autospacing.rs`.

«Elenco» è il `w:numId` effettivo. Decide la voce **di sopra**, e conta se l'attributo automatico **c'è**, non se è acceso:

1. Se la voce di sopra dichiara di persona almeno uno dei due attributi, valgono solo i suoi; altrimenti valgono quelli del
   suo stile.
2. Il suo `after` si annulla se fra quelli validi c'è `afterAutospacing`.
3. Il `before` della voce di sotto si annulla se fra quelli validi c'è `beforeAutospacing` **e** le due voci hanno lo stesso
   stile. Resta comunque se viene da uno stile senza attributo.
4. Il `before` della voce di sotto si annulla sempre se lei stessa dichiara `beforeAutospacing="1"`.

Poi vale il solito massimo fra i due termini. Casi reali: la prima voce di `L4-137` dichiara solo `beforeAutospacing="0"`,
quindi l'`afterAutospacing` dello stile smette di valere e i 280 twip restano; l'ultima voce di `L1-012` ha un altro stile e
conserva il suo `before`.

Non misurato: un attributo spento (`="0"`) scritto nello stile, trattato come presente.

### 4.9 Lo spazio automatico nelle celle (L-CELLAUTO, 26 dic 2026)

Fra i paragrafi di una cella valgono le leggi 4.7 e 4.8. In più lo spazio automatico **sparisce contro i bordi della
cella**: sopra il primo paragrafo e sotto l'ultimo, salvo che l'ultimo sia una voce d'elenco. Con
`w:doNotUseHTMLParagraphAutoSpacing` non sparisce, e i due spazi di ogni confine si sommano, anche quelli dichiarati.
`sonda262.py`: 36 casi, nessun errore. Test: `html_autospacing.rs`. Le caselle di testo non leggono ancora le impostazioni.

### 4.10 Lo spazio automatico accanto a una tabella (L-TABLEAUTO)

Sonda `sonda681.py` (41 casi, LibreOffice 26.2.7.3), dal caso L4-43.

- **Nel corpo**, il `beforeAutospacing` del paragrafo sotto una tabella vale sempre lo spazio automatico (280 twip), qualunque
  sia il `before` dichiarato.
- **In una cella**, sotto una tabella annidata lo stesso spazio **sparisce**. Un `before` dichiarato resta.
- La **prima cella** di una tabella annidata tiene lo spazio automatico del suo primo paragrafo se la tabella sta subito sotto
  un paragrafo della cella che la ospita. Sparisce se la tabella apre la cella o segue un'altra tabella, e sempre nelle
  altre celle.

Lacuna: le tabelle annidate a posizione libera e `w:doNotUseHTMLParagraphAutoSpacing` non sono misurati.

## 5. Casi limite

- **after e before entrambi assenti**: spazio = 0, le righe di confine si toccano
  (baseline_prima(B) = baseline_ultima(A) + D(A) + A(B), come fra righe dello stesso
  paragrafo — coerenza con R-02).
- **after = before**: vince il valore una volta sola (12/12 → 12, non 24).
- **¶ vuota a cavallo di fine pagina**: avanza di un passo e partecipa ai confini;
  se non entra, la pagina si chiude (R-12).
- **Prima riga del documento con before**: applicata (D5).

## 6. Non copre (fuori MVP / lacune dichiarate)

- (nota storica, superata dai par. 4.7 e 4.8) `contextualSpacing`, `beforeAutospacing`/`afterAutospacing`: **zero occorrenze nel
  corpus** (censimento 78 documenti) → non modellati.
- Spaziatura fra ¶ dentro tabelle o attorno a floating: fuori dal perimetro
  dell'MVP.
- Interazione con keepNext/keepLines a fine pagina: governata da R-12 D6/D7.
- **Bordo a fine pagina/fit**: il contributo di `bordo_sotto` nel test di capienza
  (`baseline + D + extra + bordo ≤ limite`) non è misurato — nel corpus il Title è
  sempre la ¶00 con margine ampio. Modello: il bordo entra nel box della ¶ e concorre
  al fit; da verificare con sonda dedicata se un documento reale lo esercita.
- **Bordo sull'ultima ¶ del documento** e **interazione bordo × widow/keep**: non
  testate. Bordi laterali/superiori e `w:between`: fuori MVP (nel corpus compare solo
  `bottom` sullo stile Title).

## 7. Evidenza (black-box, 10 nov 2026)

Sonda `probe2a` (A4, Cambria/Calibri, passo di riferimento 13,45 pt per le coppie
Calibri): spazio extra misurato = top-delta − passo:

| coppia | after_A | before_B | extra misurato | atteso (max) | somma |
|---|---|---|---|---|---|
| S03→S04 | 18 | 6 | **18,03** | 18 ✓ | 24 ✗ |
| S05→S06 | 6 | 18 | **18,03** | 18 ✓ | 24 ✗ |
| S07→S08 | 12 | 12 | **12,03** | 12 ✓ | 24 ✗ |
| S09→S10 | 24 | 6 | **24,03** | 24 ✓ | 30 ✗ |

- ¶ vuota (Calibri attorno, pilcrow Cambria): S11/[vuota]/S13 = 26,35 = 13,45 + 12,90 ✓
  (D3: passo del pilcrow).
- Collasso pairwise: S26(18)/[vuota]/S28(6) → extra totale 24 = 18 + 6 ✓ (D2).
- Cross-size 26 pt Calibri Light → 11 pt con before=24: baseline-delta 55,75 =
  6,50 + 24 + 25,22 ✓; 11→26 senza spacing: 28,03 = 2,75 + 25,22 ✓ (D4, con
  ricostruzione baseline via `winAsc` del canale, errata R-02).
- Inizio documento: F01 before=18 → 70,90 + 18,00 esatto (`probe2b-report.txt`, Cambria) ✓ (D5).
- Corpus: leg-02 ¶04→¶05 gap 24,80 = passo 14,80 + after 10,00 del docDefaults ✓.

### 7.1 Evidenza dell'errata (probe5b, 11 nov 2026)

Sonda `probe5b_boundary.py` (report sul banco): documento di controllo
su base com-01 (template del corpus, formattazione diretta), 21 ¶ su 2 pagine —
repliche del confine Title→body senza bordo, ¶ misti 26↔11 pt, test max non degenere,
ancore, repliche pBdr. **15/15 confini e 25/25 passi intra-¶ esatti (≤ 0,02 pt).**

| prova | misurato | legge errata | alternativa scartata |
|---|---|---|---|
| Q01→Q02 replica f-01 senza bordo | 31,95 | 31,95 ✓ | extra di B: 33,85 (−1,90) |
| Q02→Q03 A=Cambria 276, B=Calibri 276 | 29,60 | extra su single di A 1,90 ✓ | single di B 4,75 → 32,43 |
| Q03→Q04 A=Calibri 276, B=Cambria 276 | 36,70 | extra su single di A 4,75 ✓ | single di B 1,90 → 33,85 |
| Q05→Q06 Cambria 240→276 (stessa faccia) | 27,90 | extra di A (240) = 0 ✓ | extra di B → 29,80 |
| Q14→Q15 max(300,100) | 29,80 | max = 300tw ✓ | somma 400tw → 34,80 (−5,00) |
| Q17→Q18 pBdr space=4 sz=8 | 36,95 | +5,00 ✓ | — |
| Q19→Q20 pBdr space=0 sz=8 | 32,95 | +1,00 ✓ | — |
| Q07 transizione intra-¶ 26→11 | 18,85 | extra riga in arrivo ✓ | in partenza → 21,70 |
| Q08 transizione intra-¶ 11→26 | 32,45 | extra riga in arrivo ✓ | in partenza → 29,59 |
| Q00/Q11 ancore doc-start/pagina | 81,35/96,15 | `text_top (+before) + A` ✓ | winAsc → 95,66 |

Conferma incrociata sul corpus (probe_boundary.py): Subtitle→body 25,60 ✓, Heading1→body
16,50 ✓, Title→body 36,95 = 31,95 + 5,00 del bordo ✓, Title→Subtitle 38,15 ✓, body→body
24,80 ✓ — tutti esatti con la formula emendata.

## L-POSITION — testo alzato e abbassato (`w:position`, 25 dicembre 2026)

Con `p` mezzi punti e corpo `s` in mezzi punti:

- percentuale `q = round(100 · |p| / s)`, intera, metà verso l'alto. Se `p` viene da uno stile di paragrafo, `s` è
  il corpo **di quello stile**, anche se il testo ne ha un altro (`sonda167.py`, 26 dic 2026);
- spostamento `d = trunc(q · h / 100)` twip, dove `h` è l'altezza di riga del carattere (`hhea`: ascendente +
  interlinea − discendente, al corpo `s`). Non c'è limite al 100%;
- verso l'alto la riga cresce di `d` sopra la linea di base, verso il basso di `d` sotto. Interlinea multipla e
  `atLeast` si applicano alla riga cresciuta; con `exact` la riga non cresce e il testo si sposta soltanto;
- il corpo non cambia. `w:position` vince su `w:vertAlign`;
- il valore negativo dello **stile di paragrafo** vale anche per il paragrafo vuoto e per il numero d'elenco. Quello
  scritto nel segno di paragrafo non conta per un paragrafo vuoto;
- se il livello dell'elenco dichiara `w:vertAlign`, anche `baseline`, il numero resta sulla linea di base.

Evidenza (LibreOffice 26.2.7.3): `sonda137.py` (165 casi), `sonda138.py` (66 casi, 8 caratteri), `sonda139.py`.
Documento: L3-065. Test: `engine/tests/run_position.rs`.

**Lacune** (nessun caso nel corpus, salvo la seconda): il valore positivo scritto nello stile, che LibreOffice
rende come un apice senza far crescere la riga; il valore del segno di paragrafo, che LibreOffice dà anche alle
prime parole; il valore scritto nel livello dell'elenco; quello dei docDefaults, che LibreOffice ignora.

## L-CTXOWN — `w:contextualSpacing`, ognuno il suo (25 dicembre 2026)

Fra due paragrafi dello stesso stile:

- l'`after` del primo sparisce se il primo è contestuale;
- il `before` del secondo sparisce se il secondo è contestuale, qualunque cosa dica il primo;
- con `w:doNotUseHTMLParagraphAutoSpacing` (dove i due termini si sommano) il `before` sparisce solo se sono
  contestuali **entrambi**. È il caso di L5-178.

Evidenza: `sonda145.py` (105 casi), `sonda146.py`, `sonda147.py` (la voce delle impostazioni; la modalità di
compatibilità non conta), LibreOffice 26.2.7.3. Test: `engine/tests/contextual.rs`.
**Lacuna:** dentro le celle e i riquadri di testo vale ancora la forma «entrambi».

## L-NODEFAULTS — nessun carattere predefinito dichiarato

Se manca `w:rPrDefault` (anche perché manca `w:docDefaults` o tutto `styles.xml`) il testo parte da **Calibri 11**. Se
`w:rPrDefault` c’è, anche vuoto, ciò che non dichiara vale **Times New Roman 10**. Il tema non conta in nessuno dei due casi:
il vecchio ripiego sul suo carattere minore leggeva male L4-135, che il carattere del tema lo dichiara. Sonde `sonda153.py` e
`sonda154.py` (18 fogli di stile, 72 misure), `nostile.py` (senza `styles.xml`: il resolver, contratto I-03, non dichiara nulla e il
valore lo mette l’`engine`). Nessun documento del corpus è in questo caso.

## L-BLANKMARK — paragrafi di soli spazi (26 dicembre 2026)

Un paragrafo che contiene solo spazi e tabulazioni è alto come il suo **segno**, qualunque sia il corpo degli
spazi. Lo spazio unificatore conta come testo. Evidenza: `sonda170.py`, uguale in modalità 14 e 15.
Documenti: L4-089, L4-090, L4-162, L5-206. Test: `engine/tests/blank_mark.rs`.
**Lacuna:** con sole tabulazioni più grandi del segno la riga resta alta come le tabulazioni.

## L-C2 — titoli nominati da un sommario (28 dicembre 2026)

Un campo `TOC` con l'opzione `\t "Heading 1,1,Heading 2,2"` fa valere, per i paragrafi dei **titoli nominati** (anche prima del campo), gli
spazi prima e dopo dello **stile** al posto di quelli scritti nel paragrafo. Contano solo i titoli predefiniti con identificatore
`Heading1`…`Heading9`; il livello scritto accanto non conta e il separatore può essere `,` o `;`. Stili propri, stili derivati da un titolo e
titoli non nominati tengono gli spazi del paragrafo.

Anche il **segno** di quei titoli vale come nello stile: la dimensione scritta sul segno non conta, né in un titolo vuoto né nella riga di soli
spazi che chiude il titolo (`sonda515.py`, `sonda516.py`; documenti L5-192, L5-193). Con `\o`, `\u`, `\c` o senza opzioni la dimensione
scritta resta.

**Errata:** prima la regola valeva per ogni paragrafo del documento appena c'era `\t`. Evidenza: `sonda474.py` (22 istruzioni nello stesso
documento), `sonda475.py`, `sonda473.py`. Documenti: L6-241, L4-105. Test: `engine/tests/toc_spacing.rs`.

**Lacune:** nella `sonda475.py` cedono allo stile anche interlinea, rientri e allineamento diretti; nella `sonda477.py`, con un solo stile di
titolo nel documento, non cede nulla. La condizione che separa i due casi non è nota.
