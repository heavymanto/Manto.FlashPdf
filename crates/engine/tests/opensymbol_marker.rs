// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the marker symbol-fallback law (L-OPENSYMBOL-MARKERFALLBACK,
//! G3 lotto 21, verbale `TMP\g3\wt-osmf\verbale-passo0.md`): a numbering
//! marker whose declared family is absent from every source (LastResort)
//! renders from the product's symbol face - OpenSymbol, the T31a bundle -
//! when its cmap carries every character of the level text. Measured on
//! the goldens (`TMP\g3\diag-c10` §5 + the passo-0 matrix): the 'Noto Sans
//! Symbols' bullets of L3-068/L4-076 embed EAAAAA+OpenSymbol in
//! LibreOffice while the ordinary cascade answers Carlito, with identical
//! x/y (zero flow impact - only the marker's ink and font).
//!
//! The law fires only on SYMBOL texts (at least one character, none of
//! them alphanumeric) and never over a resolvable family - the two
//! falsifications of the verbale:
//!
//! - the same level mutated to 'Arial' embeds ArialMT (the fallback
//!   belongs to the MISSING family, `TMP\g3\diag-c10` step5b);
//! - the TEXT markers of a missing family ("1.", 'Arial Bold' on
//!   L3-071/L4-105) keep the ordinary resolution: LibreOffice answers
//!   them with family matching, not the symbol fallback;
//! - a character OpenSymbol lacks (the L4-090 U+25FB, LibreOffice's
//!   system glyph fallback to YuGothicUI) keeps the ordinary resolution
//!   too - the chain past the bundle is a declared lacuna.
//!
//! Faces: Probe (the body), Carlito (the LastResort, carrying the bullet
//! like the real one), OpenSymbol (the bundle face, carrying the bullet,
//! the digits and the period like the real one - NOT U+25FB).

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The LastResort witness: family "Carlito" with the production shape
/// (upem 2048, hhea 1536/-512/452, the bullet and the decimal marker
/// glyphs mapped - no U+25FB, like the real face).
fn carlito_face() -> FaceSpec {
    let mut face = FaceSpec {
        family: "Carlito".to_string(),
        subfamily: "Regular".to_string(),
        units_per_em: 2048,
        hhea: (1536, -512, 452),
        glyphs: Vec::new(),
        kern_pairs: Vec::new(),
        inks: Vec::new(),
        postscript_name: None,
    };
    face = face.with_glyph('\u{25CF}', 1100);
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 1024);
    }
    face.with_glyph('.', 512)
}

/// The bundle's symbol face: family "OpenSymbol" with the production
/// metrics (upem 2048, hhea 1420/-442/307), the bullet, the digits and
/// the period mapped - the real cmap's answer for the law's domain. The
/// medium square U+25FB stays OFF the face (the real one lacks it too:
/// the L4-090 lacuna pin).
fn open_symbol_face() -> FaceSpec {
    let mut face = FaceSpec {
        family: "OpenSymbol".to_string(),
        subfamily: "Regular".to_string(),
        units_per_em: 2048,
        hhea: (1420, -442, 307),
        glyphs: Vec::new(),
        kern_pairs: Vec::new(),
        inks: Vec::new(),
        postscript_name: None,
    };
    face = face.with_glyph('\u{25CF}', 1200);
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 1024);
    }
    face.with_glyph('.', 512)
}

/// The fixture numbering: four bullet/decimal levels, all at left 720
/// hanging 360. numId 21 declares the missing symbol family (the law's
/// carrier), 22 the missing family on a TEXT marker, 23 a resolvable
/// family, 24 a character OpenSymbol lacks.
fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="21">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="●"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"<w:rPr><w:rFonts w:ascii="Noto Sans Symbols" w:hAnsi="Noto Sans Symbols"/></w:rPr>"#,
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="22">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"<w:rPr><w:rFonts w:ascii="Noto Sans Symbols" w:hAnsi="Noto Sans Symbols"/></w:rPr>"#,
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="23">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="●"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/></w:rPr>"#,
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="24">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="◻"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"<w:rPr><w:rFonts w:ascii="Noto Sans Symbols" w:hAnsi="Noto Sans Symbols"/></w:rPr>"#,
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:num w:numId="21"><w:abstractNumId w:val="21"/></w:num>"#,
            r#"<w:num w:numId="22"><w:abstractNumId w:val="22"/></w:num>"#,
            r#"<w:num w:numId="23"><w:abstractNumId w:val="23"/></w:num>"#,
            r#"<w:num w:numId="24"><w:abstractNumId w:val="24"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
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

