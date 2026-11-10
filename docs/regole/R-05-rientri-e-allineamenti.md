# R-05 — Rientri e allineamenti nel filo di spezzatura

> **Ratificata dal revisore umano** · 10 nov 2026 — bozza black-box del passo 0 di T11
> accettata in sessione con tutte le decisioni come proposte (D1–D5), su sola evidenza
> del banco (census + geometria x dei ref; nessun sorgente LibreOffice letto né
> tradotto). Serve per: T11 (larghezza riga in input a R-03, impaginazione I-06) ·
> T12 (rendering degli allineamenti) · Test: L1 unitari + L3 conteggio pagine ·
> Stato: **ratificata** — da qui si cambia solo con ADR.

## 1. Scopo

Definire come `w:ind` (left, right, firstLine, hanging) restringe il filo di
spezzatura di R-03 riga per riga, e chiarire che `w:jc` non partecipa alla spezzatura.
È la regola del «quanto è larga la riga e da dove parte».

## 2. Origine della regola

Due fonti, tutte lato banco (sessione T11 passo 0, 10 nov 2026; scratch in `TMP\t11\`):

1. **Census + geometria x** (`probe4_indents.py` → `probe4-report.txt`): per la fetta
   text-only (26 documenti), inventory di `w:ind`/`w:jc` diretti e da stile, con la
   posizione x0/x1 reale di ogni riga del ref (f-05: unica portatrice di indent
   dirette; offset misurati 36,0 e 28,35 pt).
2. **Classi L3 di T10** (`testbench\reports\lines-l3.txt`): 24 ¶ `hanging` + 3
   `first-line` divergenti perché la prima riga usciva dal filo — evidenza che gli
   indent devono entrare nella spezzatura (questa regola).

## 3. Che cosa dice lo standard (ECMA-376 / ISO 29500)

`w:pPr/w:ind` porta `w:left`, `w:right` (rientro del paragrafo), `w:firstLine`
(rientro addizionale della prima riga), `w:hanging` (rientro negativo della prima
riga: la prima riga sporge a sinistra). `firstLine` e `hanging` si escludono a vicenda
e `firstLine` vince se entrambi sono presenti. `w:jc` (left, center, right, both,
distribute) allinea le righe entro la larghezza disponibile. Lo standard non precisa
l'interazione con la spezzatura: la decide il golden (§4).

## 4. La regola

### 4.1 Larghezza del filo (D1)

La larghezza disponibile per la spezzatura (R-03) di una riga è:

```
larghezza_riga = larghezza_colonna − left − right        [twip]
```

con `left`/`right` risolti dalla cascata stili + dirette (contratto I-03,
`docx-styles`), per il paragrafo proprietario della riga.

### 4.2 La prima riga (D2)

Il margine sinistro effettivo della **prima riga** del paragrafo è:

```
prima_riga_left = left + firstLine        (se w:firstLine)
prima_riga_left = left − hanging          (se w:hanging)
```

`right` è invariato. Se entrambi `firstLine` e `hanging` sono presenti, vince
`firstLine` (semantica OOXML).

### 4.3 Le righe seguenti (D3)

Tutte le righe dopo la prima usano `left` (e `right`) come margini effettivi.

### 4.4 `w:jc` non spezza (D4)

L'allineamento (`left`/`both`/`right`/`center`) ridistribuisce lo spazio intra-riga
dopo la spezzatura: non cambia i punti di rottura né il numero di righe. Per T11 è
trasparente; T12 lo onora nel rendering. (Evidenza indiretta: il golden L3 di T10 ha
riprodotto il flusso righe dei ref giustificati — `both`, 62 ¶ nella fetta — con la
sola larghezza.)

### 4.5 Gli indent sopravvivono ai confini di pagina (D5)

A differenza della `before` (R-12 D4), gli indent **non vengono mai azzerati** a inizio
pagina o dopo interruzioni: la prima riga di una ¶ spezzata che continua in pagina
nuova è una riga interna (usa `left`, D3); la prima riga della ¶ usa il rientro di
prima riga in qualunque pagina cada.

## 5. Casi limite

- `firstLine` = `hanging` = assenti: prima riga e seguenti allo stesso filo (D1/D3).
- `hanging` ≥ `left`: la prima riga può raggiungere il margine sinistro della colonna
  (f-05: hanging 567 + left 567 → prima riga al filo, successive a +28,35 pt ✓).
- Riga di continuazione dopo `w:br` di riga: è una riga interna (D3), il rientro di
  prima riga non si riapplica.
- Larghezza residua nulla o negativa dopo gli indent: scatta il taglio d'emergenza di
  R-03 D7 (rete di sicurezza; assente nel corpus).

## 6. Non copre (fuori MVP / lacune dichiarate)

- Indent negativi che sconfinano nel margine della pagina (assenti nel corpus).
- `w:ind` risolto dal numbering (`w:numPr` con `w:ind` in `w:lvl`): il numbering non
  risolve indent nell'MVP — classe L3 T10 `numbering` (121 ¶, lacuna nota, numId
  dangling).
- `w:jc` distribute/justify-kashida e allineamenti verticali: post-MVP.
- Indent dentro tabelle/celle (fuori fetta T11).

## 7. Evidenza (black-box, 10 nov 2026)

- **f-05** (unica ¶ della fetta con indent dirette): `left=720` ×3, `firstLine=567`
  ×3, `hanging=567`+`left=567` ×3. Nel ref (`probe4-report.txt`): offset sinistri
  36,0 pt (= 720 twips) ×8 e 28,35 pt (= 567) ×8; delta prima-vs-precedente
  −28,4 ×5 e +28,4 ×4 → **firstLine sposta solo la prima riga (+28,35),
  hanging porta la prima riga a left−hanging** (prima riga al filo = 0, successive a
  +28,35) ✓ D2/D3.
- Stili con indent definiti nei template (List/List2/List3, ListParagraph left=720,
  IntenseQuote left=right=936): presenti in tutti i 16 template synthetic+features e
  nei 10 laundered (nomi localizzati), ma **non referenziati da alcun ¶ della fetta
  text-only** — lo sono nei documenti 03–10 (fuori gate T11, classi L3 T10).
- `w:jc` diretti nella fetta: `both` ×62, `right` ×5, `center` ×3 (probabili leg-01/02
  e features); nessun effetto sul flusso righe rispetto alla sola larghezza ✓ D4.
