# R-03 — Spezzatura delle righe: opportunità, greedy, soglia del trattino, taglio d'emergenza

> **Stato: ratificata** · 10 nov 2026 — derivata black-box con le decisioni D1–D7
> (D5: c = k × corpo con k = 1,85 em al centro del bracket misurato [1,83; 1,87]), su sola
> evidenza del banco (sonde DOCX → LibreOffice 26.2.6.3 → PDF → poppler 25.07.0; nessun
> sorgente LibreOffice letto né tradotto). Serve per: il crate `shaping` (righe) · Test:
> L1 unitari + L2 golden (punti di a capo) · Da qui si cambia solo con ADR.

> **Errata L-HYPHEN-CELL · 11 dic 2026 (G3 lotto 20, ratifica differita)** — il
> trattino dei token numerici (date, versioni, identificatori) è un break
> **strutturale** del riferimento, in due leggi misurate black-box sul banco
> (verbale `TMP\g3\diag-c10\verbale.md` legge 3 + sonde di conferma
> `TMP\g3\hyphcell-impl\probe1..7\`, LO 26.8.3.1 headless, replicata la coerenza
> coi golden 26.2.7.3 dei portatori):
>
> 1. **Legge A (opportunità, emenda §4.1)**: un trattino seguito da cifra ASCII
>    è **opportunità di rottura** quando è preceduto da un *contesto numerico
>    contiguo*: il run massimale di cifre e separatori numerici misurati
>    (`.` `/` `,` `;` `)`) che termina sul trattino e contiene almeno una cifra.
>    UAX#14 LB25 (`HY × NU`) lo incolla; il riferimento no (`a1.1-01…`,
>    `23/-01…`, `1;-01…`, `1,-01…`, `1)-01…` dividono; `aaa-01…`, `ab;-01…`,
>    `a1b-01…`, `23(-01…` e il trattino a inizio token restano incollati: il
>    run di soli separatori non porta il contesto, una lettera lo rompe, `(`
>    non è separatore numerico). L'elemento `w:noBreakHyphen` mantiene la
>    precedenza (L-NOBREAKHYPHEN).
> 2. **Legge B (soglia, emenda §4.3)**: un trattino preceduto dallo stesso
>    contesto numerico **non legge la soglia** `slack ≤ run + c`, quale che sia
>    il carattere che lo segue (cifra o lettera): il portatore L4-126
>    `17/23-XI-1998;` divide a slack 28,3 pt contro `run('XI') + c` = 21,5; le
>    sonde gate1/gate2 dividono a slack 32,2/34,3. Il trattino preceduto da
>    lettera resta soggetto alla §4.3 verbatim (replica P6R: il razor T10
>    `run + 1,85 em` si replica al decimo sul riferimento attuale).
>    **Guardia del bisogno (blast radius L2-058)**: il break strutturale
>    scatta solo se la parola che contiene il trattino sfora il filo dalla
>    riga — un paragrafo il cui unico sforamento è il run di spazi in coda
>    tiene il token intero (l'emergency fill è la resa del riferimento: la
>    cella header `'20-29 '` del golden resta `20-29`).
>
> **Lacune dichiarate**: la lettura «chunk» del run del gate (attraversamento
> del `.` fino alla prossima opportunità, sonda gate3 su forma sintetica
> `a1.1-o-m.iii…`) NON è implementata — avrebbe sovra-diviso gli URL del body
> (replica P6R = T10): la divergenza residua è dichiarata; i separatori non
> misurati (`:` `]` `}`) non continuano il contesto numerico; il valore del
> gate per trattini preceduti da contesto numerico in righe LANDED di body non
> è stato misurato separatamente (le sonde coprono HOME e PREFIX).

> **Errata ratificata · 10 nov 2026**: il §2 e
> il §6 dichiaravano il kerning «assente» dal corpus — falso. Il congelamento delle
> baseline L3 ha
> documentato `w:kern val=28` (soglia 14 pt in half-point) presente a 26 pt sugli stili
> Title/Titolo di 11 ¶ (classe attesa `title-tracking`). La spezzatura non cambia: la
> politica kern-off resta (evidence-based per il corpo, dove la soglia non è mai superata);
> kern sopra soglia e tracking sono post-MVP (report TDD dello shaping).

## 1. Scopo

Definire dove finisce una riga dentro un paragrafo a larghezza data: quali punti del testo
sono **opportunità di rottura**, in che ordine si scelgono (greedy), quando una divisione
dopo trattino che *entrerebbe* viene comunque **rifiutata** (soglia), e che cosa fa il
golden quando nulla entra (taglio d'emergenza). È la regola del «dove si spezza la riga».

## 2. Origine della regola

Cinque catene di sonde black-box (9–10 nov 2026; numeri al §7):

1. **probe2** (scala di larghezze, 1 871 righe): serie U (URL), H (multi-trattino),
   P/D (punti), S (slash), N (NBSP).
2. **probe4** (discriminatori di ipotesi): F1/F2 (parola lunga, pezzo fisso), F4 (pezzo
   corto), F7 (transizione fine dell'URL).
3. **probe5** (driver strutturale): V1/V2/V3 (punto nel pezzo / nel resto / mai),
   V4 ('aa-' a slack alto), V5 (multi-trattino).
4. **probe6** (pinning della costante): 5 famiglie Cambria 11 (run a larghezza e numero di
   caratteri variabili), Georgia 11, Cambria 22.
5. **probe1 + census** (contesto: kerning assente a corpo normale — errata del 10 nov 2026:
   presente a 26 pt sugli stili Title, v. §6 —, legature neutre, corpo del corpus).

## 3. Che cosa dice lo standard

ECMA-376 non definisce l'algoritmo di spezzatura: il layout è lasciato
all'implementazione. Lo standard fornisce solo i token (spazio U+0020, NBSP U+00A0,
trattino U+002D, `w:wordWrap`, `w:autoHyphenation`). La legge qui sotto è quindi
**ricostruzione del golden**, non trascrizione dello standard. L'algoritmo Unicode
(UAX #14) non è la legge del golden: punti e slash non sono opportunità per LO in questi
contesti (serie P/D/S).

## 4. La regola

Sia «filo» il bordo destro dell'area di testo del paragrafo (margini − rientri).

### 4.1 Opportunità di rottura (D1)

- **dopo ogni spazio** U+0020 (lo spazio resta a fine riga e non conta nel filo);
- **dopo ogni trattino** U+002D interno a una parola (il trattino resta a fine riga).

NON sono opportunità: NBSP U+00A0, punto `.`, slash `/`, e nessun punto interno a parola
diverso dal trattino. Il taglio interno alle parole esiste solo come emergenza (§4.4).

### 4.2 Greedy sull'opportunità idonea più a destra (D2)

La riga si chiude sull'**opportunità idonea più a destra** il cui pezzo entra nel filo.
Le roture da spazio sono sempre idonee; le divisioni dopo trattino sono idonee solo se
passano la soglia §4.3. Se l'opportunità più a destra non è idonea, si retrocede alla
successiva verso sinistra (anche una rottura da spazio: la parola intera scende).

### 4.3 Idoneità della divisione dopo trattino (D3)

> **Errata L-HYPHENFREE · 26 dic 2026** (`sonda252.py`, `sonda253.py`, `sonda254.py`, LibreOffice
> 26.2.7.3): **la soglia non esiste**. Una divisione dopo trattino il cui pezzo entra nel filo è
> sempre idonea, qualunque sia lo spazio che resta e il segno che segue (15 segni, parola a inizio
> riga e a metà riga, 34 larghezze). La soglia qui sotto era stata misurata solo su indirizzi web:
> era l'effetto della **barra**. La legge della barra è questa:
>
> - la prima parola del paragrafo (anche dopo spazi iniziali) divide liberamente dopo `/`, `!`, `?`;
> - ogni altra parola divide solo se il pezzo, contato **dall'inizio della parola**, ha almeno 66
>   caratteri; vale nella riga in cui la parola sfora e in tutte quelle che raggiunge;
> - se il segno entra nella riga ma il conteggio lo rifiuta, scende la parola **intera**: i suoi
>   trattini a sinistra non sono una via d'uscita. Se la parola è già a inizio riga, si taglia
>   all'ultimo carattere che entra.
>
> Effetto sul corpus: L1-006 da B ad A con il 100% delle righe uguali; L5-227 SSIM +0,004.
> `K_HYPHEN_DIVISION` resta nel contratto I-05 ma non è più letta.

Una divisione dopo trattino, il cui pezzo entra nel filo, è **idonea** sse:

```
slack ≤ run + c
slack = filo − fine del pezzo sulla riga corrente            [pt]
run   = larghezza del primo run di lettere del resto         [pt]
        (sequenza massimale di lettere che segue il trattino,
         fino al primo non-lettera o fine parola)
