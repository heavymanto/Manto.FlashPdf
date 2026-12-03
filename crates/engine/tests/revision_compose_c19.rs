// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the revision-mark composition (DOCX-NEW causa 19,
//! REVISIONI-MARCHE): the runs parsed inside the tracked-change
//! wrappers compose in the AUTHOR PALETTE color with their mark
//! (strike/underline, double for moves - the green (0,128,0)), and
//! the changed paragraphs emit the change bars (L-CHANGE-BAR: one
//! 0.1 pt vertical stroke per changed paragraph at the text left
//! minus 0.25 cm, spanning the placed lines).
//!
//! The measured laws live in `verbale-c19-passo0.md`; the palette
//! order is the first-appearance registry (L-PALETTE).

mod support;

use engine::{Engine, EngineOptions};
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

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(body)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn first_page_runs(composed: &engine::Composed) -> Vec<&pdf_out::PlacedRun> {
    composed
        .document
        .pages
        .iter()
        .flat_map(|page| page.lines.iter())
        .flat_map(|line| line.runs.iter())
        .collect()
}

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn deleted_and_inserted_runs_carry_the_palette_marks() {
    // L-PALETTE: "beta" appears first -> (198,146,0); "alpha"
    // second -> (6,70,162). L-DEL-MARK/L-INS-MARK: the run color
    // becomes the author color and the mark rides the placed run.
    let dir = TempDir::new("c19");
    let composed = compose(
        &dir,
        concat!(
            r#"<w:p><w:r><w:t xml:space="preserve">resta </w:t></w:r>"#,
            r#"<w:del w:id="1" w:author="beta" w:date="2020-01-01T00:00:00Z">"#,
            r#"<w:r><w:delText>cancellato</w:delText></w:r></w:del>"#,
            r#"<w:ins w:id="2" w:author="alpha" w:date="2020-01-01T00:00:00Z">"#,
            r#"<w:r><w:t>inserito</w:t></w:r></w:ins></w:p>"#,
        ),
    );
    let runs = first_page_runs(&composed);
    assert!(runs.len() >= 3, "the three runs flow: {}", runs.len());
    let deleted = runs[1];
    let mark = deleted.revision.as_ref().expect("the del run is marked");
    assert!(matches!(mark.kind, pdf_out::RevisionMarkKind::Strike));
    assert!(
        approx(mark.color.r, 198.0 / 255.0)
            && approx(mark.color.g, 146.0 / 255.0)
            && approx(mark.color.b, 0.0),
        "first author color: {:?}",
        mark.color
    );
    assert!(
        approx(deleted.color.r, 198.0 / 255.0),
        "the text paints in the author color"
    );
    let inserted = runs[2];
    let mark = inserted.revision.as_ref().expect("the ins run is marked");
    assert!(matches!(mark.kind, pdf_out::RevisionMarkKind::Underline));
    assert!(
        approx(mark.color.r, 6.0 / 255.0)
            && approx(mark.color.g, 70.0 / 255.0)
            && approx(mark.color.b, 162.0 / 255.0),
        "second author color: {:?}",
        mark.color
    );
}

#[test]
fn moved_fragments_carry_the_green_double_marks() {
    // L-MOVES: both halves render, in the pure green (0,128,0),
    // double-struck at the source and double-underlined at the
    // destination.
    let dir = TempDir::new("c19");
    let composed = compose(
        &dir,
        concat!(
            r#"<w:p><w:r><w:t xml:space="preserve">prima </w:t></w:r>"#,
            r#"<w:moveFromRangeStart w:id="10" w:author="m" w:date="2020-01-01T00:00:00Z" w:name="mv"/>"#,
            r#"<w:moveFrom w:id="11" w:author="m" w:date="2020-01-01T00:00:00Z">"#,
            r#"<w:r><w:t>mosso</w:t></w:r></w:moveFrom>"#,
            r#"<w:moveFromRangeEnd w:id="12"/></w:p>"#,
            r#"<w:p><w:moveToRangeStart w:id="13" w:author="m" w:date="2020-01-01T00:00:00Z" w:name="mv2"/>"#,
            r#"<w:moveTo w:id="14" w:author="m" w:date="2020-01-01T00:00:00Z">"#,
            r#"<w:r><w:t>mosso</w:t></w:r></w:moveTo>"#,
            r#"<w:moveToRangeEnd w:id="15"/></w:p>"#,
        ),
    );
    let runs = first_page_runs(&composed);
    let marked: Vec<&pdf_out::PlacedRun> = runs
        .iter()
        .copied()
        .filter(|r| r.revision.is_some())
        .collect();
    assert_eq!(marked.len(), 2, "both moved fragments flow");
    assert!(matches!(
        marked[0].revision.as_ref().unwrap().kind,
        pdf_out::RevisionMarkKind::DoubleStrike
    ));
    assert!(matches!(
        marked[1].revision.as_ref().unwrap().kind,
        pdf_out::RevisionMarkKind::DoubleUnderline
    ));
    for run in &marked {
        let color = run.revision.as_ref().unwrap().color;
        assert!(
            approx(color.r, 0.0) && approx(color.g, 128.0 / 255.0) && approx(color.b, 0.0),
            "moves are pure green: {color:?}"
        );
    }
}

#[test]
fn changed_paragraphs_emit_change_bars() {
    // L-CHANGE-BAR: the paragraph with the deletion and the
    // pilcrow-deleted paragraph each draw one vertical bar at the
    // text left minus 0.25 cm (1440 - 141.7 = 1298 tw) spanning
    // their placed lines; the plain paragraph draws none.
    let dir = TempDir::new("c19");
    let composed = compose(
        &dir,
        concat!(
            r#"<w:p><w:r><w:t>normale</w:t></w:r></w:p>"#,
            r#"<w:p><w:del w:id="1" w:author="a" w:date="2020-01-01T00:00:00Z">"#,
            r#"<w:r><w:delText>tolto</w:delText></w:r></w:del></w:p>"#,
            r#"<w:p><w:pPr><w:rPr><w:del w:id="2" w:author="a" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr>"#,
            r#"<w:r><w:t>segnocancellato</w:t></w:r></w:p>"#,
        ),
    );
    let page = &composed.document.pages[0];
    assert_eq!(
        page.change_bars.len(),
        2,
        "one bar per changed paragraph: {:?}",
        page.change_bars
    );
    for bar in &page.change_bars {
        // The law: the section text left minus 0.25 cm (142 tw).
        // The harness A4 carries a 720-tw left margin (DocxSpec::a4).
        assert!(
            (bar.x_tw.get() - (720 - 142)).abs() <= 2,
            "bar x {} (text left 720 minus 0.25 cm)",
            bar.x_tw.get()
        );
        assert!(bar.bottom_tw.get() > bar.top_tw.get(), "spans downward");
    }
}
