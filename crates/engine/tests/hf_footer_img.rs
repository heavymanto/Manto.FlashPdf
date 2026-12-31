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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the anchored (wrapNone and friends) image inside a
//! FOOTER part (G3 lotto 30, law HF-FOOTER-IMG, verbale
//! `TMP\g3\wt-imgdeficit\verbale.md` RED-1 - ratifica differita):
//! the T28x-g machine extends to the footer parts with the laws
//! measured black-box on the LO golden masters:
//!
//! - H `relativeFrom="column"`/`"margin"`: x = page left margin +
//!   posOffset (L4-118 golden: 70.9 + 374.9 = 445.8 exact at the
//!   tenth; the header twin's single-column approximation);
//! - V `relativeFrom="paragraph"`: y = the ANCHOR PARAGRAPH's
//!   first-line BOX TOP + posOffset, where the paragraph top comes
//!   from the BOTTOM-ANCHORED footer stack (L4-118 golden: image
//!   top 788.55 pt top-down = rhythm top 788.6; the L5-202 banner
//!   twin: 712.85 = rhythm top 731.1 - 18.275);
//! - H `relativeFrom="page"`: x = the absolute page coordinate (the
//!   L5-202/203/208 banner: x = 1.05 pt), the extent passing
//!   through unclamped (612.55 pt on a 612 pt page - the PDF
//!   MediaBox clips, `pdfimages` counts the use);
//! - the image renders on EVERY page carrying that footer, in
//!   front of the text unless `behindDoc`; the anchor consumes no
//!   flow (the TXBX-FOOTPRINT twin).
//!
//! The wrap kind is data (ANY wrap renders floating here - the
//! L4-118 carrier is wrapTight), and the unmeasured combinations (a
//! paragraph H, a character origin) keep the honest
//! `image in header/footer` reason.

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use pdf_out::RenderImage;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// The corpus styles of the T20a fixture (docDefaults Probe 11 pt,
/// after=0, an empty default paragraph style).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One `wp:anchor` + `pic:pic` drawing run with the given axes and
/// extent (twips; the EMU conversion is `tw * 635`).
fn anchor_run(
    h_rel: &str,
    off_h: i32,
    v_rel: &str,
    off_v: i32,
    cx: i32,
    cy: i32,
    wrap: &str,
) -> String {
    let wrap_xml = match wrap {
        "none" => "<wp:wrapNone/>".to_string(),
        other => format!(r#"<wp:wrap{other} wrapText="largest"/>"#),
    };
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="{}"><wp:posOffset>{}</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="{}"><wp:posOffset>{}</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="{}" cy="{}"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"{}"#,
            r#"<wp:docPr id="1" name="logo"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="l.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="rIdL"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{}" cy="{}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#,
        ),
        h_rel,
        off_h * 635,
        v_rel,
        off_v * 635,
        cx * 635,
        cy * 635,
        wrap_xml,
        cx * 635,
        cy * 635,
    )
}

/// A footer part whose single paragraph carries "FF" and the
/// anchor (the header twin's shape).
fn footer_xml(anchor: Option<&str>) -> String {
    let drawing = anchor.unwrap_or("");
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:ftr xmlns:w="{}" xmlns:r="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<w:p><w:r><w:t>FF</w:t></w:r>{}</w:p></w:ftr>"#,
        ),
        support::W_NS,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        drawing,
    )
}

/// A footer part of TWO paragraphs - the anchor-only one and the
/// "FF" one - with `anchor_last` deciding the order: the anchor
/// paragraph's top moves with the stack when it is NOT the last
/// (the bottom-anchored seat). The `false` order is the L4-118
/// carrier's real shape (an anchor-only first paragraph above the
/// funding statement).
fn footer_xml_two(anchor: &str, anchor_last: bool) -> String {
    let (p1, p2) = if anchor_last {
        (
            r#"<w:p><w:r><w:t>FF</w:t></w:r></w:p>"#.to_string(),
            format!("<w:p>{anchor}</w:p>"),
        )
    } else {
        (
            format!("<w:p>{anchor}</w:p>"),
            r#"<w:p><w:r><w:t>FF</w:t></w:r></w:p>"#.to_string(),
        )
    };
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:ftr xmlns:w="{}" xmlns:r="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            "{}{}</w:ftr>",
        ),
        support::W_NS,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        p1,
        p2,
    )
}

