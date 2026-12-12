// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/agpl-3.0.html>.

//! L1 tests of the page-frame geometry (h24, law L-PGBORDERS,
//! `TMP/g3/pgborders/verbale-passo0.md`): the engine resolves the
//! `w:pgBorders` declaration of each section into the strokes of
//! `RenderPageFrame` - centerlines in twips from the page top-left,
//! y growing downward. Every page of the section carries the
//! frame, first and last included.
//!
//! The law (measured on the LO golden master, probes
//! `TMP/g3/pgborders/probe-run1.txt`):
//! - thickness lw = `w:sz`/8 points (sz=24 -> 60 tw);
//! - offsetFrom=page: the band's page-side edge sits at `w:space`
//!   points from the page edge (band [s, s+lw] inward);
//! - offsetFrom=text: the band's center-side edge sits at
//!   `w:space` points outside the text margin;
//! - each side spans outer-edge to outer-edge of the perpendicular
//!   sides as drawn; a missing perpendicular side ends the line at
//!   that side's TEXT margin;
//! - shadow: the right and bottom sides shift inward by lw and two
//!   black bands (thickness lw) occupy the vacated outer ring.
//!
//! Strokes: [top, bottom, left, right, shadow-right, shadow-bottom].

mod support;

use engine::{Engine, EngineOptions};
use mantoconvert_units::Twips;
use pdf_out::RenderFrameStroke;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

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

/// One A4 section with margins 1440/1800/1440/1800 and the given
/// extra sectPr XML (the pgBorders declaration), N pages.
fn compose_frame(dir: &TempDir, sectpr_extra: &str, pages: usize) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut body = String::new();
    for i in 0..pages {
        let break_before = if i == 0 {
            ""
        } else {
            "<w:pageBreakBefore/>"
        };
        body.push_str(&format!(
            r#"<w:p><w:pPr>{break_before}</w:pPr><w:r><w:t>corpo {i}</w:t></w:r></w:p>"#
        ));
    }
    let sectpr = format!(
        concat!(
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1440" w:right="1800" w:bottom="1440" w:left="1800"/>"#,
            r#"{}<w:cols w:space="720"/></w:sectPr>"#,
        ),
        sectpr_extra
    );
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(&body)
                .with_styles(&styles())
                .with_sectpr(&sectpr),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The L4-98 carrier shape: four single sz=24 space=24 sides in
