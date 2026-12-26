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

//! L1 test of the cell math line's room floor (T31i-c-3, law
//! L-CELLMATH-ROOM; ratifica differita): LibreOffice renders an
//! OMML zone as its own formula object whose line height at the
//! base size is FIXED at 290 tw (14.5 pt) - independent of the
//! ambient font size (the dd20/dd28 mutations of the real
//! 2608.30231v1: the transition-table rows keep the 18.1 pt pitch
//! = 290 + 2x36 spacing at a 10 pt AND at a 12 pt ambient) and of
//! the run sizes (the msz20 probe: explicit `w:rPr sz 20` on the
//! runs changes nothing; the synthetic s24/s48 pair renders
//! byte-identical pitches). The arrow removal probe (noarrow)
//! exonerates the fallback face. Our cell math line carried the
//! zone's hhea room (276 tw at 12 pt) - 14 tw short per row.
//!
//! Census of immunity: the T31c passo-0 census found cell math
//! zones only in the papers (06399 x22, 30231 x21) - the corpus
//! has zero, the byte and raster gates are immune by construction.
//!
//! RED stage: runtime - the cell math line's metrics total
//! (ascent + descent) reads 276 tw where the law floors it at 290.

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
            r#"<w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    )
}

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

#[test]
fn the_cell_math_line_room_is_floored_at_290_tw() {
    // A zone-only cell paragraph at the real italic hhea (1825 /
    // -443 / 87, upem 2048) at 12 pt: the zone's own room is
    // A 11.203125 + D 2.595703 = 13.8 pt = 276 tw - the law floors
    // the CELL line at 290 tw (LibreOffice's formula-object line
    // height), the ascent carrying the 14 tw difference.
    let dir = TempDir::new("cell-room");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut italic = FaceSpec::math_italic();
    italic.hhea = (1825, -443, 87);
    dir.write("LiberationSerif-Italic.ttf", &ttf(&italic));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    let paragraph = "<w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p>";
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(&one_cell_table(paragraph))
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let cell = &composed.tables[0].rows[0].cells[0];
    let paragraph = &cell.paragraphs[0];
    assert_eq!(paragraph.lines.len(), 1, "the zone owns one line");
    let metrics = &paragraph.flow_lines[0].metrics;
    let total_tw =
        (metrics.ascent_pt * 20.0).round() as i32 + (metrics.descent_pt * 20.0).round() as i32;
    assert_eq!(
        total_tw, 290,
        "the cell math line room floors at 290 tw (the LibreOffice \
         formula-object line height): ascent {} descent {}",
        metrics.ascent_pt, metrics.descent_pt
    );
}
