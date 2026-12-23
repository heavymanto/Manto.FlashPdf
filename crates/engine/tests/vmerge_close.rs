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

//! G3 (lotto 22, law L-VMERGE-CLOSE): when a vMerge region is NOT
//! closed by the in-fragment walk, the discriminant is the NEXT
//! TABLE row (`rows[last_ri + 1]`, beyond the fragment):
//!
//! * a non-continue row (or the table's end) means the region
//!   CLOSES exactly at the fragment boundary - the vAlign box is
//!   the FULL PLACED REGION (the restart row's content top to the
//!   last placed continue's content bottom). The 'Lif' signature:
//!   LibreOffice centers the label 17.45pt below our top anchor on
//!   L4-121 p2 (`TMP\g3\wt-vmergeclose\verbale-passo0.md`).
//! * a continue row means the fragment CUTS the region - the box is
//!   the LAST PLACED ROW ALONE. The 'Mt1g' signature (-5.7pt) and
//!   the fG probe: a 3-row region cut after one continue centers
//!   its label on the FIRST CONTINUE row (LO 724.24 = that row's
//!   center), never on the placed 2-row extent.
//!
//! The bottom reading anchors at the same box's floor (the fE
//! probe). The matrix: `TMP\g3\wt-vmergeclose\fix\` (m0, fB, fC,
//! fD, fE, fG - LO deterministic across reruns).
//!
//! The assertions are uniform and measurable in-fixture: every
//! region's label lands where a same-valign PLAIN cell of the
//! reference row lands (the col-2 markers), so the expected values
//! never depend on hand-computed twips:
//!
//! * cut region -> the label equals col-2 of the LAST PLACED row;
//! * closed region (mid-page, boundary, table end) -> the label
//!   equals the average of col-2 of the first and last placed rows
//!   (the region's center; the mid-page form is the pre-existing
//!   C3c law and pins it against collateral damage);
//! * bottom fixture -> the label equals col-2 (bottom) of the last
//!   placed row for every shape (the region floor IS the last row's
//!   floor).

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
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// Two letters, unique per index (the probe face maps letters).
fn code(i: usize) -> String {
    format!(
        "{}{}",
        (b'a' + (i % 26) as u8) as char,
        (b'a' + (i / 26) as u8) as char
    )
}

fn p(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240""#,
            r#" w:lineRule="auto"/><w:jc w:val="left"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="24"/></w:rPr><w:t>{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// One table row: col 0 the vMerge cell (`tcpr0` the vMerge/vAlign
/// declarations, `paras0` the cell content), col 1 a vAlign-top
/// marker, col 2 a `col2_valign` marker. `trHeight` 460 gives the
/// row the slack the centering reads (the L4-121 geometry).
fn tr(tcpr0: &str, paras0: &str, row_index: usize, col2_valign: &str) -> String {
    let marker = code(row_index);
    format!(
        concat!(
            r#"<w:tr><w:trPr><w:trHeight w:val="460" w:hRule="exact"/></w:trPr>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/>{}</w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/>"#,
            r#"<w:vAlign w:val="top"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/>"#,
            r#"<w:vAlign w:val="{}"/></w:tcPr>{}</w:tc></w:tr>"#,
        ),
        tcpr0,
        paras0,
        p(&format!("m{marker}")),
        col2_valign,
        p(&format!("n{marker}")),
    )
}

/// A vMerge region of `n_rows` rows: the restart cell carries the
/// label and `col0_valign`; the continues are empty.
fn region_rows(
    label: &str,
    n_rows: usize,
    first_row: usize,
    col0_valign: &str,
    col2_valign: &str,
) -> String {
    let mut out = String::new();
    for k in 0..n_rows {
        let (tcpr0, paras0) = if k == 0 {
            (
                format!(
                    r#"<w:vMerge w:val="restart"/><w:vAlign w:val="{}"/>"#,
                    col0_valign
                ),
                p(label),
            )
        } else {
            (
                "<w:vMerge/>".to_string(),
                r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr></w:p>"#.to_string(),
            )
        };
        out.push_str(&tr(&tcpr0, &paras0, first_row + k, col2_valign));
    }
    out
}

fn table(body: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/>"#,
            r#"<w:gridCol w:w="3000"/></w:tblGrid>{}</w:tbl>"#,
        ),
        body
    )
}

/// The custom page: the text height is an exact multiple of the row
/// height plus a 20-twip rim - a page boundary can never split a
/// row (the L-ATSPLIT machinery has no line to keep), so the
/// fixture exercises the vMerge boundary law alone (the peek/split
/// interaction is a separate pre-existing defect, declared in the
/// lotto-22 verbale).
const SECTPR: &str = concat!(
    r#"<w:sectPr><w:pgSz w:w="11906" w:h="16720"/>"#,
    r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
    r#" w:header="360" w:footer="360" w:gutter="0"/>"#,
    r#"<w:cols w:space="708"/></w:sectPr>"#,
);

