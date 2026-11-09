# ADR-0005 · Dipendenza esterna di `fonts`: ttf-parser

**Stato**: accettata (9 nov 2026, sessione T09 passo 0) — ratificata dal revisore umano
insieme a R-10 e I-04, come proposto.
**Task**: T09 · **Interfaccia**: I-04 (`DOC/Interfacce/I-04-fonts.md`, approvata) ·
**Regola**: R-10 (ratificata)

## Contesto

Il crate `fonts` (I-04) deve leggere dai file TTF/OTF/TTC delle sorgenti della cascata
(R-10): name table (identità della famiglia), metriche verticali (`hhea`, `OS/2`), flag
di stile della faccia (`fsSelection`, `macStyle`) — e consegnare i byte allo shaping
(T10) e all'incorporamento (T12). L'evidenza del banco rende il parsing non
facoltativo: il registro Windows registra `cambria.ttc` come «Cambria & Cambria Math
(TrueType)», quindi **il nome famiglia va letto dalla name table del file**, non dal
registro né dal nome file (R-10 §7.3). La Sacra 9 ammette solo dipendenze con licenza
permissiva (MIT, Apache 2.0, BSD, Zlib, MPL), registrate con ADR e approvate in
revisione.

## Decisione

| Crate | Versione | Licenza | Uso | Feature |
|---|---|---|---|---|
| `ttf-parser` | 0.25.1 (pin: `Cargo.lock` committato, ADR-0002) | MIT OR Apache-2.0 (entrambe in whitelist) | Name table (nameID 1/16/2/17), `head` (unitsPerEm, macStyle), `hhea`/`OS/2` (metriche verticali, fsSelection, sCapHeight), `Face::parse(&bytes, index)` per le facce dei TTC | `default-features = false`, `features = ["std", "opentype-layout", "variable-fonts"]` |

- Repo: `harfbuzz/ttf-parser`. Puro Rust, **zero dipendenze transitive**, parsing senza
  allocazioni; `no_std` opzionale (non usato). 134 M+ download totali.
- `opentype-layout` non serve a T09 (GSUB/GPOS) ma non lo si disattiva: T10 (rustybuzz)
  lo richiederà e l'unificazione delle feature nel grafo lo riattiverebbe comunque —
  meglio dichiararlo.
- `variable-fonts` serve a indicizzare senza errori i variable font presenti nelle
  cartelle di sistema; nessuna istanziazione in MVP.
- `glyph-names` e `apple-layout` restano fuori: non servono.
- Licenza verificata su crates.io il 9 nov 2026: campo `license = "MIT OR Apache-2.0"`
  (pubblicata dall'utente sotto entrambe, si rispetta una a scelta — entrambe ammesse
  dalla Sacra 9).

## Alternative considerate

1. **Parsing a mano** (name/OS/2/hhea/head sono tabelle semplici): scartato con la
   stessa logica dell'ADR-0003 per l'XML: collezioni TTC (offset table), stringhe
   UTF-16BE con nameID multipli, versioni 0–5 di OS/2, big-endian ovunque — superficie
   di bug gratuita contro uno standard. E il formato servirà comunque a T10/T12: il
   confine conviene tagliarlo una volta sola, su una libreria già collaudata.
2. **`ab_glyph`** (MIT OR Apache-2.0): parser + rasterizzatore; il raster non serve
   (il PDF porta i glifi, rasterizza il viewer) e l'API è orientata al disegno, non
   all'introspezione delle tabelle.
3. **`skrifa`/`read-fonts`** (fontations, Google; Apache-2.0/MIT): stack moderno e
   completo, ma pensato all'analisi sistematica; porta con sé `font-types` e albero più
   grande per esigenze che non abbiamo.
4. **`font-kit`**: scartato — legato a fontconfig/FreeType con dipendenze di sistema
   native, fuori perimetro e fuori whitelist di fatto.

## Conseguenze

- Una dipendenza diretta in `fonts`; **zero nuove dipendenze transitive** (da verificare
  con `cargo tree -p fonts` al RED, come da prassi ADR-0003).
- Allineamento futuro: `rustybuzz` (candidato T10, ADR propria quando sarà il momento)
  è costruito su ttf-parser — la scelta anticipa lo stack di shaping e l'unificazione
  delle feature non sarà una sorpresa.
- Il crate non tocca il filesystem con ttf-parser: i byte li porta `FontStore` (I-04);
  `ttf-parser` lavora solo su slice in memoria (nessun dato fuori processo).
- Ratificato dal revisore (9 nov 2026): crate, versione, feature set e la motivazione
  name-table (evidenza `cambria.ttc`), come proposto.
