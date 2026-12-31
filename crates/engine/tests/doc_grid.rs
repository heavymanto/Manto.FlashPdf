// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! The document grid (`w:docGrid w:type="lines"`, law L-GRIDBOX, R-37):
//! a line takes whole grid cells with its text centered in them, in the
//! body and in the table cells alike.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (line 240 auto).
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
            r#"<w:style w:type="paragraph" w:styleId="Off"><w:name w:val="Off"/>"#,
            r#"<w:basedOn w:val="Normal"/><w:pPr><w:snapToGrid w:val="0"/></w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// Three paragraphs under the given `w:spacing` attributes.
fn paras(spacing: &str) -> String {
    ["AB", "CD", "EF"]
        .iter()
        .map(|text| {
            format!(
                r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" {spacing}/></w:pPr><w:r>{RPR}<w:t>{text}</w:t></w:r></w:p>"#
            )
        })
        .collect()
}

fn cell(content: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:tcPr>"#,
            r#"<w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl><w:p/>"#
        ),
        content
    )
}

/// A paragraph with an inline image of `height` twips, `text` behind it.
fn picture(height: i32, spacing: &str, text: &str) -> String {
    let text = match text {
        "" => String::new(),
        text => format!("<w:r>{RPR}<w:t>{text}</w:t></w:r>"),
    };
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" {}/></w:pPr><w:r><w:drawing>"#,
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="635000" cy="{}"/>"#,
            r#"<wp:docPr id="1" name="p"/><a:graphic><a:graphicData "#,
            r#"uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic>"#,
            r#"<pic:blipFill><a:blip r:embed="rIdMedia1"/></pic:blipFill></pic:pic></a:graphicData>"#,
            r#"</a:graphic></wp:inline></w:drawing></w:r>{}</w:p>"#
        ),
        spacing,
        height * 635,
        text
    )
}

/// The first three baselines below the 1000 top margin, on a 312 grid.
fn baselines(name: &str, body: &str) -> Vec<i32> {
    baselines_on(312, name, body)
}

/// [`baselines`] on a grid of `pitch` twips.
fn baselines_on(pitch: i32, name: &str, body: &str) -> Vec<i32> {
    baselines_of("lines", pitch, name, body)
}

/// [`baselines_on`] a grid of the given `w:type`.
fn baselines_of(kind: &str, pitch: i32, name: &str, body: &str) -> Vec<i32> {
    let dir = TempDir::new(name);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let section = format!(
        concat!(
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1000" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="200" w:footer="200" w:gutter="0"/>"#,
            r#"<w:docGrid w:type="{}" w:linePitch="{}"/></w:sectPr>"#
        ),
        kind, pitch
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles())
        .with_media("word/media/image1.png", flat_png(4, 4, 2, 0x7B))
        .with_sectpr(&section);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get() - 1000)
        .take(3)
        .collect()
}

#[test]
fn a_line_sits_in_the_middle_of_its_grid_cells() {
    // The line is 220 tall, its baseline 176 below its top: a 312 cell
    // leaves 46 above and below.
    for (spacing, expected) in [
        ("", [222, 534, 846]),
        // The multiple adds its share of the line, not of the cell.
        (
            r#"w:line="480" w:lineRule="auto""#,
            [222, 222 + 532, 222 + 2 * 532],
        ),
        // A minimum taller than the cells takes their place.
        (
            r#"w:line="400" w:lineRule="atLeast""#,
            [266, 266 + 400, 266 + 2 * 400],
        ),
        (r#"w:line="200" w:lineRule="atLeast""#, [222, 534, 846]),
    ] {
        let text = paras(spacing);
        assert_eq!(baselines("docgrid-body", &text), expected, "body {spacing}");
        assert_eq!(
            baselines("docgrid-cell", &cell(&text)),
            expected,
            "cell {spacing}"
        );
    }
}

/// One paragraph of `count` lines under the given `w:spacing` attributes.
fn broken(count: usize, spacing: &str) -> String {
    let text = vec!["<w:t>AB</w:t>"; count].join("<w:br/>");
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" {spacing}/></w:pPr><w:r>{RPR}{text}</w:r></w:p>"#
    )
}

#[test]
fn a_grid_of_lines_and_characters_holds_the_lines_too() {
    // `sonda633.py`: the three active grids set the lines alike.
    for kind in ["linesAndChars", "snapToChars"] {
        let text = paras("");
        assert_eq!(
            baselines_of(kind, 312, "docgrid-chars", &text),
            [222, 534, 846],
            "{kind}"
        );
        assert_eq!(
            baselines_of(kind, 312, "docgrid-chars-cell", &cell(&text)),
            [222, 534, 846],
            "{kind}"
        );
    }
}

