// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! INLINE-WPS (G3, lotto 32, verbale `TMP\g3\wt-inlinewps\verbale.md`):
//! the line-box law of the inline `wps:wsp` shape - the T19 image's
//! twin with the box growing DOWN from the line top.
//!
//! The measured law (L-IW1, corrected by R-43 L-SHAPELINE: the constants
//! first read there, 0.90, 1.95 and 14.50 pt, were the `b` effect extent
//! and the 1.08 line spacing of the one document measured):
//!
//! ```text
//! shape_top   = line top + t                 (`wp:effectExtent`)
//! H_eff       = cy of the extent; |rot| = 90/270 -> the SWAPPED dimension (cx)
//! baseline    = line top + t + H_eff + b     (the text beside shares it)
//! line_height = max(t + H_eff + b, single line of the paragraph style)
//! ```
//!
//! The whole-move fit (L-IW4): the line is unbreakable - when it does
//! not fit, the WHOLE line migrates to the next page with the shape
//! top at the text top (the fillers stay behind). The content composes
//! in the inner frame `width - lIns - rIns` with the first baseline at
//! `top + tIns + A` (the T22f/L-ANCHOR-TXBX law, reused verbatim); the
//! text AFTER the shape in the same paragraph grafts onto the shape
//! line (the L-IMGLINE p4 machinery) with its pen at the shape's right
//! edge.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The probe face's effective ascent at 11 pt: hhea 800/1000 -> 176 tw.
const ASCENT_11PT_TW: i32 = 176;
/// `DocxSpec::a4` margins are 720 tw - the text top and left.
const TEXT_TOP_TW: i32 = 720;
const TEXT_LEFT_TW: i32 = 720;
/// The Word insets of the declared `wps:bodyPr` (lIns/tIns 91440/45720 EMU).
const TINS_TW: i32 = 72;
/// The single line of the style: the probe face at 11 pt, 176 + 44.
const STRUT_TW: i32 = 220;

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#
        ),
        W = support::W_NS
    )
}

/// One inline-wps shape inside its AlternateContent: the Choice half
/// (extent, spPr paint, the given body, Word-default bodyPr insets)
/// plus a VML fallback twin with DIFFERENT text (the double-render
/// guard). The fragment declares its own `wp`/`a`/`o` namespaces (the
/// builder's no-media root carries only w/m/mc/wps/v).
fn inline_shape(cx_emu: i64, cy_emu: i64, rot: i64, body: &str) -> String {
    format!(
        concat!(
            r#"<mc:AlternateContent xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:o="urn:schemas-microsoft-com:office:office">"#,
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="{cx}" cy="{cy}"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="1" name="Box1"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/>"#,
            r#"<wps:spPr>"#,
            r#"<a:xfrm rot="{rot}"><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#,
            r#"<a:solidFill><a:schemeClr val="lt1"/></a:solidFill>"#,
            r#"<a:ln w="6350"><a:solidFill><a:prstClr val="black"/></a:solidFill></a:ln>"#,
            r#"</wps:spPr>"#,
            r#"{body}"#,
            r#"<wps:bodyPr rot="0" vert="horz" wrap="square" lIns="91440" tIns="45720""#,
            r#" rIns="91440" bIns="45720" anchor="t"/>"#,
            r#"</wps:wsp></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></mc:Choice>"#,
            r#"<mc:Fallback><w:pict>"#,
            r#"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202""#,
            r#" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/>"#,
            r#"<v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"#,
            r##"<v:shape id="twin" type="#_x0000_t202" style="width:100pt;height:50pt;""##,
            r#" filled="f" stroked="f">"#,
            r#"<v:textbox inset="7.2pt,3.6pt,7.2pt,3.6pt"><w:txbxContent>"#,
            r#"<w:p><w:r><w:t>FALLBACK TEXT</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback>"#,
            r#"</mc:AlternateContent>"#,
        ),
        cx = cx_emu,
        cy = cy_emu,
        rot = rot,
        body = body,
    )
}

/// The shape body: one content paragraph at 11 pt.
fn txbx(text: &str) -> String {
    format!(
        concat!(
            r#"<wps:txbx><w:txbxContent>"#,
            r#"<w:p><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>{}</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></wps:txbx>"#,
        ),
        text
    )
}

