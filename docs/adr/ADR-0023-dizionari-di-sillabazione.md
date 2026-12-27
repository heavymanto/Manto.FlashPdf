# ADR-0023 — Dizionari di sillabazione inglesi (hyph-utf8)

**Stato**: accettato (autorizzato dal committente il 27 dic 2026) ·
**Data**: 27 dic 2026 · **Relazioni**: ADR-0016 (licenza AGPL-3.0-only
del prodotto)

## Contesto

Con `w:autoHyphenation` Word e LibreOffice dividono le parole a fine riga.
Nel corpus G3 lo chiedono nove documenti; in cinque (L4-101, L4-114,
L4-163, L5-195, L5-231) è la causa principale della distanza dal
riferimento. Per dividere servono schemi per lingua, che il prodotto non ha.

## Decisione

Si includono nel crate `shaping` due file del progetto pubblico
**hyph-utf8** (<https://github.com/hyphenation/tex-hyphen>), senza modifiche:

| File | Lingua | Licenza |
|---|---|---|
| `crates/shaping/data/hyph/hyph-en-gb.tex` | inglese britannico | MIT, © 1992, 1996, 2005, 2016 Dominik Wujastyk, Graham Toal |
| `crates/shaping/data/hyph/hyph-en-us.tex` | inglese americano | copia e distribuzione libere conservando la nota, © 1990, 2004, 2005 Gerard D.C. Kuiken |

L'intestazione di ogni file porta copyright e licenza e **non si toglie**.
Il programma li legge dai byte inclusi: nessun file esterno a runtime e
nessuna nuova dipendenza in `Cargo.toml`. L'algoritmo è quello pubblicato
da F. M. Liang (1983), scritto da noi.

Verifica: sulle 29 parole divise trovate nei riferimenti dei cinque
documenti, i due file, ciascuno per la sua lingua, spiegano 29 divisioni.

## Alternative scartate

- **Crate `hypher`** (MIT/Apache-2.0): non ha l'inglese britannico.
- **I dizionari di LibreOffice**: esclusi per la regola clean-room.

## Conseguenze

- L'eseguibile cresce di circa 92 KB.
- Le altre lingue non si dividono; aggiungerne una richiede un nuovo sì del
  committente e l'aggiornamento di questo ADR.
