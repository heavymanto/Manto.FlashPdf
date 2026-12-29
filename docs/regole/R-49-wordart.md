# R-49 — WordArt e filigrane

> **Stato: ratificata** (29 dic 2026, delega del committente) — derivata in black-box (DOCX sintetici → LibreOffice 26.2.7.3 →
> PDF → tracciati; nessun sorgente LibreOffice letto né tradotto). Serve per: `docx-model` (`TextWarp`, `RunContent::WordArt`),
> `fonts` (`FontFace::glyph_contours`), `engine` (`wordart.rs`). Sonde: `TMP\confronto\sonde\sonda550.py`, `sonda551.py`, `sonda552.py`.

## L-WORDART

Il testo di una casella con `a:prstTxWarp` (diverso da `textNoShape`) e quello di un `v:textpath` non sono testo della pagina: sono i
**contorni dei caratteri**, pieni del colore del testo (`fillcolor` nel VML), deformati e ruotati insieme al riquadro.

- **Composizione**: caratteri in fila con il loro avanzamento; le righe distano **un corpo**, senza spazi prima e dopo e senza
  margini interni; conta l'allineamento di paragrafo.
- **`textPlain`**: il rettangolo dell'**inchiostro** riempie il riquadro dichiarato (`wp:extent`), in larghezza e in altezza.
- **`textInflate`**: il bordo alto è la parabola `a·(1−2u)²`, il basso è il suo specchio; `a` = `adj` (al più 20%).
- **`textWave1`**: i due bordi seguono `a·(1−10u(1−u)(1−2u))`; `a` = `adj1` (al più 20%).
- **`textArchUp`** (una riga): le lettere conservano il corpo e stanno sulla metà alta dell'ellisse del riquadro, la mezzeria sulla
  curva e la linea di base 0,4 corpi sotto; un testo più lungo dell'arco si rimpicciolisce.
- **`v:textpath` con `trim="t"`**: come `textPlain`. **Senza `trim`** l'altezza dichiarata non conta: è
  `larghezza × (ascendente + discendente) ÷ avanzamento` della riga, e l'inchiostro la riempie; il corpo dichiarato non conta.
- **Opacità** (`v:fill/@opacity`): il colore si mescola col bianco della carta; `silver` a `.5` dà 224.
- **Posto**: quello della casella, sopra lo spazio «prima» del paragrafo ospite (L-ANCHORLEAD, R-45: vale per ogni forma libera). In
  testata e a piè di pagina `margin` è l'area **effettiva** del testo: una testata alta la abbassa, un piè di pagina alto la alza
  (`sonda552.py`, allineamenti e spostamenti). Con `layoutInCell="0"` una forma in cella non si stringe alla cella.

Misure: tolto lo spostamento descritto sotto, `textPlain` entro 0,6 pt in 18 caselle su 18; con regolazione dichiarata `textInflate` 0,4 pt e `textWave1` 1,2 pt; `textArchUp`
fra 1 e 5 pt (lettere rigide là, curvate qui). Documenti: L5-103, L5-144, L4-075, L5-59, L5-217, L5-218, L5-221, L5-223, L4-88.

## Dove non seguiamo LibreOffice

- Senza `adj` LibreOffice usa 14% per `textInflate` e 6,25% per `textWave1`; qui valgono i valori predefiniti dello standard,
  18,75% e 12,5%.
- Con `a:spAutoFit` e `wrap="none"` LibreOffice sposta il disegno di metà della differenza fra la larghezza naturale del testo e il
  riquadro (63 pt nella sonda); qui resta dove il documento lo dichiara.

## Lacune dichiarate

- Le altre deformazioni, `textArchUp` a più righe, le forme in linea, le scritture da sagomare (arabo, indiane) e i caratteri assenti dal font
  lasciano il testo normale e il motivo `a:prstTxWarp`, o `v:textpath` nel VML.
- L'opacità è resa come colore già mescolato con la carta bianca: sopra un altro disegno o un fondo colorato non lo lascia trasparire.
- Crenatura, ombra e contorno `w14:textOutline` non sono applicati; `textPlain` ignora `adj`; le lettere sovrapposte seguono la regola pari-dispari.
- In L5-144 due filigrane cadono sulla pagina accanto, dove cade il loro paragrafo.
