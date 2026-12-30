# R-48 — Segni di paragrafo nascosti (28 dicembre 2026, LibreOffice 26.2.7.3)

Un paragrafo con testo e con il segno di fine nascosto (`w:pPr/w:rPr/w:vanish`) si unisce al paragrafo seguente, sulla stessa riga.

## L-RUNIN — chi dà le proprietà alla riga unita

| Segno | Proprietà del paragrafo unito | `pageBreakBefore` del primo | `pageBreakBefore` del secondo |
|---|---|---|---|
| `w:vanish` | del **primo** | vale | i due paragrafi restano separati |
| `w:vanish` + `w:specVanish` | del **secondo** | non vale | porta a pagina nuova tutta la riga |

Per proprietà si intendono allineamento, rientri, spazi prima e dopo, interlinea.

**Errata** di L-HIDDENMARK (L-DIAG-215), che dava sempre le proprietà del secondo.

Con `w:specVanish` l'**interruzione di pagina in coda al paragrafo prima** non cambia pagina. Quel paragrafo resta, con la sua riga e i suoi
spazi. Con il solo `w:vanish`, o se dopo l'interruzione c'è altro (testo, un paragrafo vuoto), la pagina cambia.

Evidenza: `sonda465.py` (27 casi su 28), `sonda466.py` (12 su 26: dei 13 con `vanish` 12 sono uguali e uno
scarta di 1 pt; dei 13 con `w:specVanish` 12 scartano solo per lo spazio della prima lacuna), `sonda470.py` (24 su 24), `sonda471.py` (54 su 54), `sonda472.py`. Documento: L6-241, didascalie di pagina 15.
Test: `engine/tests/hidden_mark_merge.rs`.

## L-HIDDENEMPTY — il paragrafo vuoto con il segno nascosto (29 dicembre 2026)

Un paragrafo **senza contenuto** il cui segno ha `w:vanish` (non `w:specVanish`) per LibreOffice non c'è: niente riga, spazi prima e dopo,
bordi o sfondo. I paragrafi vicini si comportano come se fossero adiacenti. Vale nel corpo, nelle celle e nelle testate.

- Il suo `pageBreakBefore` passa al paragrafo seguente.
- **Eccezione:** il primo paragrafo subito dopo una **tabella flottante** è la sua ancora e tiene la riga, anche se nascosto. I nascosti
  che seguono spariscono.
- Un paragrafo con del testo nascosto ma con il segno visibile conserva la riga.

Evidenza: `sonda542.py` (54 casi su 70, erano 30), `sonda543.py` (30 su 35, erano 15), `sonda544.py` (54 su 54). Gli scarti rimasti
sono le lacune qui sotto. Documenti: L4-43, L5-132, L5-144, L5-145, L7-65.
Test: `engine/tests/hidden_mark_merge.rs`. Codice: `engine/src/hidden_mark.rs`, `drop_empty_marks`.

**Lacune:**

- una voce vuota e nascosta di un elenco **numerato** in una cella o in una testata (nel corpo vedi L-HIDDENCOUNT): LibreOffice non la disegna ma ne conta il numero; noi le diamo ancora la riga. Se
  l'elenco ha solo punti elenco la voce sparisce (30 dicembre 2026, `sonda589.py`, documento L4-48);
- una cella che contiene solo paragrafi nascosti è alta zero, da noi tiene una riga; lo stesso per un corpo che ha solo una tabella e
  un paragrafo nascosto;
- `pageBreakBefore` di un paragrafo nascosto seguito da una tabella: il paragrafo resta.

**Lacune di L-RUNIN:**

- con `w:specVanish` LibreOffice toglie gli spazi in coda al primo paragrafo, ma li tiene se prima dello spazio c'è l'ancora di un commento
  (`sonda467.py`); noi li teniamo sempre;
- spazio prima dichiarato dal primo paragrafo con `w:specVanish`: LibreOffice abbassa solo il suo testo (`sonda466.py`);
- catene di più `w:specVanish` chiuse da un paragrafo con `pageBreakBefore` (`sonda465.py`, 1 caso);
- le celle di tabella non uniscono i paragrafi.

