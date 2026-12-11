// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If you did not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the none-level reset (G3, law L-NONE-RESET): a
//! paragraph of a `w:numFmt=none` level participates in the counter
//! machinery EXACTLY like a counting paragraph - it advances its own
//! counter (use-then-increment, unobservable through rendering: a
//! `%N` reference to a none level renders empty in LibreOffice) and
//! resets EVERY deeper level of its resolved abstract - while its
//! marker stays the literal lvlText with the placeholders dropped
//! (law L-NONE-FMT). A deeper level, none included, never resets a
//! shallower one.
//!
//! Black-box evidence (`TMP\g3\nonereset\`, LibreOffice 26.2.6.3
//! headless + the L4-105 golden): probe nr1 (the letters (a)(b)
//! restart at (a) after a none paragraph; the control nr1ctl proves
//! the two-counter baseline "5."/"5.1" -> "6."/"6.1"), nr2 (a deeper
//! none does not reset the shallower counting "3."), nr3 (the reset
//! crosses numIds of one abstract), nr4 (a none level with a VISIBLE
//! literal lvlText still resets), and the golden L4-105 (the
//! DefLevel2 letters restart at every DefinedTerms term: LO (a)..(i)
//! (a).., ours continued (j)..(z)(aa)(ab) - `markers_seq.py`).
//!
//! Census: cert-78 and laundered-50 carry ZERO pairs (byte gate and
//! campaign immune by construction); G3-244 carries ONE mover,
//! L4-105 (77+77 none paragraphs, 47 letters, 2 romans on abstract
//! 14).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The marker face: the probe letters plus the digits, the period and
/// the parentheses, so every marker text of the fixtures ("(a)",
/// "S.", "1.") shapes on the fixture itself.
fn marker_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    face.with_glyph('.', 250)
        .with_glyph('(', 250)
        .with_glyph(')', 250)
}

/// The fixture numbering, mirroring the probe topologies:
/// - abstract 30: lvl 0 `none` (EMPTY lvlText) over lvl 1
///   lowerLetter "(%2)" - the nr1/L4-105 shape;
/// - abstract 31: lvl 0 `none` with a VISIBLE lvlText "S%1." over
///   lvl 1 lowerLetter "(%2)" - the nr4 shape;
/// - abstract 32: lvl 0 decimal "%1." under lvl 1 `none` - the nr2
///   shape;
/// - abstract 33: lvl 0 `none` over lvl 1 lowerLetter, plus a BULLET
///   lvl 2 - the defensive pin that only the none (not the bullet)
///   participates;
/// - abstract 40: lvl 0 `none` over lvl 1 lowerLetter, reached by
///   TWO numIds (36 direct and 37) - the nr3 cross-numId shape.
fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="30">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="none"/>"#,
            r#"<w:lvlText w:val=""/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/>"#,
            r#"<w:lvlText w:val="(%2)"/>"#,
            r#"<w:pPr><w:ind w:left="1440" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="31">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="none"/>"#,
            r#"<w:lvlText w:val="S%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/>"#,
            r#"<w:lvlText w:val="(%2)"/>"#,
            r#"<w:pPr><w:ind w:left="1440" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="32">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="none"/>"#,
            r#"<w:lvlText w:val=""/>"#,
            r#"<w:pPr><w:ind w:left="1440" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="33">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="none"/>"#,
            r#"<w:lvlText w:val=""/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/>"#,
            r#"<w:lvlText w:val="(%2)"/>"#,
            r#"<w:pPr><w:ind w:left="1440" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="2"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="o"/>"#,
            r#"<w:pPr><w:ind w:left="2160" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="40">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="none"/>"#,
            r#"<w:lvlText w:val=""/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/>"#,
            r#"<w:lvlText w:val="(%2)"/>"#,
            r#"<w:pPr><w:ind w:left="1440" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="30"><w:abstractNumId w:val="30"/></w:num>"#,
            r#"<w:num w:numId="31"><w:abstractNumId w:val="31"/></w:num>"#,
            r#"<w:num w:numId="32"><w:abstractNumId w:val="32"/></w:num>"#,
            r#"<w:num w:numId="33"><w:abstractNumId w:val="33"/></w:num>"#,
            r#"<w:num w:numId="36"><w:abstractNumId w:val="40"/></w:num>"#,
            r#"<w:num w:numId="37"><w:abstractNumId w:val="40"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
}

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:styles xmlns:w="{}">"#,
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

fn numbered(num_id: u32, ilvl: u32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{}"/><w:numId w:val="{}"/></w:numPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        ilvl, num_id, text,
    )
}

