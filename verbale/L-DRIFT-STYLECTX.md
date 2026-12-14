# L-DRIFT-STYLECTX - verbale (14 dic 2026)

Bersaglio: L5-209 page-count 11 -> 8-9 (LO 8).

## Passo 0 (verifica catena)
- Il percorso engine (cell_boundary_spacing_tw) applicava GIA' la legge L-CELL-CONTEXT (commit 039dfd3).
- Il paginatore (layout::document::cell_step, usato per il ritmo intra-cella) NON la applicava: sommava max(after, before) cieco.
- Conclusione: la pista e' vera, il bug e' nel paginatore, non nella cascata docx-styles.

## RED / GREEN
- RED e345246: layout/tests/cell_contextual.rs, same-style contextual -> attesa [1210,1510], ottenuto [1210,1630] (fallimento per la ragione giusta). Foreign-style passa.
- GREEN 7f0f928: cell_step applica AND gate same_style + contextual (speculare a cell_boundary_spacing_tw).
- layout suite verde, engine verde, clippy layout -D warnings pulito.

## Misura
- L5-209: 11 -> 10 pagine (LO 8). Bersaglio NON raggiunto. Residuo: il deficit cumulato restante (r0 +5,05, riga 17 atLeast) - secondo giro non eseguito in questa sessione.
- Campione D (8 doc, misura-83.csv): page-count invariato su tutti e 8 (nessun peggioramento). SSIM non ricalcolato (il page-count e' il criterio di stop del giro).

## Verdetto
PARK con mappa. Legge corretta e misurata (-1 pagina), target 8-9 aperto.
Prossimi atti: (1) decomporre il residuo r0 +5,05 (inizio tabella) e riga 17 atLeast; (2) rifare il campione 10-doc con ssim riallineato.
