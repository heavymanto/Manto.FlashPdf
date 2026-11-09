# R-06 — Unità di misura, conversioni e arrotondamenti

> **Ratificata dal revisore umano** · 9 nov 2026 — bozza del passo 0 accettata in sessione
> con tutte le decisioni come proposto (D1–D5), su standard ECMA-376, implementazione
> esistente `mrp-units` (I-11, T06: 9 test L1) ed errata corrige ADR-0001. Nessun sorgente
> LibreOffice letto. Serve per: T07 (già applicata di fatto dal parser), T09 (metriche
> font), **T11 (layout: è lì che decide la fedeltà visiva)** · Test: L1 (fattori pinnati in
> I-11) · Stato: **ratificata — il codice di I-11 esiste già e resta valido**.

## 1. Scopo

Il vocabolario unico delle unità del progetto: che cosa misura OOXML (twips, half-point,
EMU e le unità minori), che cosa misura il PDF (punti), quali **fattori esatti interi**
legano le due estremità, in quale tipo Rust viaggiano i valori nel layout e **dove e
come si arrotonda**. Obiettivo: nessuna conversione dispersa nel codice, nessun fattore
ricavato a occhio, arrotondamenti deterministici e dichiarati una volta per tutte.

## 2. Origine della regola

1. **ECMA-376 / ISO 29500**: le definizioni dei tipi semplici `ST_*` (unità e range).
2. **`mrp-units` (I-11, T06)**: i tipi `Twips`/`HalfPoints`/`Emu` già in produzione con i
   fattori pinnati da 9 test L1; l'errata corrige ADR-0001 (fattore half-point→EMU 127 →
   6 350) è stata scoperta dal test di coerenza incrociata del crate — prova che il
   metodo (fattori in un solo posto, pinnati) funziona.
3. **Specifica PDF**: lo user space è in punti (1 pt = 1/72 in), i numeri reali sono
   testuali e senza limite di cifre dichiarato dallo standard.
4. **Banco**: il comparatore rasterizza a 100 dpi in scala di grigi (manifest T00):
   1 pt ≈ 1,39 px — la scala di riferimento per giudicare se un errore è visibile.

## 3. Che cosa dice lo standard (ECMA-376) e che cosa lascia aperto

OOXML misura tutto in **interi unità-specifici**:

| Attributi OOXML (esempi) | Tipo | Unità |
|---|---|---|---|
| `w:pgSz`, `w:pgMar`, `w:ind`, `w:spacing before/after`, `w:tblCellMar`, `w:gridCol` | ST_(Signed)TwipsMeasure | twentieths of a point (twips, «dxa») |
| `w:sz`/`w:szCs` (corpo), `w:kern`, `w:position` | ST_HpsMeasure (position: con segno) | half-points |
| `w:extent`, posizioni dei drawing | ST_PositiveCoordinate / ST_Coordinate | EMU (English Metric Units) |
| `w:spacing` di `w:rPr` (spaziatura caratteri) | ST_TwipsMeasure con segno | twentieths of a point |
| `w:sz` dei bordi (`w:pBdr`/`w:tblBorders`/…) | ST_EighthPointMeasure | ottavi di punto |
| `w:line` con `lineRule="auto"` | — | 240esimi di riga (240 = singola) |
| `w:w` delle tabelle in percentuale | ST_MeasurementOrPercent | cinquantesimi di punto-percentuale (5000 = 100%) |

Il punto PDF è l'unità naturale d'arrivo (1 pt = 1/72 in). Lo standard **non** dice come
convertire in virgola mobile né dove arrotondare: quella è la nostra politica (§4).

## 4. La regola

### 4.1 I fattori esatti (interi; già pinnati in I-11, qui ratificati)

- 20 twips = 1 pt · 2 half-points = 1 pt · 12 700 EMU = 1 pt;
- 635 EMU = 1 twip · 6 350 EMU = 1 half-point (errata ADR-0001);
- 914 400 EMU = 1 in = 72 pt · 360 000 EMU = 1 cm.

Unità **non ancora** in I-11: si aggiungono al crate quando il task le esige (T11:
`EighthsOfPoint` per i bordi, `Pct50` per le larghezze percentuali; la frazione di riga
240esimi è già rappresentata da `Multiple(line/240)` in R-01 §4.5). Ogni aggiunta è un
ciclo RED/GREEN su I-11, non una modifica dispersa.

### 4.2 Rappresentazione interna del layout

- I valori OOXML viaggiano **il più a lungo possibile come interi tipizzati** (`Twips`,
  `HalfPoints`, `Emu`: nessuna conversione implicita, I-11).
- Il layout calcola in **`f64` punti** (coerente con `to_points()` di I-11, già f64).
  Alternativa considerata e scartata per l'MVP: fixed-point i32 in 1/65 536 pt —
  determinismo già garantito da un solo punto di conversione, costo di migrazione reale,
  nessun beneficio visibile alla risoluzione del banco (§7); si rivaluta con ADR se il
  banco mostrerà drift.

### 4.3 Dove si arrotonda (e dove mai)

- **Mai nel layout**: full precision fino al confine del PDF.
- **Mai nei confronti dei test**: i test L1/L2 confrontano valori esatti (gli interi di
  partenza) o epsilon dichiarati; mai arrotondare per far tornare un assert.
