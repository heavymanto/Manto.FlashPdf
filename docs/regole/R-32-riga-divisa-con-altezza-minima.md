# R-32 — Riga di tabella con altezza minima divisa fra due pagine

> **Stato: ratificata** (25 dic 2026, delega del committente) · 25 dic 2026 — sonda63 su LibreOffice 26.8.3.1, 14 casi
> (nessun sorgente LibreOffice letto né tradotto). Serve per: `layout` (`document.rs`).

## L-SPLITFLOOR

Quando una riga con `w:trHeight` di tipo `atLeast` si divide:

- il primo pezzo è alto quanto il suo testo oppure, se è di più, quanto l'altezza minima, **fermandosi al fondo della pagina**;
- il resto della riga è alto quanto il suo testo oppure, se è di più, quanto manca all'altezza minima.

Prima il primo pezzo finiva sempre al testo e lo spazio mancante passava tutto alla pagina dopo.
Una riga senza altezza minima si comporta come prima. Test: `atsplit.rs`. Caso reale: L4-131.

## Misurato ma non ancora fatto

Una riga con altezza minima maggiore di una pagina intera, che non si divide: LibreOffice la taglia al fondo della pagina.

## Le due versioni di LibreOffice non concordano

Quando il testo di una riga ci sta e sborda solo lo spazio dopo del paragrafo:

- la **26.8.3.1** (installata, usata per le sonde) porta l'ultima riga di testo sulla pagina dopo (sonde 125, 126, 127);
- la **26.2.7.3** (quella dei PDF di riferimento) lascia tutto il testo dov'è e taglia lo spazio (L4-163, pagina 1).

Noi teniamo il testo, ma apriamo un pezzo vuoto sulla pagina dopo: va tolto seguendo il riferimento, non la sonda.
Da fare: serve la 26.2.7.3 per misurare i casi intermedi.
