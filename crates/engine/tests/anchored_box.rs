// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-ANCBOX (R-29): an anchored DrawingML text box with a square wrap
//! draws its own fill and outline, counts its offset from the column and
//! not from the host's indent, and without room at its sides sends the
//! host paragraph below. LibreOffice probes
//! `TMP\confronto\sonde\sonda51.py`, `sonda52.py`; carrier L5-182.
//!
//! The text area is 9906 tw wide and every line 400 tw high.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("anchored-box");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles).with_sectpr(concat!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000"/></w:sectPr>"#
    ));
    spec.settings_xml = Some(format!(
        concat!(
            r#"<w:settings xmlns:w="{}"><w:compat><w:compatSetting w:name="compatibilityMode" "#,
            r#"w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#
        ),
        support::W_NS
    ));
    spec.extra_body = body.to_string();
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
}

fn par(ppr: &str, run: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/>"#,
            r#"{}</w:pPr><w:r>{}</w:r></w:p>"#
        ),
        ppr, run
    )
}

/// A run with an empty text box, 1440 tw tall, `x` and `width` in twips.
fn text_box(x: i32, width: i32) -> String {
    format!(
        concat!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
            r#"<mc:Choice xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" Requires="wps">"#,
            r#"<w:drawing><wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" "#,
            r#"distT="45720" distB="45720" distL="114300" distR="114300" behindDoc="0">"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>{}</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>55880</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="{}" cy="914400"/><wp:wrapSquare wrapText="bothSides"/><wp:docPr id="1" name="T"/>"#,
            r#"<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
            r#"<a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp>"#,
            r#"<wps:cNvSpPr txBox="1"/><wps:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#,
            r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>"#,
            r#"<a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></wps:spPr>"#,
            r#"<wps:txbx><w:txbxContent><w:p/></w:txbxContent></wps:txbx><wps:bodyPr/></wps:wsp>"#,
            r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice></mc:AlternateContent>"#
        ),
        x * 635,
        width * 635
    )
}

/// The top of the last text line, from the first one, in twips.
fn last_top(composed: &Composed) -> i32 {
    let mut tops = composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get());
    let first = tops.next().expect("the first line");
    tops.next_back().expect("the last line") - first
}

const WORD: &str = "<w:t>word</w:t>";

#[test]
fn the_box_draws_its_fill_and_its_outline() {
    let composed = compose(&(par("", WORD) + &par("", &text_box(932, 8715))));
    let shape = &composed.document.pages[0].textboxes[0];
    assert!(shape.fill.is_some());
    assert!(shape.stroke.is_some());
    assert_eq!(shape.stroke_width_tw.get(), 15);
}

