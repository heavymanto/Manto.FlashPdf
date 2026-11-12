# ADR-0009 · Rinomina del prodotto: MRP → MantoConvertPdf

**Stato**: accettata (12 nov 2026 — decisione del revisore umano emersa in sessione
T14 e ratificata via question tool; micro-task T14c eseguito in ciclo RED/GREEN).
**Task**: T14c (micro-task dedicato, checklist ratificata: prodotto/binario, crate
`mrp-units`, repo GitHub, cartella radice, documenti) · **Interfacce toccate**:
I-07 (stringa Producer), nessuna firma · **Evidenza**: ciclo `d95a953` (RED) →
`a59708a` (GREEN); scratch `TMP/rename/`

## Contesto

Il prodotto era chiamato «MRP» (Manto Rust PDF): acronimo omofono dell'altro
progetto della stessa famiglia (MantoRustPad) e quindi fonte di confusione in
cartelle, chat e documenti. Il revisore ha deciso il rename in **MantoConvertPdf**
(nome pieno). L'acronimo naturale «MCP» è stato **scartato** per la collisione con
Model Context Protocol, lo standard dominante del tooling AI: un binario `mcp.exe`
e un pacchetto «MCP» sarebbero ambigui per umani e strumenti.

## Decisione

| Superficie | Prima | Dopo |
|---|---|---|
| Nome prodotto | MRP (Manto Rust PDF) | **MantoConvertPdf** |
| Binario CLI | `mrp.exe` | **`mantoconvert.exe`** |
| DLL nativa (crate `ffi`, cdylib) | `ffi.dll` (anonima) | **`mantoconvert.dll`** (`[[lib]] name`) |
| Crate unità | `mrp-units` / `mrp_units` | **`mantoconvert-units`** / `mantoconvert_units` |
| Producer PDF (I-07 Q4) | `MRP <versione>` | **`MantoConvertPdf <versione>`** |
| Nome CMap ToUnicode | `MRP-Identity-UCS` | **`MantoConvertPdf-Identity-UCS`** |
| Repo GitHub | `heavymanto/Manto.RustPdf` | **`heavymanto/MantoConvertPdf`** |
| Cartella radice | `D:\SVILUPPO\MantoRustPdf` | **`D:\SVILUPPO\MantoConvertPdf`** |

**Perimetro dello sweep documentale** (ratificato): solo i documenti **vivi**
(AGENTS.md, `DOC\`, intestazioni del codice, strumenti del banco, README). Le
menzioni MRP nei report TDD, negli ADR e nelle regole restano **storiche** — sono
evidenza di ciò che era il nome allora (Sacra 3: l'evidenza non si riscrive).

**Lasciati invariati di proposito**:

1. `tools/gen-corpus`: le sue stringhe alimentano il contenuto del corpus congelato
   («Corpus sintetico MRP — …» è contenuto autore dei documenti, presente nei ref
   LibreOffice): il generatore deve restare riproducibile byte-per-byte.
2. Le stringhe schema `mrp-testbench/*` dei manifest del banco: devono continuare a
   combaciare con i manifest già generati (compatibilità dei dati).
3. Il vendor id `MRP0` della tabella OS/2 nella fixture dei font: campo fisso di
   4 byte, dato interno della fixture, non superficie di prodotto (l'espansione
   accidentale a 16 byte durante lo sweep ha slittato l'intera tabella OS/2 —
   9 test fonts falliti — e documenta perché il campo non si tocca).

**Impatto sui gate certificati**: nessuno. I gate del banco sono a canale testo,
struttura e SSIM: la stringa Producer e il nome CMap non sono misurati. Verificato:
slow lane `--features bench` 377/0. Divergono solo le baseline di migrazione
archiviate in `TMP\` (confronti byte mrp-vs-mrp già riportati): atteso e innocuo.

## Conseguenze

- Il push del 1 dic 2026 e il packaging avvengono col nome nuovo; i riferimenti
  «MRP»/`mrp.exe` nei report storici sono da considerarsi nomi di allora.
- La DLL e il binario si chiamano come il prodotto: nessun acronimo da spiegare.
- Il crate `mantoconvert-units` mantiene il nome pieno (scelta ratificata): verboso
  nei `use`, ma interno al workspace (path dependency, mai pubblicato su crates.io).
