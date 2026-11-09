# R-14 — Confronto a livelli del banco di prova

> **Ratificata dal revisore umano, 9 nov 2026** — bozza dell'agente accettata senza
> modifiche. Origine: steer del revisore umano
> in sessione («non una regola sola, ma vari livelli: A == B se dopo i PDF estraiamo il puro
> testo — non esiste un caso in cui i due testi devono differire; secondo livello la
> formattazione giusta; terzo la paginazione, soprattutto le tabelle; se la regola empirica
> non basta, far analizzare direttamente all'agente o considerare un ibrido come docling») e
> conferma sul flusso di giudizio («le fallite poi saranno riviste da me per capire se sono
> effettivamente errate oppure rumore tollerabile»). Ogni affermazione fattuale è misurata
> (§9).

## 1. Scopo

Definire che cosa significa, sul banco di prova, «il PDF di MRP è uguale al PDF golden di
LibreOffice»: non una regola sola, ma **tre livelli indipendenti**, ciascuno con il proprio
canale di misura, la propria taratura e la propria adjudication. La regola d'oro (Sacra 5.2)
si applica per livello: nessun documento del corpus peggiora a nessun livello.

## 2. Il principio: confronto simmetrico, post-PDF, stesso estrattore

Il confronto di qualità del motore avviene tra cose estratte **allo stesso stadio**: il PDF
golden e il PDF di MRP passano entrambi per lo **stesso estrattore** (pdftotext 25.07 del
manifest ambiente, o l'estrattore tarato del livello). È la correzione strutturale
dell'asimmetria di R-13, che confrontava l'estratto pre-PDF del parser col testo post-PDF del
golden: quella resta legittima come **gate di sviluppo del parser**, non come misura della
qualità del motore.

Le fixture T07 (pdftotext dei refs congelati, fetta 26 file) sono il «campione già fatto con
l'estrazione» richiesto dal revisore: un solo canale, due letture — normalizzata per il
livello 1, grezza per il livello 3-riga. Il controllo di determinismo lato golden è già fatto
(§9.1): re-render fresco di LibreOffice → byte-identico alle fixture.

## 3. I livelli

### Livello 1 — Testo puro

- **Canale**: `pdftotext` (senza `-layout`) di entrambi i PDF.
- **Confronto**: testo **normalizzato whitespace** (ogni run di whitespace ASCII collassato a
  un solo U+0020, trim degli estremi — la normalizzazione di R-13 §4): le parole, in ordine,
  tal quali — caratteri, maiuscole, punteggiatura, nessuna normalizzazione Unicode.
- **Esito atteso**: uguaglianza esatta. L'invariante è del revisore: «non esiste un caso in
  cui i due testi devono differire».
- L'a-capo **non** fa parte di L1 (è livello 3): due PDF con le stesse parole spezzate in
  righe diverse non falliscono L1.

### Livello 2 — Formattazione

- **Canale**: estrazione per parola delle proprietà tipografiche (font, corpo,
  grassetto/corsivo, colore) da entrambi i PDF, con lo stesso estrattore — scelto e tarato
  all'attivazione del livello (la scelta dello strumento è parte della taratura, non di
  questa regola).
- **Confronto**: per parola, allineata tramite L1 (offset di parola); le proprietà devono
  coincidere, con soglie tarate sul noise floor del livello (§5).

### Livello 3 — Paginazione

Due gradini, nell'ordine in cui il motore li produce:

- **L3-riga — il testo per riga.** Il canale di L1 letto **grezzo** (a capo compresi),
  confrontato riga per riga. L'a-capo è una funzione deterministica di quattro variabili —
  larghezza utile della riga, avanzamento esatto dei glifi, regole di rottura,
  giustificazione/sillabazione — e a parità di regole le righe devono coincidere (confermato
  dal revisore il 9 nov). Nota di design per T10: la parità richiede l'allineamento
  deliberato su tutte e quattro le variabili — stesso file di font (R-10), stesso shaper
  (lineage HarfBuzz), stesse regole di break, stessa quantizzazione delle posizioni (il
  layout di Writer lavora in twips interi, 1/20 pt): la scelta appartiene a R-03/T10.
- **L3-pagina — pagine e tabelle.** Numero di pagine (già gate rigido del comparatore T03),
  posizione dei break di pagina (quale parola cade in quale pagina), geometria delle righe
  (bbox), struttura delle tabelle (righe × colonne, testo per cella). Le tabelle sono il
  punto duro del livello: terreno d'elezione dell'escalation (§6).

## 4. Adjudication delle differenze

1. Ogni livello è un gate **strict**: ogni differenza fallisce il run e blocca l'integrazione
   (regola d'oro). Nessuna tolleranza preventiva: soglie e classi non si toccano per far
   passare un documento (Sacra 5.3).
2. Le differenze fallite sono **riviste dal revisore umano**, che decide caso per caso:
   **errore reale** — si corregge MRP e il difetto entra nel corpus come caso di regressione
   (Sacra 8.2) — oppure **rumore tollerabile** — diventa voce di censimento.
3. Una voce di censimento è: enumerata (documento, livello, canale), **misurata** (es. gap in
   pt via `-bbox`), **con causa** (perché entrambi i render sono legittimi), ratificata dal
   revisore con data. Il censimento è un registro versionato nel repo, leggibile dal gate; le
   voci attive sono dichiarate nel report di ogni run, mai silenziose.
4. Ground truth dell'adjudication: il DOCX (l'estratto R-13, già verificato) e la misura
   diretta sui PDF (`-bbox`, estrattori L2/L3).
5. Le tolleranze nascono **solo** così: da una revisione umana di un caso concreto, mai prima
   del caso. Il censimento R-13 §4.1 (due voci, gate parser) è il primo nucleo del metodo.

## 5. Metodo metrologico: il noise floor per livello

Per ogni livello e metrica, **prima** di fissare soglie: re-render fresco di LibreOffice
(profilo freddo dedicato, refs intatti — mai toccati) → stesso estrattore → confronto col ref
congelato. Ciò che varia è il rumore dello strumento; la soglia sta sopra il rumore. È
l'estensione del metodo T00 a ogni canale.

Misurato il 9 nov (§9.1): **L1 e L3-riga hanno noise floor zero** — LibreOffice contro le
proprie fixture è byte-identico, a capo compresi. Da misurare all'attivazione: L2 (proprietà
per parola) e L3-pagina (bbox, conteggi, tabelle).