fn compose(dir: &TempDir, body: String) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&marker_face()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(&body)
                .with_styles(&styles())
                .with_numbering(&numbering()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The glyph ids of the first run of `line`, in order.
fn first_run_ids(line: &pdf_out::RenderLine) -> Vec<u16> {
    line.runs[0].glyphs.iter().map(|glyph| glyph.id).collect()
}

fn ids(face: &FaceSpec, text: &str) -> Vec<u16> {
    text.chars()
        .map(|c| glyph_id(face, c).unwrap_or_else(|| panic!("the face maps {c:?}")))
        .collect()
}

#[test]
fn a_none_level_resets_the_deeper_letters() {
    // The law's core, the L4-105 golden shape (probe nr1): term
    // (none, EMPTY lvlText - no marker run on the line), two letter
    // paragraphs "(a)" "(b)", another term, then a letter paragraph
    // - which restarts at "(a)", NOT "(c)".
    let dir = TempDir::new("none-reset");
    let body = numbered(30, 0, "Term")
        + &numbered(30, 1, "Alpha")
        + &numbered(30, 1, "Beta")
        + &numbered(30, 0, "Term")
        + &numbered(30, 1, "Gamma");
    let composed = compose(&dir, body);
    let face = marker_face();
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 5);
    // The none paragraphs render NO marker: one run (the text) only.
    assert_eq!(lines[0].runs.len(), 1, "the none level shows no marker");
    assert_eq!(lines[3].runs.len(), 1, "the none level shows no marker");
    assert_eq!(first_run_ids(&lines[1]), ids(&face, "(a)"));
    assert_eq!(first_run_ids(&lines[2]), ids(&face, "(b)"));
    assert_eq!(
        first_run_ids(&lines[4]),
        ids(&face, "(a)"),
        "the none paragraph resets the deeper letters (L-NONE-RESET)"
    );
}

#[test]
fn a_deeper_none_level_never_resets_the_shallower_counter() {
    // Probe nr2: two counting paragraphs ("1." "2."), a none
    // paragraph at the DEEPER level 1, then a counting paragraph -
    // which continues at "3.", never restarting at "1.".
    let dir = TempDir::new("none-deep");
    let body = numbered(32, 0, "Alpha")
        + &numbered(32, 0, "Beta")
        + &numbered(32, 1, "NoneDeep")
        + &numbered(32, 0, "Gamma");
    let composed = compose(&dir, body);
    let face = marker_face();
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 4);
    assert_eq!(first_run_ids(&lines[0]), ids(&face, "1."));
    assert_eq!(first_run_ids(&lines[1]), ids(&face, "2."));
    assert_eq!(lines[2].runs.len(), 1, "the none level shows no marker");
    assert_eq!(
        first_run_ids(&lines[3]),
        ids(&face, "3."),
        "a deeper none never resets the shallower counter"
    );
}

#[test]
fn the_reset_crosses_the_numids_of_one_abstract() {
    // Probe nr3 / the L4-105 topology: the none paragraph travels on
    // numId 36 while the letters travel on numId 37 - both resolve to
    // abstract 40, and the shared counter table (L-SHAREDCOUNTER)
    // carries the reset across the numId boundary.
    let dir = TempDir::new("none-cross");
    let body = numbered(36, 0, "Term")
        + &numbered(37, 1, "Alpha")
        + &numbered(37, 1, "Beta")
        + &numbered(36, 0, "Term")
        + &numbered(37, 1, "Gamma");
    let composed = compose(&dir, body);
    let face = marker_face();
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 5);
    assert_eq!(first_run_ids(&lines[1]), ids(&face, "(a)"));
    assert_eq!(first_run_ids(&lines[2]), ids(&face, "(b)"));
    assert_eq!(
        first_run_ids(&lines[4]),
        ids(&face, "(a)"),
        "the reset lives on the shared abstract, crossing numIds"
    );
}

#[test]
fn a_none_level_with_a_visible_lvl_text_still_resets() {
    // Probe nr4: a none level whose lvlText is VISIBLE ("S%1." ->
    // the literal "S." with the placeholder dropped, law L-NONE-FMT)
    // still resets the deeper letters.
    let dir = TempDir::new("none-visible");
    let body = numbered(31, 0, "Term")
        + &numbered(31, 1, "Alpha")
        + &numbered(31, 1, "Beta")
        + &numbered(31, 0, "Term")
        + &numbered(31, 1, "Gamma");
    let composed = compose(&dir, body);
    let face = marker_face();
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 5);
    assert_eq!(first_run_ids(&lines[0]), ids(&face, "S."));
    assert_eq!(first_run_ids(&lines[1]), ids(&face, "(a)"));
    assert_eq!(first_run_ids(&lines[2]), ids(&face, "(b)"));
    assert_eq!(
        first_run_ids(&lines[4]),
        ids(&face, "(a)"),
        "a visible literal lvlText does not defuse the reset"
    );
}

#[test]
fn a_bullet_level_does_not_reset_the_deeper_letters() {
    // The defensive pin (T16c/L-LETTERMARK semantics unchanged): a
    // BULLET paragraph does not participate in the counter machinery
    // - the letters after it CONTINUE "(c)", never restarting. The
    // L-NONE-RESET GREEN must extend the reset to the none format
    // only, never to the bullet.
    let dir = TempDir::new("bullet-no-reset");
    let body = numbered(33, 1, "Alpha")
        + &numbered(33, 1, "Beta")
        + &numbered(33, 2, "BulletPara")
        + &numbered(33, 1, "Gamma");
    let composed = compose(&dir, body);
    let face = marker_face();
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 4);
    assert_eq!(first_run_ids(&lines[0]), ids(&face, "(a)"));
    assert_eq!(first_run_ids(&lines[1]), ids(&face, "(b)"));
    assert_eq!(
        first_run_ids(&lines[3]),
        ids(&face, "(c)"),
        "the bullet keeps its non-counter semantics"
    );
}
