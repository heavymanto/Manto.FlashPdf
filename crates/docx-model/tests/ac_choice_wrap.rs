// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the law L-AC-CHOICE-WRAP (G3 lotto 33, the
//! WRAP-BOTHSIDES completion: verbale `TMP\g3\wt-wrap229232\
//! verbale.md` §3, the M1/M2 mutations on the L5-229 template -
//! black-box evidence, no LibreOffice source read):
//!
//! the wrap of an `mc:AlternateContent` follows the **Choice** half:
//! when the Choice carries an anchored `wps` shape, the VML wrap
//! declarations of the Fallback (`mso-wrap-style`, `w10:wrap`) are
//! DEAD MARKUP LibreOffice never reads - the anchored twin of the
//! INLINE-WPS errata (the Choice inline wins over the pict).
//!
//! - M1: the seven template ghosts stripped of their fallback
//!   declarations render IDENTICAL to the golden (the fallback is
//!   dead for the wrap);
//! - M2: a Choice `wrapNone` mutated to `wrapSquare` makes
//!   LibreOffice break the labels exactly like our wrap build (the
//!   Choice guides).
//!
//! The fallback pict still RENDERS under a wrapNone Choice (the
//! causa-3c law: same geometry, same text - only the wrap decision
//! moves to the Choice).
//!
//! Census (census_law_perimeter.py): 49 G3 carriers, 7911 dead
//! declarations (L5-170 alone 6986); ZERO cert/laundered ACs with a
//! Choice - the certified parks are immune by construction.
//!
//! RED stage: runtime - the fallback pict parses with the VML wrap
//! laws of the WRAP-BOTHSIDES chain (L-W-SQ3), so the ghost
//! declarations arm `AnchorWrap::Square`/`TopAndBottom` today.

mod common;

use common::{W_NS, docx_bytes};
use docx_model::{AnchorWrap, Block, RunContent};
use ooxml_pkg::Package;

/// One `mc:AlternateContent`: the caller's Choice wrap element over
/// a minimal anchored wps textbox, plus a Fallback `w:pict` whose
/// shape style carries `mso-wrap-style:square` (the ghost form of
/// the L5-229/232 template) and an optional typed `w10:wrap` child.
fn ac(choice_wrap: &str, fallback_style: &str, fallback_child: &str) -> String {
    format!(
        concat!(
            r##"<mc:AlternateContent>"##,
            r##"<mc:Choice Requires="wps"><w:drawing>"##,
            r##"<wp:anchor behindDoc="0" simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"##,
            r##"<wp:simplePos x="0" y="0"/>"##,
            r##"<wp:positionH relativeFrom="paragraph"><wp:posOffset>635000</wp:posOffset></wp:positionH>"##,
            r##"<wp:positionV relativeFrom="paragraph"><wp:posOffset>190500</wp:posOffset></wp:positionV>"##,
            r##"<wp:extent cx="1270000" cy="635000"/>"##,
            r##"<wp:effectExtent l="0" t="0" r="0" b="0"/>"##,
            r##"<wp:docPr id="1" name="Shape1"/>"##,
            r##"{choice_wrap}"##,
            r##"<wps:wsp><wps:cNvSpPr txBox="1"/>"##,
            r##"<wps:txbx><w:txbxContent>"##,
            r##"<w:p><w:r><w:t xml:space="preserve">Nella shape</w:t></w:r></w:p>"##,
            r##"</w:txbxContent></wps:txbx></wps:wsp>"##,
            r##"</wp:anchor></w:drawing></mc:Choice>"##,
            r##"<mc:Fallback><w:pict>"##,
            r##"<v:shape id="Ghost" type="#_x0000_t202" style="position:absolute;margin-left:0;margin-top:0;width:200pt;height:66pt;z-index:10;{fallback_style}" stroked="f">"##,
            r##"{fallback_child}"##,
            r##"<v:textbox><w:txbxContent><w:p><w:r><w:t>box</w:t></w:r></w:p></w:txbxContent></v:textbox>"##,
            r##"</v:shape></w:pict></mc:Fallback>"##,
            r##"</mc:AlternateContent>"##,
        ),
        choice_wrap = choice_wrap,
        fallback_style = fallback_style,
        fallback_child = fallback_child,
    )
}

/// The ghost style of the template (the L5-229 census: square plus
/// the 9pt side distances).
const GHOST_STYLE: &str =
    "mso-wrap-style:square;mso-wrap-distance-left:9pt;mso-wrap-distance-right:9pt;";

fn document_with(shape: &str) -> docx_model::Document {
    let xml = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:document xmlns:w="{W_NS}""#,
            r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
            r#" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape""#,
            r#" xmlns:v="urn:schemas-microsoft-com:vml""#,
            r#" xmlns:w10="urn:schemas-microsoft-com:office:word">"#,
            r#"<w:body><w:p><w:r>{shape}</w:r></w:p>"#,
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
            r#"</w:body></w:document>"#,
        ),
        W_NS = W_NS,
        shape = shape,
    );
    let package = Package::from_bytes(&docx_bytes(&xml)).expect("package opens");
    docx_model::parse(&package).expect("parse succeeds")
}

