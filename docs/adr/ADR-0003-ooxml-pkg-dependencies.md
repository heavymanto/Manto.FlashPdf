# ADR-0003 · Dipendenze esterne di `ooxml-pkg`: zip e quick-xml

**Stato**: **ratificata dal revisore umano** · 10 nov 2026 — originale (T05), estensione T07/T08 e nota T09 ratificate insieme in sessione, come raccomandato
**Task**: T05 · **Interfaccia**: I-01 (`DOC/Interfacce/I-01-ooxml-pkg.md`, approvata)

## Contesto

`ooxml-pkg` (I-01) deve aprire pacchetti OOXML: contenitore ZIP in lettura, parsing di
`[Content_Types].xml` e dei `*.rels` (XML di piccole dimensioni). Serve quindi una libreria ZIP e un
parser XML pull-based. La Sacra 9 ammette solo dipendenze con licenza permissiva (MIT, Apache 2.0,
BSD, Zlib, MPL), registrate con ADR e approvate in revisione.

## Decisione

| Crate | Versione (Cargo.lock) | Licenza | Uso | Feature |
|---|---|---|---|---|
| `zip` | 2.6.1 | MIT | Lettura del contenitore ZIP: indice delle parti, dimensioni dichiarate, decompressione | `deflate-miniz` (default-features disattivate: niente cifratura AES, bzip2, zstd, timestamp) |
| `quick-xml` | 0.42.0 | MIT | Parser pull di `[Content_Types].xml` e `*.rels` | default (nessuna) |

- Versioni pinnate dal `Cargo.lock` committato (ADR-0002: lock nel repo).
- Scrittura di ZIP nei **test L1** (`ZipWriter`): stessa dipendenza `zip`, nessuna aggiunta.
- Albero verificato con `cargo tree -p ooxml-pkg`: nessuna dipendenza transitiva copyleft o
  windows-specifica sul banco (flate2 → miniz_oxide, tutto Rust puro).

## Alternative considerate

1. **`zip` 9.4.2** (ultima major, nov 2026): scartata. Su Windows dichiara dipendenze
   **incondizionate** `windows-sys` e `getrandom`; i loro build script invocano `dlltool`/`as` di un
   mingw completo, assente dal toolchain GNU locale del banco (`stable-x86_64-pc-windows-gnu` con
   solo self-contained: `dlltool.exe` c'è, `as.exe` no → build fallita). L'upgrade è a rischio
   funzionale nullo (API sostanzialmente invariate) e va rivalutato quando il revisore deciderà il
   toolchain locale (mingw completo via winget, oppure MSVC + Build Tools). La CI (ubuntu) non è
   interessata: la choice è vincolata solo dal banco.
2. **Parsing XML a mano** (nessuna dipendenza): scartato — i `.rels` sono XML con namespace e
   escaping; un parser a mano sarebbe una superficie di bug gratuita contro uno standard.
3. **`serde` + `quick-xml` serde**: scartato per ora — il formato è piccolo e eterogeneo; il
   pull parser diretto è più esplicito e non aggiunge dipendenze.

## Conseguenze

- Due dipendenze MIT dirette; l'albero transitorio resta 100% permissivo.
- Il comportamento «entry cifrata» e «compressione non supportata» di zip 2.6 viene mappato su
  `PkgError::Encrypted` / `UnsupportedCompression` (match sulla costante `PASSWORD_REQUIRED` e
  controllo esplicito di `CompressionMethod` all'apertura).
- Ratificato col revisore il 10 nov 2026: (a) le due dipendenze e versioni; (b) la mancata adozione di zip 9 e
  la questione toolchain locale (mingw/MSVC) che la motivano.

## Estensione T07/T08 — stessi crate, nuovi consumatori (9 nov 2026)

**Stato**: **ratificata** · 10 nov 2026, insieme al resto dell'ADR.

A partire da T07 (`docx-model`) e T08 (`docx-styles`) le stesse due dipendenze servono anche fuori
da `ooxml-pkg`. Nessuna versione nuova, nessun nuovo albero: si estende il perimetro dell'ADR.

| Crate | Versione (Cargo.lock) | Perimetro esteso | Uso |
|---|---|---|---|
| `quick-xml` | 0.42.0 | dipendenza anche di `docx-model` (T07) e `docx-styles` (T08) | Parser pull di `word/document.xml`, `word/styles.xml` e `word/theme/theme1.xml`: stesso pattern di scansione (limite profondità 256, errori tipizzati con posizione byte) |
| `zip` | 2.6.1 | **dev-dependency** di `docx-model` (T07) e `docx-styles` (T08) | Fixture L1 in-memory: pacchetti docx completi costruiti da `ZipWriter` senza toccare il disco |

- Stesso pin del `Cargo.lock` committato: una sola versione di ciascun crate nel grafo del workspace.
- Licenze invariate (MIT/MIT), albero transitorio invariato (nessun binary nuovo).
- Scelta di coerenza: i tre parser (ooxml-pkg, docx-model, docx-styles) condividono **la semantica**
  di scansione quick-xml 0.42 (convenzioni I-02: `element.name().as_ref() → &str`,
  `attribute.normalized_value(version)`, `buffer_position() → u64`), non il codice: ogni crate ha il
  proprio scanner privato, dimensionato sulla parte che legge (clean-room e modularità, Sacra 1/8).
- `docx-styles` legge le parti già aperte da `ooxml-pkg` (`styles_part`, `theme_part`,
  `document_part`): la dipendenza diretta è solo quick-xml, più `mrp-units`/`docx-model` interni.
- Contenuto approvato in sessione (I-03 Q4, 9 nov 2026); il presente testo ne è la formalizzazione.
- **Nota T09 (10 nov 2026, ratificata in sessione)**: anche la lane `bench` del crate `fonts` usa
  crate interne del workspace (`ooxml-pkg`, `docx-model`, `docx-styles`) come dev-dependencies dietro
  la feature `bench` (solo lato test, cfg-gate). Nessuna dipendenza esterna nuova: l'unica dipendenza
  esterna di `fonts` resta ttf-parser (ADR-0005). L'estensione governa dunque anche le
  dev-dependencies **interne** delle lane di test dei crate, oltre alle due dipendenze esterne.