/// One composed fixture: `leading` shifts the table by one row (the
/// exact-460 pilcrow) so the page boundary closes a region instead
/// of cutting one (and vice versa in the no-leading twin).
fn compose(
    tag: &str,
    regions: &[(String, usize)],
    col0_valign: &str,
    col2_valign: &str,
    leading: bool,
) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut body = String::new();
    if leading {
        body.push_str(r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="460""#);
        body.push_str(r#" w:lineRule="exact"/><w:jc w:val="left"/></w:pPr></w:p>"#);
    }
    let mut row_index = 0usize;
    let mut tbl = String::new();
    for (label, n_rows) in regions {
        tbl.push_str(&region_rows(
            label,
            *n_rows,
            row_index,
            col0_valign,
            col2_valign,
        ));
        row_index += n_rows;
    }
    body.push_str(&table(&tbl));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles())
        .with_sectpr(SECTPR);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// (text, baseline) of every line of every page.
fn page_lines(composed: &engine::Composed) -> Vec<Vec<(String, i32)>> {
    let fonts = &composed.document.fonts;
    composed
        .document
        .pages
        .iter()
        .map(|page| {
            page.lines
                .iter()
                .map(|line| {
                    let mut text = String::new();
                    for run in &line.runs {
                        for glyph in &run.glyphs {
                            text.push_str(
                                &fonts[run.font]
                                    .to_unicode
                                    .get(&glyph.id)
                                    .cloned()
                                    .unwrap_or_default(),
                            );
                        }
                    }
                    (text, line.baseline_tw.get())
                })
                .collect()
        })
        .collect()
}

fn find_line(pages: &[Vec<(String, i32)>], needle: &str) -> (usize, i32) {
    for (pi, lines) in pages.iter().enumerate() {
        for (text, baseline) in lines {
            if text.contains(needle) {
                return (pi, *baseline);
            }
        }
    }
    panic!("the {needle} line renders somewhere");
}

/// Classifies every region of the fixture and asserts the law.
/// Returns (boundary_closed, cut, cut_after_continue) counts.
fn assert_regions(
    pages: &[Vec<(String, i32)>],
    regions: &[(String, usize, usize)], // (label, first_row, n_rows)
    bottom: bool,
    tag: &str,
) -> (usize, usize, usize) {
    let mut n_boundary = 0;
    let mut n_cut = 0;
    let mut n_cut_after = 0;
    for (ri, (label, first_row, n_rows)) in regions.iter().enumerate() {
        let (label_page, label_b) = find_line(pages, label);
        // The row markers of this region (col 1, vAlign top).
        let rows: Vec<(usize, i32)> = (0..*n_rows)
            .map(|k| find_line(pages, &format!("m{}", code(first_row + k))))
            .collect();
        // The reference markers (col 2, the fixture's valign).
        let col2: Vec<(usize, i32)> = (0..*n_rows)
            .map(|k| find_line(pages, &format!("n{}", code(first_row + k))))
            .collect();
        let placed = rows.iter().filter(|(page, _)| *page == label_page).count();
        assert!(
            placed >= 1,
            "{tag}: region {label} (rows {first_row}..{}) has its label on page \
             {label_page} but no row marker there - the row split/peek interaction \
             leaked the host line (a separate pre-existing defect, see the verbale)",
            first_row + n_rows - 1,
        );
        let cut = placed < *n_rows;
        let next_page = regions
            .get(ri + 1)
            .map(|(_, next_first, _)| find_line(pages, &format!("m{}", code(*next_first))).0);
        let boundary_closed = !cut && next_page.is_some_and(|p| p > label_page);
        // The last row placed on the label's page (the fragment's
        // last row of the region).
        let last_placed = placed - 1;
        let expected = if bottom || cut {
            // The law's cut box (and every bottom shape): the LAST
            // PLACED ROW alone - the label lands where col 2 of
            // that row lands.
            col2[last_placed].1
        } else {
            // The closed-region box: the full placed region - the
            // label lands at the region center, the average of the
            // first and last rows' col-2 centers.
            (col2[0].1 + col2[col2.len() - 1].1) / 2
        };
        assert_eq!(
            label_b,
            expected,
            "{tag}: region {label} (rows {first_row}..{}) label {label_b} \
             vs expected {expected} (cut {cut}, placed {placed})",
            first_row + n_rows - 1,
        );
        if cut {
            n_cut += 1;
            if placed > 1 {
                n_cut_after += 1;
            }
        } else if boundary_closed {
            n_boundary += 1;
        }
    }
    (n_boundary, n_cut, n_cut_after)
}

fn two_row_regions(count: usize) -> Vec<(String, usize)> {
    (0..count).map(|i| (format!("g{}", code(i)), 2)).collect()
}

#[test]
fn closes_at_the_boundary_centers_the_placed_region() {
    // The 'Lif' shape: with the one-row leading paragraph the page
    // ends exactly after a complete region - its closing row lives
    // on the next page. The label must center on the WHOLE placed
    // region exactly like a mid-page region (the average of the
    // col-2 centers), not stay top-anchored.
    let composed = compose("vmc-a", &two_row_regions(40), "center", "center", true);
    let pages = page_lines(&composed);
    let regions: Vec<(String, usize, usize)> = two_row_regions(40)
        .into_iter()
        .scan(0usize, |row, (label, n)| {
            let first = *row;
            *row += n;
            Some((label, first, n))
        })
        .collect();
    let (n_boundary, n_cut, _) = assert_regions(&pages, &regions, false, "vmc-a");
    assert!(
        n_boundary >= 1,
        "vmc-a: the fixture must close at least one region at a page \
         boundary (found {n_boundary})"
    );
    assert!(
        n_cut >= 1,
        "vmc-a: the fixture must cut at least one region (found {n_cut})"
    );
}

#[test]
fn cut_after_a_continue_centers_the_last_placed_row() {
    // The 'Mt1g'/'fG' shape: a 3-row region whose first continue
    // stays on the page while the last row moves to the next one.
    // The label must center on the LAST PLACED ROW (the first
    // continue) - LO 724.24 on the fG probe, never the placed
    // 2-row extent (701.24 refuted).
    //
    // The leading 2-row count is calibrated on fixture A's real
    // page capacity so the boundary cuts a 3-row region after one
    // continue (the shape is guaranteed, not hoped for).
    let calib = compose("vmc-calib", &two_row_regions(40), "center", "center", true);
    let calib_pages = page_lines(&calib);
    let capacity = calib_pages[1]
        .iter()
        .filter(|(text, _)| text.starts_with('m'))
        .count();
    assert!(
        capacity >= 10,
        "vmc-calib: page 2 carries a readable row count ({capacity})"
    );
    // The 3-row target starts at row `capacity - 2` (0-based): rows
    // capacity-2 and capacity-1 stay on page 1, the third moves on.
    // `lead` 2-row regions occupy rows 0..2*lead, so 2*lead must
    // equal capacity-2 (even capacity) or capacity-5 (odd: the
    // second 3-row region then lands on the cut).
    let lead = if capacity % 2 == 0 {
        (capacity - 2) / 2
    } else {
        (capacity - 5) / 2
    };
    assert!(lead >= 4, "vmc-b: the calibrated lead is sane ({lead})");
    let mut regions: Vec<(String, usize)> = two_row_regions(lead);
    for i in 0..12 {
        regions.push((format!("gz{}", code(i)), 3));
    }
    for i in 0..3 {
        regions.push((format!("gt{}", code(i)), 2));
    }
    let composed = compose("vmc-b", &regions, "center", "center", false);
    let pages = page_lines(&composed);
    let index: Vec<(String, usize, usize)> = regions
        .iter()
        .scan(0usize, |row, (label, n)| {
            let first = *row;
            *row += n;
            Some((label.clone(), first, *n))
        })
        .collect();
    let (n_boundary, n_cut, n_cut_after) = assert_regions(&pages, &index, false, "vmc-b");
    assert!(
        n_cut_after >= 1,
        "vmc-b: the calibrated fixture must cut a region after a \
         continue (cut {n_cut}, after-continue {n_cut_after}, boundary {n_boundary})"
    );
}

#[test]
fn bottom_reads_the_same_box_at_the_boundary_and_the_cut() {
    // The fE probe: vAlign bottom anchors at the FLOOR of the same
    // box - the last placed row's floor for every shape (the region
    // floor IS the last row's floor). One uniform assertion covers
    // the boundary-close and the cut shapes.
    let composed = compose("vmc-c", &two_row_regions(40), "bottom", "bottom", true);
    let pages = page_lines(&composed);
    let regions: Vec<(String, usize, usize)> = two_row_regions(40)
        .into_iter()
        .scan(0usize, |row, (label, n)| {
            let first = *row;
            *row += n;
            Some((label, first, n))
        })
        .collect();
    let (n_boundary, n_cut, _) = assert_regions(&pages, &regions, true, "vmc-c");
    assert!(
        n_boundary >= 1 && n_cut >= 1,
        "vmc-c: the fixture must exercise both shapes (boundary {n_boundary}, cut {n_cut})"
    );
}
