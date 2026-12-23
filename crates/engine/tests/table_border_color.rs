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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the L-BORDERCOLOR law (G3 diag-c3 verbale §4,
//! `TMP\g3\diag-c3\verbale.md` "bordi di tabella colorati resi
//! neri"; hunt raccomandato `TMP\g3\shdset\verbale-passo0.md` §4
//! punto 1). The declared lacuna in `compose.rs` ("stroke colors
//! stay `None`... every measured border is `auto` or `000000`") is
//! contradicted by the park: L4-163 declares 550 `AEAAAA` borders,
//! L4-135 `BFBFBF` (the insideH filetti of the 166-row table, the
//! dominant ink of its 0.55 ssim - LO band mean 200.8 vs our black
//! 38.7), L5-204 `323E4F`, L4-122/L4-147 `FFFFCC`.
//!
//! The law: the table border colors (`w:tblBorders`/`w:tcBorders`,
//! direct and through the style chain - the parser vocabulary
//! already carries `Border.color` since T28j/T28k) propagate to the
//! emission through the SAME winner the thickness follows: the
//! shared-edge conflict (T28k law L2) resolves to one winner, the
//! winner's color rides the pen; a `nil`/absent side and an
//! undeclared or `auto` color keep the Word black default
//! (`None`, the D7 mirror of T12c). The emission is the floor-safe
//! channel of T12b (the pdf-out stroke law already reads
//! `RenderTableStroke::color`).
//!
//! The merge key of the contiguous stroke runs gains the color:
//! adjacent bands of equal thickness but different colors draw TWO
//! strokes (a red cell side over a gray insideV never paints the
//! whole column gray).
//!
//! Exposure (census `TMP\g3\bordercolor\census_bordercolor.py`):
//! the certified 128 park declares ZERO explicit non-auto border
//! colors on referenced tables (direct tblBorders 0, direct
//! tcBorders 0, referenced style chain 0, tblStylePr 0) - the law
//! is byte-inert on the frozen corpus by construction. The G3
//! reservoir carries 31+42+12 files, DOCX-NEW 23+23+15.
//!
//! RED stage: runtime - the colors reach the resolved borders today
//! but `render_table` emits every pen with `color: None`.

mod support;

use std::path::PathBuf;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the T17e fixture, verbatim (T28k).
fn styles() -> String {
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
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Grigliatabella">"#,
            r#"<w:name w:val="Table Grid"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:tblPr><w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One probe run at 11 pt.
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

fn para(text: &str) -> String {
    format!("<w:p>{}</w:p>", run(text))
}

/// One cell with raw `w:tcPr` properties.
fn cell_pr(paragraphs: &str, tcpr: &str) -> String {
    format!(
        concat!(r#"<w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/>{}</w:tcPr>{}</w:tc>"#,),
        tcpr, paragraphs
    )
}

fn cell(paragraphs: &str) -> String {
    cell_pr(paragraphs, "")
}

fn row(cells: &str) -> String {
    format!("<w:tr>{cells}</w:tr>")
}

/// The 2x2 probe table with DIRECT `w:tblBorders` in `w:tblPr`
/// (schema order: after `w:tblW`, before `w:tblLayout`).
fn table(grid: &[i32], rows: &str, borders: &str) -> String {
    let cols: String = grid
        .iter()
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/>{}<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid>{}</w:tblGrid>{}</w:tbl>"#,
        ),
        borders, cols, rows
    )
}

/// The direct colored border set: the navy of L5-204 on the top and
/// left, the gray of L4-135 on the bottom, right and insideH, the
/// gray of L4-163 on insideV.
const COLORED: &str = concat!(
    r#"<w:tblBorders>"#,
    r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="323E4F"/>"#,
    r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="323E4F"/>"#,
    r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>"#,
    r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>"#,
    r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>"#,
    r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="AEAAAA"/>"#,
    r#"</w:tblBorders>"#,
);

/// The same border set with the Word default colors (`auto`).
const AUTO: &str = concat!(
    r#"<w:tblBorders>"#,
    r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
    r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
    r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
    r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
    r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
    r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
    r#"</w:tblBorders>"#,
);

/// A red cell side: the first cell's `w:right` (a `w:tcBorders`
/// channel over the gray insideV).
const RED_RIGHT: &str =
    r#"<w:tcBorders><w:right w:val="single" w:sz="4" w:space="0" w:color="FF0000"/></w:tcBorders>"#;

fn fixture(tag: &str, body: &str) -> (TempDir, PathBuf, Engine) {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec!["Body text".to_string()],
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media: Vec::new(),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    (dir, docx, engine)
}

fn pdf_color(r: u8, g: u8, b: u8) -> Option<pdf_out::Color> {
    Some(pdf_out::Color {
        r: f64::from(r) / 255.0,
        g: f64::from(g) / 255.0,
        b: f64::from(b) / 255.0,
    })
}

/// Every `r g b RG` op of the PDF's page content streams, parsed
/// like a consumer would (T12b: the nearest byte of each channel).
fn stroke_rgb_ops(pdf: &[u8]) -> Vec<(u8, u8, u8)> {
    let byte = |value: f64| (value * 255.0).round() as u8;
    let mut ops = Vec::new();
    for payload in content_streams(pdf) {
        let text = String::from_utf8_lossy(&payload);
        let mut nums: Vec<f64> = Vec::new();
        for token in text.split_whitespace() {
            if token == "RG" {
                if nums.len() >= 3 {
                    let n = &nums[nums.len() - 3..];
                    ops.push((byte(n[0]), byte(n[1]), byte(n[2])));
                }
                nums.clear();
            } else if let Ok(value) = token.parse::<f64>() {
                nums.push(value);
            } else {
                nums.clear();
            }
        }
    }
    ops
}

/// The inflated streams that look like page content (`BT` present).
fn content_streams(pdf: &[u8]) -> Vec<Vec<u8>> {
    let mut streams = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel) = find(&pdf[cursor..], b"stream") {
        let at = cursor + rel;
        cursor = at + b"stream".len();
        // A match inside `endstream` (or inside a binary payload
        // after a missed end) is not a stream start.
        if at >= 3 && &pdf[at - 3..at] == b"end" {
            continue;
        }
        let start = at + b"stream".len();
        let start = start + line_skip(&pdf[start.min(pdf.len())..]);
        let Some(end_rel) = find(&pdf[start..], b"endstream") else {
            break;
        };
        let mut payload = &pdf[start..start + end_rel];
        payload = payload
            .strip_suffix(b"\r\n")
            .or_else(|| payload.strip_suffix(b"\n"))
            .or_else(|| payload.strip_suffix(b"\r"))
            .unwrap_or(payload);
        // The owning object's dict: since the last `endobj`.
        let dict_start = pdf[..at]
            .windows(6)
            .rposition(|w| w == b"endobj")
            .map(|p| p + 6)
            .unwrap_or(0);
        if find(&pdf[dict_start..at], b"/FlateDecode").is_some() {
            use std::io::Read;
            let mut inflated = Vec::new();
            if flate2::read::ZlibDecoder::new(payload)
                .read_to_end(&mut inflated)
                .is_ok()
                && inflated.windows(2).any(|w| w == b"BT")
            {
                streams.push(inflated);
            }
        } else if payload.windows(2).any(|w| w == b"BT") {
            streams.push(payload.to_vec());
        }
        cursor = start + end_rel;
    }
    streams
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn line_skip(bytes: &[u8]) -> usize {
    if bytes.starts_with(b"\r\n") {
        2
    } else if bytes.starts_with(b"\n") || bytes.starts_with(b"\r") {
        1
    } else {
        0
    }
}

#[test]
fn declared_border_colors_flow_to_the_strokes() {
    // The 2x2 probe table (the double_border geometry: text left
    // 720, L = 612, X1 = 2612, R = 4612): the direct colored
    // tblBorders feed every emission site, and one red `w:tcBorders`
    // side wins the shared interior edge of the first band (the
    // T28k law L2 conflict: the tie keeps the first side - the
    // cell's own red over the inherited gray insideV).
    let (_dir, docx, engine) = fixture(
        "bordercolor-colored",
        &table(
            &[2000, 2000],
            &(row(&(cell_pr(&para("alpha"), RED_RIGHT) + &cell(&para("beta"))))
                + &row(&(cell(&para("gamma")) + &cell(&para("delta"))))),
            COLORED,
        ),
    );
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a colored border is no fallback reason"
    );
    let table_ref = &composed.document.pages[0].tables[0];

    // The horizontals (y order): top exterior navy, interior BFBFBF,
    // closing BFBFBF.
    let mut horizontals = table_ref.horizontals.clone();
    horizontals.sort_by_key(|stroke| stroke.top_tw.get());
    assert_eq!(
        horizontals
            .iter()
            .map(|stroke| stroke.color)
            .collect::<Vec<_>>(),
        vec![
            pdf_color(0x32, 0x3E, 0x4F),
            pdf_color(0xBF, 0xBF, 0xBF),
            pdf_color(0xBF, 0xBF, 0xBF),
        ],
        "the declared colors ride the horizontal pens"
    );

    // The verticals ((x, y0) order): the outer left navy, the
    // interior edge SPLIT - the first band red (the tcBorders
    // winner), the second gray - the outer right BFBFBF. A merge
    // key without the color would paint the whole column gray.
    let mut verticals = table_ref.verticals.clone();
    verticals.sort_by_key(|vertical| (vertical.x_tw.get(), vertical.y0_tw.get()));
    assert_eq!(
        verticals
            .iter()
            .map(|vertical| vertical.color)
            .collect::<Vec<_>>(),
        vec![
            pdf_color(0x32, 0x3E, 0x4F),
            pdf_color(0xFF, 0x00, 0x00),
            pdf_color(0xAE, 0xAA, 0xAA),
            pdf_color(0xBF, 0xBF, 0xBF),
        ],
        "the declared colors ride the vertical pens, the shared edge split by color"
    );

    // The emission: every pen draws at its floor-safe color (T12b
    // consumer semantics - the nearest byte of each channel).
    let conversion = engine.convert(&docx).expect("the fixture converts");
    let mut ops = stroke_rgb_ops(&conversion.pdf);
    ops.sort_unstable();
    assert_eq!(
        ops,
        vec![
            (0x32, 0x3E, 0x4F),
            (0x32, 0x3E, 0x4F),
            (0xAE, 0xAA, 0xAA),
            (0xBF, 0xBF, 0xBF),
            (0xBF, 0xBF, 0xBF),
            (0xBF, 0xBF, 0xBF),
            (0xFF, 0x00, 0x00),
        ],
        "the content stream carries the seven colored pens"
    );
}