c     = k × corpo,  k ∈ [1,83; 1,87] em  (misurato ≈ 1,85)   [pt]
```

Il confronto usa la **struttura del resto**, non del pezzo: un punto nel pezzo è
irrilevante (V1), un punto nello spazio dopo il primo run di lettere abbassa la soglia
(V2). Formulazione equivalente: si divide sse `pezzo + run + c ≥ filo`.

### 4.4 Taglio d'emergenza (D4)

Se **nessuna** opportunità idonea entra e la parola sfonda il filo: la riga si taglia
all'**ultimo carattere che entra**. Il taglio può lasciare anche un solo carattere sulla
riga dopo (nessuna larghezza minima); sulla riga di resto non si ri-taglia se esiste
un'opportunità utilizzabile (la parola successiva che entra, una divisione idonea).

### 4.5 La costante c (D5)

- Cambria 11: **c ∈ [20,1; 20,6) pt** (intersezione di 5 famiglie di run + URL; ≈ 20,3 pt);
- c è **costante al variare di larghezza e numero di caratteri del run** (q×6/10/14,
  i×10/20: stessa c; D vs B = stessi caratteri, soglia diversa → non è una legge a
  caratteri);
- c **scala col corpo**: Cambria 22 → c ∈ [34,3; 42,3) pt, coerente con 2 × 20,3 (una c
  assoluta sarebbe smentita già a W244);
- Georgia 11: c ∈ [19,4; 25,4) pt — coerente, ma non separata da un k familiare diverso.

Proprietario di c per parole con run **misti per corpo**: assunto il corpo del run che
contiene il primo carattere dopo il trattino (non misurato, lacuna §5.4).

### 4.6 NBSP (D6)

U+00A0 non è opportunità e avanza come uno spazio: la coppia di parole resta unita; in
overflow vale il taglio d'emergenza a metà parola (serie N).

## 5. Casi limite dichiarati

1. **Valore esatto di k**: bracket [1,83; 1,87] em (passo di scansione 2 pt = ±1 pt su c).
   Ratificato il valore centrale: 1,85 em. Se il banco L2 mostra divergenze su casi di
   transizione, sonda di raffittamento a passo 1 pt.
2. **Georgia**: bracket compatibile con k ≈ 1,85 ma largo (passo 6 pt): dipendenza dalla
   famiglia non esclusa né provata.
3. **«Lettera» per il run**: sonde fatte con [a-z]; proposta: lettere e cifre ASCII;
   estensione Unicode ( Lettere accentate, CJK) da verificare solo se il corpus la esercita.
4. **Corpo misto sulla parola tagliata**: proprietario di c non misurato (§4.5).
5. **Parole multi-trattino**: «run di lettere fino al primo non-lettera» e «run esteso
   fino a fine resto» sono **osservazionalmente equivalenti** quando c > avanco del
   trattino (se il pezzo fino al trattino successivo sfora, la slack del pezzo precedente
   è < run₁ + trattino < run₁ + c → sempre idonea). Caso residuo non esercitato: pezzo₂
   entra ma non idoneo, e pezzo₁ con slack sopra soglia — richiede larghezze artificiali.
6. **Trattino doppio** (`aa--bb`, run vuoto) e trattino di fine parola: non testati.
7. **Sillabazione automatica** (`w:autoHyphenation`): fuori dal perimetro MVP.
8. **Testo da destra a sinistra, CJK, `w:wordWrap=false`**: fuori scope.

## 6. Che cosa questa regola NON copre

- **Giustificazione** (`w:jc = both`): allarga gli spazi dopo la spezzatura — regola
  separata, post-MVP.
- Tabulazioni, `w:br` (ritorno esplicito), cornici di testo.
- Shaping dei glifi (legature, kerning) e avanza dei caratteri: contratto I-05; le sonde
  dicono legature metricamente neutre (±0,02 pt) e kerning assente a corpo normale — errata
  del 10 nov 2026: `w:kern val=28` presente a 26 pt sugli stili Title (classe L3
  `title-tracking`); kern sopra soglia e tracking post-MVP.
- Larghezza del filo: arriva da margini e rientri (I-05 / impaginazione).

## 7. Evidenza raccolta (9–10 nov 2026, banco locale)

Misure di riferimento (Cambria 11): pezzo `www.sito-` 48,8 pt · coda
`.it/negozio/categoria` 99,9 pt · URL intero 188,4 pt · resto 139,6 pt · run `esempio`
39,7 pt (= 139,6 − 99,9; **correzione**: il 34,7–34,9 dei primi appunti era un errore
di misura — con 39,7 l'URL dà c ∈ [19,4; 21,4), coerente con probe6) · `q`×10 = 60,1 ·
`i`×10 = 30,6 · `i`×20 = 61,1 · Georgia: pezzo 49,1, `q`×10 = 61,5 · Cambria 22: pezzo
97,5, `q`×10 = 120,2.

| Sonda | Esito chiave |
|---|---|
| probe2 U (URL) | divisione rifiutata oltre soglia; il rifiuto è taglio d'emergenza al filo |
| probe2 H / F4 | greedy puro: opportunità più a destra che entra, sempre usata |
| probe2 S, N, P/D | `/` mai opportunità; NBSP mai opportunità (taglia a metà parola); punti mai |
| probe4 F1, F2 | parola 328 pt: rifiuti a slack 64,6/76,8 → soglia parola/3 morta; pezzo 48,8 fisso |
| probe4 F4 | 'aa-' (pezzo 14,3) usata a slack 125,6 → soglia 1,25×pezzo morta |
| probe4 F7 | transizione URL: usata a slack 59,1 (W108), rifiutata a 61,1 (W110) |
| probe5 V1/V3 | resto di sole lettere (run 126,5): usata fino a slack 101,1/103,4 |
| probe5 V2 | punti/slash nel resto: rifiutata ≥ 63,4, usata ≤ 58,4 → il driver è il primo run |
| probe5 V4 | 'aa-' usata a slack 155,6 e 175,6 (run 180,3 → T ≈ 200) |
| probe5 V5 | multi-trattino: rightmost greedy confermato (W150 → secondo trattino) |
| probe6 A–E | Cambria 11: T = run + c con c ∈ [20,1; 20,6) pt; legge a caratteri morta (D vs B); c costante in larghezza (E vs B) |
| probe6 G, Z | Georgia c ∈ [19,4; 25,4); Cambria 22 c ∈ [34,3; 42,3) → c ∝ corpo |

Transizioni probe6 (usata → rifiutata, slack = W − pezzo): A(q6) 55,2→57,2 · B(q10)
79,2→81,2 · C(q14) 103,2→105,2 · D(i10) 49,2→51,2 · E(i20) 81,2→83,2 · G(Georgia)
80,9→86,9 · Z(22pt) 154,5→162,5.

## 8. Esempio minimo

Parola `www.sito-esempio.it/negozio/categoria` (188,4 pt), Cambria 11, riga fresca:

- **W = 108**: pezzo 48,8 → slack 59,2; soglia = 39,7 + 20,3 = 60,0 ≥ 59,2 → **divisione
  usata**, riga = `www.sito-`.
- **W = 110**: slack 61,2 > 60,0 → **non idonea**; nessuna opportunità a sinistra →
  taglio d'emergenza: `www.sito-esempio.it/n` al filo.

## 9. Decisioni ratificate (10 nov 2026)

| # | Decisione | Alternativa scartata |
|---|---|---|
| D1 | opportunità: spazio e dopo-trattino; mai NBSP, punto, slash | UAX #14 (punti/slash non sono opportunità per il golden) |
| D2 | greedy sull'idonea più a destra che entra; retrocedere a sinistra se non idonea | Knuth; primo-fit; ottimo globale |
| D3 | idoneità trattino: slack ≤ run + c (struttura del resto) | slack assoluta; frazione di parola/pezzo (probe4); resto intero; soglia a caratteri (probe6) |
| D4 | emergenza: ultimo carattere che entra, anche 1 carattere sotto; niente ri-taglio se c'è opportunità | larghezza minima del pezzo; ri-taglio sempre |
| D5 | c = k × corpo, k = 1,85 em (bracket [1,83; 1,87]) | c assoluta in pt (smentita a 22 pt); c a caratteri |
| D6 | NBSP non opportunità, avanza come spazio | NBSP opportunità |
| D7 | «lettera» = lettere e cifre ASCII (estensione Unicode solo su evidenza del corpus) | classi UAX #14 complete |

## L-USPACE — a capo dopo gli spazi Unicode

Misurato il 25 dic 2026 (sonda `sonda74.py`, 17 caratteri; caso reale L2-039).

- La riga può spezzarsi **dopo** U+1680, U+2000–U+2006, U+2008–U+200B, U+205F e U+3000, qualunque sia il testo che segue.
- Lo spazio occupa la sua larghezza: se non entra, tutta la parola scende. Solo lo spazio comune sporge dal margine.
- U+2007 e U+202F non spezzano mai.

Eccezioni non riprodotte: U+2006 e U+3000 sporgono dal margine come lo spazio comune.

## L-WIDEFIT — il testo di lettere larghe può sforare di un soffio

Misurato il 25 dic 2026 (sonde 100–104; casi reali `L4-132`, `L4-152`).

Quando si chiede se **tutto il testo che resta** del paragrafo sta sulla riga, il confronto dipende dalla larghezza media
delle sue lettere, spazi compresi:

- media sopra **0,577 em**: il testo resta intero se sfora di **meno di 1 twip**;
- media sotto: deve starci esattamente.

La soglia è la stessa per Times New Roman e Arial, a 6, 8, 10, 12, 16 e 24 pt (tra 0,5763 e 0,5790 em). Nessuna eccezione su
330 parole sole e 330 gruppi di due o tre parole; la larghezza della prima o dell'ultima parola non conta. Vale quindi
per titoli e sigle in maiuscolo, quasi mai per la prosa.

Resta aperto: come si divide la media quando il testo che resta ha formati diversi; qui si usa la media dell'insieme.

## L-SLANTFIT — la riga che finisce in corsivo lascia un margine

Misurato il 25 dic 2026 (sonde 155–159; casi reali `L4-168`, `L4-132`).

Con `compatibilityMode` dichiarato e **≥ 15**, la riga il cui ultimo carattere visibile è corsivo deve lasciare liberi
**⌊altezza naturale di riga del font / 12⌋ twip**. Se il margine non c'è, l'ultima parola va a capo.

- Conta solo l'ultimo carattere visibile, non il resto della riga né quale lettera sia.
- Vale anche per l'ultima riga del paragrafo.
- Non vale in modalità 14 o quando la modalità non è dichiarata.
- Coincide su 8 font e 16 corpi.

Non riprodotti: lettere spaziate (20 tw), apici (5 tw), 5 casi di formati misti (1 tw). Non misurati: divisione dopo
trattino, taglio d'emergenza, corsivo sintetico; il margine lì non si applica o segue la regola generale.

**Nel giustificato** (`sonda267.py`, `sonda269.py`): se il testo sfora, gli spazi si stringono anche per il margine; se il
testo ci sta e manca solo il margine, LibreOffice **non stringe** e l'ultima parola va a capo. L'ultima riga del paragrafo
stringe in entrambi i casi. Caso reale: L4-137.

## L-HYPHENSQUEEZE — trattino nelle righe giustificate (26 dicembre 2026)

In modalità 15 o superiore una riga giustificata può stringere gli spazi anche per chiudersi **dopo un trattino**, con
lo stesso limite della chiusura su spazio: un quarto della larghezza degli spazi e il confronto con lo stiro della
riga alternativa (L-SPACEWEIGH). Una divisione al trattino che entra ed è idonea (§4.3) è a sua volta l'alternativa della parola intera.
Righe a sinistra e modalità 14: nessuna compressione.

Evidenza: `sonda172.py`, 9 serie su 9. Documenti: L6-237, L4-142, L5-209. Test: `shaping/tests/mode15_compression.rs`.
**Lacuna:** i trattini delle date e dei codici non sono misurati e restano alla larghezza naturale.

## L-PORTIONFIT — i tratti di formato uguale si misurano in twip interi (26 dicembre 2026)

LibreOffice misura ogni **tratto** di testo in twip interi, troncando la frazione. Nella riga i tratti prima dell'ultimo
perdono la frazione, l'ultimo resta esatto: una riga divisa in molti tratti può quindi sforare di qualche twip senza
andare a capo. Con un solo tratto non c'è tolleranza.

- Aprono un tratto: ogni differenza dichiarata in `w:rPr` (lingua, colore, sottolineatura, `w:spacing="0"`, `w:bCs`,
  stile di carattere), i segnalibri, i campi, i collegamenti.
- Non lo aprono: gli identificativi `rsid`, `w:proofErr`, `w:noProof`, i run uguali, i run senza testo.
- Un tratto con crenatura (`w:kern`) conserva la larghezza esatta.

Evidenza: `sonda174.py`, `sonda175.py` (23 casi su 23), `sonda176.py`. Test: `shaping/tests/portion_fit.rs`,
`docx-model/tests/run_portions.rs`. **Lacuna:** le righe con lettere spaziate (`w:spacing` diverso da zero) seguono un'altra
legge, non trovata (3 serie su 3 non riprodotte): lì non si applica alcuna tolleranza.

## L-RUNMERGE — i run di formato uguale sono un testo solo (26 dicembre 2026)

Run consecutivi con le stesse proprietà si compongono insieme: crenatura e legature agiscono anche attraverso il loro
confine (riferimento di `L6-233` pag. 11: `preliminary` + `, material`, −0,93 pt sulla coppia «y,»). Li separa ciò che apre un tratto secondo
L-PORTIONFIT, più ogni elemento che non è testo semplice (tabulazioni, note, immagini, simboli, caselle).

Evidenza: 266 documenti del corpus su 322 cambiano, nessuno scende di classe. Test: `engine/tests/run_merge.rs`, `engine/tests/notes.rs`.

## L-CJKBREAK — a capo nel testo cinese e giapponese (26 dicembre 2026)

Il testo cinese e giapponese **va a capo tra un carattere e l'altro**, anche accanto a una parola latina, che resta intera. Il
coreano va a capo ai suoi spazi. Misure su LibreOffice 26.2.7.3, `sonda188.py` e `sonda189.py`; supera il «fuori scope» di
questa regola per il CJK.

- **Segni che sporgono:** se il resto della riga ci sta, un solo segno finale può uscire dal margine: `。 、 ， ．` sempre,
  `！ ？ ： ；` in cinese e non in giapponese.
- **Segni che non aprono una riga** (`）」』】〕》〉々` e i precedenti quando non sporgono): scendono insieme al carattere prima.
- **Segni che possono aprirla:** `…`, e in cinese anche `％` e `%`.
- **Virgolette `“ ” ‘ ’`:** la riga si può dividere dal lato esterno, mai da quello interno.
- `w:kinsoku="0"`, `w:overflowPunct="0"` e `w:autoSpaceDE/DN="0"` **non cambiano nulla** in LibreOffice.

Verifica: 12 larghezze per lingua, giapponese 42 righe su 42, coreano 42 su 42. Test: `shaping/tests/cjk_break.rs`.

**Completamento (31 dicembre 2026, LibreOffice 26.2.7.3, `sonda686.py` e `sonda687.py`, da 24 a 64 casi su 76):**

- **L-LATINHANG:** un segno sporge solo se l'ultima lettera o cifra prima di lui è orientale. Dopo `13`, `NIV` o `30）` il segno deve
  starci; se no scende con tutta la parola.
- In cinese `︰` e `·` non aprono una riga.
- Fra i due tratti di `──` e `——` si può andare a capo, dopo un carattere orientale.
- Fra una parola latina, o un numero, e una `（` si può andare a capo.

Documento: L5-53, da 687 a 776 righe uguali su 809. Test: `shaping/tests/cjk_break.rs`.

**Lacune:** la lingua si riconosce dalla presenza di kana nel paragrafo, non da `w:lang` (senza lingua dichiarata LibreOffice segue le regole giapponesi: `！ ？ ： ；` non sporgono, `︰` e `·` aprono una riga); nel testo giustificato LibreOffice
allarga lo spazio tra tutti i caratteri; restano diversi i casi di `・ ー っ ッ 〜` in un testo cinese.

**Completamento (1 gennaio 2027, LibreOffice 26.2.7.3, `sonda703.py` 754 casi su 754, `sonda704.py` 666 su 676):**

- **L-LATINCOLON:** `︰` e `·` aprono una riga dietro un segno (`）`, `」`, `、`, `。`) che segue una parola latina o un numero: `11）︰`.
- **L-SIGNBRACKET:** prima di `（` e `「` si va a capo anche dopo `~ * % # $ & + = @ \ ^ _ < >`, come già dopo `. , : ; } ) ]`; mai dopo `{`.

