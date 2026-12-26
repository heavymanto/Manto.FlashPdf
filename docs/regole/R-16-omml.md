# R-16 — OMML (formule math): mappa font, geometria e spaziatura

> **Stato: ratificata** · 22 nov 2026 — derivata su sola evidenza del banco (DOCX del
> corpus e della campagna → LibreOffice 26.2.6.3 → PDF → content stream interpretato,
> ToUnicode, `/Widths`, bbox TTF, `pdftotext -bbox`; nessun sorgente LibreOffice letto
> né tradotto). Serve per: il parser `docx-model` (vocabolario `MathZone`) ·
> `engine` (composizione del box formula) · `layout` (line-box) · `pdf-out` (emissione) ·
> Test: L1 unitari per stadio + gate slow lane con re-freeze deliberati ·
> Da qui si cambia solo con ADR.

## 1. Scopo

Definire come LibreOffice rende le formule OMML (`m:oMath`) del **perimetro minimo
ratificato**: run testuali `m:r`/`m:t`, frazione `m:f`, apice `m:sSup`, pedice
`m:sSub`, wrapper `m:oMathPara`. È la regola del «come si disegna una formula»:
quale font, quale corpo, dove stanno baseline, filetto e apici, quanto spazio
c'è tra un atomo e l'altro.

## 2. Origine della regola

L'ultimo residuo `diverso` della campagna di qualità (sci-10, SSIM 0,7677) è l'unico
portatore OMML su 128 documenti (78 corpus + 50 campagna). Il censimento ripetibile
del banco (`census_omml.py` → `testbench\reports\omml-census.txt`) ha contato:
2 portatori, entrambi sci-10 (corpus: 2 `m:oMath` nudi; campagna: le stesse formule
ri-normalizzate da Word in `m:oMathPara` + `m:ctrlPr` + `w:rPr/w:rFonts` dentro i
`m:r`, contenuto identico). Tutto il resto dell'OMML (`m:d`, `m:rad`, `m:nary`,
`m:mat`, `m:func`, `m:bar`, …) è assente dal corpus e dalla campagna.

Le sonde del passo 0 hanno misurato il vocabolario completo del perimetro e oltre
(pedice, no-op di stile, wrapper), su documenti artigianali convertiti col golden
master e misurati nel content stream.

## 3. Che cosa dice lo standard

ECMA-376 definisce la grammatica OMML (Office Math Markup Language): zone `m:oMath`,
run `m:r` con testo `m:t`, strutture `m:f`/`m:sSup`/`m:sSub`/`m:d`/`m:rad`/….
Lo standard non definisce **nessuna** metrica di resa: font, corpi, posizioni e
spaziature sono decisioni del renderer. Le decide il golden, nero su bianco al §4.

## 4. La regola (L1–L12)

Unità: em = corpo math (12 pt di default); metriche hhea di LiberationSerif-Italic:
asc 0,8911, desc 0,2163 (LSI); side bearing hmtx veri per glifo.

### L1 — mappa font (fissa, ignora il corpo ¶)

Il font della ¶ ospite (Cambria 11 nel corpus) **non si applica**. Mappatura
misurata run per run nel golden e nelle sonde:

- lettere latine e greche (x, b, E, m, c, a, Δ, α, β, …) → **LiberationSerif-Italic**;
- cifre e `=`, `+`, `-` → **LiberationSerif** (dritto);
- `±`, `√` → **LiberationSerif-Italic** (empirico);
- `×`, `≤` → **LiberationSerif-Italic** (sonda coppie: run LSI);
- parentesi `( ) [ ] { } |` → **OpenSymbol** (font del golden, fuori dal
  perimetro minimo: le formule dei portatori non ne contengono).

