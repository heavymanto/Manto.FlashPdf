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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the note areas end-to-end (task T21b stage 2, campaign
//! «50 uguali», cause C6 - the engine half): a footnote/endnote
//! reference that resolves to an entry of the notes part renders -
//! the sequence number at the reference (the reference run's own
//! props, the vertAlign law of T12d included) and the note content in
//! its area (laws L1-L7 of `TMP\t21\passo0\verbale-passo0.md`,
//! ratifica differita): the footnote stack bottom-anchored on the
//! page of its reference, the endnote area in flow after the body,
//! both opened by the black separator band, the auto-mark number at
//! full body size at the head of the note (fn decimal, en
//! lowercaseRoman, numbered by reference order - not by entry id).
//! A reference whose entry is missing (or paragraph-less) keeps the
//! honest `Feature::Footnote`/`Feature::Endnote` reason at its body
//! location; a reference nested inside a note keeps one at the note's
//! own location. Visible behavior only: the composed render document
//! and the fallback decision. Fast lane.
//!
//! Probe face at 11 pt on the A4 fixture (margins 720): A = 176 twips,
//! D = 44, line step 220, first baseline 896, text bottom 16118, text
//! left 720. A superscript at 11 pt renders at 6.4 pt raised 74 twips
//! (the T12d grid). The separator band starts at 718, runs 2880 twips
//! long, 10 thick, topping 90 twips above the first note line.

mod support;

use std::collections::HashMap;

use engine::{Engine, EngineOptions, FallbackDecision};
use pdf_out::{RenderLine, RenderPage, RenderRule};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The note face: the probe plus the digits, so the sequence numbers
/// ("1", "2" ...) shape on the fixture itself.
fn notes_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123".chars() {
        face = face.with_glyph(digit, 500);
    }
    face.with_glyph('.', 250)
}

/// The fixture styles: docDefaults give the default run the probe face
/// at 11 pt and zero the paragraph spacing (the shared shape of the
/// engine suites - the pure line step).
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

/// One plain body paragraph of text.
fn body_paragraph(text: &str) -> String {
    paragraph(&run(RPR, text))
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

/// The `word/endnotes.xml` part (the endnote twin: the same boilerplate
/// with `w:endnote` roots).
fn endnotes_part(entries: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:endnotes xmlns:w="{}">{}{}</w:endnotes>"#,
        ),
        support::W_NS,
        SEPARATOR_ENTRIES.replace("w:footnote", "w:endnote"),
        entries.replace("w:footnote", "w:endnote")
    )
}

/// One footnote entry: `paragraphs` is the note's body XML.
fn footnote_entry(id: i32, paragraphs: &str) -> String {
    format!(r#"<w:footnote w:id="{id}">{paragraphs}</w:footnote>"#)
}

/// Composes `body` with the optional notes parts.
fn compose(
    dir: &TempDir,
    body: &str,
    footnotes: Option<&str>,
    endnotes: Option<&str>,
) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&notes_face()));
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    if let Some(xml) = footnotes {
        spec = spec.with_footnotes(xml);
    }
    if let Some(xml) = endnotes {
        spec = spec.with_endnotes(xml);
    }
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

