// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the L-IMGWRAP law (G3 campaign, `TMP\g3\diag-wrap\
//! verbale.md` legge 1; black-box evidence: the L2-019 golden and
//! the Q1/Q2/Q3 probes, the L5-210 golden textbox pen, no
//! LibreOffice source read): the beside-wrap machine (N2-1 stage
//! B) extends to the MARGIN and PAGE vertical axes - the axes the
//! G3 carriers actually carry (census `TMP\g3\imgwrap\
//! census-axes.txt`: V=margin x5 - L2-019/020, L4-112, L4-142,
//! L4-169, all in-window; V=page x7 square + x4 topAndBottom).
//!
//! - a `wp:wrapSquare` anchor with V=margin narrows the beside
//!   lines exactly like the paragraph-relative twin: the margin
//!   origin is the text area top, which the page-top assumption
//!   maps to the anchor paragraph's first line top (L2-019: the
//!   golden title pen x0 234.6 = img right 225.4 + distR 9.1);
//! - a `wp:wrapSquare` anchor with V=page AND H=page maps BOTH
//!   origins to the page edges (the L5-210 golden: the textbox
//!   text pen at 349.95 = posH 349.85 + inset, y 210.4 - not
//!   text_left + 349.85 / text_top + 210.4), so the band sits
//!   mid-flow and the image renders at the absolute page
//!   coordinates;
//! - a `wp:wrapTopAndBottom` anchor with V=page is a barrier on
//!   the page-absolute region (the L5-202/203/208 carriers): the
//!   lines intersecting [img_top, img_bottom] place below, no
//!   line is narrowed, the image keeps its page position;
//! - a `wp:wrapNone` anchor with V=page/H=page never narrows
//!   (the T22d pin) and renders at the absolute page coordinates.
//!
//! Fixture arithmetic (the probe face, 11 pt, after=0, line=276):
//! A4 11906, margins 720 -> filo 10466, text top 720. The pitch
//! 253 tw (A 176 + D 44 + extra 33), box height 220; the full filo
//! fits 14 words (97 glyphs), the pen at 722 (the +2 emission
//! bias). The figure: extent 1270000 x 1270000 EMU = 2000 x 2000
//! tw, distL/R = 114300 EMU = 180 tw.
//!
//! RED stage: runtime - `wrap_region_of` rejects every vertical
//! axis except paragraph (the honest `Feature::AnchoredImage`
//! reason fires, no line narrows), the topAndBottom page anchor
//! keeps its reason, and the layout places the V=page image at
//! text_top + offset instead of the page edge.

mod support;

use docx_model::Feature;
use engine::{Composed, Engine, EngineOptions, FallbackDecision};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

use mantoconvert_units::Twips;

/// The fixture styles: the probe face at 11 pt, zero spacing (the
/// wrap_beside.rs arithmetic).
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

/// One anchor paragraph with caller-chosen position axes: the
/// wrapped drawing run at the paragraph start, then a probe run
/// carrying `text`.
fn anchor_paragraph(
    pos_h: &str,
    pos_v: &str,
    wrap_element: &str,
    dists: &str,
    text: &str,
) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor behindDoc="0" {dists} simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH {pos_h}</wp:positionH>"#,
            r#"<wp:positionV {pos_v}</wp:positionV>"#,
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
        pos_v = pos_v,
        wrap_element = wrap_element,
        embed = "rIdMedia1",
        text = text,
    )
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

/// The 9 pt side distances of the DWP logo (114300 EMU each side).
const DISTS_SIDES_9PT: &str = r#"distT="0" distB="0" distL="114300" distR="114300""#;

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

