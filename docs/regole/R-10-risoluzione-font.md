# R-10 — Risoluzione e sostituzione dei font: la cascata

> **Stato: ratificata** · 9 nov 2026 — derivata black-box con le decisioni D1–D10
> (D3 = tabella a 5 righe), su sola evidenza del banco (censimento font del corpus,
> `pdffonts`/`pdftohtml` sui PDF golden, registro Windows, manifest dell'ambiente,
> verità del generatore; nessun sorgente LibreOffice letto). Serve per: il crate `fonts` ·
> Test: L1 (fixture) + L3 corpus (report font completo, feature `bench`).

## 1. Scopo

Definire che cosa significa, per la risoluzione dei font, «il font richiesto dal documento è disponibile»: in
quali sorgenti si cercano i file e in che ordine (la cascata), come si identifica una
famiglia dentro un file (name table, non registro né nome file), quando scatta la
sostituzione e con quale tabella, che cosa succede quando nulla risolve (fallback finale),
quali metriche del file servono a shaping, layout e rendering PDF e che cosa finisce nel report di
trasparenza. La regola risolve **famiglie e facce**, non glifi: la scelta dello slot per
script del carattere è dello shaping, l'incorporamento nel PDF è del rendering PDF.

## 2. Origine della regola

Quattro fonti, tutte lato banco (9 nov 2026; lo script è stato
promosso a strumento ripetibile del banco — `testbench\tools\census_fonts.py`, report in
`testbench\reports\font-census.txt` — e i numeri salienti sono riportati al §7):

1. **Censimento black-box del corpus completo** (78 DOCX × 4 tier + 78 PDF golden):
   fontTable, `w:rFonts` espliciti in tutte le parti `word/*.xml`, fontScheme del tema,
   `pdffonts` su ogni golden, `pdftohtml -xml` per il caso anomalo.
2. **Registro Windows + manifest dell'ambiente** (463 file font in `C:\Windows\Fonts` con
   hash): quali famiglie esistono davvero sulla macchina del banco.
3. **Verità del generatore** (`GIT\tools\gen-corpus\scenarios.py`/`builders.py`): quali
   font ogni scenario dichiara di esercitare.
4. **Esperimento mirato sul registro**: come `cambria.ttc` viene registrato vs come si
   chiama la famiglia nel file.

## 3. Che cosa dice lo standard (ECMA-376 / ISO 29500, formato TrueType/OpenType)

OOXML nomina i font **per famiglia** (`w:rFonts` e i suoi attributi tema, fontScheme di
`theme1.xml`, `word/fontTable.xml` che è solo un registro dichiarativo) e non definisce
né dove cercare i file né come sostituirli: è territorio del renderer. Il formato del file
font invece è standard (TrueType/OpenType): l'identità della famiglia vive nella **name
table** (nameID 1 = famiglia, nameID 16 = famiglia tipografica, nameID 2/17 =
sottofamiglia), lo stile della faccia in `OS/2` (`fsSelection`) e `head` (`macStyle`), le
metriche verticali in `hhea` e `OS/2`, il passo dei glifi in `hmtx`. Un file `.ttc` è una
**collezione**: ogni faccia ha le proprie tabelle e il proprio indice. Conclusione che
guida tutta la regola: **l'identità si legge dalla name table del file**, non dal nome
del file né dal registro (prova al §7.3).

## 4. La regola — la cascata

### 4.1 Le sorgenti, in ordine (decisione già presa §13.2-17 del piano, qui formalizzata)

Per ogni famiglia richiesta, si cercano le sorgenti in questo ordine e **la prima che la
contiene vince**:

1. **cartelle configurate** (`FontStoreConfig::extra_dirs`, in ordine di dichiarazione);
2. **font di sistema**: scansione directory delle cartelle canoniche di Windows
   (`C:\Windows\Fonts` sempre; la cartella per-utente
   `%LOCALAPPDATA%\Microsoft\Windows\Fonts` se esiste). Il registro **non** si consulta
   per l'identità (§7.3); i font registrati fuori dalle cartelle canoniche non sono
   indicizzati (caso limite §5);
3. **bundle OFL garantito** distribuito col prodotto (Carlito/Caladea/Liberation,
   versioni pinnate con ADR dedicata, §9-D9).

L'origine di ogni risoluzione è registrata nel report. Parità col banco: LibreOffice sul
banco non ha bundle propri (`share\fonts\truetype` vuoto, §7.4) e usa i font di sistema —
la sorgente 2 è quella che il golden master esercita.

### 4.2 Identità della famiglia

- Il nome famiglia si legge dalla name table: si indicizzano **sia nameID 1 sia nameID 16**
  (quando 16 esiste è la famiglia tipografica, più corretta; 1 resta per i font che non
  lo dichiarano).
- Confronto **case-insensitive con trim** sugli spazi estremi. Per il corpus tutte le
  famiglie sono ASCII; nessuna normalizzazione Unicode oltre a questa (decisione
  dichiarata, §9-D2).
- Un `.ttc` contribuisce **una voce d'indice per faccia**, ciascuna col proprio indice:
  `cambria.ttc` espone «Cambria» e «Cambria Math» come famiglie distinte.

### 4.3 La tabella delle sostituzioni (metriche-compatibili, bundle OFL)

