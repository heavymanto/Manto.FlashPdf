# R-47 — Sillabazione automatica dell'inglese

> **Stato: ratificata** (27 dic 2026, delega del committente) — derivata in black-box (DOCX sintetici →
> LibreOffice 26.2.7.3 → PDF → misura; nessun sorgente o dizionario di LibreOffice letto né tradotto). Schemi:
> hyph-utf8 (ADR-0023). Serve per: `docx-model`, `docx-styles`, `shaping` (`hyphen.rs`), `engine`.
> Sonde: `TMP\confronto\sonde\sonda380.py`…`sonda384.py`.

## L-HYPHENATE

**Quando.** Il documento ha `w:autoHyphenation` attivo e il testo è in inglese: `en-US` e `en` usano gli schemi
americani, ogni altro inglese quelli britannici. Non si divide un paragrafo con `w:suppressAutoHyphens`, un testo con
`w:caps`, una parola tutta maiuscola se c'è `w:doNotHyphenateCaps`. `w:noProof` non conta.

**Dove si taglia una parola.** Dove lo permettono gli schemi, con almeno due lettere prima e tre dopo; ciò che chiude la
parola dopo l'ultima lettera (cifre, apostrofo) non conta. Punti, cifre, trattini bassi e apostrofi interni fanno parte
della parola e per gli schemi valgono come fine di parola (`recommendation-s.international`).

**Quale parola.** Solo quella in cui la riga trabocca, col taglio più a destra che entra insieme al trattino. Se nessuno
entra, si va a capo come senza sillabazione.

**Quando conviene.** Lo spazio libero dopo lo spazio che precede la parola deve superare la zona
(`w:hyphenationZone`, 360 twip se manca). `w:consecutiveHyphenLimit` limita le righe divise di seguito; assente o zero,
nessun limite. Un paragrafo che dichiara `w:suppressAutoHyphens w:val="0"`, da sé o dallo stile, non conosce né zona né
limite. Un taglio sul confine fra due formattazioni chiede che lo spazio superi la zona anche in quel punto.

**Il paragrafo che la chiede da solo (28 dicembre 2026).** `w:suppressAutoHyphens w:val="0"`, da sé o dallo stile, accende la sillabazione anche
se il documento non ha `w:autoHyphenation` o lo spegne. In quel caso non contano nemmeno zona, limite e `w:doNotHyphenateCaps`. Vale nel corpo,
nelle celle, nel piè di pagina e in ogni modalità. Evidenza: `sonda461.py`, 32 casi su 40; gli altri sono lingue diverse dall'inglese (lacuna qui
sotto), due tagli in una cella larga poche lettere e un testo in `w:caps`, che LibreOffice divide una volta sola. Documento: L4-156, 100% di righe
uguali.

**Indirizzi.** Un testo con `://`, che comincia con `www.` o che è un indirizzo di posta resta intero.

**Barra.** Dove si dividono le parole, la riga può finire dopo `/`, `?` o `!` senza la soglia di R-03; gli indirizzi la
mantengono.

Il trattino ha il carattere dell'ultima lettera della riga e si estrae come «-».

## L-CHARTHYPHEN — i titoli dei grafici (28 dicembre 2026, LibreOffice 26.2.7.3)

Il titolo di un grafico divide **sempre** le sue parole, anche se il documento non ha `w:autoHyphenation`: conta la lingua scritta nel testo del
titolo (`a:rPr lang`). Dividono anche le parole tutte maiuscole e quelle spezzate fra due tratti, che valgono come una parola sola.

Evidenza: `sonda462.py`, dove 21 titoli su 24 in inglese hanno almeno una parola divisa. Caso reale: L5-225. Test: `engine/tests/chart.rs`.

**Lacune:** il punto esatto coincide solo in parte (10 casi su 31): LibreOffice arrotonda la larghezza di ogni lettera del titolo, fino al 3% sulla
riga, e a volte si ferma una sillaba prima di noi. Si dividono anche le etichette delle categorie (un caso su tre); noi le lasciamo intere, come i
testi in altre lingue.

## Verifica

Parole singole: 1303 tagli britannici su 1303 e 1315 americani su 1325. Righe: 21 casi su 26 di `sonda380` e 78 su 80 di
`sonda382`; in `sonda384` celle, tabelle adattive, colonne, rientri, tabulazioni e salti di pagina sono identici.

## Lacune dichiarate

- Lingue diverse dall'inglese e testo senza lingua: LibreOffice li divide, noi no.
- Dieci tagli americani in più di LibreOffice (`ar-rangements`, `over-view`, `pipe-line`…).
- Parola a metà fra due formattazioni o due lingue: qualche riga diversa.
- Interruzione prima della barra rovesciata.

## L-SOFTHYPHEN — il trattino facoltativo (1 gennaio 2027, LibreOffice 26.2.7.3)

`w:softHyphen` e il carattere U+00AD segnano un punto dove la parola può continuare nella riga dopo. Il trattino si vede **solo** se la riga
finisce lì, e deve starci anche lui; altrimenti non occupa posto. Fra più punti vale l'ultimo che ci sta. Non conta la lingua, né se il documento
chiede la sillabazione.

Evidenza: `sonda706.py`, 808 casi su 952. Test: `engine/tests/soft_hyphen.rs`. Casi reali: L5-118, L4-97, L5-104, L4-89, L4-43.

**Lacune:** segno in testa a una parola o dopo un altro trattino (LibreOffice ne disegna uno in più); segno davanti a `/`; segno di corpo diverso
dal testo, che LibreOffice disegna col corpo suo.