Lacune: dopo `/` LibreOffice non va a capo davanti a `（`; `…` non apre una riga dietro il segno di una parola latina.

## L-JUSTLATIN — la compressione conta lo spazio latino (26 dicembre 2026)

In una riga giustificata (modalità 15) LibreOffice 26.2.7.3 accetta un'eccedenza di un quarto degli spazi. La larghezza che
conta è quella dello spazio nel **font latino** del testo, anche quando gli spazi sono disegnati nel font orientale
(`w:hint="eastAsia"`): 0,75 pt per spazio a corpo 12 in Times New Roman, con SimSun (6 pt), MS UI Gothic (3,6 pt) e Arial
Unicode MS (3,3 pt) (`sonda214.py`, 180 larghezze per font). La portano `ShapeRun::compression_space_pt` (I-05) e il motore.

Lacuna: sulle soglie resta mezzo punto di scarto con font il cui spazio non è un numero intero di twip.

Test: `shaping/tests/mode15_compression.rs`, `engine/tests/script_slot.rs`.

## L-INNERSPACE — lo spazio isolato fra le parole si disegna (26 dicembre 2026)

Corregge L-ZEROINK, dedotta da spazi a fine riga ed estesa per errore a tutti. Un run di soli spazi seguito da altro testo
sulla stessa riga scrive il suo spazio nel PDF, nel font che risolve, con la sua sottolineatura e la sua evidenziazione
(`sonda219.py`, 600 casi su 600: cinque scritture prima e dopo, font uguali e diversi, uno e due spazi). Senza, il testo
estratto dal PDF attaccava le parole e la sottolineatura si interrompeva.

