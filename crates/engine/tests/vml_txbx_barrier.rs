// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-TXBX-FOOTPRINT, lotto 18, verbale
//! `TMP\g3\wt-txbxfp\verbale-passo0.md`): the VML half of the
//! topAndBottom barrier. The DrawingML/WPS half (L-WPS3) parses the
//! wrap of `wp:anchor`; the VML `w:pict` never did - the L5-200
//! carrier's yellow textbox overlaps the OFFICE USE table (the
//! falsified driver of the diag-c9 law 3: LibreOffice pushes the
//! flow below the box bottom, 57.9 pt of the measured 60.95). The
//! `w10:wrap type="topAndBottom"` element wins over the style's
//! `mso-wrap-style` keyword (probe W1) and feeds the same N2-1
//! barrier machine through the shape's position; a table whose
//! opening row crosses the region moves WHOLE below the region
//! bottom (probes T2/T3: no row split, no row-by-row push, the
//! natural leading preserved). RED stage: runtime - the parse
//! drops the wrap (the position stays `AnchorWrap::None`) and the
//! table branch never sees a barrier, so the pushed baselines
//! fail for the intended reason.

mod support;

use engine::{Composed, Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

use mantoconvert_units::Twips;

/// The fixture styles: the probe face at 11 pt, zero spacing (the
/// first_line_indent.rs arithmetic, the wps_wrap.rs twin).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    )
}

/// `n` six-letter words separated by single spaces.
fn words(n: usize) -> String {
    vec!["aaaaaa"; n].join(" ")
}

/// A plain text paragraph (the region spans into it, L-W6).
fn text_paragraph(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        text = text,
    )
}

/// One anchor paragraph carrying a VML shape (`w:pict` with
/// `v:shape` + `v:textbox`, the L5-200 vocabulary): the style
/// positions the box (margin-top `top_pt`, height `height_pt`,
/// paragraph-relative), the `w10:wrap` element carries the
/// topAndBottom wrap, then the probe run carrying `text`.
fn vml_shape_paragraph(top_pt: i32, height_pt: i32, wrap: bool, text: &str) -> String {
    let w = if wrap {
        r#"<w10:wrap type="topAndBottom"/>"#
    } else {
        ""
    };
    format!(
        concat!(
            r##"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"##,
            r##"<w:r><w:pict>"##,
            r##"<v:shape style="position:absolute;margin-left:0pt;margin-top:{top}pt;"##,
            r##"width:100pt;height:{height}pt;mso-position-vertical-relative:paragraph;z-index:1" "##,
            r##"type="#_x0000_t202" filled="true" fillcolor="#f8f6bd" stroked="false">"##,
            r##"<v:textbox inset="0,0,0,0"><w:txbxContent>"##,
            r##"<w:p><w:r><w:t>Nella shape</w:t></w:r></w:p>"##,
            r##"</w:txbxContent></v:textbox><v:fill type="solid"/>{wrap}</v:shape>"##,
            r##"</w:pict></w:r>"##,
            r##"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"##,
            r##"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"##,
            r##"<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"##,
        ),
        top = top_pt,
        height = height_pt,
        wrap = w,
        text = text,
    )
}

/// The anchor paragraph with the shape as its ONLY segment (the
/// L5-200 host shape: the pilcrow keeps the paragraph in the flow,
/// the T22f only-segment law).
fn vml_shape_paragraph_only(top_pt: i32, height_pt: i32, wrap: bool) -> String {
    let with_text = vml_shape_paragraph(top_pt, height_pt, wrap, "");
    // Drop the empty probe run: the pict stays the paragraph's only
    // content.
    with_text.replace(
        concat!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r##"<w:t xml:space="preserve"></w:t></w:r>"##,
        ),
        "",
    )
}

/// A plain two-row, one-cell table (no borders, no cell
/// declarations - the ECMA defaults: bt 0, top margin 0).
fn table_2rows() -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid>"#,
            r#"{}{}"#,
            r#"</w:tbl>"#,
        ),
        table_row("TROWONE"),
        table_row("TROWTWO"),
    )
}

