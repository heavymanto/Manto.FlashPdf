# R-04 — Spaziatura verticale fra paragrafi

> **Ratificata dal revisore umano** · 10 nov 2026 — bozza black-box del passo 0 di T11
> accettata in sessione con tutte le decisioni come proposte (D1–D7), su sola evidenza
> del banco (sonde DOCX → LibreOffice 26.2.6.3 → PDF → poppler 25.07.0
> `pdftotext -bbox-layout` + corpus; nessun sorgente LibreOffice letto né tradotto).
> Serve per: T11 (impaginazione, contratto I-06) · Test: L1 unitari + L3 conteggio
> pagine della fetta text-only · Stato: **ratificata** — da qui si cambia solo con ADR.

## 1. Scopo

Definire lo spazio verticale fra due paragrafi consecutivi: come si combinano `w:after`
di A e `w:before` di B, quanto avanza un paragrafo vuoto, dove cade lo spazio rispetto
ad ascesa e discesa delle righe di confine, e cosa succede a inizio documento e a fine
pagina. È la regola del «quanto spazio c'è fra due paragrafi».

## 2. Origine della regola

Tre fonti, tutte lato banco (sessione T11 passo 0, 10 nov 2026; sonda scratch in
`TMP\t11\`, numeri salienti al §7):

1. **probe2a** (`probe2a-report.txt`): pagina singola A4, matrice after/before con i
   casi discriminanti max/somma/before-wins (18/6, 6/18, 12/12, 24/6), ¶ vuote semplici
   e con spacing, catena S26/vuota/S28, transizioni cross-size 11→26 e 26→11 pt,
   prima ¶ del documento con `before=18`.
2. **G-series di T10** (`TMP\t10\probe-report.txt`): 7 coppie di conferma (corpo
   Cambria del template, 12,90 di passo).
3. **Corpus** (`TMP\t11\probe3-report.txt`): gap ¶04→¶05 di leg-02 = passo 14,80 +
   10,00 (`after=200` del docDefaults, interlinea 1,15).

## 3. Che cosa dice lo standard (ECMA-376 / ISO 29500)

`w:pPr/w:spacing` porta `w:before` e `w:after` (twentieths of a point), più
`w:beforeAutospacing`/`w:afterAutospacing` e `w:contextualSpacing` (annulla lo spacing
fra ¶ dello stesso stile). Lo standard **non dice** se before e after di ¶ adiacenti si
sommino, quale dei due prevalga, né quanto occupi una ¶ senza run: questo lo decide il
golden, nero su bianco al §4.

## 4. La regola

### 4.1 Il confine fra due paragrafi (D1, D4)

Fra la riga ultima di A e la riga prima di B:

```
baseline_prima(B) = baseline_ultima(A) + D(riga ultima di A)
                                  + max( after(A), before(B) )    [twip]
                                  + A(riga prima di B)
```

con A e D di R-02 (ascesa hhea+gap, discesa hhea, per riga). Lo spazio fra i paragrafi
è il **massimo** fra `after(A)` e `before(B)`, non la somma (D1); la formula completa
(D4) colloca quello spazio **sopra** l'ascesa della prima riga di B e **sotto** la
discesa dell'ultima riga di A.

### 4.2 Ogni confine è indipendente (D2)

Il massimo è calcolato solo fra le due ¶ che si toccano. Gli spazi non si propagano:
una catena A(after=18) → vuota(0/0) → B(before=6) produce 18 + 6 di spazio totale, non
max(18, 0, 6) = 18 (evidenza S26/S27/S28: 50,35 = 13,45 + 12,90 + 18 + 6 ✓).

### 4.3 Il paragrafo vuoto (D3)

Una ¶ senza run visibili avanza di **un passo** (R-02) calcolato sul font e
sull'interlinea del segno ¶ (cascata pPr/rPr come per una riga qualunque); i suoi
confini partecipano a D1/D2 come tutti gli altri. Nel corpus il pilcrow eredita il
docDefaults (Cambria 11): una ¶ vuota senza override avanza col passo del docDefaults,
non col font delle ¶ vicine.

### 4.4 Inizio documento (D5)

La `before` della prima ¶ del flusso **è applicata**: baseline = text_top + before + A
(evidenza F01: 70,90 + 18,00 esatto su Cambria).

### 4.5 Fine pagina (D6, rinvio a R-12)

L'`after` della ¶ che chiude una pagina non consuma spazio: la pagina finisce lì. Il
comportamento della `before` a inizio pagina è governato da R-12 D4 (soppressa).

### 4.6 Unità (D7)

`w:before`/`w:after` sono twips; il layout calcola in twips interi (`round_twips`,
R-06). Il confine fra paragrafi è un numero intero di twip.

## 5. Casi limite

- **after e before entrambi assenti**: spazio = 0, le righe di confine si toccano
  (baseline_prima(B) = baseline_ultima(A) + D(A) + A(B), come fra righe dello stesso
  paragrafo — coerenza con R-02).
- **after = before**: vince il valore una volta sola (12/12 → 12, non 24).
- **¶ vuota a cavallo di fine pagina**: avanza di un passo e partecipa ai confini;
  se non entra, la pagina si chiude (R-12).
- **Prima riga del documento con before**: applicata (D5).

## 6. Non copre (fuori MVP / lacune dichiarate)

- `contextualSpacing`, `beforeAutospacing`/`afterAutospacing`: **zero occorrenze nel
  corpus** (censimento 78 documenti, `TMP\t11\census-pages.txt`) → non modellati.
- Spaziatura fra ¶ dentro tabelle o attorno a floating: fuori dalla fetta T11,
  post-MVP.
- Interazione con keepNext/keepLines a fine pagina: governata da R-12 D6/D7.

## 7. Evidenza (black-box, 10 nov 2026)

Sonda `probe2a` (A4, Cambria/Calibri, passo di riferimento 13,45 pt per le coppie
Calibri): spazio extra misurato = top-delta − passo:

| coppia | after_A | before_B | extra misurato | atteso (max) | somma |
|---|---|---|---|---|---|
| S03→S04 | 18 | 6 | **18,03** | 18 ✓ | 24 ✗ |
| S05→S06 | 6 | 18 | **18,03** | 18 ✓ | 24 ✗ |
| S07→S08 | 12 | 12 | **12,03** | 12 ✓ | 24 ✗ |
| S09→S10 | 24 | 6 | **24,03** | 24 ✓ | 30 ✗ |

- ¶ vuota (Calibri attorno, pilcrow Cambria): S11/[vuota]/S13 = 26,35 = 13,45 + 12,90 ✓
  (D3: passo del pilcrow).
- Collasso pairwise: S26(18)/[vuota]/S28(6) → extra totale 24 = 18 + 6 ✓ (D2).
- Cross-size 26 pt Calibri Light → 11 pt con before=24: baseline-delta 55,75 =
  6,50 + 24 + 25,22 ✓; 11→26 senza spacing: 28,03 = 2,75 + 25,22 ✓ (D4, con
  ricostruzione baseline via `winAsc` del canale, errata R-02).
- Inizio documento: F01 before=18 → 70,90 + 18,00 esatto (`probe2b-report.txt`, Cambria) ✓ (D5).
- Corpus: leg-02 ¶04→¶05 gap 24,80 = passo 14,80 + after 10,00 del docDefaults ✓.
