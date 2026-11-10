# ADR-0001 · Crate `mrp-units` — unità tipizzate

- **Stato**: accettata · 8 nov 2026 (T01) · **errata corrige** 9 nov 2026 (T06): il fattore «1 half-point = 127 EMU» era errato di 50× — quello corretto è **6 350 EMU** (1 point = 12 700 EMU); scoperto dal test di coerenza incrociata del crate durante il GREEN di T06. **Errata ratificata dal revisore · 10 nov 2026.**
- **Interfaccia**: I-11 (approvata dal revisore l'8 nov 2026; decisione I-02/1)

## Contesto

OOXML misura tutto in unità tipizzate distinte: twips per il layout, half-point per i corpi, EMU per immagini e forme. Mescolarle è la fonte classica di bug di impaginazione silenziosi (1 twip = 635 EMU; 1 half-point = 6350 EMU). `docx-model`, `fonts` e `layout` hanno tutti bisogno delle stesse unità: senza un crate comune, ognuno definirebbe i propri tipi e le proprie conversioni.

## Decisione

- Crate **`mrp-units`**, nessuna dipendenza esterna, creato vuoto in T01.
- I tipi `Twips`, `HalfPoints`, `Emu` (R-06) arrivano in **T06** con il loro RED compile-time, contro l'interfaccia I-11 che non si tocca senza ADR.
- Tipi distinti, **nessuna conversione implicita** tra unità: le conversioni esplicite vivono in un unico posto.

## Conseguenze

- Un errore di unità diventa errore di compilazione, non difetto visivo scoperto dal banco.
- Singola fonte di verità per i fattori di conversione.
- Costo: un crate in più nel workspace, ripagato dal primo bug di unità che non arriva in produzione.
