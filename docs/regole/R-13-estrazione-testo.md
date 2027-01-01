# R-13 — Estrazione del testo dal modello e confronto col golden

> **Stato: ratificata** · 9 nov 2026 — derivata con le decisioni D1–D4, ciascuna con
> evidenza dal banco (§7). Numero assegnato: R-13, primo slot libero dell'inventario
> (dopo R-12).

## 1. Scopo

Definire che cosa significa, per il parser (`docx-model`) e per i gate successivi, «il testo estratto dal modello
coincide con `pdftotext` del riferimento»: come nasce l'estratto dal modello, come si confronta
con l'output di `pdftotext` sui PDF golden, e quale comportamento hanno i casi limite.

## 2. Origine della regola

Non dal sorgente LibreOffice: dall'osservazione dell'**output del banco** (PDF golden →
`pdftotext` 25.07.0) e dal **ground truth del generatore**, così verificata il 9 nov 2026:

1. `pdftotext` spezza le righe al **layout**: dove va a capo dipende da font, margini,
   giustificazione — non dalla struttura del documento. Territorio dello shaping (R-03), non del parser.
2. `pdftotext` **non marca i confini di paragrafo** in modo affidabile: paragrafi adiacenti
   senza spazio verticale escono fusi in un blocco unico; le righe vuote compaiono solo dove
   c'è spazio reale (tipicamente prima degli heading). Un confronto paragrafo-per-paragrafo
   contro `pdftotext` fallirebbe anche per LibreOffice contro se stesso.
3. Il **contenuto** invece passa intatto: parole, ordine, caratteri tipografici (U+2013/U+2014
   verificati identici a codepoint tra XML e `pdftotext`).

## 3. L'estratto dal modello

- L'estratto è la **sequenza dei paragrafi del `w:body` in ordine documentale**; ogni elemento
  porta **(stile, testo)**, dove lo stile è il `w:pStyle` del paragrafo (o la sua assenza).
- **Testo del paragrafo** = concatenazione, nell'ordine documentale, dei contenuti dei run:
  - `w:t` con `xml:space="preserve"` → i caratteri **tal quali** (gli spazi ai bordi dei run sono significativi: «Oggetto: » +
    «Preventivo…»); senza, gli spazi ai bordi non contano (errata del 30 dicembre 2026, L-XMLSPACE in fondo);
  - `w:tab` → **uno spazio**;
  - `w:br` e `w:cr` → **uno spazio**;
  - allowlist I-02 decisione 8 (`w:rsid*`, `w:proofErr`, `w:bookmarkStart/End`, …) →
    saltati e contati, zero contributo di testo;
  - elementi sconosciuti → `Feature::Other`, mai errore.