/// accent green, from the page edge.
fn carrier(offset: &str, shadow: bool) -> String {
    let sh = if shadow { r#" w:shadow="1""# } else { "" };
    let side = |name: &str| {
        format!(r#"<w:{name} w:val="single" w:sz="24" w:space="24" w:color="92D050"{sh}/>"#)
    };
    format!(
        r#"<w:pgBorders w:offsetFrom="{}">{}{}{}{}</w:pgBorders>"#,
        offset,
        side("top"),
        side("left"),
        side("bottom"),
        side("right"),
    )
}

fn stroke(x0: i32, y0: i32, x1: i32, y1: i32, thickness: i32) -> RenderFrameStroke {
    RenderFrameStroke {
        x0_tw: Twips::new(x0),
        y0_tw: Twips::new(y0),
        x1_tw: Twips::new(x1),
        y1_tw: Twips::new(y1),
        thickness_tw: Twips::new(thickness),
        color: Some(pdf_out::Color {
            r: f64::from(0x92) / 255.0,
            g: f64::from(0xD0) / 255.0,
            b: f64::from(0x50) / 255.0,
        }),
    }
}

fn black_stroke(x0: i32, y0: i32, x1: i32, y1: i32, thickness: i32) -> RenderFrameStroke {
    RenderFrameStroke {
        x0_tw: Twips::new(x0),
        y0_tw: Twips::new(y0),
        x1_tw: Twips::new(x1),
        y1_tw: Twips::new(y1),
        thickness_tw: Twips::new(thickness),
        color: None,
    }
}

#[test]
fn page_offset_frame_geometry() {
    // A4 11906x16838, margins 1440/1800, sz=24 (lw=60tw),
    // space=24pt (480tw). The bands hug the page edges: top band
    // [480, 540], right [11366, 11426], bottom [16298, 16358],
    // left [480, 540]; every line spans outer edge to outer edge.
    let dir = TempDir::new("pgframe");
    let composed = compose_frame(&dir, &carrier("page", false), 1);
    let frame = composed.document.pages[0]
        .frame
        .as_ref()
        .expect("the four-side declaration produces a frame");
    assert_eq!(
        frame.strokes,
        vec![
            stroke(480, 510, 11426, 510, 60),
            stroke(480, 16328, 11426, 16328, 60),
            stroke(510, 480, 510, 16358, 60),
            stroke(11396, 480, 11396, 16358, 60),
        ],
        "the measured page-offset geometry, outer edge to outer edge"
    );
}

#[test]
fn text_offset_frame_geometry() {
    // offsetFrom=text (the ECMA default): the bands sit OUTSIDE
    // the text margins - top [900, 960], bottom [15878, 15938],
    // left [1260, 1320], right [10586, 10646] - with the lines
    // still spanning outer edge to outer edge.
    let dir = TempDir::new("pgframe");
    let composed = compose_frame(&dir, &carrier("text", false), 1);
    let frame = composed.document.pages[0]
        .frame
        .as_ref()
        .expect("the text-offset declaration produces a frame");
    assert_eq!(
        frame.strokes,
        vec![
            stroke(1260, 930, 10646, 930, 60),
            stroke(1260, 15908, 10646, 15908, 60),
            stroke(1290, 900, 1290, 15938, 60),
            stroke(10616, 900, 10616, 15938, 60),
        ],
        "the measured text-offset geometry, outside the margins"
    );
}

#[test]
fn shadow_shifts_right_bottom_and_adds_black_bands() {
    // The shadow law (page24 vs noshadow probes): right and
    // bottom shift INWARD by lw (right band [11306, 11366],
    // bottom [16238, 16298]); the vacated outer ring carries two
    // black bands of thickness lw - right x [11366, 11426] from
    // the top band's inner edge (540) to the shifted bottom's
    // outer edge (16298), bottom y [16298, 16358] from the left
    // band's inner edge (540) to the ring's far edge (11426).
    let dir = TempDir::new("pgframe");
    let composed = compose_frame(&dir, &carrier("page", true), 1);
    let frame = composed.document.pages[0]
        .frame
        .as_ref()
        .expect("the shadowed declaration produces a frame");
    assert_eq!(
        frame.strokes,
        vec![
            stroke(480, 510, 11366, 510, 60),
            stroke(480, 16268, 11366, 16268, 60),
            stroke(510, 480, 510, 16298, 60),
            stroke(11336, 480, 11336, 16298, 60),
            black_stroke(11396, 540, 11396, 16298, 60),
            black_stroke(540, 16328, 11426, 16328, 60),
        ],
        "the shifted sides plus the two black shadow bands"
    );
}

#[test]
fn missing_perpendicular_side_ends_at_the_text_margin() {
    // The twoside probe: only top+left declared - the top line
    // ends at the TEXT right margin (11906-1800 = 10106) and the
    // left line ends at the TEXT bottom margin (16838-1440 =
    // 15398).
    let dir = TempDir::new("pgframe");
    let sides = r#"<w:top w:val="single" w:sz="24" w:space="24" w:color="92D050"/>"#
        .to_string()
        + r#"<w:left w:val="single" w:sz="24" w:space="24" w:color="92D050"/>"#;
    let declaration = format!(r#"<w:pgBorders w:offsetFrom="page">{sides}</w:pgBorders>"#);
    let composed = compose_frame(&dir, &declaration, 1);
    let frame = composed.document.pages[0]
        .frame
        .as_ref()
        .expect("the two-side declaration produces a frame");
    assert_eq!(
        frame.strokes,
        vec![
            stroke(480, 510, 10106, 510, 60),
            stroke(510, 480, 510, 15398, 60),
        ],
        "a missing perpendicular side ends the line at the text margin"
    );
}

#[test]
fn every_page_of_the_section_carries_the_frame() {
    // The page24 probe: the frame renders on every page of the
    // section, first and last included (the `w:display` attribute
    // is inert in the golden master).
    let dir = TempDir::new("pgframe");
    let composed = compose_frame(&dir, &carrier("page", false), 3);
    assert_eq!(composed.document.pages.len(), 3);
    for (index, page) in composed.document.pages.iter().enumerate() {
        assert!(
            page.frame.is_some(),
            "page {} of the section carries the frame",
            index + 1
        );
    }
}

#[test]
fn no_declaration_no_frame() {
    // A section without `w:pgBorders` produces no frame - the
    // pre-law document, byte for byte.
    let dir = TempDir::new("pgframe");
    let composed = compose_frame(&dir, "", 1);
    assert!(
        composed.document.pages[0].frame.is_none(),
        "no declaration means no frame"
    );
}
