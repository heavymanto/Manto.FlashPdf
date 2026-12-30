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

//! L-NOTESPLIT (R-27, `sonda341.py`, `sonda344.py`, `sonda345.py`): a
//! line with a footnote reference stays on the page when at least one line
//! of the note fits under it; the rest of the note tops the note area of
//! the next page. (Until 27 December 2026 this file asked for the whole
//! third note on page 2: LibreOffice does not do that in one column.)
//!
//! Fixture arithmetic (the notes.rs A4 shape, margins 720):
//! - body: exact 100, A 80 / D 20, line i ends at 820 + 100 i, the text
//!   area at 16118;
//! - the separator: one line of Normal, 5 pt, 100 tw (L-SEPLINE);
//! - a note: two paragraphs of one 150 tw line;
//! - the references of page 1 stand on lines 141, 143 and 144. The last one
//!   ends at 15220: the floor is 15268 over five note lines, 15118 over six.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The note face: the probe plus the digits (the sequence marks).
fn notes_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456".chars() {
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
            r#"<w:sz w:val="10"/><w:szCs w:val="10"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="100" w:lineRule="exact"/>"#,
            r#"</w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="FootnoteText">"#,
            r#"<w:name w:val="footnote text"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr>"#,
            r#"<w:rPr><w:sz w:val="15"/><w:szCs w:val="15"/></w:rPr>"#,
            r#"</w:style>"#,
            r#"<w:style w:type="character" w:styleId="FootnoteReference">"#,
            r#"<w:name w:val="footnote reference"/>"#,
            r#"<w:rPr><w:vertAlign w:val="superscript"/></w:rPr>"#,
            r#"</w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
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
    let mut entries = String::new();
    for i in 1..=6 {
        entries.push_str(&format!(
            concat!(
                r#"<w:footnote w:id="{id}">"#,
                r#"<w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr>"#,
                r#"<w:r><w:t>n{id}alpha</w:t></w:r></w:p>"#,
                r#"<w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr>"#,
                r#"<w:r><w:t>n{id}bravo</w:t></w:r></w:p>"#,
                r#"</w:footnote>"#,
            ),
            id = i,
        ));
    }
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:footnotes xmlns:w="{}">{}{}</w:footnotes>"#,
        ),
        support::W_NS,
        SEPARATOR_ENTRIES,
        entries
    )
}

fn compose(dir: &TempDir) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&notes_face()));
    let mut body = String::new();
    for i in 0..320 {
        // Page 1 references: lines 141, 143, 144 (baselines
        // 14900, 15100, 15200). Page 2 references: lines 146,
        // 148, 150 (page-2 baselines 1100, 1300, 1500).
        let fid = if i == 141 {
            Some(1)
        } else if i == 143 {
            Some(2)
        } else if i == 144 {
            Some(3)
        } else if i == 146 {
            Some(4)
        } else if i == 148 {
            Some(5)
        } else if i == 150 {
            Some(6)
        } else {
            None
        };
        match fid {
            Some(fid) => body.push_str(&format!(
                concat!(
                    r#"<w:p><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/>"#,
                    r#"</w:rPr><w:footnoteReference w:id="{fid}"/></w:r>"#,
                    r#"<w:r><w:t xml:space="preserve"> r{fid}</w:t></w:r></w:p>"#,
                ),
                fid = fid,
            )),
            None => body.push_str(&format!(r#"<w:p><w:r><w:t>f{i:03}</w:t></w:r></w:p>"#)),
        }
    }
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles())
        .with_footnotes(&footnotes_part());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The note text lines of a page ("nXalpha"/"nXbravo", the
/// leading sequence mark stripped), in vertical order with their
/// baselines.
fn note_lines(page: &pdf_out::RenderPage) -> Vec<(String, i32)> {
    let face = notes_face();
    let mut ids: std::collections::HashMap<u16, char> = std::collections::HashMap::new();
    for (character, _) in &face.glyphs {
        if let Some(id) = support::glyph_id(&face, *character) {
            ids.insert(id, *character);
        }
    }
    let mut out = Vec::new();
    for line in &page.lines {
        let text: String = line
            .runs
            .iter()
            .flat_map(|placed| placed.glyphs.iter())
            .map(|glyph| ids.get(&glyph.id).copied().unwrap_or('?'))
            .collect();
        let stripped = text.trim_start_matches(|c: char| c.is_ascii_digit());
        if stripped.starts_with("n") && stripped.len() >= 7 {
            out.push((stripped.to_string(), line.baseline_tw.get()));
        }
    }
    out.sort_by_key(|(_, baseline)| *baseline);
    out
}

#[test]
fn the_third_note_begins_on_the_page_of_its_line() {
    let dir = TempDir::new("note-cont");
    let composed = compose(&dir);
    let pages = &composed.document.pages;
    assert!(pages.len() >= 2, "the fixture spans pages");
    let p1 = &pages[0];

    let notes_probe = note_lines(p1);
    let note_baselines: Vec<i32> = notes_probe.iter().map(|n| n.1).collect();
    let last = p1
        .lines
        .iter()
        .map(|l| l.baseline_tw.get())
        .filter(|b| !note_baselines.contains(b))
        .max()
        .expect("page 1 has body lines");
    assert_eq!(
        last, 15200,
        "the third reference's line (baseline 15200) must place on page 1"
    );

    let texts = |page| {
        note_lines(page)
            .into_iter()
            .map(|(text, _)| text)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        texts(p1),
        ["n1alpha", "n1bravo", "n2alpha", "n2bravo", "n3alpha"]
    );
    assert_eq!(
        note_lines(p1)[4].1,
        16088,
        "the area stays on the page bottom"
    );
    let rest = texts(&pages[1]);
    assert_eq!(rest[0], "n3bravo", "the rest of the note comes first");
    assert_eq!(rest.len(), 7);
}
