# R-32 — Riga di tabella con altezza minima divisa fra due pagine

> **Stato: ratificata** (25 dic 2026, delega del committente) · 25 dic 2026 — sonda63 su LibreOffice 26.8.3.1, 14 casi
> (nessun sorgente LibreOffice letto né tradotto). Serve per: `layout` (`document.rs`).

## L-SPLITFLOOR

Quando una riga con `w:trHeight` di tipo `atLeast` si divide:

- il primo pezzo è alto quanto il suo testo oppure, se è di più, quanto l'altezza minima, **fermandosi al fondo della pagina**;
- il resto della riga è alto quanto il suo testo oppure, se è di più, quanto manca all'altezza minima.

Prima il primo pezzo finiva sempre al testo e lo spazio mancante passava tutto alla pagina dopo.
Una riga senza altezza minima si comporta come prima. Test: `atsplit.rs`. Caso reale: L4-131.

## Misurato ma non ancora fatto

Una riga con altezza minima maggiore di una pagina intera, che non si divide: LibreOffice la taglia al fondo della pagina.

## L-SPLITMARGIN — il margine inferiore resta sulla prima pagina

Il pezzo di riga che resta sulla pagina finisce con il **margine inferiore della cella** (il più grande della riga, di tabella
o di cella, anche se è di un'altra cella). Una riga di testo resta quindi solo se sotto di lei ci stanno anche il margine e il filetto.
Con un'altezza minima ancora da consumare il pezzo arriva comunque a fondo pagina.

- Sonda 129: 126 casi su 126 (margine 0, 85, 200 twip; margine di tabella, della cella, dell'altra cella; altezza minima 0, 113, 1300).
- Riferimenti: L5-232 pagina 3 (margine 100), L4-161 pagina 9 (margine 85), L4-101 pagina 1 (margine 113).
- In una riga con una cella vuota, lo sforamento dovuto al solo margine taglia tutte le celle alla stessa altezza (L4-101).

## Le due versioni di LibreOffice non concordano

Quando il testo di una riga ci sta e sborda solo lo spazio dopo del paragrafo:

- la **26.8.3.1** (installata, usata per le sonde) porta l'ultima riga di testo sulla pagina dopo (sonde 125, 126, 127);
- la **26.2.7.3** (quella dei PDF di riferimento) lascia tutto il testo dov'è e taglia lo spazio (L4-163, pagina 1).

Noi teniamo il testo, ma apriamo un pezzo vuoto sulla pagina dopo: va tolto seguendo il riferimento, non la sonda.
Da fare: serve la 26.2.7.3 per misurare i casi intermedi.

## L-SPLITLAST — l'ultima riga segue il suo spazio dopo (26 dicembre 2026)

Il testo della riga di tabella ci sta, lo spazio dopo dell'ultimo paragrafo no:

- la cella con almeno due righe di testo sulla pagina porta **l'ultima** sulla pagina seguente, con il suo spazio dopo;
- la cella con una sola riga la tiene, e sulla pagina seguente si apre il pezzo vuoto già noto;
- non contano il numero di paragrafi, l'allineamento verticale e l'altezza minima già raggiunta.

Estesa e precisata qui sotto (seconda errata).

Evidenza: `sonda173.py`, 45 casi su 46 (nell'altro il pezzo è 0,6 pt più basso).
Riferimenti 26.2.7.3: L6-237 pagina 19 (da C ad A), L4-114 pagina 1, L5-192.

La riga di **una sola cella** segue L-ONECELL (in fondo).

## L-FLOATMIN — nelle tabelle flottanti (26 dicembre 2026, LibreOffice 26.2.7.3)

In una tabella flottante (`w:tblpPr`) una riga con altezza minima si divide **solo se l'altezza minima ci sta** nello spazio
rimasto sulla pagina; altrimenti passa intera alla pagina seguente, anche se è la prima riga della tabella e anche se il minimo
supera la pagina. Le tabelle nel flusso seguono invece la regola in cima a questo documento.

Evidenza: `sonda202.py` (60 casi, i 30 delle tabelle ferme già giusti), `sonda203.py` (36 casi). Documento: L4-162.
**Lacuna:** con un minimo più alto della pagina apriamo una pagina vuota in più. **Non imitato:** con una tabella che apre sotto un testo e un minimo poco più alto dello spazio LibreOffice perde del testo (2 casi).

## L-NESTSPLIT — la tabella annidata si divide per righe (26 dicembre 2026, LibreOffice 26.2.7.3)

La tabella annidata che non sta nello spazio rimasto **si divide**, come una tabella qualsiasi (prima la spostavamo intera):

- fra le righe; una riga annidata alta si divide fra le sue linee, e con `w:cantSplit` passa intera;
- vale a ogni livello di annidamento e in più celle della stessa riga, ognuna per conto suo;
- il pezzo si chiude con il bordo inferiore della tabella annidata: **anche quel bordo deve starci**;
- se non ci sta nemmeno la prima riga, la tabella passa intera;
- il `w:cantSplit` della riga **esterna** sposta tutto, come prima;
- la riga `w:tblHeader` di una tabella annidata non si ripete.

Evidenza: `sonda235.py`, 95 casi su 96, tratti dei bordi compresi in tre casi confrontati. **Non imitato:** nel caso `triplo-56`
LibreOffice perde cinque righe di testo; noi le mostriamo. Documento: **L4-124, da D a B** (9 pagine → 8, come LibreOffice).

**Lacune:** la tabella annidata **flottante** resta intera; una riga annidata a cui non sta solo lo spazio dopo passa intera
(nessuna delle due è misurata). Test: `layout/tests/nested_tables.rs`. Il vecchio test che faceva uscire la tabella dalla pagina
era una lacuna dichiarata e mai misurata: riscritto sulla misura.

## L-ROWBORDER-FIT — il bordo inferiore deve starci (26 dicembre 2026, LibreOffice 26.2.7.3)

Una riga con altezza **minima** resta sulla pagina solo se ci sta la sua scatola (bordo superiore, margini, altezza) **più il
bordo inferiore**; il confronto è inclusivo. Con altezza **esatta** il bordo può sporgere.

Evidenza: `sonda273.py`, bordi da 0,5, 1, 3 e 6 pt: lo scarto misurato era sempre lo spessore del bordo (10, 20, 60, 120 tw);
`sonda274.py` per le righe esatte. Documento: L5-172. Test: `layout/tests/atsplit.rs`. La prova `rowfit_decl.rs` leggeva il
residuo dal nostro stesso impaginatore, con 32 twip dichiarati non spiegati: aggiornata sulla misura diretta.

**Lacuna** (`sonda272.py`): se **tutte** le colonne di una regione sono unite LibreOffice divide le righe riempiendo la pagina
fino in fondo; noi spostiamo la riga intera. Il testo resta tutto; cambia l'altezza del pezzo e, a volte, la linea su cui si taglia.
**Lacuna** (`sonda274.py`): con altezza esatta e margini di cella LibreOffice disegna la riga più alta di quella dichiarata.

## L-SPLITLAST, seconda errata — ogni paragrafo della cella (26 dicembre 2026, LibreOffice 26.2.7.3)

In una riga con più celle, una riga di testo resta sulla pagina solo se ci sta **con l'eccedenza dell'interlinea e lo
spazio dopo** del suo paragrafo quando è:

- l'**ultima riga di un paragrafo qualsiasi** della cella, non solo dell'ultimo;
- la **prima riga dell'ultimo paragrafo** della cella.

Vale purché nel pezzo resti un'altra riga della stessa cella, e anche se un'altra cella della riga continua. Alle altre righe
basta il proprio posto. Se l'altezza minima della riga supera il fondo della pagina, il pezzo arriva comunque fin lì
(L-SPLITFLOOR) e lo spazio dopo **non conta** (caso reale: L4-149).
Evidenza: `sonda299.py` (675 su 675), `sonda300.py` (900 su 900), `sonda302.py` (591 su 600, scarti di un passo),
`sonda305.py` nelle tabelle normali (tutti i casi con paragrafi di 2 e 4 righe). Test: `atsplit.rs`.
Lacune: paragrafi tutti di una riga su più pagine (5 casi su 26); spazio prima nei documenti senza impostazioni di
compatibilità, dove LibreOffice somma i due spazi (`sonda301.py`).

## L-EMPTYSPLIT — riga con una cella vuota (26 dicembre 2026, LibreOffice 26.2.7.3)

- La riga passa **intera** finché il segno di paragrafo della cella vuota, con il **suo** spazio dopo, non ci sta. Dopo si divide
  come tutte le altre: lo spazio delle altre celle non conta.
- La cella **coperta** da un'unione verticale non è una cella vuota e non trattiene nulla.
- Se a sforare è solo la cella vuota, per l'eccedenza della sua interlinea, non c'è nulla da dividere: con un'altezza minima
  la riga passa intera (L2-031, pagina 1).

Errata dell'eccezione L-SPLIT-CONT, che bloccava la divisione con qualunque cella vuota e leggeva lo spazio delle altre.
Evidenza: `sonda298.py` (300 su 300), `sonda296.py`. Documenti: L2-024 (da B ad A), L4-108. Test: `table_split_fit.rs`, `atsplit.rs`.
Lacune: soglia più bassa di circa 30 twip con interlinea multipla; cella unita il cui testo finisce proprio in quella riga
(`sonda294.py`, casi `u5` e `u6`: LibreOffice sposta la riga intera).

## L-FLOATWIDOW — righe isolate nelle tabelle flottanti (26 dicembre 2026, LibreOffice 26.2.7.3)

Nelle celle di una tabella **flottante** (`w:tblpPr`) vale il controllo delle righe isolate: un paragrafo lascia almeno due
righe su ciascuna pagina, altrimenti passa intero; se una cella non può tenere nulla, passa tutta la riga della tabella.
Con `w:widowControl` a 0 le celle si dividono come nelle tabelle normali, dove il controllo **non** vale mai.
Evidenza: `sonda303.py` (546 su 546), `sonda304.py` (600 su 600). Documenti: L5-214, L4-101. Test: `atsplit.rs`.
Lacuna: quando la riga dura più pagine LibreOffice spesso rinuncia al primo pezzo e accorcia il secondo, senza una regola
riconoscibile; in due casi non termina nemmeno la conversione (`sonda305.py`).

## L-EMPTYHEAD — il paragrafo vuoto in testa a una cella non resta solo (27 dicembre 2026, LibreOffice 26.2.7.3)

Una cella comincia con un paragrafo vuoto e ha altro testo sotto. Se di quel paragrafo entra la riga ma **non il suo spazio dopo**,
la riga di tabella passa intera alla pagina seguente, anche quando il testo delle altre celle entrerebbe. Appena lo spazio
dopo entra, la riga si divide e il segno vuoto resta sulla pagina.

- Fa eccezione la riga con un'altezza minima che supera il fondo della pagina: si divide comunque.
- Un paragrafo con del testo in testa alla cella non trattiene la riga; un paragrafo vuoto più sotto nemmeno.
- La cella con soli segni vuoti segue L-EMPTYSPLIT, che non ha quell'eccezione.

Evidenza: `sonda335.py` (L4-108 spostato a passi), `sonda336.py`, `sonda337.py` (soglie a passo di un punto), `sonda338.py`.
Test: `table_split_fit.rs`. Documento: L4-108, pagina 7.
Lacune: cella che apre un'unione verticale o contiene una tabella (non misurate); scarti di 1-2 punti attorno all'altezza minima.

## L-MERGEDSLOT — lo spazio dopo rimasto indietro, accanto a una cella unita (27 dicembre 2026, LibreOffice 26.2.7.3)

Il testo di una riga entra nella pagina, il suo spazio dopo no, e accanto una cella unita in verticale ha ancora testo:

- sulla pagina seguente si apre comunque il pezzo vuoto della riga (L-SPLIT-CONT), come senza la cella unita;
- il testo della cella unita riprende **in cima a quel pezzo**, non nella riga dopo;
- sulla prima pagina il testo della cella unita si ferma dove finisce il testo proprio della riga.

Evidenza: `sonda333.py` (da 72 a 82 su 120), `sonda334.py` (con una nota, da 83 a 93 su 128), `sonda339.py` (102 su 120).
Test: `table_split_fit.rs`. Documento: L6-239.
Lacune: con un'altezza minima che entra LibreOffice non apre il pezzo vuoto; celle unite centrate e divise; la cella unita con
il testo tutto sulla pagina ma non il suo spazio dopo; riga di sole celle normali con spazio dopo molto lungo (`sonda339.py`).

## L-AFTERROOM — il paragrafo rioccupa il suo posto (27 dicembre 2026, LibreOffice 26.2.7.3)

Di una cella sta sulla pagina **un solo paragrafo di una riga**, il suo spazio dopo no, e sotto ci sono altri paragrafi. Se la
riga di tabella non dichiara un'altezza, sulla pagina seguente il resto della cella comincia più in basso, dopo un vuoto alto
quanto quel paragrafo con il suo spazio dopo. Con un'altezza minima già raggiunta il resto comincia in cima.

Evidenza: `sonda337.py` e `sonda338.py` (tutti i casi senza altezza), nessuno scarto nuovo in `sonda299.py`, `sonda300.py`, `sonda302.py`;
`sonda305.py` da 146 a 153 su 219. Test: `table_split_fit.rs`. Lacuna: `w:contextualSpacing` non misurato (resta come prima).

## Misurato e non riprodotto — l'ultima riga di un paragrafo accanto a un'altra cella (27 dicembre 2026, LibreOffice 26.2.7.3)

L-SPLITLAST vale per 1.075 casi su 1.080 anche con margini di cella e tabelle flottanti (`sonda350.py`). LibreOffice però tiene la
riga, anche se il suo spazio dopo non entra, in alcuni casi che dipendono dall'**altra** cella (`sonda353.py`, `sonda354.py`, `sonda355.py`):

- le due celle finiscono entrambe il loro testo sulla stessa riga e lo spazio dopo non entra in nessuna delle due: restano entrambe;
- è l'ultima riga della cella e l'altra cella, che continua, si ferma alla stessa altezza: resta.

Il caso di L4-101, pagina 3, è spiegato da L-CLEANCUT (in fondo).

## L-ONECELL — la riga di una sola cella (27 dicembre 2026, LibreOffice 26.2.7.3)

Il testo della riga entra nella pagina, lo spazio dopo dell'ultimo paragrafo no:

- **con un'altezza minima** più bassa del fondo della penultima riga di testo, o senza: l'ultima riga passa alla pagina
  seguente con il suo spazio dopo, come nelle righe a più celle (L-SPLITLAST);
- **con un'altezza minima** che supera quel punto: il testo resta e lo spazio dopo si perde. Sulla pagina seguente va solo
  ciò che manca all'altezza minima; se non manca nulla, comincia subito la riga dopo;
- una riga di testo sola resta sempre; il suo spazio dopo si perde solo se l'altezza minima, maggiore del testo, sta nella pagina;
- `w:cantSplit` porta via tutto, come prima. Tabelle flottanti e annidate restano com'erano.

Evidenza: `sonda385.py` (da 68 a 98 su 123), `sonda387.py` (soglie a passo di mezzo punto: giusti tutti i casi con spazio dopo
di 100 e 200 twip e due o tre righe, tranne un passo). Documento: L4-163 pagina 1. Test: `layout/tests/atsplit.rs`.
Lacune: con uno spazio dopo di 400 twip LibreOffice a volte sposta la riga intera; il pezzo vuoto dopo una riga di testo sola è
più basso di circa 7 pt.

## L-CLEANCUT — una cella più a destra che si ferma fra due paragrafi (27 dicembre 2026, LibreOffice 26.2.7.3)

Eccezione a L-SPLITLAST. L'ultima riga di un paragrafo, il cui spazio dopo non entra nella pagina, **resta** se l'ultima cella
della riga che continua sulla pagina seguente:

- sta più a destra;
- si ferma esattamente fra due paragrafi, con almeno una riga di testo già sulla pagina;
- non arriva più in basso della riga in questione.

Una cella pulita più a sinistra, una cella finita o una ferma a metà paragrafo non cambiano nulla. In una tabella flottante il
paragrafo che, lasciando l'ultima riga, se ne andrebbe intero (due o tre righe, controllo delle vedove) passa comunque.

Evidenza: `sonda388.py` (da 248 a 323 su 390), `sonda389.py` (126 su 144, tre celle e tabelle flottanti), nessuna sonda precedente
peggiorata. Documento: L4-101, pagine 3-9. Test: `layout/tests/atsplit.rs`.
Lacune: se la cella pulita arriva più in basso le misure discordano (con paragrafi di quattro righe a volte resta) e si tiene la
regola generale; le tre righe del paragrafo flottante non sono misurate.

**Non imitato:** in L4-101, pagina 10, LibreOffice sposta intera una riga che divide se la tabella flottante ha meno righe **dopo**
(`sonda390.py`, `sonda391.py`: divisa con al massimo tre righe seguenti, intera con quattro o più). Il risultato dipende
dai suoi passaggi ripetuti e non dalla pagina: nessuna regola locale lo descrive.

## L-CUTBORDER — i bordi di una tabella divisa fra due pagine (27 dicembre 2026, LibreOffice 26.2.7.3)

Al taglio ogni riga disegna i propri bordi, come sempre. Dove la riga non ne ha:

1. **La prima parte si chiude col bordo superiore** della tabella: ogni cella dell'ultima riga della pagina prende il bordo
   alto della cella di riga 0 che copre la sua prima colonna. Non succede se il taglio cade dentro la riga 0.
2. **L'ultima parte si apre col bordo inferiore**: ogni cella prende il bordo basso della cella dell'ultima riga della tabella.
   Con un'intestazione ripetuta non succede, perché la pagina si apre con l'intestazione.
3. Le parti in mezzo restano aperte.

Il tratto è centrato sul taglio, con spessore, colore e stile del bordo copiato, e **non occupa spazio**: il testo resta dov'è.
Se la pagina si apre con l'ultima riga della tabella, il tratto sta tutto sotto il taglio.

Celle unite in verticale:

- quella che tocca il taglio dall'alto non si chiude; se arriva fino all'ultima riga della tabella si chiude col proprio
  bordo basso, disegnato sotto il taglio;
- quando una cella unita attraversa il taglio fra due righe, sotto si riapre **solo lei**, centrata sul taglio; se la riga è
  tagliata a metà si riaprono tutte.

Evidenza: `sonda397.py` … `sonda400.py`, 54 casi su 59. Documenti: L2-042, L2-045, L2-049, L4-148. Test:
`engine/tests/cut_border.rs`.

**Lacune:** in quattro casi LibreOffice non disegna il bordo basso di una cella unita che viene dalla pagina prima; noi lo
disegniamo. Un `nil` dichiarato dalle celle contro `w:insideH` della tabella fa ancora posto a un bordo che non c'è. Tabelle
annidate non misurate.

## L-OPENWHOLE — la cella che non riesce ad aprirsi (28 dicembre 2026, LibreOffice 26.2.7.3)

Una riga si divide solo se **ogni** cella mette sulla pagina almeno la sua prima riga, con lo spazio prima. Se a una cella non riesce, la riga
passa **intera** alla pagina dopo, anche quando le altre celle avevano già posto per tutto il loro testo. Vale con e senza altezza minima, nelle
tabelle flottanti, accanto a celle unite in verticale e quando la cella comincia con una tabella annidata. Il testo di una cella unita in verticale
non conta.

Prima la regola valeva solo per la prima cella. Evidenza: `sonda458.py` (535 su 540), `sonda459.py` (413 su 426), `sonda460.py` (186 su 189).
Documento: L4-147 da B ad A. Test: `layout/tests/atsplit.rs`.

**Lacuna:** gli scarti rimasti sono righe che entrano o no per meno dello spessore di un bordo.

## L-NESTHEIGHT, L-NESTTAIL, L-NESTEXIT — altezze e code delle tabelle annidate (29 dicembre 2026, LibreOffice 26.2.7.3)

Da L4-92. Una tabella dentro una cella segue le stesse leggi di una tabella del corpo:

- **L-NESTHEIGHT.** Le sue righe rispettano `w:trHeight`: un minimo si misura dal bordo sopra la riga (570 twip danno un passo di
  580 con un bordo da mezzo punto), un'altezza `exact` lo comprende (570). Il testo si allinea (`w:vAlign`) nell'altezza dichiarata,
  e ciò che avanza sotto l'ultimo testo resta anche sotto la tabella che la ospita. Prima l'altezza era ignorata.
- **L-NESTTAIL.** Il paragrafo vuoto dopo una tabella annidata sparisce solo se è **l'ultimo della cella**. Se lo segue qualcosa
  (un altro paragrafo vuoto, del testo, un'altra tabella) occupa la sua riga, con le distanze che dichiara. Una tabulazione, uno
  spazio o un a capo lo rendono non vuoto. Prima il primo paragrafo vuoto spariva sempre.
- **L-NESTEXIT.** Sotto la tabella che la ospita si somma il bordo della tabella annidata solo se questa chiude la cella; con un
  paragrafo sotto conta solo il bordo della tabella esterna.
- **L-EXACTMARGIN** (da L4-100, vale per ogni tabella). Con `w:hRule="exact"` la riga è alta quanto dichiara **più il margine
  inferiore** delle celle; il bordo e il margine superiore stanno dentro l'altezza. Con un minimo si aggiungono entrambi, come prima.

Evidenza: `sonda526.py` (da 11 a 74 casi uguali su 76), `sonda528.py` (da 61 a 82 su 84). Test: `table_composition.rs`.

**Lacune:** un paragrafo vuoto che contiene solo un segnalibro resta, in LibreOffice (qui sparisce: il modello non porta i
segnalibri); un'altezza `exact` più bassa del testo taglia le righe annidate; il pezzo di una riga annidata divisa fra due pagine
non riceve l'altezza dichiarata.

## L-FLOATDEPTH — fin dove scende una tabella flottante ancorata alla pagina (29 dicembre 2026, LibreOffice 26.2.7.3)

Da L4-91. Una tabella flottante con `w:vertAnchor="page"` comincia a `w:tblpY` dal bordo della pagina. Il suo fondo dipende da
`compatibilityMode`:

- **modalità 14 o precedente:** scende per un'altezza intera dell'area di testo a partire da `tblpY`, quindi anche dentro il margine
  inferiore, ma mai oltre il bordo della pagina. Vale per **ogni contenuto**: righe intere, righe divise fra due pagine, tabelle annidate;
- **modalità 15:** si ferma al fondo normale del testo;
- se `tblpY` sta sopra il testo vale il fondo normale, e così per il pezzo che continua sulla pagina dopo e per le ancore `text` e `margin`.

**Errata di L-ROWFIT-BOTTOM** (nata in `layout`, mai descritta qui): applicava il fondo spostato in ogni modalità, ma solo alle righe
che entravano intere; una riga divisa si fermava sempre al margine.

Evidenza: `sonda536.py` (da 30 a 34 casi uguali su 54) e `sonda537.py` (da 34 a 56 su 64). Con l'ancora alla pagina le righe cadono
tutte sulla pagina giusta. Test:
`engine/tests/page_float_bottom.rs`, `layout/tests/rowfit_bottom.rs`.

**Lacune:** il paragrafo che segue una tabella ancorata alla pagina o al margine e divisa fra due pagine sta, in LibreOffice, in cima
alla pagina dopo, accanto alla tabella; qui finisce sotto (tutti gli 88 casi ancorati alla pagina e i 12 ancorati al margine; con l'ancora
`text` è giusto). È la lacuna già scritta in R-21. Con `w:vertAnchor="margin"` LibreOffice parte dal margine superiore della pagina; qui la tabella parte ancora dal testo
(12 casi di `sonda536.py`).