A fine riga resta L-ZEROINK: niente spazio, e il suo font non entra nelle risorse.

**Lacune** (`sonda220.py`, senza effetto visibile): a fine riga LibreOffice scrive uno spazio solo nel font del testo prima
(nel proprio sulle righe giustificate), e scrive quelli di un paragrafo di soli spazi e quelli prima di una tabulazione.

Test: `engine/tests/zero_ink.rs`.

## L-SPACEBREAK, L-DASHBEFORE, L-HYPHENWORD — a capo prima di un segno (26 dicembre 2026)

**Spazio prima di un segno di chiusura** (`/ ! ? ; : . , ) ] }`) o dopo una parentesi aperta. UAX#14 (LB13, LB14) vieta l'a
capo; LibreOffice lo accetta **solo se quello spazio sporge dalla riga**. Se lo spazio ci sta e il segno no, il segno resta
unito e si sposta anche la parola prima (`sonda226.py` 438 casi su 438, `sonda229.py` 1220 su 1220, uno o più spazi, a
sinistra e giustificato).

**Riga stretta**: in una riga giustificata che sfora, lo spazio prima del segno «ci sta» quando ci sta stringendo gli spazi: la
parola prima si sposta con il segno (`sonda267.py`, `sonda268.py`). **Lacuna:** quanto si stringe la riga che chiude *dopo* il
segno (`SA002, ...).`): LibreOffice si ferma prima di noi, da 20 a 180 twip in 5 gruppi su 5 (`sonda269.py`).