#[test]
fn a_box_without_room_at_its_sides_sends_the_paragraph_below() {
    let host = |indent: &str| {
        let body = par("", WORD) + &par(indent, &text_box(932, 8715)) + &par("", WORD);
        last_top(&compose(&body))
    };
    // 752 tw at the left of the box: the lines run beside it.
    assert_eq!(host(""), 800);
    // The indent leaves none: the host starts below, at 88 + 1440 + 72.
    assert_eq!(host(r#"<w:ind w:left="1418"/>"#), 2400);
}

#[test]
fn the_right_side_applies_the_indent_again() {
    // 906 tw at the right of the box and none at its left.
    let host = |indent: &str| {
        let body = par("", WORD) + &par(indent, &text_box(0, 8820)) + &par("", WORD);
        last_top(&compose(&body))
    };
    assert_eq!(host(r#"<w:ind w:left="600"/>"#), 800);
    assert_eq!(host(r#"<w:ind w:left="900"/>"#), 2400);
    // The first line decides.
    assert_eq!(host(r#"<w:ind w:left="900" w:hanging="284"/>"#), 800);
}

#[test]
fn the_offset_counts_from_the_column() {
    // The room at the left is 2000 - 180 - 1000 = 820 tw: one word.
    let indent = r#"<w:ind w:left="1000"/>"#;
    let host = par(indent, &(text_box(2000, 7906) + "<w:t>word word</w:t>"));
    assert_eq!(last_top(&compose(&(par("", WORD) + &host))), 800);
}

#[test]
fn a_theme_colour_reads_its_luminance_transform() {
    // LibreOffice: white at 95% is 242, at 85% is 217, black at 65% + 35%
    // is 89 (L5-202, L5-229, the probe `sonda59.py`).
    let white = r#"<a:srgbClr val="FFFFFF"/>"#;
    let black = r#"<a:srgbClr val="000000"/>"#;
    let ink = |fill: &str, line: &str| {
        let shape = text_box(932, 8715)
            .replace(white, fill)
            .replace(black, line);
        let composed = compose(&(par("", WORD) + &par("", &shape)));
        let shape = &composed.document.pages[0].textboxes[0];
        let level = |color: Option<pdf_out::Color>| {
            color.map(|c| [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8))
        };
        (level(shape.fill), level(shape.stroke))
    };
    assert_eq!(
        ink(
            r#"<a:schemeClr val="bg1"><a:lumMod val="95000"/></a:schemeClr>"#,
            r#"<a:schemeClr val="bg1"><a:lumMod val="85000"/></a:schemeClr>"#,
        ),
        (Some([242; 3]), Some([217; 3]))
    );
    assert_eq!(
        ink(
            r#"<a:schemeClr val="lt1"/>"#,
            r#"<a:schemeClr val="tx1"><a:lumMod val="65000"/><a:lumOff val="35000"/></a:schemeClr>"#,
        ),
        (Some([255; 3]), Some([89; 3]))
    );
}

#[test]
fn a_system_colour_reads_its_last_value() {
    let white = r#"<a:srgbClr val="FFFFFF"/>"#;
    let system = r#"<a:sysClr val="window" lastClr="FFFFFF"/>"#;
    let body = text_box(0, 2_000_000).replace(white, system);
    assert!(body.contains(system));
    let composed = compose(&par("", &body));
    let shape = &composed.document.pages[0].textboxes[0];
    let fill = shape.fill.expect("the fill");
    assert_eq!((fill.r, fill.g, fill.b), (1.0, 1.0, 1.0));
}

#[test]
fn an_empty_host_stays_with_the_box_at_the_page_bottom() {
    // The page is 14838 tw tall and the box ends 1600 below its host: it
    // fits after 33 lines, without room for the host's mark below it.
    let boxes = |lines: usize| {
        let body = par("", WORD).repeat(lines) + &par("", &text_box(0, 9906)) + &par("", WORD);
        let pages = compose(&body).document.pages;
        (pages[0].textboxes.len(), pages[1].textboxes.len())
    };
    assert_eq!(boxes(33), (1, 0));
    assert_eq!(boxes(34), (0, 1));
}

#[test]
fn a_text_goes_below_a_box_without_room_for_a_word() {
    // 62 tw at the right of the box: an empty host stays beside it, a word
    // does not (probe `sonda135.py`).
    let body = |host: &str| par("", WORD) + &par("", &(text_box(0, 9664) + host)) + &par("", WORD);
    assert_eq!(last_top(&compose(&body(WORD))), 400 + 88 + 1440 + 72 + 400);
}

#[test]
fn the_effect_extent_widens_the_wrap_distance() {
    // L-BOXEFFECT (`sonda166c.py`): 19050 EMU at the bottom are 30 tw.
    let host = |effect: &str| {
        let shape = text_box(0, 9906).replace("<wp:wrapSquare", &format!("{effect}<wp:wrapSquare"));
        last_top(&compose(&(par("", WORD) + &par("", &(shape + WORD)))))
    };
    let below = host("");
    assert_eq!(below, 400 + 88 + 1440 + 72);
    assert_eq!(
        host(r#"<wp:effectExtent l="0" t="0" r="28575" b="19050"/>"#),
        below + 30
    );
}

#[test]
fn an_empty_paragraph_near_the_box_goes_below_with_its_space() {
    // L-BOXPREV (`sonda166f.py`): the box starts 88 - 72 = 16 tw below the
    // empty paragraph; its space after reaches the box even when
    // contextualSpacing takes it out of the text.
    let host = |after: u32, content: &str| {
        let space = |after: u32| {
            format!(
                concat!(
                    r#"<w:p><w:pPr><w:spacing w:before="0" w:after="{}" w:line="400" w:lineRule="exact"/>"#,
                    r#"<w:contextualSpacing/></w:pPr>{}</w:p>"#
                ),
                after, "{}"
            )
        };
        let before = space(after).replacen("{}", content, 1);
        let anchor = format!("<w:r>{}{WORD}</w:r>", text_box(0, 9906));
        let body = par("", WORD) + &before + &space(0).replacen("{}", &anchor, 1);
        last_top(&compose(&body))
    };
    let below = 400 + 400 + 88 + 1440 + 72;
    assert_eq!(host(0, ""), below);
    assert_eq!(host(160, ""), below + 400);
    assert_eq!(host(160, "<w:r><w:t>word</w:t></w:r>"), below);
}

#[test]
fn a_box_placed_on_the_page_sends_the_text_below_too() {
    // `sonda179.py`: the box covers the whole column at the same height
    // as with the paragraph axis (88 tw under the second line's top).
    let place = |axis: &str, tw: i32| {
        let shape = text_box(0, 9906).replace(
            r#"relativeFrom="paragraph"><wp:posOffset>55880<"#,
            &format!(r#"relativeFrom="{axis}"><wp:posOffset>{}<"#, tw * 635),
        );
        let composed = compose(&(par("", WORD) + &par("", &shape) + &par("", WORD)));
        last_top(&composed)
    };
    assert_eq!(place("paragraph", 88), 2400);
    assert_eq!(place("page", 1488), 2400);
    assert_eq!(place("margin", 488), 2400);
}

#[test]
fn an_empty_host_stays_beside_the_box_with_little_room() {
    // 62 tw at the right of the box (`sonda193.py`): the empty paragraphs
    // run beside it, the text under them too when they pass the box.
    let empty = par("", "").repeat(4);
    let body = par("", WORD) + &par("", &text_box(0, 9664)) + &empty + &par("", WORD);
    assert_eq!(last_top(&compose(&body)), 400 * 6);
}

#[test]
fn boxes_stack_by_their_relative_height() {
    // L-ZORDER (R-17): the real L5-204 declares its boxes out of order and
    // LibreOffice paints them by `relativeHeight`; equal heights keep the
    // order of the document.
    let at = |height: u32, x: i32| {
        let place = format!(r#"relativeHeight="{height}" behindDoc="0""#);
        par("", &text_box(x, 500).replace(r#"behindDoc="0""#, &place))
    };
    let body = at(251_658_259, 3000) + &at(251_658_242, 1000) + &at(251_658_259, 2000);
    let composed = compose(&body);
    let lefts: Vec<i32> = composed.document.pages[0]
        .textboxes
        .iter()
        .map(|shape| shape.x_tw.get())
        .collect();
    let first = lefts[0];
    let steps: Vec<i32> = lefts.iter().map(|left| left - first).collect();
    assert_eq!(steps, [0, 2000, 1000]);
}

#[test]
fn a_quarter_turn_moves_the_text_with_the_corner() {
    // L-BOXTURN (`sonda277.py`): the outline turns around its centre; the
    // text stays upright, on the width it had, from the corner of the
    // turned outline.
    let boxes = |rotation: i64| {
        let turned = format!(r#"<wps:spPr><a:xfrm rot="{rotation}"/>"#);
        let shape = text_box(1000, 3000)
            .replace("<wps:spPr>", &turned)
            .replace("<w:p/>", "<w:p><w:r><w:t>word</w:t></w:r></w:p>");
        let composed = compose(&par("", &shape));
        let page = &composed.document.pages[0];
        let place = |shape: &pdf_out::RenderTextbox| {
            let at = (shape.x_tw.get(), shape.y_tw.get());
            (at, shape.width_tw.get(), shape.height_tw.get())
        };
        page.textboxes
            .iter()
            .map(|shape| (place(shape), shape.fill.is_some(), shape.lines.len()))
            .collect::<Vec<_>>()
    };
    let ((x, y), width, height) = boxes(0)[0].0;
    assert_eq!((width, height), (3000, 1440));
    let corner = (x + 780, y - 780);
    for quarter in [5_400_000, 16_200_000] {
        let expected = [
            ((corner, 1440, 3000), true, 0),
            ((corner, 3000, 1440), false, 1),
        ];
        assert_eq!(boxes(quarter), expected);
    }
}

/// The box of `text_box` turned by `rotation`, with one line per word.
fn turned_box(rotation: i64, words: usize) -> String {
    let line = par("", WORD).repeat(words);
    text_box(1000, 3000)
        .replace(
            "<wps:spPr>",
            &format!(r#"<wps:spPr><a:xfrm rot="{rotation}"/>"#),
        )
        .replace("<w:p/>", &line)
}

#[test]
fn a_turned_box_drops_the_lines_below_its_own_height() {
    // `sonda277.py`, case `r90molte`: the clip of L-BOXCLIP reads the
    // height before the turn.
    let lines = |rotation: i64| {
        let composed = compose(&par("", &turned_box(rotation, 6)));
        let boxes = &composed.document.pages[0].textboxes;
        boxes.last().expect("the text").lines.len()
    };
    assert_eq!(lines(0), 4);
    assert_eq!(lines(5_400_000), 4);
}

#[test]
fn the_vml_twin_turns_with_its_choice() {
    // The real L5-204: the fallback serves the box, the Choice owns the
    // turn. The VML `rotation` alone turns nothing (`sonda278.py`).
    let twin = concat!(
        r#"</mc:Choice><mc:Fallback><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml" "#,
        r#"style="position:absolute;margin-left:50pt;margin-top:4.4pt;width:150pt;height:72pt;"#,
        r#"rotation:-90;z-index:5"><v:textbox><w:txbxContent><w:p><w:r><w:t>word</w:t></w:r></w:p>"#,
        r#"</w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback>"#
    );
    let widths = |rotation: i64| {
        let shape = turned_box(rotation, 1)
            .replace(r#"<wp:wrapSquare wrapText="bothSides"/>"#, "<wp:wrapNone/>")
            .replace("</mc:Choice>", twin);
        let composed = compose(&par("", &shape));
        let boxes = &composed.document.pages[0].textboxes;
        boxes
            .iter()
            .map(|shape| shape.width_tw.get())
            .collect::<Vec<_>>()
    };
    assert_eq!(widths(0), [3000]);
    assert_eq!(widths(16_200_000), [1440, 3000]);
}