/// The line of `page` at exactly `baseline` twips.
fn line_at(page: &RenderPage, baseline: i32) -> &RenderLine {
    page.lines
        .iter()
        .find(|line| line.baseline_tw.get() == baseline)
        .unwrap_or_else(|| panic!("no line at baseline {baseline}"))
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
fn footnote_renders_the_area_end_to_end() {
    // One body reference, one note: the number renders at the
    // reference with the author's superscript props, the note stacks
    // bottom-anchored with the synthesized full-size auto-mark before
    // the author content, and the separator band opens the area. The
    // boilerplate separator entries stay silent: a plain Convert.
    let dir = TempDir::new("fn-e2e");
    let body = format!(
        "{}{}",
        body_paragraph("Testo"),
        paragraph(&format!("{}{}", run(RPR, "Nota"), reference("footnote", 1),)),
    );
    let note = footnote_entry(
        1,
        &paragraph(&format!("{}{}", run(SUP_RPR, "1"), run(RPR, " Uno"))),
    );
    let composed = compose(&dir, &body, Some(&footnotes_part(&note)), None);

    assert_eq!(
        reasons(&composed),
        Vec::<String>::new(),
        "a resolved reference renders, no reason stands"
    );
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 1, "one page");

    // The reference number: the body line at 1116 carries the text run
    // then the superscript number (6.4 pt, raised 74 twips).
    let body_line = line_at(&pages[0], 1116);
    assert_eq!(line_text(&notes_face(), body_line), "Nota1");
    assert_eq!(body_line.runs.len(), 2);
    assert_eq!(body_line.runs[0].size_pt, 11.0);
    assert_eq!(body_line.runs[1].size_pt, 6.4);
    assert_eq!(body_line.runs[1].baseline_offset_tw.get(), 74);

    // The note line: bottom-anchored (last content bottom on the text
    // bottom 16118), the auto-mark first at the column left, full
    // size, then the author's superscript number, then the text.
    let note_line = line_at(&pages[0], 16074);
    assert_eq!(line_text(&notes_face(), note_line), "11 Uno");
    assert_eq!(note_line.runs.len(), 3);
    assert_eq!(
        note_line.runs[0].size_pt, 11.0,
        "the auto-mark is full size"
    );
    assert_eq!(note_line.runs[0].baseline_offset_tw.get(), 0);
    assert_eq!(
        note_line.runs[0].x_tw.get(),
        722,
        "the auto-mark sits at text left (plus the T22g bias)"
    );
    assert_eq!(
        note_line.runs[1].size_pt, 6.4,
        "the author mark stays superscript"
    );
    assert_eq!(note_line.runs[1].baseline_offset_tw.get(), 74);
    assert_eq!(note_line.runs[2].size_pt, 11.0);

    // The separator band: 2 tw left of the column, 2880 long, 10
    // thick, topping 90 tw above the first note line top.
    let rule = separator(&pages[0]);
    assert_eq!(rule.x0_tw.get(), 718);
    assert_eq!(rule.x1_tw.get(), 3598);
    assert_eq!(rule.top_tw.get(), 15808);
    assert_eq!(rule.thickness_tw.get(), 10);
    assert_eq!(rule.color, None, "the Word default black");
}

#[test]
fn footnote_numbers_follow_the_reference_order_not_the_id() {
    // The first reference names id 2, the second id 1: the sequence
    // numbers follow the reference order (1 then 2), at the references
    // and in the auto-marks of the notes they bring.
    let dir = TempDir::new("fn-order");
    let body = format!(
        "{}{}{}",
        body_paragraph("Testo"),
        paragraph(&format!(
            "{}{}",
            run(RPR, "Prima"),
            reference("footnote", 2),
        )),
        paragraph(&format!(
            "{}{}",
            run(RPR, "Seconda"),
            reference("footnote", 1),
        )),
    );
    let entries = format!(
        "{}{}",
        footnote_entry(1, &paragraph(&run(RPR, " Uno"))),
        footnote_entry(2, &paragraph(&run(RPR, " Due"))),
    );
    let composed = compose(&dir, &body, Some(&footnotes_part(&entries)), None);

    assert_eq!(reasons(&composed), Vec::<String>::new());
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 1);

    // The reference numbers: sequence order at the carrying lines.
    assert_eq!(line_text(&notes_face(), line_at(&pages[0], 1116)), "Prima1");
    assert_eq!(
        line_text(&notes_face(), line_at(&pages[0], 1336)),
        "Seconda2"
    );

    // The stack: the note of the FIRST reference (id 2) leads with
    // auto-mark "1", the second (id 1) with "2"; one paragraph each at
    // the pure line step (after 0).
    assert_eq!(line_text(&notes_face(), line_at(&pages[0], 15854)), "1 Due");
    assert_eq!(line_text(&notes_face(), line_at(&pages[0], 16074)), "2 Uno");
}

