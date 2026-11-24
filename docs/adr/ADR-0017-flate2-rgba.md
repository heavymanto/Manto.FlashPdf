# ADR-0017 — `flate2` per l'inflate RGBA e il deflate dei piani splittati

**Stato**: proposta (24 nov 2026, serie DOCK-ADV / T28e — ratifica
differita alla revisione di serie T28).
**Task**: T28e (SMask RGBA) — **Interfaccia**: emendamento I-07
(`RenderImagePixels`, ratifica differita) — **Evidenza**:
`TMP\t28\t28e\passo0\` (verbale, censimento colortype, censimento
alpha dei media DOCK-ADV).

## Contesto

T19 ha portato le immagini inline col passthrough verbatim
dell'IDAT: i PNG RGB (colortype 2) del corpus e della campagna sono
esattamente stream zlib RFC-1950 che un PDF `/FlateDecode` con i
predittori PNG consuma così come sono — zero decodifica, zero
dipendenze. I tre atti DOCK-ADV (`SAMPLES\DOCK-ADV`) rompono
quell'assunto: i 9 media sono tutti **colortype 6** (RGBA,
`census-colortype.txt`), fuori vocabolario → rifiuto onesto
`png: color type 6` a ogni intestazione.

T28e (leggi L1–L7 del verbale) porta l'RGBA nel vocabolario:
l'IDAT va **inflato** (engine, `image.rs`), i cinque filtri di riga
PNG va**no** unfilterati, e i piani (righe RGB + piano alpha) vanno
ri-**deflati** in `pdf-out` come stream propri (XObject DeviceRGB +
`/SMask` DeviceGray, niente predittori).

Serve quindi uno zlib deflate/inflate in due punti: `engine`
(decode) e `pdf-out` (emissione).

## Decisione

**`flate2` 1.1** (feature default = `rust_backend`):

- diretta su `engine` — l'inflate dell'IDAT RGBA (`ZlibDecoder` in
  `decode_rgba`);
- diretta su `pdf-out` — il deflate deterministico dei piani
  splittati (`ZlibEncoder` a livello fisso default 6 in `render.rs`).

### Perché flate2

- **È già nell'albero**: `zip` 2.6.1 (ooxml-pkg, ADR-0003) la usa
  da sempre — `cargo tree -i flate2` la mostra già invertibile su
  `engine`/`pdf-out`/`zip` prima di questa decisione. **Zero crate
  nuove nel grafo**, solo due spigoli diretti in più.
- **Backend rust puro**: feature default `rust_backend` =
  `miniz_oxide` 0.9.1, MIT OR Apache-2.0 OR Zlib — niente linkage
  zlib di sistema (il toolchain gnu del banco resta sereno).
- **Determinismo**: encoder a livello fisso → stessi byte in input,
  stessi byte in output. La parità merge del batch (gate 82/82) e i
  test di determinismo pinnano la proprietà.
- **Il passthrough T19 non cambia**: il colortype 2 continua a non
  toccare flate2 (l'IDAT viaggia verbatim); la dipendenza vive solo
  sul ramo nuovo.

### Licenza (Sacra 9)

`flate2` 1.1.11: **MIT OR Apache-2.0** — whitelist.
`miniz_oxide` 0.9.1: **MIT OR Apache-2.0 OR Zlib** — whitelist
(stessa triade già registrata per `zip` in ADR-0003).
Nessuna transitive nuova (`miniz_oxide` era già presente via `zip`;
`adler2` non compare: miniz 0.9 non la richiede — verificato
`cargo tree -p pdf-out`).

## Conseguenze

- L'emissione dei piani splittati è compressa (FlateDecode
  livello 6): i PDF con immagini RGBA restano di dimensione
  ragionevole (i piani grezzi del banner 2183×341 sarebbero ~3 MB).
- L'inflate engine-side è esposto alla decompressione di input
  ostili: la guardia anti-bomba L2 (`MAX_DECODED_BYTES` = 512 MiB
  sull'attesa `H·(1+W·4)` dall'IHDR, **prima** di allocare)
  protegge il confine; il rifiuto è onesto e tipizzato
  (`png: image data too large`), mai panic.
- Chi legge `RenderImagePixels::SplitPlanes` vede piani **grezzi**:
  la compressione resta un dettaglio di emissione di `pdf-out`
  (l'interfaccia I-07 non impegna il formato dei byte sul filo).
