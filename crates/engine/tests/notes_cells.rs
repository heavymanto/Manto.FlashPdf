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

//! L-NOTETBL (G3 campaign, family D5 of `TMP\g3\diag-d2\verbale.md`,
//! the declared T21b lacuna): a footnote reference that lives inside
//! a `w:tc` cell renders like a body one - the sequence number at
//! the reference (the reference run's own props, the vertAlign law
//! of T12d included), the note content in the bottom-anchored area
//! of the page whose placed cell line carries the reference, the
//! honest `Feature::Footnote` reason DISCHARGED for every reference
//! that resolves (a dangling cell reference keeps it, at the table's
//! body location like the T21a law). The numbering counts the cell
//! references in the SHARED document sequence, in document order -
//! a body reference before the table numbers first, a cell reference
//! after it continues the sequence (the law of L-CELLMARK's counters,
//! the natural mirror of the body walk).
//!
//! The real carriers (the MoJ pair L4-110/L4-162: 18+9 references,
//! 12+7 inside cells) lose their whole note areas today - the walk
//! never picks the references up. Zero instances in the corpus 78
//! and the campaign 50 (census `TMP\g3\notetbl\census_parks.py`) -
//! the frozen gates are immune by construction.
//!
//! Probe face at 11 pt on the A4 fixture (margins 720): A = 176 twips,
//! D = 44, line step 220, text bottom 16118, text left 720. A
//! superscript at 11 pt renders at 6.4 pt raised 74 twips (the T12d
//! grid). The one-cell table (grid 9000, Tabellanormale, tblInd 0,
//! cellMar 108) places its content box at 720 (the mode-14 T28j L4
//! law: the border edge at 612 plus the left margin), so a plain
//! cell run starts at 722 (the T22g bias).

mod support;

use std::collections::HashMap;

use engine::{Engine, EngineOptions, FallbackDecision};
use pdf_out::{RenderLine, RenderPage, RenderRule};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The note face: the probe plus the digits, so the sequence numbers
/// ("1", "2" ...) shape on the fixture itself.
fn notes_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "12".chars() {
        face = face.with_glyph(digit, 500);
    }
    face
}

/// The fixture styles: the notes.rs shape plus the Tabellanormale
/// table style of the cellmark suite (the mode-14 cellMar law).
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
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// A probe run's `rPr` at 11 pt.
const RPR: &str = r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#;

/// A superscript run's `rPr` at 11 pt (the campaign reference shape).
const SUP_RPR: &str = r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:vertAlign w:val="superscript"/></w:rPr>"#;

