// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L1 tests of the `w:pict` VML textbox parse (task T22f, verbale
//! `TMP/t22/fix3/verbale-t22f-passo0.md`): the mkt-10 carrier shape
//! must reach the model as a `RunContent::Textbox` with its content
//! paragraph (alignment, bold, color), its box geometry (the VML
//! style measures) and its fill - and without a `w:pict` fallback
//! reason. The defect under RED: `parse_pict` skipped the whole
//! `v:shape` subtree, so `v:textbox`/`w:txbxContent` never arrived.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Alignment, Block, Color, Feature, RunContent};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> docx_model::Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    docx_model::parse(&package).expect("parse succeeds")
}

/// The mkt-10 carrier: a t202 shape with absolute style, a fill, no
/// stroke, and one centered bold colored run in the content.
const PICT: &str = concat!(
    r##"<w:p><w:r><w:pict>"##,
    r##"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe">"#,
    r##"<v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"##,
    r##"<v:shape id="mrpTextBox1" type="#_x0000_t202" style="position:absolute;margin-left:0;margin-top:0;width:200pt;height:66pt;z-index:10;mso-position-horizontal-relative:text" fillcolor="#f2f2f2" stroked="f">"#,
    r##"<v:textbox inset="5.85pt,3.9pt,5.85pt,3.9pt">"#,
    r##"<w:txbxContent><w:p><w:pPr><w:jc w:val="center"/></w:pPr>"##,
    r##"<w:r><w:rPr><w:b/><w:color w:val="7F3F00"/></w:rPr><w:t>Offerta speciale</w:t></w:r></w:p></w:txbxContent>"##,
    r##"</v:textbox></v:shape></w:pict></w:r></w:p>"##
);

#[test]
fn a_vml_textbox_parses_with_content_and_props() {
    let document = parse_body(PICT);

    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("block 0 is a paragraph");
    };
    let Some(RunContent::Textbox(textbox)) = paragraph.runs[0].content.first() else {
        panic!(
            "the pict run carries a Textbox, got {:?}",
            paragraph.runs[0].content
        );
    };

    // The content paragraph, with its direct props (the parse law:
    // the body paragraph parser reuses - nothing dropped).
    assert_eq!(textbox.paragraphs.len(), 1, "one content paragraph");
    let content = &textbox.paragraphs[0];
    assert_eq!(content.props.alignment, Some(Alignment::Center));
    assert_eq!(content.runs.len(), 1);
    assert_eq!(content.runs[0].props.bold, Some(true));
    assert_eq!(
        content.runs[0].props.color,
        Some(Color {
            r: 0x7F,
            g: 0x3F,
            b: 0x00,
        })
    );
    assert!(matches!(&content.runs[0].content[0],
        RunContent::Text(text) if text == "Offerta speciale"));

    // The box geometry from the VML style (pt -> twips: x 20).
    assert_eq!(textbox.position.left_tw, 0);
    assert_eq!(textbox.position.top_tw, 0);
    assert_eq!(textbox.position.width_tw, 4000);
    assert_eq!(textbox.position.height_tw, 1320);

    // Fill and stroke: the fillcolor parses, `stroked="f"` keeps the
    // stroke away.
    assert_eq!(
        textbox.fill,
        Some(Color {
            r: 0xF2,
            g: 0xF2,
            b: 0xF2,
        })
    );
    assert_eq!(textbox.stroke, None);

    // A modeled pict is no fallback reason.
    assert!(
        !document
            .unsupported_features()
            .iter()
            .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:pict")),
        "the textbox pict must not land in the unsupported list"
    );
}