fn baselines(composed: &Composed) -> Vec<i32> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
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
fn a_margin_anchored_square_wrap_narrows_the_beside_lines() {
    // The L2-019 shape (the DWP logo): H=margin -254000 EMU
    // (-400 tw -> img [320, 2320]), V=margin -127000 EMU (-200 tw
    // -> the region [-200, 1800] flow, the margin origin maps to
    // the anchor paragraph's top under the page-top assumption).
    // The left room is negative -> the text runs on the right of
    // the image: narrow [2500, 11186] = width 8686 -> 12 words
    // (83 glyphs - the fixture correction: the probe-face word
    // unit is ~724 tw, the pre-RED estimate of 753 came from the
    // 8286-width twin), pen 2502. Lines 1-8 narrow (tops < 1800),
    // line 9 (top 2024) back to the 14-word filo. The image
    // renders at the page-absolute margin position (320, 720 -
    // 200 = 520).
    let dir = TempDir::new("imgwrap-margin");
    let body = anchor_paragraph(
        r#"relativeFrom="margin"><wp:posOffset>-254000</wp:posOffset>"#,
        r#"relativeFrom="margin"><wp:posOffset>-127000</wp:posOffset>"#,
        r#"<wp:wrapSquare wrapText="bothSides"/>"#,
        DISTS_SIDES_9PT,
        &words(150),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a margin-anchored square wrap is no fallback reason"
    );
    assert!(!has_anchored_image_reason(&composed));

    let images = &composed.document.pages[0].anchored_images;
    assert_eq!(images.len(), 1, "the wrapped image is collected");
    assert_eq!(images[0].x_tw, Twips::new(320), "margin H: 720 - 400");
    assert_eq!(
        images[0].y_tw,
        Twips::new(520),
        "margin V: the text area top 720 + (-200)"
    );
    assert_eq!(images[0].width_tw, Twips::new(2000));

    let runs = first_runs(&composed);
    assert!(runs.len() > 12, "the long text wraps: {:?}", runs.len());
    assert_eq!(
        runs[0],
        (2502, 83),
        "the anchor paragraph's first line starts at img right + distR: 2320 + 180 (+2 bias)"
    );
    assert_eq!(
        runs[7],
        (2502, 83),
        "the eighth line is still inside the region (top 1771 < 1800)"
    );
    assert_eq!(
        runs[8],
        (722, 97),
        "the ninth line (top 2024 >= 1800) returns to the 14-word filo"
    );
}

#[test]
fn a_page_anchored_square_wrap_maps_the_page_origin() {
    // The L5-210 shape: H=page 2857500 EMU (4500 tw from the page
    // left edge -> img [4500, 6500]), V=page 1270000 EMU (2000 tw
    // from the page top -> flow top 2000 - 720 = 1280, region
    // [1280, 3280]). Lines 1-5 full (bottoms <= 1232 < 1280), 6-13
    // beside, 14 (top 3289) full again. L-BOTHSIDES (R-29,
    // `sonda417.py`): a line beside fills the left room [720, 4320] with
    // 5 words, then the right one [6680, 11186] with 6 (41 glyphs). The image renders at the ABSOLUTE page coordinates
    // (4500, 2000) - not text_left/text_top + offset.
    let dir = TempDir::new("imgwrap-page");
    let body = anchor_paragraph(
        r#"relativeFrom="page"><wp:posOffset>2857500</wp:posOffset>"#,
        r#"relativeFrom="page"><wp:posOffset>1270000</wp:posOffset>"#,
        r#"<wp:wrapSquare wrapText="bothSides"/>"#,
        DISTS_SIDES_9PT,
        &words(180),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a page-anchored square wrap is no fallback reason"
    );
    assert!(!has_anchored_image_reason(&composed));

    let images = &composed.document.pages[0].anchored_images;
    assert_eq!(images.len(), 1, "the wrapped image is collected");
    assert_eq!(
        images[0].x_tw,
        Twips::new(4500),
        "page H: the offset counts from the page left edge (L5-210 golden)"
    );
    assert_eq!(
        images[0].y_tw,
        Twips::new(2000),
        "page V: the offset counts from the page top edge (L5-210 golden), not text_top 720 + 2000"
    );

    let runs = first_runs(&composed);
    assert!(runs.len() > 21, "the long text wraps: {:?}", runs.len());
    assert_eq!(
        runs[0],
        (722, 97),
        "the first five lines sit above the region (bottom 1232 < 1280)"
    );
    assert_eq!(runs[4], (722, 97), "the fifth line is still full");
    assert_eq!(
        (runs[5], runs[6]),
        ((722, 34), (6682, 41)),
        "the sixth line (top 1265, bottom 1485 > 1280) fills both sides"
    );
    assert_eq!(
        (runs[19], runs[20]),
        ((722, 34), (6682, 41)),
        "the thirteenth line (top 3036 < 3280) is still narrow"
    );
    assert_eq!(
        runs[21],
        (722, 97),
        "the fourteenth line (top 3289 >= 3280) returns to the filo"
    );
}

