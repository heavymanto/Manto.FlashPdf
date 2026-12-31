// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! N2-5 stage B (law L-WPS3, `TMP\docx-new2\verbale-n2-5.md`): the
//! wrap of a WPS shape anchor enters the N2-1 machine - the image
//! laws L-W1..L-W6 re-apply to the shapes. Thebeside square bands
//! narrow the thread of the anchor paragraph and the following
//! ones (L-W4); the topAndBottom barrier pushes every line whose
//! R-02 box intersects the region below its bottom, the
//! already-placed trailing ones included (L-W5), while the shape
//! itself stays at its natural anchor; a wrap outside the served
//! vocabulary (or a barrier on an axis the law does not measure)
//! keeps the honest `TextBox` reason. RED stage: runtime - the
//! parse now carries the wrap as data but the walk still ignores
//! it, so the narrowed boxes, the pushed baselines and the
//! fallback decision fail for the intended reason.

mod support;

use docx_model::Feature;
use engine::{Composed, Engine, EngineOptions, FallbackDecision};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

use mantoconvert_units::Twips;

/// The fixture styles: the probe face at 11 pt, zero spacing (the
/// first_line_indent.rs arithmetic, the wrap_beside.rs twin).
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

/// One anchor paragraph carrying a WPS shape (the wrap_beside.rs
/// image twin, DrawingML): the `mc:Choice` wps textbox run at the
/// paragraph start with the caller's wrap element and distances,
/// then a probe run carrying `text`. Geometry: extent 1270000 EMU
/// = 2000 tw square, H margin align right, V paragraph offset 0.
fn wps_shape_paragraph(wrap_element: &str, dists: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><mc:AlternateContent>"#,
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor behindDoc="0" {dists} simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="margin"><wp:align>right</wp:align></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="1270000"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="2" name="Shape 2"/>"#,
            r#"{wrap_element}"#,
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/>"#,
            r#"<wps:txbx><w:txbxContent>"#,
            r#"<w:p><w:r><w:t>Nella shape</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></wps:txbx></wps:wsp>"#,
            r#"</wp:anchor></w:drawing></mc:Choice>"#,
            r#"</mc:AlternateContent></w:r>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        dists = dists,
        wrap_element = wrap_element,
        text = text,
    )
}

/// The anchor paragraph with a page-relative vertical axis (the
/// honest-reason twin of the barrier law).
fn wps_shape_paragraph_page_v(wrap_element: &str, dists: &str, text: &str) -> String {
    wps_shape_paragraph(wrap_element, dists, text).replace(
        r#"<wp:positionV relativeFrom="paragraph">"#,
        r#"<wp:positionV relativeFrom="page">"#,
    )
}

/// The 9 pt left distance of the sample's square (114300 EMU).
const DISTS_9PT: &str = r#"distT="0" distB="0" distL="114300" distR="0""#;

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

/// The (x, glyph count) of the first run of every body line of
/// page 0 - the render-level observable of the narrowed thread.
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

fn has_textbox_reason(composed: &Composed) -> bool {
    match &composed.decision {
        FallbackDecision::Convert => false,
        FallbackDecision::Fallback(reasons) => reasons
            .iter()
            .any(|reason| matches!(reason.feature, Feature::TextBox)),
    }
}

