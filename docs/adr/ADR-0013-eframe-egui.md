# ADR-0013 · Dipendenza gui: eframe 0.32 (egui) — eccezione permissiva circoscritta alle licenze del suo grafo

**Stato**: accettata (19 nov 2026 — decisione del revisore umano via
question tool, passo 0 della serie «guscio egui», Q2 «Sì, ADR-0013»;
la decisione di riscrivere il guscio su eframe è della stessa
sessione, vedi ADR-0014 e verbale `TMP\t15o\passo0\`).
**Task**: T15p–T15t · **Interfaccia**: I-13 (guscio) · **Evidenza**:
sonda di build `TMP\t15o\probe-eframe\` (eframe 0.32.3 release, exit
0, exe 13,6 MB), censimenti `TMP\t15p\passo0\cargo-tree.txt` e
`license-census.txt` (+ `license-census.ps1`, ripetibile).

## Contesto

Il revisore ha chiesto i temi di MantoPad («senza reinventarteli
copili»). MantoPad GUI è egui: dipinge ogni pixel, là il tema cambia
tutto. Il guscio nwg non può seguire (ADR-0012 documentava il
limite). Sbloccata la toolchain (`stable-gnu` + `as.exe` di WinLibs
nel self-contained), eframe 0.32 compila sul banco.

Il censimento del grafo di eframe 0.32.3 con `default-features =
false, features = ["default_fonts", "glow"]` dà **111 crate
uniche**. 87 cadono dentro la whitelist Sacra 9 (MIT, Apache-2.0,
BSD, Zlib, OR-combinazioni; un `Unlicense OR MIT` risolve su MIT,
precedente memchr di ADR-0008). **23 crate restano fuori dalla
whitelist letterale**:

- **Unicode-3.0 ×18** (icu4x: `icu_*`, `litemap`, `writeable`,
  `yoke*`, `zerovec*`, `zerotrie`, `potential_utf`) — catena
  `egui-winit → webbrowser → url → idna → idna_adapter`;
- **BSL-1.0 ×2** (`clipboard-win`, `error-code`) — catena
  `egui-winit → arboard`;
- **ISC ×1** (`libloading`) — catena `glutin` (feature `glow`);
- `unicode-ident`: `(MIT OR Apache-2.0) AND Unicode-3.0`;
- `epaint_default_fonts`:
  `(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0` (il font di
  default di egui è Ubuntu).

Verificato sui manifest del registro: eframe 0.32 abilita
**incondizionatamente** le feature `clipboard` e `links` di
egui-winit su ogni target non-wasm: queste catene **non si evitano**
agendo sulle nostre feature. Tutte le licenze in gioco sono
**permissive, nessuna copyleft** (GPL/AGPL resta esclusa senza
eccezioni).

## Decisione

1. Dipendenza **`eframe` 0.32** con
   `default-features = false, features = ["default_fonts", "glow"]`
   (le feature `x11`/`wayland` di mrp-gui sono morte su Windows e
   non entrano — Q4 della stessa sessione), confinata al crate
   `gui` (stessa disciplina di ADR-0010: il toolkit non varca il
   guscio).
2. **Eccezione circoscritta a Sacra 9**: Unicode-3.0, BSL-1.0, ISC
   e le congiunzioni AND di cui sopra sono ammesse **solo dentro il
   grafo di eframe del crate `gui`**, in quanto permissive. Ogni
   futura dipendenza fuori dal grafo di eframe continua a rispettare
   la whitelist letterale. L'eccezione vive in questa ADR, non
   emenda AGENTS.md.
3. Il censimento è **ripetibile** (`license-census.ps1` legge i
   manifest del registro cargo): a ogni bump di eframe si rigenera e
   si confronta; una licenza copyleft che entrasse nel grafo blocca
   il bump e torna al revisore.

## Conseguenze

- L'albero del workspace passa da ~7 crate GUI (nwg) a ~111+ (con
  ratatui, ADR-0014): peso dichiarato e accettato (exe sonda 13,6 MB
  release).
- Con eframe il pittore Win32 non serve: a fine serie (T15t) il
  prodotto torna a **zero `unsafe`** (emendamento di ADR-0012).
- La fragilità della toolchain (`as.exe` nel self-contained,
  cancellato da un update rustup) è documentata nel verbale T15o e
  da registrare nel manifest ambiente del banco.
