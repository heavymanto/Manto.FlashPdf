# ADR-0011 · Dipendenza batch: rayon (parallelismo del run)

**Stato**: accettata (19 nov 2026 — passo 0 di T14b ratificato dal revisore umano
via question tool, Q1–Q5 tutte come raccomandato; questa ADR era già stata
approvata in quella sede, qui se ne registra l'esecuzione).
**Task**: T14b · **Interfaccia**: I-09 (`DOC/Interfacce/I-09-batch.md`,
chiarimento ratificato nello stesso passo 0) · **Evidenza**: verbale e sonde
`TMP/t14b/passo0/` (probe di parallelismo, `rayon-tree.txt`, parità byte).

## Contesto

Il `batch::run` di T13/T14 era sequenziale: un thread, un documento alla volta.
La sonda del passo 0 ha misurato che la CLI mono-documento spende l'85–95% del
suo tempo per documento nella costruzione dell'`Engine` (scansione font), ma nel
batch l'engine è già condiviso (I-08/I-09) e il collo di bottiglia diventa la
conversione stessa: la sonda su 78 documenti ha misurato **1831 → 716 ms a caldo
(×2,5–2,6 a 16 thread)**, con parità byte su ogni configurazione (2/4/16 thread,
engine freddo e caldo). Il sospetto soffitto residuo è la Mutex della cache dei
piani di shaping (lock solo per get/insert, mai durante il shaping): lacuna
dichiarata, fuori dal perimetro T14b.

## Decisione

Dipendenza **`rayon` 1.12.0** (MIT OR Apache-2.0), **confinata al solo crate
`batch`** (nessun altro crate del workspace può dipendere da rayon: la GUI I-13
e la CLI restano all'oscuro del pool). Albero transitorio di 5 crate — either,
rayon-core, crossbeam-deque, crossbeam-epoch, crossbeam-utils — tutte MIT OR
Apache-2.0 (censimento `rayon-tree.txt`, Sacra 9 soddisfatta).

Il disegno ratificato (D1–D5 del passo 0):

- **D1** — il parallelismo vive **dentro** `batch::run`: la firma I-09 è
  invariata (`run(&Engine, &BatchPlan, &dyn Progress)`), il chiamante non cambia.
- **D2** — le voci che richiedono l'engine diventano task rayon sul pool
  globale; un **coordinatore** (il thread stesso del chiamante) drena i messaggi
  dei worker tramite canale mpsc ed emette gli eventi `Progress` **in ordine di
  piano**: la sequenza degli eventi è byte-per-byte quella del run sequenziale e
  il trait `Progress` **non** prende vincoli `Send`/`Sync` (la GUI I-13 resta
  intatta). Poiché `rayon::scope` esige una closure `Send` e `&dyn Progress` non
  è `Sync`, lo scope rayon vive in un **thread driver** dedicato che cattura
  solo dati `Sync` (engine, piano, sender); il ricevitore e il trait restano sul
  thread del chiamante. Zero `unsafe`.
- **D3** — in modalità merge i worker restituiscono il `Composed` al
  coordinatore, che accumula e fonde **in ordine di piano**.
- **D4** — semantica degli errori di scrittura: dopo un fallimento di scrittura
  il run parallelo può aver convertito e scritto voci successive (effetto
  collaterale documentato nel chiarimento I-09); il valore di ritorno resta
  quello sequenziale — il primo errore di scrittura in ordine di piano, righe
  scartate.
- **D5** — flag CLI opzionale `--jobs <N>` (minimo 1), default = pool rayon
  (tutti i core logici); configurazione una tantum per processo tramite
  `batch::configure_workers` (build del pool globale, first-call-wins).

`Msg::Done` inscatola il proprio payload in un `Box` (clippy `large_enum_variant`:
l'`Outcome` porta un `RenderDocument` intero in modalità merge).

## Conseguenze

- L'output non dipende dal numero di worker: la parità è certificata dal gate
  T14b (82 PDF su corpus, separate + merge per tier, byte-identici tra run
  sequenziale, pool default e `--jobs 2`).
- La baseline L4 batch passa da 2,273 s (T14, sequenziale) a **1,574 s** per
  78 documenti (0,020 s/doc; **115,5×** vs LibreOffice 181,700 s). Il guadagno
  è sub-lineare rispetto alla sonda pura perché la baseline include le invocazioni
  per tier (pavimento di processo e scansione font non ammortizzabili).
- Il costo per documento resta quello della sonda quando il batch è piccolo;
  nessuna regressione misurata sui percorsi mono-documento (gate raster e slow
  lane verdi).
- `configure_workers` è best-effort e per processo: la prima configurazione
  vince, la successiva è ignorata (errore logged, test dedicato). I test del
  crate usano il pool già inizializzato dal processo di test.
