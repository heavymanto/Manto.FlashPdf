# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Scenario matrix of the MRP synthetic corpus (plan decision 13.2-20).

Ladder inside every genre (grades 01-10):
  01 pure text + character formatting          -> expected identico
  02 + paragraph formatting                    -> expected identico
  03 genre signature MVP features              -> expected accettabile
  04 + simple table + explicit page break
  05 + merged table (gridSpan / vMerge)
  06 + hyperlinks (+ inline images for sci/mkt)
  07 + second section (landscape / margins) + headers/footers
  08 + tab stops with leaders + volume
  09 post-MVP vehicle #1 + Word quirks         -> expected diverso
  10 post-MVP vehicle #2 + Word quirks         -> expected diverso
"""
import random
from datetime import datetime
from xml.sax.saxutils import escape

from docx.enum.text import WD_COLOR_INDEX
from docx.shared import Pt, RGBColor

from builders import Ctx, NUM_BULLET, NUM_DECIMAL, NUM_LETTER
from rosters import Content
import pnggen

GENRE_NAMES = {
    "com": "commerciale", "sci": "scientifico", "tec": "tecnico",
    "leg": "amministrativo-legale", "mkt": "marketing-editoriale",
}
DT = datetime(2026, 11, 8, 9, 0, 0)

URLS = {
    "com": [("www.meridiana-esempio.it/offerte", "https://www.meridiana-esempio.it/offerte"),
            ("area.tecnica@esempio.it", "mailto:area.tecnica@esempio.it")],
    "sci": [("doi.org/10.0000/mrp.2026.0142", "https://doi.org/10.0000/mrp.2026.0142"),
            ("www.istituto-esempio.it/ricerca", "https://www.istituto-esempio.it/ricerca")],
    "tec": [("portale-esempio.tec/manuali/uta-300", "https://portale-esempio.tec/manuali/uta-300"),
            ("portale-esempio.tec/ricambi", "https://portale-esempio.tec/ricambi")],
    "leg": [("www.normattiva-esempio.it/atto/2026/114", "https://www.normattiva-esempio.it/atto/2026/114"),
            ("www.gazzetta-esempio.it", "https://www.gazzetta-esempio.it")],
    "mkt": [("www.casalumen-esempio.it/collezione", "https://www.casalumen-esempio.it/collezione"),
            ("www.casalumen-esempio.it/negozio", "https://www.casalumen-esempio.it/negozio")],
}

OMML_EQUATIONS = [
    '<m:r><m:t>x=</m:t></m:r>'
    '<m:f><m:num><m:r><m:t>-b±√Δ</m:t></m:r></m:num>'
    '<m:den><m:r><m:t>2a</m:t></m:r></m:den></m:f>',
    '<m:r><m:t>E=m</m:t></m:r>'
    '<m:sSup><m:e><m:r><m:t>c</m:t></m:r></m:e>'
    '<m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup>',
]


def prose_block(ctx, n, **fmt):
    for _ in range(n):
        ctx.p(ctx.content.para(2, 4), marker=True, **fmt)


def heading(ctx, text, level=1):
    return ctx.p(text, style=f"Heading {level}", keep_next=True)


def hyperlink_sentence(ctx, lead, trail):
    para = ctx.p(marker=True, align="justify", after=6)
    para.add_run(lead)
    (label, url), (label2, url2) = URLS[ctx.genre]
    ctx.hyperlink(para, label, url)
    para.add_run("; ")
    ctx.hyperlink(para, label2, url2)
    para.add_run(trail)
    return para


def expected_class(grade):
    if grade <= 2:
        return "identico"
    if grade <= 8:
        return "accettabile"
    return "diverso"


def compute_tags(ctx):
    g, grade = ctx.ground, ctx.grade
    tags = ["text", "styles", "run-format"]
    if grade >= 2 or g.get("para_formatted"):
        tags.append("para-format")
    if g["headers"] or g["footers"]:
        tags.append("headers-footers")
    if g["list_paragraphs"]:
        tags.append("lists")
    if g.get("vert_align_runs"):
        tags.append("vert-align")
    if g.get("mono_runs"):
        tags.append("mono")
    if g["tables"]:
        tags.append("tables")
    if g["page_breaks"]:
        tags.append("page-breaks")
    if g["hyperlinks"]:
        tags.append("hyperlinks")
    if g["images"]:
        tags.append("images-inline")
    if g.get("colored_runs") or g.get("highlight_runs"):
        tags.append("colors")
    if g["tabs_paragraphs"]:
        tags.append("tabs")
    if len(g["sections"]) > 1:
        tags.append("sections")
    if g["fields"]:
        tags.append("fields")
        if any(f["instr"].strip().upper().startswith("TOC") for f in g["fields"]):
            tags.append("toc")
    if g["footnotes"]:
        tags.append("footnotes")
    if g["endnotes"]:
        tags.append("endnotes")
    if g["comments"]:
        tags.append("comments")
    if g.get("anchored_images"):
        tags.append("anchored-images")
    if g.get("textboxes"):
        tags.append("textboxes")
    if g.get("omml"):
        tags.append("omml")
    if any(t.get("nested_tables") for t in g["tables"]):
        tags.append("nested-tables")
    if any(s.get("columns", 1) > 1 for s in g["sections"]):
        tags.append("multi-column")
    return tags


# --------------------------------------------------------------------------- com
def build_com(ctx):
    c, g = ctx.content, ctx.grade
    rng = c.rng
    org = rng.choice(c.pool["orgs"])
    org2 = rng.choice([o for o in c.pool["orgs"] if o != org])
    person, person2 = c.person(), c.person()
    city, city2 = c.city(), c.city()
    date = c._date()

    if g >= 3:
        ctx.set_header(ctx.doc.sections[0], f"{org} · {city}", size=9, color="1F3864")
        ctx.set_footer(ctx.doc.sections[0],
                       f"{org} — P.IVA 01234567890 — {city}", size=7, italic=True)

    ctx.p(org, bold=True)
    ctx.p(f"Via dei Ciclamini {c.number(2, 89)} — {city}")
    ctx.p(f"tel. +39 02 {c.number(1000, 9999)} {c.number(1000, 9999)} — "
          f"{org.split()[0].lower()}@esempio.it", size=9)
    if g >= 9:
        dp = ctx.p(f"{city}, ", align="right" if g >= 2 else None)
        ctx.field(dp, ' DATE \\@ "d MMMM yyyy" ', "8 novembre 2026", where="body")
    else:
        ctx.p(f"{city}, {date}", align="right" if g >= 2 else None)
    ctx.p(f"Spett.le {person2}", bold=True)
    ctx.p(org2)
    ctx.p(f"Corso delle Nazioni {c.number(2, 89)} — {city2}")
    ogg = ctx.p()
    r = ogg.add_run("Oggetto: ")
    r.bold = True
    r2 = ogg.add_run(c.title())
    r2.bold = True
    r2.underline = True

    align = "justify" if g >= 2 else None
    prose_block(ctx, 3 + g, align=align, after=6 if g >= 2 else None)

    if g >= 3:
        ctx.list_intro("Allegati alla presente comunicazione:")
        for item in c.items(3 + (1 if g >= 5 else 0), "enclosures"):
            ctx.list_item(item, NUM_BULLET)
        ctx.p("Restano ferme le seguenti condizioni:", bold=True)
        for i in range(3):
            ctx.list_item(f"Condizione {i + 1}: " + c.para(1, 1), NUM_DECIMAL)

    if g >= 4:
        ctx.page_break()
        ctx.p("Condizioni economiche dell'offerta", bold=True)
        ctx.table_caption("table", 1)
        ctx.table(c.table_data("amounts"), widths_twips=[2200, 4600, 1800])

    if g >= 5:
        merged = [
            ["Riepilogo economico dell'intervento", "", ""],
            ["Categoria", "Voce", "Importo"],
            ["Fornitura", "Materiali e ricambi originali", "€ 1.280,00"],
            ["Fornitura", "Consumabili e attrezzature", "€ 640,00"],
            ["Servizi", "Sopralluogo e ricognizione", "€ 450,00"],
            ["Servizi", "Collaudo finale e report", "€ 310,00"],
        ]
        ctx.table_caption("table", 2)
        ctx.table(merged, widths_twips=[2400, 4400, 1800],
                  merges=(((0, 0), (0, 2)), ((2, 0), (3, 0)), ((4, 0), (5, 0))))

    if g >= 6:
        hyperlink_sentence(ctx,
                           "Maggiori dettagli sull'offerta sono disponibili sul portale ",
                           ".")
        ctx.p("Scadenziario dei pagamenti", bold=True)
        ctx.table_caption("table", 3)
        ctx.table(c.table_data("schedule"), widths_twips=[2400, 4000, 2200])
        pe = ctx.p(marker=True, align="justify")
        rr = pe.add_run("Offerta valida fino al termine dell'anno in corso. ")
        rr.bold = True
        rr.font.color.rgb = RGBColor.from_string("C0504D")
        pe.add_run(c.para(1, 2))
        ctx.ground["colored_runs"] = ctx.ground.get("colored_runs", 0) + 1

    if g >= 2:
        sig = ctx.p(before=12)
        rs = sig.add_run(person)
        rs.bold = True
        ctx.line_break(sig)
        sig.add_run(f"Responsabile Area Tecnica — {org}")

    if g >= 8:
        ctx.p("Modalità di sottoscrizione", bold=True, keep_next=True)
        ctx.tabbed_line("Il Responsabile Area Tecnica", f"( {person} )", 4.8, bold_left=True)
        ctx.tabbed_line(f"Per {org2}", "( timbro e firma )", 4.8)
        ctx.tabbed_line("Accettazione cliente", "( per presa visione )", 4.8)
        prose_block(ctx, 3, align="justify", ctx_spacing=True)

    if g >= 7:
        ctx.doc.sections[0].different_first_page_header_footer = True
        sec2 = ctx.add_section(landscape=True)
        ctx.p("Allegato A — Piano degli interventi 2026", bold=True)
        prose_block(ctx, 3, align="justify")
        ctx.table_caption("table", 4)
        ctx.table([
            ["Fase", "Attività prevista", "Settimana", "Risorse"],
            ["01", "Sopralluogo e ricognizione impianti", "W1", "2 operatori"],
            ["02", "Predisposizione componenti", "W2-W3", "1 tecnico"],
            ["03", "Intervento programmato", "W4", "3 operatori"],
            ["04", "Collaudo finale e report", "W5", "1 tecnico"],
            ["05", "Consegna documentazione", "W5", "1 tecnico"],
        ], widths_twips=[1400, 5800, 1800, 2200])

    if g >= 9:
        fp = ctx.doc.sections[0].footer.paragraphs[0]
        fp.add_run(" — Pag. ")
        ctx.field(fp, " PAGE ", "1", where="footer")

    if g >= 10:
        prose_block(ctx, 4, align="justify")
        ctx.image(pnggen.signature(240, 80), 1.8, captioned=False)
        ctx.anchor_last_image(pos_x_emu=2011680, pos_y_emu=822960)


# --------------------------------------------------------------------------- sci
def build_sci(ctx):
    c, g = ctx.content, ctx.grade
    ctx.p(c.title(), style="Title")
    ctx.p(c.subtitle(), style="Subtitle")
    ab = ctx.p()
    rab = ab.add_run("Abstract. ")
    rab.bold = True
    ab.add_run(c.para(2, 3))
    if g >= 2:
        ab.paragraph_format.line_spacing = 1.5

    heading(ctx, c.heading(0))
    prose_block(ctx, 3 + (1 if g >= 4 else 0), align="justify" if g >= 2 else None)

    if g >= 3:
        heading(ctx, c.heading(1))
        ctx.list_intro("Il protocollo sperimentale comprende le seguenti fasi:")
        for i, step in enumerate(c.items(6, "methods")):
            ctx.list_item(step, NUM_DECIMAL)
        units = ctx.p(marker=True, align="justify")
        units.add_run("Le misure di portata sono espresse in cm")
        units.add_run("3").font.superscript = True
        units.add_run(" e le concentrazioni in mol·dm")
        units.add_run("-3").font.superscript = True
        units.add_run(". Il reagente di riferimento è H")
        units.add_run("2").font.subscript = True
        units.add_run("SO")
        units.add_run("4").font.subscript = True
        units.add_run(" diluito in acqua deionizzata.")
        ctx.ground["vert_align_runs"] = ctx.ground.get("vert_align_runs", 0) + 4

    if g >= 4:
        ctx.page_break()
        heading(ctx, c.heading(2))
        ctx.table_caption("table", 1)
        ctx.table(c.table_data("results"), widths_twips=[2400, 2600, 3000, 2600])

    if g >= 5:
        merged = [
            ["Esiti delle prove meccaniche — serie A e B", "", "", ""],
            ["Serie", "Provino", "Carico [kN]", "Esito"],
            ["A", "A-01", "12,4", "Conforme"],
            ["A", "A-02", "11,8", "Conforme"],
            ["B", "B-01", "9,6", "Non conforme"],
            ["B", "B-02", "10,2", "Conforme"],
        ]
        ctx.table_caption("table", 2)
        ctx.table(merged, widths_twips=[1800, 2400, 2800, 2800],
                  merges=(((0, 0), (0, 3)), ((2, 0), (3, 0)), ((4, 0), (5, 0))))
        ex = ctx.p(marker=True, align="justify", line=14, line_rule="EXACTLY")
        ex.add_run("Nota di misurazione: " + c.para(1, 2))

    if g >= 6:
        para = ctx.p(marker=True, align="center")
        para.add_run("L'andamento sperimentale è riportato di seguito.")
        ctx.image(pnggen.barchart(480, 280, [0.55, 0.8, 0.35, 0.65, 0.45]), 4.2)
        ctx.image(pnggen.formula(640, 96), 4.6)
        hyperlink_sentence(ctx,
                           "I riferimenti bibliografici completi sono disponibili tramite ",
                           ".")
        heading(ctx, c.heading(5))
        for i in range(3):
            bib = ctx.p(marker=True)
            bib.add_run(f"[{i + 1}] Autore {chr(65 + i)}., Rossi B. (2024). "
                        f"Studio sulla {c.pool['topics'][i % len(c.pool['topics'])]}. ")
            bib.add_run("Giornale di Prove dei Materiali").italic = True
            bib.add_run(f", {c.number(10, 60)}(3), {c.number(100, 400)}–"
                        f"{c.number(401, 500)}.")

    if g >= 2:
        heading(ctx, c.heading(3))
        prose_block(ctx, 2 + (1 if g >= 5 else 0), align="justify")

    if g >= 7:
        sec2 = ctx.add_section(landscape=True)
        ctx.set_header(sec2, c.title()[:60], size=8, italic=True)
        ctx.set_footer(sec2, "Relazione tecnica — rev. 2 — 2026", size=8)
        ctx.p("Tabella estesa dei risultati sperimentali", bold=True)
        ctx.table_caption("table", 3)
        ctx.table([
            ["Provino", "Lotto", "Carico [kN]", "Deformazione [%]", "Cicli", "Esito"],
            ["A-01", "L1", "12,4", "3,2", "1.000", "Conforme"],
            ["A-02", "L1", "11,8", "3,4", "1.000", "Conforme"],
            ["A-03", "L1", "12,0", "3,3", "2.500", "Conforme"],
            ["B-01", "L2", "9,6", "5,1", "1.000", "Non conforme"],
            ["B-02", "L2", "10,2", "4,8", "2.500", "Conforme"],
            ["C-01", "L3", "13,1", "2,9", "1.000", "Conforme"],
        ], widths_twips=[1700, 1400, 2200, 2600, 1800, 2100])

    if g >= 8:
        heading(ctx, c.heading(4))
        prose_block(ctx, 3, align="justify")
        for i in range(2):
            capt = ctx.p(style="Caption", keep_next=True)
            capt.add_run(f"Tabella {i + 4} — Dettaglio delle misure di confronto")
            ctx.table([
                ["Campione", "Valore medio", "Deviazione"],
                ["Serie A", "12,1 kN", "0,3 kN"],
                ["Serie B", "9,9 kN", "0,4 kN"],
            ], widths_twips=[3200, 3400, 3200])

    if g >= 9:
        p1 = ctx.p(c.para(2, 3), marker=True, align="justify")
        ctx.add_note(p1, "Il protocollo è registrato nel registro di laboratorio "
                         "n. 2026/114 in data 8 novembre 2026.")
        p2 = ctx.p(c.para(2, 3), marker=True, align="justify")
        ctx.add_note(p2, "Le attività sono state condotte nell'ambito del programma "
                         "di ricerca triennale del gruppo.")

    if g >= 10:
        heading(ctx, "Formulazione del modello")
        eq = ctx.p(marker=True, align="center")
        ctx.omml(eq, OMML_EQUATIONS[0])
        eq2 = ctx.p(marker=True, align="center")
        ctx.omml(eq2, OMML_EQUATIONS[1])
        ctx.ground["omml"] = ctx.ground.get("omml", 0) + 2
        p3 = ctx.p(c.para(2, 3), marker=True, align="justify")
        ctx.add_note(p3, "La validità del modello è limitata all'intervallo di "
                         "temperatura indagato.")
        prose_block(ctx, 3, align="justify")

    heading(ctx, c.heading(0).replace("Introduzione", "Conclusioni"))
    prose_block(ctx, 1 + (1 if g >= 6 else 0), align="justify" if g >= 2 else None)


# --------------------------------------------------------------------------- tec
def build_tec(ctx):
    c, g = ctx.content, ctx.grade
    product = c.rng.choice(c.pool["products"])
    ctx.p(f"{c.rng.choice(c.pool['doc_types'])}", style="Title")
    ctx.p(product, style="Subtitle")

    if g >= 3:
        ctx.set_footer(ctx.doc.sections[0], f"{product} — Rev. 2 — 11/2026", size=8)

    heading(ctx, c.heading(0))
    prose_block(ctx, 3 + (1 if g >= 4 else 0), align="justify" if g >= 2 else None)

    if g >= 3:
        heading(ctx, c.heading(1))
        ctx.list_intro("Requisiti minimi di installazione:")
        for i in range(4):
            ctx.list_item(c.para(1, 1), NUM_DECIMAL, level=0)
            if i < 2:
                ctx.list_item(c.para(1, 1), NUM_DECIMAL, level=1)
        mono = ctx.p(marker=True, align="justify")
        mono.add_run("Parametri di configurazione previsti: ")
        for i, snip in enumerate(c.pool["mono_snippets"][:3]):
            r = mono.add_run(snip + ("; " if i < 2 else "."))
            r.font.name = "Consolas"
            r.font.size = Pt(9)
            ctx.ground["mono_runs"] = ctx.ground.get("mono_runs", 0) + 1

    if g >= 4:
        ctx.page_break()
        heading(ctx, c.heading(2))
        ctx.table_caption("table", 1)
        ctx.table(c.table_data("specs"), widths_twips=[3600, 3600, 2600])
        heading(ctx, c.heading(3))
        ctx.table_caption("table", 2)
        ctx.table(c.table_data("components"), widths_twips=[2200, 4800, 2000])

    if g >= 5:
        merged = [
            ["Valori nominali di funzionamento — gruppi principali", "", ""],
            ["Gruppo", "Parametro", "Valore"],
            ["Ventilazione", "Portata aria", "2.400 m³/h"],
            ["Ventilazione", "Pressione statica", "380 Pa"],
            ["Elettrico", "Assorbimento", "4,6 kW"],
            ["Elettrico", "Alimentazione", "400 V / 50 Hz"],
        ]
        ctx.table_caption("table", 3)
        ctx.table(merged, widths_twips=[2800, 4000, 2800],
                  merges=(((0, 0), (0, 2)), ((2, 0), (3, 0)), ((4, 0), (5, 0))))

    if g >= 6:
        hyperlink_sentence(ctx,
                           "La documentazione complementare è consultabile sul portale ",
                           ".")
        heading(ctx, c.heading(4))
        prose_block(ctx, 2, align="justify")

    if g >= 7:
        sec2 = ctx.add_section(landscape=True)
        ctx.set_header(sec2, f"{product} — Allegato dimensioni", size=8, italic=True)
        ctx.p("Allegato A — Inquadramento dimensionale", bold=True)
        ctx.table_caption("table", 4)
        ctx.table([
            ["Sezione", "Larghezza [mm]", "Altezza [mm]", "Profondità [mm]", "Peso [kg]"],
            ["Corpo macchina", "1.240", "860", "1.950", "310"],
            ["Sezione filtri", "1.180", "620", "180", "48"],
            ["Batteria calda", "1.160", "580", "220", "62"],
            ["Gruppo ventilante", "620", "540", "740", "86"],
            ["Quadro elettrico", "600", "800", "260", "54"],
        ], widths_twips=[3200, 2400, 2200, 2400, 1800])

    if g >= 8:
        ctx.p("Indice delle sezioni del manuale", bold=True, keep_next=True)
        for i in range(6):
            ctx.tabbed_line(f"Capitolo {i + 1} — {c.heading(i)}",
                            f"pag. {i * 3 + 2}", 6.0)
        heading(ctx, c.heading(5))
        prose_block(ctx, 3, align="justify")

    if g >= 9:
        idx = ctx.p()
        ctx.field(idx, ' TOC \\o "1-2" \\h \\z \\u ', "Indice del documento",
                  where="body")
        fp = ctx.doc.sections[0].footer.paragraphs[0]
        fp.add_run(" — Pag. ")
        ctx.field(fp, " PAGE ", "1", where="footer")
        fp.add_run(" di ")
        ctx.field(fp, " NUMPAGES ", "8", where="footer")

    if g >= 10:
        sec3 = ctx.add_section(landscape=True, columns=2)
        ctx.p("Note tecniche operative", bold=True)
        prose_block(ctx, 5, align="justify")
        p1 = ctx.p(c.para(2, 3), marker=True, align="justify")
        ctx.add_note(p1, "Le note della presente sezione integrano il capitolo 4 "
                         "del manuale.")

    prose_block(ctx, 1 + (1 if g >= 5 else 0), align="justify" if g >= 2 else None)


# --------------------------------------------------------------------------- leg
def build_leg(ctx):
    c, g = ctx.content, ctx.grade
    party_a = c.rng.choice(c.pool["parties"])
    party_b = c.rng.choice([p for p in c.pool["parties"] if p != party_a])
    ctx.p(c.rng.choice(c.pool["doc_types"]).upper(), style="Title")
    ctx.p(f"tra {party_a} e {party_b}", style="Subtitle")

    parties = ctx.p()
    rp = parties.add_run("TRA: ")
    rp.bold = True
    parties.add_run(f"{party_a}, con sede in {c.city()}, Via del Commercio "
                    f"{c.number(2, 89)}, C.F. e P.IVA 01234567890, di seguito "
                    f"«Committente»;")
    parties2 = ctx.p()
    rp2 = parties2.add_run("E: ")
    rp2.bold = True
    parties2.add_run(f"{party_b}, con sede in {c.city()}, Corso Statuto "
                     f"{c.number(2, 89)}, C.F. e P.IVA 09876543210, di seguito "
                     f"«Appaltatore».")

    if g >= 3:
        for ci in range(3 if g < 6 else 4):
            heading(ctx, f"Art. {ci + 1} — {c.pool['clauses'][ci]}")
            ctx.list_item(c.para(2, 4), NUM_DECIMAL, level=0)
            for j in range(2):
                ctx.list_item(c.para(1, 2), NUM_DECIMAL, level=1)
                if g >= 5 and j == 0:
                    ctx.list_item(c.para(1, 1), NUM_DECIMAL, level=2)
            if g >= 3 and ci == 1:
                for k in range(2):
                    ctx.list_item(c.para(1, 1), NUM_LETTER)
    else:
        prose_block(ctx, 4, align="justify" if g >= 2 else None)

    if g >= 2:
        prose_block(ctx, 2 + g // 2, align="justify", line=None,
                    ind_hanging=567 if g >= 5 else None)

    if g >= 4:
        ctx.page_break()
        ctx.p("Ripartizione del corrispettivo", bold=True, keep_next=True)
        ctx.table_caption("table", 1)
        ctx.table(c.table_data("shares"), widths_twips=[3200, 1400, 2800, 2400])

    if g >= 5:
        merged = [
            ["Quadro economico riassuntivo", "", "", ""],
            ["Voce", "Quota", "Importo", "Note"],
            ["Corrispettivo base", "70%", "€ 70.000,00", "A corpo"],
            ["Maggiorazioni", "10%", "€ 10.000,00", ""],
            ["Materiali", "15%", "€ 15.000,00", ""],
            ["Ritenute", "5%", "€ 5.000,00", "Fideiussione"],
        ]
        ctx.table_caption("table", 2)
        ctx.table(merged, widths_twips=[3200, 1400, 2800, 2400],
                  merges=(((0, 0), (0, 3)), ((2, 3), (4, 3))))

    if g >= 6:
        hyperlink_sentence(ctx,
                           "Il testo della normativa di riferimento è consultabile su ",
                           ".")
        heading(ctx, f"Art. 7 — {c.pool['clauses'][6]}")
        prose_block(ctx, 2, align="justify")

    if g >= 7:
        sec2 = ctx.add_section(margins=(1701, 850, 1701, 1985))
        ctx.set_header(sec2, f"Protocollo n. 2026/{c.number(100, 999)}", size=8,
                       italic=True)
        ctx.set_footer(sec2, f"{party_a} — documento riservato", size=8)
        ctx.p("Allegato A — Schema delle prestazioni", bold=True)
        prose_block(ctx, 3, align="justify")

    if g >= 8:
        ctx.p("Sottoscrizioni", bold=True, keep_next=True)
        ctx.tabbed_line(f"Per {party_a}", "( firma )", 5.2, bold_left=True)
        ctx.tabbed_line(f"Per {party_b}", "( firma )", 5.2, bold_left=True)
        ctx.tabbed_line("Il Cancelliere", "( firma )", 5.2)
        prose_block(ctx, 2, align="justify")

    if g >= 9:
        p1 = ctx.p(c.para(2, 3), marker=True, align="justify")
        ctx.add_note(p1, "Normativa di riferimento: art. 1655 e ss. del codice civile.")
        p2 = ctx.p(c.para(2, 3), marker=True, align="justify")
        ctx.add_note(p2, "Delibera del consiglio di amministrazione del "
                         "28 ottobre 2026.")
        p3 = ctx.p(c.para(2, 3), marker=True, align="justify")
        ctx.add_note(p3, "Modalità di verifica dei requisiti di partecipazione.")

    if g >= 10:
        host = ctx.table([
            ["Prestazione", "Dettaglio tecnico", "Importo"],
            ["Manutenzione ordinaria", "", "€ 30.000,00"],
            ["Manutenzione straordinaria", "", "€ 40.000,00"],
        ], widths_twips=[3400, 3800, 2600])
        ctx.nested_table([
            ["Codice", "Attività", "Frequenza"],
            ["MO-01", "Controllo impianti", "Mensile"],
            ["MO-02", "Pulizia filtri", "Trimestrale"],
            ["MS-01", "Sostituzione componenti", "A corpo"],
        ], host.cell(1, 1), widths_twips=[1600, 3200, 2400])
        ctx.nested_table([
            ["Livello", "Verifica"],
            ["L1", "Prova funzionale"],
            ["L2", "Collaudo con verbale"],
        ], host.cell(2, 1), widths_twips=[1600, 4400])
        cs = ctx.p(c.para(2, 3), marker=True, align="justify")
        ce = ctx.p(c.para(2, 3), marker=True, align="justify")
        ctx.add_comment(cs, ce, "Verificare la coerenza con la clausola 5.2 "
                                "prima della sottoscrizione.")
        pe = ctx.p(c.para(2, 3), marker=True, align="justify")
        ctx.add_note(pe, "Il presente atto è redatto in duplice originale.",
                     which="endnote")
        prose_block(ctx, 3, align="justify")

    prose_block(ctx, 2, align="justify" if g >= 2 else None)


# --------------------------------------------------------------------------- mkt
def build_mkt(ctx):
    c, g = ctx.content, ctx.grade
    brand = c.rng.choice(c.pool["brands"])
    title = ctx.p(c.title(), style="Title")
    ctx.p(c.subtitle(), style="Subtitle")

    if g >= 3:
        tr = title.runs[0] if title.runs else title.add_run("")
        tr.font.color.rgb = RGBColor.from_string("C0504D")
        tr.font.size = Pt(26)
        ctx.ground["colored_runs"] = ctx.ground.get("colored_runs", 0) + 1

    prose_block(ctx, 4 + g // 2, align="justify" if g >= 2 else None)

    if g >= 3:
        claim = ctx.p(marker=True, align="center", after=8)
        r = claim.add_run(c.claim())
        r.bold = True
        r.font.size = Pt(15)
        r.font.color.rgb = RGBColor.from_string("C0504D")
        hl = ctx.p(marker=True, align="center", after=8)
        rh = hl.add_run(c.claim())
        rh.font.highlight_color = WD_COLOR_INDEX.YELLOW
        ctx.ground["colored_runs"] = ctx.ground.get("colored_runs", 0) + 1
        ctx.ground["highlight_runs"] = ctx.ground.get("highlight_runs", 0) + 1

    if g >= 4:
        ctx.page_break()
        ctx.p("Listino della collezione", bold=True, keep_next=True)
        ctx.table_caption("table", 1)
        ctx.table(c.table_data("prices"), widths_twips=[4200, 2600, 2400])

    if g >= 5:
        merged = [
            ["Offerta della settimana — spedizione inclusa", "", ""],
            ["Prodotto", "Formato", "Prezzo"],
            ["Set pentole ghisa", "5 pezzi", "€ 249,00"],
            ["Diffusore aromatico", "Ceramica", "€ 49,90"],
            ["Coperta merinos", "130×180 cm", "€ 129,00"],
            ["Cestino in fibra naturale", "Medio", "€ 39,50"],
        ]
        ctx.table_caption("table", 2)
        ctx.table(merged, widths_twips=[4200, 2600, 2400],
                  merges=(((0, 0), (0, 2)),),
                  shading={((1, j), "F2DCDB") for j in range(3)})

    if g >= 6:
        para = ctx.p(marker=True, align="center")
        para.add_run("Due pezzi iconici della nuova collezione.")
        ctx.image(pnggen.product(300, 300, (196, 109, 81)), 2.3)
        ctx.image(pnggen.product(300, 300, (84, 130, 53)), 2.3)
        hyperlink_sentence(ctx, "La collezione completa è sfogliabile su ",
                           ", dove trovi anche il negozio più vicino.")

    if g >= 7:
        sec2 = ctx.add_section(landscape=True)
        ctx.set_header(sec2, f"{brand} — Catalogo primavera 2026", size=8,
                       italic=True)
        ctx.set_footer(sec2, "Spedizione inclusa sopra € 99,00", size=8)
        big = ctx.p(marker=True, align="center")
        rb = big.add_run(c.claim())
        rb.bold = True
        rb.font.size = Pt(24)
        rb.font.color.rgb = RGBColor.from_string("943634")
        ctx.ground["colored_runs"] = ctx.ground.get("colored_runs", 0) + 1
        prose_block(ctx, 3, align="center")

    if g >= 8:
        ctx.p("La selezione del mese", bold=True, keep_next=True)
        for prod, price in [("Set pentole ghisa", "€ 249,00"),
                            ("Diffusore aromatico", "€ 49,90"),
                            ("Coperta merinos", "€ 129,00"),
                            ("Cestino in fibra", "€ 39,50"),
                            ("Servizio in bambù", "€ 59,00")]:
            ctx.tabbed_line(prod, price, 5.8)
        prose_block(ctx, 2, align="justify")

    if g >= 9:
        sec3 = ctx.add_section(columns=2)
        ctx.p("Dietro le quinte della collezione", bold=True)
        prose_block(ctx, 6, align="justify")

    if g >= 10:
        ctx.textbox("Offerta speciale riservata ai possessori della carta fedeltà: "
                    "10% su tutta la collezione fino a fine mese.", 200, 66)
        ctx.image(pnggen.product(300, 220, (54, 96, 146)), 2.0)
        ctx.anchor_last_image(pos_x_emu=1828800, pos_y_emu=457200)
        prose_block(ctx, 4, align="justify")


BUILDERS = {"com": build_com, "sci": build_sci, "tec": build_tec,
            "leg": build_leg, "mkt": build_mkt}


def build(genre, grade, seed, extra_prose=0):
    """Build one synthetic document; returns (ctx, tags, expected_class).

    extra_prose appends that many neutral justified prose paragraphs
    after the genre scenario (stress vehicles, T04). With 0 (default)
    the document is byte-identical to the ladder corpus: the synthetic
    tier must regenerate unchanged.
    """
    content = Content(genre, random.Random(f"{seed}:{genre}:{grade}:content"))
    ctx = Ctx(genre, grade, seed, content)
    BUILDERS[genre](ctx)
    if grade >= 9:
        ctx.inject_quirks()
    if extra_prose:
        prose_block(ctx, extra_prose, align="justify")
    cp = ctx.doc.core_properties
    cp.title = content.title()
    cp.author = content.person()
    cp.subject = f"Corpus sintetico MRP — {GENRE_NAMES[genre]} — grado {grade:02d}"
    cp.created = DT
    cp.modified = DT
    return ctx, compute_tags(ctx), expected_class(grade)


# --------------------------------------------------------------------------- features tier (T04)
# One document per isolated feature (plan T04, gate G0): the bench can
# gate a single feature at a time. Every document uses genre "tec" at
# grade 1, so the ladder machinery (quirks at grade >= 9, post-MVP
# vehicles) stays out and the only variable is the feature under test.
#
# Expected classes: f-01..f-07 exercise the text-pipeline slice (runs,
# fonts, paragraph metrics, heading styles) and target identico;
# f-08..f-15 depend on engine-specific rendering of glyphs and boxes
# (bullet and numbering glyphs, table borders, tab leaders, header and
# footer placement) and target accettabile in the MVP: comparable
# quality, not pixel equality. f-03 is deliberately OUTSIDE the
# text-only tag slice (vert-align / mono / colors tags).


def feature_text_only(ctx):
    """f-01: plain paragraphs, no explicit formatting at all."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    prose_block(ctx, 8)
    ctx.p(c.person() + " — " + c.city())