#[test]
fn endnote_renders_in_flow_with_roman_auto_marks() {
    // Two endnote references: the area follows the last body block in
    // flow (the L7 anchor: one full line height below the body content
    // bottom), the auto-marks count in lowercaseRoman, and the
    // separator opens the area on the page where it starts.
    let dir = TempDir::new("en-e2e");
    let body = format!(
        "{}{}{}",
        body_paragraph("Testo"),
        paragraph(&format!("{}{}", run(RPR, "Nota"), reference("endnote", 1),)),
        paragraph(&format!("{}{}", run(RPR, "Post"), reference("endnote", 2),)),
    );
    let entries = format!(
        "{}{}",
        footnote_entry(1, &paragraph(&run(RPR, " Primo"))),
        footnote_entry(2, &paragraph(&run(RPR, " Secondo"))),
    );
    let composed = compose(&dir, &body, None, Some(&endnotes_part(&entries)));

    assert_eq!(reasons(&composed), Vec::<String>::new());
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 1, "the endnote area fits the body page");

    // The reference numbers render at the carrying lines (roman).
    assert_eq!(line_text(&notes_face(), line_at(&pages[0], 1116)), "Notai");
    assert_eq!(line_text(&notes_face(), line_at(&pages[0], 1336)), "Postii");

    // The area: the first line anchors one full line height below the
    // body content bottom - the LAST body line (1336 + 44 + 176 + 44 +
    // 176 = 1776), the second steps with the pure line rhythm.
    assert_eq!(
        line_text(&notes_face(), line_at(&pages[0], 1776)),
        "i Primo",
        "the first endnote line with its roman auto-mark"
    );
    assert_eq!(
        line_text(&notes_face(), line_at(&pages[0], 1996)),
        "ii Secondo"
    );

    // The separator tops 90 tw above the first endnote line top.
    let rule = separator(&pages[0]);
    assert_eq!(rule.x0_tw.get(), 718);
    assert_eq!(rule.x1_tw.get(), 3598);
    assert_eq!(rule.top_tw.get(), 1510);
    assert_eq!(rule.thickness_tw.get(), 10);
}

