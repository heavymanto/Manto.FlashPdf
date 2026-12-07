# Contribuire a MantoFlashPdf

[English](CONTRIBUTING.md) · **Italiano**

> Versione italiana di [CONTRIBUTING.md](CONTRIBUTING.md): in caso di dubbio vince il testo inglese.

Grazie dell'interesse. Il progetto si regge su due cose: un motore il cui
output è misurabilmente paragonabile a quello di LibreOffice, e regole che
sono state davvero misurate prima di essere scritte. Prima di aprire una
PR, leggi i punti qui sotto: sono pochi, e tutti pratici.

## Come compilare

```sh
cargo build --release
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

Il crate `gui` esiste solo su Windows ed è escluso dalla CI su Linux; su
Windows fa parte del workspace come tutto il resto. I controlli di qualità
più importanti (il corpus di 78 documenti, i confronti golden-master, la
campagna raster SSIM) vivono sul banco del manutentore e **non** fanno
parte della CI: `tools/bench/` in questo repository contiene gli strumenti
che li pilotano.

## Segnalazioni

Tre porte: **bug**, **domanda**, **richiesta di funzionalità**. Una nota
sulle aspettative: questo è un progetto hobbistico con un solo
manutentore — nessun tempo di risposta è garantito. Tutto viene letto;
le risposte arrivano quando la vita lo permette.

## Le regole del gioco

1. **La regola della clean-room è assoluta.** Il comportamento di
   LibreOffice è stato appreso in black-box: documenti in ingresso, PDF
   in uscita, misurazioni. Non leggere il sorgente di LibreOffice per
   rispondere a una domanda, e non portare mai codice (tradotto o
   "ricordato a memoria") da lì dentro questo repository. Se un
   comportamento non è coperto da una regola in [`docs/regole/`](docs/regole/),
   fermati e dillo: la regola si scrive prima, partendo dalle misurazioni.
2. **Prima i test, un comportamento per test.** Ogni funzionalità parte da
   un test che fallisce e arriva come la modifica più piccola che lo fa
   passare. Una correzione di un bug arriva con il caso di regressione che
   fallisce prima e passa dopo.
3. **Nessun panic su input non attendibile.** Un DOCX malformato produce
   un errore tipizzato, mai un panic, mai un blocco. La decompressione è
   limitata (i limiti anti zip-bomb sono applicati due volte, all'ingresso
   e nel lettore in streaming).
4. **Niente `unsafe`.** Il codice è a zero e intende restarci.
5. **Output deterministico.** Stesso input, stessi byte — nessun
   timestamp, nessun ordine di iterazione casuale. Una modifica che rompe
   la byte-determinismo è un bug.
6. **I numeri nella documentazione sono stati davvero misurati**, con uno
   script in `tools/bench/` e il risultato grezzo sul banco. Dichiara
   cosa *non* è misurato.
7. **Codice e commenti in inglese; la documentazione del metodo
   (`docs/regole/`, `docs/adr/`) in italiano** — la lingua in cui è stata
   redatta e ratificata. Non tradurla sul posto.
8. **`cargo fmt` e `cargo clippy -- -D warnings` devono essere puliti**;
   la CI li verifica.

## Licenza dei contributi

Il progetto è distribuito sotto **GNU AGPLv3** (vedi `LICENSE`).
Contribuendo:

- dichiari che il tuo contributo viene rilasciato sotto la stessa
  licenza AGPL-3.0-only del progetto;
- confermi che il contributo è opera tua originale, o materiale che hai
  il diritto di inviare a queste condizioni.

Nessuna cessione di copyright: il contributo resta tuo. La conferma serve
perché il proprietario del progetto si riserva il diritto di offrire in
futuro licenze commerciali sul codice (modello a doppia licenza), cosa
possibile solo se i contributi arrivano con diritti chiari.
