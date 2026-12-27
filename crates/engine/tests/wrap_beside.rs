// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the beside-wrap law end to end (campaign DOCX-NEW2,
//! cause N2-1 stage B; laws L-W1..L-W4/L-W6 in
//! `TMP\docx-new2\verbale-n2-1.md`, black-box evidence on the
//! sample-files.com image-document and the synthetic probes
//! S1-S11, no LibreOffice source read):
//!
//! - a `wp:wrapSquare` anchor (margin align right, paragraph
//!   offset 0) DISCHARGES the `Feature::AnchoredImage` reason: the
//!   image renders (collected for the absolute positioning) and the
//!   lines of the anchor paragraph and the following ones break
//!   against the narrowed thread - `img_left - distL` - while
//!   their box vertically intersects the region, the full filo
//!   after (L-W4);
//! - a `wp:wrapTight` with the full-rect polygon behaves the same
//!   (the measured sample);
//! - a `wp:wrapTight` WITHOUT the polygon renders the image but
//!   never narrows the text (the probe S3: LibreOffice lets the
//!   text run through);
//! - a `wp:wrapTopAndBottom` keeps its honest reason (the barrier
//!   push is stage C).
//!
//! Fixture arithmetic (the probe face, 11 pt, after=0, line=276):
//! A4 11906, margins 720 -> filo 10466. The figure: extent
//! 1270000 x 1270000 EMU = 2000 x 2000 tw (100 x 100 pt), aligned
//! right -> x0 = 720 + 10466 - 2000 = 9186; distL = 180 tw (9 pt)
//! -> the narrow thread: left 720, width 9186 - 180 - 720 = 8286.
//! The region [0, 2000] tw from the anchor paragraph top; the
//! pitch 253 tw (A 176 + D 44 + extra 33) -> the lines with box
//! top < 2000 are narrow (8 of them), the rest full.
//!
//! RED stage: runtime - the anchor branch still pushes the honest
//! `Feature::AnchoredImage` for every non-None wrap, so the
//! Convert decision and the narrowed boxes fail for the intended
//! reason.

mod support;

use docx_model::Feature;
use engine::{Composed, Engine, EngineOptions, FallbackDecision};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

use mantoconvert_units::Twips;

/// The fixture styles: the probe face at 11 pt, zero spacing (the
/// first_line_indent.rs arithmetic).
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

/// One anchor paragraph: the wrapped drawing run at the paragraph
/// start, then a probe run carrying `text` (aligned right, the
/// sample's p2 shape).
fn wrap_paragraph(wrap_element: &str, dists: &str, text: &str) -> String {
    wrap_paragraph_at(wrap_element, "<wp:align>right</wp:align>", dists, text)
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

/// The left-floated twin (the sample's p3 shape): align left,
/// distR = 9 pt on the anchor.
fn left_wrap_paragraph(wrap_element: &str, text: &str) -> String {
    wrap_paragraph_at(
        wrap_element,
        "<wp:align>left</wp:align>",
        r#"distT="0" distB="0" distL="0" distR="114300""#,
        text,
    )
}

/// The wrap paragraph with a caller-chosen H align.
fn wrap_paragraph_at(wrap_element: &str, pos_h: &str, dists: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor behindDoc="0" {dists} simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="margin">{pos_h}</wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="1270000"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="2" name="Img 2"/>"#,
            r#"{wrap_element}"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="2" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{embed}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>"#,
            r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        dists = dists,
        pos_h = pos_h,
        wrap_element = wrap_element,
        embed = "rIdMedia1",
        text = text,
    )
}

/// The full-rect wrapPolygon of the measured sample.
const POLY: &str = concat!(
    r#"<wp:wrapTight wrapText="bothSides"><wp:wrapPolygon edited="0">"#,
    r#"<wp:start x="0" y="0"/><wp:lineTo x="0" y="21600"/>"#,
    r#"<wp:lineTo x="21600" y="21600"/><wp:lineTo x="21600" y="0"/>"#,
    r#"<wp:lineTo x="0" y="0"/></wp:wrapPolygon></wp:wrapTight>"#,
);

/// The 9 pt left distance of the sample's square (114300 EMU).
const DISTS_9PT: &str = r#"distT="0" distB="0" distL="114300" distR="0""#;

