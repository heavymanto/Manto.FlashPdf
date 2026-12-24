# R-33 — Tabelle in intestazione e piè di pagina

> **Stato: ratificata** (25 dic 2026, delega del committente) · 25 dic 2026 — misurata sui PDF LibreOffice di L4-120 e L5-209
> (nessun sorgente LibreOffice letto né tradotto). Serve per: `engine` (`compose.rs`).

## L-HFTBLINK

I bordi e gli sfondi di una tabella in intestazione o piè di pagina si disegnano con le stesse leggi del corpo,
su ogni pagina che porta quella intestazione o quel piè. Prima si disegnava solo il testo.

Test: `hf_table_borders.rs`. Casi reali: L4-120, L5-209.

## Misurato ma non ancora fatto

Una tabella dentro un riquadro di testo mostra ancora solo il testo, senza bordi né sfondi.
