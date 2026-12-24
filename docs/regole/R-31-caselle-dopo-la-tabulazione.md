# R-31 — Caselle di modulo dopo una tabulazione

> **Stato: ratificata** (25 dic 2026, delega del committente) · 25 dic 2026 — misurata sui PDF LibreOffice di L4-079 e L4-087
> (nessun sorgente LibreOffice letto né tradotto). Serve per: `engine` (`compose.rs`, `align.rs`).

## L-TABCHECK

La casella di un campo `FORMCHECKBOX` si disegna anche nel testo che segue una tabulazione: parte dalla posizione
della tabulazione con gli stessi margini di L-FORMCHECK, e se il testo va a capo segue la sua riga.

Test: `formcheck.rs`. Casi reali: L4-079, L4-087.