def feature_run_format(ctx):
    """f-02: bold / italic / underline / size / font face per run."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    p1 = ctx.p(marker=True)
    p1.add_run("Formattazione dei run: ")
    r = p1.add_run("grassetto, ")
    r.bold = True
    r = p1.add_run("corsivo, ")
    r.italic = True
    r = p1.add_run("sottolineato. ")
    r.underline = True
    p1.add_run(c.para(1, 2))
    p2 = ctx.p(marker=True)
    r = p2.add_run("Corpo 9 pt. ")
    r.font.size = Pt(9)
    r = p2.add_run("Corpo 16 pt. ")
    r.font.size = Pt(16)
    p2.add_run(c.para(1, 2))
    p3 = ctx.p(marker=True)
    r = p3.add_run("Georgia. ")
    r.font.name = "Georgia"
    r = p3.add_run("Trebuchet MS. ")
    r.font.name = "Trebuchet MS"
    p3.add_run(c.para(1, 2))
    ctx.p("Paragrafo interamente in grassetto.", bold=True)
    ctx.p("Paragrafo interamente in corsivo.", italic=True)
    ctx.p("Paragrafo sottolineato con corpo 12.", underline=True, size=12)
    prose_block(ctx, 2)


def feature_run_visual(ctx):
    """f-03: super/subscript, highlight, color, monospace runs."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    p1 = ctx.p(marker=True)
    p1.add_run("Apici e pedici: H")
    r = p1.add_run("2")
    r.font.subscript = True
    p1.add_run("O diluito e cm")
    r = p1.add_run("3")
    r.font.superscript = True
    p1.add_run(". " + c.para(1, 2))
    ctx.ground["vert_align_runs"] = ctx.ground.get("vert_align_runs", 0) + 2
    p2 = ctx.p(marker=True)
    r = p2.add_run("Run evidenziato. ")
    r.font.highlight_color = WD_COLOR_INDEX.YELLOW
    ctx.ground["highlight_runs"] = ctx.ground.get("highlight_runs", 0) + 1
    r = p2.add_run("Run colorato. ")
    r.font.color.rgb = RGBColor.from_string("C0504D")
    ctx.ground["colored_runs"] = ctx.ground.get("colored_runs", 0) + 1
    p2.add_run(c.para(1, 2))
    p3 = ctx.p(marker=True)
    p3.add_run("Monospazio: ")
    for i, snip in enumerate(c.pool["mono_snippets"][:3]):
        r = p3.add_run(snip + ("; " if i < 2 else ". "))
        r.font.name = "Consolas"
        r.font.size = Pt(9)
        ctx.ground["mono_runs"] = ctx.ground.get("mono_runs", 0) + 1
    prose_block(ctx, 2)


