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

//! The paragraph frames (`w:framePr`) and the fixed line heights of a header
//! or a footer (R-50, the probes `sonda553.py` to `sonda557.py`).

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the T20a fixture (docDefaults Probe 11 pt,
/// after=0, an empty default paragraph style).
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

const SECTPR: &str = concat!(
    r#"<w:sectPr><w:headerReference w:type="default" r:id="rIdH1"/>"#,
    r#"<w:pgSz w:w="12000" w:h="16000"/>"#,
    r#"<w:pgMar w:top="2400" w:right="1600" w:bottom="1200" w:left="1000""#,
    r#" w:header="600" w:footer="600" w:gutter="0"/></w:sectPr>"#,
);

/// A document with this header.
fn compose(paragraphs: &str) -> Composed {
    let dir = TempDir::new("part-frames");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec::a4(&["body"])
        .with_styles(&styles())
        .with_sectpr(SECTPR);
    let part = format!(r#"<w:hdr xmlns:w="{}">{paragraphs}</w:hdr>"#, support::W_NS);
    spec.hf_parts.push(("word/header1.xml".to_string(), part));
    spec.header_refs.push("header1.xml".to_string());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn par(props: &str, text: &str) -> String {
    format!("<w:p><w:pPr>{props}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
}

fn frame(attributes: &str, text: &str) -> String {
    par(&format!("<w:framePr {attributes}/>"), text)
}

/// The place (x, baseline) of the run with this many glyphs.
fn place(composed: &Composed, glyphs: usize) -> (i32, i32) {
    composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| line.runs.iter().map(move |run| (line, run)))
        .find(|(_, run)| run.glyphs.len() == glyphs)
        .map(|(line, run)| (run.x_tw.get(), line.baseline_tw.get()))
        .expect("the run")
}

/// The place of a frame of seven glyphs before a host of five.
fn seat(attributes: &str) -> (i32, i32) {
    place(
        &compose(&(frame(attributes, "PAGENUM") + &par("", "after"))),
        7,
    )
}

#[test]
fn a_frame_takes_its_place_from_its_anchors() {
    let plain = compose(&par("", "after"));
    let (_, line) = place(&plain, 5);
    let text = r#"w:wrap="around" w:vAnchor="text""#;
    let at = |x: &str| seat(&format!(r#"{text} {x} w:y="20""#));
    let left = at(r#"w:hAnchor="margin" w:xAlign="left""#);
    let right = at(r#"w:hAnchor="margin" w:xAlign="right""#);
    // The emission moves a run by two twips.
    let shift = left.0 - 1000;
    assert!((0..=2).contains(&shift));
    let width = 10_400 + shift - right.0;
    let near = |place: (i32, i32), x: i32| {
        assert!((place.0 - shift - x).abs() <= 1, "{place:?} {x}");
        assert_eq!(place.1, line + 20);
    };
    near(
        at(r#"w:hAnchor="margin" w:xAlign="center""#),
        (11_400 - width) / 2,
    );
    near(
        at(r#"w:hAnchor="page" w:xAlign="center""#),
        (12_000 - width) / 2,
    );
    near(at(r#"w:hAnchor="page" w:xAlign="right""#), 12_000 - width);
    near(at(r#"w:hAnchor="page" w:x="9000""#), 9000);
    near(at(r#"w:hAnchor="text" w:x="3000""#), 4000);
    near(at(r#"w:hAnchor="margin" w:x="3000""#), 4000);
}

#[test]
fn a_frame_on_the_page_leaves_the_header() {
    let (_, line) = place(&compose(&par("", "after")), 5);
    let ascent = line - 600;
    for wrap in ["none", "auto", "around"] {
        let place = seat(&format!(
            r#"w:wrap="{wrap}" w:vAnchor="page" w:hAnchor="page" w:x="6000" w:y="9000""#
        ));
        assert!((6000..=6002).contains(&place.0), "{wrap} {place:?}");
        assert_eq!(place.1, 9000 + ascent, "{wrap}");
    }
    let low = seat(r#"w:h="1440" w:vAnchor="page" w:hAnchor="page" w:x="6000" w:y="15500""#);
    assert_eq!(low.1, 16_000 - 1440 + ascent);
}

#[test]
fn equal_frames_stack_and_the_host_keeps_its_place() {
    let (_, line) = place(&compose(&par("", "after")), 5);
    let attributes = r#"w:w="3000" w:vAnchor="text" w:hAnchor="margin" w:xAlign="right" w:y="1""#;
    let body = frame(attributes, "PAGENUM") + &frame(attributes, "six666") + &par("", "after");
    let composed = compose(&body);
    let two = compose(&(par("", "PAGENUM") + &par("", "after")));
    let step = place(&two, 5).1 - place(&two, 7).1;
    assert_eq!(place(&composed, 5).1, line);
    assert_eq!(place(&composed, 7).1, line + 1);
    assert_eq!(place(&composed, 6).1, line + 1 + step);
    for glyphs in [7, 6] {
        assert!((7400..=7402).contains(&place(&composed, glyphs).0));
    }
}

#[test]
fn a_frame_stands_above_the_space_of_its_host() {
    let attributes = r#"w:vAnchor="text" w:hAnchor="margin" w:x="1" w:y="0""#;
    let space = r#"<w:spacing w:before="200" w:after="0"/>"#;
    let composed = compose(&(frame(attributes, "PAGENUM") + &par(space, "after")));
    assert_eq!(place(&composed, 5).1 - place(&composed, 7).1, 200);
}

#[test]
fn a_frame_without_a_host_stays_in_the_flow() {
    let attributes =
        r#"w:wrap="around" w:vAnchor="text" w:hAnchor="margin" w:xAlign="right" w:y="1""#;
    let framed = compose(&(par("", "after") + &frame(attributes, "PAGENUM")));
    let plain = compose(&(par("", "after") + &par("", "PAGENUM")));
    assert_eq!(place(&framed, 7), place(&plain, 7));
    let alone = compose(&frame(attributes, "PAGENUM"));
    assert_eq!(place(&alone, 7), place(&compose(&par("", "PAGENUM")), 7));
}

#[test]
fn a_header_keeps_the_fixed_heights_of_its_lines() {
    let lines = |line: i32, rule: &str| {
        let space =
            format!(r#"<w:spacing w:before="0" w:after="0" w:line="{line}" w:lineRule="{rule}"/>"#);
        let composed = compose(&(par(&space, "PAGENUM") + &par(&space, "after")));
        [7, 5].map(|glyphs| place(&composed, glyphs).1 - 600)
    };
    assert_eq!(lines(400, "exact"), [320, 720]);
    assert_eq!(lines(160, "exact"), [128, 288]);
    let [natural, next] = lines(240, "auto");
    let descent = next - 2 * natural;
    assert_eq!(lines(800, "atLeast"), [800 - descent, 1600 - descent]);
    assert_eq!(lines(20, "atLeast"), [natural, next]);
}
