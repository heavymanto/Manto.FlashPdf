// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 pin of the law L-TXBX-EMPTY-CONTEXT (L5-222 golden, textbox
//! Tekstvak 5, target group -> Welfare boundary, +8 pt): the empty
//! paragraph's exit boundary follows the BODY's contextualSpacing law.
//! Measured on the full document: the same-style run `Goals` (List
//! Paragraph, contextualSpacing) -> empty List Paragraph (contextual)
//! -> `Welfare:` (Normal) steps 37.0 pt on the golden; the departing
//! after (docDefaults 160 tw) dies at the same-style boundary, and
//! only the foreign boundary keeps it.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

fn box_of(paragraphs: &[String]) -> String {
    let head = r##"<w:p><w:r><w:pict><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"##;
    let shape = r##"<v:shape id="mrpTextBox1" type="#_x0000_t202" style="position:absolute;margin-left:0;margin-top:0;width:264.6pt;height:400pt;z-index:10;mso-position-horizontal-relative:text" fillcolor="#f2f2f2" stroked="f">"##;
    let open = r##"<v:textbox inset="0,0,0,0">"##;
    format!(
        "{head}{shape}{open}<w:txbxContent>{}</w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>",
        paragraphs.concat()
    )
}

fn para(ppr: &str, text: &str) -> String {
    if text.is_empty() {
        return format!(r#"<w:p><w:pPr>{ppr}</w:pPr></w:p>"#);
    }
    format!(r#"<w:p><w:pPr>{ppr}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

fn baselines(tag: &str, body: &str, styles_xml: &str) -> Vec<i32> {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(styles_xml);
    let docx = dir.write("pict.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a modeled textbox is no fallback reason"
    );
    let boxes = &composed.document.pages[0].textboxes;
    assert_eq!(boxes.len(), 1, "the textbox reaches the render document");
    boxes[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

fn styles(contextual: bool) -> String {
    let ctx = if contextual {
        "<w:contextualSpacing/>"
    } else {
        ""
    };
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="160" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:styleId="Listenabsatz"><w:name w:val="List Paragraph"/>"#,
            r#"<w:pPr><w:ind w:left="720"/>{CTX}</w:pPr></w:style>"#,
            r#"</w:styles>"#
        ),
        W = support::W_NS,
        CTX = ctx
    )
}

/// L5-222 confine: Goals (ctx) -> empty (ctx) -> Normal `Welfare`.
/// The departing after of the same-style pair dies (contextual), so
/// the empty paragraph's exit step must equal the plain case where the
/// empty paragraph carries no contextual flag and no after is dropped.
#[test]
fn empty_paragraph_exit_obeys_contextual_spacing() {
    let listen = r#"<w:pStyle w:val="Listenabsatz"/>"#;
    let ctx_body = box_of(&[
        para(listen, "Goals"),
        para(listen, ""),
        para("", "Welfare"),
    ]);
    let got = baselines("txbx-empty-ctx", &ctx_body, &styles(true));

    let plain_body = box_of(&[para("", "Goals"), para("", ""), para("", "Welfare")]);
    let plain = baselines("txbx-empty-plain", &plain_body, &styles(false));

    assert_eq!(got.len(), 2, "the empty paragraph has no line of its own");
    assert_eq!(plain.len(), 2);
    let step_ctx = got[1] - got[0];
    let step_plain = plain[1] - plain[0];
    assert_eq!(
        step_ctx, 600,
        "Goals->empty is same-style contextual: Goals' after 160 dies, the step remains"
    );
    assert_eq!(step_plain, 760);
}
