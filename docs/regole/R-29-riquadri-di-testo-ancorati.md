# R-29 — Riquadri di testo ancorati

> **Stato: ratificata** (24 dic 2026, delega del committente) · 24 dic 2026 — derivata in black-box (DOCX sintetici → LibreOffice 26.8.3.1 → PDF →
> `pdftotext -bbox`; nessun sorgente LibreOffice letto né tradotto). Serve per: `docx-model` (lettura di
> `wps:spPr`), `engine` (`compose.rs`). Sonde: `TMP\confronto\sonde\sonda51.py`, `sonda52.py`, `sonda54.py`-`sonda57.py`.

## L-ANCBOX

Per un riquadro di testo DrawingML (`wps`) ancorato con `wp:wrapSquare`:

1. sfondo e contorno dichiarati in `wps:spPr` si disegnano, come per i riquadri in riga;
2. `wp:posOffset` si conta dal margine della colonna, non dal rientro del paragrafo che lo ospita;
3. se ai lati non resta spazio per la prima riga del paragrafo che lo ospita, il paragrafo scende sotto il
   riquadro, come con `wp:wrapTopAndBottom`. Lo spazio a destra si conta togliendo di nuovo il rientro della prima
   riga; bastano 30 twip, 20 no;
4. a fondo pagina, se il riquadro con la sua distanza inferiore entra nella pagina e l'ospite è vuoto, restano
   entrambi lì anche se sotto non c'è posto per la riga vuota (sonda `sonda57.py`; vale anche per `topAndBottom`).

5. una parola che non entra nello spazio laterale scende sotto il riquadro con la sua riga. Perciò un ospite con
   testo e meno di 200 twip accanto si tratta come al punto 3; i 30 twip valgono solo per l'ospite vuoto (sonda
   `sonda135.py`, LibreOffice 26.2.7.3: 20, 40, 120 e 220 twip, testo sopra o accanto al riquadro).

**Stato del codice:** 1-5 implementati (il 4 con `empty_box_hosts`, I-06).

**Lacune dichiarate:** i paragrafi dopo il primo usano lo spazio calcolato sul rientro del primo; oltre i 200 twip
una parola più larga dello spazio viene spezzata, in LibreOffice scende sotto; dopo un ospite vuoto con 30-200
twip accanto il testo seguente parte una riga più in basso che in LibreOffice; un ospite con testo il cui riquadro
non entra nella pagina in LibreOffice passa alla pagina seguente, da noi no.

## L-BOXINK

Nei colori di sfondo e contorno `lt1`/`bg1` è bianco e `dk1`/`tx1` è nero (valore di tutti i temi del corpus).
`a:lumMod` moltiplica la luminosità e `a:lumOff` la somma, nell'ordine del file; il livello si arrotonda
all'intero: bianco al 95% = 242, all'85% = 217, nero 65% + 35% = 89 (sonda `sonda59.py`).
Non coperti: gli altri colori del tema (`accent1`…, `tx2`), `shade`, `tint`, i temi con altri bianco e nero.

## L-BOXUNDER

Il testo sottolineato dentro un riquadro segue la stessa legge del corpo pagina (spessore e distanza arrotondati
al decimo di punto: Arial 11 → 0,9 e 1,6; Arial 9 → 0,7 e 1,3, misurati su L5-203 e L5-172).
Test: `pdf-out/tests/textbox.rs`.

**Lacuna:** `anchor="ctr"` (testo centrato in altezza, 24 documenti) richiede un campo nuovo in I-02.

Test: `anchored_box.rs`. Casi reali: L5-182, L5-202, L5-203, L5-229.