La sostituzione scatta **solo** se la famiglia richiesta non è presente in **nessuna**
delle tre sorgenti (§9-D4). Il sostituto si cerca a sua volta nella stessa cascata (di
norma vive nel bundle; sul banco anche nel sistema). Tabella ratificata (D3):

| Richiesto | Sostituto | Natura |
|---|---|---|
| Calibri | Carlito | metriche-compatibile (garanzia di risoluzione dei font) |
| Cambria | Caladea | metriche-compatibile (garanzia di risoluzione dei font) |
| Arial | Liberation Sans | metriche-compatibile (garanzia di risoluzione dei font) |
| Times New Roman | Liberation Serif | metriche-compatibile (riga aggiuntiva, D3) |
| Courier New | Liberation Mono | metriche-compatibile (riga aggiuntiva, D3) |
| Arial MT | Arial | alias di nome legacy (T28b) |
| ArialMT | Arial | alias di nome legacy (T28b) |
| Courier | Courier New | alias di nome legacy (T28b) |

Ogni sostituzione applicata è una voce tipizzata del report. Nota di onestà: **sul banco
la sostituzione non scatta mai** (tutte le famiglie richieste dal corpus sono installate,
§7.2) — la tabella è esercitata solo dalle fixture L1, che costruiscono store senza le
famiglie originali.

> **Errata ratificata · 23 nov 2026 (T28b)**: aggiunte tre righe di **alias di nome
> legacy** alla tabella: «Arial MT»/«ArialMT» → Arial (grafie dell'era PostScript dello
> stesso font: il golden master LibreOffice risolve «Arial MT» incorporando l'Ariale
> reale, evidenza DOCK-ADV `TMP\dock-adv\fontprobe-after.txt`) e «Courier» → Courier New
> (la mappa GDI). Diversamente dalle righe OFL, il sostituto è una famiglia che tipicamente
> esiste **di sistema**: la riga esiste perché i documenti reali pilotano interi stili con
> questi nomi. La condizione di scatto non cambia (D4: solo se il nome richiesto è assente
> da ogni sorgente — una macchina che installi davvero «Arial MT» come famiglia vince in
> diretto). La nota di onestà qui sopra va letta aggiornata: le righe alias **scattano sul
> banco** sui documenti reali (DOCK-ADV), non sul corpus certificato.

### 4.4 Selezione della faccia dentro la famiglia

Le proprietà del run (I-03) portano `bold`/`italic`. La faccia si sceglie tra quelle
indicizzate della famiglia usando `OS/2::fsSelection` + `head::macStyle`:

> **Errata ratificata · 10 nov 2026**: `head::macStyle` non è consultabile — ttf-parser
> 0.25 non lo espone (ADR-0005). La sorgente effettiva dei flag di stile è
> `is_bold()`/`is_italic()` di ttf-parser: OS/2 `fsSelection`, con `is_italic()` che
> onora anche un `post.italicAngle` non nullo. Il caso divergente (italicAngle ≠ 0 con
> fsSelection non-italic) non esiste nel corpus né nelle fixture L1 (che non scrivono la
> tabella `post`).

- match esatto (regular/bold/italic/bold-italic) → quella faccia;
- faccia mancante → la **faccia reale più vicina** (regular per un run bold su famiglia
  solo-regular, ecc.) + nota tipizzata `FaceApproximated` nel report.

> **Errata ratificata · 23 nov 2026 (T28a)**: la selezione di cui sopra corre su un bucket
> che può essere **fuso** dall'indicizzazione doppia di §4.2: una faccia il cui nameID 1 è
> «Arial Narrow» ma il cui nameID 16 è «Arial» finisce anche nel bucket «arial». Senza
> precedenza, l'ordinamento deterministico dei percorsi (byte-lessicografico:
> `ARIALN.TTF` < `arial.ttf`) faceva vincere la faccia sbagliata **con match creduto
> esatto** — sul banco ogni richiesta «Arial» restituiva Arial Narrow (evidenza
> DOCK-ADV: `TMP\dock-adv\fontprobe-output.txt`, `nametables.txt`). Legge: le facce
> registrate sotto il **proprio nameID 1** (primarie) hanno precedenza assoluta nella
> selezione del bucket; le alias nameID 16 lo rendono solo **trovabile** e non competono
> mai — né per la famiglia né per lo stile (uno stile mancante si approssima sulle facce
> primarie, non si prende in prestito dall'alias). Un bucket **solo-alias** (nessuna
> faccia primaria: il caso «Carlito Display»/«Carlito» di §5) risolve sulle sue alias.

In MVP **nessuna sintesi** di grassetto/corsivo (niente embolden/oblique artificiali): si
usa una faccia vera e la divergenza è dichiarata (§9-D6).

### 4.5 Fallback finale

Se famiglia e sostituto non risolvono in nessuna sorgente:

- la risoluzione **non fallisce e non si ferma**: `LastResort` deterministico = faccia
  Regular di Carlito se presente, altrimenti la prima faccia disponibile nell'ordine di
  scansione; nota tipizzata `MissingFont { family }` nel report;
- in parallelo esiste l'API severa `FontStore::require(families)` (I-04): fallisce con
  `MissingFonts` elencando **tutte** le famiglie finite in LastResort. È il canale con
  cui CLI e banco verificano la garanzia di risoluzione dei font ed è il soggetto del RED «risoluzione che
  fallisce elencando i font non trovati».

