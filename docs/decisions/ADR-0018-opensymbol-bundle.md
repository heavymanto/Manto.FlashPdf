# ADR-0018 — OpenSymbol in the product bundle

> English translation of [`../adr/ADR-0018-opensymbol-bundle.md`](../adr/ADR-0018-opensymbol-bundle.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: proposed (ratification deferred to the T31 series review) ·
**Date**: 28 Nov 2026 · **Relations**: R-10 (font cascade), R-16 L1-bis
(math fallback, T30b), ADR-0016 (product's AGPL-3.0-only license)

## Context

The OpenSymbol fallback (R-16 L1-bis, T30b) renders the math
characters that the two L1 faces do not cover (`∈∥⋅⊂∀⇒∫∑…`): on
scientific papers that is over 5000 glyphs per document. The face
however resolves **only** from the system cascade: the bench works
thanks to a per-user copy installed by hand (act T30b), but on a
virgin machine — the end user without LibreOffice — those symbols
remain transparent. The `FontStoreConfig::bundle_dir` mechanism
(lowest precedence in the R-10 §4.1 cascade) had existed since T09
but no production point set it.

## Decision

1. **The product distributes OpenSymbol** in `fonts\OpenSymbol.ttf`
   next to the executables (package layout: CLI, GUI and DLL).
   File: byte-identical copy of `opens___.ttf` as shipped by TDF with
   LibreOffice 26.2.6.3 (the bench's golden master), 207 992 bytes,
   `sha256 F543E6E2D7275557A839A164941C0A86E5F2C3F2A0042BFC434C88C6DDE9E140`,
   font version 102.13. The asset lives in the repo at
   `GIT\assets\fonts\OpenSymbol.ttf`.

2. **The production default binds the directory**: `EngineOptions::
   default` sets `bundle_dir = fonts::default_bundle_dir()` — the
   `fonts\` subdirectory next to the current executable, if it exists
   (`fonts::bundle_dir_under`). Lowest precedence: a family installed
   on the machine always wins; without the directory the cascade is
   identical to the pre-bundle one.

3. **Licensing** (Sacred 9): OpenSymbol is part of the LibreOffice
   core repo (`extras/source/truetype/symbol/`), whose official TDF
   site declares "LibreOffice is made available subject to the terms
   of the **Mozilla Public License v2.0**"; the file carries no
   divergent license headers (name table without nameID 13/14).
   **MPL is in the whitelist** of par. 9.2. Obligations satisfied by
   `GIT\assets\fonts\THIRD-PARTY-NOTICES.md` (copied into the
   package): MPL-2.0 Exhibit A notice, copyright Sun
   Microsystems/contributors, indication of the canonical source
   (`OpenSymbol.sfd` in the LibreOffice repo, the source of the
   distributed binary forms). The license is file-level: it does not
   infect the AGPL-3.0-only product (Larger Work, MPL §3.3).

4. **Native DLL**: `current_exe()` is the **host's** executable: the
   consumer of the DLL that wants the bundle must have `fonts\`
   next to its own executable (documented in the notice's note;
   explicit configuration via `extra_dirs` for different layouts).

## Consequences

- The virgin machine renders the papers' math symbols without
  LibreOffice installed (closes the gap declared in T30b).
- The bench now measures the **product configuration**: `fonts\`
  bundle next to both exes (release and debug), the T30b per-user
  copy removed (a virgin-machine simulation, a documented reversible
  act).
- T30b determinism unchanged: the fallback font registers in the
  PDF only when a fallback atom exists; the expected corpus
  byte-identity unchanged (same font bytes, only the System→Bundle
  origin changes, which does not enter the PDF).
- The OFL bundle pinning (Carlito/Caladea/Liberation, deferred from
  T09 to packaging) remains deferred: this ADR covers OpenSymbol
  only.
