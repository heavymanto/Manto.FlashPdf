# R-33 — Tabelle in intestazione e piè di pagina

> **Stato: ratificata** (25 dic 2026, delega del committente) · 25 dic 2026 — misurata sui PDF LibreOffice di L4-120 e L5-209
> (nessun sorgente LibreOffice letto né tradotto). Serve per: `engine` (`compose.rs`).

## L-HFTBLINK

I bordi e gli sfondi di una tabella in intestazione o piè di pagina si disegnano con le stesse leggi del corpo,
su ogni pagina che porta quella intestazione o quel piè. Prima si disegnava solo il testo.

Test: `hf_table_borders.rs`. Casi reali: L4-120, L5-209.

## Fondo dell'intestazione e cima del piè (L-HFTRAIL)

Sonde `s69` e `s70` (35 casi l'una).

- L'ultimo paragrafo conta con la sua altezza dichiarata, anche se è vuoto: `exact` vale il valore, `atLeast` il maggiore tra il valore e la riga naturale (L4-109).
- Una riga con sola immagine e interlinea multipla lascia sotto l'immagine `(multiplo − 1) × riga standard dello stile`. La dimensione è quella dello stile del paragrafo, non del testo diretto (L4-160).

**Non riprodotto:** con interlinea sotto il singolo o `exact` LibreOffice sposta o taglia l'immagine stessa.

## Bordo inferiore della tabella (L-HFTBOTTOM)

La tabella occupa anche tutto lo spessore del bordo inferiore dell'ultima riga: 10 twip con `sz` 4, 45 con 18, 120 con 48.
Sposta in giù ciò che segue nell'intestazione e il corpo; nel piè di pagina fa salire la tabella.

Sonda `s130` (32 casi, LibreOffice 26.8.3.1) e L4-120 (riferimento 26.2.7.3, scarto da 2,2 pt a zero).

**Aperti:** (il paragrafo vuoto da 279 twip è risolto da L-NODEFAULTS, R-04);
in L5-209 l'intestazione stessa è 3 pt troppo bassa già dentro la tabella.

## Filetti di paragrafo (L-HFRULE)

Sonda `s71` (24 casi) e documenti L4-105, L4-112, L5-172.

- Il bordo superiore occupa `distanza + spessore` sopra il testo, quello inferiore altrettanto sotto: spostano il testo, il corpo e l'altezza dell'intestazione.
- Il filetto sta sul bordo esterno di quello spazio, dopo lo spazio prima del paragrafo.
- Bordi uguali di paragrafi vicini si uniscono: resta un solo filetto.

**Errata:** la lettura fatta su L4-088 metteva il filetto superiore sotto il testo. Le misure di allora leggevano l'asse verticale al contrario.

## Misurato ma non ancora fatto

Una tabella dentro un riquadro di testo mostra ancora solo il testo, senza bordi né sfondi.

## L-HFANCHORLINE — immagini ancorate in testatina (25 dicembre 2026)

Un'immagine ancorata non occupa righe. Un paragrafo che contiene **solo** oggetti ancorati, uno o più, ha una sola
riga: quella del segno di paragrafo. Se nel paragrafo c'è anche un'immagine nel testo, la riga è la sua e non se ne
aggiunge un'altra.

Evidenza: `sonda144.py` (L4-089 con e senza l'immagine ancorata: in LibreOffice il testo sotto non si muove).
Test: `hf_anchor.rs`.

## L-HFTXBX (correzione) — caselle di testo di intestazioni e piè (26 dicembre 2026)

Una casella ancorata in un'intestazione o in un piè si disegna **solo sulle pagine che portano quella parte** (prima pagina,
pari, normale) e i suoi campi `PAGE` e `NUMPAGES` prendono il valore **di quella pagina**, anche dentro una tabella nella
casella (`sonda232.py`, 18 pagine su 18). Prima la casella si componeva una volta sola, senza numeri, e finiva su tutte le
pagine della sezione.

**Lacuna:** una `v:shape` senza il suo `v:shapetype` in LibreOffice ha il testo 4,3 pt più dentro.

Casi reali: L5-227, L4-091. Test: `engine/tests/hf_box_fields.rs`.

## Supplemento dell'interlinea multipla (L-PARTEXTRA)

Sonde `566`, `568`, `569`, `571`, `572` (LibreOffice 26.2.7.3, 30 dicembre 2026), caso reale L4-141.

- Sotto l'ultima riga di testata o piè di pagina l'interlinea multipla aggiunge `⌊(multiplo − 1) × riga standard⌋`. La riga
  standard è 2355/2048 del corpo (253 twip a 11 punti), **qualunque sia il carattere**; il corpo è quello dello **stile** del
  paragrafo, non quello del testo.
- Se l'ultimo paragrafo è vuoto conta il corpo del segno di paragrafo.
- È la stessa misura di L-HFTRAIL per le righe di sola immagine.

**Errata di L-HEADER-FLOOR e L-FOOTER-AFTER:** usavano la riga del testo. Con lo stesso corpo e Times New Roman o Arial il
risultato non cambia; con Calibri, o con un testo più grande o più piccolo dello stile, sì.

Scarto residuo: un twip in alcuni casi. Non misurati: paragrafi di soli spazi o sole tabulazioni.

## Allineamento verticale nelle celle (L-HFTBL-2)

Sonda `sonda656.py`, 72 casi su 72 (testata e corpo a confronto). Le celle di testate e piè di
pagina si allineano come quelle del corpo: l'altezza di ogni cella comprende lo spazio dopo del suo
ultimo paragrafo e la parte d'interlinea oltre 1,0. La cella più alta fa la riga, le altre si
centrano o scendono in quella misura. La versione precedente della regola (lo spazio dopo escluso)
veniva da celle con lo stesso spazio dopo, dove le due letture coincidono. Caso reale: L6-115.

## Immagini agganciate in una cella (L-HFCELLIMG)

Sonda `sonda655.py`, 20 casi su 20. L'immagine parte dal testo della sua cella e dalla cima del suo
paragrafo, qualunque sia l'origine dichiarata (`column`, `margin`, `page`; `paragraph`, `margin`,
`page`); con `page` in orizzontale parte dal bordo della cella, senza il margine interno. Segue
l'allineamento verticale della cella. Caso reale: L6-115 (il marchio della licenza).

