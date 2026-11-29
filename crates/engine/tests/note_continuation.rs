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

//! L1 tests of the note CONTINUATION across pages (T31l, law
//! L-NOTECONT; ratifica differita): the note-area floor counts
//! only the AGGREGATED notes - a note joins its page's stack when
//! its reference's line places, IF the floor with it still admits
//! that line's baseline; otherwise the note is DEFERRED to the
//! next page (with every note after it - the stack is a prefix in
//! reference order), landing at the TOP of the next page's stack,
//! before that page's own notes. The line whose reference is
//! deferred may still place.
//!
//! The law reproduces the real 2512.07725v1 p5 col2 (LO keeps two
//! more body lines because only the fitting note - brave - raises
//! the floor; the lumo/dia notes continue on page 6's stack top)
//! and the synthetic `cont_probe2.py` (six two-line notes: LO's
//! page 1 carries the body through the third reference's line
//! with notes 1-2 in the area and note 3 deferred to page 2's
//! stack top; we stop one line earlier - our floor counts all
//! three notes).
//!
//! Fixture arithmetic (the notes.rs A4 shape, margins 720):
//! - body: docDefaults exact-100 grid, A 80 / D 20, first
//!   baseline 800, line i at 800 + 100i, text bottom 16118;
//! - FootnoteText: 240 auto at 7.5 pt on the probe face
//!   (A 120 / D 30, single 150, the between-paragraph step 150);
//! - one note (2 lines): virtual baselines 120/270, bottom 300;
//!   the floor with k notes = 16118 - 300k - 104 - 120
//!   (1 note: 15594, 2: 15294, 3: 14994);
//! - references at lines 141/143/144 (baselines 14900/15100/15200)
//!   and 146/148/150 of page 2: note 1 joins (15594 >= 14900),
//!   note 2 joins (15294 >= 15100), note 3 would give 14994 <
//!   15200 -> DEFERRED, and line 144 still places (15200 <=
//!   15294); line 145 (15300) fails and moves.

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
                    r#"<w:r><w:t> r{fid}</w:t></w:r></w:p>"#,
                ),
                fid = fid,
            )),
            None => body.push_str(&format!(
                r#"<w:p><w:r><w:t>f{i:03}</w:t></w:r></w:p>"#
            )),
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
    let mut ids: std::collections::HashMap<u16, char> =
        std::collections::HashMap::new();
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
fn the_overflowing_note_defers_and_its_line_still_places() {
    let dir = TempDir::new("note-cont");
    let composed = compose(&dir);
    let pages = &composed.document.pages;
    assert!(pages.len() >= 2, "the fixture spans pages");
    let p1 = &pages[0];

    // Line 144 (baseline 15200, the third reference's line) PLACES
    // on page 1: the floor stays at the two-aggregated-notes value
    // (15294) because note 3's aggregation would give 14994 < 15200
    // - the note defers instead of rejecting the line. Today the
    // floor counts all three notes and line 144 moves.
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

    // The note area of page 1: notes 1-2 only (four lines,
    // bottom-anchored - the stack's virtual baselines 120/270/420/570
    // shift by 16118 - 600 = 15518).
    let notes1 = note_lines(p1);
    assert_eq!(
        notes1,
        vec![
            ("n1alpha".to_string(), 15638),
            ("n1bravo".to_string(), 15788),
            ("n2alpha".to_string(), 15938),
            ("n2bravo".to_string(), 16088),
        ],
        "page 1 carries notes 1-2 only"
    );

    // Page 2: the deferred note 3 rides at the TOP of the stack,
    // before page 2's own notes 4-6 (the eight-line stack shifts
    // by 16118 - 1200 = 14918).
    let notes2 = note_lines(&pages[1]);
    assert_eq!(
        notes2,
        vec![
            ("n3alpha".to_string(), 15038),
            ("n3bravo".to_string(), 15188),
            ("n4alpha".to_string(), 15338),
            ("n4bravo".to_string(), 15488),
            ("n5alpha".to_string(), 15638),
            ("n5bravo".to_string(), 15788),
            ("n6alpha".to_string(), 15938),
            ("n6bravo".to_string(), 16088),
        ],
        "the deferred note 3 tops page 2's stack, then notes 4-6"
    );
}
