# ADR-0016 · Licenza del prodotto: AGPL-3.0-only (era MPL 2.0)

**Stato**: accettata (21 nov 2026 — decisione del revisore umano in
sessione, dopo confronto su AGPL/GPL/MIT/MPL; sweep RED/GREEN sul
pattern T14c, ciclo `75641fa` → GREEN).
**Task**: micro-task licenza (campagna nessuna: operazione di
superficie) · **Interfaccia**: nessuna toccata · **Evidenza**:
`TMP\agpl-sweep\` (RED output, script di sweep, log delle due passate).

## Contesto

Il prodotto era MPL 2.0 dalla fondazione (T01). In preparazione al
primo push pubblico (1 dic 2026) il revisore ha sollevato la
preoccupazione decisiva: **«mi scoccia che le aziende lo copino e ci
lucrino sopra»**. Con MPL 2.0 un'azienda può incorporare il motore
non modificato in un prodotto chiuso o in un servizio a pagamento
senza dover nulla: la MPL obbliga alla restituzione solo delle
*modifiche* ai file MPL, non del loro *uso*.

Censimento completo del grafo delle dipendenze (stesso giorno,
`cargo metadata`, ~200 crate): nessuna licenza copyleft in ingresso —
tutto MIT OR Apache-2.0 e varianti permissive (BSD, Zlib, ISC, 0BSD,
Unlicense, BSL-1.0, Unicode-3.0, OFL per i font bundled); le due
`r-efi` offrono un'opzione LGPL-2.1 mai usata (si risolve in MIT).
Nessuna dipendenza impedisce il relicense.

ADR-0014 (porte dei temi da Manto.RustPad, AGPL-3.0-only, stesso
autore): la copia era autorizzata dal revisore come unico detentore
del copyright, col trucco della ri-licenza personale a MPL. Il
passaggio ad AGPL **scioglie il caso speciale**: le porzioni portate
tornano omogenee alla licenza d'origine e l'autorizzazione
«relicenza a MPL» perde ogni ruolo residuo (resta la richiesta di
provenienza nei commenti di testa).

## Decisione

1. Il prodotto passa a **AGPL-3.0-only** (SPDX
   `AGPL-3.0-only`): blocca sia l'incapsulamento in prodotti chiusi
   sia il lucro via servizio di rete (art. 13). GPL-3.0 scartata:
   stesso muro sui prodotti ma buco SaaS aperto. MIT scartata:
   regala il fossato (le regole clean-room) senza contropartita.
   MPL 2.0 scartata: protegge le modifiche, non l'uso.
2. `only` e non `or-later`: i termini restano congelati a quelli
   letti oggi; la FSF non riceve delega su versioni future — un
   domani la licenza commerciale (riserva di cui al punto 3) sarebbe
   altrimenti confusa.
3. Il revisore, unico detentore del copyright, **si riserva la
   facoltà di rilasciare licenze commerciali** (dual licensing,
   modello iText/Qt). Condizione operativa perché la riserva regga:
   i futuri contributi esterni devono arrivare come «AGPL-3.0-only
   OR licenza commerciale» o con micro-CLA, mai come AGPL semplice
   da terzi detentori.
4. Sacra 9 punto 2 resta invariata nello spirito: **mai GPL o AGPL
   in ingresso** (dipendenze). Emendata solo la whitelist:
   aggiunta **BSL-1.0** (Boost) per `clipboard-win`/`error-code`
   (transitive di rfd, ADR-0015), emerse dal censimento.

## Implementazione (sweep T14c-style)

- RED `75641fa`: suite `crates\cli\tests\license.rs`, 4 test che
  pinnano la superficie di licenza (intestazione AGPL su ogni `.rs`
  di `crates\`, campo `license` del workspace, `LICENSE` ufficiale
  alla radice, badge AGPL nei due README). RED 4/4 per i motivi
  previsti, evidenza `TMP\agpl-sweep\red-output.txt`.
- GREEN: `LICENSE` ufficiale da gnu.org (34 523 byte, versione inglese
  canonica); sweep in due passate (204 file con intestazione MPL
  esatta + 9 file con intestazioni MPL **mutate** da errori di
  trascrizione storici — «License, as v. 2.0», «was distributed»,
  varianti spezzate — normalizzati col blocco canonico; log in
  `TMP\agpl-sweep\`); `license = "AGPL-3.0-only"` nel Cargo.toml del
  workspace; badge e sezione licenza nei due README; AGENTS.md
  (intestazione prodotto + Sacra 9).

## Conseguenze

- Il repo pubblico presenta AGPL-3.0-only coerente su tutte le
  superfici; nessun binario nel grafo cambia (zero righe di logica
  toccate: solo commenti di testa, manifest, markdown).
- Chi vuole incorporare il motore in prodotto chiuso deve passare
  dalla licenza commerciale del revisore: il canale DLL/NuGet resta
  aperto agli AGPL-compatibili e ai clienti.
- Scoperta collaterale registrata: 9 file sorgenti avevano
  intestazioni di licenza trascritte male (mai notate dalle revisioni
  perché nessun test pinnava la forma dell'intestazione — ora sì,
  per sempre).
