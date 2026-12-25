# R-41 · Le colonne di una tabella stanno su decimillesimi della larghezza

Stato: misurata il 25 dicembre 2026 su LibreOffice 26.2.6.3 (sonde 91–93, 96 e 106).

## La regola (L-COLREL)

Il confine di colonna a `x` twip, in una griglia larga `somma` e disegnata larga `larghezza`, sta a

```text
pavimento( tondo(x * 10000 / somma) * larghezza / 10000 )
```

- Senza ridimensionamento `larghezza` = `somma`: il confine può perdere o guadagnare 1 twip. Su una tabella larga 5000 o
  10000 twip non cambia nulla.
- Con `w:tblW` in `dxa` minore della griglia `larghezza` è quella dichiarata.
- Senza una larghezza dichiarata (`w:tblW` assente, `auto` o 0) `larghezza` è la somma portata in centesimi di millimetro
  **per eccesso** e riportata in twip al più vicino: `tondo(soffitto(somma * 127 / 72) * 72 / 127)`. Per circa una griglia su
  nove vale `somma + 1`: è il caso di `L4-152`, 7712 → 7713.
- Con `w:tblW` in `pct` è la percentuale intera della larghezza disponibile, **arrotondata per difetto**.

Un twip conta quando una parola entra o non entra per un soffio: nelle celle di `L4-150` e `L4-151` il testo
`-0.06 (0.02)**` è largo 1149,8 twip e la stanza nominale è 1150; LibreOffice va a capo, e la riga raddoppia.

## Evidenza

Per ogni tabella si allarga una colonna di 1 twip alla volta e si legge quando la seconda parola torna sulla riga.
Modalità 14 e 15 danno gli stessi numeri.

| Tabelle | Punti spiegati |
|---|---|
| griglia non ridimensionata, 90 griglie casuali | 540 su 540 |
| `w:tblW` in `dxa` sotto la griglia | 342 su 342 |
| `w:tblW` automatico, 48 totali con 45 punti ciascuno | 2160 su 2160 |
| `w:tblW` in `pct` | 376 su 378 |

Resta aperto: i due punti mancanti all'80% e al 90%, e le tabelle annidate, che seguono la stessa formula senza misura propria.