**Lacune:** immagini dietro il testo o ritagliate, allineate con una parola chiave, più larghe
della cella; `layoutInCell="0"`.

Le due misure valgono anche per le tabelle nei riquadri di testo (`sonda657.py`, 30 casi su 33).
**Lacune:** il paragrafo che segue la tabella in un riquadro perde il suo spazio prima; riquadri
ruotati (L5-211, dove la tabella resta fuori posto).

## Riquadri di testo agganciati in una cella (L-HFCELLBOX, 31 dicembre 2026)

Sonda `sonda665.py`, 27 casi su 36. Test: `engine/tests/hf_footer_img.rs`. Caso reale: L5-147 (il nome dell'azienda nella testata).

- Il riquadro parte dal testo della sua cella e dalla cima del suo paragrafo, con i propri scostamenti; cresce col testo se lo dichiara.
- Con `margin` in orizzontale parte dal margine sinistro della pagina; con `margin` o `page` in verticale dal margine superiore.
- `page` in orizzontale parte dal testo della cella, come `column`.

**Lacune:** il riquadro allineato con una parola chiave non si disegna (motivo dichiarato); quello che non lascia passare il testo
(`wrapSquare`, `wrapTopAndBottom`) si disegna ma non sposta le righe della cella. Un riquadro che sporge a sinistra della cella tiene il
testo con sé: LibreOffice lo stacca dal bordo, e quella stranezza non si copia.
