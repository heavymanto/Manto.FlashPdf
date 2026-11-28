# ADR-0019: lopdf come parser delle immagini PDF incorporate

**Stato**: accettata in sessione (campagna weekend 28 nov 2026,
ratifica differita alla revisione di serie T31)
**Data**: 28 nov 2026
**Contesto**: serie T31 (qualità paper), micro-task T31h — le
immagini PDF incorporate nei DOCX dei paper (12 in 2512.07533v1,
3 in 2608.30231v1) sono grafici vettoriali che LibreOffice importa
come vettoriale col testo; il convertitore li rifiutava
(`png: not a PNG stream`).

## Decisione

Aggiungere la dipendenza **`lopdf` 0.47.0** al crate `pdf-out`,
con `default-features = false`, **solo per il lato lettura**:
caricare il PDF incorporato, risolvere la prima pagina (contenuto,
`/Resources`, MediaBox con ereditarietà) e attraverserne il grafo
oggetti per la copia raw dentro pdf-writer (rimappa dei
riferimenti, stream verbatim col proprio filtro). Nessun byte in
uscita è prodotto da lopdf: la scrittura resta interamente
pdf-writer 0.15 (ADR-0007).

## Motivazioni

- Il lato lettura richiede xref classico, **xref stream** e
  **object stream** (presenti entrambi nei paper reali): un
  mini-parser fatto in casa duplicherebbe ~1000 righe di codice
  maturato.
- Licenza **MIT** — whitelist Sacra 9 punto 2.
- Rust puro, MSRV 1.88 ≤ banco 1.99.1. **Censimento effettivo**
  (cargo metadata + tree, 28 nov 2026): il grafo `pdf-out` passa da
  ~13 a **62 crate**; le 60 esterne sono tutte permissive (MIT /
  Apache-2.0 / BSD / Unlicense-OR-MIT) — le due AGPL sono i nostri
  `pdf-out` e `mantoconvert-units`. lopdf porta 19 dipendenze
  dirette non-opzionali anche con `default-features = false`
  (crypto aes/cbc/ecb per i PDF cifrati, encoding_rs, nom, rand,
  rangemap, weezl LZW, brotli-decompressor, stringprep, thiserror
  e simili): l'insieme è stabile su tutte le versioni recenti
  (0.36–0.47 censite), nessuna virale.
- Confinamento: la dipendenza vive in `pdf-out` soltanto; il
  crate `engine` la usa indirettamente tramite la funzione di
  validazione `pdf_out::validate_pdf_form` (la legge L2 del
  verbale T31h).

## Alternative scartate

- **Mini-parser interno**: costo ~1 sessione aggiuntiva, rischio
  xref stream/object stream gestiti male; nessun beneficio di
  licenza (AGPL interno, MIT permissivo comunque compatibile in
  ingresso).
- **Rasterizzazione**: richiederebbe poppler lato client (fuori
  prodotto) o un rasterizzatore interno (fuori scala).
- **Rifiutare le immagini PDF** (status quo): il residuo dominante
  di 07533 resta, obiettivo campagna mancato.

## Conseguenze

- Il grafo delle dipendenze di `pdf-out` guadagna lopdf
  (`cargo tree -p pdf-out` pulito, zero transitive con i default
  disattivati).
- La superficie pubblica di `pdf-out` guadagna
  `validate_pdf_form(bytes) -> Result<(), String>` (legge L2).
- Determinismo preservato: allocazione oggetti in ordine DFS,
  nessuna data (I-07).