- **Solo alla scrittura PDF**, sui numeri reali emessi (coordinate, lunghezze): si
  arrotonda a **4 cifre decimali** (0,0001 pt ≈ 0,00014 px a 100 dpi: ~10⁴ volte sotto
  la risoluzione del banco), round-**half-away-from-zero**, zeri finali rimossi
  («595.3», non «595.3000»).

### 4.4 La formula dell'arrotondamento (deterministica, dichiarata)

`round4(x) = copysign(trunc(|x|·10⁴ + 0,5), x) / 10⁴`, emessa con la formattazione
minima che rappresenta il valore arrotondato. Meccanismo unico in `pdf-out` (T12);
nessun altro punto del progetto arrotonda.

### 4.5 DPI: non è un'unità del prodotto

Il PDF è vettoriale: user space in punti, nessun DPI. Il DPI esiste solo nel banco
(raster 100 dpi gray del comparatore, manifest T00) e nel viewer. **Nessuna conversione
DPI nel codice di produzione MVP**; le immagini passano da EMU a punti con i fattori
esatti (§4.1).

### 4.6 Limiti e segni

- `Twips` i32 con segno (rientri negativi legittimi), `HalfPoints` u32, `Emu` i64: range
  già pinnati dai test I-11 (overflow e valori limite).
- La conversione a pt non trabocca: `i32::MAX` twips ≈ 1,07 × 10⁸ pt, ampio in f64.

### 4.7 Metriche font → punti (confine con R-10)

I valori della name table/metriche sono in **unità font** (frazioni di em). La
conversione è una formula sola, del layout (T11): `pt = unità_font × corpo_pt /
units_per_em`. `fonts` (I-04) espone i valori grezzi e non converte.

## 5. Casi limite dichiarati

| Caso | Comportamento |
|---|---|
| Tie 0,5 (es. 11,00005 pt → 4 decimali) | Round half-**away-from-zero**: 11,0001 (e −11,00005 → −11,0001) |
| Interi che tornano interi (1440 twips = 72 pt) | Emessi «72», senza decimali |
| Valori negativi (rientri, spaziatura caratteri) | Segno preservato; arrotondamento simmetrico (§4.4) |
| `i32::MAX` twips | Conversione ampia in f64, nessun overflow (§4.6) |
| Percentuali (2500 = 50%) | Interi fino al punto d'uso; frazione calcolata una volta sola |
| 240esimi di riga (276 → 1,15) | Il quoziente non è esatto in binario: deterministico perché calcolato in un solo punto (§4.2), arrotondato solo all'emissione |

## 6. Che cosa questa regola NON copre

- **Colori** (RGB, tema): non sono misure; clrScheme fuori MVP (R-01 D7).
- **Immagini**: ridimensionamento e campionamento sono di T12; qui solo EMU → pt.
- **Kerning/avanzamenti dei glifi**: i valori arrivano dallo shaping (T10) già in unità
  font e si convertono con la formula §4.7.
- **Soglie di confronto del banco** (pixel, differenze tollerate): sono di R-14, non
  della conversione.
- **Metadati e testo del PDF**: nessun arrotondamento coinvolto.

## 7. Evidenza raccolta

1. I fattori §4.1 sono pinnati dai 9 test L1 di `mrp-units` (T06), compreso il test di
   coerenza incrociata twips↔half-points↔EMU che ha **scoperto** l'errata ADR-0001
   (127 → 6 350): il fattore sbagliato non è passato inosservato perché vive in un posto
   solo.
2. Ricontrollo sulle definizioni ECMA-376 dei tipi `ST_*` (tabella §3).
3. Risoluzione della misura di paragone: 100 dpi → 1 pt ≈ 1,389 px; l'arrotondamento a 4
   decimali (0,0001 pt) sta ~10⁴ volte sotto: invisibile al banco, utile solo a tenere
   il testo PDF compatto e confrontabile byte su byte tra run.

## 8. Esempio minimo

- A4 = `w:pgSz w=11906 h=16838` → 595,3 × 841,9 pt (emessi «595.3» «841.9»).
- `w:sz=22` → 11 pt; `w:szCs=22` scartato e contato (R-01 D6).
- `w:spacing after=200 line=276 lineRule=auto` → after = 10 pt; interlinea = 276/240 =
  1,15 (un solo punto di calcolo, full precision fino all'emissione).
- Margine `w:left=1440` → 72 pt.
- `w:sz=8` su un bordo → 1 pt (ottavi: 8/8).

## 9. Decisioni ratificate (9 nov 2026, revisore umano — tutte come proposto)

- **D1 — Tabella fattori**: ratifica dei fattori I-11 esatti (§4.1) come unica fonte;
  unità nuove (`EighthsOfPoint`, `Pct50`) solo a T11, con ciclo RED/GREEN su I-11.
- **D2 — Rappresentazione**: interi tipizzati finché possibile, **f64 pt** nel layout;
  fixed-point scartato per l'MVP (ripristinabile con ADR su evidenza di drift al banco).
- **D3 — Arrotondamento**: solo all'emissione PDF, 4 decimali, half-away-from-zero,
  zeri finali rimossi; meccanismo unico in `pdf-out`.
- **D4 — DPI**: solo banco; nessuna conversione DPI in produzione (MVP).
- **D5 — Formula metriche font** (§4.7): `pt = unità_font × corpo_pt / units_per_em`,
  del layout, un solo punto di conversione.
