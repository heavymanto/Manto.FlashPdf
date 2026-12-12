// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TAB-EOFL (G3 lotto 29, the workbook family `TMP\g3\workbook\
//! verbale.md` §8 + the parametric probes `TMP\g3\wt-ltabeofl\
//! probe_eofl.py` / `probe_eofl2.py`): a tab whose stop leaves the
//! following word no room SPEAKS THE LINE BREAK - LibreOffice breaks
//! the line BEFORE the tab, never cuts the word, and never narrows
//! the continuation thread.
//!
//! The measured law (LO 26.8.3.1, black-box on the L5-199 carrier
//! and its surgical variants):
//!
//! - the tab target T is the nearest stop ahead of the pen; when the
//!   post's first word does not fit in [T, filo] the line closes
//!   BEFORE the tab (the golden p14/p18: line 1 ends at 'affect',
//!   no 'c' at the 9360 stop);
//! - the tab RE-SERVES at the start of the next line from caporiga:
//!   the nearest stop ahead of the thread box left (the grid's 720 -
//!   the golden 'children' at x 92.8) and the post flows there with
//!   the FULL thread behind it (the wrap box of every line stays the
//!   filo);
//! - a re-served stop that STILL cannot host the first word drops
//!   the tab (the zero-advance degeneration of T18c - the declared
//!   probe d1: 'Know' flows at caporiga, x 56.8);
//! - a post whose first word FITS the remainder stays at the stop on
//!   the line (probe p1: the lone 'c' at x 524.8) - the frozen
//!   boundary this suite pins.
//!
//! The defect (the workbook's 94-vs-73 pages): the engine jumped to
//! the stop, emergency-cut the post's first character into the
//! 138-tw remainder and wrapped EVERY continuation line at
//! filo-minus-target - one to two characters per line, whole
//! sections spilling (the decisive mutation: all tabs to spaces
//! closes the count at 73 = 73 = 73).
//!
//! Fixture arithmetic: page 10938 tw, margins 720 -> the column is
//! [720, 10218] = 9498 tw (the L5-199 filo). The probe face advances
//! 110 tw per letter, 55 tw per space: the pre of twelve six-letter
//! words measures 8580 tw with its trailing space, so the pen at the
//! second tab sits at 720 + 8580 = 9300 tw -> the grid stop 9360,
//! remainder 138 tw. The post's first word 'zzzz' (440 tw) does not
//! fit; the whole post (1430 tw) fits from the re-served 720 stop.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// Twelve six-letter words with the trailing space: 8580 tw.
const PRE: &str = "aaaaaa bbbbbb cccccc dddddd eeeeee ffffff gggggg hhhhhh \
iiiiii jjjjjj kkkkkk llllll ";

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            // the workbook's Bodycopy shape (sezione 1.4): spacing
            // only, no indent, no stops - the default grid serves.
            r#"<w:style w:type="paragraph" w:styleId="Tabbody">"#,
            r#"<w:name w:val="Tab Body"/>"#,
            r#"<w:pPr><w:spacing w:after="120" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// Composes 'aa' TAB {PRE} TAB {post} under the given pPr. Returns