#[test]
fn a_page_anchored_top_and_bottom_is_a_page_barrier() {
    // The L5-202/203/208 shape: V=page 1270000 EMU (2000 tw),
    // extent 2000, distT/B 0 -> the page-absolute region
    // [2000, 4000]. No line narrows (the barrier is full-width):
    // lines 1-5 keep the natural rhythm (page baselines 896..1908,
    // boxes ending at 1952 < 2000), the sixth line (box [1985,
    // 2205] straddling the region top) is pushed below the region
    // bottom: baseline 4000 + 176 = 4176, the seventh follows at
    // 4429. The image keeps its page position.
    let dir = TempDir::new("imgwrap-topbot-page");
    let body = anchor_paragraph(
        r#"relativeFrom="column"><wp:posOffset>0</wp:posOffset>"#,
        r#"relativeFrom="page"><wp:posOffset>1270000</wp:posOffset>"#,
        r#"<wp:wrapTopAndBottom/>"#,
        r#"distT="0" distB="0" distL="114300" distR="114300""#,
        &words(150),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a page-anchored topAndBottom anchor is no fallback reason once the barrier lives"
    );
    assert!(!has_anchored_image_reason(&composed));

    let images = &composed.document.pages[0].anchored_images;
    assert_eq!(images.len(), 1, "the barrier image renders");
    assert_eq!(
        images[0].y_tw,
        Twips::new(2000),
        "the barrier image keeps its page-absolute position"
    );

    let runs = first_runs(&composed);
    assert!(
        runs.iter().all(|&(x, _)| x == 722),
        "the barrier never narrows a line (the pen never moves): {:?}",
        &runs[..runs.len().min(4)]
    );
    assert_eq!(runs[0], (722, 97), "the lines keep the full filo");
    let b = baselines(&composed);
    assert_eq!(b[4], 1908, "the fifth line keeps the natural rhythm");
    assert_eq!(
        b[5], 4176,
        "the sixth line (box [1985, 2205] straddling the region top) places below the region"
    );
    assert_eq!(b[6], 4429, "the seventh line follows the pushed rhythm");
}

#[test]
fn a_page_anchored_wrap_none_never_wraps() {
    // The T22d pin on the new page-origin law: a wrapNone anchor
    // with V=page/H=page renders at the absolute page coordinates
    // and never narrows a line - the text runs through at the
    // full filo.
    let dir = TempDir::new("imgwrap-none-page");
    let body = anchor_paragraph(
        r#"relativeFrom="page"><wp:posOffset>2857500</wp:posOffset>"#,
        r#"relativeFrom="page"><wp:posOffset>1270000</wp:posOffset>"#,
        r#"<wp:wrapNone/>"#,
        DISTS_SIDES_9PT,
        &words(150),
    ) + &text_paragraph(&words(60));
    let composed = compose(&dir, &body);

    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert!(!has_anchored_image_reason(&composed));

    let images = &composed.document.pages[0].anchored_images;
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].x_tw, Twips::new(4500));
    assert_eq!(
        images[0].y_tw,
        Twips::new(2000),
        "wrapNone page V: the absolute page position (T22d on the L5-210 origin law)"
    );

    let runs = first_runs(&composed);
    assert_eq!(runs[0], (722, 97), "no line narrows without a wrap");
    assert!(runs.iter().all(|&(x, _)| x == 722));
}