#[test]
fn footnote_places_on_the_page_of_its_reference() {
    // A page break between two references: each note renders on the
    // page of its own reference, each page with its separator (law L1).
    let dir = TempDir::new("fn-pages");
    let body = format!(
        "{}{}{}{}",
        body_paragraph("Testo"),
        paragraph(&format!("{}{}", run(RPR, "Nota"), reference("footnote", 1),)),
        // A paragraph of only a hard page break: its pilcrow closes
        // the first page.
        paragraph(&format!(r#"<w:r>{RPR}<w:br w:type="page"/></w:r>"#)),
        paragraph(&format!(
            "{}{}",
            run(RPR, "Riferimento"),
            reference("footnote", 2),
        )),
    );
    let entries = format!(
        "{}{}",
        footnote_entry(1, &paragraph(&run(RPR, " Uno"))),
        footnote_entry(2, &paragraph(&run(RPR, " Due"))),
    );
    let composed = compose(&dir, &body, Some(&footnotes_part(&entries)), None);

    assert_eq!(reasons(&composed), Vec::<String>::new());
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 2, "the hard break opens a second page");

    // Page 1 carries the first note and one separator.
    let first = pages[0]
        .lines
        .iter()
        .map(|line| line_text(&notes_face(), line))
        .find(|text| text == "1 Uno")
        .expect("the first note renders on the page of its reference");
    assert_eq!(first, "1 Uno");
    separator(&pages[0]);

    // Page 2 carries the second note and its own separator.
    assert!(
        pages[1]
            .lines
            .iter()
            .any(|line| line_text(&notes_face(), line) == "2 Due")
    );
    separator(&pages[1]);
}

#[test]
fn dangling_reference_keeps_the_reason_and_the_other_note_renders() {
    // The second reference names an entry the part does not carry: it
    // keeps the honest reason at its body location, renders nothing,
    // and the resolved first reference still brings its note.
    let dir = TempDir::new("fn-dangling");
    let body = format!(
        "{}{}{}",
        body_paragraph("Testo"),
        paragraph(&format!("{}{}", run(RPR, "Nota"), reference("footnote", 1),)),
        paragraph(&format!(
            "{}{}",
            run(RPR, "Rotto"),
            reference("footnote", 3),
        )),
    );
    // Entry 3 exists but carries no paragraph: nothing can render.
    let entries = format!(
        "{}{}",
        footnote_entry(1, &paragraph(&run(RPR, " Uno"))),
        r#"<w:footnote w:id="3"/>"#,
    );
    let composed = compose(&dir, &body, Some(&footnotes_part(&entries)), None);

    assert_eq!(
        reasons(&composed),
        vec!["Footnote@body[2]".to_string()],
        "only the unresolvable reference keeps a reason"
    );
    let pages = &composed.document.pages;
    assert!(
        pages[0]
            .lines
            .iter()
            .any(|line| line_text(&notes_face(), line) == "1 Uno")
    );
    separator(&pages[0]);
}

#[test]
fn nested_reference_inside_a_note_keeps_the_reason_and_renders_the_note() {
    // A reference nested inside a note entry renders nothing (one
    // silent chunk) and reports one honest reason at the note's own
    // location - the rest of the note still composes.
    let dir = TempDir::new("fn-nested");
    let body = format!(
        "{}{}",
        body_paragraph("Testo"),
        paragraph(&format!("{}{}", run(RPR, "Nota"), reference("footnote", 1),)),
    );
    let note = footnote_entry(
        1,
        &paragraph(&format!(
            "{}{}{}",
            run(RPR, "Al"),
            reference("footnote", 9),
            run(RPR, "fa"),
        )),
    );
    let composed = compose(&dir, &body, Some(&footnotes_part(&note)), None);

    assert_eq!(
        reasons(&composed),
        vec!["Footnote@footnotes[1]".to_string()],
        "the nested reference owns one reason at the note location"
    );
    let pages = &composed.document.pages;
    assert!(
        pages[0]
            .lines
            .iter()
            .any(|line| line_text(&notes_face(), line) == "1Alfa")
    );
}

#[test]
fn the_note_mark_keeps_the_size_of_the_styles() {
    // R-27 (L-NOTEMARK): the mark ignores the font and the size its
    // run declares - the styles give them - and its full line counts
    // in the first line of the note.
    let small = RPR.replace(r#"w:val="22""#, r#"w:val="16""#);
    let mark = SUP_RPR.replace(r#"w:val="22""#, r#"w:val="16""#);
    let note = |id: i32| {
        let runs = format!("<w:r>{mark}<w:footnoteRef/></w:r>{}", run(&small, "ABA"));
        footnote_entry(id, &paragraph(&runs))
    };
    let notes = footnotes_part(&(note(1) + &note(2)));
    let body = run(RPR, "AB") + &reference("footnote", 1) + &reference("footnote", 2);
    let dir = TempDir::new("notes-mark-size");
    let composed = compose(&dir, &paragraph(&body), Some(&notes), None);
    let lines = &composed.document.pages[0].lines;
    let [.., first, second] = lines.as_slice() else {
        panic!("the page carries two notes");
    };
    // The line of the 11 pt style, not of the 8 pt runs.
    assert_eq!(second.baseline_tw.get() - first.baseline_tw.get(), 220);
}

#[test]
fn a_reference_after_equal_runs_keeps_its_note() {
    // L-RUNMERGE: the text before the reference is one stretch made of
    // three equal runs; the note still finds its page.
    let dir = TempDir::new("fn-equal-runs");
    let runs = ["No", "t", "a"].map(|text| run(RPR, text)).concat();
    let body = paragraph(&format!("{runs}{}", reference("footnote", 1)));
    let note = footnote_entry(1, &body_paragraph("Uno"));
    let composed = compose(&dir, &body, Some(&footnotes_part(&note)), None);
    let page = &composed.document.pages[0];
    separator(page);
    let texts: Vec<String> = page
        .lines
        .iter()
        .map(|line| line_text(&notes_face(), line))
        .collect();
    assert!(texts.iter().any(|text| text.ends_with("Uno")), "{texts:?}");
}

/// The x and the text of the runs of every note line, for notes made of
/// one-word paragraphs with the given properties.
fn note_runs(name: &str, notes: &[&[&str]]) -> Vec<Vec<(i32, String)>> {
    let dir = TempDir::new(name);
    let mut references = String::new();
    let mut entries = String::new();
    for (index, properties) in notes.iter().enumerate() {
        let id = index as u32 + 1;
        references += &paragraph(&(run(RPR, "Nota") + &reference("footnote", id)));
        let content: String = properties
            .iter()
            .map(|ppr| paragraph(&format!("<w:pPr>{ppr}</w:pPr>{}", run(RPR, "Uno"))))
            .collect();
        entries += &footnote_entry(id as i32, &content);
    }
    let level = concat!(
        r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
        r#"<w:lvlText w:val="%1."/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#
    );
    let numbering = format!(
        concat!(
            r#"<w:numbering xmlns:w="{}"><w:abstractNum w:abstractNumId="1">{}</w:abstractNum>"#,
            r#"<w:num w:numId="1"><w:abstractNumId w:val="1"/></w:num></w:numbering>"#
        ),
        support::W_NS,
        level
    );
    dir.write("Probe.ttf", &ttf(&notes_face()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&references)
        .with_styles(&styles())
        .with_numbering(&numbering)
        .with_footnotes(&footnotes_part(&entries));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let count: usize = notes.iter().map(|note| note.len()).sum();
    let mut lines: Vec<&RenderLine> = composed.document.pages[0].lines.iter().collect();
    lines.sort_by_key(|line| line.baseline_tw.get());
    lines[lines.len() - count..]
        .iter()
        .map(|line| {
            let runs = line.runs.iter().map(|run| {
                let alone = RenderLine {
                    runs: vec![run.clone()],
                    ..(*line).clone()
                };
                (run.x_tw.get() - 722, line_text(&notes_face(), &alone))
            });
            runs.collect()
        })
        .collect()
}

fn placed(runs: &[(i32, &str)]) -> Vec<(i32, String)> {
    runs.iter()
        .map(|(x, text)| (*x, text.to_string()))
        .collect()
}

#[test]
fn the_first_line_of_a_note_reads_its_indent() {
    // L-NOTEINDENT (R-27, `sonda281.py`).
    let first = r#"<w:ind w:firstLine="400"/>"#;
    let hanging = r#"<w:ind w:left="400" w:hanging="300"/>"#;
    let lines = note_runs("note-indent", &[&[first, first], &[hanging, hanging]]);
    let starts: Vec<i32> = lines.iter().map(|runs| runs[0].0).collect();
    assert_eq!(starts, [400, 400, 100, 100]);
}

#[test]
fn the_mark_takes_the_place_of_the_first_number_of_a_note() {
    // L-NOTENUM (R-27, `sonda281.py`): the number counts but the mark
    // stands in its place; the notes share one sequence.
    let item = r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#;
    let lines = note_runs("note-number", &[&[item, item], &["", item]]);
    assert_eq!(lines[0], placed(&[(360, "1"), (720, "Uno")]));
    assert_eq!(lines[1], placed(&[(360, "2."), (720, "Uno")]));
    assert_eq!(lines[2][0], (0, "2".to_string()));
    assert_eq!(lines[3], placed(&[(360, "3."), (720, "Uno")]));
}

#[test]
fn a_direct_superscript_does_not_reach_the_note_mark() {
    // L-NOTEMARK (`sonda281.py`): only the styles shape the mark.
    let dir = TempDir::new("note-direct-superscript");
    let body = paragraph(&(run(RPR, "Nota") + &reference("footnote", 1)));
    let mark = format!("<w:r>{SUP_RPR}<w:footnoteRef/></w:r>");
    let note = footnote_entry(1, &paragraph(&(mark + &run(RPR, "Uno"))));
    let composed = compose(&dir, &body, Some(&footnotes_part(&note)), None);
    let mark = &line_at(&composed.document.pages[0], 16074).runs[0];
    assert_eq!((mark.size_pt, mark.baseline_offset_tw.get()), (11.0, 0));
}

#[test]
fn the_named_style_shapes_every_note_mark() {
    // L-NOTEMARK (`sonda284.py`-`sonda286.py`): the style NAMED "footnote
    // reference" answers for every mark, whatever the run declares.
    let dir = TempDir::new("note-mark-style");
    let styled = |id: &str, name: &str, props: &str| {
        format!(
            r#"<w:style w:type="character" w:styleId="{id}"><w:name w:val="{name}"/><w:rPr>{props}</w:rPr></w:style>"#
        )
    };
    let extra = styled(
        "Rif",
        "footnote reference",
        r#"<w:vertAlign w:val="superscript"/>"#,
    ) + &styled("Big", "Big", r#"<w:sz w:val="44"/>"#);
    let sheet = styles().replace("</w:styles>", &format!("{extra}</w:styles>"));
    let marks = [
        "",
        r#"<w:rStyle w:val="Big"/>"#,
        r#"<w:color w:val="FF0000"/>"#,
    ];
    let mut body = String::new();
    let mut entries = String::new();
    for (index, mark) in marks.iter().enumerate() {
        let id = index as u32 + 1;
        body += &reference("footnote", id);
        let mark = format!("<w:r><w:rPr>{mark}</w:rPr><w:footnoteRef/></w:r>");
        entries += &footnote_entry(id as i32, &paragraph(&(mark + &run(RPR, "Uno"))));
    }
    dir.write("Probe.ttf", &ttf(&notes_face()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&paragraph(&(run(RPR, "Nota") + &body)))
        .with_styles(&sheet)
        .with_footnotes(&footnotes_part(&entries));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    for line in &lines[lines.len() - 3..] {
        let mark = &line.runs[0];
        assert_eq!((mark.size_pt, mark.baseline_offset_tw.get()), (6.4, 74));
        assert_eq!(mark.color, line.runs[1].color);
    }
}

/// L-NOTECUSTOM (R-27): the mark the author chose stands in the text and in
/// the note, and the note takes no number. LibreOffice probe `sonda668.py`.
#[test]
fn a_custom_mark_takes_the_place_of_the_number() {
    let marks = |mark: &str| {
        let dir = TempDir::new("fn-custom");
        let custom = format!(
            r#"<w:r>{SUP_RPR}<w:footnoteReference w:customMarkFollows="1" w:id="1"/>{mark}</w:r>"#
        );
        let body = paragraph(&format!(
            "{}{custom}{}{}",
            run(RPR, "Prima"),
            run(RPR, "Seconda"),
            reference("footnote", 2),
        ));
        let entries = format!(
            "{}{}",
            footnote_entry(1, &paragraph(&run(RPR, " Uno"))),
            footnote_entry(2, &paragraph(&run(RPR, " Due"))),
        );
        let composed = compose(&dir, &body, Some(&footnotes_part(&entries)), None);
        assert_eq!(reasons(&composed), Vec::<String>::new());
        let page = &composed.document.pages[0];
        let texts = page.lines.iter().map(|line| line_text(&notes_face(), line));
        texts.collect::<Vec<_>>()
    };
    assert_eq!(marks("<w:t>a</w:t>"), ["PrimaaSeconda1", "a Uno", "1 Due"]);
    assert_eq!(
        marks("<w:t>no</w:t>"),
        ["PrimanoSeconda1", "no Uno", "1 Due"]
    );
    assert_eq!(
        marks(""),
        ["Prima1Seconda2", "1 Uno", "2 Due"],
        "no mark follows"
    );
}

#[test]
fn a_note_draws_the_images_of_its_text() {
    // L-NOTEIMAGE (R-27, `sonda699.py`): the image stands in the line of
    // the note, its bottom on the baseline, and the text goes on beside it.
    let image = concat!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">"#,
        r#"<wp:extent cx="254000" cy="381000"/><wp:docPr id="1" name="i"/>"#,
        r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
        r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="i"/><pic:cNvPicPr/></pic:nvPicPr>"#,
        r#"<pic:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
        r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="254000" cy="381000"/></a:xfrm>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
        r#"</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
    );
    let office = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let names = concat!(
        r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#,
        r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
        r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
        r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" xmlns:w="#
    );
    let note = paragraph(&(run(RPR, "aa") + image + &run(RPR, "bb")));
    for kind in ["footnote", "endnote"] {
        let dir = TempDir::new(&format!("note-image-{kind}"));
        dir.write("Probe.ttf", &ttf(&notes_face()));
        let entry = footnote_entry(1, &note);
        let part = match kind {
            "footnote" => footnotes_part(&entry),
            _ => endnotes_part(&entry),
        }
        .replacen(" xmlns:w=", names, 1);
        let rels = format!(
            concat!(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
                r#"<Relationship Id="rId1" Type="{}/image" Target="media/image1.png"/></Relationships>"#
            ),
            office
        );
        let spec = DocxSpec::a4(&[])
            .with_extra_body(&paragraph(&(run(RPR, "a") + &reference(kind, 1))))
            .with_styles(&styles())
            .with_media("word/media/image1.png", support::flat_png(4, 4, 2, 0x7B))
            .with_media(&format!("word/_rels/{kind}s.xml.rels"), rels.into_bytes());
        let spec = match kind {
            "footnote" => spec.with_footnotes(&part),
            _ => spec.with_endnotes(&part),
        };
        let docx = dir.write("input.docx", &docx_bytes(&spec));
        let engine = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds");
        let composed = engine.compose(&docx).expect("the fixture composes");
        assert_eq!(reasons(&composed), Vec::<String>::new(), "{kind}");
        let lines = &composed.document.pages[0].lines;
        let texts = lines.iter().map(|line| line_text(&notes_face(), line));
        let texts = texts.collect::<Vec<_>>();
        assert_eq!(
            lines.len(),
            2,
            "{kind}: the reference and the note, {texts:?}"
        );
        let note = &lines[1];
        assert_eq!(note.images.len(), 1, "{kind}");
        let image = &note.images[0];
        assert_eq!((image.width_tw.get(), image.height_tw.get()), (400, 600));
        assert!(line_text(&notes_face(), note).ends_with("aabb"), "{kind}");
        // The line is as tall as the image.
        assert!(note.baseline_tw.get() - 600 >= lines[0].baseline_tw.get());
    }
}