/// One text run.
fn run(rpr: &str, text: &str) -> String {
    format!(r#"<w:r>{rpr}<w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

/// One paragraph of runs.
fn paragraph(runs: &str) -> String {
    format!("<w:p>{runs}</w:p>")
}

/// One superscript reference run (the campaign shape: the reference is
/// a run of its own, in the author's superscript).
fn reference(kind: &str, id: u32) -> String {
    format!(r#"<w:r>{SUP_RPR}<w:{kind}Reference w:id="{id}"/></w:r>"#)
}

/// The one-cell table carrying the caller's cell paragraphs, with the
/// closing FINE paragraph of the cellmark suite.
fn cell_table(paras: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="9000" w:type="dxa"/></w:tcPr>"#,
            r#"{}"#,
            r#"</w:tc></w:tr></w:tbl><w:p><w:r><w:t>FINE</w:t></w:r></w:p>"#,
        ),
        paras,
    )
}

/// The separator boilerplate Word writes before the real notes (the
/// id -1 and id 0 entries): parsed, never rendered, never a reason.
const SEPARATOR_ENTRIES: &str = concat!(
    r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr>"#,
    r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
    r#"<w:r><w:separator/></w:r></w:p></w:footnote>"#,
    r#"<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:pPr>"#,
    r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
    r#"<w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"#,
);

/// The `word/footnotes.xml` part: the boilerplate plus the given
/// entries (already `w:footnote` elements).
fn footnotes_part(entries: &str) -> String {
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

/// One footnote entry: `paragraphs` is the note's body XML.
fn footnote_entry(id: i32, paragraphs: &str) -> String {
    format!(r#"<w:footnote w:id="{id}">{paragraphs}</w:footnote>"#)
}

/// Composes `body` with the footnotes part.
fn compose(dir: &TempDir, body: &str, footnotes: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&notes_face()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles())
        .with_footnotes(footnotes);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The decision reasons as "Debug-of-feature@location" strings.
fn reasons(composed: &engine::Composed) -> Vec<String> {
    match &composed.decision {
        FallbackDecision::Convert => Vec::new(),
        FallbackDecision::Fallback(list) => list
            .iter()
            .map(|reason| format!("{:?}@{}", reason.feature, reason.location))
            .collect(),
    }
}

/// The visible text of one placed line: the glyphs of its runs mapped
/// back through the fixture face.
fn line_text(face: &FaceSpec, line: &RenderLine) -> String {
    let mut ids: HashMap<u16, char> = HashMap::new();
    for (character, _) in &face.glyphs {
        if let Some(id) = glyph_id(face, *character) {
            ids.insert(id, *character);
        }
    }
    line.runs
        .iter()
        .flat_map(|placed| placed.glyphs.iter())
        .map(|glyph| ids.get(&glyph.id).copied().unwrap_or('?'))
        .collect()
}

/// The line of `page` whose visible text is exactly `text`.
fn line_with_text<'a>(page: &'a RenderPage, face: &FaceSpec, text: &str) -> &'a RenderLine {
    page.lines
        .iter()
        .find(|line| line_text(face, line) == text)
        .unwrap_or_else(|| {
            panic!("no line with text {text:?}; the page carries {:?}", {
                let mut v: Vec<String> = page.lines.iter().map(|l| line_text(face, l)).collect();
                v.sort();
                v
            })
        })
}

/// The separator band of `page` (the only 10-twip-thick rule of the
/// fixture).
fn separator(page: &RenderPage) -> &RenderRule {
    page.rules
        .iter()
        .find(|rule| rule.thickness_tw.get() == 10)
        .expect("the page carries the separator band")
}

#[test]
fn footnote_reference_in_table_cell_renders_end_to_end() {
    // The law: one reference inside a cell, one note - the number
    // renders at the reference inside the cell (the author's
    // superscript props), the note stacks bottom-anchored on the page
    // of the reference with the full-size auto-mark before the author
    // content, the separator band opens the area, and NO honest
    // reason stands (the T21a cell reason discharges).
    let dir = TempDir::new("fn-cell-e2e");
    let cell = paragraph(&format!("{}{}", run(RPR, "Nota"), reference("footnote", 1),));
    let body = cell_table(&cell);
    let note = footnote_entry(
        1,
        &paragraph(&format!("{}{}", run(SUP_RPR, "1"), run(RPR, " Uno"))),
    );
    let composed = compose(&dir, &body, &footnotes_part(&note));

    assert_eq!(
        reasons(&composed),
        Vec::<String>::new(),
        "a resolved cell reference renders, no reason stands"
    );
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 1, "one page");
    let face = notes_face();

    // The reference number inside the cell: the cell line carries the
    // text run then the superscript number (6.4 pt, raised 74 twips),
    // starting at the content box 720 plus the T22g bias.
    let cell_line = line_with_text(&pages[0], &face, "Nota1");
    assert_eq!(cell_line.runs.len(), 2);
    assert_eq!(cell_line.runs[0].size_pt, 11.0);
    assert_eq!(cell_line.runs[1].size_pt, 6.4);
    assert_eq!(cell_line.runs[1].baseline_offset_tw.get(), 74);
    assert_eq!(
        cell_line.runs[0].x_tw.get(),
        722,
        "the cell run starts at the content box plus the T22g bias"
    );

    // The note line: bottom-anchored on the text bottom 16118 (the
    // baseline 16074 of the notes.rs twin), the auto-mark first at
    // full size, then the author's superscript number, then the text.
    let note_line = line_with_text(&pages[0], &face, "11 Uno");
    assert_eq!(note_line.baseline_tw.get(), 16074);
    assert_eq!(note_line.runs.len(), 3);
    assert_eq!(
        note_line.runs[0].size_pt, 11.0,
        "the auto-mark is full size"
    );
    assert_eq!(note_line.runs[1].size_pt, 6.4);
    assert_eq!(note_line.runs[1].baseline_offset_tw.get(), 74);

    // The separator band: 2 tw left of the column, 2880 long, 10
    // thick, topping 104 tw above the first note line top (15794).
    let rule = separator(&pages[0]);
    assert_eq!(rule.x0_tw.get(), 718);
    assert_eq!(rule.x1_tw.get(), 3598);
    assert_eq!(rule.top_tw.get(), 15794);
    assert_eq!(rule.thickness_tw.get(), 10);
}

#[test]
fn mixed_body_and_cell_references_number_in_document_order() {
    // The order pin: a body reference (id 2) before the table numbers
    // 1, the cell reference (id 1) after it numbers 2 - the shared
    // document sequence in document order, at the references and in
    // the auto-marks of the notes they bring (the body twin of
    // notes.rs, the cellmark counter law).
    let dir = TempDir::new("fn-cell-order");
    let cell = paragraph(&format!(
        "{}{}",
        run(RPR, "Cella"),
        reference("footnote", 1),
    ));
    let body = format!(
        "{}{}",
        paragraph(&format!(
            "{}{}",
            run(RPR, "Prima"),
            reference("footnote", 2),
        )),
        cell_table(&cell),
    );
    let entries = format!(
        "{}{}",
        footnote_entry(1, &paragraph(&run(RPR, " Uno"))),
        footnote_entry(2, &paragraph(&run(RPR, " Due"))),
    );
    let composed = compose(&dir, &body, &footnotes_part(&entries));

    assert_eq!(
        reasons(&composed),
        Vec::<String>::new(),
        "both references resolve, no reason stands"
    );
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 1);
    let face = notes_face();

    // The sequence numbers at the carrying lines: document order, not
    // the entry id (the body reference names id 2 but numbers 1).
    let body_line = line_with_text(&pages[0], &face, "Prima1");
    assert_eq!(
        body_line.runs[0].x_tw.get(),
        722,
        "the body run starts at the text left plus the T22g bias"
    );
    line_with_text(&pages[0], &face, "Cella2");

    // The stack: the note of the FIRST reference (id 2, "Due") leads
    // with auto-mark "1", the cell's (id 1, "Uno") follows with "2" -
    // one paragraph each at the pure line step (the notes.rs twin
    // baselines).
    let first = line_with_text(&pages[0], &face, "1 Due");
    assert_eq!(first.baseline_tw.get(), 15854);
    let second = line_with_text(&pages[0], &face, "2 Uno");
    assert_eq!(second.baseline_tw.get(), 16074);
}