**Segno decimale**: prima di `.`, `,`, `:` o `;` seguito da una cifra l'a capo è libero (`p =` | `.021`); prima di `...` no
(`sonda230.py`, 1449 su 1464).

**Lineetta `–`**: se non ci sta, la riga può chiudersi prima di lei (`2010` | `–2020`), come per U+2010.

**Trattino a inizio parola**: resta con la parola (`-due`), non si va a capo dopo.

**Lacune:** `/` e `!` seguiti da cifra (15 casi della `sonda230.py`); indirizzi web in righe strette (`sonda228.py`, 3 casi).

Casi reali: L4-128 (B → A), L4-149 (C → B), L4-123, L4-134, L4-139, L5-191. Test: `shaping/tests/space_break.rs`.

## L-TABSQUEEZE — la compressione nei paragrafi con tabulazione (26 dicembre 2026)

In modalità 15 o superiore, in un paragrafo giustificato con una tabulazione a sinistra (elenchi scritti a mano, bibliografie):

- la riga **che contiene la tabulazione** tiene gli spazi naturali;
- le righe **successive** stringono gli spazi come in ogni altro paragrafo giustificato, ultima riga compresa.

Prima la compressione era spenta per tutto il paragrafo, senza una misura. Evidenza: `sonda244.py`, 67 larghezze su 70 (prima 47); le
altre 3 sono allo stesso confine che resta aperto anche senza tabulazione. Documento: L6-236.
Test: `engine/tests/last_line_compression.rs`.

**Lacuna:** in una riga che contiene il richiamo di una nota LibreOffice stringe gli spazi anche per andare a capo prima di una
lineetta lunga (4 larghezze su 35); noi no.

## L-SPACEWEIGH — quanto si stringono gli spazi per tenere una parola (26 dicembre 2026, LibreOffice 26.2.7.3)

In modalità 15 o superiore una riga giustificata, seguita da altro testo, può stringere i suoi spazi per tenere l'ultima
parola. Valgono due limiti:

1. **un quarto** della larghezza naturale dei suoi spazi, come a fine paragrafo;
2. il **confronto con la riga più corta**, quella senza l'ultima parola:
   `naturale / stretto − 1 ≤ 0,592 × (allargato / naturale − 1)`,
   dove «stretto» è lo spazio della riga con la parola e «allargato» quello della riga senza.

Il secondo limite vale solo se l'ultima parola sta nello **stesso tratto** (L-PORTIONFIT) della parola che la precede. Se tra la fine
della parola precedente e la fine dell'ultima si apre un tratto nuovo (colore, font, segnalibro, spazio a sé), resta solo il quarto.

Se la riga più corta ha **una sola parola** non ha spazi da allargare, e gli spazi della riga più lunga non si stringono affatto
(`sonda322.py`, nel corpo e in cella).

Errata della soglia precedente, «metà dello stiro»: era il valore della stessa legge sulle parole lunghe; con parole corte
LibreOffice arriva a 0,60.

Evidenza: `sonda309.py` e `sonda310.py` (Times New Roman, Arial e Calibri, corpi da 10,5 a 24: costante fra 0,591 e 0,593),
`sonda308.py` (2855 casi su 2880), `sonda311.py` (2116 su 2160), `sonda312.py` (1740 su 1800), `sonda172.py`. Gli scarti delle prime due
sono righe che sforano di meno di un twip. Documenti: L6-235 da C a B, L4-139 da B ad A, L3-061.
Test: `shaping/tests/mode15_compression.rs`.
**Lacuna:** se il tratto si apre **dentro** l'ultima parola LibreOffice si ferma un poco prima del quarto (`sonda312.py`, casi H).
**Lacuna:** se l'ultima parola è di una lettera e sfora già anche la riga senza di lei, LibreOffice a volte tiene tutte e due le parole; noi
mandiamo a capo l'ultima. La soglia non segue nessuna delle formule provate (`sonda469.py`, 4168 larghezze su 4200). Documento: L2-059.

