// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the note-thread wrap width in multi-column sections
//! (T31j stage 2, the T22a declared gap closed; ratifica differita):
//! the note paragraphs thread at the COLUMN width of the section
//! that carries the reference - the notes render inside the column
//! that owns them, so a long URL-style note wraps at the column and
//! the stack grows as tall as LibreOffice's (the driver of 07725's
//! post-stage-1 under-consumption: the notes threaded at the full
//! filo wrapped into far fewer lines and freed body depth that
//! LibreOffice reserves). Single-column sections keep the full filo
//! (the two coincide - byte-identity of the single-column corpus).
//!
//! Probe face at 11 pt: every glyph advances 110 twips (500 units
//! of a 1000-unit em). The fixture: A4, 720 tw margins - filo
//! 10466, the 2-column section (gap 400) threads at 5033.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The note face: the probe plus the digits (the auto-mark shapes
/// on the fixture itself).
fn notes_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "12".chars() {
        face = face.with_glyph(digit, 500);
    }
    face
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

const RPR: &str = r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#;

/// The two-column sectPr (the columns.rs fixture): A4, 720 tw
/// margins, 2 equal columns with a 400 tw gap - column width
/// (10466 - 400) / 2 = 5033.
const TWO_COL_SECTPR: &str = concat!(
    r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
    r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
    r#" w:header="360" w:footer="360" w:gutter="0"/>"#,
    r#"<w:cols w:num="2" w:space="400"/></w:sectPr>"#,
);

const SEPARATOR_ENTRIES: &str = concat!(
    r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr>"#,
    r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
    r#"<w:r><w:separator/></w:r></w:p></w:footnote>"#,
    r#"<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:pPr>"#,
    r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
    r#"<w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"#,
);

/// A long note text: 16 four-letter words (80 chars, 16 breaks) -
/// 16 x 550 = 8800 tw of ink. One line at the full filo (10466),
/// two lines at the column width (5033).
const LONG_NOTE: &str =
    "abcd efgh ijkl mnop qrst uvwx abcd efgh ijkl mnop qrst uvwx abcd efgh ijkl mnop";

fn compose(dir: &TempDir, sectpr: Option<&str>) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&notes_face()));
    let body = concat!(
        r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="22"/></w:rPr><w:t>Testo</w:t></w:r>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="22"/><w:vertAlign w:val="superscript"/>"#,
        r#"</w:rPr><w:footnoteReference w:id="1"/></w:r></w:p>"#,
    );
    let footnotes = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:footnotes xmlns:w="{}">{}"#,
            r#"<w:footnote w:id="1"><w:p><w:pPr>"#,
            r#"<w:spacing w:after="0"/></w:pPr>"#,
            r#"<w:r>{rpr}<w:t xml:space="preserve">{text}</w:t></w:r>"#,
            r#"</w:p></w:footnote></w:footnotes>"#,
        ),
        support::W_NS,
        SEPARATOR_ENTRIES,
        rpr = RPR,
        text = LONG_NOTE,
    );
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles())
        .with_footnotes(&footnotes);
    if let Some(xml) = sectpr {
        spec = spec.with_sectpr(xml);
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The note lines of the rendered page (the bottom-anchored stack;
/// the single body line sits at baseline 896, the notes near the
/// 16118 text bottom).
fn note_lines(page: &pdf_out::RenderPage) -> Vec<&pdf_out::RenderLine> {
    page.lines
        .iter()
        .filter(|line| line.baseline_tw.get() > 15000)
        .collect()
}

/// The visible text of one placed line: the glyphs of its runs
/// mapped back through the fixture face.
fn line_text(face: &FaceSpec, line: &pdf_out::RenderLine) -> String {
    let mut ids: std::collections::HashMap<u16, char> = std::collections::HashMap::new();
    for (character, _) in &face.glyphs {
        if let Some(id) = support::glyph_id(face, *character) {
            ids.insert(id, *character);
        }
    }
    line.runs
        .iter()
        .flat_map(|placed| placed.glyphs.iter())
        .map(|glyph| ids.get(&glyph.id).copied().unwrap_or('?'))
        .collect()
}

#[test]
fn note_threads_wrap_at_the_column_width() {
    // The 2-column section: the note threads at the COLUMN width
    // (5033) - the ~8000-tw text wraps onto two note lines, the
    // stack as tall as LibreOffice's.
    let dir = TempDir::new("note-col-width");
    let composed = compose(&dir, Some(TWO_COL_SECTPR));
    assert_eq!(composed.document.pages.len(), 1);
    let page = &composed.document.pages[0];
    let notes = note_lines(page);
    assert_eq!(
        notes.len(),
        2,
        "the note wraps onto two lines at the column width"
    );
    let texts: Vec<String> = notes
        .iter()
        .map(|line| line_text(&notes_face(), line))
        .collect();
    let joined = texts.join(" ");
    assert!(
        joined.contains("abcd") && joined.contains("mnop"),
        "the note text survives the wrap: {joined:?}"
    );
    assert!(
        texts.iter().all(|text| text.chars().count() < 60),
        "each wrapped line stays short (the column width): {texts:?}"
    );
}

#[test]
fn note_threads_keep_the_full_filo_in_single_column() {
    // The single-column twin: the filo IS the column width - the
    // note stays ONE line (the ~8000-tw text fits 10466), the
    // pre-T31j behavior (the corpus immunity pin).
    let dir = TempDir::new("note-filo-width");
    let composed = compose(&dir, None);
    assert_eq!(composed.document.pages.len(), 1);
    let page = &composed.document.pages[0];
    let notes = note_lines(page);
    assert_eq!(notes.len(), 1, "the note fits the full filo");
    let text = line_text(&notes_face(), notes[0]);
    assert_eq!(text.chars().count(), 80, "mark + the whole text: {text:?}");
}
