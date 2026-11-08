# docs/regole — regole di LibreOffice riscritte

Flusso clean-room (Sacra 1 dell'`AGENTS.md`):

**sorgente LibreOffice → analisi umana → regola in italiano qui → implementazione ex novo in Rust**

Nessun codice LibreOffice entra nel repo. Qui vivono solo regole scritte dal revisore umano, una per file (`R-xx-<slug>.md`): cosa fa LibreOffice, in quale condizione, come la reimplementiamo.

Prima del RED di un task: se la regola che serve manca, ci si ferma e la si fa scrivere dal revisore (passo 0 del ciclo TDD, §5 del piano).