/// The footer part's image relationship (rIdL -> media/image1.png).
fn footer_rels() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rIdL" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>"#,
        r#"</Relationships>"#,
    )
    .to_string()
}

fn sectpr() -> String {
    concat!(
        r#"<w:sectPr><w:footerReference w:type="default" r:id="rIdF1"/>"#,
        r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1440" w:right="720" w:bottom="1440" w:left="720""#,
        r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
    )
    .to_string()
}

/// Two-plus pages of body ("corpo" words), the footer part, its rels
/// and the anchor placement.
fn compose_fixture(dir: &TempDir, part_xml: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body: Vec<&str> = (0..150).map(|_| "corpo").collect();
    let mut spec = DocxSpec::a4(&body)
        .with_styles(&styles())
        .with_sectpr(&sectpr());
    spec.hf_parts
        .push(("word/footer1.xml".to_string(), part_xml.to_string()));
    spec.footer_refs.push("footer1.xml".to_string());
    spec.part_rels
        .push(("word/footer1.xml".to_string(), footer_rels()));
    spec.media.push((
        "word/media/image1.png".to_string(),
        flat_png(10, 5, 2, 0x42),
    ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The single-paragraph footer's anchor-paragraph top: the footer
/// anchor (16838 - 360 = 16478) minus the line box (D 44 + A 176),
/// so 16258 - the number every V test below reads.
const RHYTHM_TOP: i32 = 16258;

#[test]
fn footer_paragraph_anchor_renders_on_every_page_at_the_paragraph_top_law() {
    // The laws (the L4-118 golden shape): H = left margin (720) +
    // 144 = 864; V = the anchor paragraph's first-line top (16258,
    // from the BOTTOM-ANCHORED stack: anchor 16478 - D 44 = baseline
    // 16434, minus A 176) - 144 = 16114. Every page of the section
    // carries the image; the document converts (no honest reason).
    let dir = TempDir::new("hf-footer-img-p1");
    let composed = compose_fixture(
        &dir,
        &footer_xml(Some(&anchor_run(
            "margin",
            144,
            "paragraph",
            -144,
            720,
            360,
            "none",
        ))),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a wrapNone footer anchor is no reason: {composed:?}"
    );
    assert!(composed.document.pages.len() >= 2, "two body pages");
    let expected = RenderImage {
        image: 0,
        x_tw: mantoconvert_units::Twips::new(864),
        width_tw: mantoconvert_units::Twips::new(720),
        height_tw: mantoconvert_units::Twips::new(360),
        y_tw: mantoconvert_units::Twips::new(16114),
        floating: true,
        behind_doc: false,
        crop: None,
    };
    for page in &composed.document.pages {
        assert_eq!(
            page.anchored_images,
            vec![expected.clone()],
            "every page carries the footer logo at the law position"
        );
    }
}

#[test]
fn footer_column_anchor_renders_at_the_left_margin() {
    // The L4-118 carrier shape: H `relativeFrom="column"` (the
    // part's text column IS the page left margin, the header twin's
    // single-column approximation) and a wrapTight wrap - the wrap
    // never engages in the part, the image renders floating.
    // Fixture: H column + 144 -> 720 + 144 = 864, V paragraph
    // - 144 -> 16114 (the same placement as the margin twin).
    let dir = TempDir::new("hf-footer-img-column");
    let composed = compose_fixture(
        &dir,
        &footer_xml(Some(&anchor_run(
            "column",
            144,
            "paragraph",
            -144,
            720,
            360,
            "Tight",
        ))),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a column/wrapTight footer anchor is no reason: {composed:?}"
    );
    let expected = RenderImage {
        image: 0,
        x_tw: mantoconvert_units::Twips::new(864),
        width_tw: mantoconvert_units::Twips::new(720),
        height_tw: mantoconvert_units::Twips::new(360),
        y_tw: mantoconvert_units::Twips::new(16114),
        floating: true,
        behind_doc: false,
        crop: None,
    };
    for page in &composed.document.pages {
        assert_eq!(
            page.anchored_images,
            vec![expected.clone()],
            "the column/wrapTight anchor places at the same law position"
        );
    }
}

#[test]
fn footer_page_h_banner_places_absolute_and_keeps_the_full_extent() {
    // The L5-202/203/208 banner shape: H `relativeFrom="page"` is
    // the ABSOLUTE page coordinate (the golden x = 1.05 pt = 21 tw)
    // and the extent passes through unclamped - the real banner is
    // 612.55 pt wide on a 612 pt page, LO lets the MediaBox clip
    // (fixture: 12250 tw > the 11906 tw page). V stays the
    // paragraph law: 16258 - 365 = 15893.
    let dir = TempDir::new("hf-footer-img-banner");
    let composed = compose_fixture(
        &dir,
        &footer_xml(Some(&anchor_run(
            "page",
            21,
            "paragraph",
            -365,
            12250,
            1573,
            "none",
        ))),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a page-H footer anchor is no reason: {composed:?}"
    );
    let expected = RenderImage {
        image: 0,
        x_tw: mantoconvert_units::Twips::new(21),
        width_tw: mantoconvert_units::Twips::new(12250),
        height_tw: mantoconvert_units::Twips::new(1573),
        y_tw: mantoconvert_units::Twips::new(15893),
        floating: true,
        behind_doc: false,
        crop: None,
    };
    for page in &composed.document.pages {
        assert_eq!(
            page.anchored_images,
            vec![expected.clone()],
            "the banner places at the absolute page x with the full extent"
        );
    }
}

#[test]
fn footer_anchor_paragraph_top_moves_with_the_stack() {
    // The anchor paragraph's top moves with the stack when it is
    // NOT the last: in the bottom-anchored footer the LAST
    // paragraph keeps the seat (the anchor-only ¶ second twin sits
    // at the plain rhythm top 16258 - 144), while the same anchor
    // in the FIRST of two paragraphs sits one boundary step higher
    // (the L4-118 carrier's real shape - an anchor-only first
    // paragraph above the funding text).
    let anchor = anchor_run("margin", 144, "paragraph", -144, 720, 360, "none");
    let dir = TempDir::new("hf-footer-img-first");
    let first = compose_fixture(&dir, &footer_xml_two(&anchor, false));
    assert_eq!(first.decision, FallbackDecision::Convert);
    let dir = TempDir::new("hf-footer-img-last");
    let last = compose_fixture(&dir, &footer_xml_two(&anchor, true));
    assert_eq!(last.decision, FallbackDecision::Convert);
    let y_first = first.document.pages[0].anchored_images[0].y_tw.get();
    let y_last = last.document.pages[0].anchored_images[0].y_tw.get();
    assert!(
        y_last > y_first,
        "the first-of-two anchor sits above the bottom seat (y_first={y_first}, y_last={y_last})"
    );
    assert_eq!(
        y_last - y_first,
        220,
        "the R-04 boundary step between the paragraphs (D_FF + A_pilcrow, after=before=0)"
    );
    assert_eq!(
        y_last,
        RHYTHM_TOP - 144,
        "the last paragraph keeps the footer anchor seat"
    );
    assert_eq!(
        y_first,
        RHYTHM_TOP - 144 - 220,
        "the first-of-two anchor reads its own paragraph's top, one step above the seat"
    );
}

#[test]
fn a_footer_paragraph_h_anchor_keeps_the_honest_reason() {
    // The unmeasured half stays honest: a PARAGRAPH H origin (or a
    // character one) keeps the `image in header/footer` reason - the
    // measured footer laws cover page/margin/column H only.
    let dir = TempDir::new("hf-footer-img-hpar");
    let composed = compose_fixture(
        &dir,
        &footer_xml(Some(&anchor_run(
            "paragraph",
            144,
            "paragraph",
            -144,
            720,
            360,
            "none",
        ))),
    );
    let FallbackDecision::Fallback(reasons) = composed.decision else {
        panic!("a paragraph-H footer anchor must keep the honest reason");
    };
    assert!(
        reasons.iter().any(|reason| matches!(
            &reason.feature,
            docx_model::Feature::Other(text) if text == "image in header/footer"
        )),
        "got {reasons:?}"
    );
    assert!(composed.document.pages[0].anchored_images.is_empty());
}

/// A footer part shaped like the L5-202/203/208 banner carrier: the
/// anchor and the PAGE field live inside one `w:sdt`-wrapped
/// paragraph, with a trailing empty paragraph after the shell.
fn footer_xml_sdt(anchor: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:ftr xmlns:w="{}" xmlns:r="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<w:sdt><w:sdtPr><w:id w:val="1"/></w:sdtPr><w:sdtContent>"#,
            r#"<w:p>{}"#,
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
            r#"<w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
            r#"<w:r><w:t>2</w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            r#"</w:p></w:sdtContent></w:sdt>"#,
            r#"<w:p/></w:ftr>"#,
        ),
        support::W_NS,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        anchor,
    )
}

#[test]
fn an_sdt_wrapped_anchor_binds_the_flow_line_top() {
    // The L5-202 banner carrier shape (companion defect, exposed by
    // the law): the sdt shell's edge marker strands alone in the
    // segment BEFORE the image segment, and the part walk composed
    // it as a PHANTOM LINE above the field text - LO's footer stack
    // has no such line (the golden page number sits at the baseline
    // ours does, the banner 12.55 pt lower than ours). The
    // flow-transparent marker must not open a line: the anchor
    // paragraph's first line is the FIELD TEXT line, so the image
    // top = its rhythm top (16038: anchor 16478 - D 44 - step 220 -
    // A 176) - 365 = 15673, NOT the phantom's 15818 - 365.
    let dir = TempDir::new("hf-footer-img-sdt");
    let composed = compose_fixture(
        &dir,
        &footer_xml_sdt(&anchor_run(
            "page",
            21,
            "paragraph",
            -365,
            12250,
            1573,
            "none",
        )),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the sdt-wrapped banner anchor is no reason: {composed:?}"
    );
    let expected = RenderImage {
        image: 0,
        x_tw: mantoconvert_units::Twips::new(21),
        width_tw: mantoconvert_units::Twips::new(12250),
        height_tw: mantoconvert_units::Twips::new(1573),
        y_tw: mantoconvert_units::Twips::new(15673),
        floating: true,
        behind_doc: false,
        crop: None,
    };
    for page in &composed.document.pages {
        assert_eq!(
            page.anchored_images,
            vec![expected.clone()],
            "the banner binds the FLOW line's top, not the phantom marker line's"
        );
    }
}

#[test]
fn a_frame_without_a_width_is_as_wide_as_its_picture() {
    // L-PARTFRAME (R-50): the frame hugs the picture, and stops at the
    // width of the column (11906 - 2 x 720 = 10466).
    let left = |width_tw: i32| {
        let run = anchor_run("margin", 0, "paragraph", 0, width_tw, 360, "none");
        let from = run.find("<wp:simplePos ").expect("the anchor");
        let to = run.find("<wp:extent").expect("the extent");
        let inline = format!("{}{}", &run[..from], &run[to..])
            .replace("<wp:wrapNone/>", "")
            .replace("</wp:anchor>", "</wp:inline>");
        let open = inline.find("<wp:anchor").expect("the anchor");
        let end = open + inline[open..].find('>').expect("its end");
        let inline = format!(
            r#"{}<wp:inline distT="0" distB="0" distL="0" distR="0">{}"#,
            &inline[..open],
            &inline[end + 1..]
        );
        let framed = format!(
            r#"<w:p><w:pPr><w:framePr w:vAnchor="page" w:hAnchor="page" w:xAlign="center" w:y="9000"/></w:pPr>{inline}</w:p><w:p><w:r><w:t>FF</w:t></w:r></w:p>"#
        );
        let part = footer_xml(None).replace("<w:p><w:r><w:t>FF</w:t></w:r></w:p>", &framed);
        let dir = TempDir::new("hf-footer-img-frame");
        let composed = compose_fixture(&dir, &part);
        let page = &composed.document.pages[0];
        page.lines
            .iter()
            .flat_map(|line| &line.images)
            .next()
            .expect("the picture")
            .x_tw
            .get()
    };
    assert_eq!(left(2000), (11_906 - 2000) / 2);
    assert_eq!(left(10_900), 720);
}

/// L-HFCELLIMG (R-33): the picture anchored in a cell of the footer hangs
/// from its paragraph and its cell, also when the file measures it from the
/// page or the margin. LibreOffice probe `sonda655.py`.
#[test]
fn a_picture_anchored_in_a_footer_cell_follows_the_cell() {
    let seat = |h_rel: &str, v_rel: &str| {
        let anchor = anchor_run(h_rel, 144, v_rel, 60, 720, 360, "none");
        let cell = |content: &str| {
            format!(
                r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr><w:p>{content}</w:p></w:tc>"#
            )
        };
        let table = format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/><w:tblCellMar>"#,
                r#"<w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
                r#"</w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/>"#,
                r#"<w:gridCol w:w="3000"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>"#
            ),
            cell("<w:r><w:t>uno</w:t></w:r>"),
            cell(&format!("{anchor}<w:r><w:t>due</w:t></w:r>")),
        );
        let part =
            footer_xml(None).replace("<w:p><w:r><w:t>FF", &format!("{table}<w:p><w:r><w:t>FF"));
        let dir = TempDir::new("hf-footer-cell");
        let composed = compose_fixture(&dir, &part);
        for page in &composed.document.pages {
            assert_eq!(page.anchored_images.len(), 1, "{h_rel} {v_rel}");
        }
        let image = &composed.document.pages[0].anchored_images[0];
        (image.x_tw.get(), image.y_tw.get())
    };
    let (x, y) = seat("column", "paragraph");
    assert!((720 + 3000..720 + 3000 + 300).contains(&x), "{x}");
    assert!((15_000..RHYTHM_TOP).contains(&y), "{y}");
    assert_eq!(seat("margin", "margin"), (x, y));
    assert_eq!(seat("page", "page"), (x - 108, y));
}

