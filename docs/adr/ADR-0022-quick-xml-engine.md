# ADR-0022 — Dipendenza engine: quick-xml 0.42 (parti dei grafici)

**Stato**: accettato (ratificato il 24 dic 2026 con l'ordine di merge del committente) ·
**Data**: 24 dic 2026 · **Relazioni**: R-17 (figure vettoriali),
ADR-0016 (licenza AGPL-3.0-only del prodotto)

## Contesto

Un grafico DrawingML vive in parti XML proprie (`word/charts/chartN.xml`,
le `userShapes` in `word/drawings/`) e usa i colori del tema. Il crate
`engine` finora non leggeva XML: lo fanno `ooxml-pkg`, `docx-model` e
`docx-styles`.

## Decisione

`engine` dipende direttamente da **quick-xml 0.42.0** (licenza MIT), la
stessa versione già usata dagli altri tre crate. L'albero delle
dipendenze del prodotto non cambia: in `Cargo.lock` si aggiunge solo
l'arco `engine → quick-xml`.

## Alternative scartate

- **Portare il grafico nel modello (`docx-model`)**: cambierebbe
  un'interfaccia pubblica (I-02) per dati che un solo consumatore usa.
- **Un parser scritto a mano**: più codice esposto a input non fidato.

## Conseguenze

- Il lettore (`engine/src/xmltree.rs`) limita profondità e numero di
  nodi; una parte malformata diventa un motivo `chart: …`, mai un panic.
- Il modello resta invariato: un grafico è un riferimento a una parte,
  come un'immagine.