## L-SQUEEZEALL — la compressione vale anche fuori dal corpo (27 dicembre 2026, LibreOffice 26.2.7.3)

Dalla modalità di compatibilità 15 le righe giustificate di note a piè di pagina, intestazioni, piè di pagina e caselle di
testo stringono gli spazi per tenere una parola con le stesse soglie del corpo (L-SPACEWEIGH). Prima lo facevamo solo nel corpo.

Evidenza: `sonda331.py` (corpo e intestazione 60 su 60; nelle note coincidono tutte le righe), `sonda332.py` (caselle, 60 su 60).
Test: `squeeze_everywhere.rs`. Documenti: L4-108, L5-170.

## L-SCRIPTGAP — lo spazio automatico accanto agli ideogrammi (27 dicembre 2026, LibreOffice 26.2.7.3)

Fra un ideogramma o un kana (compresi 々, 〇 e ー) e una lettera o una cifra di un'altra scrittura, nei due sensi, si apre uno
spazio pari a **un quinto del corpo del carattere che sta a sinistra** del confine.

- Non si apre accanto a coreano, punteggiatura, segni, simboli, caratteri a larghezza piena, spazi.
- Non si apre nemmeno accanto ai numeri che sono segni: cerchiati e fra parentesi (①, ⑴, ⒈, Ⓐ, ❶), romani in un solo carattere
  (Ⅲ, ⅷ), in apice o pedice (², ₂), frazioni come ⅓. Si apre invece accanto a ½, ¼, ª, º, µ e ⁿ (31 dicembre 2026, `sonda670.py`,
  109 su 114; restano ebraico, arabo e ㇰ). Documento: L5-146.
- `w:autoSpaceDE` e `w:autoSpaceDN` a zero non lo tolgono. `w:w` non lo scala. Con l'apice vale il corpo ridotto.
- Si somma a `w:spacing` e vale anche fra due run diversi.
- **A fine riga non conta**, né per l'a capo né per l'allineamento.

Evidenza: `sonda359.py`, `sonda360.py` (54 su 54). Test: `shaping/tests/cjk_break.rs`. Documento: L5-175.

## L-EASTJUSTIFY — la giustificazione del testo orientale (27 dicembre 2026, LibreOffice 26.2.7.3)

In una riga giustificata che si allarga ricevono la stessa aggiunta, in twip interi:

1. ogni spazio, come nel testo latino;
2. ogni carattere orientale (ideogrammi, kana, segni a larghezza piena, coreano compreso);
3. ogni carattere che sta subito prima di uno orientale, anche con uno spazio in mezzo.

L'ultimo carattere della riga non riceve nulla. Ogni tratto di uno stesso run riceve la parte intera di
`posti del tratto × spazio della riga / posti della riga`; ciò che avanza dopo l'aggiunta uguale per tutti sta **alla fine del tratto**.
Le righe senza testo orientale seguono la legge di prima.

Evidenza: `sonda358.py` (27 su 27), `sonda361.py`, `sonda362.py`, `sonda363.py`. Scarto massimo 0,05 pt.
Test: `engine/tests/lo_law.rs`. Documento: L5-175 (parole da 98,83 a 100).
**Lacuna:** la compressione (riga che si stringe) con testo orientale non è misurata: resta quella dei soli spazi.

## L-TRACKEND: la spaziatura negativa dei caratteri

27 dicembre 2026, LibreOffice 26.2.7.3. `w:spacing` negativo su un testo:

- stringe **ogni** carattere, spazi compresi, tranne **l'ultimo** di ogni tratto con le stesse proprietà, qualunque carattere sia;
- lo spazio indivisibile fa tratto a sé: né lui né il carattere che lo precede si stringono;
- due `w:r` consecutivi con proprietà uguali sono un tratto solo (lo stesso confine di L-PORTIONFIT);
- non può togliere più di **un sesto del corpo**, troncato al twip (36 twip a 11 punti), con qualsiasi font.

Una spaziatura positiva si applica a tutti i caratteri, come prima; a fine riga vale L-SPACINGEND.

**Errata.** Prima valeva «la spaziatura negativa non tocca mai uno spazio» (T28t). Quella misura usava `w:r` fatti di un solo
spazio, cioè tratti dove lo spazio è l'ultimo carattere: la regola nuova la spiega senza eccezioni. In un testo normale invece
ogni spazio restava troppo largo e la riga si allungava.

Evidenza: `sonda429.py` da 9 a 82 su 82, `sonda430.py` da 7 a 42 su 42, `sonda431.py` (il tetto) da 0 a 93 su 96: i tre casi
rimasti, Courier New 14, distano 0,09 punti. Test: `space_floor.rs` in `shaping` e in `engine`. Casi reali: L3-062, L3-063,
L4-075, L5-170, L5-187, L5-198.

**Lacuna:** l'ultimo carattere prima di un a capo automatico non è trattato come fine del tratto.

## L-SIGNBRACKET: a capo fra un simbolo e una parentesi aperta

27 dicembre 2026, LibreOffice 26.2.7.3. Dopo `£ $ € ¥ ¢ % ‰ ° + ±` la riga può finire prima di `(`, `[` o `{`, comunque sia
attaccato il simbolo (`£[`, `50%(n`, `ab£(`), **salvo** che dentro la parentesi ci sia subito un numero (`£(12`, `£[.5`). Le
virgolette aperte (`«`, `“`) restano unite.

Evidenza: `sonda432.py` da 156 a 177 su 225, `sonda433.py` da 44 a 98 su 120. Test: `sign_bracket.rs`. Caso reale: L3-062 («£[ ]»).

**Lacune:** dopo la barra (`q /[`) il contrario; fra due
simboli seguiti da un numero (`£€[12`) divide i due simboli. Con uno spazio subito dentro la parentesi e una parola lunga
attaccata alla chiusura (`£[ ]mmmm`) LibreOffice divide e noi portiamo giù anche il simbolo; `£[ ].` è corretto.

## L-NBSPGLUE, completamento (28 dicembre 2026, LibreOffice 26.2.7.3)

Un testo che finisce con spazi non separabili seguiti da spazi normali chiude con una riga in più, di soli spazi:

