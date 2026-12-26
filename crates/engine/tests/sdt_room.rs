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

//! L-SDT-ROOM (G3, lotto 18): the `w:sdt` content-control boundary
//! breaks the blank-run merge of T30c. A whitespace-only run (spaces
//! and/or tabs) is metrics-exempt UNLESS it is BLOCKED by an sdt
//! boundary: the run sits inside a `w:sdt`, or an sdt edge (open or
//! close) lies between it and the next non-whitespace run of the
//! segment (or the paragraph end). A blocked blank contributes its
//! own ordinary R-02 metrics (hhea ascent+gap / hhea descent) exactly
//! like a text run, while its advance stays its own - box and width
//! are decoupled.
//!
//! The law is measured black-box on LibreOffice 26.2.6.3 headless
//! (dedicated profile, `TMP\g3\sdtroom\probe1-3`), extending the
//! eight matrices of the lotto-17 verbale (`TMP\g3\spacetab\`):
//! the raise scales with the blank's size exactly as (hhea+gap,
//! hhea descent) - +10.658/+2.75 per doubling on Calibri, and the
//! Times New Roman blank raises by ITS OWN metrics (probe 3 D1) -
//! and the geometry holds for blanks inside the sdt (B4/B5/B11,
//! the block-level sdt of F1), for empty sdts (G1, H1), for
//! tab-only runs (S4), while a plain text run between the blank
//! and the sdt kills the block (C1) and a blank at paragraph end
//! after the last sdt stays exempt (sdtsingle). Only the `w:sdt`
//! wrapper triggers: bookmark, proofErr and fldSimple do not
//! (matrix 8).
//!
//! Census (`TMP\g3\sdtroom\census.txt`): zero exposed documents in
//! the certified and laundered corpora; 18 in G3-244 (the driver is
//! L1-011 with its 33 sz-44 tab+space runs).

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

/// The questionnaire checkbox shape: one text run wrapped in an
/// inline `w:sdt` content control (the L1-011 `MS Mincho` box, the
/// Probe face standing in).
fn sdt_box(text: &str, sz: u32) -> String {
    format!(
        concat!(
            r#"<w:sdt><w:sdtPr><w:id w:val="1"/></w:sdtPr><w:sdtContent>"#,
            r#"<w:r><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="{}"/><w:szCs w:val="{}"/>"#,
            r#"</w:rPr><w:t>{}</w:t></w:r>"#,
            r#"</w:sdtContent></w:sdt>"#,
        ),
        sz, sz, text,
    )
}

const EMPTY_SDT: &str = r#"<w:sdt><w:sdtPr><w:id w:val="7"/></w:sdtPr><w:sdtContent/></w:sdt>"#;

fn fixture(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            paragraphs: Vec::new(),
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

/// The pitches of the three-line shape (H, coda, T): the Probe face
/// at 11 pt gives ascent 176 tw and descent 44 tw, so the plain
/// boundary pitch is 220 tw; a sz-44 blank that counts its metrics
/// raises the coda line to ascent 352 / descent 88 tw - the pitches
/// become 396 (44 + 352) and 264 (88 + 176).
fn pitches(dir: &TempDir, body: &str) -> (i32, i32) {
    let composed = fixture(dir, body);
    assert_eq!(composed.document.pages.len(), 1);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 3, "one line per paragraph");
    let pitch_in = page.lines[1].baseline_tw.get() - page.lines[0].baseline_tw.get();
    let pitch_out = page.lines[2].baseline_tw.get() - page.lines[1].baseline_tw.get();
    (pitch_in, pitch_out)
}

#[test]
fn the_blank_beside_an_sdt_boundary_counts_its_metrics() {
    // The L1-011 questionnaire shape: the sz-44 tab+space runs sit
    // between sdt-wrapped checkboxes, so each blank sees the next
    // sdt edge before any non-blank run - blocked, it counts its
    // own 22 pt box (the golden master's 26.9 pt line on the 13.4
    // pt body, probe 1 S1: 24.1 above / 16.2 below).
    let dir = TempDir::new("sdt-room-law");
    let body = format!(
        concat!(
            r#"<w:p>{}</w:p>"#,
            r#"<w:p>{}{}{}{}{}{}{}</w:p>"#,
            r#"<w:p>{}</w:p>"#,
        ),
        run("H", 22),
        run("Q", 22),
        tab_run(22),
        sdt_box("B", 22),
        tab_space_run(44),
        sdt_box("B", 22),
        tab_space_run(44),
        sdt_box("B", 22),
        run("T", 22),
    );
    let (pitch_in, pitch_out) = pitches(&dir, &body);
    assert_eq!(
        pitch_in, 396,
        "the coda line's ascent grows to the blank's 352 tw (D 44 + A 352): {pitch_in}"
    );
    assert_eq!(
        pitch_out, 264,
        "the coda line's descent grows to the blank's 88 tw (D 88 + A 176): {pitch_out}"
    );
}

#[test]
fn a_tab_only_blank_beside_the_boundary_counts() {
    // Probe 1 S4: a run of tabs ALONE at sz 44 between the sdt
    // boxes raises the line exactly like the tab+space shape - the
    // tab portion of a blocked whitespace run counts too.
    let dir = TempDir::new("sdt-room-tabonly");
    let body = format!(
        concat!(
            r#"<w:p>{}</w:p>"#,
            r#"<w:p>{}{}{}{}{}{}{}</w:p>"#,
            r#"<w:p>{}</w:p>"#,
        ),
        run("H", 22),
        run("Q", 22),
        tab_run(22),
        sdt_box("B", 22),
        tab_run(44),
        sdt_box("B", 22),
        tab_run(44),
        sdt_box("B", 22),
        run("T", 22),
    );
    let (pitch_in, pitch_out) = pitches(&dir, &body);
    assert_eq!(
        pitch_in, 396,
        "the tab-only blank counts its 352 tw ascent: {pitch_in}"
    );
    assert_eq!(
        pitch_out, 264,
        "the tab-only blank counts its 88 tw descent: {pitch_out}"
    );
}