def feature_para_align(ctx):
    """f-04: left / center / right / justify alignment."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    ctx.p("Paragrafo allineato a sinistra (predefinito).", marker=True)
    prose_block(ctx, 2)
    ctx.p("Paragrafo centrato.", align="center", marker=True)
    prose_block(ctx, 2, align="center")
    ctx.p("Paragrafo allineato a destra.", align="right")
    prose_block(ctx, 2, align="right")
    ctx.p("Paragrafo giustificato.", align="justify")
    prose_block(ctx, 3, align="justify")


def feature_para_indents(ctx):
    """f-05: left indent, first-line indent, hanging indent."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    ctx.p("Rientro sinistro di 720 twips.", ind_left=720, marker=True)
    prose_block(ctx, 2, ind_left=720)
    ctx.p("Rientro della prima riga di 567 twips.", ind_first=567,
          marker=True)
    prose_block(ctx, 2, ind_first=567)
    ctx.p("Rientro negativo (hanging) di 567 twips.", ind_hanging=567,
          marker=True)
    prose_block(ctx, 2, ind_hanging=567)
    prose_block(ctx, 2)


def feature_para_spacing(ctx):
    """f-06: space before/after, exact line spacing, 1.5 multiple."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    ctx.p("Spaziatura prima 18 pt e dopo 6 pt.", before=18, after=6,
          marker=True)
    prose_block(ctx, 2, before=12, after=6)
    ctx.p("Interlinea esatta di 14 pt.", line=14, line_rule="EXACTLY",
          marker=True)
    prose_block(ctx, 2, line=14, line_rule="EXACTLY")
    multi = ctx.p(marker=True)
    multi.paragraph_format.line_spacing = 1.5
    ctx.ground["para_formatted"] += 1
    multi.add_run("Interlinea multipla 1,5. " + c.para(1, 2))
    ctx.p("Paragrafo con keep_with_next.", keep_next=True, marker=True)
    ctx.p("Paragrafo con widow_control disattivato.", widow=False)
    prose_block(ctx, 2)


def feature_headings(ctx):
    """f-07: Title / Subtitle plus Heading 1..4 styles."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    ctx.p(c.subtitle(), style="Subtitle")
    heading(ctx, c.heading(0), level=1)
    prose_block(ctx, 2)
    heading(ctx, c.heading(1), level=2)
    prose_block(ctx, 2)
    heading(ctx, c.heading(2), level=3)
    prose_block(ctx, 2)
    ctx.p("Titolo di quarto livello", style="Heading 4")
    prose_block(ctx, 2)