/// L-HFCELLBOX (R-33): the text box anchored in a cell of the footer hangs
/// from the first line of its paragraph and from the text of its cell.
/// LibreOffice probe `sonda665.py`.
#[test]
fn a_text_box_anchored_in_a_footer_cell_is_drawn() {
    let seat = |h_rel: &str, v_rel: &str| {
        let anchor = format!(
            concat!(
                r#"<w:r><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" "#,
                r#"xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" "#,
                r#"xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" "#,
                r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
                r#"<mc:Choice Requires="wps"><w:drawing><wp:anchor behindDoc="0" layoutInCell="1">"#,
                r#"<wp:positionH relativeFrom="{}"><wp:posOffset>91440</wp:posOffset></wp:positionH>"#,
                r#"<wp:positionV relativeFrom="{}"><wp:posOffset>38100</wp:posOffset></wp:positionV>"#,
                r#"<wp:extent cx="914400" cy="457200"/><wp:wrapNone/><a:graphic>"#,
                r#"<a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp>"#,
                r#"<wps:spPr><a:prstGeom prst="rect"/></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r>"#,
                r#"<w:t>box</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr/></wps:wsp>"#,
                r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice></mc:AlternateContent></w:r>"#
            ),
            h_rel, v_rel
        );
        let cell = |content: &str| {
            format!(
                r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr><w:p>{content}</w:p></w:tc>"#
            )
        };
        let table = format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/><w:tblCellMar>"#,
                r#"<w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
                r#"</w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/>"#,
                r#"<w:gridCol w:w="3000"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>"#
            ),
            cell("<w:r><w:t>uno</w:t></w:r>"),
            cell(&format!("{anchor}<w:r><w:t>due</w:t></w:r>")),
        );
        let part =
            footer_xml(None).replace("<w:p><w:r><w:t>FF", &format!("{table}<w:p><w:r><w:t>FF"));
        let dir = TempDir::new("hf-footer-cell-box");
        let composed = compose_fixture(&dir, &part);
        for page in &composed.document.pages {
            assert_eq!(page.textboxes.len(), 1, "{h_rel} {v_rel}");
        }
        let textbox = &composed.document.pages[0].textboxes[0];
        assert_eq!(textbox.lines.len(), 1, "its text");
        (textbox.x_tw.get(), textbox.y_tw.get())
    };
    let (x, y) = seat("column", "paragraph");
    assert!((720 + 3000..720 + 3000 + 300).contains(&x), "{x}");
    assert!((15_000..RHYTHM_TOP).contains(&y), "{y}");
    assert_eq!(seat("page", "paragraph"), (x, y));
    assert_eq!(seat("margin", "paragraph"), (720 + 144, y));
    assert_eq!(seat("column", "margin"), (x, 1440 + 60));
}
