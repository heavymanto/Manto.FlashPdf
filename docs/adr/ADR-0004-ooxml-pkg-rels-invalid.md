# ADR-0004 · `PkgError::RelsInvalid(String)` — errore tipizzato per `.rels` illeggibili

**Stato**: proposto (9 nov 2026) — ratifica del revisore umano attesa a fine sessione
**Task**: T05 · **Interfaccia**: estende I-01 (`DOC/Interfacce/I-01-ooxml-pkg.md`, approvata)

## Contesto

I-01 affida a `ooxml-pkg` il parsing delle parti `.rels` (`relationships()`). L'insieme
errori approvato con I-01 copre: contenitore non ZIP, content types mancanti/illeggibili,
parte mancante, relazione con target interno rotto, limiti anti zip bomb, cifratura,
compressione non supportata, I/O. **Non copre** il caso «una parte `.rels` esiste ma il suo
XML è malformato»: un caso reale per input corrotti o ostili.

`Package` valida le relazioni **all'apertura** (I-01: `RelationshipBroken` per target
interni assenti): il parsing avviene quindi dentro `open`/`from_bytes` e un `.rels`
malformato deve produrre un errore tipizzato, non un panic né un troncamento silenzioso.

## Decisione

Aggiungere a `PkgError` (già `#[non_exhaustive]`) la variante:

```rust
/// A relationships part (`.rels`) is present but unreadable or
/// malformed (message names the part).
RelsInvalid(String),
```

Display: `invalid relationships part '<name>': <detail>`.

## Alternative considerate

1. **Riusare `ContentTypesInvalid`** («presente ma illeggibile/incoerente»): scartata — il
   nome della variante parla solo di `[Content_Types].xml`; estenderne la semantica
   nasconderebbe il problema invece di risolverlo.
2. **Tollerare il `.rels` malformato** (trattarlo come assente): scartata — è un
   aggiustamento implicito di un pacchetto rotto, che I-01 vieta («Riparazione di
   pacchetti rotti → errore tipizzato»).
3. **Mappare su `NotAZip`**: scartata — il contenitore è valido; è una parte a essere
   illeggibile.

## Conseguenze

- `PkgError` cresce di una variante: per i consumer esterni è una variazione
  backward-compatible grazie a `#[non_exhaustive]` (i match esistenti hanno già il
  braccio wildcard). `docx-model` e `engine` non esistono ancora: costo zero oggi.
- Il documento I-01 resta di proprietà del revisore: alla ratifica sarà lui ad aggiornare
  la sezione «Errori» (o a respingere la variante, nel qual caso la rimappatura è
  meccanica).
- Da ratificare insieme ad ADR-0003 nella stessa sessione di revisione.