fn numbered(num_id: u32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="{}"/></w:numPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        num_id, text,
    )
}

/// Composes `body` with the three fixture faces (Probe with the bullet,
/// Carlito, OpenSymbol).
fn compose(dir: &TempDir, body: String) -> engine::Composed {
    dir.write(
        "Probe.ttf",
        &ttf(&FaceSpec::probe().with_glyph('\u{25CF}', 400)),
    );
    dir.write("Carlito.ttf", &ttf(&carlito_face()));
    dir.write("OpenSymbol.ttf", &ttf(&open_symbol_face()));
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

/// The name of the render font behind a placed run.
fn run_font(composed: &engine::Composed, run: usize) -> &str {
    let line = &composed.document.pages[0].lines[0];
    &composed.document.fonts[line.runs[run].font].name
}

#[test]
fn symbol_marker_of_a_missing_family_renders_from_opensymbol() {
    // The law's carrier (the L3-068/L4-076 shape): the bullet level
    // declares 'Noto Sans Symbols', no source carries it - the marker
    // falls to the bundle's OpenSymbol, not the Carlito LastResort.
    let dir = TempDir::new("osmf-law");
    let composed = compose(&dir, numbered(21, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2, "the marker run precedes the text run");
    assert_eq!(
        run_font(&composed, 0),
        "OpenSymbol-Regular",
        "the missing-family symbol marker renders from the bundle face"
    );
    let bullet = glyph_id(&open_symbol_face(), '\u{25CF}').expect("the face maps the bullet");
    assert_eq!(
        line.runs[0]
            .glyphs
            .iter()
            .map(|glyph| glyph.id)
            .collect::<Vec<_>>(),
        vec![bullet],
        "the marker glyph is OpenSymbol's own"
    );
}

#[test]
fn text_marker_of_a_missing_family_keeps_the_ordinary_resolution() {
    // The scope falsification ('Arial Bold' -> ArialMT on L3-071/
    // L4-105): a TEXT marker ("1.") of a missing family keeps the
    // LastResort - LibreOffice answers those with family matching,
    // never the symbol fallback.
    let dir = TempDir::new("osmf-text");
    let composed = compose(&dir, numbered(22, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2, "the decimal marker precedes the text");
    assert_eq!(
        run_font(&composed, 0),
        "Carlito-Regular",
        "the text marker keeps the ordinary LastResort"
    );
}

#[test]
fn resolvable_family_wins_over_the_symbol_fallback() {
    // The step5b falsification pin: a resolvable family renders the
    // marker itself (the Arial mutant embeds ArialMT, no OpenSymbol).
    let dir = TempDir::new("osmf-resolvable");
    let composed = compose(&dir, numbered(23, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2, "the marker run precedes the text run");
    assert_eq!(
        run_font(&composed, 0),
        "Probe-Regular",
        "the declared family wins whenever it resolves"
    );
}

#[test]
fn a_char_opensymbol_lacks_keeps_the_ordinary_resolution() {
    // The L4-090 lacuna pin: U+25FB is off OpenSymbol's cmap (and off
    // Carlito's), so the law does not fire - LibreOffice walks its
    // SYSTEM glyph fallback (YuGothicUI) there, a chain past the
    // bundle this law does not model.
    let dir = TempDir::new("osmf-lacuna");
    let composed = compose(&dir, numbered(24, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2, "the marker run precedes the text run");
    assert_eq!(
        run_font(&composed, 0),
        "Carlito-Regular",
        "a character OpenSymbol lacks keeps the ordinary resolution"
    );
}
