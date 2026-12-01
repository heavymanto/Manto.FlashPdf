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

//! L1 tests of the table composition inside header/footer parts
//! (DOCX-NEW campaign, causa 3b HF-TBL - stage B, law L-HFTBL): the
//! part table composes with the body's own table machine
//! (`compose_table` on the declared grid, the cell boxes at the grid
//! cumsum plus the resolved margins) and joins the part stack as ONE
//! ATOMIC GROUP - the group's reference is the table top, its
//! synthetic metrics carry ascent 0 (a line before the table steps to
//! the table top by its descent alone, the "fondo inchiostro + after"
//! body law) and descent = the table height (a paragraph after the
//! table anchors at the content bottom plus its ascent and before,
//! the "bottom + A + before" body law; a footer bottom-anchors the
//! content bottom on the footer anchor). Inside the group the rows
//! place with the paginator's own arithmetic at an unlimited bottom -
//! the declared `w:trHeight` box (atLeast `bt + max(stack, H) +
//! margins`, exact `H`), the `w:vAlign` shift on the completed row's
//! content box, the L-CELL-AFTER trailing after. Each cell line
//! becomes its own `HfLine` on the cell's own box, so the ordinary
//! part placement (`w:jc` included) and the emission law apply
//! verbatim.
//!
//! The probe-face numbers, frozen by the T20a fixtures: A = 176 and
//! D = 44 at 11 pt; header anchor 360, footer anchor 16838 - 360 =
//! 16478. A4 with the 720 tw margins: text left 720, filo 10466. The
//! fixture grid is [4000, 4000] with the declared cell margins
//! 0/108/0/108 and no indent (the border edge sits at the margin, the
//! T28x-d law): the first cell's content box starts at 720 + 108 =
//! 828 and the second's at 720 + 4000 + 108 = 4828, so a left-run
//! renders at the box plus the +2 tw emission calibration - 830 and
//! 4830. A one-line cell anchors its baseline at the content top plus
//! A: 360 + 176 = 536 (the very baseline a plain part line takes).
//!
//! RED stage: runtime - today a part table keeps the honest
//! `Other(table in header/footer)` reason and composes no line, so
//! every placement expectation below finds no line at all.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use pdf_out::RenderPage;

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing.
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

/// One text run of the probe face.
fn text_run(text: &str) -> String {
    format!(
        r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>"#,
        RPR, text
    )
}

