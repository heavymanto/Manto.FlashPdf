# ADR-0021 — Il bundle OFL garantito nel pacchetto di rilascio

**Stato**: accettato (ratificato dal revisore il 7 dic 2026, ordine
«vai agli atti formali» — testo integrale OFL 1.1 aggiunto al
pacchetto in `assets/fonts/OFL.txt`) ·
**Data**: 6 dic 2026 · **Relazioni**: R-10 (cascata font, D9 — pinning
rinviato «al packaging», ora dovuto), ADR-0018 (OpenSymbol bundle,
stesso meccanismo), ADR-0016 (licenza AGPL-3.0-only del prodotto)

## Contesto

L'architettura R-10 ratifica la cascata font «cartella configurata →
font di sistema → **bundle OFL garantito (Carlito/Caladea/Liberation)
distribuito col prodotto**», con le versioni del bundle pinnate alle
versioni del banco «con ADR a T09 (R-10)». Il pinning fu rinviato al
momento del packaging; il meccanismo (`FontStoreConfig::bundle_dir`,
precedenza più bassa della cascata) è attivo dal T09 e cablato di
default dal ADR-0018 (T31a), ma il bundle conteneva solo OpenSymbol.
Il rilascio v0.9.3 è il momento dovuto: senza bundle, su una macchina
senza i font giusti il motore cadebbe su famiglie surrogate con
metriche diverse, perdendo la parità certificata.

## Decisione

1. **Il bundle di rilascio contiene le tre famiglie OFL** oltre a
   OpenSymbol (ADR-0018), ciascuna nelle quattro facce R/B/I/BI —
   20 file, 9,71 MiB totali, copie byte-identiche dei file installati
   sul banco (`C:\Windows\Fonts`), cioè **le versioni esatte su cui
   i gate di qualità sono corsi** (R-10 D9: «pinnato alle versioni
   del banco»):

   | Famiglia | Versione | Ruolo nella cascata R-10 |
   |---|---|---|
   | Carlito | 1.103 | metrica Calibri; **LastResort deterministico** (D6) |
   | Caladea | 1.002 | metrica Cambria (major theme) |
   | Liberation Sans/Serif/Mono | 2.1.5 | metrica Arial/Times New Roman/Courier New |

   Gli sha256 di ogni file sono registrati in
   `assets\fonts\THIRD-PARTY-NOTICES.md`. **Liberation Sans Narrow
   è escluso** (zero selezioni nel censimento del banco; famiglia
   condensata fuori dal perimetro R-10).

2. **Nessun codice cambia**: la scansione della directory bundle è
   agnostica al contenuto (T09); sul banco le famiglie di sistema
   vincono sempre (precedenza), quindi **i gate restano
   byte-immuni per costruzione** — il bundle serve solo alle
   macchine prive dei font.

3. **Licensing** (Sacra 9, assets come ADR-0018): le tre famiglie
   sono distribuite sotto **SIL Open Font License 1.1** (Carlito ©
   tyPoland Łukasz Dziedzic, Caladea © Huerta Tipográfica,
   Liberation © Google Inc.). La OFL è file-level, non contagia il
   prodotto AGPL-3.0-only (Larger Work). Oneri: copyright, versione
   e sha256 per file in `THIRD-PARTY-NOTICES.md` (fatto); il testo
   integrale della OFL 1.1 vive in `assets/fonts/OFL.txt` (fonte
   canonica openfontlicense.org, aggiunto con la ratifica del
   7 dic 2026) e viaggia nel pacchetto con la cartella `fonts\`.

4. **Packaging**: il workflow di rilascio copia `assets\fonts\` in
   `fonts\` accanto agli eseguibili nello zip (patch a
   `.github/workflows/release.yml`).

## Conseguenze

- Lo zip di rilascio cresce di ~9,7 MiB.
- Il banco continua a misurare la stessa cascata (system-first): i
  gate certificati non cambiano.
- Un aggiornamento futuro dei font del banco richiede un nuovo
  pinning (nuova ADR o emendamento) con re-run dei gate.