/// The first body textbox, if any.
fn first_textbox(document: &docx_model::Document) -> Option<&docx_model::Textbox> {
    document.sections[0].body.iter().find_map(|block| {
        let Block::Paragraph(paragraph) = block else {
            return None;
        };
        paragraph.runs.iter().find_map(|run| {
            run.content.iter().find_map(|content| match content {
                RunContent::Textbox(textbox) => Some(textbox),
                _ => None,
            })
        })
    })
}

#[test]
fn a_ghost_style_square_under_a_wrapnone_choice_is_dead() {
    // The law (M1): the Choice carries `wp:wrapNone`, so the
    // fallback's `mso-wrap-style:square` never arms - the ghost
    // declarations are markup LibreOffice does not read.
    let document = document_with(&ac("<wp:wrapNone/>", GHOST_STYLE, ""));
    let textbox = first_textbox(&document).expect("the fallback pict renders");
    assert_eq!(
        textbox.position.wrap,
        AnchorWrap::None,
        "the fallback's mso-wrap-style:square is dead markup under a Choice"
    );
}

#[test]
fn b_ghost_w10_wrap_square_under_a_wrapnone_choice_is_dead() {
    // The element twin: the typed `w10:wrap` child of the fallback
    // is dead the same way (the census's agree-square fallbacks all
    // sit under Choice wrapSquares - skipped - or wrapNone - dead).
    let document = document_with(&ac(
        "<wp:wrapNone/>",
        GHOST_STYLE,
        r#"<w10:wrap type="square"/>"#,
    ));
    let textbox = first_textbox(&document).expect("the fallback pict renders");
    assert_eq!(
        textbox.position.wrap,
        AnchorWrap::None,
        "the fallback's w10:wrap square is dead markup under a Choice"
    );
}

#[test]
fn c_ghost_topandbottom_under_a_wrapnone_choice_is_dead() {
    // The barrier twin: a fallback `w10:wrap type="topAndBottom"`
    // under a wrapNone Choice never arms the barrier (the law is
    // the whole VML wrap vocabulary, not just the square).
    let document = document_with(&ac(
        "<wp:wrapNone/>",
        "",
        r#"<w10:wrap type="topAndBottom"/>"#,
    ));
    let textbox = first_textbox(&document).expect("the fallback pict renders");
    assert_eq!(
        textbox.position.wrap,
        AnchorWrap::None,
        "the fallback's w10:wrap topAndBottom is dead markup under a Choice"
    );
}

#[test]
fn d_the_pure_pict_stays_armed() {
    // The law's boundary (the L-W-SQ3 chain stays whole): a plain
    // `w:pict` with no AlternateContent wrapper arms the square on
    // its own declarations - the Tekstvak carriers.
    let body = concat!(
        r##"<w:pict>"##,
        r##"<v:shape id="Tekstvak" type="#_x0000_t202" style="position:absolute;margin-left:0;margin-top:0;width:200pt;height:66pt;z-index:10;mso-wrap-style:square" stroked="f">"##,
        r##"<v:textbox><w:txbxContent><w:p><w:r><w:t>box</w:t></w:r></w:p></w:txbxContent></v:textbox>"##,
        r##"</v:shape></w:pict>"##
    );
    let document = document_with(body);
    let textbox = first_textbox(&document).expect("the pure pict renders");
    assert_eq!(
        textbox.position.wrap,
        AnchorWrap::Square,
        "a pict outside any AlternateContent keeps the VML square law"
    );
}

#[test]
fn e_the_choice_wrapsquare_still_skips_the_fallback() {
    // The N2-5 stage B errata stays whole: a Choice carrying a wrap
    // wins over the fallback - the rendered textbox is the Choice's
    // (its own text), wrapped Square.
    let document = document_with(&ac(
        r#"<wp:wrapSquare wrapText="bothSides"/>"#,
        GHOST_STYLE,
        r#"<w10:wrap type="square"/>"#,
    ));
    let textbox = first_textbox(&document).expect("the Choice shape renders");
    assert_eq!(
        textbox.position.wrap,
        AnchorWrap::Square,
        "the Choice's wrapSquare arms (the fallback is skipped whole)"
    );
    let text = textbox
        .paragraphs
        .first()
        .and_then(|p| p.runs.first())
        .and_then(|run| run.content.first())
        .map(|content| match content {
            RunContent::Text(text) => text.clone(),
            _ => String::new(),
        })
        .unwrap_or_default();
    assert_eq!(
        text, "Nella shape",
        "the rendered textbox is the Choice's (the fallback never renders)"
    );
}

#[test]
fn f_the_fallback_geometry_survives_the_law() {
    // The causa-3c law stays whole: under a wrapNone Choice the
    // fallback pict still renders its own geometry and text (only
    // the wrap decision moved to the Choice).
    let document = document_with(&ac("<wp:wrapNone/>", GHOST_STYLE, ""));
    let textbox = first_textbox(&document).expect("the fallback pict renders");
    assert_eq!(textbox.position.width_tw, 4000, "the VML width in twips");
    let text = textbox
        .paragraphs
        .first()
        .and_then(|p| p.runs.first())
        .and_then(|run| run.content.first())
        .map(|content| match content {
            RunContent::Text(text) => text.clone(),
            _ => String::new(),
        })
        .unwrap_or_default();
    assert_eq!(text, "box", "the fallback's own text renders");
}
