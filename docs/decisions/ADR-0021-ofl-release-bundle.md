# ADR-0021 — The guaranteed OFL bundle in the release package

> English translation of [`../adr/ADR-0021-bundle-ofl-rilascio.md`](../adr/ADR-0021-bundle-ofl-rilascio.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (ratified by the reviewer on 7 Dec 2026, order
"proceed to the formal acts" — full OFL 1.1 text added to the
package in `assets/fonts/OFL.txt`) ·
**Date**: 6 Dec 2026 · **Relations**: R-10 (font cascade, D9 — pinning
deferred "to packaging", now due), ADR-0018 (OpenSymbol bundle,
same mechanism), ADR-0016 (product's AGPL-3.0-only license)

## Context

The R-10 architecture ratifies the font cascade "configured folder →
system fonts → **guaranteed OFL bundle (Carlito/Caladea/Liberation)
distributed with the product**", with the bundle versions pinned to
the bench's versions "with an ADR at T09 (R-10)". The pinning was
deferred to the packaging moment; the mechanism
(`FontStoreConfig::bundle_dir`, lowest precedence in the cascade)
has been active since T09 and wired by default since ADR-0018
(T31a), but the bundle contained only OpenSymbol.
The v0.9.3 release is the due moment: without a bundle, on a
machine without the right fonts the engine would fall back to
surrogate families with different metrics, losing the certified
parity.

## Decision

1. **The release bundle contains the three OFL families** in
   addition to OpenSymbol (ADR-0018), each in the four R/B/I/BI
   faces — 20 files, 9.71 MiB total, byte-identical copies of the
   files installed on the bench (`C:\Windows\Fonts`), that is
   **the exact versions the quality gates ran on**
   (R-10 D9: "pinned to the bench's versions"):

   | Family | Version | Role in the R-10 cascade |
   |---|---|---|
   | Carlito | 1.103 | Calibri metrics; **deterministic LastResort** (D6) |
   | Caladea | 1.002 | Cambria metrics (major theme) |
   | Liberation Sans/Serif/Mono | 2.1.5 | Arial/Times New Roman/Courier New metrics |

   The sha256 of every file is recorded in
   `assets\fonts\THIRD-PARTY-NOTICES.md`. **Liberation Sans Narrow
   is excluded** (zero selections in the bench census; a condensed
   family outside the R-10 scope).

2. **No code changes**: the bundle directory scan is
   content-agnostic (T09); on the bench the system families always
   win (precedence), so **the gates remain byte-immune by
   construction** — the bundle serves only machines lacking the
   fonts.

3. **Licensing** (Sacred 9, assets like ADR-0018): the three
   families are distributed under the **SIL Open Font License 1.1**
   (Carlito © tyPoland Łukasz Dziedzic, Caladea © Huerta Tipográfica,
   Liberation © Google Inc.). The OFL is file-level, it does not
   infect the AGPL-3.0-only product (Larger Work). Obligations:
   copyright, version and sha256 per file in
   `THIRD-PARTY-NOTICES.md` (done); the full text of the OFL 1.1
   lives in `assets/fonts/OFL.txt` (canonical source
   openfontlicense.org, added with the 7 Dec 2026 ratification)
   and travels in the package with the `fonts\` folder.

4. **Packaging**: the release workflow copies `assets\fonts\` to
   `fonts\` next to the executables in the zip (patch to
   `.github/workflows/release.yml`).

## Consequences

- The release zip grows by ~9.7 MiB.
- The bench keeps measuring the same cascade (system-first): the
  certified gates do not change.
- A future update of the bench's fonts requires a new pinning
  (a new ADR or an amendment) with a re-run of the gates.
