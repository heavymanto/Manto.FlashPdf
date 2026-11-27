# ADR-0018 — OpenSymbol nel bundle del prodotto

**Stato**: proposto (ratifica differita alla revisione di serie T31) ·
**Data**: 28 nov 2026 · **Relazioni**: R-10 (cascata font), R-16 L1-bis
(fallback math, T30b), ADR-0016 (licenza AGPL-3.0-only del prodotto)

## Contesto

Il fallback OpenSymbol (R-16 L1-bis, T30b) rende i caratteri matematici
che le due facce L1 non coprono (`∈∥⋅⊂∀⇒∫∑…`): sui paper scientifici
sono oltre 5000 glifi per documento. La faccia si risolve però **solo**
dalla cascata di sistema: il banco funziona grazie a una copia
per-utente installata a mano (atto T30b), ma su una macchina vergine —
l'utente finale senza LibreOffice — quei simboli restano trasparenti.
Il meccanismo `FontStoreConfig::bundle_dir` (precedenza più bassa della
cascata R-10 §4.1) esisteva da T09 ma nessun punto di produzione lo
impostava.

## Decisione

1. **Il prodotto distribuisce OpenSymbol** in `fonts\OpenSymbol.ttf`
   accanto agli eseguibili (layout del pacchetto: CLI, GUI e DLL).
   File: copia byte-identica di `opens___.ttf` come spedito da TDF con
   LibreOffice 26.2.6.3 (golden master del banco), 207 992 byte,
   `sha256 F543E6E2D7275557A839A164941C0A86E5F2C3F2A0042BFC434C88C6DDE9E140`,
   versione font 102.13. L'asset vive nel repo in
   `GIT\assets\fonts\OpenSymbol.ttf`.

2. **Il default di produzione lega la directory**: `EngineOptions::
   default` imposta `bundle_dir = fonts::default_bundle_dir()` — la
   sottodirectory `fonts\` accanto all'eseguibile corrente, se esiste
   (`fonts::bundle_dir_under`). Precedenza più bassa: una famiglia
   installata sulla macchina vince sempre; senza la directory la
   cascata è identica a quella pre-bundle.

3. **Licensing** (Sacra 9): OpenSymbol è parte del repo LibreOffice
   core (`extras/source/truetype/symbol/`), il cui sito ufficiale TDF
   dichiara «LibreOffice is made available subject to the terms of the
   **Mozilla Public License v2.0**»; il file non porta intestazioni di
   licenza divergenti (name table senza nameID 13/14). **MPL è nella
   whitelist** del par. 9.2. Oneri soddisfatti da
   `GIT\assets\fonts\THIRD-PARTY-NOTICES.md` (copiato nel pacchetto):
   avviso Exhibit A MPL-2.0, copyright Sun Microsystems/contributori,
   indicazione del sorgente canonico (`OpenSymbol.sfd` nel repo
   LibreOffice, fonte dei binary form distribuiti). La licenza è
   file-level: non contagia il prodotto AGPL-3.0-only (Larger Work,
   MPL §3.3).

4. **DLL nativa**: `current_exe()` è l'eseguibile dell'**host**: il
   consumatore della DLL che voglia il bundle deve avere `fonts\`
   accanto al proprio eseguibile (documentato nella nota del notice;
   configurazione esplicita via `extra_dirs` per layout diversi).

## Conseguenze

- La macchina vergine rende i simboli matematici dei paper senza
  LibreOffice installato (chiude la lacuna dichiarata in T30b).
- Il banco ora misura la **configurazione di prodotto**: bundle
  `fonts\` accanto a entrambi gli exe (release e debug), copia
  per-utente T30b rimossa (simulazione macchina vergine, atto
  reversibile documentato).
- Determinismo T30b invariato: il font di fallback si registra nel PDF
  solo quando un atomo di fallback esiste; byte-identity del corpus
  attesa invariata (stessi byte del font, cambia solo l'origine
  System→Bundle che non entra nel PDF).
- Il pinning del bundle OFL (Carlito/Caladea/Liberation, rinviato da
  T09 al packaging) resta differito: questa ADR copre solo OpenSymbol.