- anche quando non c'è nessuna parola: «NBSP spazio» fa due righe, «NBSP spazio NBSP spazio» tre; uno spazio all'inizio non ne apre una;
- anche prima di un a capo (`w:br`), non solo a fine paragrafo;
- la riga che chiude il paragrafo è alta quanto il segno di paragrafo, quella prima di un a capo quanto il proprio testo.

Nei paragrafi giustificati la riga in più non c'è, come già scritto. Una casella di spunta conta come testo, non come spazio (`sonda510.py`,
documento L4-103).

**Errata:** con `compatibilityMode` minore di 15 la riga in più manca **solo nelle celle** di tabella; nel corpo la legge vale come nella
modalità 15 (`sonda517.py`, `sonda518.py`). Prima il divieto, misurato in una cella di L4-121, valeva per tutto il documento.
Evidenza: `sonda506.py`, `sonda507.py` (88 casi su 90), `sonda508.py`. Documento: L3-35. Test: `shaping/tests/nbsp_glue.rs`,
`engine/tests/nbsp_glue_gates.rs`.
**Lacune:** l'altezza delle righe di sole tabulazioni con spazi, o prima di un a capo; in un paragrafo giustificato «parola spazio
NBSP spazio» prima di un a capo occupa due righe, da noi una; nelle celle in modalità 14 la riga in più prima di un a capo c'è, da noi manca.

## L-CELLTAIL — gli spazi in fondo a un paragrafo di cella (30 dicembre 2026, LibreOffice 26.2.7.3)

Stato: ratificata (30 dic 2026, delega del committente).

In un documento con `compatibilityMode` presente e minore di 15, nelle **celle di tabella** (anche in testata e piè di pagina) gli spazi,
gli spazi non separabili e le tabulazioni che chiudono un paragrafo **non ci sono**: niente larghezza nell'allineamento, niente riga in
più, niente altezza del loro corpo, niente sottolineatura né sfondo.

- Se il paragrafo è fatto **solo** di questi caratteri resta il primo: la riga è alta quanto lui, senza decorazioni.
- Dopo un a capo (`w:br`) non resta nulla: la riga è alta quanto il segno di paragrafo.
- Un controllo di contenuto (`w:sdt`) ferma il taglio; un collegamento, un segnalibro e un cambio di formato no.
- Lo spazio stretto U+202F e gli spazi tipografici non contano come spazi.

Nel corpo, con la modalità 15 e senza `compatibilityMode` la legge non vale: gli spazi non separabili pesano come lettere.

**Errata** di L-NBSPGLUE: nelle celle in modalità 14 la coda non resta sulla riga, sparisce (`nbsp_glue_gates.rs`, da 22 a 20 glifi).

Evidenza: `sonda582.py`, `sonda584.py`, `sonda585.py`. Codice: `engine/src/cell_tail.rs`. Test: `engine/tests/cell_tail.rs`.
Documento: L4-48 («(per 100,000 women)» andava a capo).
**Lacune:** una cella con una sola tabulazione è alta quanto il corpo della tabulazione, da noi quanto il segno; le celle dentro caselle
di testo e note non sono misurate e restano come prima.

## L-CLOSEBREAK: a capo dentro una parola, dopo un segno di chiusura (30 dicembre 2026, LibreOffice 26.2.7.3)

La riga può finire dentro una parola, a qualunque larghezza, allineata a sinistra o giustificata, fra questi segni:

| Prima dell'a capo | Dopo l'a capo |
|---|---|
| `. , ; : ) ] }` | una parentesi aperta `( [ {`, anche seguita da un numero (`population.(4)`) |
| `. , ; : ) ] }` | un segno di misura (`$ £ € ¥ ¢ % ‰ ° + ± \`), se prima dei segni di chiusura **non** c'è una cifra (`a.$` sì, `5.$` no) |
| `\|` e `…` | parentesi, segni di misura, lettere, cifre, `< # § * & = @ ~` |
| `}` | anche lettere, cifre e `< # § * & = @ ~` |
| un segno di misura | un altro segno di misura (`5%$4`) |

`\` si comporta come gli altri segni di misura anche davanti a una parentesi (L-SIGNBRACKET). Dopo `" ” ’ * & = _ ® # @ ~ >` e dopo
una lettera o una cifra non si va a capo.

Evidenza: `sonda587.py` (56 righe di segni, 54 uguali, prima nessuna), `sonda588.py` (larghezze), `sonda590.py` (numeri attorno).
Documento: L4-48. Test: `shaping/tests/closing_break.rs`.

**Lacune:** la coppia con il punto esclamativo (`a.!oooo`) e il trattino seguito da cifra dopo `: ] } % € \`; `%%`
nei paragrafi giustificati quando il pezzo entra solo stringendo gli spazi; altri segni non provati.

## Errata a L-SPACEWEIGH: vale anche a fine paragrafo (30 dicembre 2026, LibreOffice 26.2.7.3)

L'ultima riga di un paragrafo giustificato (modalità 15) segue gli stessi due limiti delle righe interne, non il solo quarto degli spazi:
il confronto con la riga senza l'ultima parola usa lo stesso peso 0,592. Il quarto sembrava bastare perché con poche parole è il limite
più basso; con 14–24 spazi e un'ultima parola corta il confronto scende fino a 8 twip per spazio invece di 12,4.

- Se l'ultima parola apre un tratto nuovo (un colore) resta solo il quarto, come nelle righe interne.
- Se senza l'ultima parola resta **una parola sola** gli spazi non si stringono, nemmeno con un tratto nuovo.

Evidenza: `sonda597.py` (3594 casi su 3600, prima 2384; Calibri, Times New Roman, Arial, Georgia, corpi 9–13, passi di 1 twip) e
`sonda598.py` (4922 su 5040, prima 4687). `sonda603.py` (2145 su 2160): lo stesso in cella e con 39 parole di due lettere, dove il
margine è 100 twip e non 522; due prove del motore davano per buono il quarto e sono state riscritte su queste forme. Documento: L5-144. Test: `shaping/tests/mode15_compression.rs`.
**Lacuna:** ultima parola con trattino e più di 20 spazi: LibreOffice si ferma da 3 a 15 twip prima.

## L-WIDEEND — la fine di un paragrafo con lettere larghe non si stringe (30 dicembre 2026, LibreOffice 26.2.7.3)

Stato: ratificata (30 dic 2026, delega del committente). **Smentisce** la vecchia regola dei puntini (`K_JUSTIFY_ELLIPSIS_CLIFF`: la costante pubblica resta ma nessuno la usa più).

A fine paragrafo giustificato (modalità 15) gli spazi restano naturali, e l'ultima parola va a capo, quando nell'**ultimo tratto** di
formato della riga vale: stanza rimasta per il tratto + un quarto di tutti gli spazi della riga > somma, su ogni carattere del
tratto, di metà dell'altezza di riga naturale del suo carattere.

- Se l'ultimo tratto è **una parola sola**, serve anche che il testo prima sia largo: larghezza della riga > stessa somma sul testo prima.
- Nelle righe interne non vale. Vale anche con gli spazi del font orientale (`sonda632.py`, L-JUSTLATIN).

Evidenza: `sonda616.py` (1197 casi su 1200), `sonda617.py` (3937 su 3960), `sonda618.py` (898 su 900); 36 combinazioni di carattere e
corpo su 36. `sonda598.py` sale a 4981 su 5040. Test: `shaping/tests/mode15_compression.rs`.

## L-LASTSPACE — di quale carattere è lo spazio che si stringe (30 dicembre 2026, LibreOffice 26.2.7.3)

Stato: ratificata (30 dic 2026, delega del committente). Il quarto si conta con lo spazio del carattere che **chiude la riga**, per ogni spazio della riga, anche dentro il paragrafo.
Evidenza: `sonda612.py`, `sonda613.py`, `sonda614.py`. Test: `the_quarter_counts_the_space_of_the_last_portion`.

## L-TAILBLANK — gli spazi in fondo al paragrafo non pesano (30 dicembre 2026, LibreOffice 26.2.7.3)

Stato: ratificata (30 dic 2026, delega del committente). Gli spazi normali dopo l'ultima parola di un paragrafo giustificato non contano né nella larghezza da stringere né nel quarto:
la soglia è la stessa con 0, 1, 2 o 5 spazi, anche in grassetto. Lo spazio unificatore invece conta come una lettera.
Evidenza: `sonda630.py` (18 soglie su 18 entro 4 twip, prima 6). Documento: L4-125. Test: `the_blanks_that_close_a_paragraph_weigh_nothing`.

**Lacuna voluta:** LibreOffice mette nel quarto anche gli spazi del **testo nascosto** che precede nella riga (`sonda631.py`: 15 twip per
spazio). Con una nota nascosta lunga la riga esce dal margine (L4-131 pagina 9). Non è copiato.

## L-TABOVER — completamento di L-TABSQUEEZE (30 dicembre 2026, LibreOffice 26.2.7.3)

Stato: ratificata (30 dic 2026, delega del committente). La riga della tabulazione che unisce **più tratti** di formato tiene l'ultima parola se entra nel quarto degli spazi, ma si disegna con
gli spazi naturali e sfora il margine. Con un tratto solo la parola va a capo. I tratti sono quelli di L-PORTIONFIT, non i run.
Evidenza: `sonda619.py`, `sonda620.py`, `sonda621.py`, `sonda626.py`. Test: `engine/tests/last_line_compression.rs`.
**Lacuna:** il `w:bookmarkEnd` di un segnalibro aperto molti paragrafi prima da noi divide il testo, in LibreOffice a volte no
(`sonda623.py`, `sonda625.py`; L4-125 e L4-131, una riga di pagina 1).

## Errata a L-PORTIONFIT: il run con tabulazione (30 dicembre 2026, LibreOffice 26.2.7.3)

Un run che **finisce** con del testo continua nel run uguale che segue, anche se prima del testo ha una tabulazione, un'immagine o altro;
solo ciò che sta fra i due testi li divide. Evidenza: `sonda626.py`. Test: `docx-model/tests/run_portions.rs`.

## L-SPACINGEND: la spaziatura dopo l'ultima lettera della riga

31 dicembre 2026, LibreOffice 26.2.7.3. Con `w:spacing` positivo la larghezza di una riga **non comprende** lo spazio dopo la sua
ultima lettera visibile (gli spazi finali pendono già):

- per l'a capo, a metà e a fine paragrafo, nel corpo e nelle celle: il testo entra se entrano le lettere (`sonda639.py`, 50 casi
  su 50; erano 20);
- nel testo centrato e a destra: con 3 pt fra le lettere la riga sta 1,5 pt o 3 pt più a destra di prima (`sonda641.py`);
- nel testo giustificato: l'ultima lettera arriva al margine (`sonda640.py`).

Conta solo la spaziatura dell'**ultima** lettera: se l'ultimo tratto non è spaziato la riga non cambia. Con un valore negativo
l'allineamento centrato e a destra restituisce la spaziatura dell'ultima lettera una volta in più (`sonda641.py`). Il testo che
finisce a una **tabulazione** centrata o a destra la conta invece per intero. Non riguarda lo spazio della griglia dei caratteri
(L-GRIDSPACE, R-37), che conta sempre.

Lacune: nel testo giustificato restano da 1 a 3 twip sulla soglia, e quando solo l'ultimo tratto è spaziato e il paragrafo finisce
lì LibreOffice non stringe gli spazi (noi sì).

## L-DISTRIBUTE — testo distribuito (`w:jc="distribute"`, 31 dicembre 2026)

Sonda `sonda667.py` (LibreOffice 26.2.7.3), 24 casi su 30 (tre differiscono di 0,1 pt a riga). Test: `cli/tests/alignment.rs`,
`docx-model/tests/direct_props.rs`. Caso reale: L5-127 (moduli giapponesi).

- Il paragrafo è giustificato, **ultima riga compresa**, con la stessa regola delle altre righe: i caratteri dell'Asia orientale si
  allargano uno per uno, le parole latine solo negli spazi. Una parola latina sola resta ferma.

**Lacune:** gli spazi ideografici in fondo alla riga contano come lettere in LibreOffice, da noi no.
**Scelta:** in L5-127 un testo allineato a destra finisce con spazi ideografici, il posto da compilare. LibreOffice li toglie e porta
la parola sul margine; noi teniamo lo spazio dell'autore.

## L-QUOTESPACE — lo spazio fra una virgoletta e un'apertura

Sonda `sonda680.py` (24 segni prima dello spazio per 19 dopo, 456 coppie, tutte esatte), dal caso L4-43.

Dopo una virgoletta (`" ' ” ’ » “ « ‘`) e uno spazio la riga si può chiudere **liberamente** anche davanti a `( [ { „`: `"nome"` | `(sigla)`. UAX#14 (LB15) lo vieta e la regola L-SPACEBREAK lo ammetteva solo con lo spazio sporgente. Resta il divieto dopo `(` e `„`.