### 4.6 Metriche esposte

Il crate `fonts` espone per ogni faccia (in **unità font**, cioè frazioni di em; la conversione a
punti è del layout con la formula di R-06 §4.7):

- `units_per_em` (`head`);
- `hhea`: ascender, descender, line_gap;
- `OS/2` typo: ascender, descender, line_gap; `OS/2` win: ascent, descent;
- `OS/2` v2+: `cap_height` (opzionale).

> **Conferma · 10 nov 2026**: `usWinDescent` è il valore **grezzo di tabella, senza
> segno** (positivo, es. 700), come da specifica OS/2. ttf-parser lo espone negato
> (`windows_descender()`, per la sua aritmetica interna) e il codice rimonta il segno:
> «dal file» = valore di tabella senza segno.

Si espongono **tutte** le famiglie di metriche verticali: quale governi l'altezza di
riga è decisione della regola dell'altezza di riga, su evidenza del banco, e non va bruciata qui (§9-D7).

### 4.7 Il report (trasparenza, pattern `StyleReport`)

`FontReport` aggrega per risoluzione (famiglia+stile): richiesta, famiglia effettiva,
origine (Configured/System/Bundle/LastResort), sostituzione applicata, faccia selezionata
e note (faccia approssimata, font saltato perché corrotto, cartella assente), con
conteggi. Il banco lo salva come artefatto della garanzia di risoluzione dei font.

### 4.8 Determinismo

Scansione con ordine stabile (percorsi ordinati lessicograficamente per sorgente, facce
in ordine di indice): stesso `FontStoreConfig` → stesso indice → stesso report.

## 5. Casi limite dichiarati

| Caso | Comportamento |
|---|---|
| Faccia richiesta mancante (bold su famiglia solo-regular) | Faccia più vicina + nota `FaceApproximated` (§4.4) |
| `.ttc` con più facce | Una voce d'indice per faccia, col proprio indice (§4.2) |
| nameID 16 ≠ nameID 1 | Si indicizzano entrambi; «Cambria» e «Cambria Math» coesistono. Nel bucket fuso vince la faccia col nameID 1 esatto (errata §4.4, T28a) |
| Stessa famiglia in configured e system | Vince la cartella configurata (ordine della cascata) |
| File non-font o font corrotto in una sorgente | Saltato e contato (`SkippedInvalidFont`), mai errore |
| Cartella configurata assente o vuota | La cascata prosegue + nota |
| Font registrato nel registro ma fuori dalle cartelle canoniche | Non indicizzato (MVP: scansione directory, §4.1) |
| Famiglia non risolvibile in nessuna sorgente | LastResort + nota `MissingFont`; `require` fallisce elencandola (§4.5) |
| Nome famiglia richiesto vuoto | Non è di questa regola: il default quando lo slot ascii è `None` appartiene a una regola di impaginazione |
| Famiglia richiesta con maiuscole/spazi diversi («calibri », «CALIBRI») | Match case-insensitive con trim (§4.2) |

> **Omologazione · 10 nov 2026**: solo i file con estensione `.ttf`/`.otf`/`.ttc` sono
> candidati all'indicizzazione; ogni altro file è ignorato **in silenzio** (nessuna nota),
> anche se il contenuto fosse un font valido — evita note spurie nelle cartelle di sistema
> (eula.txt, readme…). Un font con estensione atipica va esposto con l'estensione giusta in
> una cartella configurata.

## 6. Che cosa questa regola NON copre

- **Shaping e scelta dello slot per script** (ascii/hAnsi/eastAsia/cs per carattere,
  `w:hint`): shaping. Qui si risolve la famiglia richiesta dalla cascata I-03 (slot ascii,
  R-01 D5).
- **Incorporamento e subsetting nel PDF**: rendering PDF.
- **Formule OMML** (`m:oMath`): post-MVP (piano, tag `sci-`). Sul banco LibreOffice le
  rende col suo motore Math usando LiberationSerif±Italic (osservato in `sci-10`,
  §7.5): non è una sostituzione di famiglia e non vincola MantoConvertPdf. Conseguenza: `sci-10` è
  candidato **classe attesa «diverso»** nel registro delle classi (R-14 §4.3) quando il
  banco confronta i PDF di MantoConvertPdf (§9-D10).
- **Font simbolo per la numerazione** (Symbol nei marker di `numbering.xml`): regola
  futura, post-MVP.
- **Variable fonts**: si legge l'istanza di default; nessun controllo delle variazioni
  (post-MVP).
- **Hinting e rasterizzazione**: non ci riguarda (il PDF porta i glifi, rasterizza il
  viewer).
- **Font incorporati nel pacchetto DOCX** (`word/fonts/*.odttf` offuscati): post-MVP; il
  corpus non li esercita.
- **Color fonts** (COLR/CBDT), effetti: fuori.

## 7. Evidenza raccolta (9 nov 2026, banco locale)

