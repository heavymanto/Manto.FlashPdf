# ADR-0012 · Dipendenza gui: winapi (il pittore del tema scuro, primo `unsafe` del prodotto)

**Stato**: ritirata (19 nov 2026 — con il guscio nwg, sostituito da
eframe/egui in ADR-0013; il pittore Win32 non serve più perché egui
dipinge ogni pixel, e il prodotto è tornato a **zero `unsafe`** alla
chiusura della serie T15t, come previsto dalle Conseguenze di
ADR-0013).
**Errata (T15t, ratificata alla chiusura della serie GUI, 20–21 nov 2026)**: la dipendenza `winapi` diretta di
`gui` e `src/paint.rs` sono stati **rimossi**. winapi 0.3.9 resta
nell'albero solo come transitoria di eframe/ratatui (verificato
`cargo tree -p gui`); nessun `unsafe` nel crate `gui`. L'impegno di
revisione personale del revisore su `paint.rs` decade per mancanza di
oggetto.
**Task**: T15l · **Interfaccia**: I-13 (guscio nwg) · **Evidenza**: verifica
sul sorgente nwg 1.0.13 (`hook_background_color` / `hook_non_client_size`
ritornano il brush ma mai `SetTextColor`), question tool in sessione, report
TDD T15l (documentazione di progetto, fuori dal repository).

## Contesto

Il tema semi-scuro ratificato a T15j prevede `background_color` sui
controlli colorabili. La verifica pre-RED di T15l ha scoperto che nwg
1.0.13, per gli statici (Label, CheckBox, RadioButton, Frame), aggancia
sì `WM_CTLCOLORSTATIC` e ritorna un brush dello stesso colore — ma **mai
`SetTextColor`**: con superficie [45,45,48] il testo resterebbe nero,
illeggibile. La superficie della finestra poi non è colorabile affatto
(nessuna API). Il tema scuro pieno, zero-unsafe, non esiste in nwg.

## Decisione

Dipendenza **`winapi` 0.3** (MIT OR Apache-2.0), feature `winuser` +
`wingdi`, **già presente nell'albero** come dipendenza di
native-windows-gui 1.0.13 (0.3.9): la dipendenza diretta di `gui` **non
aggiunge alcuna crate** all'albero (verificato `cargo tree`).

**Il `unsafe` del prodotto vive tutto in `crates/gui/src/paint.rs`** (reviser
decision 19 nov, question tool): nessun altro modulo del workspace può
introdurne. Il pittore:

- `WM_ERASEBKGND` → `FillRect` col brush di superficie sulla finestra;
- `WM_CTLCOLORSTATIC`/`WM_CTLCOLOREDIT` → `SetTextColor` + `SetBkColor`
  sul DC del messaggio e ritorno del brush: ogni statico figlio
  (etichette, checkbox, radio, frame) e l'input di testo parlano testo
  chiaro su superficie scura;
- hook su **finestra + i due gruppi incorniciati** (i figli di un Frame
  inviano le richieste colore al genitore immediato);
- `Drop` sgancia gli handler (`unbind_raw_event_handler`) e libera il
  brush (`DeleteObject`): il ritorno al tema chiaro ricade nei colori di
  sistema.

Ogni blocco `unsafe` è giustificato inline; Sacra 7.2 applicata alla
lettera: **il revisore umano rivede personalmente questo file** alla
ratifica della serie.

## Conseguenze

- Il tema Light di default non tocca il pittore: zero pixel mossi, zero
  hook attaccati.
- Restano di sistema (dichiarate lacune del tema scuro): i pulsanti
  (triangolo Play e icone MDL2 — Win32 non li scurisce senza
  owner-draw), l'header della lista e la barra del titolo.
- `cargo tree -p gui`: winapi compare due volte come 0.3.9 (nwg e gui),
  nessun nuovo transitive.