#[test]
fn a_wps_square_shape_narrows_the_beside_lines() {
    // L-WPS3 + L-W4: the shape's square wrap narrows the thread
    // exactly like the image's - the shape renders (collected as a
    // textbox) and the beside lines break against the narrowed
    // width. Width 8286 = 9186 - 180 - 720 fits 11 words (76
    // glyphs); the full filo fits 14 (97 glyphs).
    let dir = TempDir::new("wps-wrap-square");
    let body = wps_shape_paragraph(
        r#"<wp:wrapSquare wrapText="bothSides"/>"#,
        DISTS_9PT,
        &words(150),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a square-wrapped wps shape is no fallback reason"
    );
    assert!(!has_textbox_reason(&composed));

    let textboxes = &composed.document.pages[0].textboxes;
    assert_eq!(textboxes.len(), 1, "the wrapped shape is collected");
    assert_eq!(textboxes[0].width_tw, Twips::new(2000));
    assert_eq!(
        textboxes[0].x_tw,
        Twips::new(9186),
        "right edge at the filo: 720 + 10466 - 2000"
    );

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
fn a_wps_top_and_bottom_shape_pushes_its_lines_below_the_region() {
    // L-WPS3 + L-W5 (the L5-104 law): the shape's topAndBottom
    // wrap is a barrier - the anchor paragraph's own first line
    // lands BELOW the region bottom, the shape stays at the
    // natural anchor. Region: extent 2000 tw, offset 0, distT/B 0
    // -> [720, 2720] from the paragraph top 720; the natural first
    // baseline 896 is inside, pushed to 2720 + 176, plus the 33 tw of its 276 leading
    // (L-BESIDEBEFORE, `sonda208.py`): 2929.
    let dir = TempDir::new("wps-wrap-topbot");
    let body = wps_shape_paragraph(
        r#"<wp:wrapTopAndBottom/>"#,
        r#"distT="0" distB="0" distL="0" distR="0""#,
        &words(150),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a topAndBottom wps shape is no fallback reason once the barrier lives"
    );
    let textboxes = &composed.document.pages[0].textboxes;
    assert_eq!(textboxes.len(), 1, "the barrier shape renders");
    assert_eq!(textboxes[0].height_tw, Twips::new(2000));
    assert_eq!(
        textboxes[0].y_tw,
        Twips::new(720),
        "the shape stays at the natural paragraph top (L-W5)"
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
fn a_wps_top_and_bottom_shape_on_the_page_axis_is_a_page_barrier() {
    // RE-PIN (L-IMGWRAP, G3, errata of the N2-5 reading): the
    // page-relative vertical axis is MEASURED now - the verbale
    // `TMP\g3\diag-wrap\verbale.md` legge 1 and the L5-202/203/208
    // golden carriers (wrapTopAndBottom V=page x4) put a
    // page-absolute barrier under the shape; the L5-210 golden
    // measures the page origin itself (the textbox pen at 210.4 =
    // posV, not text_top + posV). Region: extent 2000, V=page
    // offset 0, distT/B 0 -> the page region [0, 2000]; the
    // anchor paragraph's first line (box [720, 940]) intersects it
    // -> baseline 2000 + 176 + 33 = 2209, the second at 2462; the shape
    // keeps its page-absolute position (y 0).
    let dir = TempDir::new("wps-wrap-topbot-page");
    let body = wps_shape_paragraph_page_v(
        r#"<wp:wrapTopAndBottom/>"#,
        r#"distT="0" distB="0" distL="0" distR="0""#,
        &words(150),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a barrier on the page-relative axis is no fallback reason (L-IMGWRAP)"
    );
    assert!(!has_textbox_reason(&composed));
    let textboxes = &composed.document.pages[0].textboxes;
    assert_eq!(textboxes.len(), 1, "the barrier shape renders");
    assert_eq!(
        textboxes[0].y_tw,
        Twips::new(0),
        "the shape keeps its page-absolute position (the page origin law)"
    );
    let baselines: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    assert_eq!(
        baselines[0], 2209,
        "the anchor paragraph's first line is pushed below the page region bottom"
    );
    assert_eq!(baselines[1], 2462, "the following lines keep the rhythm");
}

#[test]
fn a_wps_top_and_bottom_shape_with_a_vml_fallback_still_pushes_its_lines() {
    // The errata of the causa-3c law (N2-5 stage B): every wrapping
    // shape of the campaign carries a VML fallback - the Choice
    // wins (the VML vocabulary cannot express the wrap), so the
    // barrier engages through the fallback. Same arithmetic as the
    // no-fallback twin: region [720, 2720], first baseline 2929.
    let dir = TempDir::new("wps-wrap-topbot-fallback");
    let body = wps_shape_paragraph(
        r#"<wp:wrapTopAndBottom/>"#,
        r#"distT="0" distB="0" distL="0" distR="0""#,
        &words(150),
    )
    .replace(
        "</mc:AlternateContent>",
        concat!(
            r#"<mc:Fallback><w:pict><v:shape style="position:absolute;"#,
            r#"margin-left:50pt;margin-top:10pt;width:60pt;height:30pt">"#,
            r#"<v:textbox><w:txbxContent>"#,
            r#"<w:p><w:r><w:t>VML perde</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback>"#,
            r#"</mc:AlternateContent>"#,
        ),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the wrapping choice beats the fallback, no reason"
    );
    let textboxes = &composed.document.pages[0].textboxes;
    assert_eq!(textboxes.len(), 1, "the barrier shape renders once");
    assert_eq!(
        textboxes[0].height_tw,
        Twips::new(2000),
        "the Choice extent wins (the VML twin said 600)"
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
}

#[test]
fn a_wps_shape_with_an_unserved_wrap_keeps_the_honest_reason() {
    // `wp:wrapThrough` is outside the served vocabulary: the shape
    // renders but the wrap keeps the honest `TextBox` reason.
    let dir = TempDir::new("wps-wrap-through");
    let body = wps_shape_paragraph(
        r#"<wp:wrapThrough wrappingType="bothSides"/>"#,
        r#"distT="0" distB="0" distL="0" distR="0""#,
        &words(150),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert!(
        has_textbox_reason(&composed),
        "an unserved wrap keeps the honest reason"
    );
    assert_eq!(
        composed.document.pages[0].textboxes.len(),
        1,
        "the shape itself still renders"
    );
}

/// L-BOXGROW (R-29, `sonda330.py`): a shape that fits its text is as
/// high as the text, whatever height it declares, and the lines below
/// clear that height. A fixed shape keeps the declared height.
#[test]
fn a_shape_that_fits_its_text_is_as_high_as_it() {
    let shape = |fit: &str, height: &str| {
        wps_shape_paragraph(
            r#"<wp:wrapTopAndBottom/>"#,
            r#"distT="0" distB="0" distL="0" distR="0""#,
            "aaaaaa",
        )
        .replace(
            "<wps:wsp>",
            r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp>"#,
        )
        .replace("</wps:wsp>", "</wps:wsp></a:graphicData></a:graphic>")
        .replace(r#"cy="1270000""#, &format!(r#"cy="{height}""#))
        .replace(
            "</wps:txbx>",
            &format!(
                r#"</wps:txbx><wps:bodyPr lIns="0" tIns="0" rIns="0" bIns="0">{fit}</wps:bodyPr>"#
            ),
        )
    };
    let first = |fit: &str, height: &str, name: &str| {
        let composed = compose(&TempDir::new(name), &shape(fit, height));
        let page = &composed.document.pages[0];
        (
            page.textboxes[0].height_tw.get(),
            page.lines[0].baseline_tw.get(),
        )
    };
    let (fixed_height, fixed_baseline) = first("<a:noAutofit/>", "635", "boxgrow-fixed");
    assert_eq!(fixed_height, 1);
    let (height, baseline) = first("<a:spAutoFit/>", "635", "boxgrow-fit");
    assert!((220..=260).contains(&height), "one line high: {height}");
    assert_eq!(baseline, fixed_baseline + height - 1, "the text clears it");
    assert_eq!(
        first("<a:spAutoFit/>", "1270000", "boxgrow-shrink"),
        (height, baseline),
        "a taller declaration shrinks to the same box"
    );
}

/// L-ANCHORNEXT (R-45, `sonda660.py`): a shape without room at the end of a
/// page takes its paragraph to the next one, and the lines before it stay.
/// They used to be pushed below the page end and lost (L6-113).
#[test]
fn a_shape_without_room_leaves_the_lines_before_it() {
    let shape = |before: usize| {
        let lines: String = (0..before).map(|_| text_paragraph("bb")).collect();
        let host = wps_shape_paragraph(
            "<wp:wrapTopAndBottom/>",
            r#"distT="45720" distB="45720" distL="0" distR="0""#,
            "aaaa",
        );
        lines + &host
    };
    let page = |before: usize| {
        let composed = compose(&TempDir::new("shape-next"), &shape(before));
        let count = |index: usize| {
            composed
                .document
                .pages
                .get(index)
                .map_or((0, 0), |page: &pdf_out::RenderPage| {
                    (page.lines.len(), page.textboxes.len())
                })
        };
        let baselines = composed.document.pages[0].lines.iter();
        let baselines: Vec<i32> = baselines.map(|line| line.baseline_tw.get()).collect();
        let height = baselines.iter().max().unwrap_or(&0) - baselines.iter().min().unwrap_or(&0);
        (count(0), count(1), height)
    };
    for before in 51..=56 {
        let (first, second, height) = page(before);
        assert_eq!((first, second), ((before, 0), (1, 1)), "{before} lines");
        assert_eq!(height, 253 * (before as i32 - 1), "{before} lines");
    }
}

#[test]
fn the_text_below_a_shape_clears_half_its_outline() {
    // L-BOXOUTLINE (R-29), `sonda673.py`: the larger of the distance and
    // half the outline.
    let first = |line_emu: u32, dist_emu: u32| {
        let dists = format!(r#"distT="0" distB="{dist_emu}" distL="0" distR="0""#);
        let body = wps_shape_paragraph("<wp:wrapTopAndBottom/>", &dists, "aa").replace(
            r#"<wps:cNvSpPr txBox="1"/>"#,
            &format!(
                concat!(
                    r#"<wps:cNvSpPr txBox="1"/><wps:spPr><a:prstGeom prst="rect"><a:avLst/>"#,
                    r#"</a:prstGeom><a:ln w="{}"><a:solidFill><a:srgbClr val="000000"/>"#,
                    r#"</a:solidFill></a:ln></wps:spPr>"#
                ),
                line_emu
            ),
        );
        let composed = compose(&TempDir::new("wps-outline"), &body);
        let page = &composed.document.pages[0];
        assert_eq!(page.textboxes.len(), 1);
        page.lines[0].baseline_tw.get()
    };
    // 3 pt and 6 pt of outline, 5 pt of distance.
    assert_eq!(first(76200, 0) - first(38100, 0), 30);
    assert_eq!(first(38100, 63500), first(76200, 63500));
    assert_eq!(first(38100, 63500) - first(38100, 0), 70);
}
