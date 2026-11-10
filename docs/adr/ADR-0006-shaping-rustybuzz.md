# ADR-0006 · Dipendenze esterne di `shaping`: rustybuzz e unicode-linebreak

**Stato**: accettata (10 nov 2026, sessione T10 passo 0) — ratificata dal revisore umano
insieme a R-02, R-03 e I-05, come proposto. **Emendata in sessione RED T10** (stesso
giorno): albero al RED registrato e clausola Unicode-3.0 accettata (§ «Emendamento»).
**Task**: T10 · **Interfaccia**: I-05 (`DOC/Interfacce/I-05-shaping.md`, approvata) ·
**Regole**: R-02, R-03 (ratificate)

## Contesto

Il crate `shaping` (I-05) deve produrre gli **avance reali dei glifi** (legature, cluster,
itemizzazione per script) — R-03 confronta larghezze a sub-punto, e T12 incorporerà glifi,
non caratteri — e spezzare le righe secondo la legge ricostruita R-03. Il piano TDD (T10)
indica già «rustybuzz + unicode-linebreak + greedy». La Sacra 9 ammette solo dipendenze
permissive (MIT, Apache 2.0, BSD, Zlib, MPL) registrate con ADR e approvate in revisione.

## Decisione

| Crate | Versione | Licenza | Uso |
|---|---|---|---|
| `rustybuzz` | 0.20.1 (pin: `Cargo.lock` committato, ADR-0002) | MIT | Shaping completo (port Rust dell'algoritmo harfbuzz): glifi, cluster, avance — l'engine di I-05 |
| `unicode-linebreak` | 0.1.5 (pin idem) | Apache-2.0 | Classificatore delle opportunità UAX #14, **filtrato** secondo R-03 |

- **rustybuzz** (repo `harfbuzz/rustybuzz`, 39,7 M download, 0.20.1 del 12 nov 2024):
  puro Rust, `default-features` standard (`std`). Dipendenze dirette dichiarate su
  crates.io (verificate il 10 nov 2026): `bitflags ^2.4.1`, `bytemuck ^1.5`,
  `core_maths ^0.1`, `log ^0.4.22`, `smallvec ^1.6`, `ttf-parser ^0.25`,
  `unicode-bidi-mirroring ^0.4`, `unicode-ccc ^0.4`, `unicode-properties ^0.1.3`,
  `unicode-script ^0.5.2`; `wasmi` solo dietro feature `wasm-shaper` (mai attivata);
  `libc`/`pico-args` solo dev. Tutte permissive: verifica puntuale delle licenze e
  dell'albero con `cargo tree -p shaping` al RED (prassi ADR-0003/0005).
- **ttf-parser unificato**: rustybuzz richiede `ttf-parser ^0.25` — stessa major della
  0.25.1 pinata in ADR-0005: una sola copia nel grafo, zero conflitti, e le feature
  (`opentype-layout`, `variable-fonts`) che ADR-0005 dichiarava in anticipo si
  riattivano qui senza sorprese.
- **unicode-linebreak** (repo `axelf4/unicode-linebreak`, 119 M download, 0.1.5 del
  25 lug 2023): **zero dipendenze transitive**. Nota di principio: la legge del golden
  **non è** UAX #14 (R-03: punti, slash e NBSP non sono opportunità; la divisione dopo
  trattino ha la soglia `run + c`) — il crate entra come classificatore di base da
  filtrare, mai come legislatore. Q1 di I-05 è stata confermata in sessione (10 nov 2026):
  la riga resta.

## Alternative considerate

1. **harfbuzz nativo** via binding FFI: scartato — il prodotto è Rust puro (DLL nativa
   senza runtime aggiuntivi), licensing e build cross-platform più pesanti.
2. **Shaping a mano**: scartato — GSUB/GPOS, itemizzazione per script e cluster sono una
   superficie enorme, e gli advance devono coincidono col golden al sub-punto.
3. **`swash`** (MIT OR Apache-2.0): shaping + rasterizzazione; il raster non serve e
   l'aderenza ad harfbuzz è minore di un port dichiarato completo.