Non campionati: `÷`, `≥`, `\` (attesi LSI per famiglia, lacuna §5.2).

### L2 — corpo

- Corpo math = **12,00 pt** fisso (default LO Math): indipendente dal corpo della
  ¶ (Q14: `w:rPr sz` della ¶ non scala), da `w:rPr/w:sz` dentro `m:r` (F10: no-op)
  e da `m:sty` (F08 `p`, F09 `bi`: no-op — la mappa L1 vince sempre).
- Apice/pedice: corpo **0,60 ×** del genitore; annidato ricorsivo (0,597 ≈ 0,60).
- Frazioni annidate: **corpo pieno, nessuna scala** (F03: a, b, c tutti 12,00 —
  diverso dalla convenzione Word/TeX).
- Emissione LO: le strutture script riducono la size del run principale a
  11,88–11,92 con hscale 1,006–1,0075 di compenso (prodotto ≈ 12,00 ± 0,05):
  artefatto del canale (L11); l'implementazione emette 12,00 esatto, hscale 1.

### L3 — frazione, geometria verticale (em a 12 pt, baseline principale = baseline del testo che precede)

- **Asse**: fondo del filetto = baseline principale **+ 0,2533 em** (3,04 pt);
  spessore filetto **0,05 em** (0,598 pt), fill `f*` (canale regole esistente).
- baseline num = top filetto + desc(LSI) + **0,05 em** (gap ink-to-ink filetto↔num).
- baseline den = fondo filetto − (asc(LSI) + **0,05 em**).
- Verifiche: sci-10 formula 1 (3,189/11,26 pt), F02 (3,20/11,30), F03 annidata
  (entrambi i filetti), oMathPara e inline (stesse costanti).
- **La frazione come atomo poggia sulla baseline del proprio den** (F03: la
  frazione interna in num ha baseline = baseline del proprio den, e il num della
  esterna la eredita: 679,54 = 676,34 + 3,20 ✓).

### L4 — frazione, box orizzontale

- Larghezza filetto = **box d'inchiostro di num∪den imbottito di G/2 per lato**
  (G = 5/24 em, vedi L7): F02 pad sinistro 1,242 pt / destro 1,235 pt (G/2 = 1,25);
  F07 `( b/a )`: filetto e box della frazione partono a G dall'inchiostro della
  parentesi. I rect grandi (h 13–43) nel content stream sono clip invisibili,
  non inchiostro.

**Errata (22 nov 2026, sonda `probe_frac_num.py`, ratifica differita alla
revisione di serie T27):** la formulazione sopra copre solo il caso num e den
entrambi centrati. La legge completa del box orizzontale (13 casi R + tre
copie controllate del golden, analisi in `probe-fracnum-analysis.txt`):

- **Filetto**: `x0 = slot`, `larghezza = max(ink_w(num), ink_w(den)) + G`
  (slot = ink_end(atomo precedente) + G, legge L7).
- **Num e den, indipendenti**: se il primo glifo della catena è un **segno
  ASCII `+` o `-`**, il suo inchiostro parte **a filo** del filetto
  (`ink_x0 = x0(filetto)`); altrimenti l'inchiostro è **centrato** nel
  filetto.
- Evidenza: a filo con segno iniziale R02/R03/R06/R09/R11/R12 e sul golden
  stesso (g00 intatto; g02 num `-b`); centrati per lettere, cifre, `±`, `√`
  (R01/R04/R05/R07/R08/R13) e su **g01 = sci-10 col meno tolto dal num, che
  passa a centrato** — la causa è il contenuto, non il template. Identità:
  centrato `numC = 0` (≤ 0,016 pt); a filo `numC = −(Rpad−Lpad)/2` al
  decimalesimo; entrambi a filo `filetto = num∪den + G` (R11: −0,004 pt);
  den col segno a filo pure (R10/R11: denC = −G/2).
- Residuo sistematico non spiegato: Lpad dei casi a filo +0,045–0,050 pt
  (≈ 1 tw, uguale su num e den, su `+` e `-`; verificato in coerenza sul
  denC di R11: −1,208 previsto contro −1,203 misurato); legge modellata a
  0, scarto sotto la tolleranza di canale (L11).

### L5 — apice/pedice

- Apice: baseline = baseline base **+ 0,5 em**, corpo 0,60×.
- Pedice: baseline = baseline base **− 0,2333 em**, corpo 0,60×.
- Attacco orizzontale: pen-gap 0,583–0,756 pt a 12 pt (≈ 0,05–0,063 em
  dall'inchiostro della base; apice misurato 1/16 em ink-to-ink su F04).
- Verifiche: F04 (+5,96 pt = 0,4997 em), F05 (−2,80 pt = 0,2333 em), F06
  sub+sup coesistenti (−2,784 / +5,964), sci-02 `mc²` (+6,00 pt, 7,20).

**Errata (22 nov 2026, sonda `probe_frac_num.py`, ratifica differita alla
revisione di serie T27):** l'attacco orizzontale è **ink-to-ink, costante
0,144 em × taglia dello script** — il «pen-gap 0,583–0,756 pt / 1/16 em» di
cui sopra era la lettura pen della stessa legge, ed è confutato:

```
ink_x0(script) = ink_x1(base) + 0,144 em × S(script)
pen(script)    = ink_x0(script) − lsb(script) × S(script)
```

- Dieci misure lvl1 (S01–S09 + golden `mc²`): gap 1,019–1,054 pt = 20,4–21,1
  tw a S_sup 7,18–7,25; predizione 0,144 × 7,20 = 20,7 tw; wobble ±0,4 tw,
  coerente con la quantizzazione delle taglie emesse (7,20/7,25 = 144/145 tw).
- Posizionamento **ink-ancorato** lato script, provato glifo per glifo:
  `pen = ink_x0 − lsb × S` esatto su sup `2` (lsb 0,0439 em), `c` (0,0308),
  `m`, `i`. L'ancora **advance** della base è confutata: con rsb(`m`) =
  0,0420 em il gap advance-ancorato salirebbe a 0,216 em_sup contro 0,139
  dei casi `d` (rsb −0,0024) — spread 0,55 pt, inservibile; resta ink-to-ink.
- **Taglia script**: `S = round_twips(0,60 × S_parent)` — da 12,00 pt: 144 tw
  esatto; da 7,20: 86,4 → 86 tw = 4,30 pt (misurato 4,30 in S08/S09, con
  hsc 0,99730 uniforme sulla zona intera = wobble L11).
- Livello ≥ 2: lacuna §5.9 (Δ ≈ 1 tw, nessuna istanza nel corpus).

### L6 — parentesi

Glifo OpenSymbol **statico a 12 pt sulla baseline principale, nessuno
stretching** adattivo (F07: parentesi alte 13,2 pt su frazione alta 28 pt — LO
non allunga). Metriche OpenSymbol raccolte: `(` lsb 0,0840 / rsb 0,0601,
bbox y −0,2358..0,8628 em; `[`, `]`, `{`, `}`, `|` nel report metriche del banco.

### L7 — spaziatura orizzontale inter-atomo (legge chiave)

**Gap ink-to-ink costante G = 5/24 em (0,2083; 2,5 pt a 12)** tra atomi
consecutivi, universale su classi e font (LSI, LS, OpenSymbol):

```
x0(c2) = ink_end(c1) + G − lsb(c2)        (lsb/rsb = side bearing hmtx veri)
```

- Verifica: ~40 coppie del report con metriche vere, residui ≤ ±0,004 em
  (es. `m2` 0,2097, `7x` 0,2083, `+a` 0,2083, `√a` 0,2080, `f(f` 0,2071,
  `(a`+correzione OpenSymbol 0,209).
- **Due regimi**: (a) caratteri consecutivi **dello stesso m:t** nella stessa
  classe letterale (latino/greco LSI, cifre LS) si **fondono** in un unico run
  con advance di testo e kern ≈ 0 (|kern| ≤ 0,013 em: `aa`, `xα`, `Δα`, `22`);
  (b) ogni altro confine — cambio classe/font, operatori e simboli (`±`, `√`,
  `×`, `≤`), parentesi, strutture (frazione, script), confine m:r/m:r — è un
  **atomo separato** spaziato con G. Additività verificata su triple
  (`a=a`, `2a2`, `-a-`, `a+2`, `(a)`, `x≤x`, `a×b`, `f(f`, `g)g`).
- Il gap non dipende dalla coppia di classi (confutazione dell'ipotesi
  ord/rel/bin/rad): solo side bearing + G.

### L8 — riga della ¶ math (verticale)

La linea di una ¶ math = **box d'inchiostro dell'intera formula + pad ≈ 1 pt per
lato** (per righe flat il box coincide con hhea LSI: asc 0,891 / desc 0,216 em):

```
pitch = below_box(prev) + confine R-04 (after ¶, 10 pt nel corpus) + above_box(next) + ~2 pt
```

Verificato su 11 transizioni delle sonde F01–F11 + oMathPara + inline, residui
≤ ±0,05 pt (es. F01→F02: 2,596 + 10 + 10,69 + 2 = 25,29 vs 25,274 misurati;
F10→inline con frazioni: 40,36 vs 40,377).

> **Errata T27c (prima, 22 nov 2026 — ratifica differita alla revisione di
> serie T27).** La lettura «box d'inchiostro» è falsificata dal pitch fra le
> due ¶ formula di sci-10 p.5 (golden 35,209 pt; la lettura ink predice
> 31,04, la legge righe 35,23 — `TMP\t27\t27c\`). Il box è l'**unione di:
> inchiostro, hhea-flat di OGNI riga della zona alla propria baseline e al
> proprio corpo** (num/sup in su: `row_baseline + asc × S_riga`; den/sub in
> giù: `row_baseline + desc × S_riga`) **e pavimento hhea main** (asc
> 0,891 / desc 0,216 em a 12 pt).
>
> **Errata T27c (seconda, 22 nov 2026 — ratifica differita alla revisione di
> serie T27).** Sonda deliberata sul golden master (`TMP\t27\t27c\loprobe2\`:
> DOCX dal template sci-10, zone di ogni forma incorniciate da ¶ body, tutte
> prime istanze, conversione LO 26.2.6.3, 10 transizioni pulite chiuse entro
> ±0,08 pt):
>
> 1. **Nessun pad**: l'uscita della zona flat da ¶ a regola `single` misura
>    D = desc × 12 = 2,596 pt esatto al twip (2,598 misurati); ogni
>    transizione chiude entro 1–2 twip senza alcun termine aggiuntivo.
> 2. **Il confine di uscita si misura dalla baseline MAIN della zona** (non
>    dalla riga den): frac→body = D_zone(10,849) + A_body + extra + after.
> 3. **La ¶ math eredita la regola di riga del documento**: l'extra al
>    confine R-04 (276-auto → `trunc(0,15 × single)`) si applica in arrivo e
>    in uscita con il single del ¶ ospite (Cambria 11 → 1,90 pt misurati).
>    La riga math porta quindi il `single_tw` del pilcrow, non zero.
>
> Diagnosi dei difetti MCP che le due errate chiudono (sci-10 p.5): arrivo
> +0,96 pt = pad sull'ascesa; uscita −0,90 pt = pad sulla discesa meno extra
> di regola mancante; il pitch intra-formule tornava per compensazione
> quasi esatta dei due errori (+2 pad − 1,9 extra).

### L9 — oMathPara

`m:oMathPara` è un **wrapper trasparente**: nessuna spaziatura verticale
aggiuntiva rispetto a `oMath` inline (pitch identico 25,2–25,3), centratura
dalla `w:jc` della ¶ ospite (verificato jc=center su tutte le F). `m:jc` proprio
non campionato (lacuna §5.5).

### L10 — math inline nel testo

- Baseline principale math = baseline testo **+ 0,60 pt** (misurato una volta,
  corpo testo 11 / math 12; legge di scala ad altri corpi non campionata — lacuna).
- Gap laterali box↔testo: 0,666 pt (testo→math, include lo spazio finale della
  parola) e 1,596 pt (math→testo) — misura singola, costante pura non isolata.
- Il box math partecipa al line-box con il proprio inchiostro (L8).

### L11 — artefatti del canale emissione LO

Run math emessi in BT/ET separati con Tm esplicita; size talvolta 11,88–11,92
con hscale > 1 di compenso (prodotto ≈ 12); kern solo dentro run fusi. Per
l'implementazione: size esatta, hscale 1, un run per (font, classe, baseline) —
le posizioni di penna tornano entro ±0,05 pt.

### L12 — no-op dichiarati (perimetro minimo)

`m:sty` (p/bi misurati; attesi no-op anche gli altri valori), `w:rPr` dentro
`m:r` (sz misurato; rFonts presente nel laundered), `m:ctrlPr`, `m:fPr`,
`m:sSupPr` (contenitori di proprietà, ignorati), wrapper `m:oMathPara`.

## 5. Che cosa questa regola NON copre (lacune dichiarate)

1. **Wobble size/hscale** (L2/L11): compensato, non spiegato — irrilevante se si
   emette 12,00 esatto (delta ≤ 0,05 pt).
2. Costanti **G = 5/24** e **pad ≈ 1 pt**: empiriche, nessuna derivazione; conferma
   alla prima campionatura più ampia (G3).
3. **Pedice**: attacco orizzontale esatto (0,05–0,063 em) meno preciso dell'apice.
4. **Inline** (L10): baseline +0,60 pt e gap laterali misurati in un solo punto;
   scala ad altri corpi sconosciuta.
5. **m:jc** di oMathPara non campionato; `÷`, `≥` non campionati (attesi LSI).
6. **Parentesi**: nessuno stretching verificato su frazione 28 pt; casi estremi
   (frazioni molto alte) non campionati.
7. Frazioni annidate a corpo pieno: un solo caso (F03); `m:rad` con grado,
   `m:d` con begChr/endChr, `m:nary`, `m:mat` fuori perimetro minimo.
8. `m:argPr`/`m:scr`/`m:aln` mai visti nel corpus (zero istanze su 128).
9. **Script annidati (livello ≥ 2)** (sonda `probe_frac_num.py`, 22 nov,
   errata L5): attacco misurato 13,4 tw = 0,1558 em × S_lvl2 contro 12,4 tw
   previsti dalla legge lvl1 — Δ ≈ 1 tw su una sola misura (S08/S09,
   contenuto identico); taglia ricorsiva round_twips(0,6×) verificata
   (4,30 pt da 7,20); zero istanze nel corpus e nella campagna. Da pinnare
   con sonda dedicata se il censimento G3 porta script annidati.

## 6. Evidenza raccolta (22 nov 2026, banco locale)

| Artefatto (script del banco) | Che cosa dimostra |
|---|---|
| `census_omml.py` (strumento ripetibile) | 128 documenti, 2 portatori (sci-10 corpus + campagna), vocabolario effettivo del perimetro |
| `probe_stream.py` / `probe_tounicode.py` + report golden sci-10 | run/codepoint/baseline/rect del golden: font per run, baseline num/den, filetto |
| `probe_bbox.py` (`pdftotext -bbox`) | word-box delle formule del golden: num/den a corpo pieno, apice a h 7,97 |
| `probe_math_cases.py` + `probe-math-report.txt` | casi Q01–Q19: frazione, script, classi, ereditarietà corpo, inline, pitch |
| `probe_font_metrics.py` + report metriche | advance/lsb/rsb/bbox TTF (LSI, LS, OpenSymbol) + hhea; con le metriche vere gli outlier di G spariscono |
| `probe_pairs.py` + `probe-pairs-report.txt` | 150 coppie + triple: fusione, kern, gap → legge L7 |
| `probe_lines.py` + `probe-lines-report.txt` | F01–F11 + oMathPara + inline: pitch, box, no-op di stile |
| `probe_frac_num.py` + `probe-fracnum-analysis.txt` | placement num/den nel filetto (segno ASCII iniziale → a filo, altrimenti centrato; errata L4), attacco script 0,144 em ink-to-ink (errata L5), taglia script round_twips(0,6×); copie controllate g00/g01/g02 del golden |

Verbale del passo 0 e sonde: cartella di sessione del banco (T27 passo 0), metodo
black-box documentato.

## 7. Decisioni ratificate (22 nov 2026, Q1–Q8 tutte come raccomandato)

| # | Decisione | Alternativa scartata |
|---|---|---|
| Q1 | Perimetro **minimo**: oMath/oMathPara + m:r/m:t (mappa L1) + m:f + m:sSup + m:sSub; serie T27a (parser) → T27b (composizione/layout) → T27c (render+gates); estensione decisa dal censimento G3 | minimo + parentesi/m:d; sottoinsieme realistico (m:rad, m:nary, m:func) |
| Q2 | Sub-layout come **box in engine** (pattern T22f): l'engine emette advance + ink-box del box, il layout lo vede come atomo del flusso riga e usa l'ink-box per il line-box (L8) | strutture math come nuovi tipi di blocco del paginatore |
| Q3 | Vocabolario I-02: `RunContent::Math(MathZone)` tipizzato (TextRun con mappa L1, Fraction{num,den}, Sup{base,sup}, Sub{base,sub}) + **variant dedicata `Feature::Math(String)`** per i costrutti fuori perimetro, ragione localizzata alla ¶ ospite body[i], una volta per kind | riuso di `Feature::Other(String)` |
| Q4 | **Nessun font nuovo**: perimetro minimo = solo Liberation (parità col golden per costruzione); decisione OpenSymbol differita al censimento G3 (verifica licenza a monte + ADR di pinning se i documenti reali avranno parentesi) | pinning OpenSymbol ora; parentesi su Liberation |
| Q5 | Il testo math **fluisce nel canale R-13**; mirror golden esteso a `m:t` (pattern T22c); rigenerazione di lines-golden + re-freeze deliberato lines-L3 (protocollo T12a); stesso protocollo su pages-L3 se l'altezza riga muove sci-10 | canale senza math (gate «vuoto vs vuoto» per coincidenza) |
| Q6 | Gate: base (L1 ermetici + slow lane + censimento fallback atteso 6/78 → 5/78 + remeasure campagna) **+ sonda bbox promossa** a strumento del banco (prova geometrica punto-per-punto citabile nel report TDD) | solo base |
| Q7 | Campagna **50/50 come mira, non promessa**: gate Sacra 5 = zero peggiorati + sci-10 migliorato; residuo < 0,93 → classe diverso con diagnosi numerica, nessuna soglia toccata | 50/50 come criterio go/no-go |
| Q8 | Numero regola **R-16**, questo file | altro numero |

## L-MATHFONT — il font dei segni (26 dicembre 2026, LibreOffice 26.2.7.3)

Sostituisce la parte sui segni di L1. Vale per ogni carattere scritto in `m:t`:

- lettere: Liberation Serif Italic; cifre: Liberation Serif;
- segni ASCII: Liberation Serif dritto (`< > = + - * / : . | & # % ~ ^ _ "`), tranne `,` `;` `!` e l'apostrofo, corsivi;
- `( ) [ ] { }`: **OpenSymbol**;
- ogni altro segno: **Liberation Serif Italic se lo contiene** (`− ← → ≤ ≥ ≠ × · ± ∞ ∂ ∩ ≈ ≡ …`), altrimenti OpenSymbol
  (`∈ ∪ ∧ ∀ ⊂ ⇒`), altrimenti Lucida Sans Unicode (`↦ ⋃ ⋄ ⋆`);
- il punto dentro un numero appartiene al numero (`1.5`); il punto che chiude la formula è corsivo.

Non contano `m:sty`, il formato del testo, come il testo è spezzato fra gli `m:r`, la struttura che lo contiene, `m:oMathPara`.

Evidenza: `sonda236.py`, `sonda237.py`, `sonda238.py`, `sonda240.py`. Conferma sui riferimenti: 9 documenti del corpus e
l'articolo 2512.06399 (`−` 988 volte su 988 in Liberation Serif Italic, `(` 1843 volte in OpenSymbol).

**Errata.** La regola precedente (elenco chiuso di tre segni, gli altri su OpenSymbol) era stata letta su
`SAMPLES/DOCK-ADV/2512.06399v2-GOLDEN.pdf`, che **non è di LibreOffice**: il campo «producer» dice `MantoConvertPdf 0.1.0`, era una
nostra uscita. Il PDF di LibreOffice dello stesso articolo (`TMP/adv1/passo0/lo/`) dà la regola qui sopra.

**Lacune:** `m:nor` (tutto dritto in LibreOffice, parentesi comprese), i nomi di funzione scritti nel testo (`sin x`), i caratteri
matematici speciali (`𝑎`), i caratteri che nessuno dei tre font contiene. Test: `engine/tests/omml_l1_allowlist.rs`.

## L-MATHOBJECT — la formula è un oggetto (26 dicembre 2026, LibreOffice 26.2.7.3)

Corregge L7 e L8. Unità: em del corpo della formula (12 pt).

- **Riquadro di un segno** = unione dell'inchiostro allargato di un bordo β e dell'avanzamento `[0, avanzamento]`.
  β ≈ 0,054 em (0,65 pt a 12). Fra due segni restano 0,1 em fra i riquadri: con l'inchiostro sono i 5/24 di em di L7.
- Le **parentesi digitate** fra due segni contano il solo inchiostro allargato; ai bordi della formula anche l'avanzamento. In
  verticale il loro riquadro è l'inchiostro allargato (`(a)` 14,55 pt, `[a]` 13,85 pt).
- L'oggetto va dal bordo sinistro del primo riquadro al bordo destro dell'ultimo. Una barra di frazione tiene 0,05 em per lato.
- Un segno che Liberation Serif Italic non ha e che arriva da un altro font è disegnato **inclinato** come il corsivo simulato
  (matrice 0,3463, L-SYNTHSTYLE); il riquadro segue il contorno inclinato.

Evidenza: `sonda242.py`, 60 formule, larghezze entro 0,1 pt salvo `ℝ` (0,55) e `⊕` (0,25), font diverso. Il disegno di LibreOffice
sta 0,1 pt più a sinistra del nostro dentro lo stesso riquadro: non imitato.

## L-MATHSEAT — la formula nella riga (26 dicembre 2026, LibreOffice 26.2.7.3)

- L'oggetto è alto quanto il suo contenuto più 0,05 pt sopra e sotto, **senza interlinea del font**: una lettera sola fa 13,40 pt.
- **Con del testo sulla riga** l'oggetto è centrato sul riquadro del testo (interlinea compresa). Detta H la sua altezza, arriva
  H/2 + (asc − desc)/2 sopra la base del testo e H/2 − (asc − desc)/2 sotto; la base della formula non è quindi quella del testo.
- **Da sola nel paragrafo** la riga è alta H, qualunque sia il corpo del segno di paragrafo.

Evidenza: `sonda241.py`, otto formule per dieci corpi del testo, altezze e basi entro 0,1 pt (tranne `m:d` e `m:rad`, sotto).

**Lacune:** due formule sulla riga senza testo (non misurato: ognuna resta sulla propria base); `m:d`, che LibreOffice disegna con
parentesi OpenSymbol strette in orizzontale (noi 4 pt più larghi); `m:rad`, da noi 1,95 pt più alta.
Test: `engine/tests/math_object.rs`.
