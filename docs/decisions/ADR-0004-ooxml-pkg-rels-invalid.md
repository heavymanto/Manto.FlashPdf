# ADR-0004 · `PkgError::RelsInvalid(String)` — typed error for unreadable `.rels`

> English translation of [`../adr/ADR-0004-ooxml-pkg-rels-invalid.md`](../adr/ADR-0004-ooxml-pkg-rels-invalid.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: **ratified by the human reviewer** · 10 Nov 2026
**Task**: T05 · **Interface**: extends I-01 (`DOC/Interfacce/I-01-ooxml-pkg.md`, approved)

## Context

I-01 entrusts `ooxml-pkg` with parsing the `.rels` parts (`relationships()`). The error set
approved with I-01 covers: non-ZIP container, missing/unreadable content types,
missing part, relationship with a broken internal target, anti zip-bomb limits, encryption,
unsupported compression, I/O. It does **not** cover the case «a `.rels` part exists but its
XML is malformed»: a real case for corrupt or hostile input.

`Package` validates the relationships **at open time** (I-01: `RelationshipBroken` for missing
internal targets): parsing therefore happens inside `open`/`from_bytes` and a malformed
`.rels` must produce a typed error, not a panic nor a silent truncation.

## Decision

Add to `PkgError` (already `#[non_exhaustive]`) the variant:

```rust
/// A relationships part (`.rels`) is present but unreadable or
/// malformed (message names the part).
RelsInvalid(String),
```

Display: `invalid relationships part '<name>': <detail>`.

## Alternatives considered

1. **Reuse `ContentTypesInvalid`** («present but unreadable/incoherent»): rejected — the
   variant's name speaks only of `[Content_Types].xml`; extending its semantics
   would hide the problem instead of solving it.
2. **Tolerate the malformed `.rels`** (treat it as absent): rejected — that is an
   implicit repair of a broken package, which I-01 forbids («Repair of broken
   packages → typed error»).
3. **Map to `NotAZip`**: rejected — the container is valid; it is a part that is
   unreadable.

## Consequences

- `PkgError` grows by one variant: for external consumers it is a
  backward-compatible change thanks to `#[non_exhaustive]` (existing matches already have the
  wildcard arm). `docx-model` and `engine` do not exist yet: zero cost today.
- The I-01 document remains the reviewer's property: at ratification it will be he who updates
  the «Errors» section (or rejects the variant, in which case the remapping is
  mechanical).
- To be ratified together with ADR-0003 in the same review session.
