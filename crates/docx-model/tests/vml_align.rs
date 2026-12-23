// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the law L-WPSTXBX (G3, verbale
//! `TMP/g3/diag-d2/verbale.md` famiglia D4, passo 0
//! `TMP/g3/wpstxbx/`): the VML `mso-position-horizontal` alignment
//! keyword. When a shape style carries
//! `mso-position-horizontal:right` (with its `-relative:margin`
//! origin), the shape ALIGNS inside the relative box and the
//! stale `margin-left` Word still writes dies - the IHM trio
//! (L5-191/192/193) carries `margin-left:397.5pt` next to the
//! right alignment, and the offset reading places the box outside
//! the page (the whole textbox text lost). The law: the keyword
//! left/center/right parses as the `h_align` data the layout
//! already resolves (`resolve_horizontal`, the DrawingML
//! `wp:align` twin of the L-WPS3 law); `absolute` (and its
//! absence) keeps the offset law of T22f verbatim.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, RunContent, TextboxRelative};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> docx_model::Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    docx_model::parse(&package).expect("parse succeeds")
}

/// One typed shape with a caller-chosen alignment keyword: the
/// L5-191 carrier rect verbatim measures (stale margin-left
/// 397.5pt, width 448.7pt) with the keyword swapped.
fn aligned_pict(keyword: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:pict>"#,
            r#"<v:rect id="Rectangle 3" style="position:absolute;margin-left:397.5pt;margin-top:2.05pt;width:448.7pt;height:708.45pt;z-index:251658245;mso-position-horizontal:{KW};mso-position-horizontal-relative:margin;mso-position-vertical:absolute;mso-position-vertical-relative:text" filled="f">"#,
            r#"<v:textbox><w:txbxContent>"#,
            r#"<w:p><w:r><w:t>Purpose: This evidence summary</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:rect></w:pict></w:r></w:p>"#
        ),
        KW = keyword
    )
}

fn body_textbox(document: &docx_model::Document) -> Option<&docx_model::Textbox> {
    let Block::Paragraph(paragraph) = document.sections[0].body.first()? else {
        return None;
    };
    paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .find_map(|content| match content {
            RunContent::Textbox(textbox) => Some(textbox),
            _ => None,
        })
}

/// The IHM law (L5-191 AC[6], 226 words lost today): a shape with
/// `mso-position-horizontal:right` parses the alignment as data -
/// the `h_align` the layout resolves, the twin of the DrawingML
/// `wp:align` of the L-WPS3 law. The stale `margin-left` stays in
/// `left_tw` (raw), inert under the alignment.
#[test]
fn a_right_aligned_vml_shape_parses_the_alignment_as_data() {
    let document = parse_body(&aligned_pict("right"));

    let Some(textbox) = body_textbox(&document) else {
        panic!("the aligned v:rect pict must carry a Textbox");
    };
    let position = &textbox.position;
    assert_eq!(
        position.h_align.as_deref(),
        Some("right"),
        "the alignment keyword parses as the h_align data"
    );
    assert_eq!(
        position.h_relative,
        TextboxRelative::Margin,
        "the -relative origin maps the margin box"
    );
    // The raw geometry stays verbatim (the resolution owns the
    // placement law): the stale offset, the width.
    assert_eq!(position.left_tw, 7950, "the stale margin-left stays raw");
    assert_eq!(position.width_tw, 8974, "width 448.7pt");
    assert_eq!(textbox.paragraphs.len(), 1, "the content paragraph");
}

/// The left and center keywords parse under the same law (the
/// summary-me-we carriers write `left` with a zero offset, the
/// L5-224 carrier writes `center`).
#[test]
fn left_and_center_keywords_parse_as_alignments() {
    for keyword in ["left", "center"] {
        let document = parse_body(&aligned_pict(keyword));
        let Some(textbox) = body_textbox(&document) else {
            panic!("the {keyword}-aligned pict must carry a Textbox");
        };
        assert_eq!(
            textbox.position.h_align.as_deref(),
            Some(keyword),
            "the {keyword} keyword parses as h_align"
        );
    }
}

