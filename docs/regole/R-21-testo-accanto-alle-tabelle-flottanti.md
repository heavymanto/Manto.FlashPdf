# R-21 — Testo accanto alle tabelle flottanti

> **Stato: ratificata** (24 dic 2026, ordine di merge del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici →
> LibreOffice 26.8.3.1 → PDF → `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto).
> Serve per: `docx-model` (`table.rs`), `engine` (`compose.rs`), `layout` (`document.rs`).
> Sonde: `TMP\confronto\sonde\sonda16…21.py`. Caso reale: L5-183.

## 1. L-FLOATBESIDE — chi sta accanto e chi scende

Vale per le tabelle del corpo con `w:tblpPr`, `vertAnchor="text"`, `tblpY ≥ 0` e **senza
`w:horzAnchor`**. Prima erano trattate come tabelle normali: sono flottanti.

- **Bordo sinistro** della tabella: `tblpX` in modalità 15; `tblpX` meno il margine sinistro di cella
  in modalità 14 e precedenti.
- **Spazio a destra**: dal bordo destro più `rightFromText` alla fine della colonna.
  **Spazio a sinistra**: dall'inizio della colonna al bordo sinistro meno `leftFromText`.
  Entrambi si intersecano col riquadro del paragrafo, rientri compresi.
- Un paragrafo con testo sta accanto se vi entra la **prima parola**. Un paragrafo **vuoto** richiede
  300 twip (297 no, 300 sì; la misura non dipende dal corpo del carattere).
- Si prova prima il lato sinistro, poi il destro. Se nessuno basta, il paragrafo va **sotto** la tabella.
- Superata la fine della tabella il testo torna al margine. L'altezza delle righe comprende `w:trHeight`.
- Se nessun lato arriva a 300 twip la tabella resta nel flusso, come prima: il risultato coincide.

Test: `float_beside.rs`; `part_fldsimple.rs` fissava il comportamento smentito ed è stato aggiornato.

## 2. L-FLOATPAGE — la tabella non agisce sulla pagina dopo

Un'interruzione di pagina accanto alla tabella resta sulla pagina della tabella, e la tabella non
spinge in basso il contenuto delle pagine successive.

Test: `float_beside.rs`.

## Lacune dichiarate

- **`<w:br w:clear="all"/>`** (L5-182): la riga dopo l'interruzione riprende sotto la tabella. Il modello
  non conserva `w:clear`; serve un valore nuovo in `BreakKind` (interfaccia I-02), quindi una decisione
  del revisore.
- Se la prima parola entra ma una successiva no, LibreOffice manda sotto solo il resto; noi l'intero
  paragrafo.
- Testo su entrambi i lati della stessa riga: noi usiamo un lato solo.
- Spazio sotto i 300 twip con a capo nel paragrafo: LibreOffice lascia accanto la prima riga.
- Paragrafi con tabulazioni, immagini, formule o note: vanno sotto, non misurati.
- **Tabella flottante divisa tra due pagine** (26 dic 2026, LibreOffice 26.2.7.3, `sonda187.py`, 22 casi su 30 non riprodotti):
  il paragrafo che la segue comincia **in cima alla pagina nuova, accanto al pezzo continuato**, se c'è posto a sinistra o a
  destra; vale anche con `horzAnchor="margin"`. Noi lo mettiamo sotto la tabella. Serve sapere dove cade il salto pagina
  prima di spezzare le righe, quindi un secondo passaggio di composizione. Caso reale: L5-175, 13,6 pt a pagina 4.