fn compose(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            media: vec![("word/media/image1.png".to_string(), flat_png(6, 3, 2, 0x7B))],
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The (x, glyph count) of the first run of every body line of
/// page 0 - the render-level observable of the narrowed thread: a
/// beside line on the RIGHT carries fewer words at the same left
/// edge, a beside line on the LEFT moves the pen to the boundary.
fn first_runs(composed: &Composed) -> Vec<(i32, usize)> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| {
            let run = &line.runs[0];
            (run.x_tw.get(), run.glyphs.len())
        })
        .collect()
}

fn has_anchored_image_reason(composed: &Composed) -> bool {
    match &composed.decision {
        FallbackDecision::Convert => false,
        FallbackDecision::Fallback(reasons) => reasons
            .iter()
            .any(|reason| matches!(reason.feature, Feature::AnchoredImage)),
    }
}

#[test]
fn a_square_wrapped_anchor_renders_and_narrows_the_beside_lines() {
    let dir = TempDir::new("wrap-square");
    let body = wrap_paragraph(
        r#"<wp:wrapSquare wrapText="bothSides"/>"#,
        DISTS_9PT,
        &words(150),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a square-wrapped anchor is no fallback reason"
    );
    assert!(!has_anchored_image_reason(&composed));

    // The image renders, absolutely positioned: aligned right at
    // the text edge, 2000 tw wide (L-W3).
    let images = &composed.document.pages[0].anchored_images;
    assert_eq!(images.len(), 1, "the wrapped image is collected");
    assert_eq!(
        images[0].x_tw,
        Twips::new(9186),
        "right edge at the filo: 720 + 10466 - 2000"
    );
    assert_eq!(images[0].width_tw, Twips::new(2000));

    // The beside lines break against the narrowed thread (L-W4):
    // width 8286 = 9186 - 180 - 720 fits 11 words (76 glyphs:
    // 11*6 letters + 10 spaces); the full filo fits 14 (97
    // glyphs). The pen stays at the left margin - the image is on
    // the right.
    let runs = first_runs(&composed);
    assert!(
        runs.len() > 12,
        "the long text wraps into several lines: {:?}",
        runs.len()
    );
    assert_eq!(
        runs[0],
        (722, 76),
        "the anchor paragraph's first line is narrowed to 11 words"
    );
    assert_eq!(
        runs[7],
        (722, 76),
        "the eighth line is still inside the region (top 1771 < 2000)"
    );
    assert_eq!(
        runs[8],
        (722, 97),
        "the ninth line (top 2024 >= 2000) returns to the 14-word filo"
    );
    assert!(runs.iter().all(|&(x, _)| x == 722));
}

#[test]
fn a_tight_wrapped_anchor_with_polygon_behaves_like_square() {
    let dir = TempDir::new("wrap-tight");
    let body = wrap_paragraph(POLY, DISTS_9PT, &words(150)) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(composed.decision, FallbackDecision::Convert);
    let runs = first_runs(&composed);
    assert_eq!(runs[0], (722, 76), "the polygon tight narrows like square");
    assert_eq!(
        runs[8],
        (722, 97),
        "and returns to the 14-word filo after the region"
    );
    assert_eq!(composed.document.pages[0].anchored_images.len(), 1);
}

#[test]
fn a_left_wrapped_anchor_moves_the_pen_to_the_boundary() {
    // The sample's p3 shape: tight LEFT, distR = 9 pt. The narrow
    // thread starts at img right + dist = 2720 + 180 = 2900 (the
    // pen observably moves), the width is the same 8286.
    let dir = TempDir::new("wrap-left");
    let body = left_wrap_paragraph(POLY, &words(150)) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(composed.decision, FallbackDecision::Convert);
    let runs = first_runs(&composed);
    assert_eq!(
        runs[0],
        (2902, 76),
        "the beside lines start at the image right edge + distR"
    );
    assert_eq!(
        runs[8],
        (722, 97),
        "after the region the pen returns to the left margin (+2 emission bias)"
    );
    let images = &composed.document.pages[0].anchored_images;
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].x_tw, Twips::new(720), "aligned left at the filo");
}

