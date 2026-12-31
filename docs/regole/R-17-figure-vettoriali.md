# R-17 — Figure vettoriali: immagini EMF e grafici DrawingML

> **Stato: ratificata** (24 dic 2026, ordine di merge del committente) · 24 dic 2026 — derivata su sola evidenza del banco (DOCX
> del corpus → LibreOffice 26.2.6.3 → PDF → operatori di pagina e `pdftotext -bbox`; nessun
> sorgente LibreOffice letto né tradotto). Serve per: `engine` (`figure.rs`, `emf.rs`,
> `drawing.rs`, `chart.rs`) · Test: `engine/tests/image_emf.rs`, `engine/tests/chart.rs`,
> `docx-model/tests/images.rs`.

## 1. L-FIGURE — il canale

Una figura vettoriale (EMF o grafico) è una mini-pagina PDF incorporata come Form XObject,
nello stesso canale delle immagini PDF. Il testo resta testo, le linee restano linee. Ordine di
disegno: bitmap, forme, testo.

**L-BEHIND (25 dic 2026, `sonda160.py`).** Ciò che sta dietro il testo (immagini con `behindDoc`, forme con z negativo, il
disegno di una figura) si dipinge prima di tutto il resto: sfondi di cella e di paragrafo e lettere restano sopra. Fino
alla 0.9.27 veniva dipinto dopo il testo e uno sfondo opaco lo copriva. Differenza voluta: LibreOffice perde
l'evidenziatura sopra un'immagine, noi la teniamo visibile.

## 2. L-EMF — immagini EMF

I bitmap a 16 bit senza maschere hanno cinque bit per colore (L6-115).

Penne, pennelli, poligoni, percorsi, testo e bitmap del metafile si disegnano nel rettangolo
dell'immagine. Scarto misurato rispetto al riferimento: 0,5-1 pt.

**Lacune dichiarate**: tratteggi, retini, ritagli non rettangolari (usano il loro rettangolo),
EMF+ puro, testo per indice di glifo.

## 2-bis. L-WMF — immagini WMF (28 dicembre 2026, LibreOffice 26.2.7.3)

Un metafile Windows con l'intestazione posizionabile è una figura vettoriale: ogni record (specifica pubblica MS-WMF) si riscrive
nel suo gemello EMF e segue L-EMF. Il riquadro e i punti per pollice vengono dall'intestazione, il modo è anisotropo.

- Il testo è in codepage 1252. Un font con charset 2 legge invece i byte nell'area privata U+F000–F0FF; **Symbol e MT Extra lo
  fanno qualunque charset dichiarino**.
- **MT Extra** (MathType) di solito manca: ogni codice diventa il suo carattere Unicode (`&` è la dieresi, `l` è ℓ, `h` è ℏ, `L` sono
  i puntini a mezza altezza…). Un codice senza corrispondente resta la casella vuota, come in LibreOffice.
- Un testo di figura che il suo font non sa disegnare prende la prima famiglia della scala dei simboli (L-SYMFALL, R-38) che ha
  tutti i suoi segni; il corpo e la linea di base restano quelli del font dichiarato.

Evidenza: `sonda490.py` (223 codici per tre charset, forme riconosciute da `sonda490b.py`); formule di L6-81 e L5-143 entro 0,3 pt.
Documento: L2-21 (da C ad A). Test: `engine/tests/image_wmf.rs`.
**Differenza voluta**: LibreOffice disegna alcune formule MathType come immagine a 300 punti per pollice, noi restiamo vettoriali.
**Lacune dichiarate**: metafile senza intestazione posizionabile, regioni, tavolozze, rapporti di giustificazione.

## 3. L-CHART — grafici DrawingML

Il grafico si disegna dai valori **in cache** nella parte, mai dal foglio incorporato.

| Grandezza | Misura | Evidenza |
|---|---|---|
| Margine esterno | 2% di larghezza e altezza | L5-225, L5-212 |
| Area del grafico senza `spPr` | bianca, bordo `D9D9D9` 0,75 pt | L5-225 |
| Assi e griglia senza `spPr` | `868686`, 0,75 pt | L5-231 |
| Tacca / distanza dell'etichetta | 1,5 mm / 1 mm | tutti |
| Scala automatica | passo 1/2/5·10ⁿ, al più 10 intervalli; un valore sull'ultima tacca aggiunge un intervallo (9 → 10) | L5-225, L5-231 |
| Spessore delle barre | passo / (k − (k−1)·overlap + gap) | L5-225, L5-231 |
| Torta con etichette esterne | diametro 70% dello spazio libero; torta ed etichette si centrano insieme | L5-225 |
| `layout` manuale di un'etichetta | spostamento in frazioni della pagina, con linea guida | L5-225 |
| Legenda laterale | centrata sull'intera altezza del grafico | L5-212 |
| Lato delle tacche | verso l'esterno; `crosses=max` lo inverte, l'asse opposto rovesciato lo inverte di nuovo | L5-207 |
| Dato mancante | interrompe la linea | L5-212 |
| Linea di serie: `a:ln` senza `w` / nessun `a:ln` | 1 pt / 2,25 pt | `sonda161.py` |
| Simboli delle serie | sempre pieni, del colore della linea, qualunque riempimento dichiarino | `sonda161.py`, L5-212 |
| Legenda di una linea | tratto di 8 mm a ogni corpo, simbolo di 0,6 volte il corpo al centro | `sonda162.py`, 8-20 pt |
| Altezza di riga dei testi | ascendente + discendente `hhea`, senza interlinea del font | `sonda163.py`, 3 font |
| Cornice | dentro il rettangolo del grafico, di mezzo spessore | L5-212 |
| `cap="all"` nel titolo | non si applica | L5-225 |

