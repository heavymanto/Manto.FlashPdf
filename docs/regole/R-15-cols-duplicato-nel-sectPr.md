# R-15 — `w:cols` duplicato nel `sectPr`: vince il primo

> **Stato: ratificata** · 10 nov 2026 — derivata su sola evidenza del banco (DOCX del corpus
> → LibreOffice 26.2.6.3 → PDF → poppler 25.07.0 `pdftotext -bbox`; nessun sorgente
> LibreOffice letto né tradotto). Serve per: il parser `docx-model` ·
> Test: L1 unitari + casi di regressione già nel corpus (gate L3 di `shaping`) ·
> Da qui si cambia solo con ADR.

## 1. Scopo

Definire come il parser legge un `w:sectPr` che contiene **più di un elemento `w:cols`**:
quale dei due determina il colonnato della sezione. È la regola del «quale `w:cols` conto».

## 2. Origine della regola

Il congelamento delle baseline L3 (classe `columns`,
12 ¶ divergenti) ha trovato tre documenti del corpus — `synthetic/mkt-09`,
`synthetic/mkt-10`, `synthetic/tec-10` — il cui `sectPr` finale porta la coppia:

```xml
<w:cols w:num="2" w:space="425"/>
<w:cols w:space="720"/>
```

Censimento del 10 nov 2026 (78 documenti su 4 tier):
la forma è identica nei tre documenti; `w:cols` duplicato non compare altrove nel corpus.

## 3. Che cosa dice lo standard

ECMA-376 definisce `w:cols` come figlio di `w:sectPr` (numero di colonne, gap, larghezze).
Non dice che cosa fare quando l'elemento compare due volte nello stesso `sectPr`: XML
valido per schema, semanticamente ambiguo. Lo decide il golden, nero su bianco al §4.

## 4. La regola (D1)

Quando un `w:sectPr` contiene più elementi `w:cols`, vince **il primo**; i successivi si
ignorano. Per i tre documenti del corpus il valore modellato della sezione finale è dunque
`Multiple { count: 2 }` con gap 425 twip.

## 5. Che cosa questa regola NON copre

- **Il rendering a colonne**: `MultiColumn` resta fra le feature non supportate
  dell'MVP: il testo si spezza a larghezza pagina. Questa regola cambia solo il
  valore modellato (e quindi il flag di feature), non il filo di spezzatura.
- **La generalizzazione ad altri figli duplicati di `w:sectPr`** (`w:pgSz`, `w:pgMar`,
  …): non misurata; la regola vale per `w:cols` e basta. Generalizzare è decisione
  deliberata futura, su evidenza.
- **Duplicati di altri elementi del documento** (fuori dal `sectPr`): fuori scope.
- `w:cols` con `w:equalWidth="0"`, larghezze esplicite per colonna: non presenti nel
  corpus, non misurati.

## 6. Evidenza raccolta (10 nov 2026, banco locale)

| Artefatto (script del banco) | Che cosa dimostra |
|---|---|
| `rawsect.py` (dump dei `sectPr` finali) | i tre documenti portano la coppia (`num=2 space=425`, poi `space=720`), forma identica |
| `colgeom.py` (`pdftotext -bbox`, mkt-09 pag. 4) | il golden renderizza **2 colonne** con il testo tutto in colonna sinistra: x0 = 42,60 (margine), x1 ≈ 286,7 → larghezza colonna ≈ 244,1 pt = pagina utile − gap 425 twip (21,25 pt) |
| `colcensus.py` | forma unica nei 3 documenti, nessun altro `w:cols` duplicato nel corpus |
| gate L3 `corpus_lines.rs` | il modello (che applica l'ultimo → `Single`) spezza a filo pagina → 12 ¶ divergenti congelati con reason `columns` |

Il gap dichiarato dal secondo elemento (720 twip) non appare in nessuna misura: il golden
non lo applica affatto.

## 7. Decisioni ratificate (10 nov 2026)

| # | Decisione | Alternativa scartata |
|---|---|---|
| D1 | `w:cols` duplicati nello stesso `sectPr`: vince il primo, i successivi si ignorano | vince l'ultimo (comportamento attuale del modello, smentito dal banco); merge degli attributi dei due elementi |
