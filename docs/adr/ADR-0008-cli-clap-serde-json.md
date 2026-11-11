# ADR-0008 · Dipendenze esterne di `cli`: clap e serde_json

**Stato**: accettata (11 nov 2026 — Q2 e Q4 del passo 0 di T14 ratificate dal revisore
umano, «prosegui con le tue proposte»; registrazione al RED T14 come da piano v1.49).
**Task**: T14 · **Interfaccia**: I-12 (`DOC/Interfacce/I-12-cli.md`, approvata) ·
**Evidenza**: `TMP/t14/passo0/deps-tree.txt`, `clap-minimal-tree.txt`,
`clap-default-tree.txt` (sonda del passo 0)

## Contesto

La CLI completa (I-12) ha due bisogni che il progetto non ha ancora incontrato: il
parsing degli argomenti (una forma mono-documento invariata più una forma batch con
~7 flag, posizionali polimorfi `file|cartella|glob`, mutuali esclusioni, default
condizionali) e la serializzazione del report JSON (Q5: percorsi Windows arbitrari,
tempi, motivi di fallback). La Sacra 9 ammette solo dipendenze permissive registrate
con ADR e approvate in revisione. Precedenti di parsimonia: il glob è a mano (I-09
Q7), i numeri del PDF sono nostri (R-06, ADR-0007).

## Decisione

Entrambe le dipendenze vivono **solo nel crate `cli`** (Q4: mai nei crate di
libreria; la GUI T15 userà `batch` direttamente e non vedrà né clap né serde_json).

| Crate | Versione | Licenza | Uso |
|---|---|---|---|
| `clap` | 4.6.7 (pin: `Cargo.lock` committato, ADR-0002) | MIT OR Apache-2.0 | Parsing argomenti, **Builder API** |
| `serde_json` | 1.0.154 (pin idem) | MIT OR Apache-2.0 | Serializzazione del report JSON |

**clap — vincolo ratificato (Q2)**: `default-features = false` con le sole feature
`std`, `help`, `usage`, `error-context`. L'albero misurato dalla sonda del passo 0:
**4 crate** (`clap`, `clap_builder`, `anstyle`, `clap_lex`). Le feature di default
(colore ANSI, suggerimenti fuzzy) porterebbero l'albero a **15 crate** (anstream,
windows-sys, once_cell_polyfill, strsim…): rifiutate — la CLI di MRP è uno strumento
da script, il colore non vale undici crate.

**serde_json**: albero di **5 crate** (`serde_json`, `serde_core`, `zmij`, `itoa`,
`memchr` — la stessa stack di formattazione numerica già ammessa da ADR-0007 errata).
`memchr` è `Unlicense OR MIT`: si elegge **MIT** (regola delle licenze OR, Sacra 9).
Nessuna feature attiva: il report è serializzazione pura, niente `preserve_order`
né `raw_value`.

**MSRV**: clap 4.6 e serde_json 1.0.154 dichiarano MSRV 1.74/1.61 ≤ toolchain del
banco (1.99.1).

## Alternative considerate

1. **Parsing a mano** (come il glob di I-09 Q7): scartato per Q2 — la superficie T14
   (due forme, posizionali polimorfi, tre mutuali esclusioni, default condizionali,
   help/usage uniformi) è il punto in cui il parsing a mano genera bug di frontiera;
   il glob era un sottoinsieme di 40 righe con semantica congelata nei test.
2. **clap con feature default**: scartato — 15 crate per colore e suggerimenti su
   una CLI headless (vedi sopra).
3. **clap derive** (macro): scartato — porta `clap_derive` (proc-macro, `syn`,
   `quote`) nell'albero; la Builder API è explicita e non aggiunge dipendenze.
4. **Writer JSON a mano** (precedente `numbers.rs` in `pdf-out`): scartato per Q4 —
   il report contiene percorsi file di Windows con caratteri arbitrari e motivi di
   fallback con testo del documento: l'escaping Unicode/UTF-16 fatto a mano è il
   punto fragile; `numbers.rs` codifica una legge numerica (R-06), non un escape
   arbitrario.
5. **`serde` + derive**: scartato — il report si costruisce a mano dal
   `BatchReport` tipizzato (I-09) verso `serde_json::Value`/builder: nessun tipo
   del dominio porta derive di serializzazione; `serde_derive` non entra
   nell'albero (solo `serde_core`, runtime).

## Conseguenze

- Due dipendenze dirette in `cli` (dev-side anche per i test: `serde_json` serve
  alla suite per verificare lo schema del report); nessun altro crate del workspace
  le vede. Al RED si registra `cargo tree -p cli` e il controllo licenze
  (`tools/check_licenses.py`, ADR-0006/0007) gira sul grafo aggiornato.
- La **legge del report resta nostra** (Q5): l'ordine dei campi, i campi condizionali
  (`reasons` solo se fallback, `merged` solo nel merge) e i percorsi relativi alla
  root del piano sono decisi da `cli`, non da derive; `serde_json` serializza quello
  che `cli` compone.
- Determinismo: stesso batch → stesso report **a meno del campo `ms`** (timing per
  file, per natura non ripetibile); nessun timestamp o data nel report. Incoerenza
  della bozza I-12 («byte per byte») rilevata al RED T14 e portata al revisore per
  l'errata.
- Il fallback a parsing a mano resta documentato: se clap dovesse diventare un
  peso (licenza, MSRV, superficie), la forma T14 è piccola abbastanza da essere
  riscritta a mano con gli stessi test.