#[test]
fn a_tight_anchor_without_polygon_renders_but_never_narrows() {
    // The probe S3 law: no polygon, no wrap - the text runs through
    // at the full filo, the image still renders.
    let dir = TempDir::new("wrap-tight-bare");
    let body = wrap_paragraph(
        r#"<wp:wrapTight wrapText="bothSides"/>"#,
        DISTS_9PT,
        &words(150),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert!(!has_anchored_image_reason(&composed));
    assert_eq!(
        composed.document.pages[0].anchored_images.len(),
        1,
        "the bare tight image still renders"
    );
    let runs = first_runs(&composed);
    assert!(
        runs.iter().all(|&(_, g)| g == 97 || g <= 97),
        "every line carries the full-filo word count: {:?}",
        &runs[..runs.len().min(3)]
    );
    assert_eq!(
        runs[0],
        (722, 97),
        "no line is narrowed without the polygon"
    );
}

#[test]
fn a_top_and_bottom_anchor_pushes_its_lines_below_the_region() {
    // L-W5 (probes S10/S4): the anchor paragraph's own first line
    // lands BELOW the region bottom - the image stays at the
    // natural anchor. Region: extent 2000 tw, offset 0, distT/B 0
    // -> [720, 2720] from the paragraph top 720; the natural first
    // baseline 896 is inside, pushed to 2720 + 176, plus the 33 tw of
    // its 276 leading (L-BESIDEBEFORE, `sonda199.py`): 2929.
    let dir = TempDir::new("wrap-topbot-push");
    let body = wrap_paragraph(
        r#"<wp:wrapTopAndBottom/>"#,
        r#"distT="0" distB="0" distL="0" distR="0""#,
        &words(150),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a topAndBottom anchor is no fallback reason once the barrier lives"
    );
    let images = &composed.document.pages[0].anchored_images;
    assert_eq!(images.len(), 1, "the barrier image renders");
    assert_eq!(images[0].width_tw, Twips::new(2000));
    assert_eq!(
        images[0].y_tw,
        Twips::new(720),
        "the image stays at the natural paragraph top (L-W5)"
    );
    let baselines: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    assert_eq!(
        baselines[0], 2929,
        "the anchor paragraph's first line is pushed below the region bottom"
    );
    assert_eq!(baselines[1], 3182, "the following lines keep the rhythm");
}

#[test]
fn a_top_and_bottom_barrier_pushes_the_line_above_too() {
    // L-W5 (probe S4): the barrier region inflated by distT reaches
    // the line ABOVE the anchor paragraph - the already-placed
    // heading is pushed below the region bottom, keeping its order
    // before the anchor paragraph's lines. Region: heading line
    // [720, 940], anchor paragraph top 973, distT 180 tw ->
    // region [793, 2973]: the heading re-places at 2973 + 176 =
    // 3149.
    let dir = TempDir::new("wrap-topbot-retro");
    let body = text_paragraph("Heading sopra")
        + &wrap_paragraph(
            r#"<wp:wrapTopAndBottom/>"#,
            r#"distT="114300" distB="0" distL="0" distR="0""#,
            &words(150),
        );
    let composed = compose(&dir, &body);

    assert_eq!(composed.decision, FallbackDecision::Convert);
    let baselines: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    assert_eq!(
        baselines[0], 3149,
        "the heading line intersecting the region top is pushed below it"
    );
    assert!(
        baselines[1] > 3149,
        "the anchor paragraph's lines follow the pushed heading"
    );
    let images = &composed.document.pages[0].anchored_images;
    assert_eq!(images.len(), 1);
    // The natural anchor top of the second paragraph: 973 (the
    // heading's rhythm below it), the image rides at +0 offset.
    assert_eq!(images[0].y_tw, Twips::new(973));
}

/// The paragraph with `w:ind` declared.
fn indented(paragraph: &str, ind: &str) -> String {
    let spacing = r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#;
    paragraph.replacen(spacing, &format!("{spacing}<w:ind {ind}/>"), 1)
}

#[test]
fn every_line_beside_the_figure_applies_its_own_indent_again() {
    // L-BESIDEINDENT (R-29, `sonda194.py`): the thread starts at the right
    // of the figure, 720 + 2000 + 180 = 2900 (+2 emission bias), and each line adds its indent.
    let dir = TempDir::new("wrapbeside-indent");
    let square = r#"<wp:wrapSquare wrapText="bothSides"/>"#;
    let host = left_wrap_paragraph(square, &words(20));
    let first = |body: String| first_runs(&compose(&dir, &body));

    let runs = first(indented(&host, r#"w:left="1000" w:firstLine="400""#));
    assert_eq!([runs[0].0, runs[1].0], [4302, 3902]);
    // 8286 tw less the indent: 9 words and 10, where the plain thread has 11.
    assert_eq!([runs[0].1, runs[1].1], [9 * 7 - 1, 10 * 7 - 1]);

    let hanging = first(indented(&host, r#"w:left="1000" w:hanging="400""#));
    assert_eq!([hanging[0].0, hanging[1].0], [3502, 3902]);

    // The paragraphs after the host have indents of their own.
    let next = indented(&text_paragraph(&words(20)), r#"w:left="1000""#);
    let runs = first(left_wrap_paragraph(square, "aaaaaa") + &next);
    assert_eq!([runs[0].0, runs[1].0, runs[2].0], [2902, 3902, 3902]);
}

#[test]
fn an_indent_at_the_left_of_the_figure_narrows_the_thread() {
    // L-BESIDEINDENT: the figure ends the thread, the indent starts it.
    let dir = TempDir::new("wrapbeside-indent-left");
    let dists = r#"distT="0" distB="0" distL="114300" distR="0""#;
    let host = wrap_paragraph(r#"<wp:wrapSquare wrapText="bothSides"/>"#, dists, "aaaaaa");
    let next = indented(&text_paragraph(&words(20)), r#"w:left="1000""#);
    let runs = first_runs(&compose(&dir, &(host + &next)));
    assert_eq!([runs[0].0, runs[1].0, runs[2].0], [722, 1722, 1722]);
    assert_eq!(runs[1].1, 10 * 7 - 1);
}

#[test]
fn a_figure_without_room_at_its_sides_sends_the_text_below() {
    // L-ANCBOX (R-29) on a picture (`sonda195.py`): 6645000 EMU are the
    // 10466 tw of the column, 1270000 the 2000 tw of its height.
    let dir = TempDir::new("wrapbeside-full");
    let square = r#"<wp:wrapSquare wrapText="bothSides"/>"#;
    let wide = |text: &str| {
        left_wrap_paragraph(square, text)
            .replace(r#"cx="1270000""#, r#"cx="6645910""#)
            .replace(r#"distR="114300""#, r#"distR="0""#)
    };
    let composed = compose(&dir, &(wide("aaaaaa") + &text_paragraph("bbbbbb")));
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2, "no word is cut");
    assert!(lines[0].baseline_tw.get() >= 720 + 2000);
    assert_eq!(first_runs(&composed)[0].0, 722);
}

#[test]
fn a_page_break_leaves_the_figure_on_its_page() {
    // L-BESIDEPAGE (R-29, L5-230): the text of the new page has the full
    // thread, whoever carries the break.
    let dir = TempDir::new("wrapbeside-page");
    let square = r#"<wp:wrapSquare wrapText="bothSides"/>"#;
    let host = left_wrap_paragraph(square, "aaaaaa");
    let next = text_paragraph(&words(20));
    let page = r#"<w:r><w:br w:type="page"/></w:r></w:p>"#;
    let first = |body: String| {
        let composed = compose(&dir, &body);
        let page = composed.document.pages.last().unwrap();
        (
            composed.document.pages.len(),
            page.lines[0].runs[0].x_tw.get(),
        )
    };
    let inside = host.replacen("</w:p>", page, 1);
    assert_eq!(first(inside + &next), (2, 722));
    let own = format!("<w:p>{page}");
    assert_eq!(first(host.clone() + &own + &next), (2, 722));
    let before = next.replacen("<w:pPr>", "<w:pPr><w:pageBreakBefore/>", 1);
    assert_eq!(first(host + &before), (2, 722));
}

#[test]
fn the_text_below_a_figure_keeps_its_space_before() {
    // L-BESIDEBEFORE (R-29, `sonda196.py`, `sonda198.py`): the figure
    // hangs 400 tw under the top of its empty host, which stays above.
    let dir = TempDir::new("wrapbeside-before");
    let top = |before: u32| {
        let host = left_wrap_paragraph("<wp:wrapTopAndBottom/>", "")
            .replacen(
                r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
                r#"<w:spacing w:before="0" w:after="120"/>"#,
                1,
            )
            .replacen(
                r#"relativeFrom="paragraph"><wp:posOffset>0<"#,
                r#"relativeFrom="paragraph"><wp:posOffset>254000<"#,
                1,
            );
        let next = text_paragraph("bbbbbb").replacen(
            r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
            &format!(
                r#"<w:spacing w:before="{before}" w:after="0" w:line="240" w:lineRule="auto"/>"#
            ),
            1,
        );
        let composed = compose(&dir, &(text_paragraph("aaaaaa") + &host + &next));
        let lines = &composed.document.pages[0].lines;
        lines.last().unwrap().baseline_tw.get()
    };
    // The leading of the pushed line itself is the 2929 of
    // `a_top_and_bottom_anchor_pushes_its_lines_below_the_region`.
    let plain = top(0);
    assert_eq!(top(120), plain, "the space after covers it");
    assert_eq!(top(360), plain + 240);
}

/// The baselines (from the top of the text) and the pen of the lines of
/// "aaa" and a word too long for the 1100 tw at the right of a figure
/// 2000 tw high.
fn long_word_beside(name: &str, wrap: &str, spacing: &str) -> Vec<(i32, i32)> {
    let dir = TempDir::new(name);
    let host = left_wrap_paragraph(wrap, "aaa bbbbbbbbbbbbbbbbbbbbbbbb cc")
        .replace(r#"cx="1270000""#, r#"cx="5833110""#)
        .replacen(r#"w:line="276" w:lineRule="auto""#, spacing, 1);
    compose(&dir, &host).document.pages[0]
        .lines
        .iter()
        .map(|line| (line.baseline_tw.get() - 720, line.runs[0].x_tw.get()))
        .collect()
}

#[test]
fn a_word_too_long_beside_a_square_figure_goes_to_its_bottom() {
    // L-WORDBELOW (R-29, `sonda342.py`): the word is never cut; its line
    // lands on the bottom of the region with the full thread.
    let square = r#"<wp:wrapSquare wrapText="bothSides"/>"#;
    let auto = long_word_beside(
        "wrapbeside-word-sq",
        square,
        r#"w:line="276" w:lineRule="auto""#,
    );
    assert_eq!(auto.len(), 2, "{auto:?}");
    assert!(auto[0].1 > 9366 && auto[0].0 < 400, "{auto:?}");
    assert_eq!(auto[1], (2000 + 176, 722));
    // The ink lands there under `atLeast` too, without its 180 tw above.
    let at_least = long_word_beside(
        "wrapbeside-word-al",
        square,
        r#"w:line="400" w:lineRule="atLeast""#,
    );
    assert_eq!(at_least[1], (2000 + 176, 722));
}

#[test]
fn a_word_too_long_beside_a_tight_figure_steps_below_it() {
    // L-WORDBELOW: below a tight region the line lands by steps of its own
    // 220 tw from its natural place, 253 tw under the first line.
    let lines = long_word_beside(
        "wrapbeside-word-tight",
        POLY,
        r#"w:line="276" w:lineRule="auto""#,
    );
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[1], (253 + 8 * 220 + 176, 722));
}

#[test]
fn the_text_goes_beside_the_figure_after_an_inline_picture() {
    // L-WRAPIMAGELINE (R-29, L2-038, `sonda340.py`): the picture in line
    // above the region does not close it for the text that follows.
    let dir = TempDir::new("wrapbeside-inline");
    let inline = concat!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">"#,
        r#"<wp:extent cx="317500" cy="317500"/><wp:docPr id="9" name="Img 9"/>"#,
        r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
        r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="9" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
        r#"<pic:blipFill><a:blip r:embed="rIdMedia1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
        r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="317500" cy="317500"/></a:xfrm>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>"#,
        r#"</a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#,
    );
    let host = left_wrap_paragraph(r#"<wp:wrapSquare wrapText="bothSides"/>"#, "")
        .replacen(
            r#"relativeFrom="paragraph"><wp:posOffset>0<"#,
            r#"relativeFrom="paragraph"><wp:posOffset>762000<"#,
            1,
        )
        .replacen("</w:p>", inline, 1);
    let composed = compose(&dir, &(host + &text_paragraph(&words(160))));
    let lines = &composed.document.pages[0].lines;
    let beside: Vec<bool> = lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.runs[0].x_tw.get() > 2720)
        .collect();
    assert!(!beside[0], "the first line stays above the figure");
    assert!(beside.iter().filter(|&&side| side).count() >= 6);
    assert!(!beside[beside.len() - 1], "the last lines stay below it");
}

/// The glyphs in the first line of the last paragraph: 76 beside the
/// picture, 97 in the full thread.
fn last_paragraph_glyphs(name: &str, before: &str, page: usize) -> usize {
    let dir = TempDir::new(name);
    let composed = compose(&dir, &(before.to_string() + &text_paragraph(&words(60))));
    assert_eq!(composed.document.pages.len(), page + 1);
    let lines = &composed.document.pages[page].lines;
    // Sixty words take more than one line: the first of them that is full.
    let first = lines.iter().find(|line| line.runs[0].glyphs.len() > 7);
    first.expect("the long paragraph").runs[0].glyphs.len()
}

/// A one-word anchor paragraph with its picture on the right.
fn one_word_anchor() -> String {
    wrap_paragraph(r#"<wp:wrapSquare wrapText="bothSides"/>"#, DISTS_9PT, "a")
}

#[test]
fn the_space_below_a_paragraph_counts_beside_a_picture() {
    // L-BANDGAP (R-29): the 2000 tw belong to the paragraph that ends, and
    // send the next one below the picture.
    let spaced = one_word_anchor().replace(r#"w:after="0""#, r#"w:after="2000""#);
    assert_eq!(last_paragraph_glyphs("band-after", &spaced, 0), 97);
    assert_eq!(
        last_paragraph_glyphs("band-plain", &one_word_anchor(), 0),
        76
    );
}

#[test]
fn contextual_spacing_counts_beside_a_picture() {
    // L-BANDGAP (R-29, `sonda365.py`): between paragraphs of one style the
    // space is left out, and the last one still meets the picture.
    let gap = |text: String| {
        text.replace(
            r#"w:after="0" w:line="276" w:lineRule="auto"/>"#,
            r#"w:after="600" w:line="276" w:lineRule="auto"/><w:contextualSpacing/>"#,
        )
    };
    let before = gap(one_word_anchor() + &text_paragraph("a").repeat(4));
    assert_eq!(last_paragraph_glyphs("band-contextual", &before, 0), 76);
}

#[test]
fn the_text_of_the_next_page_ignores_the_picture() {
    // L-BANDPAGE (R-29): the picture hangs from the last line of page 1.
    let before = |lines| text_paragraph("a").repeat(lines) + &one_word_anchor();
    assert_eq!(last_paragraph_glyphs("band-page", &before(59), 1), 97);
    // So do the lines of a paragraph that goes on there.
    assert_eq!(last_paragraph_glyphs("band-split", &before(56), 1), 97);
}

#[test]
fn a_line_fills_both_sides_of_an_object() {
    // L-BOTHSIDES (R-29, `sonda417.py`): the left side, then the right one,
    // on one baseline; the next line is one step below.
    let dir = TempDir::new("wrap-both-sides");
    let at = |twips: i32| format!("<wp:posOffset>{}</wp:posOffset>", twips * 635);
    let square = r#"<wp:wrapSquare wrapText="bothSides"/>"#;
    let dists = r#"distT="0" distB="0" distL="114300" distR="114300""#;
    let body = wrap_paragraph_at(square, &at(3000), dists, &words(200));
    let composed = compose(&dir, &body);
    let lines = &composed.document.pages[0].lines;
    let spot = |index: usize| {
        (
            lines[index].runs[0].x_tw.get(),
            lines[index].baseline_tw.get(),
        )
    };
    let left_tw = spot(0).0;
    assert_eq!(spot(1), (left_tw + 3000 + 2000 + 180, spot(0).1));
    assert_eq!(spot(2).0, left_tw);
    assert_eq!(spot(3), (spot(1).0, spot(2).1));
    let count = |index: usize| lines[index].runs[0].glyphs.len();
    // No line crosses the object, none loses a word.
    assert!(count(0) >= 7 && count(1) >= 7);
    let last = lines.last().expect("the text has lines");
    assert_eq!(last.runs[0].x_tw.get(), left_tw, "full below the object");
    let glyphs: usize = lines.iter().map(|line| line.runs[0].glyphs.len()).sum();
    assert!(glyphs >= 200 * 6);

    // The step of the page is the one of a line beside nothing.
    let plain = compose(&dir, &text_paragraph(&words(200)));
    let plain = &plain.document.pages[0].lines;
    let step = |a: &[pdf_out::RenderLine], i: usize, j: usize| {
        a[j].baseline_tw.get() - a[i].baseline_tw.get()
    };
    assert_eq!(step(lines, 0, 2), step(plain, 0, 1));

    // A word too long for the left side opens the right one.
    let body = wrap_paragraph_at(square, &at(500), dists, &words(12));
    let composed = compose(&dir, &body);
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs[0].x_tw.get(), left_tw + 500 + 2000 + 180);
}
