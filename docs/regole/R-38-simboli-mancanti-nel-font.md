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

La legge vale anche per i simboli degli elenchi.

Casi reali: L4-093 (88 caselle ☐ sparite), L4-106 (✓), L4-090 (◻ negli elenchi).

## L-GLYPHFALL — anche le lettere

Sonda `sonda76.py` (107 caratteri di 20 scritture, 4 font di partenza). La stessa scala serve ogni carattere mancante, non solo i simboli. Dopo i nove font si aggiungono, per le scritture che quelli non coprono:

- coreano: Malgun Gothic Semilight, poi Malgun Gothic
- etiope: Ebrima
- khmer, lao: Leelawadee UI
- birmano: Myanmar Text
- scritture indiane: Nirmala UI

Cinese e giapponese vengono da Microsoft YaHei, gli emoji da Segoe UI Emoji, il georgiano da Segoe UI.
Arabo, ebraico, thai e scritture indiane tengono la scala propria (`CTL_FALLBACK_LADDER`): questi font vi si aggiungono solo in coda.
Un font simbolico (Wingdings) possiede il carattere U+00xx anche se lo tiene solo in U+F0xx: in quel caso non si cerca altrove (L4-080).
Restano fuori i caratteri invisibili e l'area a uso privato.

## Scarti noti

- Con un font di partenza assente, «㎡» viene da MS UI Gothic e «♪» da Segoe UI Variable.
- Tra testo latino e testo cinese o giapponese LibreOffice aggiunge il 20% del corpo per lato: non riprodotto.
- LibreOffice disegna gli emoji a colori, noi in nero.
- Per thai e hindi LibreOffice preferisce Microsoft Sans Serif e Nirmala UI, noi Tahoma e Arial Unicode MS.

## L-SYMFALL sulle righe spezzate

Sonda `sonda679.py`, dal caso L1-11 (Open Sans reso con OpenSymbol, lettere prese da Segoe UI).

L'altezza del font del testo vale **su ogni riga** che i caratteri in prestito raggiungono, non solo sulla prima. Prima della correzione una riga fatta di caratteri in prestito e spazi finiva sopra la precedente.

Lacune: con `OpenSymbol` nominato direttamente nel documento l'ascendente misurato è 8,3 pt a corpo 12 invece di 10,1; il font di ☑ e ☒ dentro una frase cambia con i caratteri vicini (MS Gothic o OpenSymbol), noi scegliamo sempre lo stesso.
