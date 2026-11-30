// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or
// modify it under the terms of the GNU Affero General Public
// License, version 3, as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the per-chapter note numbering (T31s, the sonda
//! `TMP\t31\t7725\verbale-passo0.md`): with
//! `w:footnotePr/w:numRestart w:val="eachSect"` LibreOffice
//! restarts the footnote counter at every Heading-1 chapter
//! (outlineLvl 0) - the measured law on 07725, whose three
//! numbering streams (Background 1-3, Browser Agents 1-12,
//! Methodology 1-...) align exactly with the Heading-1 positions.
//! Inside a chapter the numbering stays by reference order (the
//! T21b L6 law); without `numRestart` the numbering stays
//! document-wide (the T21b default, unchanged).

mod support;

use std::collections::HashMap;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The probe face with the digits the marks render.
fn notes_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123".chars() {
        face = face.with_glyph(digit, 500);
    }
    face
}

/// The fixture styles: the Heading-1 chapter style carries
/// `w:outlineLvl 0` (the chapter signal LibreOffice restarts on).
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
            r#"<w:style w:type="paragraph" w:styleId="Heading1">"#,
            r#"<w:name w:val="heading 1"/>"#,
            r#"<w:pPr><w:outlineLvl w:val="0"/></w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

const RPR: &str = r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#;
const SUP_RPR: &str = r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:vertAlign w:val="superscript"/></w:rPr>"#;

fn chapter(title: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr>"#,
    ) + &format!(r#"<w:r>{RPR}<w:t>{title}</w:t></w:r></w:p>"#)
}

fn body_with_ref(text: &str, id: u32) -> String {
    format!(
        r#"<w:p><w:r>{RPR}<w:t xml:space="preserve">{text} </w:t></w:r>"#,
    ) + &format!(r#"<w:r>{SUP_RPR}<w:footnoteReference w:id="{id}"/></w:r></w:p>"#)
}

fn footnote_entry(id: i32, text: &str) -> String {
    format!(
        r#"<w:footnote w:id="{id}"><w:p><w:r>{RPR}<w:t>{text}</w:t></w:r></w:p></w:footnote>"#
    )
}

const SEPARATOR_ENTRIES: &str = concat!(
    r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr>"#,
    r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
    r#"<w:r><w:separator/></w:r></w:p></w:footnote>"#,
    r#"<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:pPr>"#,
    r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
    r#"<w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"#,
);

fn footnotes_part() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:footnotes xmlns:w="{}">{}{}{}</w:footnotes>"#,
        ),
        support::W_NS,
        SEPARATOR_ENTRIES,
        footnote_entry(1, "Uno"),
        footnote_entry(2, "Due")
    )
}

/// The two-chapter body; `sectpr` carries (or omits) the
/// `numRestart`.
fn body(sectpr: &str) -> String {
    chapter("Primo capitolo")
        + &body_with_ref("Alpha", 1)
        + &chapter("Secondo capitolo")
        + &body_with_ref("Beta", 2)
        + sectpr
}

const SECTPR_PLAIN: &str = concat!(
    r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
    r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
    r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
);

const SECTPR_EACH_SECT: &str = concat!(
    r#"<w:sectPr><w:footnotePr><w:numRestart w:val="eachSect"/></w:footnotePr>"#,
    r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
    r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
    r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
);

fn compose(dir: &TempDir, sectpr: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&notes_face()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body(sectpr))
        .with_sectpr(sectpr)
        .with_styles(&styles())
        .with_footnotes(&footnotes_part());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn line_text(face: &FaceSpec, line: &pdf_out::RenderLine) -> String {
    let mut ids: HashMap<u16, char> = HashMap::new();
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

/// The body line whose text contains `needle`.
fn body_line_with<'a>(
    face: &FaceSpec,
    composed: &'a engine::Composed,
    needle: &str,
) -> &'a pdf_out::RenderLine {
    composed.document.pages[0]
        .lines
        .iter()
        .find(|line| line_text(face, line).contains(needle))
        .unwrap_or_else(|| panic!("the line with {needle:?}"))
}

/// With `numRestart eachSect` the counter restarts at the second
/// Heading-1 chapter: the second chapter's reference carries the
/// mark 1 (LibreOffice's per-chapter law, measured on 07725's
/// three streams), not the document-wide 2.
#[test]
fn each_sect_restarts_the_numbering_per_chapter() {
    let dir = TempDir::new("numrestart");
    let composed = compose(&dir, SECTPR_EACH_SECT);
    let face = notes_face();
    let alpha = line_text(&face, body_line_with(&face, &composed, "Alpha"));
    let beta = line_text(&face, body_line_with(&face, &composed, "Beta"));
    assert_eq!(alpha, "Alpha 1", "the first chapter's mark");
    assert_eq!(
        beta, "Beta 1",
        "the second chapter restarts the numbering"
    );
}

/// Without `numRestart` the numbering stays document-wide (the
/// T21b L6 law, unchanged): the second chapter's reference
/// carries the mark 2.
#[test]
fn without_num_restart_the_numbering_stays_document_wide() {
    let dir = TempDir::new("numrestart-plain");
    let composed = compose(&dir, SECTPR_PLAIN);
    let face = notes_face();
    let alpha = line_text(&face, body_line_with(&face, &composed, "Alpha"));
    let beta = line_text(&face, body_line_with(&face, &composed, "Beta"));
    assert_eq!(alpha, "Alpha 1", "the first chapter's mark");
    assert_eq!(beta, "Beta 2", "the document-wide sequence");
}