def feature_list_bullet(ctx):
    """f-08: bulleted lists, two nesting levels."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    ctx.list_intro("Le attività di manutenzione comprendono:")
    for item in c.items(6, "steps"):
        ctx.list_item(item, NUM_BULLET)
    prose_block(ctx, 2)
    ctx.list_intro("Materiali di consumo previsti:")
    for i, item in enumerate(c.items(5, "steps")):
        ctx.list_item(item, NUM_BULLET, level=1 if i % 2 else 0)
    prose_block(ctx, 2)


def feature_list_numbered(ctx):
    """f-09: decimal and lettered numbering, two nesting levels."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    ctx.list_intro("La procedura si articola nelle fasi seguenti:")
    for step in c.items(6, "steps"):
        ctx.list_item(step, NUM_DECIMAL)
    ctx.list_intro("Sottofasi del collaudo finale:")
    for step in c.items(4, "steps"):
        ctx.list_item(step, NUM_DECIMAL, level=1)
    ctx.list_intro("Requisiti minimi del sistema:")
    for step in c.items(3, "steps"):
        ctx.list_item(step, NUM_LETTER)
    prose_block(ctx, 2)


def feature_table_basic(ctx):
    """f-10: plain grid tables with explicit column widths."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    prose_block(ctx, 2)
    ctx.table_caption("table", 1)
    ctx.table(c.table_data("specs"), widths_twips=[3600, 3600, 2600])
    prose_block(ctx, 2)
    ctx.table_caption("table", 2)
    ctx.table(c.table_data("components"), widths_twips=[2200, 4800, 2000])
    prose_block(ctx, 2)


def feature_table_merge(ctx):
    """f-11: gridSpan header row plus vertical merges."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    prose_block(ctx, 2)
    merged = [
        ["Valori nominali di funzionamento — gruppi principali", "", ""],
        ["Gruppo", "Parametro", "Valore"],
        ["Ventilazione", "Portata aria", "2.400 m³/h"],
        ["Ventilazione", "Pressione statica", "380 Pa"],
        ["Elettrico", "Assorbimento", "4,6 kW"],
        ["Elettrico", "Alimentazione", "400 V / 50 Hz"],
    ]
    ctx.table_caption("table", 1)
    ctx.table(merged, widths_twips=[2200, 4200, 2600],
              merges=(((0, 0), (0, 2)), ((2, 0), (3, 0)), ((4, 0), (5, 0))))
    prose_block(ctx, 3)


