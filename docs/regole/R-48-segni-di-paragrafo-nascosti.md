# R-48 — Segni di paragrafo nascosti (28 dicembre 2026, LibreOffice 26.2.7.3)

Un paragrafo con testo e con il segno di fine nascosto (`w:pPr/w:rPr/w:vanish`) si unisce al paragrafo seguente, sulla stessa riga.

## L-RUNIN — chi dà le proprietà alla riga unita

| Segno | Proprietà del paragrafo unito | `pageBreakBefore` del primo | `pageBreakBefore` del secondo |
|---|---|---|---|
| `w:vanish` | del **primo** | vale | i due paragrafi restano separati |
| `w:vanish` + `w:specVanish` | del **secondo** | non vale | porta a pagina nuova tutta la riga |

Per proprietà si intendono allineamento, rientri, spazi prima e dopo, interlinea.

**Errata** di L-HIDDENMARK (L-DIAG-215), che dava sempre le proprietà del secondo.

Con `w:specVanish` l'**interruzione di pagina in coda al paragrafo prima** non cambia pagina. Quel paragrafo resta, con la sua riga e i suoi
spazi. Con il solo `w:vanish`, o se dopo l'interruzione c'è altro (testo, un paragrafo vuoto), la pagina cambia.

Evidenza: `sonda465.py` (27 casi su 28), `sonda466.py` (12 su 26: dei 13 con `vanish` 12 sono uguali e uno
scarta di 1 pt; dei 13 con `w:specVanish` 12 scartano solo per lo spazio della prima lacuna), `sonda470.py` (24 su 24), `sonda471.py` (54 su 54), `sonda472.py`. Documento: L6-241, didascalie di pagina 15.
Test: `engine/tests/hidden_mark_merge.rs`.

**Lacune:**

- con `w:specVanish` LibreOffice toglie gli spazi in coda al primo paragrafo, ma li tiene se prima dello spazio c'è l'ancora di un commento
  (`sonda467.py`); noi li teniamo sempre;
- spazio prima dichiarato dal primo paragrafo con `w:specVanish`: LibreOffice abbassa solo il suo testo (`sonda466.py`);
- catene di più `w:specVanish` chiuse da un paragrafo con `pageBreakBefore` (`sonda465.py`, 1 caso);
- le celle di tabella non uniscono i paragrafi.
