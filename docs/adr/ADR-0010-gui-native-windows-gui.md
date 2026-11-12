# ADR-0010 · Dipendenza GUI: native-windows-gui

**Stato**: accettata (12 nov 2026 — passo 0 di T15 ratificato dal revisore umano
via question tool: toolkit nwg, ADR approvata, gate confermati; contratto I-13
approvato nella stessa sessione).
**Task**: T15 · **Interfaccia**: I-13 (`DOC/Interfacce/I-13-gui.md`, approvata) ·
**Evidenza**: verbale e sonde `TMP/t15/passo0/` (probe build, censimento
dipendenze/licenze, diagnosi dlltool)

## Contesto

La GUI desktop (T15) è un guscio sottile su `batch` (I-09) con `Engine` iniettato
(I-08): zero logica di business, solo presentazione. La scelta del toolkit è
vincolata dalla Sacra 9 (licenze permissive) e dall'ambiente del banco, che il
censimento del passo 0 ha ridisegnato:

- **egui/eframe 0.37** (427 crate) e **iced 0.14** (382 crate) non sono
  costruibili sul banco: entrambi passano da winit → crate `windows-*`, che sul
  target `x86_64-pc-windows-gnu` invoca `dlltool` per le librerie di importazione;
  dlltool (binutils 2.44 nel self-contained rustup) spawna l'assembler GNU `as`
  risolvendolo dalla propria directory, e sul banco non esiste alcun `as` GNU
  (diagnosi con stub di log, `TMP/t15/passo0/as-stub/`). Il cfg
  `windows_raw_dylib` non bypassa il build script; il toolchain msvc resta senza
  Windows SDK. Sbloccarli richiederebbe installare binutils sul banco (decisione
  di ambiente rinviata: non necessaria con nwg).
- **Slint** (GPL-3.0 OR commerciale) e **fltk-rs** (FLTK C++ LGPL) sono esclusi
  dalla Sacra 9; **gtk-rs** (LGPL) escluso per distribuzione Windows; **Tauri**
  escluso per architettura (runtime WebView2 + frontend JS, sovradimensionato
  per una «piccola GUI»).
- **native-windows-gui 1.0.13** usa `winapi`, che **include le librerie di
  importazione precompilate nella crate**: build pulita sul toolchain gnu del
  banco senza alcuna modifica all'ambiente (29 s prima build completa del probe).

## Decisione

Dipendenza **`native-windows-gui` 1.0** (MIT), confinata al crate `gui`, con
`default-features = false` e feature selettive (`file-dialog`, `progress-bar`,
`list-view`, `listbox`, `menu`, `notice`, `timer`, `message-window`, `tooltip`):
albero di **7 crate** (nwg, bitflags, lazy_static, winapi, winapi-build,
winapi-x86_64-pc-windows-gnu — tutte MIT o MIT OR Apache-2.0; censimento in
`TMP/t15/passo0/` con script `license_census2.py`). Le feature default sono
scartate perché trascinano plotters/wasm-bindgen/futures inutili al perimetro.

Il binario GUI è **`MantoConvertPdf.exe`** (nome pieno del prodotto
sull'eseguibile che l'utente doppio-clicca; la CLI resta `mantoconvert.exe`,
decisione del revisore 12 nov 2026).

## Rischi accettati

1. **Upstream in maintenance mode** (1.0.13 stabile, sviluppo fermo): accettato
   perché il guscio è sottile, i legami sono verso API Win32 stabili, e la
   separazione core/guscio di I-13 rende la sostituzione del toolkit un
   rifacimento del solo strato 2.
2. **Windows-only**: il prodotto è Windows-first (input `.docx`, banco solo
   Windows); la portabilità della GUI non è un requisito.
3. **Look Win32 classico** (niente styling moderno): rinviato al packaging con
   l'ADR del bundle, se mai.

## Conseguenze

- Il banco non viene toccato (nessun binutils da installare; la questione
  toolchain resta documentata nel verbale per futuri bisogni).
- `cargo tree -p gui` resta un'invariante verificabile: mai clap, mai serde_json
  (Q4 T14), mai crate di logica.
- L'aggiornamento di nwg, se mai arrivasse, passa da revisione con ADR errata.
