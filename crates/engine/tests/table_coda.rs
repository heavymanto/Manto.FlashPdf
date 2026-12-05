// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! LARGE (DOCX-NEW2, verbale-large.md par. 11): the EMPTY CODA
//! paragraph after a table consumes its full box in LibreOffice -
//! the pilcrow line at the RESOLVED line rule plus its `w:spacing
//! w:after` (measured on the large-document replica: LO 24.13 pt
//! vs our 16.15 pt, the whole -8 pt drift of the p9 fit that
//! shifts the pagination). The corpus carries ZERO empty codas
//! after tables (census `large_coda_census.py`) - the fix is
//! byte-immune by construction.
//!
//! The tests are differential (coda vs coda, one property at a
//! time), so they are independent of the probe face's metrics:
//! - the LINE RULE: a coda at `line 276` moves the following
//!   text by exactly 0.15 x single more than a coda at `line 240`
//!   (the pilcrow line reads the paragraph's resolved rule);
//! - the AFTER: a coda with `after 200` moves the following text
//!   by exactly 200 tw more than one with `after 0`.
//!
//! RED stage: runtime - the coda's contribution is short of both
//! terms today (the measured -160 tw).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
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

fn cell(txt: &str) -> String {
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p>{}</w:p></w:tc>"#,
        ),
        run(txt)
    )
}

fn table() -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>"#,
        ),
        cell("uno"),
        cell("due"),
        cell("tre"),
        cell("quattro")
    )
}

/// The coda: an EMPTY paragraph, with caller-chosen spacing.
fn coda(line: i32, after: i32) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:after="{after}" w:line="{line}" w:lineRule="auto"/></w:pPr></w:p>"#
    )
}

fn text_para() -> String {
    format!("<w:p>{}</w:p>", run("dopo la coda"))
}

fn compose(dir: &TempDir, body: &str) -> i32 {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(body)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    // The baseline of the LAST line of the trailing text paragraph
    // (the "dopo la coda" line - the deepest non-empty line on
    // page 1).
    let mut last = None;
    for line in &composed.document.pages[0].lines {
        if !line.runs.is_empty() {
            last = Some(line.baseline_tw.get());
        }
    }
    last.expect("the trailing text line renders")
}

#[test]
fn the_coda_line_reads_the_resolved_line_rule() {
    // A coda at `line 276` moves the following text by exactly
    // 0.15 x single (220 tw at the probe face) more than a coda
    // at `line 240` - the pilcrow line honors the paragraph's
    // rule (the LO replica: the coda consumes its full line).
    let a = compose(
        &TempDir::new("coda-240"),
        &(table() + &coda(240, 0) + &text_para()),
    );
    let b = compose(
        &TempDir::new("coda-276"),
        &(table() + &coda(276, 0) + &text_para()),
    );
    assert_eq!(b - a, 33, "276 vs 240 on the coda: 0.15 x 220 = 33 tw");
}

#[test]
fn the_coda_after_moves_the_following_text() {
    // A coda with `after 200` moves the following text by exactly
    // 200 tw more than one with `after 0` (the R-04 boundary the
    // empty paragraph owns).
    let a = compose(
        &TempDir::new("coda-after0"),
        &(table() + &coda(240, 0) + &text_para()),
    );
    let b = compose(
        &TempDir::new("coda-after200"),
        &(table() + &coda(240, 200) + &text_para()),
    );
    assert_eq!(b - a, 200, "the coda's after joins the boundary");
}

/// The NAKED coda: an EMPTY paragraph with NO pPr - it inherits
/// the document defaults (the large-document shape: `<w:p/>`
/// reading docDefaults line 276 / after 200).
fn naked_coda() -> String {
    "<w:p/>".to_owned()
}

/// docDefaults like the large-document: line 276, after 200.
fn styles_large_defaults() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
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

fn compose_with(dir: &TempDir, body: &str, styles: String) -> i32 {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(body)
                .with_styles(&styles),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let mut last = None;
    for line in &composed.document.pages[0].lines {
        if !line.runs.is_empty() {
            last = Some(line.baseline_tw.get());
        }
    }
    last.expect("the trailing text line renders")
}

#[test]
fn the_last_cell_after_lives_below_the_table() {
    // L-TBLEXIT (the large-document law, measured on the minimal
    // package): the LAST cell paragraph's `w:spacing w:after`
    // renders BELOW the table - the paragraph following the table
    // anchors past it. For the inner rows the placement is
    // equivalent (the boundary absorbs it, T31i-c1); at the exit
    // it shows: a table whose cells carry after=400 moves the
    // following text 400 tw below one whose cells carry after=0
    // (LO 22.22 vs 2.22 measured). Our exit drops it today.
    let after = |tw: i32| {
        format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
                r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
                r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
                r#"<w:p><w:pPr><w:spacing w:after="{}"/></w:pPr><w:r><w:t>uno</w:t></w:r></w:p></w:tc>"#,
                r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
                r#"<w:p><w:pPr><w:spacing w:after="{}"/></w:pPr><w:r><w:t>due</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
            ),
            tw, tw
        )
    };
    let a = compose(&TempDir::new("exit-after0"), &(after(0) + &text_para()));
    let b = compose(&TempDir::new("exit-after400"), &(after(400) + &text_para()));
    assert_eq!(
        b - a,
        400,
        "the last cells' after renders below the table (the exit reserves it)"
    );
}

#[test]
fn the_naked_coda_reads_the_document_defaults() {
    // The large-document law: a NAKED `<w:p/>` after a table
    // inherits the docDefaults (line 276 / after 200, the shape
    // measured on the LO replica: the coda consumes its full
    // line at the resolved rule plus its after). The EXPLICIT
    // coda already honors both (the two tests above) - the naked
    // one must too, reading the same values through the
    // resolution chain.
    let naked = compose_with(
        &TempDir::new("coda-naked"),
        &(table() + &naked_coda() + &text_para()),
        styles_large_defaults(),
    );
    let explicit = compose_with(
        &TempDir::new("coda-explicit"),
        &(table() + &coda(276, 200) + &text_para()),
        styles_large_defaults(),
    );
    assert_eq!(
        naked, explicit,
        "the naked coda resolves to the same box as the explicit one (docDefaults line 276 + after 200)"
    );
}