#[test]
fn an_exact_line_has_its_text_in_the_middle_on_the_grid() {
    // `sonda635.py`: 220 of text in the exact height, half the rest above
    // it, or half the excess cut from above. Without a grid 80% of it.
    for (line, first) in [(400, 90 + 176), (301, 40 + 176), (180, -20 + 176)] {
        let text = paras(&format!(r#"w:line="{line}" w:lineRule="exact""#));
        let expected = [first, first + line, first + 2 * line];
        assert_eq!(baselines("docgrid-exact", &text), expected, "{line}");
        assert_eq!(
            baselines("docgrid-exact-cell", &cell(&text)),
            expected,
            "cell {line}"
        );
    }
    let text = paras(r#"w:line="400" w:lineRule="exact""#);
    assert_eq!(baselines_on(0, "nogrid-exact", &text), [320, 720, 1120]);
}

#[test]
fn a_multiple_grows_the_cells_between_the_lines_of_a_paragraph() {
    // `sonda635.py`: half a cell of 312 more between two lines, half a line
    // of 220 below the last one.
    let half = r#"w:line="360" w:lineRule="auto""#;
    let text = broken(3, half);
    assert_eq!(baselines("docgrid-multi", &text), [222, 690, 1158]);
    assert_eq!(
        baselines("docgrid-multi-cell", &cell(&text)),
        [222, 690, 1158]
    );
    let after = broken(2, half) + &paras("");
    assert_eq!(
        baselines("docgrid-multi-after", &after),
        [222, 690, 690 + 312 + 110]
    );
}

#[test]
fn a_paragraph_leaves_the_grid_with_snap_to_grid_off() {
    // `sonda637.py`: the lines are the ones without a grid, in the body and
    // in the cells, from the paragraph or from its style.
    let off = r#"<w:snapToGrid w:val="0"/>"#;
    let style = r#"<w:pStyle w:val="Off"/>"#;
    for (spacing, expected) in [
        ("", [176, 396, 616]),
        (r#"w:line="400" w:lineRule="exact""#, [320, 720, 1120]),
        (r#"w:line="360" w:lineRule="auto""#, [176, 506, 836]),
        (r#"w:line="400" w:lineRule="atLeast""#, [356, 756, 1156]),
    ] {
        for own in [off, style] {
            let text = paras(spacing).replace("<w:pPr>", &format!("<w:pPr>{own}"));
            assert_eq!(baselines("docgrid-off", &text), expected, "{own} {spacing}");
            assert_eq!(
                baselines("docgrid-off-cell", &cell(&text)),
                expected,
                "cell {own} {spacing}"
            );
        }
    }
    // The paragraph wins over its style.
    let back = paras("").replace("<w:pPr>", &format!("<w:pPr>{style}<w:snapToGrid/>"));
    assert_eq!(baselines("docgrid-back", &back), [222, 534, 846]);
}

#[test]
fn a_line_leaves_its_odd_twip_below() {
    // `sonda271.py`: 93 tw to share out, 46 above and 47 below. Three rows
    // of a table stand one grid cell apart, as three lines do.
    let body = paras("");
    assert_eq!(
        baselines_on(313, "docgrid-odd-body", &body),
        [222, 535, 848]
    );
    let rows = cell(&body).replace(
        "</w:p><w:p>",
        r#"</w:p></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p>"#,
    );
    assert_eq!(
        baselines_on(313, "docgrid-odd-rows", &rows),
        [222, 535, 848]
    );
}

#[test]
fn a_line_that_starts_with_an_image_takes_whole_cells() {
    // `sonda494.py`: the image stays at the top, the room is left below.
    let below = |height: i32, spacing: &str| {
        let body = picture(height, spacing, "") + &paras("");
        let expected = baselines("docgrid-image", &body)[0];
        let in_cell = baselines("docgrid-image-cell", &cell(&body))[0];
        assert_eq!(in_cell, expected, "cell {height} {spacing}");
        expected - 222
    };
    assert_eq!(below(100, ""), 312);
    assert_eq!(below(312, ""), 312);
    assert_eq!(below(320, ""), 624);
    assert_eq!(below(800, ""), 936);
    assert_eq!(below(800, r#"w:line="300" w:lineRule="atLeast""#), 936);
    assert_eq!(below(800, r#"w:line="1200" w:lineRule="atLeast""#), 1248);
    // The share of the multiple is the one of the text line.
    assert_eq!(below(800, r#"w:line="360" w:lineRule="auto""#), 936 + 110);

    let beside = picture(800, "", "AB") + &paras("");
    assert_eq!(
        baselines("docgrid-image-text", &beside)[..2],
        [800, 936 + 222]
    );
    let tall = picture(800, r#"w:line="1200" w:lineRule="atLeast""#, "AB") + &paras("");
    assert_eq!(
        baselines("docgrid-image-least", &tall)[..2],
        [24 + 800, 1248 + 222]
    );
}

#[test]
fn a_least_height_of_zero_leaves_the_grid() {
    // `sonda496.py`: natural lines, 220 tall with the baseline at 176.
    let none = r#"w:line="0" w:lineRule="atLeast""#;
    let text = paras(none);
    assert_eq!(baselines("docgrid-zero", &text), [176, 396, 616]);
    assert_eq!(
        baselines("docgrid-zero-cell", &cell(&text)),
        [176, 396, 616]
    );
    let image = picture(320, none, "") + &paras("");
    assert_eq!(baselines("docgrid-zero-image", &image)[0], 320 + 222);
    let one = paras(r#"w:line="1" w:lineRule="atLeast""#);
    assert_eq!(baselines("docgrid-one", &one), [222, 534, 846]);
}

#[test]
fn a_multiple_below_the_single_is_the_single_on_the_grid() {
    // `sonda497.py`.
    for line in [0, 1, 60, 200] {
        let spacing = format!(r#"w:line="{line}" w:lineRule="auto""#);
        assert_eq!(
            baselines("docgrid-below", &paras(&spacing)),
            [222, 534, 846],
            "{line}"
        );
        let image = picture(800, &spacing, "") + &paras("");
        assert_eq!(
            baselines("docgrid-below-image", &image)[0],
            936 + 222,
            "{line}"
        );
    }
}

#[test]
fn a_multiple_of_zero_is_the_single() {
    // `sonda497.py`, without a grid: 0 and 1 give no percentage at all.
    for line in [0, 1] {
        let text = paras(&format!(r#"w:line="{line}" w:lineRule="auto""#));
        assert_eq!(baselines_on(0, "nogrid-zero", &text), [176, 396, 616]);
    }
}
