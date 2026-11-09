# R-13 — Estrazione del testo dal modello e confronto col golden

> **Ratificata dal revisore umano, 9 nov 2026** — bozza dell'agente accettata senza modifiche,
> sulla base delle decisioni D1–D4 prese in sessione, ciascuna con evidenza dal banco (§7).
> Numero assegnato: R-13, primo slot libero dell'inventario (dopo R-12).

## 1. Scopo

Definire che cosa significa, per T07 e per i gate successivi, «il testo estratto dal modello
coincide con `pdftotext` del riferimento»: come nasce l'estratto dal modello, come si confronta
con l'output di `pdftotext` sui PDF golden, e quale comportamento hanno i casi limite.

## 2. Origine della regola

Non dal sorgente LibreOffice: dall'osservazione dell'**output del banco** (PDF golden →
`pdftotext` 25.07.0) e dal **ground truth del generatore**, così verificata il 9 nov 2026:

1. `pdftotext` spezza le righe al **layout**: dove va a capo dipende da font, margini,
   giustificazione — non dalla struttura del documento. Territorio di T10 (R-03), non di T07.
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
  - `w:t` → i caratteri **tal quali**: nessun trim, `xml:space="preserve"` onorato
    (gli spazi ai bordi dei run sono significativi: «Oggetto: » + «Preventivo…»);
  - `w:tab` → **uno spazio**;
  - `w:br` e `w:cr` → **uno spazio**;
  - allowlist I-02 decisione 8 (`w:rsid*`, `w:proofErr`, `w:bookmarkStart/End`, …) →
    saltati e contati, zero contributo di testo;
  - elementi sconosciuti → `Feature::Other`, mai errore.
- L'estratto è **API pubblica documentata** del parser: T07 la usa per il RED, T10/T11 la
  riuseranno per le diagnosi (Sacra 2.5: il comportamento visibile è l'estratto della pipeline).

## 4. Il protocollo di confronto

Due verifiche indipendenti, entrambe obbligatorie:

1. **Flusso di parole.** Lato MRP: i testi dei paragrafi uniti da uno spazio. Lato golden:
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

Le fixture si generano una volta dai riferimenti e si fissano nel repo (piano T07).

## 5. Casi limite dichiarati (fuori fetta)

Nessuno di questi è esercitato dai 26 file del gate (§7): sono default dichiarati.

| Caso | Comportamento |
|---|---|
| Spazio unificatore U+00A0 e affini | **As-is**: la normalizzazione tocca solo whitespace ASCII; U+00A0 è un carattere significativo |
| Testo dentro `w:hyperlink` | **Entra** nel flusso (i run renderizzano); hyperlink contato come feature, mai errore |
| Campi (`w:fldChar`/`w:instrText`) | `Feature::Other`, zero testo; i documenti con campi restano fuori dal gate testo (LibreOffice renderizza il risultato, che T07 non valuta) |
| Revisioni (`w:ins`/`w:del`/`w:delText`) | `Feature::Other`, fuori dal gate testo (LibreOffice renderizza lo stato accettato) |
| `w:cr` | Come `w:br`: uno spazio |
| `w:sym` | `Feature::Other` (nessun testo inventato) |
| Soft hyphen / no-break hyphen | As-is |

## 6. Che cosa questa regola NON copre

- **A capo di layout e spezzatura delle righe** → T10, regola R-03 (gate con `pdftotext -layout`).
- **Numero di pagine** → T11, regole R-04/R-05/R-12.
- **Aspetto visivo** (pixel) → comparatore SSIM del banco (T03).
- **Metadati** (titolo, autore da `core.xml`) → T12.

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
