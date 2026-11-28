# ADR-0019 — Redesign UI: temi a token, barra del titolo come menu, viste Step by step / Single screen

**Stato**: proposto (ratifica differita alla revisione della serie UX) ·
**Data**: 28 nov 2026 · **Relazioni**: ADR-0013 (guscio egui/eframe),
ADR-0014 (temi MantoPad — **superati per la GUI**), ADR-0015 (rfd),
ADR-0018 (pattern di pinning degli asset font)

## Contesto

Lo studio di design commissionato dal revisore (`DOC\UX-NEW\REDESIGN_UI.md`
+ `mockups/`) ridefinisce l'interfaccia del prodotto: la GUI del 2026
(serie T15p–T15-icone-ter, guscio egui con temi MantoPad copiati da
Manto.RustPad) lascia il posto a un design proprio. Il lavoro procede
su un ramo dedicato (`ui-redesign`, worktree `GIT-UI`) con perimetro
`crates/gui` only: un altro agente evolve il backend su `main` in
parallelo (perimetri disgiunti, `ISTRUZIONI-AGENTE.md`).

## Decisione

1. **Temi: solo Light e Dark**, ciascuno un **set di design token**
   (bg, chrome, card, field, border, strong, soft, text, muted, faint,
   accent, onAccent, accentSoft, ok, warn, warnSoft, danger, track,
   shadow) — valori esatti dalle tabelle §2.1/§2.2 della specifica,
   mai colori sparsi nel codice. La **tonalità** (cool predefinita,
   neutral, warm) è una variante che override i soli token
   monocromatici del set. I temi MantoPad dell'ADR-0014 (Night,
   Debian, Console, Minimal) sono **eliminati** col codice che li
   definisce (`gui::temi`); l'ADR-0014 resta storico per il terminale
   MantoPad, non vale più per questa GUI.

2. **Il button style (T15-icone) è eliminato** (`StilePulsanti`, chiave
   `buttons=` di `settings.txt`): le porte che sopravvivono portano il
   glifo per design (il fulmine resta accanto alla parola Convert).
   La famiglia icone (emoji-icon-font) resta registrata.

3. **La finestra Settings è eliminata** (fasi successive della serie):
   lingua, tema e layout vivono nella barra del titolo; versione e
   licenze nel popover About dal logo. Le impostazioni si applicano
   al cambio, senza OK/Annulla.

4. **Due viste dello stesso stato**: `Step by step` (wizard,
   predefinito al primo avvio) e `Single screen`; il cambio vista non
   resetta nulla e non chiede conferma (toast informativo solo la
   prima volta, persistito il flag).

5. **Font UI pinnati come asset** (pattern ADR-0018), in
   `crates/gui/assets/fonts/` con licenza OFL 1.1 verbatim e
   `crates/gui/THIRD-PARTY-NOTICES.md`:   - **Inter** v4.1 (rsms/inter, release GitHub ufficiale), pesi
     statici 400/500/600/700:
     `Inter-Regular.ttf`
     `sha256 40d692fce188e4471e2b3cba937be967878f631ad3ebbbdcd587687c7ebe0c82`;
     `Inter-Medium.ttf`
     `sha256 97ad806f526e41546d46365bb3a393145f75b7b1568913db74549ad8b8dba872`;
     `Inter-SemiBold.ttf`
     `sha256 78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3`;
     `Inter-Bold.ttf`
     `sha256 288316099b1e0a47a4716d159098005eef7c0066921f34e3200393dbdb01947f`.
   - **JetBrains Mono** v2.304 (JetBrains/JetBrainsMono), pesi 400/600:
     `JetBrainsMono-Regular.ttf`
     `sha256 a0bf60ef0f83c5ed4d7a75d45838548b1f6873372dfac88f71804491898d138f`;
     `JetBrainsMono-SemiBold.ttf`
     `sha256 1b3bfa1ed5665a4ce3f9feb68d2d4e40e70bf8b4b7d9a3edd418f321b4e166a0`.
   egui 0.32 non ha asse dei pesi (TODO upstream di epaint): Inter
   guida la famiglia Proportional, JetBrains Mono la Monospace, e
   ogni peso extra è una `FontFamily` nominata che il codice di paint
   sceglie con `FontId` esplicito. Zero nuove dipendenze (i TTF sono
   `include_bytes!`). Con il port MantoPad (`src/temi/`) anche la
   dipendenza `ratatui` lascia il crate: i token parlano solo egui.

6. **Primo avvio: il tema segue Windows** (revisore, 28 nov 2026): il
   «predefinita» della specifica §2.1 parla della tonalità cool, non
   del tema. `settings.txt` porta `theme` **opzionale** — assente =
   segui il sistema; la prima scelta esplicita dell'utente viene
   ricordata. **Migrazione** dei codici dei temi rimossi:
   night/debian/console → dark, minimal/light → light; la chiave
   `buttons` viene ignorata.

7. **Cestino**: lo svuotamento della destinazione (`Clear destination
   folder first`) sposta i `.pdf` di primo livello nel Cestino di
   Windows tramite la crate `trash` — **ADR-0020 dedicata** (dipendenza
   solo-Windows di `crates/gui`, come rfd in ADR-0015); fino alla sua
   approvazione la funzione resta dietro la voce
   `RICHIESTE-BACKEND.md`. Mai cancellazione definitiva.

## Conseguenze

- La GUI esce dalla copia MantoPad: palette e identità visiva proprie
  (studio di design come fonte), documentate dai token e pinnate dai
  test (`tests\tema.rs`).
- Il contrasto è una legge verificata: text/muted ≥ 4.5:1 su ogni
  superficie, faint ≥ 3:1 (WCAG; la specifica §2.4 è l'autorità e
  non si «ripara» schiarendo i token).
- La serie UX procede a fasi (§12 della specifica): token e temi →
  stato unico → barra del titolo → Single screen → wizard → file
  esistenti/cestino → riepilogo; ogni fase chiude con test e clippy
  verdi e rebase su `main`.
- Il merge su `main` resta una decisione del revisore.