/// A host paragraph carrying the shape alone.
fn shape_paragraph(shape: &str) -> String {
    format!(r#"<w:p><w:r>{}</w:r></w:p>"#, shape)
}

fn compose(tag: &str, extra_body: &str, paragraphs: &[&str]) -> engine::Composed {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(paragraphs)
        .with_extra_body(extra_body)
        .with_styles(&styles());
    let docx = dir.write("fixture.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn the_inline_shape_composes_its_own_tall_line() {
    // L-IW1: a 2000x1000 tw shape (100 pt tall) makes the line's box
    // [text_top, text_top + 1000], the baseline is the shape bottom. The
    // box renders at the line's box left with the spPr paint, and the
    // content's first baseline sits one ascent under the top inset -
    // NEVER the VML fallback twin.
    let shape = inline_shape(1_270_000, 635_000, 0, &txbx("box text"));
    let composed = compose("inlinewps-linebox", &shape_paragraph(&shape), &[]);
    assert_eq!(
        composed.document.pages.len(),
        1,
        "the tall line fits one page"
    );
    let page = &composed.document.pages[0];
    assert_eq!(
        page.textboxes.len(),
        1,
        "exactly one box - the Choice half, never a double render"
    );
    let textbox = &page.textboxes[0];
    assert_eq!(
        textbox.x_tw.get(),
        TEXT_LEFT_TW,
        "the box at the line box left"
    );
    assert_eq!(
        textbox.y_tw.get(),
        TEXT_TOP_TW,
        "the box top is the line top"
    );
    assert_eq!(textbox.width_tw.get(), 2000, "the extent width");
    assert_eq!(textbox.height_tw.get(), 1000, "the extent height");
    assert_eq!(
        textbox.fill.map(|c| (c.r, c.g, c.b)),
        Some((1.0, 1.0, 1.0)),
        "the white lt1 fill"
    );
    assert!(
        textbox
            .stroke
            .is_some_and(|c| c.r == 0.0 && c.g == 0.0 && c.b == 0.0),
        "the black stroke"
    );
    assert_eq!(textbox.stroke_width_tw.get(), 10, "a:ln w 6350 EMU = 10 tw");
    // The shape line: baseline = text_top + H_eff.
    assert_eq!(
        page.lines.len(),
        1,
        "the shape paragraph owns exactly one line"
    );
    assert_eq!(
        page.lines[0].baseline_tw.get(),
        TEXT_TOP_TW + 1000,
        "the baseline is the shape bottom"
    );
    // The content's first baseline: tIns + the content font's ascent,
    // box-relative (the T22f channel).
    assert_eq!(
        textbox.lines.len(),
        1,
        "the short content wraps on one line"
    );
    assert_eq!(
        textbox.lines[0].baseline_tw.get(),
        TINS_TW + ASCENT_11PT_TW,
        "the content's first baseline: top inset + one ascent"
    );
}

/// L-BOXANCHOR (R-29) holds for a box in the line too; a box that fits its
/// text has no room to share out. LibreOffice probe `sonda649.py`.
#[test]
fn the_text_of_an_inline_box_follows_its_anchor() {
    let first_baseline = |anchor: &str| {
        let shape = inline_shape(1_270_000, 635_000, 0, &txbx("box text"))
            .replace(r#"anchor="t"/>"#, anchor);
        let composed = compose("inlinewps-anchor", &shape_paragraph(&shape), &[]);
        composed.document.pages[0].textboxes[0].lines[0]
            .baseline_tw
            .get()
    };
    let top = first_baseline(r#"anchor="t"/>"#);
    let bottom = first_baseline(r#"anchor="b"/>"#);
    let middle = first_baseline(r#"anchor="ctr"/>"#);
    assert!(bottom > top + 400, "{bottom} under {top}");
    assert_eq!(middle, top + (bottom - top) / 2);
    assert_eq!(
        first_baseline(r#"anchor="b"><a:spAutoFit/></wps:bodyPr>"#),
        top
    );
}

#[test]
fn the_line_box_floor_and_the_pure_font_step_below() {
    // L-IW1 floor: a 4 pt tall shape still makes a line of the style; the boundary below reads the
    // T19 twin - a pure font step (single_tw 0), so the next
    // paragraph's first baseline = shape baseline + the shape line's
    // descent + the next line's ascent.
    let shape = inline_shape(1_270_000, 50_800, 0, &txbx("x"));
    // The host shape paragraph with one text paragraph AFTER it (the
    // builder places `extra_body` after the spec paragraphs, so the
    // follower rides the extra body).
    let extra = format!(
        concat!(
            r#"{}"#,
            r#"<w:p><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>bbbb</w:t></w:r></w:p>"#,
        ),
        shape_paragraph(&shape)
    );
    let composed = compose("inlinewps-floor", &extra, &[]);
    let page = &composed.document.pages[0];
    let shape_baseline = TEXT_TOP_TW + 80;
    assert_eq!(
        page.lines[0].baseline_tw.get(),
        shape_baseline,
        "the shape stands at the top of the line"
    );
    let descent = STRUT_TW - 80;
    assert_eq!(
        page.lines[1].baseline_tw.get(),
        shape_baseline + descent + ASCENT_11PT_TW,
        "a pure font step below the shape line (single_tw 0)"
    );
    assert_eq!(
        page.textboxes[0].height_tw.get(),
        80,
        "the drawn box keeps the extent height"
    );
    assert_eq!(
        page.textboxes[0].y_tw.get(),
        TEXT_TOP_TW,
        "the drawn box top is the line top"
    );
}

#[test]
fn the_rotated_shape_swaps_the_line_box_not_the_content_frame() {
    // L-IW1 (the L5-211 carrier): rot 16200000 (270 degrees) swaps the
    // extent for the LINE-BOX - H_eff = cx - while the content frame
    // keeps the pre-rotation width (the content composes
    // non-rotated): a 3575 tw text fits the rotated frame (3712 tw)
    // on one line where the unswapped frame (1712 tw) would break it.
    let text = "aaaaa bbbbb ccccc ddddd eeeee fffff";
    let shape = inline_shape(2_540_000, 1_270_000, 16_200_000, &txbx(text));
    let composed = compose("inlinewps-rot", &shape_paragraph(&shape), &[]);
    let page = &composed.document.pages[0];
    assert_eq!(page.textboxes.len(), 1);
    let textbox = &page.textboxes[0];
    assert_eq!(
        textbox.width_tw.get(),
        2000,
        "the drawn box takes the swapped width (cy)"
    );
    assert_eq!(
        textbox.height_tw.get(),
        4000,
        "the drawn box takes the swapped height (cx = H_eff)"
    );
    assert_eq!(
        page.lines[0].baseline_tw.get(),
        TEXT_TOP_TW + 4000,
        "the line-box uses the swapped dimension"
    );
    assert_eq!(
        textbox.lines.len(),
        1,
        "the content frame keeps the pre-rotation width (4000 - 288 tw)"
    );
}

#[test]
fn the_shape_line_moves_whole_to_the_next_page() {
    // L-IW4: 30 filler lines leave 8798 tw of room; a 10000 tw tall
    // shape does not fit - the WHOLE line migrates to page 2 with the
    // shape top at the text top, the fillers stay on page 1.
    let shape = inline_shape(1_270_000, 6_350_000, 0, &txbx("tall"));
    let fillers: Vec<&str> = (0..30).map(|_| "aaaa").collect();
    let composed = compose("inlinewps-wholemove", &shape_paragraph(&shape), &fillers);
    assert_eq!(
        composed.document.pages.len(),
        2,
        "the tall shape opens a second page"
    );
    let first = &composed.document.pages[0];
    let second = &composed.document.pages[1];
    assert_eq!(
        first.lines.len(),
        30,
        "the fillers never move (no dragging)"
    );
    assert_eq!(first.textboxes.len(), 0, "the shape leaves page 1 entirely");
    assert_eq!(second.textboxes.len(), 1);
    assert_eq!(
        second.textboxes[0].y_tw.get(),
        TEXT_TOP_TW,
        "the shape top is the text top of the new page"
    );
    assert_eq!(second.lines[0].baseline_tw.get(), TEXT_TOP_TW + 10000);
}

#[test]
fn the_text_after_the_shape_grafts_onto_the_shape_line() {
    // L-IW3 (the L-IMGLINE p4 twin): the text after the shape in the
    // same paragraph rides the shape line - the shared baseline
    // (the shape bottom) and the pen anchored at the shape's
    // right edge (the span as a very wide word).
    let shape = inline_shape(1_270_000, 635_000, 0, &txbx("box"));
    let host = format!(
        concat!(
            r#"<w:p><w:r>{shape}</w:r>"#,
            r#"<w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>aftertext</w:t></w:r></w:p>"#,
        ),
        shape = shape
    );
    let composed = compose("inlinewps-graft", &host, &[]);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the shape and its text share one line");
    let line = &page.lines[0];
    assert_eq!(
        line.baseline_tw.get(),
        TEXT_TOP_TW + 1000,
        "the grafted text shares the shape's baseline"
    );
    assert!(
        line.runs.iter().any(|run| !run.glyphs.is_empty()),
        "the grafted text is on the line"
    );
    let first_text_run = line
        .runs
        .iter()
        .find(|run| !run.glyphs.is_empty())
        .expect("the text run");
    assert_eq!(
        first_text_run.x_tw.get(),
        TEXT_LEFT_TW + 2000 + 2,
        "the pen anchors at the shape's right edge"
    );
    assert_eq!(page.textboxes.len(), 1, "one box - never the fallback twin");
}

/// L-SHAPELINE (R-43): the effect extents widen the object, the wrap
/// distances do not.
#[test]
fn the_effect_extents_are_part_of_the_line() {
    let shape = inline_shape(1_270_000, 635_000, 0, &txbx("box")).replace(
        r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
        r#"<wp:effectExtent l="12700" t="25400" r="0" b="38100"/>"#,
    );
    let composed = compose("inlinewps-effect", &shape_paragraph(&shape), &[]);
    let page = &composed.document.pages[0];
    assert_eq!(page.textboxes[0].x_tw.get(), TEXT_LEFT_TW + 20);
    assert_eq!(page.textboxes[0].y_tw.get(), TEXT_TOP_TW + 40);
    assert_eq!(page.lines[0].baseline_tw.get(), TEXT_TOP_TW + 1100);
}

/// L-SHAPELINE (R-43): the shape follows the alignment of its paragraph and
/// stays right of the text before it.
#[test]
fn the_shape_follows_its_line() {
    let shape = inline_shape(1_270_000, 635_000, 0, &txbx("box"));
    let centred = format!(r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r>{shape}</w:r></w:p>"#);
    let composed = compose("inlinewps-centre", &centred, &[]);
    let page = &composed.document.pages[0];
    let slack_tw = page.width_tw.get() - 2 * TEXT_LEFT_TW - 2000;
    let x_tw = page.textboxes[0].x_tw.get();
    assert!((x_tw - TEXT_LEFT_TW - slack_tw / 2).abs() <= 1, "{x_tw}");

    let after = format!(r#"<w:p><w:r><w:t>before</w:t></w:r><w:r>{shape}</w:r></w:p>"#);
    let composed = compose("inlinewps-after", &after, &[]);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the text and the shape share the line");
    assert!(page.textboxes[0].x_tw.get() > TEXT_LEFT_TW + 200);
    assert_eq!(page.textboxes[0].y_tw.get(), TEXT_TOP_TW);
}

/// L-SHAPELINE (R-43): a group of shapes in the line takes its room there,
/// whatever of it is drawn.
#[test]
fn an_inline_group_takes_its_room_in_the_line() {
    let group = inline_shape(1_270_000, 635_000, 0, "")
        .replace("wordprocessingShape", "wordprocessingGroup")
        .replace("<wps:wsp>", "<wps:wgp><wps:wsp>")
        .replace("</wps:wsp>", "</wps:wsp></wps:wgp>")
        .replace("FALLBACK TEXT", "");
    let host = format!(
        r#"{}<w:p><w:r><w:t>below</w:t></w:r></w:p>"#,
        shape_paragraph(&group)
    );
    let composed = compose("inlinewps-group", &host, &[]);
    let page = &composed.document.pages[0];
    let below = page.lines.last().expect("the text below");
    assert_eq!(
        below.baseline_tw.get(),
        TEXT_TOP_TW + 1000 + ASCENT_11PT_TW,
        "the text starts under the group"
    );
}

/// A VML box without `position` in its style, 100 x 50 pt.
fn vml_box(style: &str) -> String {
    format!(
        concat!(
            r#"<w:pict><v:rect style="{}width:100pt;height:50pt"><v:textbox>"#,
            r#"<w:txbxContent><w:p><w:r><w:t>aa</w:t></w:r></w:p></w:txbxContent>"#,
            r#"</v:textbox></v:rect></w:pict>"#
        ),
        style
    )
}

#[test]
fn a_vml_box_without_a_position_stands_in_the_line() {
    // L-VMLINLINE (R-43, `sonda594.py`).
    let below = |tag: &str, style: &str| {
        let body = format!(
            "{}<w:p><w:r><w:t>bb</w:t></w:r></w:p>",
            shape_paragraph(&vml_box(style))
        );
        let composed = compose(tag, &body, &[]);
        let page = &composed.document.pages[0];
        assert_eq!(page.textboxes.len(), 1);
        let shape = &page.textboxes[0];
        let last = page.lines.iter().map(|line| line.baseline_tw.get()).max();
        (shape.x_tw.get(), shape.y_tw.get(), last.expect("a line"))
    };
    let (x_tw, y_tw, last) = below("vml-inline", "");
    assert_eq!((x_tw, y_tw), (TEXT_LEFT_TW + 180, TEXT_TOP_TW));
    assert_eq!(last, TEXT_TOP_TW + 1000 + ASCENT_11PT_TW);
    let (_, _, last) = below("vml-floating", "position:absolute;");
    assert_eq!(last, TEXT_TOP_TW + STRUT_TW + ASCENT_11PT_TW);
}

#[test]
fn a_box_over_the_text_does_not_stretch_its_row() {
    // L-TBLROW-112 is for a wrapped picture (`sonda596.py`; L5-132, L5-145).
    let below = |tag: &str, shape: &str| {
        let body = format!(
            concat!(
                r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr>"#,
                r#"<w:trPr><w:trHeight w:val="600"/></w:trPr><w:tc><w:p>{}<w:r><w:t>aa</w:t>"#,
                r#"</w:r></w:p></w:tc></w:tr></w:tbl><w:p><w:r><w:t>bb</w:t></w:r></w:p>"#
            ),
            shape
        );
        let composed = compose(tag, &body, &[]);
        let lines = composed.document.pages[0].lines.iter();
        lines.map(|line| line.baseline_tw.get()).max()
    };
    let place = "position:absolute;margin-top:150pt;mso-position-vertical-relative:margin;";
    let shape = format!("<w:r>{}</w:r>", vml_box(place));
    assert_eq!(below("row-box", &shape), below("row-plain", ""));
}

#[test]
fn an_empty_shape_stands_in_the_line_of_a_cell() {
    // L-SHAPELINE in a cell (R-43, `sonda701.py`): an image to its line,
    // in the body and in a part.
    let shape = inline_shape(1_270_000, 635_000, 0, "");
    let text = |text: &str| format!("<w:r><w:t>{text}</w:t></w:r>");
    let cell = format!("<w:p>{}<w:r>{shape}</w:r>{}</w:p>", text("a"), text("b"));
    let table = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="6000"/></w:tblGrid><w:tr><w:tc>"#,
            r#"<w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl><w:p/>"#
        ),
        cell
    );
    let footer = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:ftr xmlns:w="{}""#,
            r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
            r#" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape""#,
            r#" xmlns:v="urn:schemas-microsoft-com:vml">{}</w:ftr>"#
        ),
        support::W_NS,
        table
    );
    for in_footer in [false, true] {
        let dir = TempDir::new(&format!("inlinewps-cell-{in_footer}"));
        write_probe_font(&dir);
        let spec = DocxSpec::a4(&["x"]).with_styles(&styles());
        let spec = match in_footer {
            true => spec.with_footer(&footer),
            false => spec.with_extra_body(&table),
        };
        let docx = dir.write("fixture.docx", &docx_bytes(&spec));
        let engine = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds");
        let composed = engine.compose(&docx).expect("the fixture composes");
        assert!(matches!(
            composed.decision,
            engine::FallbackDecision::Convert
        ));
        let page = &composed.document.pages[0];
        assert_eq!(page.textboxes.len(), 1, "{in_footer}");
        let shape = &page.textboxes[0];
        assert_eq!((shape.width_tw.get(), shape.height_tw.get()), (2000, 1000));
        assert!(shape.stroke.is_some() && shape.fill.is_some());
        let bottom_tw = shape.y_tw.get() + 1000;
        let on_line = page
            .lines
            .iter()
            .filter(|line| line.baseline_tw.get() == bottom_tw);
        let pens = on_line.flat_map(|line| line.runs.iter().map(|run| run.x_tw.get()));
        let pens = pens.collect::<Vec<_>>();
        assert!(pens.iter().any(|x| *x < shape.x_tw.get()), "{pens:?}");
        assert!(
            pens.iter().any(|x| *x >= shape.x_tw.get() + 2000),
            "{pens:?}"
        );
    }
}
