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

//! L1 tests of the law L-ANCSHAPE-CELL (G3 lotto 33, package
//! MICRO-L5-199, verbale `TMP/g3/wt-ancshape-in-cell/`): an anchored
//! wps shape inside a TABLE CELL is no blind `image in table cell`
//! reason - the golden places it page-absolute off the HOST CELL
//! PARAGRAPH (the certificate boxes of the L5-199 carrier: 30
//! wrapNone rects the reference draws as white-filled 0.75 pt
//! stroked frames).
//!
//! The measured laws:
//! - H (text/column relative): the CELL's content-box left (the
//!   grid start plus the cell's left margin - the geometric box,
//!   not the text pad) plus the VML twin's `margin-left` (the
//!   golden: border 1140 + cellMar 108 + offset, exact on every
//!   wide shape);
//! - V (paragraph relative): the host paragraph's FIRST LINE BOX
//!   TOP plus the twin's `margin-top` (the L-ANCHOR-V mirror);
//! - the PAINT comes from the Choice's `wps:spPr` - the fallback
//!   twin carries no fillcolor/stroked while the golden draws the
//!   Choice's white fill and stroke (the twin is a stale geometry
//!   copy);
//! - a non-`rect` preset (the L5-230 arrows) keeps an honest,
//!   TYPED reason.
//!
//! The probe face at 11 pt: ascent 176 tw. `DocxSpec::a4` margins
//! are 720 tw; the fixture table declares zero cell margins so the
//! column origin is the grid origin itself.

mod support;

use docx_model::Feature;
use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#
        ),
        W = support::W_NS
    )
}

/// One anchored shape inside the first paragraph of a one-cell
/// table: the Choice carries the geometry offsets (`posH`/`posV`,
/// EMU), the extent and the spPr paint; the Fallback carries the
/// VML twin geometry (margin-left/top in pt) with NO paint - the
/// measured carrier form (the L5-199 certificate).
fn anchored_shape(prst: &str, paint: &str, fallback_style: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="6000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:t>Host line</w:t></w:r>"#,
            r#"<w:r><mc:AlternateContent>"#,
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor behindDoc="0" simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>190500</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>63500</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="228600"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:wrapNone/>"#,
            r#"<wp:docPr id="1" name="Box 1"/>"#,
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr>"#,
            r#"<a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="228600"/></a:xfrm>"#,
            r#"<a:prstGeom prst="{prst}"><a:avLst/></a:prstGeom>"#,
            r#"{paint}"#,
            r#"</wps:spPr>"#,
            r#"<wps:txbx><w:txbxContent><w:p/></w:txbxContent></wps:txbx>"#,
            r#"</wps:wsp></wp:anchor></w:drawing></mc:Choice>"#,
            r#"<mc:Fallback><w:pict>"#,
            r#"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe">"#,
            r#"<v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"#,
            r##"<v:shape id="Box1" type="#_x0000_t202" style="{style}">"##,
            r#"<v:textbox><w:txbxContent><w:p/></w:txbxContent></v:textbox>"#,
            r#"</v:shape></w:pict></mc:Fallback>"#,
            r#"</mc:AlternateContent></w:r></w:p>"#,
            r#"</w:tc></w:tr></w:tbl>"#,
        ),
        prst = prst,
        paint = paint,
        style = fallback_style,
    )
}

/// The carrier paint: a white fill and a 0.75 pt black stroke (the
/// certificate boxes).
const RECT_PAINT: &str = concat!(
    r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>"#,
    r#"<a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#,
);

/// The carrier fallback twin: the VML geometry (margin-left 15 pt =
/// 300 tw, margin-top 5 pt = 100 tw, 100 x 18 pt), text-relative
/// axes, NO paint.
const RECT_FALLBACK: &str = concat!(
    r#"position:absolute;margin-left:15pt;margin-top:5pt;width:100pt;height:18pt;"#,
    r#"z-index:10;mso-position-horizontal-relative:text;mso-position-vertical-relative:text"#
);

