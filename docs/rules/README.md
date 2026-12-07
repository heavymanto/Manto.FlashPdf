# docs/rules - how LibreOffice behaves, in black and white

> English translation of [`../regole/README.md`](../regole/README.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

One law per file (`R-xx-<slug>.md`): what LibreOffice does, under which condition, and how this project reimplements it. Every rule was deduced **black-box** — input documents, rendered output PDFs, measurements — never by reading or translating the LibreOffice source:

**observed LibreOffice behavior → measurement → rule here → from-scratch implementation in Rust**

No LibreOffice code enters this repository. The rules were derived against version 26.2.6.3 as the golden master, invoked headless with a dedicated profile; the typical measurement channel is `pdftotext -bbox` (poppler 25.07.0) on the PDFs of both sides. A ratified rule changes only through an ADR ([`../decisions/`](../decisions/)).