## L-STYLEHIDDEN — testo nascosto da uno stile (30 dicembre 2026)

Stato: ratificata (30 dic 2026, delega del committente). Sonda `sonda579.py` (24 casi su 25), LibreOffice 26.2.7.3.

Il `w:vanish` di uno stile, anche ereditato da `w:basedOn`, nasconde il testo come quello scritto nel run:

- decide per primo il `w:vanish` del **run**, acceso o spento;
- poi lo stile di **carattere**: se dichiara qualcosa, in un paragrafo visibile nasconde solo quando è acceso; in un paragrafo nascosto dal
  proprio stile **mostra** il testo in ogni caso, acceso o spento;
- poi lo stile di **paragrafo**, compreso quello predefinito per chi non ne nomina uno;
- `w:vanish` nei predefiniti del documento non ha effetto.

Un paragrafo nascosto dal proprio stile che non mostra testo **non c'è** (L-HIDDENEMPTY), anche con `w:specVanish`. Se mostra del testo, o
se il suo segno ha `w:vanish` spento, tiene la propria riga e non si unisce al paragrafo seguente. Lo stile di carattere del segno di
paragrafo non conta.

**Lacuna:** due run nascosti e mostrati a vicenda dagli stili escono uniti in una parola sola invece che accostati; la posizione è giusta.

Documenti: L4-48 («Top of Form»), L5-55, L5-76. Test: `engine/tests/hidden_by_style.rs`. Codice:
`docx-model/src/parser/hidden_styles.rs`, interno al lettore: nessuna interfaccia cambia.

## Errata a L-RUNIN e L-HIDDENEMPTY: testo tutto nascosto (30 dicembre 2026, LibreOffice 26.2.7.3)

Stato: ratificata (30 dic 2026, delega del committente). Un paragrafo con il segno nascosto (solo `w:vanish`) il cui testo è **tutto nascosto**, anche dentro un collegamento, vale come
vuoto: non c'è, e il paragrafo seguente tiene il proprio stile, numero, rientri e spazi. Vale nel corpo e nelle celle. Basta uno spazio
visibile perché torni L-RUNIN (comanda il primo).

Evidenza: `sonda627.py` (43 casi su 58, prima 21; gli altri sono le lacune sotto). Documenti: L4-125, L4-131 (68 e 80 note nascoste), L4-48.

## L-HIDDENCOUNT — la voce nascosta di un elenco conta (30 dicembre 2026, LibreOffice 26.2.7.3)

Stato: ratificata (30 dic 2026, delega del committente). Una voce di elenco numerato vuota o tutta nascosta, con il segno nascosto, non si disegna ma **prende il suo numero** e fa ripartire i
livelli sotto. Vale prima di un paragrafo, di una tabella e da una sezione all'altra. Chiude, nel corpo, la prima lacuna di L-HIDDENEMPTY.

Evidenza: `sonda628.py` (24 casi su 30, prima 0). **Lacune:** nelle celle e nelle testate la voce tiene la riga; il numero del secondo paragrafo
unito da L-RUNIN non si conta (`sonda627.py`, casi `numB_*`).

## L-HIDDENPITCH — niente interlinea fissa sotto un testo nascosto (30 dicembre 2026, LibreOffice 26.2.7.3)

Stato: ratificata (30 dic 2026, delega del committente). Un paragrafo che ha del testo nascosto e non mostra altro che spazi prende la riga **naturale** al posto dell'interlinea esatta o minima.
Lo stesso per il paragrafo senza testo che segue uno sparito **con testo nascosto** (non se quello sparito era vuoto). L'interlinea
multipla vale sempre.

Evidenza: `sonda629.py` (123 casi su 126, gli altri sono celle con solo testo nascosto, che LibreOffice fa alte zero). Documenti: L4-48
pagina 24, L4-125 pagina 17.

Test delle tre leggi: `engine/tests/hidden_mark_merge.rs`. Codice: `engine/src/hidden_mark.rs`; nessuna interfaccia cambia.
