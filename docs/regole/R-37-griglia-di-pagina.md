# R-37 — Griglia di pagina (L-GRIDBOX)

**Misura:** LibreOffice 26.8.3.1, black-box, sonda `s67` (passo 312, Times New Roman, corpo e celle).

Con `w:docGrid w:type="lines"`:

1. l'altezza naturale della riga sale al primo multiplo intero del passo;
2. il testo sta **centrato** in quello spazio, metà sopra e metà sotto, anche sulla prima riga della pagina;
3. vale anche nelle celle di tabella, con o senza `adjustLineHeightInTable`;
4. l'interlinea multipla aggiunge dopo la sua parte, calcolata sulla riga naturale;
5. con `atLeast` vale il maggiore tra il minimo e la griglia, sempre col testo centrato.

**Lacune dichiarate:** interlinea `exact` e sotto il singolo restano fuori dalla griglia; `w:snapToGrid="0"`, le righe con immagini, le tabelle annidate e le intestazioni non sono misurate.

## Il twip dispari (26 dicembre 2026)

Lo spazio libero della cella di griglia si divide in twip interi e quello dispari va **sotto** la riga (`sonda271.py`, 24 righe
di tabella per tre caratteri). Caso reale: L2-034. Test: `engine/tests/doc_grid.rs`.

**Lacuna:** in una cella di tabella un paragrafo **vuoto** più alto del passo occupa una sola cella di griglia; noi gliene diamo due.
