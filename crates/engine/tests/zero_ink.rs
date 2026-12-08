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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 end-to-end test of the zero-ink font law (G3 campaign, law
//! L-ZEROINK, `TMP\g3\diag-geom\verbale.md` LEGGE 2): a font used
//! ONLY by runs that draw no glyphs - the lone-space runs Word
//! writes between rsid chunks, resolving the docDefaults face while
//! the letters around them carry an explicit family - never joins
//! the page resources, and the space glyph U+0020 never emits as a
//! text op. LibreOffice follows both halves on every measured
//! document; we register the face always (18 documents carry a
//! phantom font with ZERO text-ops - e.g. L4-125's /F2 Calibri on
//! 18 pages - the "FONT solo" group that keeps 9 documents out of
//! class B) and sometimes emit the lone space (L5-197: one Calibri
//! space at y=408.8; L1-009: one TNR space at y=339.2, no LO span
//! there).
//!
//! Fixture (the verbale's proposed RED, hermetic): docDefaults give
//! the Ghost face at 11 pt (the theme-minor Calibri of the real
//! drivers) while the letter runs explicitly request Probe (the
//! body Arial) - the spaces-only run between them carries NO rPr,
//! so it resolves Ghost exactly like the real drivers do. The probe
//! letters advance 5.5 pt; the Ghost twin maps the same glyphs.
//!
//! RED stage: runtime - today the space run selects Ghost, the
//! `FontTable` registers the face on first sight and the glyph
//! lands in `to_unicode`, so both assertions fail (2 fonts, 1
//! space op).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the GHOST
/// face at 11 pt and zero the paragraph spacing - a run without
/// rPr resolves Ghost, the shape of the real drivers (body Arial,
/// theme-minor Calibri on the lone spaces).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Ghost" w:hAnsi="Ghost"/>"#,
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

/// The body: three runs - "hello"/"world" explicitly request Probe,
/// the spaces-only run between them carries NO rPr and resolves the
/// docDefaults Ghost face (the real drivers' lone-space shape).
fn body() -> String {
    format!(
        concat!(
            r#"<w:p>"#,
            r#"<w:r>{}<w:t xml:space="preserve">hello</w:t></w:r>"#,
            r#"<w:r><w:t xml:space="preserve"> </w:t></w:r>"#,
            r#"<w:r>{}<w:t xml:space="preserve">world</w:t></w:r>"#,
            r#"</w:p>"#,
        ),
        RPR, RPR
    )
}

/// Composes the fixture: the probe face plus its Ghost twin (same
/// glyphs, different name table) in the hermetic store.
fn compose(dir: &TempDir) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write(
        "Ghost.ttf",
        &ttf(&FaceSpec {
            family: "Ghost".to_string(),
            ..FaceSpec::probe()
        }),
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body())
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn a_spaces_only_run_registers_no_font_and_emits_no_space() {
    // The law's two halves, on the real drivers' shape: (a) the
    // face a spaces-only run resolves never joins the font table -
    // LibreOffice's page resources carry no phantom Calibri/TNR on
    // the 18 measured documents; (b) the space glyph U+0020 never
    // emits as a text op - the golden has no span where we draw the
    // lone space (L5-197 y=408.8, L1-009 y=339.2). Today the
    // FontTable registers Ghost at select time and the glyph lands
    // in its to_unicode, so both assertions fail.
    let dir = TempDir::new("l-zeroink");
    let composed = compose(&dir);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the lone space is a legal shape, no honest reason"
    );
    let document = &composed.document;
    let names: Vec<&str> = document
        .fonts
        .iter()
        .map(|font| font.name.as_str())
        .collect();
    assert_eq!(
        document.fonts.len(),
        1,
        "the zero-ink face never joins the font table, found {names:?}"
    );
    assert_eq!(
        document.fonts[0].name, "Probe-Regular",
        "the ink-bearing face stays registered"
    );
    for line in &document.pages[0].lines {
        for run in &line.runs {
            let font = &document.fonts[run.font];
            for glyph in &run.glyphs {
                assert_ne!(
                    font.to_unicode.get(&glyph.id).map(String::as_str),
                    Some(" "),
                    "the space glyph U+0020 never emits as a text op (glyph {})",
                    glyph.id
                );
            }
        }
    }
}
