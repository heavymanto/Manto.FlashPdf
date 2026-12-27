# R-28 — Interruzione di riga che scende sotto la tabella

> **Stato: ratificata** (24 dic 2026, delega del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici → LibreOffice 26.8.3.1 → PDF →
> `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto). Serve per: `docx-model` (`BreakKind`),
> `engine` (`clear_break.rs`). Sonde: `TMP\confronto\sonde\sonda47.py`, `sonda48.py`, `sonda49.py`.

## L-BRCLEAR

Accanto a una tabella flottante, la riga dopo `<w:br w:clear="all"/>` comincia sotto il fondo della tabella,
da qualunque lato stia il testo. Se l'interruzione chiude il paragrafo, sotto la tabella va la sua riga vuota.

**Altezza delle righe vuote** (26 dic 2026, LibreOffice 26.2.7.3, `sonda185.py` e `sonda186`): la riga vuota sotto la tabella
ha il corpo del **segno di paragrafo**; quella che contiene solo l'interruzione ha il corpo del testo del paragrafo, qualunque
corpo dichiari il run di `w:clear="all"`. Con un'interruzione semplice conta invece il corpo del suo run, anche accanto a
una tabella flottante.

Vale per ogni tabella flottante ancorata al testo, anche con `w:horzAnchor` (`sonda364.py`, 27 dic 2026), e per quelle divise fra due
pagine (R-21, L-FLOATCONT).

**Lacune dichiarate** (misurate, non implementate):

- `clear="left"` vale solo se il testo sta alla destra della tabella e a sinistra non c'è spazio;
  `clear="right"` solo se c'è spazio a sinistra: qui valgono come interruzioni semplici (nessun caso nel corpus);
- con interlinea `exact` LibreOffice ignora l'interruzione se la riga comincia prima della tabella e la applica
  se comincia dopo: qui è sempre semplice;
- restano interi i paragrafi con numerazione, quelli in cornice e quelli dopo un sommario.

Test: `float_beside.rs`. Casi reali: L5-175, L5-179, L5-180, L5-182.

## L-BLANKBREAK — le righe vuote intorno a un «a capo» (27 dicembre 2026, LibreOffice 26.2.7.3)

Vale nel corpo, nelle celle e nelle caselle di testo.

- Una riga che contiene **solo** il `w:br` che la chiude è alta come il carattere del tratto che porta il `w:br`.
- La riga dopo l'**ultimo** `w:br`, se è vuota o contiene solo spazi, è alta come il **segno di paragrafo**; gli spazi non contano.

Prima le celle usavano sempre il segno di paragrafo, le caselle saltavano del tutto queste righe e nel corpo contavano gli spazi.

Evidenza: `sonda376.py` (96 su 96), `sonda356.py` (49 su 49). Test: `blank_break.rs`. Casi reali: L5-201, L5-217 e L5-222 (da B ad A), L4-093.