/// The pin (T22f verbatim): `mso-position-horizontal:absolute` -
/// and the keyword's absence - keep the offset law, no alignment
/// data.
#[test]
fn the_absolute_keyword_keeps_the_offset_law() {
    for pict in [
        aligned_pict("absolute"),
        aligned_pict("absolute").replace(";mso-position-horizontal:absolute", ""),
    ] {
        let document = parse_body(&pict);
        let Some(textbox) = body_textbox(&document) else {
            panic!("the offset pict must carry a Textbox");
        };
        assert_eq!(
            textbox.position.h_align, None,
            "the offset law carries no alignment data"
        );
        assert_eq!(
            textbox.position.h_relative,
            TextboxRelative::Margin,
            "the relative origin still parses"
        );
        assert_eq!(textbox.position.left_tw, 7950, "the offset applies");
    }
}

/// The DrawingML half of the law, the REAL Word structure: the
/// `wps:wsp` of a choice lives inside an `a:graphic` /
/// `a:graphicData` wrapper whose URI is `wordprocessingShape`. A
/// choice carrying a wrap wins over the VML fallback (the errata
/// of the causa-3c law) - the IHM OGL box (L5-191 AC[7],
/// `wp:wrapSquare`) serves from the Choice, and the graphicData
/// skip swallows the whole `wps:wsp` today: the textbox reaches
/// the model with ZERO paragraphs and the text is lost.
#[test]
fn a_wps_choice_inside_a_graphic_wrapper_keeps_its_txbx_content() {
    let xml = concat!(
        r#"<w:p><w:r><mc:AlternateContent>"#,
        r#"<mc:Choice Requires="wps"><w:drawing>"#,
        r#"<wp:anchor distT="45720" distB="45720" distL="114300" distR="114300" simplePos="0" relativeHeight="251658248" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
        r#"<wp:simplePos x="0" y="0"/>"#,
        r#"<wp:positionH relativeFrom="margin"><wp:align>right</wp:align></wp:positionH>"#,
        r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>4916347</wp:posOffset></wp:positionV>"#,
        r#"<wp:extent cx="5709285" cy="1404620"/>"#,
        r#"<wp:effectExtent l="0" t="0" r="24765" b="18415"/>"#,
        r#"<wp:wrapSquare wrapText="bothSides"/>"#,
        r#"<wp:docPr id="217" name="Text Box 2"/>"#,
        r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
        r#"<wps:wsp><wps:cNvSpPr txBox="1"/>"#,
        r#"<wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="5709285" cy="1404620"/></a:xfrm>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr>"#,
        r#"<wps:txbx><w:txbxContent>"#,
        r#"<w:p><w:r><w:t>Crown copyright 2026</w:t></w:r></w:p>"#,
        r#"</w:txbxContent></wps:txbx>"#,
        r#"</wps:wsp></a:graphicData></a:graphic>"#,
        r#"</wp:anchor></w:drawing></mc:Choice>"#,
        r#"<mc:Fallback><w:pict><v:shape style="position:absolute;margin-left:398.35pt;margin-top:387.1pt;width:449.55pt;height:110.6pt"><v:textbox><w:txbxContent>"#,
        r#"<w:p><w:r><w:t>VML perde</w:t></w:r></w:p>"#,
        r#"</w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback>"#,
        r#"</mc:AlternateContent></w:r></w:p>"#
    )
    .to_string();
    let document = parse_body(&xml);

    let Some(textbox) = body_textbox(&document) else {
        panic!("the wrapping choice must serve the shape as a Textbox");
    };
    assert_eq!(
        textbox.paragraphs.len(),
        1,
        "the graphicData wrapper must not swallow the txbxContent, got {} paragraphs",
        textbox.paragraphs.len()
    );
    assert!(
        matches!(&textbox.paragraphs[0].runs[0].content[0],
            RunContent::Text(text) if text == "Crown copyright 2026"),
        "the Choice text survives the graphic wrapper"
    );
    assert_eq!(
        textbox.position.wrap,
        docx_model::AnchorWrap::Square,
        "the wrap that made the Choice win"
    );
    assert_eq!(
        textbox.position.h_align.as_deref(),
        Some("right"),
        "the wp:align reaches the same alignment data"
    );
}
