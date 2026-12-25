# R-37 — Griglia di pagina (L-GRIDBOX)

**Misura:** LibreOffice 26.8.3.1, black-box, sonda `s67` (passo 312, Times New Roman, corpo e celle).

Con `w:docGrid w:type="lines"`:

1. l'altezza naturale della riga sale al primo multiplo intero del passo;
2. il testo sta **centrato** in quello spazio, metà sopra e metà sotto, anche sulla prima riga della pagina;
3. vale anche nelle celle di tabella, con o senza `adjustLineHeightInTable`;
4. l'interlinea multipla aggiunge dopo la sua parte, calcolata sulla riga naturale;
5. con `atLeast` vale il maggiore tra il minimo e la griglia, sempre col testo centrato.

**Lacune dichiarate:** interlinea `exact` e sotto il singolo restano fuori dalla griglia; `w:snapToGrid="0"`, le righe con immagini, le tabelle annidate e le intestazioni non sono misurate.