## 6. Escalation (quando la regola empirica non basta)

1. **Regola empirica**: questa regola — livelli con metriche scriptate.
2. **Analisi AI diretta** (l'agente): **diagnostica**, mai verdetto — il verdetto resta di uno
   script (Sacra 5.1); le scoperte diventano regola in `docs/regole/` o caso di regressione
   nel corpus (Sacra 8), la decisione resta del revisore.
3. **Ibrido docling** (docling.ai, licenza MIT → whitelist Sacra 9): tool **solo-banco** per
   l'estrazione semantica di layout e tabelle (L2/L3). Adozione solo con ratifica del
   revisore + ADR (dipendenze Python pesanti, da registrare).

## 7. Attivazione e mappatura sul piano

- **Sviluppo (T09/T10/T11)**: ogni stadio ha il suo gate di sviluppo **sul modello** — T09:
  proprietà risolte di stili/font contro i valori attesi; T10: righe calcolate dal motore
  contro le righe golden del canale pdftotext; T11: pagine e tabelle contro il golden.
  Asimmetrici per natura (modello vs PDF), come R-13 per il parser: legittimi in sviluppo,
  censimento condiviso.
- **T12 (primo PDF di MRP)**: i tre livelli scattano nella forma simmetrica post-PDF di
  questa regola, su corpus e fetta scelti in taratura; L2 e L3-pagina vengono tarati col
  noise floor in quell'occasione.
- Il comparatore SSIM (T03, §4.3/§4.4 del piano) resta la sintesi visiva del banco; come i
  livelli pesano sulla classe finale è decisione di taratura con ADR (Sacra 5.3), non di
  questa regola.
- R-13 resta il gate del parser: questa regola lo affianca, non lo sostituisce.

## 8. Che cosa questa regola NON copre

- Aspetto visivo a pixel → comparatore SSIM (T03).
- Confronto estratto-DOCX-vs-golden → R-13 (gate parser).
- Performance e tempi → canale tempi del banco (T12+).
- Metadati (`core.xml`) → T12.
- **Sillabazione**: fuori dall'MVP per decisione dell'8 nov (R-03); un documento reale con
  `autoHyphenation` attiva è caso aperto dichiarato — il corpus non la esercita (0/78, §9.3).

## 9. Evidenza raccolta (9 nov 2026, banco locale)

1. **Controllo LO come motore sotto esame** (richiesto dal revisore): re-render fresco di 6
   file (synthetic com-01/leg-01, features f-01/f-02, laundered com-01/leg-01) con profili
   freddi dedicati, refs intatti, stesso `pdftotext` delle fixture: **6/6 byte-identici alle
   fixture congelate** (raw, a capo compresi). Gli artefatti censiti in R-13 §4.1 si
   riproducono identici (spazio spurio ×2 su leg-01 e laundered/leg-01; riordino di frasi in
   f-02): sono comportamenti deterministici del rendering LO, non rumore. Script di sessione
   in `TMP\t07\control_lo_text.py` (scratch; da promuovere a tool del banco all'attivazione).
2. **Determinismo del golden già accertato dal banco** (T04): refs-vs-refs *identico* su ogni
   tier, min SSIM 1,000000 su 78 PDF / 524 pagine.
3. **Fattori di a-capo esercitati dal corpus** (78 docx scansionati): `autoHyphenation` 0/78;
   `jc="both"` 4 325 occorrenze; `w:kern w:val="28"` (soglia 14 pt) 156 occorrenze, tutte in
   `styles.xml` (heading/titoli). Conseguenza: kerning e giustificazione sono fattori vivi
   della parità di riga; la sillabazione no (dichiarata fuori MVP).