- L'estratto è **API pubblica documentata** del parser: la usa per il RED, shaping e layout la
  riuseranno per le diagnosi (il comportamento visibile è l'estratto della pipeline).

## 4. Il protocollo di confronto

Due verifiche indipendenti, entrambe obbligatorie:

1. **Flusso di parole.** Lato MantoConvertPdf: i testi dei paragrafi uniti da uno spazio. Lato golden:
   `pdftotext` (senza `-layout`) del PDF di riferimento. Entrambi i lati normalizzati:
   ogni run di **whitespace ASCII** (U+0020, U+0009, U+000A, U+000D, U+000C, U+000B)
   collassato a un solo U+0020; trim degli estremi; **nessuna** normalizzazione Unicode
   (niente NFC/NFD), punteggiatura e caratteri tipografici confrontati as-is. Esito atteso:
   uguaglianza esatta.
2. **Conteggi strutturali** (contro il ground truth del generatore, che conosce la struttura —
   non contro `pdftotext`, che non la vede):
   - numero totale di paragrafi del body = `body_paragraphs` (heading e Title/Subtitle inclusi:
     verificato, conta tutti i `w:p` del body);
   - istogramma degli stili `HeadingN` = `headings` (Title/Subtitle **non** contati come
     heading: sono stili, non livelli).

Le fixture si generano una volta dai riferimenti e si fissano nel repo (il piano di lavoro).

### 4.1 Tolleranze del canale di misura — **emendamento ratificato, 9 nov 2026**

> Trovate dal gate L2 del parser il 9 nov 2026, misurate prima di decidere. Le fixture su disco
> restano intatte e il flusso di MantoConvertPdf resta verificato al carattere nel confronto esatto
> (pre-fallback): un documento che contenesse davvero questi pattern divergerebbe comunque.
>
> **Errata corrige del 9 nov (revisione del parser)**: l'intestazione originale diceva
> «la mitigazione vive solo lato golden» (nella normalizzazione del confronto,
> `tests/golden.rs`). Vero per la tolleranza 1 — lo strip è applicato al solo flusso
> golden —, **falso per la tolleranza 2**: il fallback multiset è simmetrico per
> costruzione, lo split in frasi è applicato a entrambi i lati (come il testo della
> tolleranza stessa già diceva). Corretto prima della ratifica.

1. **Spazio spurio prima della punteggiatura.** LibreOffice lascia ~1,2 pt tra un glifo
   accentato e il punto successivo e pdftotext 25.07 classifica come separatore di parola
   qualsiasi gap sopra ~1 pt: il golden contiene «invalidità .» dove il documento dice
   «invalidità.». Misurato con `pdftotext -bbox` su `refs/synthetic/leg-01.pdf` (gap
   1,21/1,16 pt, contro ~2,4 pt tra parole). **Censimento sulla fetta: 10 occorrenze
   golden, 0 reali nei DOCX** — tutte la clausola «a pena di invalidità.» dei 4 documenti
   legal (synthetic + laundered leg-01/02). Mitigazione: `strip_spaces_before_punctuation`
   sul solo flusso golden, prima della punteggiatura `.,;:!?`.
2. **Riordino di frasi intere.** Run di taglie diverse sulla stessa riga visiva producono
   box con altezze diverse e l'euristica di riga di pdftotext emette il run più piccolo
   come riga separata, dopo le successive: il golden di `features/f-02` legge «…
   centralina. Corpo 16 pt. L'installazione … abilitazione. Corpo 9 pt. Georgia.» dove il
   documento (e l'estratto) dicono «… centralina. Corpo 9 pt. Corpo 16 pt.
   L'installazione … abilitazione. Georgia.» (misurato su `refs/features/f-02.pdf`:
   «Corpo 9 pt.» a y=215,45 migra dopo la frase a y=213,55). Replicazione del confronto
   su tutti i 26 file: **solo f-02 diverge** per questo motivo, e il riordino sposta
   frasi intatte. Mitigazione: quando il flusso esatto diverge, un fallback esige che i
   due lati abbiano **lo stesso multiset di frasi** (split deterministico su `.!?`,
   applicato a entrambi) — il contenuto parola-per-parola resta verificato per ogni
   documento, si tollera solo l'ordine delle frasi e solo dove il flusso esatto è già
   fallito. Una frase persa, duplicata o alterata fallisce comunque il gate; l'attivazione
   del fallback è visibile nel log (`--nocapture`).

   **Precisazione e irrigidimento (revisione del parser, 9 nov — parte dell'emendamento
   ratificato).** Lo split attuale trimma ogni frase e il trim **assorbe uno
   spazio spurio di MantoConvertPdf prima di `.!?`**: dentro il fallback, la divergenza è garantita solo
   per `,;:`. Irrigidimento: (a) **allowlist esplicita** dei documenti ammessi al fallback
   (oggi: solo `features/f-02`); (b) split **senza trim**. Verificato fattibile il 9 nov su
   tutti i 26 file della fetta: f-02 resta tollerato, gli altri 25 restano al confronto
   esatto, uno spazio spurio sintetico viene catturato. Implementazione RED/GREEN
   dedicata (9 nov).

## 5. Casi limite dichiarati (fuori fetta)

Nessuno di questi è esercitato dai 26 file del gate (§7): sono default dichiarati.

| Caso | Comportamento |
|---|---|
| Spazio unificatore U+00A0 e affini | **As-is**: la normalizzazione tocca solo whitespace ASCII; U+00A0 è un carattere significativo |
| Testo dentro `w:hyperlink` | **Entra** nel flusso (i run renderizzano); mai errore — v. emendamento §5.1 sul conteggio |
| Campi (`w:fldChar`/`w:instrText`) | `Feature::Field` con istruzione conservata, zero testo — v. emendamenti §5.1 e §5.2; i documenti con campi restano fuori dal gate testo (LibreOffice renderizza il risultato, che il parser non valuta) |
| Revisioni (`w:ins`/`w:del`/`w:delText`) | `Feature::Other`, fuori dal gate testo (LibreOffice renderizza lo stato accettato) |
| `w:cr` | Come `w:br`: uno spazio |
| `w:sym` | `Feature::Other` (nessun testo inventato) |
| Soft hyphen / no-break hyphen | As-is |

### 5.1 Emendamento al conteggio delle feature — **ratificato, 9 nov 2026**

> 9 nov 2026, trovato implementando il parser contro il vocabolario I-02 ratificato. Due
> righe della tabella qui sopra sono state corrette in corso; il testo originale resta
> citato qui per tracciabilità.

1. **Campi** (`w:fldChar`/`w:instrText`/`w:fldSimple`): riportati come **`Feature::Field`**
   — variante dedicata del vocabolario I-02 («Dynamic fields (PAGE, TOC, …)») — e non come
   `Feature::Other` (testo originale). L'istruzione è conservata nel modello come
   `RunContent::Field(FieldRef { instruction })` (test: `simple_field_is_reported_…`,
   `complex_field_instruction_…`); il contributo di testo resta zero in ogni caso, anche
   per il risultato in cache tra `separate` e `end`. Motivo: `Feature::Other` perde
   l'informazione di che cosa non è supportato; la variante esiste apposta e il fallback
   del motore potrà decidere per conto suo (es. numeri di pagina).
2. **Hyperlink**: **non** conteggiati come feature (testo originale: «hyperlink contato
   come feature»). Il vocabolario I-02 non ha una variante `Feature::Hyperlink` perché
   l'hyperlink è **supportato struturalmente**: il modello lo porta come
   `RunContent::Hyperlink` con i run e il target risolto (decisione 10); il testo fluisce.
   Il rendering come link cliccabile è post-MVP e semmai sarà una feature di output, non
   di parsing.

### 5.2 Emendamento: il risultato cached dei campi del corpo fluisce

> 15 nov 2026, trovato portando i documenti della campagna «50 uguali» alla
> classe attesa (verbale della diagnosi). Il punto 1 di §5.1 («il contributo di testo
> resta zero in ogni caso, anche per il risultato in cache tra `separate` e `end`») era
> la legge del parser: il golden master, misurato a canale testo sui PDF già su disco, rende il
> risultato cached dei campi del corpo. Il testo vigente per il **corpo** è il seguente;
> §5.1 resta citato per tracciabilità.

1. **Campo complesso nel corpo con `w:fldChar separate`** (legge C1): i run fra
   `separate` ed `end` sono il **risultato cached** e **fluiscono come testo**, con i
   propri run properties (`w:noProof` incluso, allowlist benigna) e `xml:space`. La
   regione dell'istruzione (`begin`→`separate`) non rende mai.
2. **`w:fldSimple` nel corpo** (legge C2): i run figli sono il risultato cached e
   fluiscono come run ordinari; un `w:fldSimple` senza run figli non ha risultato cached.
3. **Motivo onesto**: `Feature::Field` a «body» resta **solo** per i campi complessi
   senza `separate` o con regione cached senza contenuto visibile, e per i
   `w:fldSimple` senza run figli. Anche un'istruzione `w:instrText` fuori da ogni
   campo tiene il motivo.
4. **Annidamento** (zero istanze nel corpus e nella campagna, legge ermetica): un testo
   fluisce se e solo se **ogni** campo aperto ha visto il proprio `separate` — la regione
   di istruzione di un campo esterno nasconde il risultato cached di un campo interno.
5. **Parti invariate** (perimetro header/footer): nei header/footer il campo complesso PAGE/
   NUMPAGES resta `RunContent::Field(FieldRef)` valutato per pagina dal motore. Per ogni
   altra istruzione e per `w:fldSimple` vale L-PARTCACHE (in fondo).
6. **Lacuna semantica dichiarata**: il golden **valuta** i campi dinamici (DATE mostra la
   data di conversione, con nomi di mese del proprio locale), noi rendiamo il cache — il
   determinismo binario (I-07) vieta le date. Misurato: campagna `8 November 2026`
   (cache) vs `12 November 2026` (golden del 12 nov); synthetic `8 novembre 2026`
   (cache) vs `8 November 2026` (golden dell'8 nov). Il TOC è coperto esattamente: il
   golden headless non genera voci e rende il cache «Indice del documento».

## 6. Che cosa questa regola NON copre

- **A capo di layout e spezzatura delle righe** → shaping, regola R-03 (gate con `pdftotext -layout`).
- **Numero di pagine** → layout, regole R-04/R-05/R-12.
- **Aspetto visivo** (pixel) → comparatore SSIM del banco.
- **Metadati** (titolo, autore da `core.xml`) → rendering PDF.

## 7. Evidenza raccolta (9 nov 2026, banco locale)

1. `sci-01` (grado 1, 9 `w:p` = 9 `body_paragraphs`, `headings {1: 2}`): heading spezzato su
   3 righe da `pdftotext`; i 3 paragrafi body dopo «Introduzione» fusi in un blocco unico;
   righe vuote solo prima degli heading.
2. `com-01` (12 `w:p`): `«Oggetto: »` con `xml:space="preserve"` seguito da un secondo run
   — un parser che trima i bordi fonderebbe «Oggetto:Preventivo»; `{n}` è testo letterale
   (zero `fldChar`/`instrText` nell'XML).
3. Trattini U+2014/U+2013: codepoint identici tra XML e `pdftotext` (la resina a video della
   console li mostrava diversi — verificate a codepoint, non a occhio).
4. `com-02`: l'unico `w:br` della fetta cade **tra due parole** (firma); `w:tab` = 0 in tutta
   la fetta.
5. Scansione dei 26 file della fetta: **zero** elementi esotici (`w:hyperlink`, `w:instrText`,
   `w:delText`, `w:sym`, `w:cr`, `w:fldChar`); non-ASCII soltanto è/à, ±, °, en/em dash, «».
6. Fetta text-only = **26 file**: 10 synthetic (gradi 01–02: com/sci/tec/leg/mkt × 01-02) +
   6 features (f-01, f-02, f-04, f-05, f-06, f-07) + 10 canarini laundered (gli stessi id,
   tier `laundered\`: XML di Word vero, rsid su tutti i paragrafi — il banco di prova
   dell'allowlist).

## L-FIELDFORMAT — il formato del numero di pagina (26 dicembre 2026)

Il valore di `PAGE` e `NUMPAGES` prende il formato del primo run di `w:instrText`, completato proprietà per proprietà da quello
del run `separate` (o del run `end`, se il separatore manca). Il risultato memorizzato, il run `begin` e, con il separatore,
il run `end` non contano (`sonda233.py` 36 casi su 36, `sonda234.py` 30 su 30). Prima usavamo il run `end`.

**Lacuna:** nel **corpo** del documento mostriamo il valore memorizzato; LibreOffice lo ricalcola (nessun documento del corpus).

Il numero prende anche il formato scritto nel campo: `\* roman`, `ROMAN`, `alphabetic`, `ALPHABETIC`, `Arabic`. `ArabicDash`, `Ordinal`,
`CardText` e `\# 000` si ignorano, come in LibreOffice (`sonda693.py`).

Casi reali: L4-107, L5-227. Test: `docx-model/tests/hf_fields.rs`.

## L-PARTCACHE: i campi nelle testate e nei piè di pagina (1 gennaio 2027, LibreOffice 26.2.7.3)

**Errata di T20b** (un campo non valutabile faceva sparire tutta la parte). Un campo in una testata o in un piè di pagina non nasconde
mai il testo che ha intorno:

- `PAGE` e `NUMPAGES`, anche in `w:fldSimple`, valgono il numero della pagina e il totale;
- `STYLEREF` vale il titolo della pagina (L-STYLEREF, sotto);
- ogni altro campo, complesso o `w:fldSimple`, mostra il **risultato salvato**, con il suo formato;
- un campo senza risultato salvato non scrive niente e lascia il motivo `Feature::Field` alla parte.

Evidenza: `sonda691.py`, 31 campi nelle due forme. LibreOffice disegna sempre il resto della riga.

**Differenze volute:** LibreOffice ricalcola titolo, oggetto, date, `REF` e `IF`; noi mostriamo il risultato salvato, che è
ciò che Word mostra all'apertura, e le date restano fuori per avere un'uscita sempre uguale. **Lacuna:** i campi senza risultato salvato
(`SYMBOL`).

Documenti: L4-51, L5-118, L2-25. Test: `docx-model/tests/part_fldsimple.rs`, `docx-model/tests/hf_parts.rs`, `engine/tests/hf.rs`.

## L-STYLEREF: il titolo ripetuto in testata (1 gennaio 2027, LibreOffice 26.2.7.3)

`STYLEREF stile` in una testata o in un piè di pagina si ricalcola pagina per pagina. Vale il testo del **primo** paragrafo di quello
stile nella pagina (con `\l` dell'**ultimo**); se la pagina non ne ha, dell'ultimo precedente; se non c'è nemmeno quello, del primo
seguente.

- Lo stile si riconosce dal nome, da un alias, dall'id, da un elenco separato da `,` o `;`; una cifra, «Titolo 1» o «Überschrift 1»
  indicano `heading N`.
- `\n`, `\r` e `\w` danno il numero del paragrafo senza il punto finale.
- Contano anche i titoli nelle celle, nelle cornici e nei riquadri. Un titolo vuoto vale testo vuoto.
- `\p`, `\t` e `\* Upper` non si applicano.

Evidenza: `sonda692.py`, `sonda694.py`. **Differenze volute:** con uno stile di carattere scriviamo solo il testo che lo porta, come
dice lo standard (LibreOffice scrive il paragrafo intero); se nessun testo ha quello stile non scriviamo niente e lasciamo il motivo
`Feature::Field` (LibreOffice stampa un messaggio d'errore, anche in L5-118 dove il titolo esiste).

Documenti: L4-51, L4-52, L5-118. Test: `engine/tests/styleref.rs`.

## L-XMLSPACE: gli spazi ai bordi di un testo (30 dicembre 2026, LibreOffice 26.2.7.3)

**Errata del paragrafo 3** («nessun trim»). Conta l'`xml:space` più vicino, dell'elemento `w:t` o di uno che lo contiene (`w:r`, `w:p`):

- **`preserve`**: gli spazi restano; una tabulazione scritta nel testo è una tabulazione, una fine riga è uno spazio;
- **assente o `default`**: spazi, tabulazioni e fini riga ai due estremi non contano, anche se scritti come `&#32;` o in `CDATA`; quelli
  all'interno valgono uno spazio ciascuno. Un `w:t` di soli spazi non scrive niente. Gli spazi unificatori e quelli tipografici restano.

Evidenza: `sonda591.py`, 28 casi uguali entro 0,1 pt (prima 5). Documenti: L4-48, L5-200. Test: `docx-model/tests/xml_space.rs`. Tre
prove di `parse.rs`, una di `revision_c19.rs` e una di `note_continuation.rs` avevano spazi ai bordi senza `preserve`: ora lo dichiarano.
