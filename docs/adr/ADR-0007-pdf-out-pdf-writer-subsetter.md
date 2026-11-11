# ADR-0007 · Dipendenze esterne di `pdf-out`: pdf-writer e subsetter

**Stato**: accettata (11 nov 2026, sessione T12 passo 0) — ratificata dal revisore
umano insieme a I-07, come proposto (Q3). **Task**: T12 · **Interfaccia**: I-07
(`DOC/Interfacce/I-07-pdf-out.md`, approvata) · **Regole**: R-06 (arrotondamento
all'emissione), R-10 (font incorporati in subset)

## Contesto

Il crate `pdf-out` (I-07) deve emettere il PDF: struttura del documento (oggetti,
xref, content stream, resource dict), incorporamento dei font in **subset** con
ToUnicode (il canale simmetrico pdftotext di R-14 lo esige), metadati Info dict.
Il piano TDD e l'architettura indicano già `pdf-writer` + `subsetter` come coppie
previste. La Sacra 9 ammette solo dipendenze permissive (MIT, Apache 2.0, BSD,
Zlib, MPL, più Unicode-3.0 per i dati incorporati, ADR-0006) registrate con ADR
e approvate in revisione.

## Decisione

| Crate | Versione | Licenza | Uso |
|---|---|---|---|
| `pdf-writer` | 0.15.0 (pin: `Cargo.lock` committato, ADR-0002) | MIT OR Apache-2.0 | Struttura del PDF: oggetti, pagine, content stream, font Type0/CID, ToUnicode |
| `subsetter` | 0.2.6 (pin idem) | MIT OR Apache-2.0 | Subset dei font incorporati (R-10) |

- **pdf-writer** (repo `typst/pdf-writer`, 7,9 M download, 0.15.0 del 27 mag
  2026): puro Rust, **zero dipendenze dichiarate**, nessuna feature. Scrive il PDF
  passo-passo senza costruire l'albero in memoria (aderente al profilo
  prestazionale del progetto). Verifica `cargo tree -p pdf-out` al RED: il nodo
  non deve avere figli.
- **subsetter** (repo `typst/subsetter`, 9,9 M download, 0.2.6 del 4 giu 2026):
  puro Rust. **Vincolo ratificato**: `default-features = false` — la feature di
  default `variable-fonts` trascina `skrifa`, `write-fonts` e `kurbo` che non
  servono (i variable font sono fuori MVP: I-04 «variable fonts (solo istanza di
  default)»); senza feature default il crate non ha dipendenze. MSRV dichiarata
  1.85 ≤ toolchain del banco (1.99.1, verificata in sessione).
- Entrambi i crate sono del progetto typst (Laorenz/Martin Haug): manutenzione
  attiva, usati in produzione da typst come coppia scrittore+subsetter — la
  stessa integrazione che serve a MRP (glifi id → CID Identity-H).

## Alternative considerate

1. **Scrittura del PDF a mano** (serializer proprio): scartato — la superficie
   PDF (xref, stream, dict, escaping, font CID, ToUnicode CMap) è ampia e
   standardizzata; il valore del progetto sta nelle regole di impaginazione, non
   nel serializzatore.
2. **`lopdf`** (MIT): manipolazione di PDF esistenti, modello a oggetti in
   memoria; profilo sbagliato (noi generiamo, non editiamo) e dipendenze
   multiple.
3. **`krilla`** (MIT OR Apache-2.0): writer ad alto livello con subsetter
   incorporato; astrazione più pesante del necessario e controllo minore sugli
   operatori di contenuto (a MRP servono BT/Td/TJ espliciti per la legge R-06
   dei numeri).
4. **Subset a mano** (tabelle TTF riscritte da noi): scartato — gSUB/gPOS/
   glyph-reordering sono una superficie enorme; subsetter è il punto di
   riferimento dell'ecosistema.

## Conseguenze

- Due dipendenze dirette in `pdf-out`, nessuna transitive attesa: al RED si
  registra `cargo tree -p pdf-out` e `tools/check_licenses.py` (ADR-0006) gira
  sul grafo aggiornato.
- La **legge dei numeri resta nostra** (R-06): arrotondamento a 4 decimali
  half-away-from-zero calcolato da noi prima della consegna a pdf-writer; il
  RED di T12 contiene l'assert «nessun numero oltre 4 decimali» sul parsing dei
  byte emessi.
- subsetter senza `variable-fonts`: i variable font (se mai modellati,
  post-MVP) richiederanno un emendamento di questa ADR.

## Emendamento (errata sull'albero, proposto al RED di T12 · 11 nov 2026 —
## ratificato dal revisore alla chiusura T12, stesso giorno, come raccomandato)

L'albero registrato al RED (`cargo tree -p pdf-out`, commit del RED T12)
smentisce due affermazioni della sezione Decisione: `pdf-writer` 0.15.0
**porta quattro dipendenze** (bitflags 2.13.2, itoa 1.0.19, memchr 2.8.3,
ryu 1.0.23 — lo stack di formattazione numerica) e `subsetter` 0.2.6 senza
feature default **porta `rustc-hash` 2.1.3**. La decisione **non cambia**:
tutte le transitive sono permissive e ammissibili per scelta di licenza
(Sacra 9, licenze OR — si elegge il membro in whitelist):

| Crate | Versione | Licenza | Membro eletto |
|---|---|---|---|
| `bitflags` | 2.13.2 | MIT OR Apache-2.0 | MIT |
| `itoa` | 1.0.19 | MIT OR Apache-2.0 | MIT |
| `memchr` | 2.8.3 | Unlicense OR MIT | MIT |
| `ryu` | 1.0.23 | Apache-2.0 OR BSL-1.0 | Apache-2.0 |
| `rustc-hash` | 2.1.3 | Apache-2.0 OR MIT | Apache-2.0 |

Nessuna GPL/AGPL, nessuna licenza copyleft nell'albero. Il vincolo
`default-features = false` su subsetter resta (evita skrifa/write-fonts/
kurbo); il pin resta `Cargo.lock` committato.
