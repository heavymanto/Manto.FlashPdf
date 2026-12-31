# R-37 — Griglia di pagina (L-GRIDBOX)

**Misura:** LibreOffice 26.8.3.1, black-box, sonda `s67` (passo 312, Times New Roman, corpo e celle).

Con `w:docGrid w:type="lines"`:

1. l'altezza naturale della riga sale al primo multiplo intero del passo;
2. il testo sta **centrato** in quello spazio, metà sopra e metà sotto, anche sulla prima riga della pagina;
3. vale anche nelle celle di tabella, con o senza `adjustLineHeightInTable`;
4. l'interlinea multipla aggiunge dopo la sua parte, calcolata sulla riga naturale (vale solo dopo l'**ultima** riga del
   paragrafo: vedi la rettifica del 31 dicembre);
5. con `atLeast` vale il maggiore tra il minimo e la griglia, sempre col testo centrato.

**Lacune dichiarate:** le tabelle annidate non sono misurate.

## Il twip dispari (26 dicembre 2026)

Lo spazio libero della cella di griglia si divide in twip interi e quello dispari va **sotto** la riga (`sonda271.py`, 24 righe
di tabella per tre caratteri). Caso reale: L2-034. Test: `engine/tests/doc_grid.rs`.

**Lacuna:** in una cella di tabella un paragrafo **vuoto** più alto del passo occupa una sola cella di griglia; noi gliene diamo due.

## Righe con immagini (28 dicembre 2026, LibreOffice 26.2.7.3)

Una riga che **comincia** con un'immagine in linea occupa celle intere come le altre, ma l'immagine sta **in cima**: lo spazio
libero va tutto sotto, anche col testo accanto. L'interlinea multipla aggiunge dopo la sua parte. Con `atLeast` più alto della
riga il minimo sale anch'esso a celle intere, e solo quel resto si divide a metà fra sopra e sotto.
Evidenza: `sonda494.py`, da 6 a 36 casi su 51. Documento: L2-22. Test: `engine/tests/doc_grid.rs`.

**Lacune:**
- se la riga comincia col testo, LibreOffice centra solo il testo e l'immagine più alta resta in cima; noi centriamo tutta la riga;
- con `exact` le righe con immagini restano fuori dalla griglia;
- in LibreOffice 26.2.7.3 la griglia vale nelle celle **solo** con `w:adjustLineHeightInTable`, qualunque sia la modalità di
  compatibilità (`sonda495.py`, 24 casi), al contrario del punto 3, misurato su un'altra versione. Tutti i documenti con griglia
  dei due corpus dichiarano quell'opzione: da noi la griglia vale sempre.

## Interlinee particolari (28 dicembre 2026, LibreOffice 26.2.7.3)

- `w:line="0" w:lineRule="atLeast"` toglie la riga dalla griglia: vale l'altezza naturale. Da 1 in su la griglia resta.
- Sulla griglia un'interlinea `auto` sotto il singolo vale il singolo.
- `auto` con `w:line` 0 o 1 vale il singolo anche **senza** griglia: arrotondato, non dà alcuna percentuale.

Valgono per testo, immagini e forme in linea. Evidenza: `sonda496.py`, `sonda497.py`. Documenti: L5-146, L4-48.
Test: `engine/tests/doc_grid.rs`. **Lacuna:** `w:line` negativo.

## Griglia con caratteri, interlinea esatta e multipla (31 dicembre 2026, LibreOffice 26.2.7.3)

- **L-GRIDCHARS, le righe**: `linesAndChars` e `snapToChars` tengono le righe come `lines`, nel corpo e nelle celle.
- **L-GRIDEXACT**: con `exact` la riga è alta quanto dice il file, senza salire a celle intere, ma il testo sta **centrato** in
  quell'altezza (il twip dispari sotto; se il testo è più alto, l'eccesso esce metà sopra e metà sotto). Senza griglia resta la
  regola dell'80%.
- **L-GRIDMULTI** (rettifica del punto 4): fra due righe dello stesso paragrafo la multipla moltiplica la **cella** di griglia;
  dopo l'ultima riga aggiunge la sua parte della riga naturale. La vecchia misura usava paragrafi di una riga sola e vedeva
  soltanto la seconda metà.

Evidenza: `sonda633.py` (45 casi), `sonda635.py` da 22 a 52 casi su 57 (i 5 rimasti differiscono solo per il salto pagina).
Test: `engine/tests/doc_grid.rs`, `docx-model/tests/docgrid.rs`. Documenti: L4-133, L4-95, L1-12, L4-136, L3-134.

- **L-GRIDSPACE, i caratteri** (`linesAndChars`): ogni carattere dell'Asia orientale si allarga di `charSpace × 20 / 4096` twip,
  troncati; un valore negativo si arrotonda verso il basso. Il testo latino non cambia e il corpo del testo non conta. Per
  decidere dove finisce la riga la larghezza di ogni carattere così allargato si **tronca al twip** (`sonda638.py`, da 48 a 60
  casi su 60); lo spazio dopo l'ultimo carattere conta.
- **L-GRIDOFF** (`w:snapToGrid="0"` nel paragrafo o nel suo stile, vince il paragrafo): fuori dalla griglia, righe e caratteri,
  come se la sezione non l'avesse. Nel run non ha effetto.
- Griglia e spazio dei caratteri valgono nel corpo e nelle celle; testate, piè di pagina, note e caselle non li leggono.

Evidenza: `sonda634.py` 85 casi su 88, `sonda637.py` da 12 a 51 su 66. Test: `engine/tests/script_slot.rs`, `doc_grid.rs`.
Documenti: L5-143, L4-133.

**Lacune:** con `snapToChars` ogni carattere sta in una cella (da noi solo le righe seguono la griglia, e resta il motivo dichiarato);
con un corpo di base di 10 pt i `charSpace` negativi si arrotondano un twip più in alto; insieme a `w:spacing` o `w:w` la somma
può differire di un twip per carattere.
