# ADR-0009 · Product rename: MRP → MantoConvertPdf

> English translation of [`../adr/ADR-0009-rinomina-mantoconvertpdf.md`](../adr/ADR-0009-rinomina-mantoconvertpdf.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (12 Nov 2026 — decision of the human reviewer emerged in the
T14 session and ratified via question tool; micro-task T14c executed in a RED/GREEN cycle).
**Task**: T14c (dedicated micro-task, ratified checklist: product/binary, crate
`mrp-units`, GitHub repo, root folder, documents) · **Interfaces touched**:
I-07 (Producer string), no signatures · **Evidence**: cycle `d95a953` (RED) →
`a59708a` (GREEN); scratch `TMP/rename/`

## Context

The product was called «MRP» (Manto Rust PDF): a homophone acronym of the
other project in the same family (MantoRustPad) and therefore a source of confusion in
folders, chats and documents. The reviewer decided the rename to **MantoConvertPdf**
(full name). The natural acronym «MCP» was **rejected** because of the collision with
Model Context Protocol, the dominant standard of AI tooling: an `mcp.exe`
binary and a «MCP» package would be ambiguous for humans and tools.

## Decision

| Surface | Before | After |
|---|---|---|
| Product name | MRP (Manto Rust PDF) | **MantoConvertPdf** |
| CLI binary | `mrp.exe` | **`mantoconvert.exe`** |
| Native DLL (`ffi` crate, cdylib) | `ffi.dll` (anonymous) | **`mantoconvert.dll`** (`[[lib]] name`) |
| Units crate | `mrp-units` / `mrp_units` | **`mantoconvert-units`** / `mantoconvert_units` |
| PDF Producer (I-07 Q4) | `MRP <version>` | **`MantoConvertPdf <version>`** |
| ToUnicode CMap name | `MRP-Identity-UCS` | **`MantoConvertPdf-Identity-UCS`** |
| GitHub repo | `heavymanto/Manto.RustPdf` | **`heavymanto/MantoConvertPdf`** |
| Root folder | `D:\SVILUPPO\MantoRustPdf` | **`D:\SVILUPPO\MantoConvertPdf`** |

**Scope of the document sweep** (ratified): only the **living** documents
(AGENTS.md, `DOC\`, code headers, bench tools, README). The
MRP mentions in the TDD reports, ADRs and rules remain **historical** — they are
evidence of what the name was then (Sacra 3: evidence is not rewritten).

> **Amendment · 21 Nov 2026** (public repo preparation, reviewer's
> decision): the rules of `docs\regole\` have been **polished** — the internal
> workflow references and the MRP mentions were normalized, because the rules
> are living law, not memory. The ADRs and TDD reports instead remain dated
> historical acts and keep the name of the time. The evidence was not rewritten:
> the pre-polish history lives in the git history and in the project backup
> bundle.

**Deliberately left unchanged**:

1. `tools/gen-corpus`: its strings feed the content of the frozen corpus
   («Corpus sintetico MRP — …» is author content of the documents, present in the LibreOffice
   refs): the generator must stay reproducible byte-for-byte.
2. The `mrp-testbench/*` schema strings of the bench manifests: they must continue
   to match the already generated manifests (data compatibility).
3. The `MRP0` vendor id of the OS/2 table in the font fixture: a fixed
   4-byte field, internal fixture data, not product surface (the
   accidental expansion to 16 bytes during the sweep shifted the entire OS/2 table —
   9 failed font tests — and documents why the field is not to be touched).

**Impact on the certified gates**: none. The bench gates work on the text channel,
structure and SSIM: the Producer string and the CMap name are not measured. Verified:
slow lane `--features bench` 377/0. Only the archived migration baselines
in `TMP\` diverge (byte comparisons mrp-vs-mrp already reported): expected and
harmless.

## Consequences

- The 1 Dec 2026 push and the packaging happen under the new name; the
  «MRP»/`mrp.exe` references in the historical reports are to be considered the
  names of the time.
- The DLL and the binary are named like the product: no acronym to explain.
- The `mantoconvert-units` crate keeps the full name (ratified choice): verbose
  in the `use`s, but internal to the workspace (path dependency, never published
  on crates.io).

## Errata (19 Nov 2026, micro-task T15c): family naming of the two binaries

**Status**: awaiting ratification (deferred ratification, campaign pattern).

The reviewer decided that the two side-by-side executables follow the convention of the
Manto product family (Manto.FreeDisk, Manto.RustPad): self-describing `-CLI`/`-GUI`
suffix, the pair reads as one product with two entry points.

| Surface | Before | After |
|---|---|---|
| CLI binary (`[[bin]]` of the `cli` crate) | `mantoconvert.exe` | **`MantoConvertPdf-CLI.exe`** |
| GUI binary (`[[bin]]` of the `gui` crate) | `MantoConvertPdf.exe` | **`MantoConvertPdf-GUI.exe`** |
| clap command name, stderr prefixes, usage/help strings | `mantoconvert` | **`MantoConvertPdf-CLI`** |

**Deliberately immutable** (extension of the list above):

4. The `mantoconvert.dll` of the `ffi` crate (invariant of this ADR): the rename
   concerns the two executables; the residual DLL-vs-exe incoherence is flagged to
   the reviewer for a decision at packaging.
5. The `mantoconvert_pages` label of the pages-L3 report: the `fixgen_t11_l3.py`
   parser depends on that format (data compatibility, like the `mrp-testbench` schemas).
6. The product strings **internal** to the GUI (window title, dialog
   captions: «MantoConvertPdf»): that is the product name, not the binary name.

**Impact on the certified gates**: none at the semantic level — the channel is
bytes/SSIM/text, not the binary file names — but the two gates that invoke the exe by
name were **re-run** with the new binary: raster-L3 PASSED 3/23/0
(frozen classes untouched), L4 parity PASS 15/15 + merged. The
`mantoconvert-units` crate and the DLL do not appear in the graph of either renamed binary
beyond what already was.
