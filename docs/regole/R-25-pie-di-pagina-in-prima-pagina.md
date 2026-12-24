# R-25 — Piè di pagina normale anche in prima pagina

> **Stato: ratificata** (24 dic 2026, delega del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici →
> LibreOffice 26.8.3.1 → PDF → `pdftotext`; nessun sorgente LibreOffice letto né tradotto), confermata sul
> riferimento di L4-111 (26.2.7.3). Serve per: `engine` (`compose.rs`). Sonde: `TMP\confronto\sonde\sonda41…42.py`.

## L-FIRSTFOOT

Con `w:titlePg`, una variante `first` mancante lascia vuoto lo spazio (R-HF-L1). Fa eccezione la sezione
che porta **insieme** la prima intestazione `first` e il primo piè di pagina `default` del documento, senza
un'intestazione `default` propria e senza un piè di pagina `first`: il piè di pagina normale compare anche
sulla prima pagina. Le sezioni successive lo ereditano come proprio piè di pagina `first`, anche se
cambiano quello normale; un `first` esplicito lo sostituisce.

- Vale quando in `w:sectPr` il piè di pagina `default` precede l'intestazione `first`, cioè l'ordine in cui
  scrive Word. L'ordine inverso non lo attiva: non è distinto, perché il modello non conserva l'ordine.
- Il caso simmetrico (piè di pagina `first` e intestazione `default`) non esiste nell'ordine di Word.

Test: `hf_first_even.rs`. Caso reale: L4-111 (unico su 157 documenti controllati).