**Scelte diverse dal riferimento, volute**:

- il separatore decimale segue la lingua del grafico (`c:lang`), non quella della macchina: il
  riferimento scrive «4,5» in un documento inglese perché gira su un sistema italiano;
- i testi sovrapposti con `wrap="none"` si disegnano (il riferimento li perde, L5-212).

**Lacune dichiarate**: assi secondari, assi logaritmici e di date, tratteggi, linee di tendenza,
tabelle dati, sfumature (vale il primo colore); le varianti 3D si disegnano piatte. I tipi non
previsti (superficie, radar, bolle, azioni) restano un motivo `chart: …`.

## L-VMLNEST — gruppi VML annidati (26 dicembre 2026)

- Un `v:group` dentro un altro si colloca con `ancora + (locale − origine) × scala` del padre, a ogni livello.
- In una coppia (`coordorigin=",283"`) il numero omesso vale 0.
- Il gruppo interno eredita dal padre gli assi di riferimento e l'ordine di sovrapposizione.

## L-VMLGROUPINK — rettangoli e linee nei gruppi (26 dicembre 2026)

- `v:rect` senza testo e `v:line` dentro un gruppo si disegnano come le altre forme; una linea di lunghezza zero no.
- Nei gruppi DrawingML `a:noFill` dentro `a:ln` spegne la linea; la linea «nascosta» in `a:extLst` non conta.

Evidenza: L5-198 (da C ad A), L5-200, L5-204. Test: `docx-model/tests/vml_freeform.rs`, `group_lines.rs`, `engine/tests/vml_freeform.rs`.

## L-ZORDER — ordine di sovrapposizione delle caselle (26 dicembre 2026)

- Le caselle di testo ancorate di una pagina si dipingono in ordine crescente di `relativeHeight` (`z-index` nel VML);
  a parità vale l'ordine del documento.
- Con `behindDoc="1"` il valore passa sotto zero e conserva l'ordine relativo.

**Lacuna dichiarata**: l'ordine vale fra le caselle; fra immagini, caselle e figure resta quello fisso del disegno.

Evidenza: L5-204 pag. 3, L5-196 (SSIM 0,9824 → 0,9958). Test: `engine/tests/anchored_box.rs`.

## L-BOXTURN — caselle ruotate di un quarto di giro (26 dicembre 2026)

Misure: `sonda277.py` (DrawingML, 21 casi) e `sonda278.py` (VML, 18 casi).

- A 90° e 270° il contorno ruota attorno al proprio centro: larghezza e altezza si scambiano.
- Il testo **non** ruota: resta orizzontale, sulla larghezza e con l'allineamento verticale che aveva, e parte
  dall'angolo in alto a sinistra del contorno ruotato. Può quindi uscire dal riempimento.
- Il taglio delle righe in eccesso (L-BOXCLIP, R-29) usa l'altezza di prima della rotazione.
- A 180° non cambia nulla.
- La rotazione la dà la `mc:Choice`, anche quando a servire la casella è il gemello VML. La sola proprietà
  `rotation` dello stile VML non ha effetto su una casella di testo.

**Lacuna dichiarata**: gli altri angoli (la casella si disegna diritta).

**Misurato, non ancora implementato** (`sonda279.py`, `sonda280.py`; nessun documento del corpus): in una casella VML
senza gemello DrawingML lo spessore del bordo (`strokeweight`) si somma al margine interno su tutti e quattro i lati;
con `mso-fit-shape-to-text:t` il contorno cresce fino a contenere il testo, il margine e il bordo.

Evidenza: L5-204 (da C ad A). Test: `engine/tests/anchored_box.rs`.

## L-HRULE — la riga orizzontale di Word (27 dicembre 2026, LibreOffice 26.2.7.3)

Un `v:rect` in linea con `o:hr` e larghezza zero è la riga orizzontale di Word:

- è larga quanto la colonna del paragrafo e si disegna in cima alla sua riga, con l'altezza e il colore dichiarati;
- la sua riga di testo ha il **corpo del testo del paragrafo**, non quello del run né quello del segno di paragrafo;
- dietro un testo va a capo da sola, e il paragrafo conta quindi una riga in più.

Evidenza: `sonda386.py` (da 4 a 23 casi su 29). Documento: L4-163, dieci righe. Test: `engine/tests/horizontal_rule.rs`.
Lacune: altezza maggiore della riga di testo; interlinea sotto 1; larghezza dichiarata; testo dopo la riga (non misurato);
intestazioni e piè di pagina, dove resta larga zero.

## L-CHOICE-BOX — riquadro senza testo e colori con nome (27 dicembre 2026)

- Un riquadro `rect` senza testo prende il disegno dalla copia VML. Se la copia non dichiara alcun colore (Word tace il nero
  predefinito) il bordo è quello della forma DrawingML, purché ne dichiari colore e spessore. Il riempimento non si disegna.
- `fillcolor="white [3201]"` riempie di bianco: i nomi `white` e `black` valgono per il riempimento come già per il bordo.
  `filled="f"` lo spegne.

Documenti: L1-005 (due riquadri), L5-224 (caselle bianche sopra le figure). Test: `docx-model/tests/vml_rect.rs`.
Lacune: un riempimento opaco della forma DrawingML assente nella copia VML; le linee di richiamo dei fumetti `borderCallout1`.