def feature_page_breaks(ctx):
    """f-12: explicit page breaks and page-break-before."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    prose_block(ctx, 3)
    ctx.page_break()
    heading(ctx, "Capitolo dopo interruzione esplicita")
    prose_block(ctx, 3)
    ctx.page_break()
    heading(ctx, "Secondo capitolo dopo interruzione")
    prose_block(ctx, 3)
    ctx.p("Paragrafo con interruzione di pagina precedente.",
          pb_before=True, marker=True)
    prose_block(ctx, 3)


def feature_headers_footers(ctx):
    """f-13: running header and footer on the single section."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    prose_block(ctx, 8)
    ctx.set_header(ctx.doc.sections[0],
                   "MRP — corpus features — f-13", size=9)
    ctx.set_footer(ctx.doc.sections[0],
                   "Corpus MRP · intestazioni e piè di pagina · 2026",
                   size=8)


def feature_multi_section(ctx):
    """f-14: portrait section followed by a landscape section."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    prose_block(ctx, 4)
    ctx.add_section(landscape=True)
    ctx.p("Allegato in formato panoramico", bold=True)
    prose_block(ctx, 3)
    ctx.table_caption("table", 1)
    ctx.table(c.table_data("specs"), widths_twips=[4200, 4200, 3600])


def feature_tabs(ctx):
    """f-15: right tab stops with dot leaders."""
    c = ctx.content
    ctx.p(c.title(), style="Title")
    ctx.p("Sommario con punti di riempimento:", marker=True)
    ctx.tabbed_line("Capitolo primo — Introduzione", "1", 5.5,
                    bold_left=True)
    ctx.tabbed_line("Capitolo secondo — Materiali e metodi", "7", 5.5)
    ctx.tabbed_line("Capitolo terzo — Risultati sperimentali", "19", 5.5)
    ctx.tabbed_line("Appendice A — Tabelle di riferimento", "27", 5.5)
    prose_block(ctx, 3)
    ctx.p("Firma del responsabile:", marker=True)
    ctx.tabbed_line(c.person(), c.city() + ", 8 novembre 2026", 4.8)


FEATURES = {
    "f-01": (feature_text_only, "identico"),
    "f-02": (feature_run_format, "identico"),
    "f-03": (feature_run_visual, "identico"),
    "f-04": (feature_para_align, "identico"),
    "f-05": (feature_para_indents, "identico"),
    "f-06": (feature_para_spacing, "identico"),
    "f-07": (feature_headings, "identico"),
    "f-08": (feature_list_bullet, "accettabile"),
    "f-09": (feature_list_numbered, "accettabile"),
    "f-10": (feature_table_basic, "accettabile"),
    "f-11": (feature_table_merge, "accettabile"),
    "f-12": (feature_page_breaks, "accettabile"),
    "f-13": (feature_headers_footers, "accettabile"),
    "f-14": (feature_multi_section, "accettabile"),
    "f-15": (feature_tabs, "accettabile"),
}


def build_feature(fid, seed):
    """Build one features-tier document; returns (ctx, tags, expected)."""
    try:
        builder, expected = FEATURES[fid]
    except KeyError:
        raise KeyError(
            f"unknown feature id {fid!r}; known: {sorted(FEATURES)}")
    content = Content("tec", random.Random(f"{seed}:features:{fid}:content"))
    ctx = Ctx("tec", 1, f"{seed}:features:{fid}", content)
    builder(ctx)
    cp = ctx.doc.core_properties
    cp.title = content.title()
    cp.author = content.person()
    cp.subject = f"Corpus sintetico MRP — feature {fid}"
    cp.created = DT
    cp.modified = DT
    return ctx, compute_tags(ctx), expected
