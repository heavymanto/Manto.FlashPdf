# ADR-0003 · Dipendenze esterne di `ooxml-pkg`: zip e quick-xml

**Stato**: proposto (9 nov 2026) — ratifica del revisore umano attesa a fine sessione, come da prassi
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
- Da ratificare col revisore: (a) le due dipendenze e versioni; (b) la mancata adozione di zip 9 e
  la questione toolchain locale (mingw/MSVC) che la motivano.
