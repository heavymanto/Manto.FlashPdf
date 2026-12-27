# R-46 — Gruppi di segni: più glifi per lo stesso testo

> **Stato: ratificata** (27 dic 2026, delega del committente) · derivata in black-box (documento reale → LibreOffice → flusso del PDF;
> nessun sorgente LibreOffice letto né tradotto). Serve per: `engine` (`align.rs`).

Nelle scritture indiane, e con gli accenti combinati, una sillaba è fatta di più glifi: lettera, segno vocalico, segni sopra o sotto.
Il PDF ne porta il testo una volta sola, in un `/ActualText` che copre tutto il gruppo.

## L-GROUPANCHOR

- Il gruppo si scrive **tutto insieme**: il pezzo di riga comincia alla sua prima lettera e finisce al suo ultimo glifo.
- La lettera che segue riparte dalla penna di riga, arrotondata al twip come dopo un accento.
- Dentro il gruppo gli avanzamenti sono quelli naturali del carattere.

Prima il pezzo cominciava al glifo davanti all'accento: con tre glifi («र्या» = य + ा + र्) la lettera restava nel pezzo prima,
l'`/ActualText` si perdeva e il testo si copiava sbagliato («कार्यात्मक» diventava «काय)7त्मक»), pur essendo giusto a vista.

Evidenza: flusso di L5-213 pagina 2, stesse posizioni di LibreOffice (189,60 e 201,95 pt). Parole ritrovate in L5-213 dal 95,65%
al 98,68%, righe dall'87,7% al 95,9%; migliorano anche L5-174, L5-176, L5-179, L5-180. Test: `engine/tests/label_race.rs`.
