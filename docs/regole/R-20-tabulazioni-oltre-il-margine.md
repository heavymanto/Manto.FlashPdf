# R-20 — Tabulazioni oltre il margine e rientro dopo un'interruzione

> **Stato: ratificata** (24 dic 2026, ordine di merge del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici →
> LibreOffice 26.8.3.1 → PDF → `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto).
> Serve per: `engine` (`compose.rs`, corpo del testo). Sonde: `TMP\confronto\sonde\sonda11…15.py`.

## 1. L-TABROW — una tabulazione può aprire una riga

- Una tabulazione senza testo dopo di sé, il cui arresto **raggiunge o supera** il bordo destro della
  riga, apre una riga nuova. Le successive ripartono dall'inizio di quella riga.
- **Eccezione**: l'ultima tabulazione del paragrafo resta dov'è se il suo arresto dista dal bordo
  sinistro della riga più della larghezza utile della pagina. Legge ricavata dai numeri (13
  combinazioni di rientri): il motivo non è noto.
- Altezza: una riga di sole tabulazioni è alta come il loro carattere; l'ultima riga del paragrafo,
  se è senza testo, come il segno di paragrafo.

Test: `tab_row.rs`.

## 2. L-TABGRID — la griglia riprende dopo l'ultimo arresto dichiarato

Con soli arresti a sinistra, dopo l'ultimo dichiarato valgono i multipli del passo predefinito (L-TABSTEP). Vale anche per
il testo che segue. Prima il testo restava indietro di una tabulazione. Test: `tab_row.rs`.

## 3. L-BREAK-FIRSTLINE — interruzione all'inizio del paragrafo

Il testo dopo un'interruzione di **pagina** o di **colonna** che apre il paragrafo tiene il rientro
di prima riga. Dopo un semplice a capo, o dopo un'interruzione preceduta da testo, prende il rientro
sinistro. Test: `break_first_line.rs`.

## 4. L-TABSTEP — il passo delle tabulazioni predefinite (31 dicembre 2026, LibreOffice 26.2.7.3)

Il passo è quello di `w:defaultTabStop`, **ovunque**: corpo, celle, riquadri, intestazioni, numeri degli elenchi.

| Il documento | Passo (twip) |
|---|---|
| dichiara un valore maggiore di zero | quel valore |
| dichiara zero o un valore negativo | 709 |
| ha `settings.xml` ma non dichiara il passo | 720 |
| non ha `settings.xml` | 709 |

Prima il corpo e i riquadri usavano sempre 720. Evidenza: `sonda688.py` e `sonda689.py`. Test: `tab_default_grid.rs`,
`docx-model/tests/settings.rs`.

## 5. L-TABFIRST — la tabulazione che apre il paragrafo (31 dicembre 2026, LibreOffice 26.2.7.3)

Una riga aperta da una tabulazione comincia dal rientro di prima riga, positivo o sporgente, e la tabulazione porta al primo arresto
**oltre quel rientro**. Prima partiva dal rientro sinistro. Evidenza: `sonda690.py`, 24 casi su 24 (prima 0). Test: `tab_default_grid.rs`.

## 6. Lacune dichiarate

- Dopo un arresto a destra lontano dal margine LibreOffice riprende la griglia; noi apriamo una riga.
- Paragrafi con arresti a destra o centrati: esclusi. Con un arresto a destra sul margine la modalità
  15 apre una riga per ogni tabulazione in più, la 14 no.
- Un passo più largo della riga: LibreOffice a volte lascia la tabulazione senza larghezza, noi apriamo una riga (nessun documento).
- Celle di tabella, caselle di testo, intestazioni e piè di pagina: non misurati.
