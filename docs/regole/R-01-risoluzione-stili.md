# R-01 — Risoluzione degli stili: cascata e precedenze

> **Stato: ratificata** · 9 nov 2026 — derivata black-box (misure sul corpus DOCX,
> ground truth del generatore e `pdffonts` sui PDF golden; il sorgente LibreOffice non
> è mai stato letto). Le decisioni D1–D10 (§9) sono ratificate.
> Serve per: la risoluzione degli stili (crate `docx-styles`) · Test: L1 (5 file di
> `features\` — f-01, f-02, f-03, f-06, f-07 — più fixture sintetiche).

## 1. Scopo

Definire che cosa significa, per gli stili (crate `docx-styles`), «le proprietà effettive di un paragrafo e di un run»:
da quali sorgenti nascono (default del documento, catena degli stili, tema, formattazione
diretta), in che ordine si applicano, come si fondono proprietà per proprietà, e quale
comportamento hanno i casi limite (riferimenti spezzati, cicli `basedOn`, dialetti Word
localizzati, attributi tema senza tema).

## 2. Origine della regola

Tre fonti, tutte lato banco (9 nov 2026):

1. **Censimento black-box del corpus** (19 file: 15 `features\`, 2 `synthetic\`, 2
   `laundered\`): styles.xml completo (docDefaults e 164 stili con `basedOn`/`link`/`next` e
   pPr/rPr serializzati), theme1.xml (fontScheme), uso effettivo in document.xml (istogrammi
   pStyle/rStyle, pattern di formattazione diretta), fontTable, `pdffonts` sui golden.
2. **Ground truth del generatore** (`scenarios.py`): quali stili e proprietà dirette ogni
   file dichiara di esercitare.
3. **`pdffonts` sui PDF golden**: i font che LibreOffice ha davvero impaginato — la conferma
   dall'esterno che la cascata dichiarata nel DOCX è quella che il rendering risolve.

## 3. Che cosa dice lo standard (ECMA-376 / ISO 29500)

Lo standard descrive la gerarchia delle sorgenti di formattazione — default del documento
(`w:docDefaults`), stile tabella, stile numerazione, stile paragrafo, stile carattere,
formattazione diretta — e definisce i meccanismi: `w:basedOn` (ereditarietà tra stili),
`w:default` su uno stile (predefinito del proprio tipo), `w:link` (abbinamento paragrafo ↔
carattere), `w:next` (stile del paragrafo successivo in editing), gli attributi tema di
`w:rFonts` (`asciiTheme` ecc. che puntano al fontScheme di theme1.xml), i tipi on/off
(ST_OnOff) e le unità (half-point per `w:sz`). Lo standard **non** copre ogni ambiguità di
merge (per esempio `w:ascii` e `w:asciiTheme` insieme): quei punti diventano decisioni
dichiarate (§9), da verificare al banco quando il corpus li eserciterà.

## 4. La regola — la cascata

La fusione è **proprietà per proprietà**: ogni sorgente dichiara solo le proprietà che
scrive; vince la dichiarazione della sorgente a precedenza più alta; «dichiarato da nessuna
parte» resta `None` (§4.6). L'ordine è fisso e unico per tutto il progetto.

### 4.1 Proprietà del paragrafo (`ParagraphProps`)

In ordine di precedenza crescente:

1. `w:docDefaults` / `w:pPrDefault` / `w:pPr`;
2. *(slot riservato allo stile tabella — fuori MVP, §6)*;
3. catena dello stile paragrafo: `w:pStyle` e i suoi `w:basedOn`, applicati **dalla radice
   alla foglia** (l'antenato prima, lo stile propio per ultimo);
4. `w:pPr` diretto del paragrafo.

Un paragrafo senza `w:pStyle` usa lo **stile predefinito del tipo** (`w:type="paragraph"` +
`w:default="1"`); se non esiste, quel livello è vuoto e restano docDefaults + proprietà
dirette.

### 4.2 Proprietà del run (`RunProps`)

In ordine di precedenza crescente:

1. `w:docDefaults` / `w:rPrDefault` / `w:rPr`;
2. *(stile tabella — fuori MVP)*;
3. **rPr della catena dello stile paragrafo** (radice → foglia): lo stile paragrafo forma i
   run oltre al segno di paragrafo;
4. rPr della catena dello stile carattere (`w:rStyle`, radice → foglia);
5. `w:rPr` diretto del run.

Un run senza `w:rStyle` usa lo stile carattere predefinito (`DefaultParagraphFont` e
equivalenti: di norma vuoto).

### 4.3 La catena `basedOn`

- Si segue da foglia a radice e si applica da radice a foglia.
- `w:link` e `w:next` **non partecipano alla risoluzione**: `link` serve ad applicare uno
  stile come formato carattere (vedi D4), `next` è pura UI di editing.
- **Ciclo**: la catena si tronca al primo stile già visitato; nota nel report; mai errore,
  mai loop.
- `basedOn` verso uno stile inesistente: la catena finisce lì; nota nel report.
- `w:latentStyles` è ignorato del tutto (suggerimenti della galleria UI: 137 `lsdException`
  nel template python-docx, 367 nel dialetto Word dei laundered).

### 4.4 Font del tema (slot di `w:rFonts`)

Ogni slot (ascii, hAnsi, eastAsia, cs) si risolve così:

- attributo esplicito (`w:ascii`, `w:hAnsi`, `w:eastAsia`, `w:cs`) se presente → quel nome;
- altrimenti attributo tema: `majorAscii`/`majorHAnsi` → `majorFont`/`latin`,
  `minorAscii`/`minorHAnsi` → `minorFont`/`latin`, `(major|minor)EastAsia` → `(major|minor)
  Font`/`ea`, `(major|minor)Bidi` → `(major|minor)Font`/`cs`;
- entrambi presenti → vince il **tema** (L-ASCIITHEME, errata del 29 dic 2026 a D1): per `w:ascii`, in ogni punto della
  cascata (docDefaults, stili, run). Un riferimento sconosciuto (`w:asciiTheme="nessuno"`) lascia il nome esplicito; se
  il tema non risolve il riferimento, il nome esplicito non fa da riserva. Fra livelli diversi vale il più vicino al testo;
- parte tema assente o `typeface` vuoto → lo slot è non dichiarato a quel livello
  (l'ereditarietà prosegue) + nota.

`RunProps.font_family` riceve lo **slot ascii** (D5); la scelta dello slot per script del
carattere è dello shaping.

### 4.5 Semantica dei valori (parse, condivisa col parser I-02)

- **on/off** (`w:b`, `w:i`, `w:widowControl`, …): elemento assente = non dichiarato;
  `w:val` = `true`/`1`/`on` → acceso, `false`/`0`/`off` → spento. Lo «spento esplicito» è un
  valore, distinto dall'assenza.
- `w:sz`/`w:szCs`: half-point; `font_size` ← `sz` (D6).
- `w:color`: `w:val` esadecimale a 6 cifre; `themeColor`/`themeTint`/`themeShade` ignorati
  quando c'è `val` (D7); `auto` → non dichiarato + nota.
- `w:highlight`: nome ST_HighlightColor → RGB della tavolozza Word (il corpus esercita solo
  `yellow` in f-03 → `FFFF00`).
- `w:u`: `single`/`double`/`dotted`/`dashed`/`wavy`; `none` → spento, vince sullo stile (D8).
- `w:jc`: `left`/`start` → Left, `center` → Center, `right`/`end` → Right, `both` →
  Justify; altri valori → nota.
- `w:spacing`: `before`/`after` in twips; `line`+`lineRule`: `auto` →
  `Multiple(line/240)`, `atLeast` → `AtLeast(twips)`, `exact` → `Exact(twips)`.
- `w:ind`: `left`/`right`/`firstLine`/`hanging` in twips.
- `w:vertAlign`: `superscript`/`subscript`.

### 4.6 Che cosa la risoluzione NON materializza

- `None` resta `None`: «dichiarato da nessuna parte» è un'informazione che passa avanti; i
  default di rendering (per esempio il corpo quando il documento non dichiara `sz` da
  nessuna parte) appartengono al motore/layout, non alla risoluzione.
- Le proprietà dichiarate ma non rappresentate nel vocabolario I-02 (`w:kern`, spaziatura
  caratteri, `w:pBdr`, `w:outlineLvl`, `w:keepLines`, `w:lang`, varianti complex script, …)
  **non spariscono in silenzio**: finiscono, contate, nel report della risoluzione (D9).

## 5. Casi limite dichiarati

| Caso | Comportamento |
|---|---|
| `w:pStyle`/`w:rStyle` verso stile inesistente | Si risolve come se il riferimento non ci fosse (default del tipo) + nota. Mai errore (D2) |
| Ciclo `basedOn` | Troncamento al primo stile ripetuto + nota (D3) |
| `basedOn` verso stile inesistente | Catena troncata + nota (D3) |
| Due default per lo stesso `w:type` | Vince il primo (ordine documentale) + nota (D3) |
| `w:pStyle` verso stile di tipo diverso | Si usano i suoi pPr/rPr come se fosse del tipo richiesto + nota |
| `w:ascii` e `w:asciiTheme` insieme | Vince il tema (L-ASCIITHEME, §4.4) |
| Parte tema assente / `typeface` vuoto | Slot non dichiarato + nota (corpus: `ea` e `cs` del tema sono vuoti) |
| `themeColor` senza `w:val` | Colore non dichiarato + nota (D7; corpus: mai — `val` c'è sempre) |
| `w:rStyle` verso uno stile paragrafo | Si risolve attraverso lo stile carattere collegato da `w:link` (D4) |
| `w:rPr` del segno di paragrafo (`w:pPr`/`w:rPr`) | Saltato e contato; campo dedicato in I-02 del layout (D10; corpus: 0 occorrenze) |
| `w:numPr` dentro uno stile, senza `w:numId` | Ignorato (evidenza §7.7) |
| styleId localizzati (`Normale`, `Titolo`, …) | Nessuna corrispondenza per nome: `style_id` è opaco, il default si trova con `w:default` (evidenza §7.1) |

## 6. Che cosa questa regola NON copre

- **Stili tabella → proprietà di cella**: la cascata riserva lo slot (§4.1/§4.2) ma la
  risoluzione degli stili tabella è demandata a una regola futura.
- **Numerazione** (numPr → numbering.xml, stile numerazione): regola futura, post-MVP. `numPr` si
  porta nel modello come riferimento, non si risolve qui.
- **Colori tema** (clrScheme, tint/shade): D7; solo quando un caso reale li esigerà.
- **Sostituzione dei font**: R-10. Qui si risolvono solo i **nomi richiesti**.
- **Scelta dello slot per script del carattere** (incluso `w:hint`): shaping.
- **Contenuto di header/footer**: le parti header/footer usano la stessa cascata (f-13 ha
  `header1.xml`/`footer1.xml` con stile Header/Footer), ma il loro contenuto entra nel
  modello con R-09.
- **Parse delle proprietà dirette**: è del parser I-02 (§I-03); questa
  regola ne fissa la semantica dei valori (§4.5) e le precedenze (§4).

## 7. Evidenza raccolta (9 nov 2026, banco locale)

1. **Un template, due dialetti.** Tutti i 15 `features\` + 2 `synthetic\` condividono lo
   stesso styles.xml (164 stili, 137 lsd, fingerprint identico). I 2 `laundered\` hanno il
   dialetto Word (367 lsd) con **styleId localizzati**: `Normale`, `Titolo`, `Sottotitolo`,
   `Carpredefinitoparagrafo`… e document.xml che li referenzia (`laundered/leg-01`:
   `pStyle` `Titolo`/`Sottotitolo`). I golden dei due leg-01 usano **gli stessi font**
   (`pdffonts`: Calibri, Calibri-Italic, Cambria-Bold, Cambria in entrambi): la resa non
   dipende dai nomi degli id, solo dalla struttura.
2. **docDefaults e tema.** rPr: `rFonts` a tema (`minorHAnsi` ecc.) + `sz` 22; pPr:
   `spacing after=200 line=276 auto`. Tema: `major.latin = Calibri`, `minor.latin =
   Cambria` (verificato sull'XML grezzo di theme1.xml) → corpo in Cambria 11 pt,
   Title/Heading in Calibri.
3. **f-01** (Title + 9 paragrafi Normal, zero formattazione diretta): golden `pdffonts` =
   {Calibri, Cambria} — esattamente le due famiglie che la cascata predice (Title:
   `majorHAnsi` → Calibri, sz 52, color 17365D; corpo: `minorHAnsi` → Cambria, sz 22). I run
   di Title non hanno rPr diretto: le proprietà arrivano dallo **stile paragrafo** (§4.2.3).
4. **f-07** (Title/Subtitle/Heading1–4, nessun rPr diretto): `pdffonts` = {Calibri,
   Calibri-Italic (Subtitle `i`), Calibri-Bold (H1–H3 `b`), Calibri-BoldItalic (H4 `b+i`),
   Cambria (corpo)} — la catena `basedOn=Normal` + rPr di ciascun Heading spiega ogni font.
5. **L'esplicito vince sul tema.** f-02 (rFonts diretti Georgia/Trebuchet MS) e f-03
   (Consolas + `highlight yellow` + vertAlign + color): quei font compaiono nei `pdffonts`
   dei golden accanto a Cambria/Calibri ereditati.
6. **Zero rStyle e zero rPr del segno di paragrafo** su tutti i 19 file censiti: gli stili
   carattere e il mark rPr non sono esercitati dal corpus → fixture L1 sintetiche (D4, D10).
7. **Subtitle dichiara `w:numPr` con `ilvl=1` ma senza `w:numId`** (template python-docx):
   LibreOffice non renderizza alcun marcatore — f-07 sta nel gate testo ed è verde (un
   marcatore sarebbe comparso nel flusso `pdftotext`). Il numPr senza numId non è numerazione.
8. **Uso per file** (features, da document.xml): f-01 Title; f-02 Title + diretti
   b/i/u/sz/rFonts; f-03 Title + vertAlign/highlight/color/rFonts+sz; f-04 `jc`×10; f-05
   `ind`×9; f-06 `spacing`×7 + keepNext + widowControl; f-07 Title+Subtitle+Heading1–4
   (+keepNext×3); f-08/09 ListParagraph+numPr; f-10/11/14 Caption; f-12 Heading1×2 +
   pageBreakBefore; f-13 sole sezioni; f-15 tabs.

## 8. Esempio minimo

file: `features/f-01.docx` — atteso (calcolato a mano dall'XML):

- paragrafo **Title**: `spacing_after = 300` twips, `line_spacing = Multiple(1.0)`
  (240/240), `contextual_spacing = true`, il resto `None`/false; `pBdr` scartato e contato
  (D9). Run: `font_family = "Calibri"`, `font_size = 52` half-point, `color = 17365D`; il
  resto `None` (`kern` 28 e spaziatura caratteri 5 scartati e contati).
- i 9 paragrafi **Normal**: `spacing_after = 200` twips, `line_spacing = Multiple(1.15)`
  (276/240); run: `font_family = "Cambria"`, `font_size = 22` half-point, tutto il resto
  `None`.

file: `features/f-03.docx` — il run con `w:highlight w:val="yellow"` risolve
`highlight = Color{FF,FF,00}`; i run monospace risolvono `font_family = "Consolas"` con lo
`sz` diretto, scavalcano il tema e non ereditano Cambria.

## 9. Decisioni ratificate (9 nov 2026)

- **D1 — Ordine delle sorgenti** (§4.1/§4.2): docDefaults → stile paragrafo → stile
  carattere → diretto; lo stile paragrafo forma anche i run (prove: §7.3, §7.4). Gli slot
  stile tabella e stile numerazione restano riservati e vuoti fino a R-08/R-07. `w:ascii`
  esplicito vince su `w:asciiTheme`. **Errata del 29 dic 2026 (L-ASCIITHEME):** l'ultima frase non era misurata; le misure
  di `sonda524.py` (da 70 a 109 casi uguali su 117) e L4-138 dicono il contrario, vince il tema. Il resto di D1 non cambia.
  Lacune: `w:cs` con `w:cstheme` insieme, non misurato, resta «vince l'esplicito»; parte tema presente nel pacchetto ma
  senza relazione. Test: `resolve.rs`.
- **D2 — Stile sconosciuto**: fallback al default del tipo + nota, mai errore.
- **D3 — Catene malate**: ciclo → troncamento + nota; `basedOn` mancante → catena troncata
  + nota; doppio default → il primo + nota. Mai errori, mai loop.
- **D4 — rStyle su stile paragrafo**: si risolve via `w:link` verso lo stile carattere
  collegato; rStyle verso altri tipi → ignorato + nota. Corpus: zero rStyle (fixture L1).
- **D5 — `font_family` = slot ascii**. Gli slot hAnsi/eastAsia/cs si risolvono internamente
  ma il vocabolario I-02 non li espone (estensione via ADR quando servirà); l'eventuale
  divergenza da ascii è una nota del report.
- **D6 — Varianti complex script** (`szCs`/`bCs`/`iCs`): scartate e contate (`font_size` ←
  `sz`, `bold` ← `b`, `italic` ← `i`). Corpus: sempre identiche alla controparte.
- **D7 — `w:color`**: `w:val` vince; `themeColor` senza `val` → non dichiarato + nota;
  clrScheme fuori MVP.
- **D8 — `w:u val="none"`** (L-UNONE, rivista il 25 dic 2026) → `UnderlineStyle::None`: spegne la
  sottolineatura degli stili sotto. Prima valeva «non dichiarato». Nel corpus la usano così 23 documenti
  (caso reale L3-064, confrontato con LibreOffice).
- **D9 — Proprietà non rappresentate** → contate nel report della risoluzione (niente
  sparizioni silenziose); confluiranno nella lista unsupported dell'engine (I-08).
- **D10 — rPr del segno di paragrafo**: saltato e contato ora; campo dedicato in I-02 del layout
  (altezza dei paragrafi vuoti). Corpus: 0 occorrenze.
