// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-DIAG-215 (law L-HIDDENMARK, `TMP\diag-215\verbale-passo0.md`):
//! a paragraph whose paragraph MARK is hidden (`w:pPr/w:rPr/w:vanish`)
//! and that carries text joins the NEXT paragraph on one line. The
//! merged paragraph takes the successor's properties; the hidden
//! paragraph's spacing is dropped.
//!
//! The probe (`TMP\diag-215\probe`, both renderers): a `CHAPTER `
//! lead with a hidden mark followed by `1 TITLE ALPHA` renders both
//! words on the same baseline in LibreOffice; the control with no
//! vanish renders them on the same baseline too, as two separate
//! paragraphs whose successor keeps its own spacing.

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
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn paragraph(text: &str, hidden_mark: bool) -> String {
    let mark = if hidden_mark {
        r#"<w:rPr><w:vanish/></w:rPr>"#
    } else {
        ""
    };
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>{}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        mark, text,
    )
}

/// The baselines of the page-one lines, each with its run count, top
/// to bottom.
fn lines_of(body: &str, tag: &str) -> Vec<(i32, usize)> {
    let dir = TempDir::new(tag);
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
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| (line.baseline_tw.get(), line.runs.len()))
        .collect()
}

#[test]
fn a_hidden_mark_lead_shares_the_line_of_its_successor() {
    // The control is the same two paragraphs with no vanish: the
    // successor's line carries both words on its own baseline. The
    // hidden lead must merge into that line, so the merged output
    // has the same single line and the same successor baseline.
    let hidden = lines_of(
        &format!(
            "{}{}",
            paragraph("CHAPTER ", true),
            paragraph("1 TITLE ALPHA", false)
        ),
        "hidden-mark-merge-hidden",
    );
    let control = lines_of(
        &format!(
            "{}{}",
            paragraph("CHAPTER ", false),
            paragraph("1 TITLE ALPHA", false)
        ),
        "hidden-mark-merge-control",
    );
    assert_eq!(
        hidden.len(),
        1,
        "the hidden-mark lead must merge into the successor's line, got {hidden:?}"
    );
    assert_eq!(
        hidden[0].1, 2,
        "the merged line holds the lead's run and the successor's run"
    );
    assert_eq!(
        hidden[0].0, control[0].0,
        "the merged line sits on the lead's baseline, as the control's first line (control)"
    );
}

const HIDDEN: &str = "<w:rPr><w:vanish/></w:rPr>";
const RUN_IN: &str = "<w:rPr><w:vanish/><w:specVanish/></w:rPr>";
const RIGHT: &str = r#"<w:jc w:val="right"/>"#;
const NEW_PAGE: &str = "<w:pageBreakBefore/>";
const PAGE_BREAK: &str = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#;

fn plain(text: &str, ppr: &str) -> String {
    format!(r#"<w:p><w:pPr>{ppr}</w:pPr><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#)
}

/// The runs of every line that has some, page by page, and whether the
/// first of them stands away from the left margin.
fn pages_of(body: &str, tag: &str) -> Vec<Vec<(usize, bool)>> {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let pages = &composed.document.pages;
    let left = pages[0]
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .map(|run| run.x_tw.get())
        .min()
        .expect("the first page has text");
    pages
        .iter()
        .map(|page| {
            page.lines
                .iter()
                .filter(|line| !line.runs.is_empty())
                .map(|line| (line.runs.len(), line.runs[0].x_tw.get() > left + 100))
                .collect()
        })
        .collect()
}

#[test]
fn a_hidden_mark_keeps_the_first_paragraph_a_run_in_the_second() {
    // `sonda466.py`.
    let first = |mark: &str, tag: &str| {
        let lead = plain("lead ", &format!("{RIGHT}{mark}"));
        pages_of(&(plain("top", "") + &lead + &plain("next", "")), tag)
    };
    let second = |mark: &str, tag: &str| {
        let lead = plain("lead ", mark);
        pages_of(&(plain("top", "") + &lead + &plain("next", RIGHT)), tag)
    };
    let (right, left) = (
        vec![vec![(1, false), (2, true)]],
        vec![vec![(1, false), (2, false)]],
    );
    assert_eq!(first(HIDDEN, "mark-vanish-first"), right);
    assert_eq!(second(HIDDEN, "mark-vanish-second"), left);
    assert_eq!(first(RUN_IN, "mark-runin-first"), left);
    assert_eq!(second(RUN_IN, "mark-runin-second"), right);
}

#[test]
fn a_page_break_before_follows_the_paragraph_that_rules() {
    // `sonda465.py`.
    let of = |lead: &str, next: &str, tag: &str| {
        let body = plain("top", "") + &plain("lead ", lead) + &plain("next", next);
        pages_of(&body, tag)
    };
    let one = (1, false);
    let two = (2, false);
    let lead = |mark: &str| format!("{NEW_PAGE}{mark}");
    assert_eq!(of(&lead(HIDDEN), "", "mark-pbb-a"), [vec![one], vec![two]]);
    assert_eq!(of(&lead(RUN_IN), "", "mark-pbb-b"), [vec![one, two]]);
    // A break of the second paragraph keeps the two apart, unless the
    // first is a run-in, which goes along.
    assert_eq!(
        of(HIDDEN, NEW_PAGE, "mark-pbb-c"),
        [vec![one, one], vec![one]]
    );
    assert_eq!(of(RUN_IN, NEW_PAGE, "mark-pbb-d"), [vec![one], vec![two]]);
}

#[test]
fn a_run_in_drops_the_page_break_that_ends_the_paragraph_above() {
    // `sonda465.py`; carrier L6-241, the captions after a page break.
    let of = |mark: &str, tag: &str| {
        let body = plain("top", "") + PAGE_BREAK + &plain("lead ", mark) + &plain("next", "");
        pages_of(&body, tag)
    };
    let (one, two) = ((1, false), (2, false));
    assert_eq!(of(RUN_IN, "mark-break-runin"), [vec![one, two]]);
    assert_eq!(of(HIDDEN, "mark-break-vanish"), [vec![one], vec![two]]);
}