/// `n` one-line paragraphs, then a top-and-bottom picture (2000 tw
/// high) anchored `offset_emu` below its paragraph, then one line.
fn late_top_and_bottom(name: &str, n: usize, offset_emu: i32) -> Composed {
    let dir = TempDir::new(name);
    let body = (0..n).map(|_| text_paragraph("aaaaaa")).collect::<String>()
        + &anchor_paragraph(
            r#"relativeFrom="column"><wp:posOffset>0</wp:posOffset>"#,
            &format!(r#"relativeFrom="paragraph"><wp:posOffset>{offset_emu}</wp:posOffset>"#),
            r#"<wp:wrapTopAndBottom/>"#,
            DISTS_SIDES_9PT,
            "aaaaaa",
        )
        + &text_paragraph("aaaaaa");
    compose(&dir, &body)
}

/// L-ANCHORNEXT (R-45, `sonda326.py`): a top-and-bottom picture that
/// does not fit below its anchor takes the whole paragraph to the
/// next page, whatever its offset; the text before it stays.
#[test]
fn a_top_and_bottom_picture_that_does_not_fit_moves_with_its_paragraph() {
    for (name, offset_emu, top_tw) in [
        ("anchornext-zero", 0, 720),
        ("anchornext-below", 254_000, 1120),
        // On the new page the picture never climbs above the text area.
        ("anchornext-above", -254_000, 720),
    ] {
        let composed = late_top_and_bottom(name, 54, offset_emu);
        let pages = &composed.document.pages;
        assert_eq!(pages.len(), 2, "{name}");
        assert_eq!(pages[0].lines.len(), 54, "{name}: the text before stays");
        assert!(pages[0].anchored_images.is_empty(), "{name}");
        assert_eq!(pages[1].lines.len(), 2, "{name}");
        assert_eq!(
            pages[1].anchored_images[0].y_tw,
            Twips::new(top_tw),
            "{name}"
        );
        let first = pages[1].lines[0].baseline_tw.get();
        if offset_emu > 0 {
            assert!(first < top_tw, "{name}: the line fits above the picture");
        } else {
            // L-FLOATLEAD: 33 tw of proportional spacing.
            assert_eq!(first, 2720 + 176 + 33, "{name}: the line starts below it");
        }
    }
}

/// The same picture with room below its anchor stays where it is.
#[test]
fn a_top_and_bottom_picture_that_fits_keeps_its_page() {
    let composed = late_top_and_bottom("anchornext-fits", 40, 254_000);
    assert_eq!(composed.document.pages.len(), 1);
    assert_eq!(composed.document.pages[0].anchored_images.len(), 1);
}

/// The text area ends at 16118: a picture 2000 tw high has its lowest
/// seat at 14118. The line `i` opens at 720 + 253 i: the 52nd at 13876.
const LAST_SEAT_TW: i32 = 14118;

/// L-SEATUP (R-45, `sonda328.py`): a picture that would leave the
/// page climbs to its lowest seat when the anchor's own line stays
/// above it.
#[test]
fn a_picture_past_the_page_end_climbs_when_the_line_fits_above_it() {
    let composed = late_top_and_bottom("seatup", 40, 3_810_000);
    let pages = &composed.document.pages;
    assert_eq!(pages[0].lines.len(), 42, "both last lines sit above it");
    assert_eq!(
        pages[0].anchored_images[0].y_tw,
        Twips::new(LAST_SEAT_TW),
        "the picture ends with the text area"
    );
}

/// L-SEATUP: an empty anchor needs no room under its picture.
#[test]
fn an_empty_anchor_stays_with_the_picture_that_fills_the_page() {
    let dir = TempDir::new("seatup-empty");
    let anchor = anchor_paragraph(
        r#"relativeFrom="column"><wp:posOffset>0</wp:posOffset>"#,
        r#"relativeFrom="paragraph"><wp:posOffset>127000</wp:posOffset>"#,
        r#"<wp:wrapTopAndBottom/>"#,
        DISTS_SIDES_9PT,
        "",
    );
    let body = (0..52)
        .map(|_| text_paragraph("aaaaaa"))
        .collect::<String>()
        + &anchor
        + &text_paragraph("aaaaaa");
    let composed = compose(&dir, &body);
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].anchored_images.len(), 1, "the picture fits");
    assert_eq!(pages[1].lines.len(), 1, "only the last line moves");
}

