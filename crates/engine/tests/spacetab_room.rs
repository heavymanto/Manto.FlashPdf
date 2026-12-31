// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License, version 3, for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-SPACETAB-ROOM (G3, lotto 17, 11 Dec 2026): the law as briefed -
//! "a run with tab+spaces at a big size contributes its metrics to
//! the line box" - is FALSIFIED at the boundary, and this suite pins
//! the measured parity so the wrong law cannot be implemented
//! silently.
//!
//! The probe matrix (`TMP\g3\spacetab\matrix*\`, LibreOffice 26.2.6.3
//! headless with a dedicated profile, black-box): on the L1-011
//! questionnaire coda shape a sz-44 `tab + space` run does NOT raise
//! the line box in the golden master (13.5 pt pitch, exactly the
//! plain body pitch) - not with the spaces alone, not with the tab
//! alone, not with tab+spaces, at any position before or after the
//! stop. The width DOES stay at the run's own size (the 22 pt space
//! advances 5.1 pt): the box contribution is decoupled from the
//! advance.
//!
//! The only context where LibreOffice raises the box is when the runs
//! BETWEEN the tab+space runs sit inside `w:sdt` content controls
//! (17.4 pt): the wrapper blocks the blank-portion merge (a bookmark,
//! a proofErr and a fldSimple do NOT trigger it - matrix 8). That
//! boundary is stripped transparently by the parser (law L-SDT,
//! `docx-model::parser::sdt`), so the raise cannot be reproduced from
//! the shaper's seat: the successor law L-SDT-ROOM needs the parser
//! to record the boundary and the composition to thread it (see the
//! verbale in `TMP\g3\spacetab\`).
//!
//! This pin freezes the parity cell: the tab post `[sz-44 space, E]`
//! keeps the plain 11 pt box (the space rides, T30c) while the space
//! keeps its own 22 pt advance. The 64 plain spacetab runs of the G3
//! census (16 documents, zero in the certified and laundered corpora)
//! sit exactly on this cell.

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

fn run(text: &str, sz: u32) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="{}"/><w:szCs w:val="{}"/>"#,
            r#"</w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
        ),
        sz, sz, text,
    )
}

fn tab_run(sz: u32) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="{}"/><w:szCs w:val="{}"/>"#,
            r#"</w:rPr><w:tab/></w:r>"#,
        ),
        sz, sz,
    )
}

/// The L1-011 coda run verbatim: ONE run carrying a tab and a single
/// space at sz 44 (22 pt on the 11 pt body).
fn tab_space_run(sz: u32) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="{}"/><w:szCs w:val="{}"/>"#,
            r#"</w:rPr><w:tab/><w:t xml:space="preserve"> </w:t></w:r>"#,
        ),
        sz, sz,
    )
}

fn fixture(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            paragraphs: Vec::new(),
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            ..DocxSpec::a4(&[]).with_half_inch_tabs()
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn a_big_tab_space_run_rides_the_line_box() {
    // The falsification cell of the briefed law: a sz-44 tab+space
    // run in a tab post with a text neighbour keeps the PLAIN line
    // box. The Probe face at 11 pt: ascent 176 tw, descent 44 tw -
    // the boundary pitch round_twips(D + A) = 220 tw when the space
    // rides (the golden master's 13.5 pt cell). A wrong law that
    // counts the run's metrics moves the pitches to 396/264 and this
    // pin goes red.
    let dir = TempDir::new("spacetab-room");
    let body = format!(
        concat!(
            r#"<w:p>{}</w:p>"#,
            r#"<w:p>{}{}{}{}</w:p>"#,
            r#"<w:p>{}</w:p>"#,
        ),
        run("H", 22),
        run("Q", 22),
        tab_run(22),
        tab_space_run(44),
        run("E", 22),
        run("T", 22),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(composed.document.pages.len(), 1);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 3, "one line per paragraph");
    let pitch_in = page.lines[1].baseline_tw.get() - page.lines[0].baseline_tw.get();
    assert_eq!(
        pitch_in, 220,
        "the coda line's ascent stays the plain 176 tw (D 44 + A 176): {pitch_in}"
    );
    let pitch_out = page.lines[2].baseline_tw.get() - page.lines[1].baseline_tw.get();
    assert_eq!(
        pitch_out, 220,
        "the coda line's descent stays the plain 44 tw (D 44 + A 176): {pitch_out}"
    );
    // The decoupling: the space KEEPS its own 22 pt advance (250
    // units of 1000 at 22 pt = 110 tw). Two tabs run before it (the
    // plain one and the coda run's own), so the E lands at the
    // SECOND default stop (the margin 720 + 2 x 720) plus the space.
    // The space itself draws at the stop (L-INNERSPACE).
    let runs = &page.lines[1].runs;
    let e_run = runs.last().expect("the post run after the stop");
    assert_eq!(runs[runs.len() - 2].x_tw.get(), 722 + 720 + 720);
    assert_eq!(
        e_run.x_tw.get(),
        722 + 720 + 720 + 110,
        "the sz-44 space advances its own width past the stop: {}",
        e_run.x_tw.get()
    );
}
