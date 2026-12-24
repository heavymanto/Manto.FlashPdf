# R-20 — Tabulazioni oltre il margine e rientro dopo un'interruzione

> **Stato: ratificata** (24 dic 2026, ordine di merge del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici →
> LibreOffice 26.2.6.3 → PDF → `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto).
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

Con soli arresti a sinistra, dopo l'ultimo dichiarato valgono i multipli di 720 twip. Vale anche per
il testo che segue. Prima il testo restava indietro di una tabulazione. Test: `tab_row.rs`.

## 3. L-BREAK-FIRSTLINE — interruzione all'inizio del paragrafo

Il testo dopo un'interruzione di **pagina** o di **colonna** che apre il paragrafo tiene il rientro
di prima riga. Dopo un semplice a capo, o dopo un'interruzione preceduta da testo, prende il rientro
sinistro. Test: `break_first_line.rs`.

## 4. Lacune dichiarate

- Paragrafi con arresti a destra o centrati: esclusi. Con un arresto a destra sul margine la modalità
  15 apre una riga per ogni tabulazione in più, la 14 no.
- Il passo è fisso a 720, anche se il documento dichiara un altro `defaultTabStop`.
- Celle di tabella, caselle di testo, intestazioni e piè di pagina: non misurati.