fn compose(tag: &str, body: &str) -> engine::Composed {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The measured placement: the rect collects (no blind reason) and
/// lands on the page's textbox channel - the Choice's white fill
/// and 0.75 pt stroke over the VML twin's geometry, at the cell's
/// content-box left plus the 300 tw offset (x = 720 + 0 + 300) and
/// the host line's box top plus the 100 tw offset (y = 720 + 100:
/// the table opens at the text top, zero margins and borders).
#[test]
fn anchored_rect_in_cell_places_page_absolute() {
    let composed = compose(
        "cellshape-rect",
        &anchored_shape("rect", RECT_PAINT, RECT_FALLBACK),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "an anchored rect in a cell is no fallback reason"
    );
    let boxes = &composed.document.pages[0].textboxes;
    assert_eq!(boxes.len(), 1, "the shape reaches the textbox channel");
    let shape = &boxes[0];
    assert!(shape.lines.is_empty(), "the empty shape carries no lines");
    assert_eq!(
        (
            shape.x_tw.get(),
            shape.y_tw.get(),
            shape.width_tw.get(),
            shape.height_tw.get()
        ),
        (1020, 820, 2000, 360),
        "the cell content-box column origin and the host line box top"
    );
    let fill = shape.fill.expect("the Choice's white fill is stamped");
    assert_eq!((fill.r, fill.g, fill.b), (1.0, 1.0, 1.0));
    let stroke = shape.stroke.expect("the Choice's black stroke is stamped");
    assert_eq!((stroke.r, stroke.g, stroke.b), (0.0, 0.0, 0.0));
    assert_eq!(shape.stroke_width_tw.get(), 15, "0.75 pt = 15 tw");
}

/// The L5-230 control: a non-rect preset keeps an honest, TYPED
/// reason (the downArrow arrows) - never the blind
/// `image in table cell`.
#[test]
fn non_rect_preset_keeps_the_typed_reason() {
    let composed = compose(
        "cellshape-arrow",
        &anchored_shape("downArrow", RECT_PAINT, RECT_FALLBACK),
    );
    let FallbackDecision::Fallback(reasons) = &composed.decision else {
        panic!("a non-rect preset stays beyond the perimeter");
    };
    assert!(
        reasons.iter().any(|reason| matches!(
            &reason.feature,
            Feature::Other(text) if text.contains("wps shape in table cell: downArrow")
        )),
        "the typed reason names the preset, got {reasons:?}"
    );
}

/// The unserved-choice control (a preset without an outline): a Choice with NO
/// txbxContent cannot serve a shape alone, but its preset still
/// stamps on the winning fallback twin - a non-rect preset keeps
/// the typed reason even unserved.
#[test]
fn unserved_non_rect_choice_keeps_the_typed_reason() {
    // The carrier form minus the Choice's txbx: the paint and the
    // preset stay, the shape cannot serve alone.
    let body = anchored_shape("cube", RECT_PAINT, RECT_FALLBACK).replace(
        concat!(
            r#"<wps:txbx><w:txbxContent><w:p/></w:txbxContent></wps:txbx>"#,
            r#"</wps:wsp></wp:anchor></w:drawing></mc:Choice>"#,
        ),
        r#"</wps:wsp></wp:anchor></w:drawing></mc:Choice>"#,
    );
    assert!(
        !body.contains("<wps:txbx>"),
        "the fixture edit removed the Choice textbox"
    );
    let composed = compose("cellshape-unserved", &body);
    let FallbackDecision::Fallback(reasons) = &composed.decision else {
        panic!("an unserved non-rect preset stays beyond the perimeter");
    };
    assert!(
        reasons.iter().any(|reason| matches!(
            &reason.feature,
            Feature::Other(text) if text.contains("wps shape in table cell: cube")
        )),
        "the preset stamps even on an unserved choice, got {reasons:?}"
    );
}

/// L-BLOCKARROW in a cell (the L5-230 arrows): the outline lands on the
/// seat of the anchored shapes, the content-box left and the line top.
#[test]
fn a_block_arrow_paints_inside_its_cell() {
    let body = anchored_shape("downArrow", RECT_PAINT, RECT_FALLBACK).replace(
        r#"<wps:txbx><w:txbxContent><w:p/></w:txbxContent></wps:txbx>"#,
        "",
    );
    assert!(!body.contains("<wps:txbx>"));
    let composed = compose("cellshape-blockarrow", &body);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    assert!(page.textboxes.is_empty(), "the arrow is no box");
    assert_eq!(page.freeforms.len(), 1);
    let arrow = &page.freeforms[0];
    assert_eq!((arrow.x_tw.get(), arrow.y_tw.get()), (1020, 820));
    assert_eq!(arrow.subpaths[0].len(), 7);
    assert!(arrow.fill.is_some() && arrow.stroke.is_some());
}

/// L5-230: inside a cell the margin is the cell's own, on both axes,
/// and the drawing never crosses the right edge of the content.
#[test]
fn a_margin_relative_arrow_reads_its_cell() {
    let seat = |tag: &str, offset: &str| {
        let body = anchored_shape("downArrow", RECT_PAINT, RECT_FALLBACK)
            .replace(
                r#"<wps:txbx><w:txbxContent><w:p/></w:txbxContent></wps:txbx>"#,
                "",
            )
            .replace(r#"relativeFrom="column""#, r#"relativeFrom="margin""#)
            .replace(r#"relativeFrom="paragraph""#, r#"relativeFrom="margin""#)
            .replace("190500", offset)
            .replace(
                r#"<w:p><w:r><w:t>Host line"#,
                r#"<w:p/><w:p><w:r><w:t>Host line"#,
            );
        let composed = compose(tag, &body);
        let arrow = &composed.document.pages[0].freeforms[0];
        (arrow.x_tw.get(), arrow.y_tw.get())
    };
    // The host is the second paragraph, the seat the top of the cell.
    assert_eq!(seat("cellshape-margin", "190500"), (1020, 820));
    // 6000 tw of room, 2000 tw of arrow.
    assert_eq!(seat("cellshape-clamp", "3810000"), (4720, 820));
}

/// The paint-stamp control (the causa-3c twin): the fallback twin
/// carries no paint and the Choice's paint owns the box - the
/// anchor-only run keeps the twin's own unpainted shape when the
/// Choice declares nothing (the five paper carriers' bare `a:ln`
/// draws nothing).
#[test]
fn unpainted_choice_keeps_the_twin_unpainted() {
    let body = anchored_shape("rect", "", RECT_FALLBACK);
    let composed = compose("cellshape-nopaint", &body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the shape still places - the reason question is about the paint"
    );
    let boxes = &composed.document.pages[0].textboxes;
    assert_eq!(boxes.len(), 1, "the shape places regardless of paint");
    assert!(
        boxes[0].fill.is_none() && boxes[0].stroke.is_none(),
        "no Choice paint, no stamped paint"
    );
}

/// L-CELLBOXTEXT (R-29, `sonda596.py`): the text of an anchored box of a
/// cell is drawn in the box, like the one of a box of the body.
#[test]
fn the_text_of_a_box_in_a_cell_is_drawn() {
    let body = anchored_shape("rect", RECT_PAINT, RECT_FALLBACK).replace(
        r#"<w:txbxContent><w:p/></w:txbxContent>"#,
        r#"<w:txbxContent><w:p><w:r><w:t>Inside</w:t></w:r></w:p></w:txbxContent>"#,
    );
    let composed = compose("cellshape-text", &body);
    let shape = &composed.document.pages[0].textboxes[0];
    assert_eq!(shape.lines.len(), 1);
    let run = &shape.lines[0].runs[0];
    assert_eq!(run.glyphs.len(), 6);
    // The host line and the box share one face, in the merged table.
    assert!(run.font < composed.document.fonts.len());
    // The top inset (72) and the ascent (176) below the top of the box.
    assert_eq!(shape.lines[0].baseline_tw.get(), 72 + 176);
}
