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

//! L-TBLHEADER-STYLE, engine feed (G3 lotto 33, bucket WRAP-CELLA
//! - verbale `TMP\g3\wt-wrapcella\verbale.md` RED-2, ratifica
//!   differita): row 0 of a table whose style's firstRow condition
//!   (look-selected) carries `w:trPr/w:tblHeader` gets the header
//!   flag - the T28c laws L5/L6 machine then repeats it on every
//!   continuation page exactly like a direct flag. The L4-161
//!   numbers: 11 tripletta tables, 5 repetitions, +62 words (the
//!   whole recall deficit of the document).
//!
//! RED stage: runtime - the flag feed reads the model row's own
//! `w:trPr` only (`row.tbl_header`), so a style-borne header
//! never flags and nothing repeats.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const LOOK_ON: &str = concat!(
    r#"<w:tblLook w:val="04A0" w:firstColumn="1" w:firstRow="1" w:lastColumn="0""#,
    r#" w:lastRow="0" w:noHBand="0" w:noVBand="1"/>"#,
);
const LOOK_OFF: &str = concat!(
    r#"<w:tblLook w:val="0400" w:firstColumn="0" w:firstRow="0" w:lastColumn="0""#,
    r#" w:lastRow="0" w:noHBand="0" w:noVBand="1"/>"#,
);

/// The DHSCtable shape of L4-161 (the style declares the header
/// in its firstRow condition) on the probe corpus styles.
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
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Hdr">"#,
            r#"<w:name w:val="Hdr"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:trPr><w:tblHeader/></w:trPr>"#,
            r#"</w:tblStylePr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// The L4-161 tripletta in miniature: row 0 is the styled header
/// (NO direct tblHeader - the row's trPr carries only the
/// height, like the real one carries its cnfStyle), row 1 is a
/// tall body row whose first cell overflows the page. The header
/// word lives in the SECOND column (x 4722) so the repetition is
/// visible: only the header ever writes there on page 2.
fn body(look: &str, filler_paragraphs: usize) -> String {
    let header_cells = format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
        ),
        para("AAAA"),
        para("HEAD")
    );
    let filler = (0..filler_paragraphs)
        .map(|n| para(&format!("fillerword{n:03}")))
        .collect::<String>();
    let body_cells = format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
        ),
        filler,
        para("BBBB")
    );
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Hdr"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/>{look}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="6000"/></w:tblGrid>"#,
            r#"<w:tr><w:trPr><w:trHeight w:val="113"/></w:trPr>{header_cells}</w:tr>"#,
            r#"<w:tr>{body_cells}</w:tr></w:tbl>"#,
        ),
        look = look,
        header_cells = header_cells,
        body_cells = body_cells
    )
}

fn compose(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: Vec::new(),
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media: Vec::new(),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// Whether any line of the page starts at the given x.
fn has_line_at(composed: &Composed, page: usize, x: i32) -> bool {
    composed.document.pages[page]
        .lines
        .iter()
        .any(|line| line.runs[0].x_tw.get() == x)
}

#[test]
fn a_styled_firstrow_tblheader_flags_row_zero() {
    let dir = TempDir::new("hdrsty-flag");
    let composed = compose(&dir, &body(LOOK_ON, 80));
    let rows = &composed.tables[0].rows;
    assert!(rows[0].tbl_header, "row 0 carries the style-borne flag");
    assert!(!rows[1].tbl_header, "the flag is firstRow-only (row 0)");
}

#[test]
fn the_styled_header_repeats_on_the_continuation_page() {
    // 80 filler paragraphs overflow the A4 text area, so the
    // table continues on page 2 - the repeated header writes its
    // second-column line at x 4722 there (612 + 4000 + 110),
    // where no filler line ever sits.
    let dir = TempDir::new("hdrsty-repeat");
    let composed = compose(&dir, &body(LOOK_ON, 80));
    assert!(
        composed.document.pages.len() >= 2,
        "the tall row continues: {} pages",
        composed.document.pages.len()
    );
    assert!(
        has_line_at(&composed, 1, 4722),
        "the styled header repeats on page 2"
    );
}

#[test]
fn a_styled_firstrow_tblheader_needs_the_look() {
    // The probe `no-hdr-look0`: the look alone never repeats
    // (tblheader_default.py) - and the style-borne flag needs the
    // look to select firstRow, like every conditional format.
    let dir = TempDir::new("hdrsty-lookoff");
    let composed = compose(&dir, &body(LOOK_OFF, 80));
    assert!(
        !composed.tables[0].rows[0].tbl_header,
        "firstRow=0 leaves the flag off"
    );
    assert!(
        composed.document.pages.len() < 2 || !has_line_at(&composed, 1, 4722),
        "nothing repeats without the look"
    );
}

#[test]
fn a_style_without_the_condition_never_flags() {
    // Control: the same table referencing the plain grid style
    // (no tblStylePr) keeps the flag off - only the direct
    // `w:tblHeader` (pinned by the T28c suite) or the style's
    // firstRow condition set it.
    let dir = TempDir::new("hdrsty-plain");
    let plain = body(LOOK_ON, 80).replace(r#"<w:tblStyle w:val="Hdr"/>"#, "");
    let composed = compose(&dir, &plain);
    assert!(!composed.tables[0].rows[0].tbl_header);
}