#[test]
fn an_empty_sdt_after_the_blank_blocks() {
    // Probe 2 G1: an sdt with NO content still carries its edges -
    // a blank followed by an empty sdt at the paragraph end is
    // blocked (the marker flushes at the paragraph close).
    let dir = TempDir::new("sdt-room-empty");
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
        EMPTY_SDT,
        run("T", 22),
    );
    let (pitch_in, pitch_out) = pitches(&dir, &body);
    assert_eq!(
        pitch_in, 396,
        "the blank before the trailing empty sdt counts (G1): {pitch_in}"
    );
    assert_eq!(
        pitch_out, 264,
        "the blank before the trailing empty sdt counts (G1): {pitch_out}"
    );
}

#[test]
fn a_blank_before_plain_text_stays_exempt() {
    // Probe 2 C1: a PLAIN text run between the blank and the sdt
    // unblocks the merge - the scan stops at the first non-blank
    // run, and the boundary beyond it does not matter.
    let dir = TempDir::new("sdt-room-c1");
    let body = format!(
        concat!(
            r#"<w:p>{}</w:p>"#,
            r#"<w:p>{}{}{}{}{}</w:p>"#,
            r#"<w:p>{}</w:p>"#,
        ),
        run("H", 22),
        run("Q", 22),
        tab_run(22),
        tab_space_run(44),
        run("AB", 22),
        sdt_box("B", 22),
        run("T", 22),
    );
    let (pitch_in, pitch_out) = pitches(&dir, &body);
    assert_eq!(
        pitch_in, 220,
        "a plain text run between the blank and the sdt keeps the merge (C1): {pitch_in}"
    );
    assert_eq!(
        pitch_out, 220,
        "the descent stays plain too (C1): {pitch_out}"
    );
}

#[test]
fn a_blank_after_an_sdt_and_before_plain_text_stays_exempt() {
    // Probe 2 C2 (the sdtsingle geometry minus the all-exempt
    // fallback, a declared pre-existing lacuna): a blank whose LEFT
    // neighbour is the sdt and whose right neighbour is plain text
    // stays merged - only an edge BETWEEN the blank and the next
    // non-blank run blocks, never the one before it.
    let dir = TempDir::new("sdt-room-tail");
    let body = format!(
        concat!(
            r#"<w:p>{}</w:p>"#,
            r#"<w:p>{}{}{}{}</w:p>"#,
            r#"<w:p>{}</w:p>"#,
        ),
        run("H", 22),
        run("Q", 22),
        tab_run(22),
        sdt_box("B", 22),
        tab_space_run(44) + &run("AB", 22),
        run("T", 22),
    );
    let (pitch_in, pitch_out) = pitches(&dir, &body);
    assert_eq!(
        pitch_in, 220,
        "the blank between the sdt and plain text stays merged (C2): {pitch_in}"
    );
    assert_eq!(pitch_out, 220, "the descent stays plain too: {pitch_out}");
}

#[test]
fn the_sdt_raise_keeps_the_space_advance() {
    // The decoupling (matrix 5): the sdt boundaries move NO pen -
    // with the SAME coda structure (Q, tab, B, ts44, B, ts44, B)
    // wrapped and unwrapped, every placed run keeps its x and its
    // glyph advances: the blank's own 110 tw space advance rides
    // identically.
    let dir = TempDir::new("sdt-room-advance");
    let coda_runs = |boxed: bool| {
        let b = |text: &str| {
            if boxed {
                sdt_box(text, 22)
            } else {
                run(text, 22)
            }
        };
        format!(
            concat!(r#"{}{}{}{}{}{}{}"#,),
            run("Q", 22),
            tab_run(22),
            b("B"),
            tab_space_run(44),
            b("B"),
            tab_space_run(44),
            b("B"),
        )
    };
    let body = |coda: String| {
        format!(
            concat!(r#"<w:p>{}</w:p>"#, r#"<w:p>{}</w:p>"#, r#"<w:p>{}</w:p>"#,),
            run("H", 22),
            coda,
            run("T", 22),
        )
    };
    let plain = fixture(&dir, &body(coda_runs(false)));
    let sdt = fixture(&dir, &body(coda_runs(true)));
    let placed = |composed: &engine::Composed| -> Vec<String> {
        composed.document.pages[0].lines[1]
            .runs
            .iter()
            .map(|placed| {
                format!(
                    "{}|{}|{:?}",
                    placed.x_tw.get(),
                    placed.size_pt,
                    placed
                        .glyphs
                        .iter()
                        .map(|glyph| (glyph.id, (glyph.advance_pt * 1000.0).round()))
                        .collect::<Vec<_>>()
                )
            })
            .collect()
    };
    assert_eq!(
        placed(&plain),
        placed(&sdt),
        "the sdt wrappers move no pen and change no advance"
    );
    assert_eq!(
        placed(&sdt).len(),
        6,
        "Q, the three checkbox runs and the two spaces (L-INNERSPACE)"
    );
}
