# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Deterministic Italian prose pools for the MRP synthetic corpus.

All content is picked through a caller-supplied random.Random instance,
so every file is reproducible from its (seed, genre, grade) triple.
Anchor words (ANCHOR_FIND) are deliberately rare and MUST NOT be used
in any pool below: they identify the laundering edit of decision 13.2-22.
"""
import random

PEOPLE = [
    "Elena Marchetti", "Giorgio Ferrero", "Lucia Bianchi", "Marco Toso",
    "Anna Greco", "Paolo Villani", "Chiara Lombardi", "Davide Rinaldi",
    "Sara Conti", "Fabio Moretti", "Giulia Sartori", "Luca Bergamaschi",
]
CITIES = ["Milano", "Torino", "Bologna", "Padova", "Genova", "Verona"]

ROSTERS = {
    "com": {
        "orgs": [
            "Meridiana Consulenza S.r.l.", "Altaforma Impianti S.p.A.",
            "Vettoria Logistica S.r.l.", "Studio Tecnico Ferro & Partners",
            "Nuova Cartaria Sabina S.p.A.", "Edilstrade Costruzioni S.r.l.",
        ],
        "subjects": [
            "Preventivo n. 2026/{n} – servizi di manutenzione programmata",
            "Conferma d'ordine e tempi di consegna",
            "Comunicazione di variazione prezzi dal 1° gennaio",
            "Invito alla presentazione di offerta tecnica",
            "Sollecito gentile – fattura n. {n}",
            "Rinnovo del contratto di assistenza annuale",
        ],
        "sentences": [
            "Con la presente siamo lieti di confermarLe la presa in carico della richiesta trasmessa in data {date}.",
            "L'offerta predisposta dal nostro ufficio tecnico contempla interventi completi su tutto il parco impianti indicato in allegato.",
            "I tempi di esecuzione stimati sono di {n} giorni lavorativi dalla ricezione del presente documento.",
            "Le condizioni economiche, riportate in dettaglio nel prospetto allegato, restano valide per {n} giorni dalla data di emissione.",
            "Restiamo a disposizione per ogni chiarimento e per un eventuale sopralluogo tecnico presso la Vostra sede.",
            "La ringraziamo per la fiducia accordataci e porgiamo distinti saluti.",
            "Il presente documento sostituisce a tutti gli effetti la comunicazione precedente inviata in data {date}.",
            "La documentazione relativa all'intervento verrà trasmessa al referente da Voi indicato.",
            "Qualora non ricevessimo riscontro entro {n} giorni, considereremo decaduta la proposta.",
            "Le modalità di pagamento concordate restano invariate rispetto agli accordi già in essere.",
            "Il personale impiegato negli interventi è in possesso dei requisiti di sicurezza previsti dalla normativa vigente.",
            "Eventuali varianti in corso d'opera verranno preventivamente quantificate e sottoposte alla Vostra approvazione.",
        ],
        "enclosures": [
            "Prospetto economico dettagliato",
            "Certificazioni del personale addetto",
            "Cronoprogramma degli interventi",
            "Condizioni generali di fornitura",
            "Scheda tecnica dei materiali",
        ],
        "table_amounts": [
            ["Voce", "Descrizione", "Importo"],
            ["Analisi", "Sopralluogo e ricognizione", "€ 450,00"],
            ["Fornitura", "Materiali e ricambi originali", "€ 1.280,00"],
            ["Manodopera", "Intervento programmato", "€ 960,00"],
            ["Verifica", "Collaudo finale e report", "€ 310,00"],
        ],
        "table_schedule": [
            ["Rata", "Scadenza", "Importo"],
            ["Acconto", "All'ordinazione", "30%"],
            ["Saldo parziale", "Consegna materiale", "40%"],
            ["Saldo finale", "Fine lavori", "30%"],
        ],
        "anchor_find": "controvalidata",
        "anchor_replace": "riconvalidata",
        "anchor_sentence": "La presente comunicazione è stata controvalidata dall'ufficio competente ai fini dell'archiviazione.",
    },
    "sci": {
        "depts": [
            "Dipartimento di Ingegneria dei Materiali",
            "Dipartimento di Scienze Agrarie e Forestali",
            "Istituto di Fisica Applicata",
            "Dipartimento di Chimica Industriale",
        ],
        "title_templates": [
            "Valutazione sperimentale della durabilità di {topic}",
            "Analisi comparativa di tre protocolli di {topic}",
            "Caratterizzazione morfologica e meccanica di {topic}",
            "Effetti del condizionamento termico sulla {topic}",
        ],
        "topics": [
            "leghe leggere per applicazioni strutturali",
            "rivestimenti protettivi a base ceramica",
            "calcestruzzi ad alte prestazioni",
            "membrane polimeriche per elettrolisi",
            "giunti incollati in ambiente marino",
        ],
        "sentences": [
            "I provini sono stati sottoposti a cicli termici alternati tra -20 °C e +80 °C per una durata complessiva di {n} ore.",
            "Le prove di trazione sono state condotte con velocità di deformazione costante e in condizioni ambientali controllate.",
            "I risultati ottenuti evidenziano una riduzione del {n}% della resistenza a fatica dopo il condizionamento.",
            "L'analisi statistica dei dati è stata effettuata considerando un intervallo di confidenza del 95%.",
            "Le superfici di frattura sono state osservate al microscopio elettronico a scansione dopo ogni ciclo.",
            "Il protocollo sperimentale è stato ripetuto su tre lotti indipendenti per garantirne la robustezza.",
            "La campagna di misure è stata completata in {n} settimane di attività di laboratorio.",
            "Le incertezze strumentali sono state stimate secondo la procedura interna di taratura.",
            "I dati grezzi e le sequenze di elaborazione sono disponibili presso il gruppo di ricerca.",
            "Il confronto con la letteratura recente conferma la coerenza degli andamenti osservati.",
        ],
        "methods": [
            "Preparazione dei provini secondo la procedura operativa standard",
            "Condizionamento in camera climatica a umidità controllata",
            "Misura della massa e delle dimensioni geometriche di riferimento",
            "Esecuzione delle prove meccaniche a velocità costante",
            "Acquisizione delle immagini al microscopio elettronico",
            "Elaborazione statistica dei risultati sperimentali",
        ],
        "table_results": [
            ["Provino", "Carico [kN]", "Deformazione [%]", "Esito"],
            ["A-01", "12,4", "3,2", "Conforme"],
            ["A-02", "11,8", "3,4", "Conforme"],
            ["B-01", "9,6", "5,1", "Non conforme"],
            ["B-02", "10,2", "4,8", "Conforme"],
            ["C-01", "13,1", "2,9", "Conforme"],
        ],
        "anchor_find": "quantificabile",
        "anchor_replace": "misurabile",
        "anchor_sentence": "La procedura descritta è direttamente quantificabile in termini di incertezza sperimentale.",
    },
    "tec": {
        "products": [
            "Unità di Trattamento Aria UTA-300", "Quadro Elettrico QD-24",
            "Gruppo di Pressurizzazione GP-40", "Centralina di Supervisione CS-8",
        ],
        "doc_types": [
            "Manuale di installazione e messa in servizio",
            "Specifiche tecniche di fornitura",
            "Report di collaudo finale",
            "Libretto di manutenzione programmata",
        ],
        "sentences": [
            "L'installazione dell'apparecchiatura deve essere eseguita da personale qualificato in possesso di specifica abilitazione.",
            "Prima di qualsiasi intervento verificare che l'alimentazione elettrica sia effettivamente interrotta.",
            "La tabella seguente riporta i valori nominali di funzionamento a pieno carico.",
            "L'accesso ai parametri di configurazione è protetto da password di livello 2.",
            "Le operazioni di manutenzione ordinaria devono essere registrate sull'apposito libretto.",
            "La frequenza di funzionamento nominale è di {n} Hz con tolleranza di ±2%.",
            "Il collegamento alle reti di campo deve essere eseguito con cavi schermati di sezione adeguata.",
            "In caso di anomalia il sistema attiva la segnalazione sul pannello di supervisione.",
            "La versione del firmware installata è riportata sull'etichetta della centralina.",
            "Il collaudo finale comprende la verifica di tutte le protezioni e dei dispositivi di sicurezza.",
        ],
        "mono_snippets": [
            "PARAM.UTA = 240 m³/h",
            "SETUP /VERB",
            "ERR-0x2F",
            "MANUT:OGNI 90 GIORNI",
            "PASS_L2 = ********",
            "FW-VER 4.2.1",
        ],
        "table_specs": [
            ["Parametro", "Valore nominale", "Tolleranza"],
            ["Portata aria", "2.400 m³/h", "±5%"],
            ["Pressione statica", "380 Pa", "±10 Pa"],
            ["Assorbimento elettrico", "4,6 kW", "±5%"],
            ["Livello sonoro", "62 dBA", "±2 dBA"],
            ["Massa a vuoto", "310 kg", "±5 kg"],
            ["Alimentazione", "400 V / 50 Hz", "—",
             ],
        ],
        "table_components": [
            ["Codice", "Componente", "Quantità"],
            ["MT-0142", "Motore ventilatore", "2"],
            ["SC-0310", "Scambiatore di calore", "1"],
            ["FL-0225", "Filtro absolute G4", "4"],
            ["EL-0908", "Batteria elettrica", "1"],
            ["PR-1102", "Pressostato differenziale", "2"],
            ["VA-0430", "Valvola di regolazione", "1"],
            ["SE-0760", "Sensore di temperatura", "3"],
            ["QD-0010", "Quadro di comando", "1"],
        ],
        "anchor_find": "ricalibrabile",
        "anchor_replace": "ritarabile",
        "anchor_sentence": "Il sistema di regolazione risulta ricalibrabile senza intervento sulle centrali di campo.",
    },
    "leg": {
        "parties": [
            "Alfa Costruzioni S.r.l.", "Beta Servizi Integrati S.p.A.",
            "Gamma Facility Management S.r.l.", "Delta Manutenzioni S.r.l.",
        ],
        "doc_types": [
            "Contratto di appalto di servizi",
            "Verbale di assemblea ordinaria",
            "Contratto di locazione non residenziale",
            "Accordo quadro di fornitura",
            "Verbale di deliberazione del consiglio di amministrazione",
        ],
        "clauses": [
            "Oggetto della fornitura",
            "Corrispettivo e modalità di pagamento",
            "Durata e rinnovo",
            "Obblighi delle parti",
            "Garanzie e penali",
            "Risoluzione anticipata",
            "Foro competente",
            "Privacy e riservatezza",
            "Norme di riferimento",
        ],
        "sentences": [
            "Il contraente si impegna a eseguire le prestazioni oggetto del presente contratto con diligenza professionale e nel rispetto della normativa vigente.",
            "Ogni modifica del presente contratto deve risultare da atto scritto sottoscritto dalle parti, a pena di invalidità.",
            "Il corrispettivo viene liquidato in un'unica soluzione entro {n} giorni dall'emissione della fattura.",
            "Restano ferme le garanzie previste dalla normativa in materia di conformità e vizi dell'apparecchiatura fornita.",
            "Le parti eleggono domicilio contrattuale presso le rispettive sedi legali.",
            "In caso di inadempimento si applica la penale giornaliera dello 0,{n}% del corrispettivo contrattuale.",
            "Il presente atto è redatto in duplice originale, uno per ciascuna parte.",
            "Le informazioni scambiate tra le parti hanno natura riservata e non possono essere divulgate a terzi.",
            "La disciplina del rapporto resta comunque regolata dalle norme di legge in materia.",
            "Le parti dichiarano di agire nell'esclusivo perseguimento dei rispettivi interessi imprenditoriali.",
        ],
        "table_shares": [
            ["Categoria", "Quota", "Importo", "Note"],
            ["Corrispettivo base", "70%", "€ 70.000,00", "—"],
            ["Maggiorazioni", "10%", "€ 10.000,00", "Turni notturni"],
            ["Materiali", "15%", "€ 15.000,00", "A corpo"],
            ["Ritenute", "5%", "€ 5.000,00", "Garanzia fideiussoria"],
        ],
        "anchor_find": "patteggiabile",
        "anchor_replace": "transigibile",
        "anchor_sentence": "Le penali qui previste non sono patteggiabile in sede stragiudiziale.",
    },
    "mkt": {
        "brands": ["Casa Lumen", "VerdePrato", "Officina Naturale", "Linea Brezza"],
        "products": [
            "set di pentole in ghisa smaltata",
            "diffusore aromatico in ceramica",
            "coperta in lana merinos",
            "cestino in fibra naturale",
            "servizio in bambù",
        ],
        "sentences": [
            "La nuova collezione nasce dall'incontro tra artigianato e design contemporaneo.",
            "Ogni pezzo è lavorato a mano da maestri artigiani con materiali accuratamente selezionati.",
            "Il connubio di texture naturali e linee essenziali crea atmosfere subito accoglienti.",
            "Disponibile online e nei punti vendita selezionati di tutta Italia.",
            "La collezione completa arriva in occasione della nuova stagione.",
            "Ogni oggetto racconta una passione per il fatto a mano e per la materia autentica.",
            "Le finiture sono studiate per durare nel tempo e accompagnare la vita di ogni giorno.",
            "Un'idea di regalo pensata per chi ama gli spazi che raccontano una storia.",
        ],
        "claims": [
            "Scopri la collezione che cambia il ritmo della tua casa.",
            "Solo questo mese: spese di spedizione incluse.",
            "Regalati un momento che sa di casa.",
            "Materiali naturali, design essenziale.",
            "Numeri limitati: disponibile mentre dura lo stock.",
        ],
        "table_prices": [
            ["Prodotto", "Formato", "Prezzo"],
            ["Set pentole ghisa", "5 pezzi", "€ 249,00"],
            ["Diffusore aromatico", "Ceramica", "€ 49,90"],
            ["Coperta merinos", "130×180 cm", "€ 129,00"],
            ["Cestino fibra", "Medio", "€ 39,50"],
        ],
        "anchor_find": "magnetizzante",
        "anchor_replace": "avvolgente",
        "anchor_sentence": "La luce calda del diffusore crea un effetto magnetizzante in ogni ambiente.",
    },
}


class Content:
    """Genre-aware deterministic content provider."""

    def __init__(self, genre: str, rng: random.Random):
        self.genre = genre
        self.rng = rng
        self.pool = ROSTERS[genre]

    # --- generic helpers -------------------------------------------------
    def person(self) -> str:
        return self.rng.choice(PEOPLE)

    def city(self) -> str:
        return self.rng.choice(CITIES)

    def number(self, lo: int, hi: int) -> int:
        return self.rng.randint(lo, hi)

    def _date(self) -> str:
        d = self.rng.randint(1, 28)
        m = self.rng.choice(["gennaio", "febbraio", "marzo", "ottobre", "novembre", "dicembre"])
        return f"{d} {m} 2026"

    def _fill(self, template: str) -> str:
        return template.format(n=self.number(2, 90), date=self._date())

    # --- titles and structure --------------------------------------------
    def title(self) -> str:
        if self.genre == "sci":
            return self._fill(self.rng.choice(self.pool["title_templates"]).format(
                topic=self.rng.choice(self.pool["topics"])))
        if self.genre == "tec":
            return self.rng.choice(self.pool["doc_types"]) + " – " + self.rng.choice(self.pool["products"])
        if self.genre == "leg":
            return self.rng.choice(self.pool["doc_types"])
        if self.genre == "mkt":
            return self.rng.choice(self.pool["brands"]) + " presenta la nuova collezione"
        return self.rng.choice(self.pool["subjects"])

    def subtitle(self) -> str:
        if self.genre == "sci":
            dept = self.rng.choice(self.pool["depts"])
            return f"{self.person()}, {self.person()} – {dept}"
        if self.genre == "mkt":
            return "Primavera 2026 – Catalogo al cliente"
        return f"{self.city()}, {self._date()}"

    def subject_line(self) -> str:
        if self.genre == "com":
            return "Oggetto: " + self._fill(self.rng.choice(self.pool["subjects"]))
        return None

    def heading(self, i: int) -> str:
        if self.genre == "sci":
            return ["Introduzione", "Materiali e metodi", "Risultati",
                    "Discussione", "Conclusioni", "Bibliografia"][i % 6]
        if self.genre == "tec":
            return ["Descrizione generale", "Requisiti di installazione",
                    "Procedure di messa in servizio", "Manutenzione programmata",
                    "Diagnostica e segnalazioni", "Allegati tecnici"][i % 6]
        if self.genre == "leg":
            return self.pool["clauses"][i % len(self.pool["clauses"])]
        if self.genre == "mkt":
            return ["La collezione", "Materiali e finiture", "Listino e formati",
                    "Dove trovarci"][i % 4]
        return ["Premessa", "Dettaglio dell'offerta", "Condizioni economiche",
                "Tempi e modalità", "Chiusura"][i % 5]

    # --- prose -------------------------------------------------------------
    def para(self, min_sent: int = 2, max_sent: int = 4) -> str:
        n = self.number(min_sent, max_sent)
        out = []
        for _ in range(n):
            out.append(self._fill(self.rng.choice(self.pool["sentences"])))
        return " ".join(out)

    def claim(self) -> str:
        return self.rng.choice(self.pool["claims"])

    def items(self, n: int, kind: str) -> list:
        if self.genre == "com":
            src = self.pool["enclosures"]
        elif self.genre == "sci":
            src = self.pool["methods"]
        elif self.genre in ("tec", "leg"):
            src = [self.para(1, 1) for _ in range(max(n * 2, 8))]
        else:
            src = [f"{self.rng.choice(self.pool['brands'])} – {p}" for p in self.pool["products"]]
        if kind == "table_data":
            return self.pool.get("table_amounts") or self.pool.get("table_results")
        picked = [src[i % len(src)] for i in range(n)]
        self.rng.shuffle(picked)
        return picked

    def table_data(self, kind: str) -> list:
        key = {
            "com": {"amounts": "table_amounts", "schedule": "table_schedule"},
            "sci": {"results": "table_results"},
            "tec": {"specs": "table_specs", "components": "table_components"},
            "leg": {"shares": "table_shares"},
            "mkt": {"prices": "table_prices"},
        }[self.genre]
        return self.pool[key[kind]]

    def caption(self, kind: str, idx: int) -> str:
        if self.genre == "sci":
            return f"Tabella {idx} – Risultati delle prove meccaniche" if kind == "table" \
                else f"Figura {idx} – Andamento sperimentale"
        if self.genre == "tec":
            return f"Tabella {idx} – Valori nominali di riferimento"
        if self.genre == "leg":
            return f"Tabella {idx} – Ripartizione del corrispettivo"
        if self.genre == "mkt":
            return f"Tabella {idx} – Listino della collezione" if kind == "table" \
                else f"Figura {idx} – Prodotto della collezione"
        return f"Tabella {idx} – Prospetto economico"

    def anchor_sentence(self) -> str:
        return self.pool["anchor_sentence"]

    @property
    def anchor_find(self) -> str:
        return self.pool["anchor_find"]

    @property
    def anchor_replace(self) -> str:
        return self.pool["anchor_replace"]
