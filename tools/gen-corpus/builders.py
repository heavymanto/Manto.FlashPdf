# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""DOCX building blocks for the MRP synthetic corpus.

Every builder updates a ground-truth dictionary while building, so the
manifest always describes what was actually written. All XML injections
follow the WordprocessingML schema element/attribute order so that Word
opens the files without repair dialogs.
"""
import hashlib
import io
import random
import zipfile
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr

from lxml import etree

from docx import Document
from docx.opc.constants import RELATIONSHIP_TYPE as RT
from docx.opc.packuri import PackURI
from docx.opc.part import Part
from docx.oxml import parse_xml
from docx.oxml.ns import nsdecls, qn
from docx.enum.text import WD_ALIGN_PARAGRAPH, WD_BREAK, WD_LINE_SPACING, WD_TAB_ALIGNMENT, WD_TAB_LEADER
from docx.enum.section import WD_SECTION, WD_ORIENT
from docx.shared import Emu, Inches, Pt, RGBColor

TWIP = 635  # EMU per twip
A4_W, A4_H = 11906, 16838  # twips

FOOTNOTES_CT = "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml"
ENDNOTES_CT = "application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml"
COMMENTS_CT = "application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml"
NUMBERING_CT = "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"

# numId -> abstractNumId assignments created by ensure_numbering()
NUM_BULLET = 101
NUM_DECIMAL = 102
NUM_LETTER = 103

GENRE_MARGINS = {  # twips: top, right, bottom, left
    "com": (1418, 1134, 1418, 1134),
    "sci": (1418, 1418, 1418, 1418),
    "tec": (1418, 1134, 1418, 1134),
    "leg": (1701, 1418, 1701, 1418),
    "mkt": (850, 850, 850, 850),
}

_ALIGN = {
    "left": WD_ALIGN_PARAGRAPH.LEFT, "center": WD_ALIGN_PARAGRAPH.CENTER,
    "right": WD_ALIGN_PARAGRAPH.RIGHT, "justify": WD_ALIGN_PARAGRAPH.JUSTIFY,
}

# pPr children that must precede w:numPr (schema order)
_BEFORE_NUMPR = ["w:pStyle", "w:keepNext", "w:keepLines", "w:pageBreakBefore",
                 "w:framePr", "w:widowControl"]


class Ctx:
    """Build context: document + content + ground truth + part caches."""

    def __init__(self, genre, grade, seed, content):
        self.genre = genre
        self.grade = grade
        self.seed = seed
        self.content = content
        self.doc = Document()
        self.rng = random.Random(f"{seed}:{genre}:{grade}:layout")
        self.seq = {"S": 0, "T": 0, "L": 0, "I": 0}
        self.prose_count = 0
        self.numbering_ready = False
        self.fn_part = None
        self.en_part = None
        self.cm_part = None
        self.fn_seq = 0
        self.en_seq = 0
        self.cm_seq = 0
        self.tb_seq = 0
        self.ground = {
            "sections": [], "body_paragraphs": 0, "headings": {},
            "tables": [], "images": [], "hyperlinks": [], "list_paragraphs": 0,
            "numbering": [], "tabs_paragraphs": 0, "page_breaks": 0,
            "line_breaks": 0, "footnotes": 0, "endnotes": 0, "comments": 0,
            "fields": [], "headers": 0, "footers": 0, "markers": [],
            "para_formatted": 0, "quirks": {},
        }
        self._setup_page()

    # --- page setup -------------------------------------------------------
    def _setup_page(self):
        sec = self.doc.sections[0]
        self._format_section(sec, landscape=False, margins=GENRE_MARGINS[self.genre])
        self._record_section(sec, columns=1)

    def _format_section(self, sec, landscape, margins):
        top, right, bottom, left = margins
        w, h = (A4_H, A4_W) if landscape else (A4_W, A4_H)
        sec.orientation = WD_ORIENT.LANDSCAPE if landscape else WD_ORIENT.PORTRAIT
        sec.page_width = Emu(w * TWIP)
        sec.page_height = Emu(h * TWIP)
        sec.top_margin = Emu(top * TWIP)
        sec.right_margin = Emu(right * TWIP)
        sec.bottom_margin = Emu(bottom * TWIP)
        sec.left_margin = Emu(left * TWIP)

    def _record_section(self, sec, columns, index=None):
        entry = {
            "page_w_twips": int(sec.page_width.emu / TWIP),
            "page_h_twips": int(sec.page_height.emu / TWIP),
            "landscape": sec.orientation == WD_ORIENT.LANDSCAPE,
            "columns": columns,
            "margins_twips": [int(sec.top_margin.emu / TWIP), int(sec.right_margin.emu / TWIP),
                              int(sec.bottom_margin.emu / TWIP), int(sec.left_margin.emu / TWIP)],
        }
        if index is not None:
            entry["index"] = index
        self.ground["sections"].append(entry)

    def mark(self, tag):
        self.seq[tag] += 1
        token = f"[{tag}{self.seq[tag]}]"
        self.ground["markers"].append(token)
        return token

    # --- paragraphs ---------------------------------------------------------
    def p(self, text=None, style=None, marker=False, align=None, bold=False,
          italic=False, underline=False, size=None, color=None, font=None,
          before=None, after=None, line=None, line_rule=None, ind_left=None,
          ind_first=None, ind_hanging=None, keep_next=None, widow=None,
          ctx_spacing=None, pb_before=None):
        """Add a body paragraph, count it, optionally emit an S-marker.

        When the emitted marker is [S2], the laundering anchor sentence is
        appended and recorded in the ground truth (decision 13.2-22).
        """
        para = self.doc.add_paragraph(style=style)
        self.ground["body_paragraphs"] += 1
        if style and style.startswith("Heading"):
            level = style.split()[-1]
            self.ground["headings"][level] = self.ground["headings"].get(level, 0) + 1
        parts = []
        is_prose = style is None
        if marker and is_prose:
            # Only marker-eligible prose counts, so [S2] (the laundering
            # anchor) always lands in a body paragraph, never in an
            # address/subject block.
            self.prose_count += 1
            if self.prose_count % 3 == 1:
                token = self.mark("S")
                parts.append(token + " ")
                if token == "[S2]":
                    parts.append(self.content.anchor_sentence() + " ")
                    self.ground["edit"] = {
                        "marker": token,
                        "find": self.content.anchor_find,
                        "replace": self.content.anchor_replace,
                    }
        if text:
            parts.append(text)
        full = "".join(parts)
        if full:
            run = para.add_run(full)
            if bold:
                run.bold = True
            if italic:
                run.italic = True
            if underline:
                run.underline = True
            if size:
                run.font.size = Pt(size)
            if color:
                run.font.color.rgb = RGBColor.from_string(color)
            if font:
                run.font.name = font
        if align:
            para.alignment = _ALIGN[align]
        pf = para.paragraph_format
        # Visual paragraph formatting actually applied: feeds the
        # para-format tag, which must reflect content, not the ladder
        # grade (the features tier runs at grade 1, T04). Flow hints
        # (keep_next, widow, pb_before) are deliberately excluded: the
        # synthetic grade-01 documents use keep_next via heading() and
        # must keep their certified 3-tag manifests.
        if (align or before is not None or after is not None
                or line is not None or ind_left is not None
                or ind_first is not None or ind_hanging is not None
                or ctx_spacing is not None):
            self.ground["para_formatted"] += 1
        if before is not None:
            pf.space_before = Pt(before)
        if after is not None:
            pf.space_after = Pt(after)
        if line is not None:
            pf.line_spacing = Pt(line)
            if line_rule:
                pf.line_spacing_rule = WD_LINE_SPACING[line_rule]
        if ind_left is not None:
            pf.left_indent = Emu(ind_left * TWIP)
        if ind_first is not None:
            pf.first_line_indent = Emu(ind_first * TWIP)
        if ind_hanging is not None:
            pf.left_indent = Emu(ind_hanging * TWIP)
            pf.first_line_indent = Emu(-ind_hanging * TWIP)
        if keep_next is not None:
            pf.keep_with_next = keep_next
        if widow is not None:
            pf.widow_control = widow
        if ctx_spacing is not None:
            pf.contextual_spacing = ctx_spacing
        if pb_before is not None:
            pf.page_break_before = pb_before
        return para

    def page_break(self):
        para = self.p()
        para.add_run().add_break(WD_BREAK.PAGE)
        self.ground["page_breaks"] += 1
        return para

    def line_break(self, para):
        para.add_run().add_break(WD_BREAK.LINE)
        self.ground["line_breaks"] += 1

    # --- numbering ----------------------------------------------------------
    def ensure_numbering(self):
        """Extend the template numbering part with our definitions."""
        if self.numbering_ready:
            return
        part = self.doc.part.part_related_by(RT.NUMBERING)
        root = etree.fromstring(part.blob)
        existing_ids = {e.get(qn("w:abstractNumId")) for e in root.findall(qn("w:abstractNum"))}
        if "100" not in existing_ids:
            abstracts = parse_xml(
                "<w:root %s>%s</w:root>" % (nsdecls("w"), _NUMBERING_ABSTRACTS))
            nums = parse_xml("<w:root %s>%s</w:root>" % (nsdecls("w"), _NUMBERING_NUMS))
            first_num = root.find(qn("w:num"))
            for el in list(abstracts):
                root.insert(list(root).index(first_num) if first_num is not None else len(root), el)
                first_num = root.find(qn("w:num"))
            for el in list(nums):
                root.append(el)
            part._blob = etree.tostring(root, xml_declaration=True,
                                        encoding="UTF-8", standalone=True)
        self.numbering_ready = True

    def list_item(self, text, num_id, level=0, bold_lead=None):
        self.ensure_numbering()
        para = self.doc.add_paragraph(style="List Paragraph")
        self.ground["body_paragraphs"] += 1
        self.ground["list_paragraphs"] += 1
        pair = [num_id, level]
        if pair not in self.ground["numbering"]:
            self.ground["numbering"].append(pair)
        pPr = para._p.get_or_add_pPr()
        numpr = parse_xml('<w:numPr %s><w:ilvl w:val="%d"/><w:numId w:val="%d"/></w:numPr>'
                          % (nsdecls("w"), level, num_id))
        index = 0
        for i, child in enumerate(pPr):
            if child.tag in [qn(t) for t in _BEFORE_NUMPR]:
                index = i + 1
        pPr.insert(index, numpr)
        if bold_lead:
            lead, rest = text.split(bold_lead, 1)
            if lead:
                para.add_run(lead)
            para.add_run(bold_lead).bold = True
            if rest:
                para.add_run(rest)
        else:
            para.add_run(text)
        para.paragraph_format.space_after = Pt(2)
        return para

    def list_intro(self, text):
        token = self.mark("L")
        return self.p(f"{token} {text}", after=4)

    # --- tables ---------------------------------------------------------------
    def table(self, data, widths_twips=None, merges=(), shading=None,
              header_bold=True, nested_in=None):
        """data: list of rows (lists of strings); merges: ((r1,c1),(r2,c2))."""
        rows, cols = len(data), max(len(r) for r in data)
        parent = nested_in if nested_in is not None else self.doc
        t = parent.add_table(rows=rows, cols=cols)
        t.style = "Table Grid"
        t.autofit = False
        for (r1, c1), (r2, c2) in merges:
            t.cell(r1, c1).merge(t.cell(r2, c2))
        # Dedup merged cells by NODE identity. id(cell._tc) is NOT a
        # stable node identity: it is the memory address of an lxml
        # proxy, and once a proxy is garbage collected lxml hands out
        # a NEW proxy (possibly at a reused address) for the same XML
        # node, so the same merged cell could be written twice or a
        # fresh cell skipped, depending on the allocation history of
        # the process. Discovered 8 Nov 2026: regeneration produced
        # different bytes on every run for the files with merges.
        # Keeping the proxies alive in this list makes `is` exact:
        # lxml keeps at most one live proxy per node and returns that
        # very object while it is referenced.
        seen_tc = []
        for i, row in enumerate(data):
            for j, value in enumerate(row):
                cell = t.cell(i, j)
                if any(cell._tc is seen for seen in seen_tc):
                    continue
                seen_tc.append(cell._tc)
                para = cell.paragraphs[0]
                para.add_run(value)
                if i == 0 and header_bold:
                    for r in para.runs:
                        r.bold = True
        if widths_twips:
            for j, w_tw in enumerate(widths_twips):
                for i in range(rows):
                    t.cell(i, j).width = Emu(w_tw * TWIP)
        if shading:
            for (i, j), hex_fill in shading:
                tcPr = t.cell(i, j)._tc.get_or_add_tcPr()
                tcPr.append(parse_xml('<w:shd %s w:val="clear" w:color="auto" w:fill="%s"/>'
                                      % (nsdecls("w"), hex_fill)))
        if nested_in is None:
            self.ground["tables"].append({
                "rows": rows, "cols": cols,
                "grid_span": sum(1 for m in merges if m[0][0] == m[1][0]),
                "v_merge": sum(1 for m in merges if m[0][1] == m[1][1]),
                "nested": False,
            })
        else:
            self.ground["tables"][-1]["nested_tables"] = \
                self.ground["tables"][-1].get("nested_tables", 0) + 1
        return t

    def table_caption(self, kind, idx):
        token = self.mark("T")
        cap = self.doc.add_paragraph(style="Caption")
        self.ground["body_paragraphs"] += 1
        cap.add_run(f"{token} {self.content.caption(kind, idx)}")
        return cap

    def nested_table(self, data, host_cell, widths_twips=None):
        return self.table(data, widths_twips=widths_twips, nested_in=host_cell)

    # --- hyperlinks, images -----------------------------------------------------
    def hyperlink(self, para, text, url):
        rid = self.doc.part.relate_to(url, RT.HYPERLINK, is_external=True)
        hl = parse_xml('<w:hyperlink %s r:id="%s"/>' % (nsdecls("w", "r"), rid))
        para._p.append(hl)
        hl.append(parse_xml(
            '<w:r %s><w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr>'
            '<w:t xml:space="preserve">%s</w:t></w:r>' % (nsdecls("w"), escape(text)))
        )
        self.ground["hyperlinks"].append({"target": url, "external": True})
        return hl

    def image(self, png_bytes, width_in, captioned=True):
        para = self.doc.add_paragraph()
        self.ground["body_paragraphs"] += 1
        para.alignment = WD_ALIGN_PARAGRAPH.CENTER
        para.add_run().add_picture(io.BytesIO(png_bytes), width=Inches(width_in))
        blip = para._p.find(".//" + qn("a:blip"))
        rid = blip.get(qn("r:embed"))
        part = self.doc.part.related_parts[rid]
        inline = para._p.find(".//" + qn("wp:inline"))
        extent = inline.find(qn("wp:extent"))
        self.ground["images"].append({
            "part": str(part.partname), "cx": int(extent.get("cx")),
            "cy": int(extent.get("cy")), "anchor": False,
        })
        if captioned:
            token = self.mark("I")
            cap = self.doc.add_paragraph(style="Caption")
            self.ground["body_paragraphs"] += 1
            cap.add_run(f"{token} {self.content.caption('image', self.seq['I'])}")
        return para

    def anchor_last_image(self, pos_x_emu=0, pos_y_emu=0):
        body = self.doc.element.body
        inline = body.findall(".//" + qn("wp:inline"))[-1]
        run = inline.getparent()
        extent = inline.find(qn("wp:extent"))
        doc_pr = inline.find(qn("wp:docPr"))
        graphic = inline.find(qn("a:graphic"))
        anchor = parse_xml(
            '<wp:anchor %s distT="0" distB="0" distL="0" distR="0" simplePos="0" '
            'relativeHeight="2" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">'
            '<wp:simplePos x="0" y="0"/>'
            '<wp:positionH relativeFrom="column"><wp:posOffset>%d</wp:posOffset></wp:positionH>'
            '<wp:positionV relativeFrom="paragraph"><wp:posOffset>%d</wp:posOffset></wp:positionV>'
            '<wp:extent cx="%s" cy="%s"/><wp:effectExtent l="0" t="0" r="0" b="0"/>'
            '<wp:wrapNone/></wp:anchor>'
            % (nsdecls("wp", "a"), pos_x_emu, pos_y_emu,
               extent.get("cx"), extent.get("cy")))
        anchor.append(doc_pr)
        anchor.append(graphic)
        run.replace(inline, anchor)
        for entry in reversed(self.ground["images"]):
            if not entry["anchor"]:
                entry["anchor"] = True
                break
        self.ground["anchored_images"] = self.ground.get("anchored_images", 0) + 1

    # --- fields, notes, math, text boxes ------------------------------------------
    def field(self, para, instr, cached, where="body"):
        fld = parse_xml(
            '<w:fldSimple %s w:instr=%s><w:r><w:t xml:space="preserve">%s</w:t></w:r></w:fldSimple>'
            % (nsdecls("w"), quoteattr(" " + instr + " "), escape(cached)))
        para._p.append(fld)
        self.ground["fields"].append({"instr": instr, "where": where})

    def _note_part(self, which):
        if which == "footnote":
            if self.fn_part is None:
                xml = ('<w:footnotes %s>'
                       '<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr>'
                       '<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>'
                       '</w:pPr><w:r><w:separator/></w:r></w:p></w:footnote>'
                       '<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:pPr>'
                       '<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>'
                       '</w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>'
                       '</w:footnotes>') % nsdecls("w")
                self.fn_part = Part(PackURI("/word/footnotes.xml"), FOOTNOTES_CT,
                                    xml.encode("utf-8"), self.doc.part.package)
                self.doc.part.relate_to(self.fn_part, RT.FOOTNOTES)
            return self.fn_part, "w:footnote", "w:footnoteReference", RT.FOOTNOTES
        if self.en_part is None:
            xml = ('<w:endnotes %s>'
                   '<w:endnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:endnote>'
                   '<w:endnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:endnote>'
                   '</w:endnotes>') % nsdecls("w")
            self.en_part = Part(PackURI("/word/endnotes.xml"), ENDNOTES_CT,
                                xml.encode("utf-8"), self.doc.part.package)
            self.doc.part.relate_to(self.en_part, RT.ENDNOTES)
        return self.en_part, "w:endnote", "w:endnoteReference", RT.ENDNOTES

    def add_note(self, para, text, which="footnote"):
        part, el_name, ref_name, _ = self._note_part(which)
        seq_attr = "fn_seq" if which == "footnote" else "en_seq"
        nid = getattr(self, seq_attr) + 1
        setattr(self, seq_attr, nid)
        root = etree.fromstring(part.blob)
        root.append(parse_xml(
            '<%s %s w:id="%d"><w:p><w:pPr><w:jc w:val="both"/></w:pPr>'
            '<w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>%d</w:t></w:r>'
            '<w:r><w:t xml:space="preserve"> %s</w:t></w:r></w:p></%s>'
            % (el_name, nsdecls("w"), nid, nid, escape(text), el_name)))
        part._blob = etree.tostring(root, xml_declaration=True,
                                    encoding="UTF-8", standalone=True)
        run = para.add_run()
        run.font.superscript = True
        run._r.append(parse_xml('<%s %s w:id="%d"/>' % (ref_name, nsdecls("w"), nid)))
        self.ground[which + "s"] += 1

    def add_comment(self, para_start, para_end, text):
        if self.cm_part is None:
            xml = "<w:comments %s></w:comments>" % nsdecls("w")
            self.cm_part = Part(PackURI("/word/comments.xml"), COMMENTS_CT,
                                xml.encode("utf-8"), self.doc.part.package)
            self.doc.part.relate_to(self.cm_part, RT.COMMENTS)
        cid = self.cm_seq + 1
        self.cm_seq = cid
        root = etree.fromstring(self.cm_part.blob)
        root.append(parse_xml(
            '<w:comment %s w:id="%d" w:author="Revisore Tecnico" w:date="2026-11-08T09:00:00Z" '
            'w:initials="RT"><w:p><w:r><w:t xml:space="preserve">%s</w:t></w:r></w:p></w:comment>'
            % (nsdecls("w"), cid, escape(text))))
        self.cm_part._blob = etree.tostring(root, xml_declaration=True,
                                            encoding="UTF-8", standalone=True)
        para_start._p.append(parse_xml('<w:commentRangeStart %s w:id="%d"/>' % (nsdecls("w"), cid)))
        para_end._p.append(parse_xml('<w:commentRangeEnd %s w:id="%d"/>' % (nsdecls("w"), cid)))
        run = para_end.add_run()
        run.font.superscript = True
        run._r.append(parse_xml('<w:commentReference %s w:id="%d"/>' % (nsdecls("w"), cid)))
        self.ground["comments"] += 1

    def omml(self, para, inner):
        para._p.append(parse_xml("<m:oMath %s>%s</m:oMath>" % (nsdecls("m"), inner)))

    def textbox(self, text, w_pt=180, h_pt=72, fill="F2F2F2"):
        para = self.doc.add_paragraph()
        self.ground["body_paragraphs"] += 1
        self.tb_seq += 1
        para._p.append(parse_xml(
            '<w:r xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" '
            'xmlns:v="urn:schemas-microsoft-com:vml" '
            'xmlns:o="urn:schemas-microsoft-com:office:office"><w:pict>'
            '<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" '
            'path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/>'
            '<v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>'
            '<v:shape id="mrpTextBox%d" type="#_x0000_t202" '
            'style="position:absolute;margin-left:0;margin-top:0;width:%dpt;height:%dpt;'
            'mso-position-horizontal-relative:text;z-index:10" fillcolor="#%s" stroked="f">'
            '<v:textbox inset="5.85pt,3.9pt,5.85pt,3.9pt">'
            '<w:txbxContent><w:p><w:pPr><w:jc w:val="center"/></w:pPr>'
            '<w:r><w:rPr><w:b/><w:color w:val="7F3F00"/></w:rPr>'
            '<w:t xml:space="preserve">%s</w:t></w:r></w:p></w:txbxContent>'
            '</v:textbox></v:shape></w:pict></w:r>'
            % (self.tb_seq, w_pt, h_pt, fill, escape(text))))
        self.ground["textboxes"] = self.ground.get("textboxes", 0) + 1

    # --- headers / footers ---------------------------------------------------------
    def set_header(self, sec, text, size=8, italic=False, color=None):
        sec.header.is_linked_to_previous = False
        para = sec.header.paragraphs[0]
        para.style = self.doc.styles["Header"]
        para.alignment = WD_ALIGN_PARAGRAPH.CENTER
        run = para.add_run(text)
        run.font.size = Pt(size)
        run.italic = italic
        if color:
            run.font.color.rgb = RGBColor.from_string(color)
        self.ground["headers"] += 1

    def set_footer(self, sec, text, size=8, italic=False, color=None):
        sec.footer.is_linked_to_previous = False
        para = sec.footer.paragraphs[0]
        para.style = self.doc.styles["Footer"]
        para.alignment = WD_ALIGN_PARAGRAPH.CENTER
        run = para.add_run(text)
        run.font.size = Pt(size)
        run.italic = italic
        if color:
            run.font.color.rgb = RGBColor.from_string(color)
        self.ground["footers"] += 1

    def add_section(self, landscape=False, margins=None, columns=1):
        sec = self.doc.add_section(WD_SECTION.NEW_PAGE)
        self._format_section(sec, landscape,
                             margins or GENRE_MARGINS[self.genre])
        if columns > 1:
            sect_pr = sec._sectPr
            cols = parse_xml('<w:cols %s w:num="%d" w:space="425"/>' % (nsdecls("w"), columns))
            pg_mar = sect_pr.find(qn("w:pgMar"))
            sect_pr.insert(list(sect_pr).index(pg_mar) + 1, cols)
        self._record_section(sec, columns)
        return sec

    # --- tabs -------------------------------------------------------------------
    def tabbed_line(self, left_text, right_text, pos_inches=5.5,
                    leader=WD_TAB_LEADER.DOTS, bold_left=False):
        para = self.p()
        run = para.add_run(left_text + "\t")
        run.bold = bold_left
        para.add_run(right_text)
        para.paragraph_format.tab_stops.add_tab_stop(
            Inches(pos_inches), WD_TAB_ALIGNMENT.RIGHT, leader)
        self.ground["tabs_paragraphs"] += 1
        return para

    # --- quirks (grades 09-10) ------------------------------------------------------
    def inject_quirks(self):
        body = self.doc.element.body
        rsid_values = ["00A77B26", "00422A91", "001F3E08"]
        paras = list(body.iter(qn("w:p")))
        for i, p in enumerate(paras):
            v = rsid_values[i % len(rsid_values)]
            p.set(qn("w:rsidR"), v)
            p.set(qn("w:rsidRDefault"), v)
            p.set(qn("w:rsidP"), v)
        q = self.ground["quirks"]

        # proofErr around runs of two mid-document paragraphs
        candidates = [p for p in paras if p.find(qn("w:r")) is not None]
        n_proof = 0
        if len(candidates) >= 6:
            for p, kind in ((candidates[len(candidates) // 3], "spell"),
                            (candidates[2 * len(candidates) // 3], "gram")):
                runs = p.findall(qn("w:r"))
                if not runs:
                    continue
                p.insert(list(p).index(runs[0]),
                         parse_xml('<w:proofErr %s w:type="%sStart"/>' % (nsdecls("w"), kind)))
                p.insert(list(p).index(runs[-1]) + 1,
                         parse_xml('<w:proofErr %s w:type="%sEnd"/>' % (nsdecls("w"), kind)))
                n_proof += 2
        q["proofErr"] = n_proof

        # bookmarks: _GoBack on the last paragraph, named bookmark mid-document
        n_book = 0
        if paras:
            last = paras[-1]
            last.append(parse_xml('<w:bookmarkStart %s w:id="1" w:name="_GoBack"/>' % nsdecls("w")))
            last.append(parse_xml('<w:bookmarkEnd %s w:id="1"/>' % nsdecls("w")))
            mid = paras[len(paras) // 2]
            mid.insert(0, parse_xml('<w:bookmarkStart %s w:id="2" w:name="MrpSezione"/>' % nsdecls("w")))
            mid.append(parse_xml('<w:bookmarkEnd %s w:id="2"/>' % nsdecls("w")))
            n_book = 4
        q["bookmarks"] = n_book

        # lastRenderedPageBreak inside the run that holds a page break
        n_lrp = 0
        for br in body.iter(qn("w:br")):
            if br.get(qn("w:type")) == "page":
                br.addprevious(parse_xml("<w:lastRenderedPageBreak %s/>" % nsdecls("w")))
                n_lrp = 1
                break
        q["lastRenderedPageBreak"] = n_lrp
        q["rsid_paragraphs"] = len(paras)

    # --- deterministic save --------------------------------------------------------
    def save(self, path):
        buf = io.BytesIO()
        self.doc.save(buf)
        src = zipfile.ZipFile(io.BytesIO(buf.getvalue()))
        names = src.namelist()
        if len(names) != len(set(names)):
            raise RuntimeError("duplicate entries in package: %s"
                               % [n for n in names if names.count(n) > 1])
        out = io.BytesIO()
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as dst:
            for name in names:
                info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
                info.compress_type = zipfile.ZIP_DEFLATED
                info.external_attr = 0o600 << 16
                dst.writestr(info, src.read(name))
        data = out.getvalue()
        Path(path).write_bytes(data)
        return hashlib.sha256(data).hexdigest()


_NUMBERING_ABSTRACTS = (
    '<w:abstractNum %s w:abstractNumId="100">'
    '<w:multiLevelType w:val="hybridMultilevel"/>'
    '<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="\uF0B7"/>'
    '<w:lvlJc w:val="left"/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>'
    '<w:rPr><w:rFonts w:ascii="Wingdings" w:hint="default"/></w:rPr></w:lvl>'
    '<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="o"/>'
    '<w:lvlJc w:val="left"/><w:pPr><w:ind w:left="1440" w:hanging="360"/></w:pPr>'
    '<w:rPr><w:rFonts w:ascii="Courier New" w:hint="default"/></w:rPr></w:lvl>'
    '<w:lvl w:ilvl="2"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="\uF0A7"/>'
    '<w:lvlJc w:val="left"/><w:pPr><w:ind w:left="2160" w:hanging="360"/></w:pPr>'
    '<w:rPr><w:rFonts w:ascii="Wingdings" w:hint="default"/></w:rPr></w:lvl>'
    '</w:abstractNum>'
    '<w:abstractNum %s w:abstractNumId="101">'
    '<w:multiLevelType w:val="multilevel"/>'
    '<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%%1."/>'
    '<w:lvlJc w:val="left"/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>'
    '<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%%1.%%2."/>'
    '<w:lvlJc w:val="left"/><w:pPr><w:ind w:left="1440" w:hanging="360"/></w:pPr></w:lvl>'
    '<w:lvl w:ilvl="2"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%%1.%%2.%%3."/>'
    '<w:lvlJc w:val="left"/><w:pPr><w:ind w:left="2160" w:hanging="360"/></w:pPr></w:lvl>'
    '</w:abstractNum>'
    '<w:abstractNum %s w:abstractNumId="102">'
    '<w:multiLevelType w:val="singleLevel"/>'
    '<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/><w:lvlText w:val="%%1)"/>'
    '<w:lvlJc w:val="left"/><w:pPr><w:ind w:left="1080" w:hanging="360"/></w:pPr></w:lvl>'
    '</w:abstractNum>'
) % (nsdecls("w"), nsdecls("w"), nsdecls("w"))

_NUMBERING_NUMS = (
    '<w:num %s w:numId="101"><w:abstractNumId w:val="100"/></w:num>'
    '<w:num %s w:numId="102"><w:abstractNumId w:val="101"/></w:num>'
    '<w:num %s w:numId="103"><w:abstractNumId w:val="102"/></w:num>'
) % (nsdecls("w"), nsdecls("w"), nsdecls("w"))
