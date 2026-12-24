# R-27 — Carattere della marca nelle note

> **Stato: ratificata** (24 dic 2026, delega del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici → LibreOffice 26.8.3.1 → PDF →
> `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto). Serve per: `engine` (`compose.rs`).
> Sonde: `TMP\confronto\sonde\sonda44.py`, `sonda45.py`.

## L-NOTEMARK

- Il numero in testa alla nota prende carattere e corpo dagli **stili** (paragrafo, poi stile di carattere
  della marca): quelli scritti direttamente sul suo `w:r` non contano.
- Nella prima riga della nota conta l'altezza **intera** di quel carattere, non quella del numero rialzato.

| Stile | Testo della nota | Passo misurato (twip) |
|---|---|---|
| Arial 11 | Arial 10 diretto | 253 (riga da 11 pt) |
| Arial 20 | Arial 10 diretto | 460 (riga da 20 pt) |
| Arial 10 (`FootnoteText`) | Arial 10 | 230 |
| marca con stile da 5 pt | Arial 10 | 230 |

Test: `notes.rs`. Caso reale: L4-094.