1. **Dichiarato vs usato.** fontTable dichiara 10 famiglie ma metà è rumore del template
   python-docx: Courier (2 stili mai applicati), Times New Roman, Symbol, ＭＳ 明朝,
   ＭＳ ゴシック, MS Mincho, MS Gothic non compaiono in **nessun** golden (0/78 PDF).
   Operativi sono solo: tema (major.latin = Calibri, minor.latin = Cambria su tutti i 78),
   Consolas (10 doc: `sci-01..08` + `f-03` + `stress/sci-long`), Georgia e Trebuchet MS
   (`f-02`).
2. **Golden (`pdffonts`, 78 PDF):** Cambria 78, Calibri 65, Cambria-Bold 59,
   Calibri-Italic 51, Calibri-Bold 36, Cambria-Italic 28, Consolas 10, Georgia 1,
   TrebuchetMS 1, Calibri-BoldItalic 1. Tutte le famiglie richieste operativamente sono
   installate sul banco: **LibreOffice non ha mai sostituito una famiglia sul corpus** —
   la tabella §4.3 è territorio delle fixture L1.
3. **Registro ≠ name table.** `cambria.ttc` è registrato come valore «Cambria & Cambria
   Math (TrueType)»: il nome del valore di registro non è il nome famiglia. L'identità si
   legge dalla name table del file (argomento diretto per la dipendenza ttf-parser,
   ADR-0005 accettata).
4. **LibreOffice senza bundle propri.** `C:\Program Files\LibreOffice\share\fonts\
   truetype` contiene 0 file: il golden master usa i font di sistema. La sorgente
   «sistema» della cascata è quella che garantisce la parità col banco; il bundle OFL del
   prodotto va distribuito e registrato a parte (e sul banco non è mai necessario).
5. **`sci-10` è l'unico golden con LiberationSerif±Italic.** Nel DOCX le uniche
   `<m:oMath>` dell'intero corpus (2 formule: `x=-b±√Δ/2a` ed `E=mc²`, iniettate dal
   generatore, `scenarios.py:367-369`). `pdftohtml -xml` mostra quelle righe rese in
   LiberationSerif: è il font del motore Math, non una sostituzione. OMML = post-MVP →
   classe attesa «diverso» per `sci-10` (§9-D10). Caveat del canale: il testo di quelle
   righe esce da `pdftohtml` mojibake (ToUnicode imperfetto del subset) — stesso genere
   di artefatti censiti sul canale pdftotext.
