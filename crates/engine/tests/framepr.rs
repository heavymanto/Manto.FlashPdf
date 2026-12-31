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

//! L1 tests of the `w:framePr` paragraph frame (L-DIAG-210, the
//! L5-210 golden law, measured black-box on the sonda sintetica
//! `TMP\diag-210\fp\` and the sweep `sw_*`):
//! - a paragraph carrying a frame whose anchors are PAGE is taken
//!   out of the flow: the following paragraph starts on the first
//!   body line, the frame reserves no height;
//! - the frame sits at its absolute position (x, y in twips from
//!   the page anchors) and composes at the declared width;
//! - the width, height and anchors may come from the paragraph
//!   style when the direct declaration omits them (the Briefdatum
//!   shape: the direct frame carries x/y/wrap only);
//! - a frame anchored to the MARGIN leaves the flow as well
//!   (L-FRAMEBOX, R-29, `sonda421.py` case `vecchia`; the older
//!   reading of the sweep `sw_y4261_margin` had it in the flow).
//!
//! The probe values: page x = 1359 tw (68,0 pt); the page-anchored
//! frame's baseline lands at 568,5 pt in the golden.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Briefdatum">"#,
            r#"<w:name w:val="Briefdatum"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:framePr w:w="4082" w:h="578" w:hRule="exact""#,
            r#" w:wrap="around" w:vAnchor="page" w:hAnchor="page""#,
            r#" w:x="1430" w:y="5132"/></w:pPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Mitte">"#,
            r#"<w:name w:val="Mitte"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:framePr w:w="4000" w:vAnchor="text" w:hAnchor="page""#,
            r#" w:xAlign="center" w:y="1"/></w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn para_styled(style: &str, frame: &str, text: &str) -> String {
    let style_xml = if style.is_empty() {
        String::new()
    } else {
        format!(r#"<w:pStyle w:val="{style}"/>"#)
    };
    format!(
        concat!(
            r#"<w:p><w:pPr>{}{}</w:pPr><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        style_xml, frame, text
    )
}

fn fixture(dir: &TempDir, body: &str) -> Composed {
    dir.write(
        "Probe.ttf",
        &ttf(&FaceSpec::probe().with_ink('A', 0, 500, 0, 700)),
    );
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec![],
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media: Vec::new(),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// Baseline (twips) and text of the first line of the given text.
/// Baseline of the first line whose pen starts at the given x (tw).
/// The fixtures place each paragraph at a distinct x, so this
/// identifies the paragraph without reading glyph characters.
fn baseline_at_x(composed: &Composed, x_tw: i32) -> Option<i32> {
    let mut spots = pens(composed).into_iter();
    spots.find(|spot| spot.1 == x_tw).map(|spot| spot.0)
}

/// The baseline and the pen of every line of the first page, the lines
/// of the boxes included, top to bottom.
fn pens(composed: &Composed) -> Vec<(i32, i32)> {
    let page = &composed.document.pages[0];
    let boxed = page.textboxes.iter().flat_map(|area| {
        area.lines.iter().filter_map(|line| {
            let run = line.runs.first()?;
            Some((
                area.y_tw.get() + run.baseline_offset_tw.get(),
                area.x_tw.get() + run.x_tw.get(),
            ))
        })
    });
    let lines = page.lines.iter().filter_map(|line| {
        let run = line.runs.first()?;
        Some((line.baseline_tw.get(), run.x_tw.get()))
    });
    let mut spots: Vec<_> = lines.chain(boxed).collect();
    spots.sort_unstable();
    spots
}

#[test]
fn a_page_anchored_frame_leaves_the_flow_and_sits_at_its_position() {
    // Briefdatum shape: the style carries w/h/anchors, the direct
    // frame carries only x/y/wrap. The frame text is one line and
    // the following "Dear" paragraph starts on the first body line
    // (the frame reserves no height).
    let frame = r#"<w:framePr w:wrap="notBeside" w:x="1359" w:y="4261"/>"#;
    let body = format!(
        "{}{}",
        para_styled("Briefdatum", frame, "FRAMEDATE"),
        para_styled("", "", "Dear")
    );
    let dir = TempDir::new("framepr-page");
    let composed = fixture(&dir, &body);
    let frame_bl = baseline_at_x(&composed, 1361).expect("the frame text is composed");
    let dear_bl = baseline_at_x(&composed, 722).expect("Dear is composed");
    // The frame sits at the declared absolute position: baseline
    // The golden baseline 568,5 pt is measured from the BOTTOM of a
    // Letter page (792 pt): 223,5 pt = 4470 tw from the top edge.
    assert!(
        (frame_bl - 4_470).abs() < 60,
        "frame baseline {frame_bl}, golden 4470 from the top"
    );
    // Dear starts at the top of the body: it is NOT pushed below
    // the frame's 578-twip footprint.
    assert!(
        dear_bl < 1_500,
        "Dear must sit on the first body line, got {dear_bl}"
    );
}

#[test]
fn a_margin_anchored_frame_leaves_the_flow() {
    // L-FRAMEBOX (R-29, `sonda421.py` case `vecchia`).
    let frame = r#"<w:framePr w:w="4082" w:h="578" w:hRule="exact" w:wrap="notBeside" w:vAnchor="margin" w:hAnchor="margin" w:x="1359" w:y="4261"/>"#;
    let body = para_styled("", frame, "FRAMEDATE") + &para_styled("", "", "Dear");
    let dir = TempDir::new("framepr-margin");
    let composed = fixture(&dir, &body);
    let frame_bl = baseline_at_x(&composed, 720 + 1359 + 2).expect("the frame is composed");
    let dear_bl = baseline_at_x(&composed, 722).expect("Dear is composed");
    assert!(dear_bl < 1_500, "Dear stays at the top: {dear_bl}");
    assert!((frame_bl - 720 - 4_470).abs() < 60, "{frame_bl}");
}

fn spots(name: &str, body: &str) -> Vec<(i32, i32)> {
    pens(&fixture(&TempDir::new(name), body))
}

const SINGLE: &str = r#"<w:spacing w:line="240" w:lineRule="auto"/>"#;
const AT: &str = r#"w:hAnchor="page" w:vAnchor="page" w:x="1500""#;

#[test]
fn the_paragraphs_of_one_frame_stand_below_each_other() {
    // L-FRAMEBOX (R-29, `sonda420.py`): equal frames in a row are one box.
    let frame = format!(r#"<w:framePr w:w="4000" w:wrap="notBeside" {AT} w:y="4000"/>"#);
    let part = |text: &str| para_styled("", &frame, text);
    let body = part("A") + &part("B") + &part("C") + &para_styled("", "", "Dear");
    let spots = spots("framepr-group", &body);
    assert_eq!(spots.len(), 4, "{spots:?}");
    assert_eq!(spots[0].1, 722);
    assert!(spots[1..].iter().all(|spot| spot.1 == 1502), "{spots:?}");
    assert!(spots[1].0 > 4000 && spots[1].0 < spots[2].0 && spots[2].0 < spots[3].0);
}

#[test]
fn the_text_keeps_clear_of_a_frame_by_its_wrap() {
    // L-FRAMEBOX (R-29, `sonda420.py`): the frame stands on the first
    // line of the text, 1000 twips high.
    let words = vec!["AAAA"; 60].join(" ");
    let first = |wrap: &str, more: &str| {
        let frame = format!(
            r#"<w:framePr w:w="4000" w:h="1000" w:hRule="exact" {wrap} {AT} w:y="720" {more}/>"#
        );
        let body = para_styled("", &frame, "B") + &para_styled("", SINGLE, &words);
        let spots = spots("framepr-wrap", &body);
        *spots.iter().find(|spot| spot.1 != 1502).expect("the text")
    };
    let (free, left) = first(r#"w:wrap="none""#, "");
    assert_eq!(left, 722, "the text runs through the frame");
    for wrap in [r#"w:wrap="notBeside""#, r#"w:wrap="tight""#, ""] {
        assert_eq!(first(wrap, ""), (free + 1000, 722), "{wrap}");
        let spaced = first(wrap, r#"w:hSpace="100" w:vSpace="140""#);
        assert_eq!(spaced, (free + 1140, 722), "{wrap}");
    }
    let (beside, _) = first(r#"w:wrap="around""#, "");
    assert_eq!(beside, free, "the text stands beside the frame");
}

/// The frame and the line height Word gives a drop cap of three lines.
const DROP: &str = concat!(
    r#"<w:framePr w:dropCap="drop" w:lines="3" w:wrap="around" w:vAnchor="text""#,
    r#" w:hAnchor="text"/><w:spacing w:after="0" w:line="819" w:lineRule="exact"/>"#
);

#[test]
fn a_drop_cap_stands_on_the_last_of_its_lines() {
    // R-29 L-DROPCAP, `sonda643.py`: the letter shares the baseline of the
    // third line and the three lines start behind it.
    let host = para_styled("", "", &"abcd ".repeat(120));
    let spots = spots("framepr-drop", &(para_styled("", DROP, "A") + &host));
    let mut left: Vec<_> = spots.iter().filter(|spot| spot.1 < 760).collect();
    left.sort_unstable();
    let beside: Vec<_> = spots.iter().filter(|spot| spot.1 >= 760).collect();
    assert_eq!(beside.len(), 3, "{spots:?}");
    assert!(beside.iter().all(|spot| spot.1 == beside[0].1), "{spots:?}");
    assert!((left[0].0 - beside[2].0).abs() <= 10, "{spots:?}");
    assert!(left[1].0 > beside[2].0 + 100, "{spots:?}");
}

#[test]
fn a_drop_cap_without_letters_stays_in_the_flow() {
    // Declared lacuna of L-DROPCAP (R-29).
    let body = para_styled("", DROP, " ") + &para_styled("", "", "Dear");
    let alone = spots("framepr-drop-blank", &para_styled("", "", "Dear"));
    let spots = spots("framepr-drop-blank", &body);
    assert!(spots.last() > alone.last(), "{spots:?} {alone:?}");
}

/// A frame of the text, as wide as given and in the middle of the page.
fn middle(width: i32, y: i32, more: &str) -> String {
    format!(
        concat!(
            r#"<w:framePr w:w="{}" w:wrap="notBeside" w:vAnchor="text""#,
            r#" w:hAnchor="page" w:y="{}" {}/>"#
        ),
        width, y, more
    )
}

const CENTER: &str = r#"w:xAlign="center""#;

#[test]
fn two_different_frames_in_a_row_stand_one_below_the_other() {
    // R-29 L-FRAMESTACK, `sonda636.py`: the page is 11906 twips wide, so
    // the frames start at 3953 and 4453; the text is at the margin.
    let dir = TempDir::new("framepr-stack");
    let first = para_styled("", &middle(4000, 1, CENTER), "Aaaa");
    let second = para_styled("", &middle(3000, 1, CENTER), "Bbbb");
    let text = para_styled("", "", "Cccc");
    let both = pens(&fixture(&dir, &format!("{first}{second}{text}")));
    let alone = pens(&fixture(&dir, &format!("{first}{text}")));
    assert_eq!(both.len(), 3, "{both:?}");
    // The first one stays, the second takes the line below it.
    let near = |a: i32, b: i32| (a - b).abs() <= 3;
    assert!(near(both[0].1, 3953) && near(both[1].1, 4453), "{both:?}");
    assert!(near(both[0].0, alone[0].0), "{both:?} {alone:?}");
    let line = both[1].0 - both[0].0;
    assert!(line > 200, "{both:?}");
    assert!(near(both[2].0 - alone[1].0, line), "{both:?} {alone:?}");
}

#[test]
fn frames_moved_down_keep_their_own_places() {
    // `sonda642.py`: from 20 twips down they overlap.
    let dir = TempDir::new("framepr-apart");
    let first = para_styled("", &middle(4000, 100, CENTER), "Aaaa");
    let second = para_styled("", &middle(3000, 100, CENTER), "Bbbb");
    let text = para_styled("", "", "Cccc");
    let spots = pens(&fixture(&dir, &format!("{first}{second}{text}")));
    assert_eq!(spots[0].0, spots[1].0, "{spots:?}");
}

#[test]
fn a_place_of_its_own_wins_over_the_alignment_of_the_style() {
    // R-29 L-FRAMESTACK, L5-110: the style centres, the paragraph gives `w:x`.
    let dir = TempDir::new("framepr-own-x");
    let own = r#"<w:framePr w:wrap="around" w:x="2000"/>"#;
    let body = para_styled("Mitte", own, "Aaaa") + &para_styled("", "", "Bbbb");
    let spots = pens(&fixture(&dir, &body));
    assert!(
        spots.iter().any(|spot| (spot.1 - 2000).abs() <= 3),
        "{spots:?}"
    );
}

/// L-DROPCAP (R-29): the lines of a drop cap are the ones the file asks
/// for, whatever the height of its paragraph.
#[test]
fn a_drop_cap_spans_the_lines_it_declares() {
    let beside = |lines: u32| {
        let frame = format!(
            r#"<w:framePr w:dropCap="drop" w:lines="{lines}" w:wrap="around" w:vAnchor="text" w:hAnchor="text"/>{SINGLE}"#
        );
        let text = "abcd ".repeat(200);
        let body = para_styled("", &frame, "A") + &para_styled("", SINGLE, &text);
        let spots = spots("drop-cap-lines", &body);
        spots.iter().filter(|spot| spot.1 >= 740).count()
    };
    assert_eq!([beside(2), beside(3), beside(5)], [2, 3, 5]);
}
