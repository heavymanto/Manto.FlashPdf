// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the symbol run character (DOCX-NEW campaign, causa
//! 8 MINORI - law L-SYM): a `w:sym` renders as its hex `w:char`
//! value verbatim - one Unicode codepoint, private use for the
//! F0xx range the corpus carries - shaped by the declared `w:font`
//! family at the run's own resolved size. Measured on the golden
//! masters (`TMP\docx-new\passo0_c8_sym_golden.py`): L3-112
//! `char="F0BC" font="Symbol"` renders U+F0BC in SymbolMT, L5-128
//! `char="F0D8" font="Wingdings"` renders U+F0D8 in
//! Wingdings-Regular, the pdftotext channel reads the private-use
//! scalar in both. Census (`passo0_c8_sym.py`): 17 DOCX-NEW
//! carriers (Symbol, Wingdings, Wingdings 2, Arial), zero in the
//! certified corpora.
//!
//! RED stage: today `w:sym` falls in the generic run-content skip
//! and reports the honest `Other(w:sym)` reason; nothing renders.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The declared symbol family: family "Symbol", mapping the
/// private-use bullet U+F0B7 at 600 units.
fn symbol_face() -> FaceSpec {
    FaceSpec {
        family: "Symbol".to_string(),
        subfamily: "Regular".to_string(),
        units_per_em: 1000,
        hhea: (800, -200, 0),
        glyphs: Vec::new(),
        kern_pairs: Vec::new(),
        inks: Vec::new(),
        // The REAL face the fixture mimics: the system symbol.ttf
        // declares nameID 6 "SymbolMT", as the golden LO PDFs emit.
        postscript_name: Some("SymbolMT".to_string()),
    }
    .with_glyph('\u{F0B7}', 600)
}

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
    dir.write("Symbol.ttf", &ttf(&symbol_face()));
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

/// The glyph ids of every run of the first line, in order.
fn line_ids(composed: &engine::Composed) -> Vec<u16> {
    composed.document.pages[0].lines[0]
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.id))
        .collect()
}

#[test]
fn sym_renders_the_declared_font_glyph() {
    let dir = TempDir::new("sym-direct");
    let body = concat!(
        r#"<w:p><w:r><w:rPr><w:sz w:val="36"/></w:rPr>"#,
        r#"<w:sym w:font="Symbol" w:char="F0B7"/></w:r></w:p>"#,
    );
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "sym is modeled, no reason: {composed:?}"
    );
    let expected = glyph_id(&symbol_face(), '\u{F0B7}').expect("the fixture maps the bullet");
    assert_eq!(line_ids(&composed), vec![expected]);
    // The run's own size shapes the glyph (the golden scales the
    // symbol with the carrying run's w:sz).
    assert_eq!(composed.document.pages[0].lines[0].runs[0].size_pt, 18.0);
}

#[test]
fn sym_flows_with_the_run_text() {
    // The symbol is a text chunk of its own: it keeps its place
    // between the surrounding text chunks and shapes with the
    // declared family, not the run's.
    let dir = TempDir::new("sym-mixed");
    let body = concat!(
        r#"<w:p><w:r><w:t>a</w:t></w:r>"#,
        r#"<w:r><w:sym w:font="Symbol" w:char="F0B7"/></w:r>"#,
        r#"<w:r><w:t>b</w:t></w:r></w:p>"#,
    );
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "sym is modeled, no reason: {composed:?}"
    );
    let probe = FaceSpec::probe();
    let expected = vec![
        glyph_id(&probe, 'a').expect("maps a"),
        glyph_id(&symbol_face(), '\u{F0B7}').expect("maps the bullet"),
        glyph_id(&probe, 'b').expect("maps b"),
    ];
    assert_eq!(line_ids(&composed), expected);
}

#[test]
fn malformed_sym_keeps_the_honest_reason() {
    // No `w:char`: the element cannot name a codepoint, the honest
    // generic reason stands.
    let dir = TempDir::new("sym-malformed");
    let body = concat!(r#"<w:p><w:r><w:sym w:font="Symbol"/></w:r></w:p>"#,);
    let composed = compose(&dir, body);
    assert!(
        matches!(composed.decision, FallbackDecision::Fallback(_)),
        "the malformed sym stays honest: {composed:?}"
    );
}
