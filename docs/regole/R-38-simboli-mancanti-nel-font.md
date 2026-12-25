# R-38 — Simboli che il font non possiede

> **Stato: ratificata** (delega permanente del committente del 24 dic 2026) · 25 dic 2026 — derivata in
> black-box (DOCX sintetici → LibreOffice → PDF → misura; nessun sorgente LibreOffice letto né tradotto).
> Sonda: `TMP\confronto\sonde\sonda75.py` (80 simboli, 7 font di partenza). Test: `symbol_fallback.rs`.

## L-SYMFALL

Se il font del testo non ha il simbolo richiesto, il simbolo viene dal **primo** font di questa scala che lo possiede:

1. Segoe UI
2. OpenSymbol (incluso nel prodotto)
3. Microsoft YaHei
4. Lucida Sans Unicode
5. Yu Gothic UI
6. Javanese Text
7. MS Gothic
8. Segoe UI Emoji
9. Segoe UI Symbol

- Un solo ordine spiega tutte le scelte misurate con Arial.
- Corpo, grassetto e corsivo restano quelli del testo.
- **L'altezza della riga non cambia**: vale sempre il font del testo, anche se la riga contiene solo il simbolo.
- Un font della scala non installato si salta. Se nessuno possiede il simbolo, resta il font del testo.

La legge vale per i blocchi misurati: U+2070–U+2BFF, U+3300–U+33FF e U+FFFD. Vale anche per i simboli degli elenchi.

Casi reali: L4-093 (88 caselle ☐ sparite), L4-106 (✓), L4-090 (◻ negli elenchi).

## Scarti noti

- Con un font di partenza assente, «㎡» viene da MS UI Gothic e «♪» da Segoe UI Variable.
- Gli emoji oltre U+FFFF non sono stati misurati.
