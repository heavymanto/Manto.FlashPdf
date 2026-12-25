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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-COLREL (R-41): LibreOffice keeps the column boundaries of a table
//! in ten-thousandths of its width, rounded, and comes back to twips
//! rounding down. A boundary `x` of a grid `sum` wide, drawn `width`
//! wide, stands at `floor(round(x * 10000 / sum) * width / 10000)`.
//!
//! Measured at the exact twip a word stops fitting: 540 points out of
//! 540 on unscaled grids, 342 out of 342 on a declared width.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The width the grid sums to, declared.
const FIXED_9000: &str = r#"<w:tblW w:w="9000" w:type="dxa"/>"#;

/// Where the text of every column starts, from the first one.
fn columns(name: &str, width: &str, grid: &[i32]) -> Vec<i32> {
    let cols: String = grid
        .iter()
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .collect();
    let cells: String = grid
        .iter()
        .map(|w| {
            format!(
                r#"<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc>"#
            )
        })
        .collect();
    let body = format!(
        r#"<w:tbl><w:tblPr>{width}<w:tblInd w:w="0" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid>{cols}</w:tblGrid><w:tr>{cells}</w:tr></w:tbl><w:p/>"#
    );
    let dir = TempDir::new(name);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec::a4(&[]).with_extra_body(&body)),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let mut xs: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| line.runs.iter().map(|run| run.x_tw.get()))
        .collect();
    xs.sort_unstable();
    xs.iter().map(|x| x - xs[0]).collect()
}

#[test]
fn a_boundary_stands_on_a_ten_thousandth_of_the_table() {
    let grid = [1264, 3736, 4000];
    // 1264 / 9000 is 1404.4 of 10000: back at 1263.6.
    assert_eq!(columns("colrel-9000", FIXED_9000, &grid), [0, 1263, 5000]);
    // On a 10000 twips table every twip is a boundary.
    let grid = [1264, 3736, 5000];
    assert_eq!(columns("colrel-10000", "", &grid), [0, 1264, 5000]);
}

#[test]
fn a_declared_width_scales_the_ten_thousandths() {
    // 3000 / 9000 is 3333 of 10000, and 2666.4 of 8000.
    let width = r#"<w:tblW w:w="8000" w:type="dxa"/>"#;
    assert_eq!(
        columns("colrel-dxa", width, &[3000, 2000, 4000]),
        [0, 2666, 4444]
    );
}

#[test]
fn a_percent_width_rounds_down() {
    // 60% of the 10466 twips of the page is 6279.6; the boundary is at
    // 5556 ten-thousandths, 3488.6 of 6279.
    let width = r#"<w:tblW w:w="3000" w:type="pct"/>"#;
    assert_eq!(columns("colrel-pct", width, &[5000, 4000]), [0, 3488]);
}

#[test]
fn an_automatic_width_goes_through_the_hundredths_of_a_millimetre() {
    // 7712 twips are 13603.1 hundredths: up to 13604, back at 7712.5,
    // 7713 (the L4-152 grid). 7714 are 13606.6: up and back at 7714.
    let grid = [3396, 650, 3666];
    assert_eq!(columns("colrel-auto-up", "", &grid), [0, 3396, 4046]);
    let fixed = r#"<w:tblW w:w="7712" w:type="dxa"/>"#;
    assert_eq!(columns("colrel-auto-fix", fixed, &grid), [0, 3396, 4045]);
    let grid = [3396, 650, 3668];
    assert_eq!(columns("colrel-auto-even", "", &grid), [0, 3395, 4045]);
}