6. **Installati sul banco** (manifest dell'ambiente, hash): Calibri, Carlito, Caladea, Cambria
   (TTC), Georgia, Consolas, Liberation, Courier New, Times New Roman — 463 file. La
   macchina del banco è la sorgente «sistema» completa per il corpus.
7. **Caveat del censimento** (dichiarati): il regex sui `w:rFonts` catturava anche i
   valori di `w:lang` («ja-JP», «en-US»: artefatti, non font); i nomi `pdffonts` sono
   PostScript («TrebuchetMS» = famiglia «Trebuchet MS»); `fontTable.xml` è un registro
   dichiarativo, non la sorgente operativa (i run contano, lui no).

## 8. Esempio minimo

- `features/f-01.docx`: la cascata I-03 richiede Calibri (Title) e Cambria (corpo) →
  entrambe in `C:\Windows\Fonts` (Cambria = faccia del TTC) → origine System, zero
  sostituzioni, zero note; report: 2 famiglie risolte.
- Macchina senza Calibri (fixture L1): Calibri assente da ogni sorgente, Carlito presente
  nel bundle → risoluzione `Substituted { Calibri → Carlito }`; run bold → faccia Bold di
  Carlito.
- Documento che chiede «Fantasy Serif» (inesistente ovunque): LastResort (Carlito) + nota
  `MissingFont { "Fantasy Serif" }`; `require(["Fantasy Serif"])` →
  `Err(MissingFonts { families: ["Fantasy Serif"] })`.
- `synthetic/sci-10.docx`: famiglie richieste = solite (Cambria/Cambia, Consolas no);
  le formule OMML non passano da R-10 in MVP — differenza attesa e dichiarata.

## 9. Decisioni ratificate (9 nov 2026)

- **D1 — Cascata** (formalizza la decisione §13.2-17 già presa): configurati → sistema →
  bundle OFL; vince la prima sorgente che contiene la famiglia; origine sempre nel
  report. Sistema = scansione delle cartelle canoniche, registro mai consultato per
  l'identità.
- **D2 — Identità famiglia**: name table (nameID 1 e 16 entrambi indicizzati), match
  case-insensitive + trim; TTC indicizzato per faccia.
- **D3 — Tabella sostituzioni**: le tre righe della garanzia (Calibri→Carlito,
  Cambria→Caladea, Arial→Liberation Sans) **più** le due righe aggiuntive (Times New
  Roman→Liberation Serif, Courier New→Liberation Mono, stesso set Liberation). Perimetro
  ratificato: **5 righe**.
- **D4 — Quando scatta**: solo a famiglia interamente assente dalle tre sorgenti; il
  sostituto si cerca nella stessa cascata; sempre nel report.
- **D5 — Fallback finale**: LastResort deterministico (Carlito se presente, altrimenti
  prima faccia disponibile) + nota; il rendering non si ferma mai. L'API severa
  `require` fallisce elencando le famiglie in LastResort (soggetto del RED della risoluzione dei font).
- **D6 — Selezione faccia**: match esatto su fsSelection/macStyle, altrimenti faccia
  reale più vicina + nota; niente sintesi in MVP. *(Errata 10 nov 2026 sui flag consultati:
  v. §4.4.)*
- **D7 — Metriche**: units_per_em + hhea + OS/2 (typo e win) + cap_height; la scelta
  dell'altezza di riga è rimandata alla regola dell'altezza di riga su evidenza del banco.
- **D8 — Report**: aggregato per risoluzione (famiglia+stile) con conteggi e note
  tipizzate, pattern `StyleReport`.
- **D9 — Bundle pinning**: versioni del bundle OFL pinnate con ADR dedicata
  (richiesta delle convenzioni di progetto). Proposta: le **stesse versioni installate sul banco e
  hashate nel manifest dell'ambiente**, così banco e prodotto coincidono; acquisizione dai canali
  ufficiali al momento in cui il bundle diventa deliverable (il banco non lo
  esercita mai: la sorgente sistema copre tutto).
- **D10 — OMML/`sci-10`**: post-MVP confermato; classe attesa «diverso» per `sci-10` da
  registrare nel registro classi (R-14 §4.3) all'attivazione del confronto PDF di MantoConvertPdf.

## L-FONTBOX — l'ingombro del font incorporato (26 dicembre 2026)

Nel font ridotto che entra nel PDF la tabella `head` dichiara l'**unione degli ingombri dei soli glifi incorporati**, non
quella del font intero. È ciò che si legge nei PDF di LibreOffice: per `Cambria` −538, −447, 1631, 1442 contro −3020, −5046,
5873, 6383 del font completo; `Calibri` e `Calibri-Italic` coincidono allo stesso modo, numero per numero.

Conta per chi guarda il PDF: con un ingombro enorme poppler rinuncia a collocare le lettere con precisione inferiore al
pixel. A 100 dpi la somiglianza dei documenti del banco passa da 0,955-0,980 a 0,9998 con le stesse posizioni nel PDF.

Test: `pdf-out/tests/fonts_embedding.rs`. **Lacuna:** i font con contorni CFF conservano l'ingombro del font intero.

## L-EASTASIASUB — font orientali mancanti e segni in comune (26 dicembre 2026)

Quando il font di `w:eastAsia` non è installato né incorporato, LibreOffice 26.2.7.3 lo sostituisce **in base al nome**,
qualunque sia `w:lang` (`sonda190.py`, 33 nomi, cinque lingue):

| Font dichiarato | Sostituto |
|---|---|
| 黑体, SimHei | SimSun |
| 楷体, FangSong, MingLiU, PMingLiU, 新細明體, MS Mincho, ＭＳ 明朝, MS PMincho, Batang, 바탕 | Arial Unicode MS |
| Meiryo | MS Gothic |
| Gulim, GulimChe, Dotum, DotumChe, 돋움 | Malgun Gothic |
| BatangChe, Gungsuh, GungsuhChe | Arial Unicode MS |
| ogni altro (等线, DengXian, KaiTi, Yu Mincho, Noto Sans CJK…) | MS UI Gothic |

I caratteri che il sostituto non ha seguono il ripiego per singolo carattere già in uso. Se nemmeno il sostituto c'è (un
altro PC, Linux) resta la scelta di prima. Resta la riga già misurata sui documenti veri per `宋体`; `맑은 고딕` nello slot
orientale è sempre MS UI Gothic, mentre nello slot latino resta SimSun (numeri di riga di L4-144).

**Segni in comune:** virgolette tipografiche, lineette, `…`, frecce, simboli e forme (U+2010-2BFF) usano il font orientale
se seguono un carattere orientale, se aprono un testo orientale, o se il run ha `w:hint="eastAsia"`. I segni di Latin-1
(`· × ÷ ° ± § © £ ½`), il greco e il cirillico mai. Lacuna: `€` e `²`, che LibreOffice tratta come segni in comune.

Test: `engine/tests/script_slot.rs`.

## L-NEUTRALRUN — spazi e segni in comune fra pezzi diversi (1 gennaio 2027)

LibreOffice 26.2.7.3, `sonda698.py`, da 59 a 80 casi su 98. Uno spazio (anche unificatore o tipografico) prende lo slot dell'**ultimo
carattere vero che lo precede nel paragrafo**, anche se sta in un altro run con un altro formato; all'inizio del paragrafo quello del
primo che segue, saltando i segni in comune. Con `w:hint="eastAsia"` resta orientale. Dopo una tabulazione è latino. Prima guardavamo
solo il run dello spazio: accanto al testo cinese usciva latino, e più stretto.

Test: `engine/tests/script_slot.rs`. Documento: L1-12. **Lacune:** dopo un a capo forzato o una tabulazione che apre un tratto composto
a parte LibreOffice usa il latino anche per i segni in comune, noi guardiamo il testo che segue (12 casi; gli altri 6 differiscono solo
nell'ordine in cui si estrae l'arabo). In L1-12 LibreOffice lascia uscire dal margine destro le righe in `Emphasis`: noi no.

## L-ASIANLATIN — un carattere orientale mancante nel testo latino (31 dicembre 2026)

LibreOffice 26.2.7.3. Quando il carattere dello slot **latino** (`w:ascii`, `w:hAnsi`, anche preso dal tema) ha un nome orientale e non è
installato, decide il nome, anche in grassetto e per l'altezza delle righe vuote:

| Font dichiarato | Sostituto |
|---|---|
| ＭＳ 明朝, ＭＳ Ｐ明朝, MS Mincho, MS PMincho, 楷体, FangSong, 新細明體, PMingLiU, 바탕, Batang | Arial Unicode MS |
| メイリオ, Meiryo | MS Gothic |
| 黑体, SimHei | SimSun |
| 굴림, Gulim, GulimChe, Dotum, DotumChe, 돋움 | Malgun Gothic |
| MingLiU, BatangChe, Gungsuh, GungsuhChe | Arial Unicode MS |
| Gautami | Nirmala UI |
| MT Extra, Bookshelf Symbol 7, MS Outlook | OpenSymbol |
| HGｺﾞｼｯｸM | MS UI Gothic |
| ogni altro nome scritto in caratteri orientali (游明朝, 等线, 仿宋, 標楷體…) | SimSun; MS UI Gothic se `fontTable.xml` lo dice `swiss` |

Un nome in lettere latine fuori dalla tabella (DengXian, Yu Mincho, KaiTi) segue la classe, come ogni altro. Lo slot orientale resta quello
di L-EASTASIASUB. Se il sostituto non è installato valgono le regole di prima.

Evidenza: `sonda652.py` (46 su 46), `sonda653.py` (100 su 100, con `fontTable.xml`), `sonda654.py` (grassetto, 18 su 18), `sonda651.py`.
Test: `fonts/tests/asian_latin.rs`. Casi reali: L5-146 (somiglianza da 0,822 a 0,985), L5-127 (da 0,859 a 0,974).

La `@` davanti al nome (la versione per il testo verticale) non conta, in nessuno dei due slot (`sonda675.py`, 95 nomi per 7 voci:
642 su 665 nello slot latino; restano le lettere dei tre font di simboli e David e Miriam `swiss`). Documento: L1-09, da 0,973 a 0,999.

## L-SCRIPTNAME — che cosa fa di un font mancante una scrittura a mano (31 dicembre 2026)

LibreOffice 26.2.7.3, `sonda676.py` (41 nomi, tre voci, quattro stili). Un font non installato diventa **Palace Script MT** (in
grassetto Segoe Script, in grassetto corsivo ancora Palace Script MT) se il suo **nome contiene «script»**, in qualunque punto e
qualunque sia la voce di `fontTable.xml`. La voce `script` da sola **non conta**: vale come nessuna voce. La lettura precedente
l'attribuiva alla voce perché il font di prova si chiamava «Zzz Script».

Test: `fonts/tests/g3_fonttable_struct.rs`. **Lacune:** altre parole del nome che LibreOffice riconosce (Hand, Handwriting,
Calligraphy, Chancery, Mono, Typewriter, Symbol, Dingbats, Titling, Capitals), «Script Bold» senza grassetto, «Serif» con voce `swiss`.

## L-SHAREDGLYPH — due caratteri con lo stesso disegno (31 dicembre 2026)

Un font può disegnare due caratteri con lo stesso glifo: maiuscole e minuscole di Algerian, o il segno di «manca» di ogni lettera che
non ha. La tabella del testo copiabile (ToUnicode) ne nomina uno solo, il primo usato. LibreOffice racchiude ogni altro uso in un
tratto `ActualText` col testo suo (L1-09, pagine 4 e 6: `<FEFF0061>` attorno alla «a» di «Algerian»). Da noi l'uso si staccava già
nello stesso punto, ma senza il testo: si copiava «AlgeriAn». Ora il tratto lo porta, anche nelle righe con tabulazioni.
I caratteri invisibili (larghezza zero, segni di direzione) non hanno tratto, come in LibreOffice (L5-191, L4-129).

Test: `engine/tests/label_race.rs`.

## L-EATHEME — font orientale preso dal tema (26 dicembre 2026)

LibreOffice 26.2.7.3, `sonda209.py` (72 documenti) e `sonda213.py` (precedenze). `w:eastAsiaTheme` (`majorEastAsia`,
`minorEastAsia`) si risolve così:

1. `w:themeFontLang w:eastAsia` delle impostazioni sceglie la voce `a:font` dello script: `zh-CN` → `Hans`, `zh-TW` (e
   `HK`, `MO`, `Hant`) → `Hant`, `ja` → `Jpan`, `ko` → `Hang`. La voce **vince anche su un `a:ea` dichiarato**;
2. senza lingua, o senza la voce, vale `a:ea`;
3. un `a:ea` vuoto è il nome vuoto, che LibreOffice rende con Arial Unicode MS.

Al nome trovato si applica poi L-EASTASIASUB. Nello slot orientale **il riferimento al tema vince sul nome esplicito**
scritto accanto, sul testo e negli stili (il contrario di quanto facciamo per lo slot latino, D1); il nome esplicito vale
quando il tema non risolve nulla (lettura dichiarata, non misurata). Il riferimento scritto sul testo viaggia in
`RunProps::font_theme_east_asia` (I-02).

Misurate le lingue `zh-CN`, `zh-TW`, `ja-JP`, `ko-KR`, `en-US`; `HK`, `MO` e `Hant` sono dedotte. Lacuna: senza alcuna
dichiarazione orientale LibreOffice usa NSimSun, noi il ripiego di prima.