4. **ICU4X segmenter / `swash` per la spezzatura**: scartati — la legge è R-03, non UAX
   #14; un classificatore leggero (o `std`) basta.
5. **Solo `std`** (`char::is_alphabetic`): valida per la fetta MVP (corpus ASCII +
   accenti italiani); resta aperta come Q1 di I-05.

## Conseguenze

- Due dipendenze dirette in `shaping`; rustybuzz è la prima dipendenza del progetto con
  albero transitive non banale (10 crate): al RED si registra `cargo tree -p shaping`
  nel report TDD e si verificano le licenze dichiarate di ciascun nodo.
- `wasmi` non entra mai nel grafo (feature mai attivata).
- Nessuna doppia copia di `ttf-parser` (major 0.25 condivisa con `fonts`).
- Costanti di taratura (`K_HYPHEN_DIVISION` = 1,85, R-03 D5) restano nel nostro codice,
  non nella libreria: la legge resta nostra, l'engine è sostituibile.

## Emendamento · 10 nov 2026 (sessione RED T10): albero al RED, clausola Unicode-3.0

Il RED di T10 (commit `88903a2`) ha eseguito la verifica prevista in «Conseguenze».
`cargo tree -p shaping`: 13 crate terzi raggiungibili, `ttf-parser` **unificata** alla
0.25.1 (una sola copia nel grafo, condivisa con `fonts`: il pin di ADR-0005 regge),
`unicode-linebreak` senza transitive. Licenze dichiarate verificate via
`cargo metadata`: tutte permissive, tranne un rilievo.

**Rilievo**: `unicode-properties` 0.1.5 — transitiva dura di rustybuzz, nessun feature
flag la esclude — dichiara `(MIT OR Apache-2.0) AND Unicode-3.0`: il crate incorpora le
tabelle dati del consorzio Unicode, che portano la **Unicode License V3**. La scelta
MIT/Apache copre il codice, non i dati incorporati: l'AND non si aggira. Letto il testo
(`LICENSE-UNICODE` nella copia del registry locale): permittiva in stile BSD — uso,
copia, modifica, merge, pubblicazione, distribuzione e vendita «without restriction»;
unica condizione il copyright/permission notice con le copie o nella documentazione
associata; nessun copyleft, nessun obbligo di rilascio sorgente; il nome «Unicode» non
si usa in pubblicità senza autorizzazione scritta.

**Fatto correlato emerso dal gate**: la stessa clausola era già presente nel grafo
risolto fin da T05, invisibile ai build: `unicode-ident` 1.0.27 (via
`zip` → `arbitrary` → `derive_arbitrary` → `proc-macro2`), dove `arbitrary` è
dipendenza di zip dietro `cfg(fuzzing)` — cfg mai attiva da noi, quindi mai compilata:
solo lock. Con `unicode-properties` la clausola entra invece per la prima volta nei
binari (dipendenza dura di rustybuzz).

**Decisione ratificata dal revisore umano (10 nov 2026, «ratifica l'accettazione»)**:
la whitelist di Sacra 9 si estende con **Unicode-3.0**, limitatamente ai dati Unicode
incorporati in crate del grafo di dipendenze (i due casi sopra). Il veto GPL/AGPL non è
toccato; questa ADR è il veicolo di registrazione previsto da Sacra 9 («approvate in
revisione e registrate con ADR»).

**Check irrigidito e reso ripetibile**: `tools/check_licenses.py` verifica le licenze
dichiarate di ogni crate terzo del resolve multi-piattaforma (superset di ogni build
reale: copre anche le dipendenze target-gated) con semantica AND corretta — ogni
congiunto dell'espressione SPDX deve essere soddisfatto dalla whitelist; è così che la
clausola Unicode viene colta, non solo i rami OR. Le espressioni con `WITH` non sono
interpretate: falliscono rumorosamente e decide l'umano. Output al RED: 34 crate terzi
nel grafo workspace, 34 ammesse, 0 respinte.