fn table_row(text: &str) -> String {
    format!(
        concat!(
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="9000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{text}</w:t></w:r></w:p></w:tc></w:tr>"#,
        ),
        text = text,
    )
}

fn compose(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The baselines of every body line of page 0, in placement order.
fn baselines(composed: &Composed) -> Vec<i32> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn a_vml_top_and_bottom_shape_pushes_its_lines_below_the_region() {
    // The wps_wrap.rs twin on the VML vocabulary. Region:
    // margin-top 0, height 100 pt = 2000 tw, distT/B 0 (the VML
    // default, every censused instance) -> [720, 2720] from the
    // paragraph top 720. The anchor paragraph's first line
    // (natural baseline 896) intersects the region: it lands BELOW
    // the region bottom at 2720 + 176 + 33 = 2929 (the
    // 276 leading, L-BESIDEBEFORE), the following lines
    // keep the rhythm, and the shape itself stays at the natural
    // anchor (the L-W5 natural-top map, the L-ANCH-V placement).
    let dir = TempDir::new("vml-txbx-topbot");
    let body = vml_shape_paragraph(0, 100, true, &words(150)) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    let textboxes = &composed.document.pages[0].textboxes;
    assert_eq!(textboxes.len(), 1, "the wrapped shape renders");
    assert_eq!(textboxes[0].height_tw, Twips::new(2000));
    assert_eq!(
        textboxes[0].y_tw,
        Twips::new(720),
        "the shape stays at the natural paragraph anchor (L-W5/L-ANCH-V)"
    );

    let b = baselines(&composed);
    assert_eq!(
        b[0], 2929,
        "the anchor paragraph's first line is pushed below the region bottom"
    );
    assert_eq!(b[1], 3182, "the following lines keep the rhythm");
}

#[test]
fn a_vml_top_and_bottom_barrier_pushes_a_following_table_whole() {
    // Region: margin-top 20 pt = 400 tw, height 60 pt = 1200 tw ->
    // [1120, 2320] from the paragraph top 720. The host pilcrow
    // [720, 940] sits ABOVE the region top (not pushed - the P1
    // precision); the table's opening row crosses the region top
    // -> the WHOLE table moves below the region bottom (the T2/T3
    // probes): the first cell line anchors one ascent below the
    // bottom at 2320 + 176 = 2496, and the row rhythm stays the
    // natural one (the twin without the wrap measures it).
    let dir = TempDir::new("vml-txbx-tbl");
    let dir_twin = TempDir::new("vml-txbx-tbl-twin");
    let pushed = compose(
        &dir,
        &(vml_shape_paragraph_only(20, 60, true) + &table_2rows()),
    );
    let natural = compose(
        &dir_twin,
        &(vml_shape_paragraph_only(20, 60, false) + &table_2rows()),
    );

    let b_pushed = baselines(&pushed);
    let b_natural = baselines(&natural);

    // The fixture shape: one page, the pilcrow plus the two cell
    // lines, no split.
    assert_eq!(
        pushed.document.pages.len(),
        1,
        "the pushed table stays whole on one page"
    );
    assert_eq!(b_pushed.len(), 3, "the pilcrow and the two cell lines");
    assert_eq!(b_natural.len(), 3);

    // The pilcrow stays at the natural baseline - its box ends
    // above the region top.
    assert_eq!(b_pushed[0], b_natural[0]);
    assert_eq!(b_natural[0], 896);

    // Fixture validity: the natural opening row crosses the region
    // top (the row box bottom = the first cell baseline + descent).
    assert!(
        b_natural[1] + 44 > 1120,
        "the natural first row crosses the region top: {}",
        b_natural[1]
    );

    // The clamp: the whole table below the region bottom, the
    // first cell line one ascent below it.
    assert_eq!(
        b_pushed[1],
        2320 + 176,
        "the first cell line anchors one ascent below the region bottom"
    );
    let shift = b_pushed[1] - b_natural[1];
    assert!(shift > 0, "the table moved below the region");
    assert_eq!(
        b_pushed[2] - b_natural[2],
        shift,
        "the whole table moves with its natural row rhythm"
    );
}