Test: `docx-styles/tests/east_asia_theme.rs`, `engine/tests/script_slot.rs`.

## L-BALANCESPACE — spazi orientali larghi mezzo em (26 dicembre 2026)

Con l'impostazione di compatibilità `w:balanceSingleByteDoubleByteWidth` lo spazio disegnato nel font orientale è largo
**mezzo em** qualunque sia il font (più la spaziatura del testo); il glifo e la sua larghezza nel PDF non cambiano, si
sposta la penna (`sonda215.py`, sei font, modalità 14 e 15). Documenti: L4-144, L2-037.

**Spazi latini (28 dicembre 2026).** Con la stessa impostazione è largo mezzo em anche lo spazio latino che:

- apre o chiude un tratto di testo: cambio di formattazione, segnalibro, campo, collegamento, tabulazione, interruzione di riga, inizio del
  paragrafo, passaggio a un ideogramma;
- sta accanto a un altro spazio.

Gli altri, fra due parole dello stesso tratto, restano com'erano. `w:w` non cambia il mezzo em, `w:spacing` si aggiunge. Nel maiuscoletto ogni cambio
di corpo apre un tratto. Evidenza: `sonda454.py` e `sonda455.py`, 98 casi. Documenti: L4-144 da B ad A, L2-034, L4-122, L4-147.

**Lacune:** LibreOffice tratta `w:val="0"` come acceso e allarga lo spazio accanto a uno spazio unificatore; noi no. Test:
`engine/tests/script_slot.rs`.

## L-MARKRUN — il segno condiviso segue il run prima (26 dicembre 2026)

Un segno usato da entrambe le scritture (`℃`, `→`…) che apre un run, con gli eventuali spazi davanti, prende la classe con cui
**finisce il run precedente**, qualunque sia il `w:hint` dei due: font orientale dopo un ideogramma o dopo uno spazio con il
suggerimento, latino dopo una lettera, una cifra o un punto, anche se segue un ideogramma. Solo a inizio paragrafo decide il
testo che segue (`sonda216.py`, 340 casi su 340). Documento: L6-235.

**Lacuna:** in L6-235 pagina 8 il `℃` dopo `1,100` è nel font orientale in LibreOffice e la sonda non lo riproduce.
Test: `engine/tests/script_slot.rs`.

## L-CTLSUB — famiglia complessa mancante (26 dicembre 2026)

Una famiglia sconosciuta nello slot `w:cs` (`Mangal`, `Raavi`, `Latha`, `Traditional Arabic`, `TH SarabunPSK`…) è resa con
**Arial Unicode MS** quando il testo complesso non è né grassetto né corsivo (`w:bCs`, `w:iCs`; `w:b` da solo non conta),
qualunque sia la scrittura. `Angsana New`, `Cordia New` e `Browallia New` → Tahoma. Con uno stile si ripiega per scrittura:
Nirmala UI per le indiane, come prima. I nomi con un sostituto della tabella metrica (`Helvetica`, `Verdana Pro`) non
cambiano (`sonda217.py`, `sonda218.py`). Il sostituto vale solo per il testo complesso: il testo **latino** della stessa
famiglia segue la regola generale delle famiglie mancanti (`sonda222.py`, 50 casi su 50), tranne le tre thailandesi, sempre
Tahoma. La vecchia riga `Mangal` → Nirmala UI della tabella valeva per tutto ed è stata tolta. Documento: L5-179 (D → B).

**Lacune** (nessun documento del corpus): thailandese con stile (LibreOffice: Microsoft Sans Serif), arabo ed ebraico con
stile in una famiglia mancante, nessuna famiglia dichiarata. Test: `engine/tests/script_slot.rs`.

## L-SYNTHSTYLE — grassetto e corsivo simulati (26 dicembre 2026)

Quando il font scelto non ha lo stile chiesto dal testo, LibreOffice 26.2.7.3 lo simula (`sonda191.py`, `sonda192.py`,
35 famiglie):

- **grassetto**, se il font ha un peso (`usWeightClass`) sotto 600 e non è a peso variabile: i glifi sono riempiti e
  contornati nel colore del testo, con un tratto largo **corpo / 30** (corpo effettivo, anche negli apici);
- **corsivo**, se il font non è corsivo: matrice del testo inclinata di **0,34625**.

Gli avanzamenti e le altezze di riga non cambiano. Il font simulato è un font a parte nel PDF (stesso programma, altro
sottoinsieme, altra etichetta).

**Lacune:** LibreOffice non simula il grassetto quando il carattere arriva da un ripiego coreano (`한` in Arial grassetto);
i font incorporati nel documento e le equazioni non sono coperti.

Test: `pdf-out/tests/synthetic_style.rs`, `engine/tests/synthetic_style.rs`.

## L-OPENSANS — Open Sans mancante diventa OpenSymbol (26 dicembre 2026)

`Open Sans` (e `OpenSans`) non installato, né grassetto né corsivo, si risolve in **OpenSymbol**: spazi, cifre e simboli
vengono da lì, le lettere che gli mancano da Segoe UI. Grassetto e corsivo seguono la regola generale
(`sonda231.py`, 16 famiglie). Documento: L2-037, dove tutto si riduce a uno spazio.