/// One cell paragraph of the probe face.
fn cell_p(text: &str) -> String {
    format!(r#"<w:p>{}</w:p>"#, text_run(text))
}

/// One cell paragraph of the probe face at 12 pt (the taller
/// sibling of the vAlign laws).
fn cell_p_12(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// One cell: the given `w:tcPr` extras and the content blocks.
fn cell(tcpr: &str, content: &str) -> String {
    format!(r#"<w:tc><w:tcPr>{tcpr}</w:tcPr>{content}</w:tc>"#)
}

/// The fixture table: grid [4000, 4000], declared cell margins
/// 0/108/0/108, no indent (the border edge at the margin).
fn table(rows: &[String]) -> String {
    let mut xml = String::from(concat!(
        r#"<w:tbl><w:tblPr>"#,
        r#"<w:tblLayout w:type="fixed"/>"#,
        r#"<w:tblCellMar>"#,
        r#"<w:top w:w="0" w:type="dxa"/>"#,
        r#"<w:left w:w="108" w:type="dxa"/>"#,
        r#"<w:bottom w:w="0" w:type="dxa"/>"#,
        r#"<w:right w:w="108" w:type="dxa"/>"#,
        r#"</w:tblCellMar></w:tblPr>"#,
        r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
    ));
    xml.push_str(&rows.concat());
    xml.push_str("</w:tbl>");
    xml
}

/// One plain row of two text cells.
fn row(left: &str, right: &str) -> String {
    format!(
        r#"<w:tr>{}{}</w:tr>"#,
        cell(r#"<w:tcW w:w="4000" w:type="dxa"/>"#, &cell_p(left)),
        cell(r#"<w:tcW w:w="4000" w:type="dxa"/>"#, &cell_p(right)),
    )
}

/// A `w:hdr`/`w:ftr` part wrapping the given inner XML.
fn part(root: &str, inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:{root} xmlns:w="{}">{inner}</w:{root}>"#,
        support::W_NS
    )
}

fn base(paragraphs: &[&str]) -> DocxSpec {
    DocxSpec::a4(paragraphs).with_styles(&styles())
}

fn compose(dir: &TempDir, spec: &DocxSpec) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The first-run x origins of EVERY line at the given baseline, in
/// placement order (the cell order inside a table group).
fn xs_at(page: &RenderPage, baseline: i32) -> Vec<i32> {
    page.lines
        .iter()
        .filter(|line| line.baseline_tw.get() == baseline)
        .map(|line| {
            line.runs
                .first()
                .unwrap_or_else(|| panic!("a line at {baseline} carries no run"))
                .x_tw
                .get()
        })
        .collect()
}

/// The decision reasons as "Debug-of-feature@location" strings.
fn reasons(composed: &engine::Composed) -> Vec<String> {
    match &composed.decision {
        FallbackDecision::Convert => Vec::new(),
        FallbackDecision::Fallback(list) => list
            .iter()
            .map(|reason| format!("{:?}@{}", reason.feature, reason.location))
            .collect(),
    }
}

#[test]
fn two_cell_row_places_text_at_the_grid_boxes() {
    // The campaign shape (L3-27's header, minus the shading): one
    // row, two cells, one paragraph each. The table top sits at the
    // header anchor (360, no borders, no top margin) and the
    // single-line cells anchor at the content top plus A = 536 - the
    // same baseline a plain part line takes. The cell boxes sit at
    // the grid cumsum plus the left margin: 828 and 4828 absolute,
    // the runs at the +2 tw emission calibration.
    let dir = TempDir::new("hf-tbl-2cell");
    let header = part("hdr", &table(&[row("aaaa", "bbbbbb")]));
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the composed part table discharges the honest reason"
    );
    assert_eq!(
        xs_at(&composed.document.pages[0], 536),
        vec![830, 4830],
        "one line per cell, at the cell content boxes"
    );
}

#[test]
fn declared_height_and_bottom_valign_push_the_stack_down() {
    // The T28c/T28f laws inside the part group: a declared
    // `w:trHeight` 600 atLeast inflates the row box to
    // bt + max(stack, H) + margins = 600 (the stack is A + D = 220),
    // and a bottom-aligned cell shifts by box - stack = 380, so the
    // line anchors at 360 + 380 + 176 = 916 instead of 536.
    let dir = TempDir::new("hf-tbl-valign");
    let row_xml = format!(
        concat!(
            r#"<w:tr><w:trPr><w:trHeight w:val="600" w:hRule="atLeast"/></w:trPr>"#,
            r#"{}{}"#,
            r#"</w:tr>"#,
        ),
        cell(
            r#"<w:tcW w:w="4000" w:type="dxa"/><w:vAlign w:val="bottom"/>"#,
            &cell_p("aaaa")
        ),
        cell(
            r#"<w:tcW w:w="4000" w:type="dxa"/><w:vAlign w:val="bottom"/>"#,
            &cell_p("bbbb")
        ),
    );
    let header = part("hdr", &table(&[row_xml]));
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(
        xs_at(&composed.document.pages[0], 916),
        vec![830, 4830],
        "the bottom-aligned cells ride the declared box"
    );
    assert!(
        xs_at(&composed.document.pages[0], 536).is_empty(),
        "the natural anchor moved down"
    );
}

#[test]
fn second_row_anchors_below_the_first_content() {
    // The row rhythm: the second row's content top sits at the first
    // row's content bottom (536 + D = 580) plus its own top band and
    // margin (both zero), so its cells anchor at 580 + 176 = 756.
    let dir = TempDir::new("hf-tbl-2row");
    let header = part("hdr", &table(&[row("aaaa", "bbbb"), row("cccc", "dddd")]));
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(xs_at(&composed.document.pages[0], 536), vec![830, 4830]);
    assert_eq!(xs_at(&composed.document.pages[0], 756), vec![830, 4830]);
}

#[test]
fn paragraph_after_the_table_anchors_at_the_content_bottom() {
    // The tbl -> paragraph boundary (the body's own "bottom + A +
    // before" law): the table's content bottom is 536 + D = 580, so
    // the following part paragraph anchors at 580 + 176 = 756 on the
    // ordinary part filo (x = 720 + 2).
    let dir = TempDir::new("hf-tbl-tail");
    let header = part(
        "hdr",
        &format!(
            "{}<w:p>{}</w:p>",
            table(&[row("aaaa", "bbbb")]),
            text_run("cccc")
        ),
    );
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(xs_at(&composed.document.pages[0], 536), vec![830, 4830]);
    assert_eq!(xs_at(&composed.document.pages[0], 756), vec![722]);
}

#[test]
fn footer_table_bottom_anchors_its_content() {
    // The footer anchoring on a group: the table's content bottom
    // sits on the footer anchor (16838 - 360 = 16478), so the table
    // top is 16478 - 220 = 16258 and the cell lines anchor at
    // 16258 + 176 = 16434.
    let dir = TempDir::new("hf-tbl-footer");
    let footer = part("ftr", &table(&[row("aaaa", "bbbb")]));
    let spec = base(&["Corpo"]).with_footer(&footer);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(
        xs_at(&composed.document.pages[0], 16434),
        vec![830, 4830],
        "the footer group bottom-anchors its content bottom"
    );
}

#[test]
fn valign_box_reads_the_line_stacks_not_the_after() {
    // The taratura probe (TMP\docx-new\taratura-c3b, law L-HFTBL-2):
    // the trailing `after` of a cell paragraph extends the ROW
    // BOTTOM, it never enters the vAlign arithmetic - the golden
    // master keeps every baseline fixed when the after moves the box
    // bottom by its full height (v1), and the shorter cell
    // bottom-aligns to the tallest cell's LINE bottom (v3). Here the
    // 11 pt cell (stack 220) carries after 200, the 12 pt sibling
    // (stack 240) defines the box: the short cell shifts by
    // 240 - 220 = 20 tw only, NOT by the after.
    let dir = TempDir::new("hf-tbl-valign-after");
    let short = format!(
        r#"<w:p><w:pPr><w:spacing w:after="200"/></w:pPr>{}</w:p>"#,
        text_run("aaaa")
    );
    let tall = cell_p_12("bbbb");
    let row_xml = format!(
        concat!(r#"<w:tr>"#, r#"{}{}"#, r#"</w:tr>"#,),
        cell(
            r#"<w:tcW w:w="4000" w:type="dxa"/><w:vAlign w:val="bottom"/>"#,
            &short
        ),
        cell(
            r#"<w:tcW w:w="4000" w:type="dxa"/><w:vAlign w:val="bottom"/>"#,
            &tall
        ),
    );
    let header = part("hdr", &table(&[row_xml]));
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    // The 11 pt cell: content top 360 + shift 20 + A(176) = 556.
    assert_eq!(
        xs_at(&composed.document.pages[0], 556),
        vec![830],
        "the short cell bottom-aligns to the line stacks, not to the after"
    );
    // The 12 pt cell anchors natural: 360 + A(192) = 552.
    assert_eq!(xs_at(&composed.document.pages[0], 552), vec![4830]);
}

#[test]
fn header_clamp_carries_the_last_paragraph_after() {
    // The taratura probe (law L-HFTBL-3, the T20a L5 errata): the
    // part extent includes the LAST paragraph's trailing `after` -
    // the golden master's body top moves by the full after when it
    // changes (v1: the extent moved by 2x after, the row's and the
    // trailing paragraph's). The corpus parts are immune by
    // construction: their Header style zeroes the spacing
    // (after=0, line=240), so the certified bytes do not move. Here
    // a lone part paragraph with after 400 pushes the clamp to
    // 536 + D(44) + 400 = 980, past the 720 margin, so the body
    // first line anchors at 980 + A(176) = 1156 instead of the
    // margin's 896 + 176 = 1072.
    let dir = TempDir::new("hf-clamp-after");
    let header = part(
        "hdr",
        &format!(
            r#"<w:p><w:pPr><w:spacing w:after="400"/></w:pPr>{}</w:p>"#,
            text_run("cccc")
        ),
    );
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(
        xs_at(&composed.document.pages[0], 1156),
        vec![722],
        "the clamp carries the last paragraph's after"
    );
    assert!(
        xs_at(&composed.document.pages[0], 1072).is_empty(),
        "the body no longer anchors at the bare margin top"
    );
}

#[test]
fn nested_table_in_a_part_cell_stays_honest() {
    // A nested table inside a part-table cell is outside the stage B
    // perimeter (zero instances in the campaign census): the outer
    // table still composes its own paragraphs, the nested one keeps
    // an honest typed reason at the part name.
    let dir = TempDir::new("hf-tbl-nested");
    let nested = table(&[row("nnnn", "oooo")]);
    let host_cell = cell(
        r#"<w:tcW w:w="4000" w:type="dxa"/>"#,
        &format!("{nested}{}", cell_p("aaaa")),
    );
    let other = cell(r#"<w:tcW w:w="4000" w:type="dxa"/>"#, &cell_p("bbbb"));
    let header = part("hdr", &table(&[format!("<w:tr>{host_cell}{other}</w:tr>")]));
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    let found = reasons(&composed);
    assert!(
        found
            .iter()
            .any(|reason| reason.contains("nested table in header/footer")
                && reason.contains("word/header1.xml")),
        "the nested part-table cell keeps its honest reason, found: {found:?}"
    );
    // The host table's own paragraphs still place - the host cell's
    // paragraph anchors at the content top bare (the L-BEFORE law
    // reads `cb == 0`, and the nested table opened the cell).
    assert_eq!(xs_at(&composed.document.pages[0], 536), vec![830, 4830]);
}
