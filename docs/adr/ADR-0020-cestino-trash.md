# ADR-0020 - Spostamento dei PDF esistenti nel Cestino di Windows (crate `trash`)

**Stato**: accettato (approvazione dell'utente, 28 nov 2026) ·
**Data**: 28 nov 2026 · **Relazioni**: ADR-0013 (guscio egui),
ADR-0015 (rfd, stesso pattern di dipendenza target Windows),
ADR-0019 (redesign UI: §8 di `REDESIGN_UI.md`)

## Contesto

La specifica del redesign (`REDESIGN_UI.md` §8.1/§8.2) chiede che
l'opzione **Clear destination folder first** sposti i PDF esistenti
nella cartella di destinazione nel **Cestino di Windows** (con supporto
all'annullamento), mai una cancellazione definitiva. Le API shell
necessarie (`IFileOperation` con `FOF_ALLOWUNDO`) non sono esposte da
nessuna dipendenza già presente nel grafo, e l'istruzione di perimetro
(ISTRUZIONI-AGENTE.md §3) vieta nuove dipendenze senza ADR: la mossa
nel Cestino «richiede una dipendenza (es. crate `trash`) → richiesta in
§5 o domanda all'utente». L'utente ha approvato l'uso del crate
`trash` il 28 nov 2026, prima dell'implementazione della fase 6.

## Decisione

1. **Dipendenza `trash`** dichiarata in `crates/gui/Cargo.toml` come
   dipendenza target **solo Windows** (`[target.'cfg(windows)'.dependencies]`),
   lo stesso pattern di `rfd` (ADR-0015): il prodotto è Windows-only,
   i backend Linux/macOS del crate non servono e la CI ubuntu compila
   comunque grazie agli stub `#[cfg(not(windows))]`.
2. La porta di spostamento è **iniettabile**
   (`SpostatoreNelCestino`, come `CorpoDelWorker` per il worker):
   la produzione chiama `trash::delete`, i test ne iniettano una
   scriptata — nessun test tocca il Cestino reale della macchina
   (Sacra 2: isolamento).
3. La mossa agisce **solo sui `*.pdf` al primo livello** della
   cartella di destinazione (mai sottocartelle, mai altri tipi),
   avviene **dopo** la conferma §8.2 e **prima** di iniziare la
   conversione; un fallimento blocca la conversione e parla come
   messaggio tipizzato.
4. Vincoli verificati: licenza **MIT** (compatibile con l'eccezione
   permissiva del grafo registrata nell'ADR-0013), nessun `unsafe`
   nel crate gui, perimetro `crates/gui` only.

## Conseguenze

- Il conteggio dei PDF (per il popup di conferma e per la riga del
  riepilogo) è una lettura `std::fs` locale al crate gui: nessuna
  richiesta al backend.
- `RICHIESTE-BACKEND.md` non nasce una voce per il cestino: la
  funzione è dichiaratamente lato interfaccia (ISTRUZIONI-AGENTE.md §5).
