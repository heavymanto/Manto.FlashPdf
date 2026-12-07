# docs/regole — come si comporta LibreOffice, scritto nero su bianco

Una legge per file (`R-xx-<slug>.md`): che cosa fa LibreOffice, in quale condizione, e come questo progetto lo reimplementa. Ogni regola è stata dedotta in **black-box** — documenti in ingresso, PDF renderizzati in uscita, misure — mai leggendo o traducendo il sorgente di LibreOffice:

**comportamento osservato di LibreOffice → misura → regola qui → implementazione ex novo in Rust**

Nessun codice LibreOffice entra in questo repository. Le regole sono state derivate con la versione 26.2.6.3 come golden master, invocata headless con profilo dedicato; il canale di misura tipico è `pdftotext -bbox` (poppler 25.07.0) sui PDF di entrambi i lati. Una regola ratificata si cambia solo con un ADR ([`../adr/`](../adr/)).

The English translations live in [`../rules/`](../rules/); this directory holds the ratified Italian originals.
