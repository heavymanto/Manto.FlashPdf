# ADR-0014 · Copia di codice da Manto.RustPad (AGPL-3.0-only, stesso autore) in MantoConvertPdf (MPL 2.0)

**Stato**: accettata (19 nov 2026 — decisione del revisore umano via
question tool nel corso di T15o, «il tema è bruttissimo... i temi di
MantoPad, senza reinventarteli copili»; ratificata in sessione
Q1–Q6 del passo 0 serie «guscio egui», verbale
`TMP\t15p\passo0\verbale-passo0.md`; l'ADR la mette a nero su
bianco come richiesto).
**Task**: T15p–T15t · **Interfaccia**: I-13 · **Evidenza**: verbali
`TMP\t15o\passo0\` e `TMP\t15p\passo0\`, question tool 19 nov.

## Contesto

I temi e il disegno della finestra che il revisore vuole per la GUI
di MantoConvertPdf esistono già, scritti dallo stesso autore, in
Manto.RustPad (`D:\SVILUPPO\MantoRustPad\GIT\Manto.RustPad`,
licenza **AGPL-3.0-only**). Il revisore ha chiesto esplicitamente
di **copiarli senza reinventarli**.

Sacra 1 (clean-room) non c'entra: vieta il flusso di codice
LibreOffice. Qui il codice è del revisore stesso. Il problema è
solo di licenza: AGPL-3.0 e MPL 2.0 sono incompatibili in
generale; la copia è possibile perché **il revisore umano è
l'unico detentore del copyright** di Manto.RustPad e può
ri-licenziare le proprie porzioni a piacere.

## Decisione

Il revisore umano, unico detentore del copyright di Manto.RustPad,
**autorizza la copia** delle porzioni elencate qui sotto in
MantoConvertPdf, dove entrano come codice MPL 2.0 (intestazione MPL
in ogni file, come il resto del prodotto). Le porzioni sono portate
dalla revisione `Manto.RustPad` del 19 nov 2026 e citate nel
report TDD di ogni micro-task che le tocca:

- `mrp-tui\src\theme.rs` — `ThemeId` (6 temi), `Theme`/`LogStyles`,
  `Theme::for_id` (valori colore alla lettera);
- `mrp-tui\src\cells.rs` — la sola funzione `colore()` (ANSI→RGB
  della tavola della console di Windows) e le costanti
  `BG_/FG_PREDEFINITO`;
- `mrp-gui\src\stile.rs` — `Tavolozza`, `miscela`/`luce`,
  `visuals`/`colora`/`popup`/`voci_piatte`, `registra/corrente`;
- `mrp-gui\src\icona.rs` — icona finestra da PNG;
- i **pattern** di test headless di `mrp-gui\tests\stile_temi.rs` /
  `tema.rs` (il metodo `Context::run` senza finestra) e il pattern
  impostazioni — questi due ultimi erano già nostri dal T15m
  (riciclati allora con la stessa autorizzazione).

Rimane invariata la dipendenza **`ratatui` 0.30** (MIT, Sacra 9
compatibile — ratifica Q3): è una dipendenza di crates.io, non una
copia, e serve perché il codice dei temi resti verbatim.

## Conseguenze

- La GUI di MantoConvertPdf ha gli stessi temi di MantoPad per
  costruzione (stessa sorgente), non per imitazione.
- Ogni file copiato porta nel commento di testa la provenienza
  («ported from Manto.RustPad, AGPL, same author, authorized»
  oltre all'intestazione MPL).
- Futuri port da Manto.RustPad richiedono una nuova esplicita
  autorizzazione registrata (questa ADR copre solo l'elenco sopra).
