# R-34 — Tabulazioni dentro le celle (L-CELLTAB)

**Misura:** LibreOffice 26.8.3.1, black-box, sonde `s64` (cella larga, corpo e intestazione) e `s65` (cella stretta, testo che va a capo, rientri).

Le tabulazioni di un paragrafo in cella funzionano come nel corpo:

1. le posizioni si misurano dal bordo del contenuto della cella, non dal rientro del paragrafo;
2. serve la prima fermata a destra della penna, qualunque sia il tipo (sinistra, centrata, destra);
3. senza fermate dichiarate, o oltre l'ultima, vale la griglia predefinita (709 tw se il documento non la dichiara);
4. il testo che dopo la fermata non ha spazio comincia sulla riga seguente;
5. il rientro sinistro del paragrafo è una fermata anche lui, e senza fermate dichiarate copre la griglia prima di sé.

**Lacune dichiarate:** se una tabulazione arriva a una fermata dichiarata oltre la larghezza della cella, LibreOffice nasconde il testo sotto il bordo; noi teniamo lo spazio semplice, così il testo resta leggibile. Lo stesso vale per i paragrafi centrati o a destra e per le righe con una nota.