**Lacuna:** anche una famiglia di nome `Symbolic` fa lo stesso; altri nomi simili non misurati.

Test: `engine/tests/script_slot.rs`.

## L-NAMEDFONT — nome scritto accanto al tema (29 dicembre 2026)

Stato: ratificata (29 dic 2026, delega del committente). Sonda `sonda549.py`, LibreOffice 26.2.7.3.

Con Aptos mancante, lo stesso documento può usare due sostituti: il riferimento al **tema** legge il carattere con grazie di ripiego,
il **nome scritto** in `w:rFonts` legge la classe della `fontTable` (`swiss`: Liberation Sans, grassetto Arial Black). Prima un
nome raggiunto dal tema seguiva ovunque la riga del tema. Vale per Aptos e Aptos Display, le famiglie di cui la riga del tema è
misurata; se il carattere è installato o incorporato non cambia nulla.

**Lacuna dichiarata**: un nome scritto in uno **stile** o nei predefiniti del documento segue ancora la riga del tema.

## L-NEARNAME — nomi scritti in modo diverso (30 dicembre 2026)

Stato: ratificata (30 dic 2026, delega del committente). Sonde `sonda574.py`, `sonda575.py`, `sonda577.py`, `sonda578.py`, LibreOffice 26.2.7.3.

Una famiglia che manca con il suo nome esatto si cerca, prima di ogni sostituzione, fra quelle installate **ignorando maiuscole e
segni** (spazi, trattini, punti, trattini bassi): `ArialNarrow` e `Arial-Narrow` leggono Arial Narrow, `CourierNew` legge il vero
Courier New, `Sim Sun` legge SimSun. Inoltre:

- ciò che segue una virgola non conta: `ArialNarrow,Bold` è Arial Narrow nello stile del testo;
- la scrittura dopo il nome non conta: `Arial CE`, `Courier New CYR`;
- i suffissi `PSMT`, `PS` e `MT` non contano per le famiglie misurate: Arial, Arial Narrow, Courier New, Garamond, Times New Roman;
- `Times-Roman`, `Times Roman` e `TimesRoman` leggono Liberation Serif, `Courier-Bold` Liberation Mono, `Arial-BoldMT`,
  `Arial-ItalicMT`, `Helvetica-Oblique` e `ArialNarrow-Bold` Liberation Sans, `TimesNewRoman-Bold` Liberation Serif.

**Errata della tabella metrica (L-FONTTABLE §2.5).** Le parole `Bold` e `Italic` nel nome **non forzano mai la faccia**: decide lo
stile del testo (`Cambria-Bold` in un testo normale è Caladea normale). La regola precedente veniva da L4-114 e L4-136, dove però il
testo era grassetto e corsivo per proprietà sue; i due documenti non cambiano.

**Lacune dichiarate.** LibreOffice sceglie anche per somiglianza, e noi no: `SegoeUI-Bold` (Segoe UI Black), `CenturyGothic-Bold`
(Century Schoolbook), `GillSansMT-Bold`, `Garamond-Bold` (Times New Roman), `Consolas-Bold`, `Constantia-Bold`, `Trebuchet` (Verdana),
`Comic Sans`, `ArialUnicode`. `VerdanaMT` e `GeorgiaMT` non perdono il suffisso.
`TimesNewRomanPS-BoldMT`, `-ItalicMT` e `-BoldItalicMT` impongono invece lo stile del nome; da noi solo il primo legge Bodoni MT Black. Nessuno di questi nomi compare nei documenti di prova.

Test: `fonts/tests/near_name.rs`, `fonts/tests/g3_fonttable_struct.rs`.

## L-FONTWEIGHT: il peso nel nome di un carattere assente

30 dicembre 2026, LibreOffice 26.2.7.3, `sonda593.py` (90 nomi in quattro stili, 203→266 su 360). Completa le parole nel nome di
L-FONTTABLE §2.4:

- `ExtraLight`, `UltraLight` e `Semilight` valgono come `Light`; `Heavy` vale come `Bold`;
- il **grassetto** di un nome leggero segue la classe, come senza la parola: Arial Black per `swiss`, Bodoni MT Black per le altre;
- il **corsivo** di Arial Black, chiesto da un nome `swiss` in grassetto o pesante, è Segoe UI Black corsivo.

Casi reali: L5-132, L5-144, L5-145 (`EC Square Sans Pro Light` in grassetto). Test: `the_weight_of_a_missing_name_yields_to_bold`.

**Lacune**: corsivo dei nomi leggeri con grazie (Calibri Light o Bookman Old Style in LibreOffice); `Light Condensed`; la classe
`script`, che qui LibreOffice tratta come quella con grazie; un `altName` installato con la stessa parola di peso (Corbel Light).

## L-FONTWEIGHT, errata: Helvetica, Times e Courier (31 dicembre 2026)

Misura: `sonda664.py` (LibreOffice 26.2.7.3), 44 su 44. Test: `fonts/tests/g3_fonttable_struct.rs`. Caso reale: L5-147.

I nomi della tabella metrica tengono il grassetto e il corsivo del proprio sostituto (Liberation Sans, Liberation Serif, Courier New)
qualunque classe dichiari `fontTable.xml`. Il passaggio ad Arial Black con la classe `swiss` vale solo per i nomi che LibreOffice non
conosce.