/// (text, first-run x) of every rendered line of page 1.
fn compose_lines(tag: &str, ppr: &str, post: &str) -> Vec<(String, i32)> {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = format!(
        concat!(
            r#"<w:p>{PPR}"#,
            r#"<w:r>{RPR}<w:t xml:space="preserve">aa</w:t></w:r>"#,
            r#"<w:r>{RPR}<w:tab/></w:r>"#,
            r#"<w:r>{RPR}<w:t xml:space="preserve">{PRE}</w:t></w:r>"#,
            r#"<w:r>{RPR}<w:tab/></w:r>"#,
            r#"<w:r>{RPR}<w:t xml:space="preserve">{POST}</w:t></w:r>"#,
            r#"</w:p>"#,
        ),
        PPR = ppr,
        RPR = RPR,
        PRE = PRE,
        POST = post,
    );
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    spec.page = (10938, 16838);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    if composed.document.pages.len() != 1 {
        for (pi, page) in composed.document.pages.iter().enumerate() {
            eprintln!(
                "page {pi}: {} lines: {:?}",
                page.lines.len(),
                page.lines
                    .iter()
                    .map(|l| l.runs.iter().map(|r| r.glyphs.len()).sum::<usize>())
                    .collect::<Vec<_>>()
            );
        }
    }
    assert_eq!(composed.document.pages.len(), 1);
    let fonts = &composed.document.fonts;
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| {
            let mut text = String::new();
            for run in &line.runs {
                for glyph in &run.glyphs {
                    text.push_str(
                        &fonts[run.font]
                            .to_unicode
                            .get(&glyph.id)
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
            }
            (text, line.runs.first().map_or(0, |run| run.x_tw.get()))
        })
        .collect()
}

#[test]
fn the_tab_at_the_filo_breaks_the_line_before_itself() {
    // The mover (the golden p14 ¶ 1.2a): line 1 closes at the pre's
    // ink ('llllll', no post character), the tab re-serves at the
    // 720 grid stop from caporiga and the whole post rides ONE line
    // there - the wrap box stays the filo.
    let lines = compose_lines(
        "eofl-grid",
        r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
        "zzzz yyyy xxxx",
    );
    assert_eq!(
        lines.len(),
        2,
        "the paragraph renders two lines (the spill signature was one \
         to two characters per line): {:?}",
        lines
    );
    let (first, _) = &lines[0];
    // Fixture note (pre-GREEN correction): the pre's trailing space
    // rides the placed glyph stream, so the comparison trims it.
    assert_eq!(
        first.trim_end(),
        format!("aa{}", PRE.trim_end()),
        "line 1 carries the pre whole"
    );
    assert!(!first.contains('z'), "no post character in line 1: {first:?}");
    let (second, x) = &lines[1];
    assert_eq!(second, "zzzz yyyy xxxx", "the post renders whole");
    assert_eq!(
        *x, 1440,
        "the re-served tab anchors the post at the first grid stop \
         (the margin 720 + the grid 720): {x}"
    );
}

#[test]
fn the_stylated_paragraph_takes_the_same_law() {
    // The sezione 1.4 shape (pStyle Bodycopy, after=120): the law is
    // the style's spacing alone - the tab machinery is identical.
    let lines = compose_lines(
        "eofl-style",
        r#"<w:pPr><w:pStyle w:val="Tabbody"/></w:pPr>"#,
        "zzzz yyyy xxxx",
    );
    assert_eq!(lines.len(), 2, "the stylated paragraph: {:?}", lines);
    assert_eq!(lines[0].0.trim_end(), format!("aa{}", PRE.trim_end()));
    assert_eq!(lines[1].0, "zzzz yyyy xxxx");
    assert_eq!(lines[1].1, 1440, "the re-served grid stop");
}

#[test]
fn the_declared_stop_that_still_cannot_host_the_word_drops_the_tab() {
    // Probe d1: a declared left stop at 9360 (the same geometry as
    // the grid case) re-serves to ITSELF from caporiga; the word
    // still does not fit the 138-tw remainder, so the tab degenerates
    // to zero advance and the post flows as an ordinary line at the
    // thread box (the +2 tw T22g origin bias).
    let lines = compose_lines(
        "eofl-decl",
        r#"<w:pPr><w:tabs><w:tab w:val="left" w:pos="9360"/></w:tabs></w:pPr>"#,
        "zzzz yyyy xxxx",
    );
    assert_eq!(lines.len(), 2, "the declared shape: {:?}", lines);
    assert_eq!(lines[0].0.trim_end(), format!("aa{}", PRE.trim_end()));
    assert!(!lines[0].0.contains('z'), "no post character in line 1");
    assert_eq!(lines[1].0, "zzzz yyyy xxxx");
    assert_eq!(
        lines[1].1, 722,
        "the degenerate re-serve flows the post at the thread origin"
    );
}

#[test]
fn the_word_that_fits_the_remainder_stays_at_the_stop() {
    // The boundary pin (probe p1, the lone 'c' at x 524.8): a post
    // whose first word fits the 138-tw remainder keeps the frozen
    // placement - the stop hosts it on the line, one line total.
    let lines = compose_lines(
        "eofl-fits",
        r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
        "z",
    );
    assert_eq!(lines.len(), 1, "the fitting post stays on line 1: {:?}", lines);
    // The pre's trailing space rides the stream before the anchored
    // 'z' (the RED run showed it: 'llllll z').
    assert_eq!(lines[0].0, format!("aa{} z", PRE.trim_end()));
}
