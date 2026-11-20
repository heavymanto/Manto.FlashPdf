# ADR-0015 · Dipendenza gui: rfd 0.18 (i dialog nativi dei file)

**Stato**: accettata (ratifica alla chiusura della serie GUI, 20–21 nov 2026;
differita al pattern serie, come ADR-0013/0014 — revisione Sacra 7.1 approvata,
relazione `TMP\review\relazione-revisione-serie-gui-t15p-t15-icone-ter.md`; micro-task T15r
della serie GUI).
**Task**: T15r · **Interfaccia**: I-13 (guscio) · **Evidenza**: `cargo
tree -p rfd --target x86_64-pc-windows-gnu` (log, raw-window-handle,
windows-sys 0.61.2 + windows-link — tutte già nel grafo eframe di
ADR-0013), manifest del registro (`rfd-0.18.0/Cargo.toml`: MIT,
rust-version 1.92), sonda a finestra reale `TMP\t15u\probe2\` (dialog
«Selezione cartella» aperto, percorso digitato, selezione confermata,
lista popolata).

## Contesto

La riga delle azioni (T15r) deve chiedere file e cartelle all'utente con
i dialog nativi di Windows: «Aggiungi documenti», «Aggiungi cartella»,
la destinazione dei PDF e il file del report. Il guscio egui non porta
dialog di sistema (eframe non li espone) e reinventarli è fuori
perimetro.

Il prodotto è Windows-only (decisione nwg-era, ADR-0010, confermata da
ADR-0013): la GUI non deve compilare backend Linux pesanti.

## Decisione

1. Dipendenza **`rfd` 0.18** con `default-features = false`, come
   **dipendenza target `[target.'cfg(windows)'.dependencies]`** del solo
   crate `gui`: i backend Linux di rfd (gtk3 o xdg-portal) restano fuori
   dal grafo — non servono e il runner CI ubuntu non porta le loro
   librerie di sistema. Le porte dei dialog sono `#[cfg(windows)]` con
   stub no-op altrove, così il crate compila su ogni target.
2. Licenza **MIT** (whitelist Sacra 9 letterale: nessuna eccezione come
   in ADR-0013). MSRV 1.92 ≤ banco 1.99.1.
3. **Zero crate nuove** rispetto al grafo di ADR-0013: su Windows rfd
   tira solo `log`, `raw-window-handle` e `windows-sys` 0.61.2
   (+ `windows-link`), tutte già presenti nell'albero di eframe
   (verificato `cargo tree`).
4. Uso **sincrono** (`FileDialog::pick_files`/`pick_folder`) nelle porte
   dei pulsanti: il dialog modale blocca il frame egui, accettato per un
   tool batch (il worker di conversione vive su un thread separato e non
   è toccato dai dialog).

## Conseguenze

- L'invariante `cargo tree -p gui` di ADR-0010 (mai clap, mai serde_json,
  mai crate di logica) resta verificata e valida.
- La sonda a finestra reale `TMP\t15u\probe2\` è l'evidenza che il
  dialog funziona end-to-end nel guscio egui: aperto dal click, il
  percorso digitato nella casella (individuata via `EnumChildWindows`,
  il focus di default del folder-picker sta sull'albero), selezione
  confermata, 50 documenti in lista.
- Un bump di rfd passa da revisione con errata a questa ADR.

## Nota operativa per le sonde (registrazione, non decisione)

Il folder-picker IFileDialog apre con il focus sull'albero di navigazione,
NON sulla casella del percorso: un test che digita il percorso alla
cieca lo perde e l'ESC successivo chiude senza selezione. La sonda
corretta attende il dialog `#32770` del processo, individua la casella
`Edit` via `EnumChildWindows`, la clicca e solo allora digita
(`TMP\t15u\probe-interazione.ps1`).