/// L-TWOREGIONS (R-45, `sonda327.py`): the text clears every
/// top-and-bottom object of its paragraph, not only the first.
#[test]
fn the_text_clears_both_pictures_of_one_anchor() {
    let dir = TempDir::new("tworegions");
    let part = |offset: i32| {
        let p = anchor_paragraph(
            r#"relativeFrom="column"><wp:posOffset>0</wp:posOffset>"#,
            &format!(r#"relativeFrom="paragraph"><wp:posOffset>{offset}</wp:posOffset>"#),
            r#"<wp:wrapTopAndBottom/>"#,
            DISTS_SIDES_9PT,
            "",
        );
        let start = p.find("<w:r><w:drawing>").expect("the drawing");
        let end = p.find("</w:drawing></w:r>").expect("its end") + "</w:drawing></w:r>".len();
        p[start..end].to_string()
    };
    // Pictures at [720, 2720] and [2720, 4720].
    let body = format!(
        "<w:p>{}{}<w:r><w:t>aaaaaa</w:t></w:r></w:p>",
        part(0),
        part(1_270_000)
    );
    let composed = compose(&dir, &body);
    let first = composed.document.pages[0].lines[0].baseline_tw.get();
    // Pushed twice, the line takes no proportional spacing.
    assert_eq!(first, 4720 + 176, "right below the second picture");
}

/// L-KEEPPICTURE (R-45, `sonda328.py`): when the seat the picture
/// cannot take cuts the first line of the paragraph before the anchor,
/// a heading kept with that paragraph moves along with it.
#[test]
fn a_heading_follows_when_the_seat_cuts_the_line_under_it() {
    let heading = text_paragraph("aaaaaa").replace("<w:pPr>", "<w:pPr><w:keepNext/>");
    for (n, moved) in [(51, false), (52, true), (53, false)] {
        let dir = TempDir::new(&format!("keeppicture-{n}"));
        let body = (0..n).map(|_| text_paragraph("aaaaaa")).collect::<String>()
            + &heading
            + &text_paragraph("aaaaaa")
            + &anchor_paragraph(
                r#"relativeFrom="column"><wp:posOffset>0</wp:posOffset>"#,
                r#"relativeFrom="paragraph"><wp:posOffset>762000</wp:posOffset>"#,
                r#"<wp:wrapTopAndBottom/>"#,
                DISTS_SIDES_9PT,
                "aaaaaa",
            );
        let composed = compose(&dir, &body);
        let pages = &composed.document.pages;
        assert_eq!(pages.len(), 2, "{n}");
        let stay = if moved { n } else { n + 2 };
        assert_eq!(pages[0].lines.len(), stay, "{n}");
    }
}

#[test]
fn a_page_anchored_wrap_starts_at_its_own_height_down_the_page() {
    // L-PAGEWRAP (R-29, `sonda420.py`): the region stands on the page, and
    // the paragraph of the anchor may stand anywhere on it.
    for (axis, offset_tw) in [("page", 3000), ("margin", 3000 - 720)] {
        let dir = TempDir::new("imgwrap-down");
        let vertical = format!(
            r#"relativeFrom="{axis}"><wp:posOffset>{}</wp:posOffset>"#,
            offset_tw * 635
        );
        let body = text_paragraph(&words(3)).repeat(5)
            + &anchor_paragraph(
                r#"relativeFrom="page"><wp:posOffset>2857500</wp:posOffset>"#,
                &vertical,
                r#"<wp:wrapSquare wrapText="bothSides"/>"#,
                DISTS_SIDES_9PT,
                &words(200),
            );
        let composed = compose(&dir, &body);
        let page = &composed.document.pages[0];
        assert_eq!(page.anchored_images[0].y_tw, Twips::new(3000), "{axis}");
        // The picture is 2000 twips high; a line is 220 high, 176 above
        // its baseline.
        for line in page.lines.iter().skip(5) {
            let baseline = line.baseline_tw.get();
            let beside = baseline - 176 < 5000 && baseline + 44 > 3000;
            let glyphs: usize = line.runs.iter().map(|run| run.glyphs.len()).sum();
            assert_eq!(glyphs < 60, beside, "{axis} {baseline} {glyphs}");
        }
    }
}
