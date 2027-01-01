# R-24 — Tabulazione dopo il numero, colonne disuguali

> **Stato: ratificata** (24 dic 2026, delega del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici → LibreOffice
> → PDF → `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto).
> Serve per: `engine` (`compose.rs`), `layout` (`document.rs`). Sonde: `TMP\confronto\sonde\sonda32…40.py`.
>
> **Versione delle sonde:** LibreOffice **26.8.3.1**, installato il 6 dic 2026. I riferimenti G3 sono della
> **26.2.7.3**: l'effetto delle leggi implementate è stato misurato sul corpus contro quei riferimenti.

## 1. L-NUMSTOP — la tabulazione dopo il numero

La tabulazione che segue il numero di elenco è una tabulazione normale: il testo va al primo stop uguale
o successivo alla fine del numero, fra il rientro `left` (solo con geometria `hanging`; `w:firstLine` non
ne ha), lo stop del livello e gli stop `left` del paragrafo. Se non ne resta nessuno, vale la griglia
predefinita. Nessuna tolleranza: la precisione è di 1 twip.

Sostituisce la tolleranza di L-NUMTAB v2, che si basava su `ai-06-00186-v2-BASELINE.pdf`: quel PDF è del
nostro convertitore, non di LibreOffice, che mette «Teschl» a 1440 tw.
Non coperti: stop `center` e `right` dopo il numero.

Test: `number_stops.rs`, `numbering_tab.rs`. Casi reali: L3-071 (da B ad A), L5-227, L4-105, L5-202.

## 2. L-COLWRAP — ogni colonna va a capo alla sua larghezza

Con `w:equalWidth="0"` il testo va a capo alla larghezza della colonna in cui si trova, contata sulle
interruzioni di colonna esplicite. Per il testo che trabocca da solo nella colonna dopo vale L-COLFLOW.

### L-COLFIT — le colonne riempiono la pagina (27 dicembre 2026, LibreOffice 26.2.7.3)

Le larghezze dichiarate sono proporzioni. Ogni colonna conta con **metà degli spazi** che ha accanto (lo spazio dopo l'ultima
non conta): questa misura diventa ⌊⌊misura·65535/somma⌋·area/65535⌋, con area = pagina meno margini. Gli spazi restano quelli
dichiarati. Vale anche quando la somma torna: l'inizio di una colonna può arretrare di 1 twip.
Evidenza: `sonda374.py`, 30 forme, entro 1–2 twip.

### L-COLFLOW — il testo che trabocca (27 dicembre 2026, LibreOffice 26.2.7.3)

Ogni riga va a capo alla larghezza della colonna in cui si trova; la coda di un paragrafo a cavallo si ricompone alla larghezza
nuova. Il controllo di vedove e orfane guarda la coda **ricomposta**: se resta di una riga, il paragrafo le cede un'altra riga
della colonna di partenza; se lì ne resterebbe una sola, passa tutto nella colonna nuova.

Il motore lo impara dalle pagine: ricompone il documento finché le colonne sono stabili (al massimo 24 volte, solo se le
colonne hanno larghezze diverse) e, quando un paragrafo torna in un posto già avuto, lo fissa con questa regola (`columns.rs`).
Evidenza: `sonda375.py` (80 su 80), `sonda373.py` (da 0 a 45 su 48). Caso reale: L5-187 (da C a B).

**Lacune:** paragrafi con tabulazioni, immagini o testo accanto a un oggetto che continuano nella colonna nuova; tabelle in
colonne diverse.

Test: `column_wrap.rs`. Casi reali: L5-227 (da D a C), L5-187.

## 3. L-COLDEEP — la sezione dopo le colonne

Una sezione continua dopo le colonne parte dal fondo della colonna più lunga. La spaziatura al confine è
quella dell'ultimo paragrafo in ordine di testo. Un'interruzione di colonna in testa a un paragrafo non
lascia nessuna riga vuota nella colonna precedente.

Test: `column_deepest.rs`. Caso reale: L5-227.

## 4. L-WAVG — scala dei caratteri `w:w`

avg = `xAvgCharWidth` / upem × corpo in twip; B = avg arrotondato, dove si sale già da una soglia fra 0,415 e 0,422;
fattore = ⌊B·N/100⌋ / avg. Il divisore è la larghezza **esatta** (`sonda225.py`, 26 dic 2026: 490 casi su 490 entro 1,6 twip
su 100 lettere, sette font, sette corpi, dieci scale): la prima stesura usava 2·round(avg/2), con errori fino allo 0,8%.
Il fattore viene da `shaping::text_scale` (aggiunta a I-05 approvata il 24 dic 2026). 20 documenti usano `w:w`.

Test: `w_scale.rs`. Casi reali: L5-227, L5-200.

## L-WTRACK — spaziatura e giustificazione fuori dalla scala (26 dicembre 2026)

La scala `w:w` moltiplica solo la larghezza naturale dei caratteri. La spaziatura `w:spacing` si aggiunge **dopo**, intera, a
ogni carattere (`sonda223.py`: +9 twip per lettera all'80% come al 150%); lo stesso vale per lo spazio in più delle righe
giustificate, che così arrivano al margine. Casi reali: L5-200, L5-227.

Test: `engine/tests/w_scale.rs`.

## L-WSTRETCH — la scala allarga le lettere (26 dicembre 2026)

Con `w:w` LibreOffice stira la **forma** dei caratteri nella direzione della riga, non solo le distanze: il fattore nella
matrice del testo è ⌊B·N/100⌋ / D con D = 2·round(avg/2) (`sonda225.py`, 490 casi su 490). È vicino a quello delle distanze
(L-WAVG, divisore esatto) ma non uguale. Prima disegnavamo lettere normali più distanti fra loro.

Casi reali: L5-200, L5-227, L4-091. **Lacuna:** corsivo simulato insieme alla scala non misurato.

Test: `pdf-out/tests/synthetic_style.rs`, `engine/tests/w_scale.rs`.

## L-COLBALANCE — colonne pareggiate prima di una sezione continua (28 dicembre 2026, LibreOffice 26.2.7.3)

Quando dopo una sezione a più colonne ne viene una **continua**, nella pagina in cui la prima finisce le colonne sono alte quanto basta a contenere
tutto: l'altezza è la **minima** per cui il contenuto entra ancora in quella pagina. Le pagine precedenti restano piene. La sezione seguente comincia
sotto la colonna più lunga. Se invece segue una sezione su pagina nuova, o il documento finisce, le colonne si riempiono in ordine.

- Un'interruzione di colonna si rispetta: si pareggia quel che resta.
- Nelle colonne pareggiate `w:widowControl` non conta: una riga può restare sola.
- Le righe di tabella si dividono fra le colonne come i paragrafi.

### L-COLREFLOW — colonne pareggiate di larghezza diversa (1 gennaio 2027, LibreOffice 26.2.7.3)

L'altezza è la minima per cui il testo, **ricomposto** alla larghezza di ogni colonna, ci sta. Se il motore oscilla fra più divisioni, tiene la più
corta fra quelle che reggono: quelle che, ricomposte, non chiedono colonne più alte. Evidenza: `sonda705.py`, da 50 a 64 casi su 72.
Test: `engine/tests/column_wrap.rs`. Caso reale: L5-53 (pagina 3).

## L-COLTOP — l'inizio delle colonne a metà pagina

Lo spazio sopra il **primo paragrafo** di una sezione continua a più colonne sta sopra **tutte** le colonne, non solo sopra la prima. Anche una
tabella che prosegue nella colonna seguente riparte da lì (prima ripartiva dal fondo della sezione precedente, senza quello spazio).

Evidenza: `sonda484.py` (20 varianti di L5-187, tutte uguali), `sonda485.py` (35 su 35), `sonda486.py` (41 su 42). Documento: L5-187 da B ad A.
Test: `layout/tests/section_continuous.rs`.

**Lacune:** colonne di larghezza diversa con la prima più stretta (`sonda705.py`): può restare una riga in più; pagine con note a piè di pagina, che restano
riempite in ordine e non sono state misurate.

## 5. L-NEGGRID — le tacche a sinistra del margine (31 dicembre 2026)

Sonda `sonda666.py` (LibreOffice 26.2.7.3), 31 casi su 36. Test: `number_stops.rs`, `tab_stops.rs`. Caso reale: L5-147.

- Le tacche predefinite continuano a sinistra del margine, a multipli di 720 tw, e il margine stesso è una tacca.
- Dopo un numero di elenco che finisce a sinistra del margine il testo va **sul margine**, anche se prima ci sarebbe un'altra tacca.
- In un paragrafo con la prima riga sporgente (`w:hanging`) il testo dopo la tabulazione parte dal rientro anche quando è zero o negativo.

**Lacune:** una riga che comincia esattamente su una tacca negativa resta ferma in LibreOffice e da noi va alla successiva;
riquadri di testo, celle e testate non hanno le tacche negative.
