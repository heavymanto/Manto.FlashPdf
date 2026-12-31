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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-JTAB (G3 campaign, law candidate of `TMP\g3\diag-wrap\verbale.md`
//! group 7, confirmed on the corpus): a JUSTIFIED paragraph whose line
//! carries a tab keeps the E-rule stretch in LibreOffice - the esr06
//! author blocks («N)» + tab + wrapping affiliation, jc=both in the
//! CORPO style or direct): LO justifies the post's first line to the
//! right margin (x1 = 527.2/527.3 with stretched gaps) while our tab
//! path exempted the whole anchored line from the justify law
//! (`place_line_legacy`: "the anchored span ... never stretches", the
//! MarkerRun precedent) - the line ends ~100 pt short of the margin.
//!
//! The law: the anchored line participates in the T22g integer e-rule
//! with the TAB JUMP subtracted from the budget - the anchor partitions
//! the line into segments and each segment's gaps stretch against its
//! own room (the post's segment spans [anchor, box right]). The
//! pre-tab text keeps its natural advances when it carries no space
//! (every measured instance: the «N)» labels).
//!
//! L-LASTTAB (`sonda678.py`): only the spaces behind the last tab share
//! the room, and none when that tab is a right or a centre one.
//!
//! Fixture arithmetic: page 5000 tw, margins 720 -> the column is
//! [720, 4280] = 3560 tw = 178.0 pt. The paragraph is jc=both with
//! pre 'aa' (11 pt, pen 940 tw), an undeclared tab (the T30e default
//! grid: the next left stop at 1440 tw) and a post of five 33 pt
//! words: the first line fits four (140.25 pt <= 142 pt available
//! from the stop), wraps 4 + 1. The e-rule: jump = 720 - 220 = 500 tw,
//! N = 220 + 2805 = 3025 tw, ng = 3 -> e = (3560 + 1 - 3025 - 500)/3
//! = 12 tw per gap, split half to the letter and half to the space
//! (e_s = 6): every space of the first line advances
//! 2.75 + 0.30 = 3.05 pt and the line ends at 4281 tw - the box right
//! (the e-rule's +1 tolerance).

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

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

/// Composes the esr06-shaped paragraph: 'aa' TAB 'wwwwww ' x 5, jc=
/// both, no declared stops (the T30e default grid). Returns the
/// paragraph's placed lines.
fn compose_lines(dir: &TempDir) -> Vec<Vec<pdf_out::PlacedRun>> {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"<w:jc w:val="both"/></w:pPr>"#,
            r#"<w:r>{RPR}<w:t xml:space="preserve">aa</w:t></w:r>"#,
            r#"<w:r>{RPR}<w:tab/></w:r>"#,
            r#"<w:r>{RPR}<w:t xml:space="preserve">aaaaaa bbbbbb cccccc dddddd eeeeee</w:t></w:r>"#,
            r#"</w:p>"#
        ),
        RPR = RPR
    );
    let mut spec = DocxSpec::a4(&[])
        .with_half_inch_tabs()
        .with_extra_body(&body)
        .with_styles(&styles());
    spec = spec.with_narrow_page(5000);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(composed.document.pages.len(), 1);
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.runs.clone())
        .collect()
}

#[test]
fn justified_tab_line_stretches_to_the_margin() {
    // The first line carries the tab anchor: the post's four words
    // break at 140.25 pt from the 1440 tw stop and the e-rule must
    // stretch the three spaces so the line reaches the box right
    // (4280 tw) - LibreOffice's justified esr06 author lines. The
    // pre-tab path left the line natural (right edge 212.25 pt,
    // spaces at the natural 2.75 pt).
    let dir = TempDir::new("jtab-core");
    let lines = compose_lines(&dir);
    assert_eq!(lines.len(), 2, "the post wraps 4 + 1 words");
    let first = &lines[0];
    // The pre 'aa' and the anchored post: two runs on the first line.
    assert_eq!(first.len(), 2, "the pre run and the anchored post run");
    assert_eq!(first[0].x_tw.get(), 722, "the pre starts at the column");
    assert_eq!(
        first[1].x_tw.get(),
        1442,
        "the post anchors at the grid stop"
    );
    // The three spaces of the first line carry the stretch (the
    // probe letters advance 5.5 pt, the spaces 2.75 natural).
    let spaces: Vec<&pdf_out::PlacedGlyph> = first[1]
        .glyphs
        .iter()
        .filter(|g| g.advance_pt < 5.0)
        .collect();
    assert_eq!(spaces.len(), 3, "three spaces in the four-word line");
    // The e-rule splits each gap's 12 tw between the letter before
    // the space (e_l) and the space (e_s = 6): every space advances
    // 2.75 + 0.30 pt.
    assert!(
        spaces.iter().all(|g| (g.advance_pt - 3.05).abs() < 0.02),
        "every space advances the stretched 2.75 + 0.30 pt (got {:?})",
        spaces.iter().map(|g| g.advance_pt).collect::<Vec<_>>()
    );
    // The line reaches the box right within the e-rule's +1 tw.
    let width_pt: f64 = first[1].glyphs.iter().map(|g| g.advance_pt).sum();
    let right = first[1].x_tw.get() as f64 + width_pt * 20.0;
    assert!(
        (right - 4280.0).abs() <= 1.5,
        "the stretched line ends at the box right (got {right})"
    );
    // The continuation keeps the plain law (it carries no anchor):
    // natural spaces, one word, the T22g +2 tw biased origin.
    let second = &lines[1];
    assert_eq!(second.len(), 1);
    assert_eq!(
        second[0].x_tw.get(),
        722,
        "the wrapped line resumes the thread (+2 tw bias)"
    );
    assert_eq!(second[0].glyphs.len(), 6, "one word");
}

