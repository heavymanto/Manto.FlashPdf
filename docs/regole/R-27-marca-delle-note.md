# R-27 — Carattere della marca nelle note

> **Stato: ratificata** (24 dic 2026, delega del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici → LibreOffice 26.8.3.1 → PDF →
> `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto). Serve per: `engine` (`compose.rs`).
> Sonde: `TMP\confronto\sonde\sonda44.py`, `sonda45.py`.

## L-NOTEMARK

- Il numero in testa alla nota prende l'aspetto dagli **stili**: quello del paragrafo, poi lo stile di carattere che
  si **chiama** «footnote reference» (o «endnote reference»), con qualunque identificativo. Se manca, il numero è
  scritto come il paragrafo.
- Non conta nulla di ciò che dichiara il `w:r` del numero: né il suo stile, né apice, corpo, colore o grassetto
  (errata del 26 dicembre 2026: prima valeva lo stile della singola marca; `sonda284.py`, `sonda285.py`, `sonda286.py`).
- Nella prima riga della nota conta l'altezza **intera** di quel carattere, non quella del numero rialzato.

| Stile | Testo della nota | Passo misurato (twip) |
|---|---|---|
| Arial 11 | Arial 10 diretto | 253 (riga da 11 pt) |
| Arial 20 | Arial 10 diretto | 460 (riga da 20 pt) |
| Arial 10 (`FootnoteText`) | Arial 10 | 230 |
| marca con stile da 5 pt | Arial 10 | 230 |

Test: `notes.rs`. Caso reale: L4-094.
**Lacuna:** nel riferimento lo stesso stile vale anche per il richiamo **nel corpo**; da noi il richiamo segue il suo `w:r`.

## L-NOTEINDENT — rientri nelle note (26 dicembre 2026)

`w:firstLine` e `w:hanging` valgono nelle note come nel corpo. Il numero della nota sta all'inizio della prima riga.
Evidenza: `sonda281.py`. Documento: L4-110.

## L-NOTENUM — paragrafi numerati nelle note (26 dicembre 2026)

- I paragrafi numerati di una nota portano il loro numero, con le leggi del corpo.
- Nel primo paragrafo il numero della nota **prende il posto** del numero dell'elenco, che però conta: il paragrafo
  seguente ha «2.». Il testo comincia al rientro, o subito dopo il numero della nota se questo è più lungo.
- Le note condividono un solo conteggio, separato da quello del corpo.

Evidenza: `sonda281.py`. Documento: L4-108 (da D a C). Le note di chiusura hanno un'unica sequenza con quelle a piè di
pagina: scelta non misurata. Test: `engine/tests/notes.rs`.