#[test]
fn colorless_borders_stay_word_black() {
    // The pin: the same table with `auto` colors (and no cell
    // override) keeps today's emission - every stroke `None` at the
    // composed level, black `RG` ops in the content stream.
    let (_dir, docx, engine) = fixture(
        "bordercolor-auto",
        &table(
            &[2000, 2000],
            &(row(&(cell(&para("alpha")) + &cell(&para("beta"))))
                + &row(&(cell(&para("gamma")) + &cell(&para("delta"))))),
            AUTO,
        ),
    );
    let composed: Composed = engine.compose(&docx).expect("the fixture composes");
    let table_ref = &composed.document.pages[0].tables[0];
    for stroke in &table_ref.horizontals {
        assert_eq!(stroke.color, None, "an auto color keeps the Word black");
    }
    for vertical in &table_ref.verticals {
        assert_eq!(vertical.color, None, "an auto color keeps the Word black");
    }

    let conversion = engine.convert(&docx).expect("the fixture converts");
    let ops = stroke_rgb_ops(&conversion.pdf);
    assert_eq!(
        ops.len(),
        6,
        "the plain 2x2 grid draws six pens (no color split)"
    );
    assert!(
        ops.iter().all(|&(r, g, b)| r == 0 && g == 0 && b == 0),
        "every pen stays black, got {ops:?}"
    );
}
