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

//! L1 tests of the math zones inside table cells (T31c, paper-quality
//! series): the T27b perimeter left cell zones uncomposed with the
//! honest `Feature::Math` reason — zero instances then, but the
//! papers carry them by the dozens (the T31 passo-0 census: 06399
//! has 22 zones inside `w:tc`, 30231 has 21, both zone-only and
//! mixed text+zone paragraphs). The law is the BODY's own inline
//! flow (T27b display form + the T29c graft): a zone composes on the
//! cell box, grafts onto the previous text line when there is room,
//! and the text after continues on that line. The zone-element
//! reason discharges when the zone composes; the out-of-perimeter
//! constructs keep theirs. The guard failure keeps the honest
//! pilcrow + reason (the hermetic fixtures without the math faces).

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One probe run at 11 pt.
#[track_caller]
fn run(text: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r>"#,
        ),
        text
    )
}

/// One table: a single 4000-tw column, one row, one cell carrying
/// the given paragraph XML.
#[track_caller]
fn one_cell_table(paragraph_xml: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        paragraph_xml
    )
}

/// Composes a document whose body carries one paragraph ("Body
/// text", body[0]) and the table (body[1]) with the math faces when
/// `with_math_faces`.
#[track_caller]
fn fixture(dir: &TempDir, table: &str, with_math_faces: bool) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    if with_math_faces {
        dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
        dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    }
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(table)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The decision reasons as "Debug-of-feature@location" strings.
#[track_caller]
fn reasons(composed: &Composed) -> Vec<String> {
    match &composed.decision {
        FallbackDecision::Convert => Vec::new(),
        FallbackDecision::Fallback(list) => list
            .iter()
            .map(|reason| format!("{:?}@{}", reason.feature, reason.location))
            .collect(),
    }
}

#[test]
fn zone_only_cell_composes_the_zone() {
    // The paper shape 30231 (12 zone-only cell paragraphs): the
    // paragraph is only the zone - it composes on its own line (the
    // T27b display form) and the zone-element reason discharges.
    let dir = TempDir::new("cell-math-only");
    let paragraph = "<w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p>";
    let composed = fixture(&dir, &one_cell_table(paragraph), true);
    assert_eq!(composed.tables.len(), 1, "one table");
    let cell = &composed.tables[0].rows[0].cells[0];
    assert_eq!(cell.paragraphs.len(), 1, "one cell paragraph");
    let paragraph = &cell.paragraphs[0];
    assert_eq!(
        paragraph.lines.len(),
        1,
        "the zone owns one line (not the T27a pilcrow)"
    );
    assert_eq!(
        paragraph.lines[0].math.len(),
        1,
        "the zone renders on its line"
    );
    assert_eq!(
        paragraph.lines[0].math[0].atoms.len(),
        1,
        "the x atom composes"
    );
    assert!(
        reasons(&composed)
            .iter()
            .all(|reason| !reason.contains("Math")),
        "the zone-element reason discharges: {:?}",
        reasons(&composed)
    );
}

#[test]
fn mixed_cell_grafts_the_zone_onto_the_text() {
    // The paper shape 06399 (8 mixed cell paragraphs): text, zone,
    // text in one paragraph - the zone grafts onto the text line
    // (the T29c inline-flow law) and the text after continues on
    // that line.
    let dir = TempDir::new("cell-math-mixed");
    let paragraph = format!(
        concat!(
            r#"<w:p>{}"#,
            r#"<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>"#,
            r#"{}</w:p>"#,
        ),
        run("a "),
        run(" b"),
    );
    let composed = fixture(&dir, &one_cell_table(&paragraph), true);
    let cell = &composed.tables[0].rows[0].cells[0];
    assert_eq!(cell.paragraphs.len(), 1, "one cell paragraph");
    let paragraph = &cell.paragraphs[0];
    assert_eq!(
        paragraph.lines.len(),
        1,
        "text, zone and post share one line"
    );
    let line = &paragraph.lines[0];
    assert_eq!(line.math.len(), 1, "the zone grafts");
    assert_eq!(line.math[0].atoms.len(), 1, "the x atom composes");
    assert_eq!(
        line.runs.len(),
        2,
        "the pre and the post text runs share the graft line"
    );
    assert_eq!(line.glyphs.len(), 4, "a, space, space, b on the graft line");
    assert!(
        reasons(&composed)
            .iter()
            .all(|reason| !reason.contains("Math")),
        "the zone-element reason discharges: {:?}",
        reasons(&composed)
    );
}

#[test]
fn guard_failure_keeps_the_honest_pilcrow_and_reason() {
    // Without the math faces in the store the zone does not compose
    // (the T27a honest behavior, unchanged): the pilcrow line and
    // the table-level `Feature::Math` reason at the body location.
    let dir = TempDir::new("cell-math-guard");
    let paragraph = "<w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p>";
    let composed = fixture(&dir, &one_cell_table(paragraph), false);
    let cell = &composed.tables[0].rows[0].cells[0];
    let paragraph = &cell.paragraphs[0];
    assert_eq!(paragraph.lines.len(), 1, "the pilcrow line");
    assert!(
        paragraph.lines[0].math.is_empty(),
        "no zone composes without the math faces"
    );
    assert!(
        reasons(&composed)
            .iter()
            .any(|reason| reason.contains("Math") && reason.contains("body[1]")),
        "the honest reason at the table's body location: {:?}",
        reasons(&composed)
    );
}