#[test]
fn last_tab_line_of_a_single_line_paragraph_stays_natural() {
    // The exemption: a justified tab paragraph that does NOT wrap is
    // the paragraph's last line - no stretch (LibreOffice's last-line
    // law; the esr06 «4)» line renders natural in both engines).
    let dir = TempDir::new("jtab-last");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"<w:jc w:val="both"/></w:pPr>"#,
            r#"<w:r>{RPR}<w:t xml:space="preserve">aa</w:t></w:r>"#,
            r#"<w:r>{RPR}<w:tab/></w:r>"#,
            r#"<w:r>{RPR}<w:t xml:space="preserve">aaaaaa bbbbbb</w:t></w:r>"#,
            r#"</w:p>"#
        ),
        RPR = RPR
    );
    let mut spec = DocxSpec::a4(&[])
        .with_half_inch_tabs()
        .with_extra_body(&body)
        .with_styles(&styles());
    spec = spec.with_narrow_page(5000);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 1, "the short post stays on one line");
    let runs = &lines[0].runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[1].x_tw.get(), 1442, "the post anchors at the stop");
    let spaces: Vec<f64> = runs[1]
        .glyphs
        .iter()
        .map(|g| g.advance_pt)
        .filter(|a| *a < 5.0)
        .collect();
    assert_eq!(spaces.len(), 1);
    assert!(
        (spaces[0] - 2.75).abs() < 1e-9,
        "the last line keeps the natural space (got {})",
        spaces[0]
    );
}

/// The runs of the first line of a justified paragraph: `ppr`, then `texts`
/// parted by tabs, then a manual break.
fn first_line(tag: &str, ppr: &str, texts: &[&str]) -> Vec<pdf_out::PlacedRun> {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let tab = format!("<w:r>{RPR}<w:tab/></w:r>");
    let run = |text: &&str| format!(r#"<w:r>{RPR}<w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let content = texts.iter().map(run).collect::<Vec<_>>().join(&tab);
    let body = format!(
        r#"<w:p><w:pPr>{ppr}<w:jc w:val="both"/></w:pPr>{content}<w:r><w:br/><w:t>aa</w:t></w:r></w:p>"#
    );
    let spec = DocxSpec::a4(&[])
        .with_half_inch_tabs()
        .with_extra_body(&body)
        .with_styles(&styles())
        .with_narrow_page(5000);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0].lines[0].runs.clone()
}

fn width(run: &pdf_out::PlacedRun) -> f64 {
    run.glyphs.iter().map(|glyph| glyph.advance_pt).sum()
}

#[test]
fn the_spaces_before_the_last_tab_take_no_share() {
    let runs = first_line("jtab-spaces", "", &["a a", "a a", "a a a"]);
    assert_eq!(runs.len(), 3);
    // Two letters and a space, at their natural width.
    for run in &runs[..2] {
        assert!((width(run) - 13.75).abs() < 0.11, "got {}", width(run));
    }
    let end = f64::from(runs[2].x_tw.get()) + width(&runs[2]) * 20.0;
    assert!((end - 4280.0).abs() < 12.0, "got {end}");
}

#[test]
fn a_right_or_centre_tab_leaves_the_line_natural() {
    for (tag, value, position) in [
        ("jtab-right", "right", 2400),
        ("jtab-centre", "center", 2400),
    ] {
        let stop = format!(r#"<w:tabs><w:tab w:val="{value}" w:pos="{position}"/></w:tabs>"#);
        for run in first_line(tag, &stop, &["a a", "a a"]) {
            assert!(
                (width(&run) - 13.75).abs() < 0.11,
                "{value}: {}",
                width(&run)
            );
        }
    }
}
