// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TBLSTYLETEXT (R-44, `sonda442.py` … `sonda445.py`): the `w:rPr` of a
//! table style feeds the text of its cells, below the paragraph style and
//! above the document defaults.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The size in points and the baseline step of the rows of a table of
/// three; the defaults are 12 pt.
fn rows(styles: &str, tblpr: &str, ppr: &str) -> (f64, i32) {
    rows_of(styles, tblpr, ppr, "")
}

/// The same with the direct properties of the runs.
fn rows_of(styles: &str, tblpr: &str, ppr: &str, rpr: &str) -> (f64, i32) {
    rows_under("", None, styles, tblpr, ppr, rpr)
}

/// The same with the size of `Normal` and the value of
/// `overrideTableStyleFontSizeAndJustification`.
fn rows_under(
    normal: &str,
    setting: Option<u8>,
    styles: &str,
    tblpr: &str,
    ppr: &str,
    rpr: &str,
) -> (f64, i32) {
    let dir = TempDir::new("table-style-text");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="24"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="N"><w:name w:val="Normal"/><w:rPr>{}</w:rPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="P"><w:name w:val="P"/><w:rPr><w:sz w:val="20"/></w:rPr></w:style>"#,
            "{}</w:styles>"
        ),
        support::W_NS,
        normal,
        styles
    );
    let row = format!(
        concat!(
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:pPr>{}</w:pPr><w:r><w:rPr>{}</w:rPr><w:t>word</w:t></w:r></w:p></w:tc></w:tr>"#
        ),
        ppr, rpr
    );
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr>{}<w:tblW w:w="4000" w:type="dxa"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>{}</w:tbl>"#
        ),
        tblpr,
        row.repeat(3)
    );
    let mut spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_extra_body(&body);
    if let Some(value) = setting {
        spec = spec.with_settings(&format!(
            concat!(
                r#"<w:settings xmlns:w="{}"><w:compat><w:compatSetting "#,
                r#"w:name="overrideTableStyleFontSizeAndJustification" "#,
                r#"w:uri="http://schemas.microsoft.com/office/word" w:val="{}"/></w:compat></w:settings>"#
            ),
            support::W_NS,
            value
        ));
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let words: Vec<_> = lines.iter().filter(|line| !line.runs.is_empty()).collect();
    let step = words[2].baseline_tw.get() - words[1].baseline_tw.get();
    (words[1].runs[0].size_pt, step)
}

const USED: &str = r#"<w:tblStyle w:val="T"/>"#;

/// The table style `T` with this `w:rPr` and this tail.
fn style(rpr: &str, tail: &str) -> String {
    format!(
        concat!(
            r#"<w:style w:type="table" w:styleId="B"><w:name w:val="B"/><w:rPr><w:sz w:val="40"/></w:rPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="T"><w:name w:val="T"/><w:basedOn w:val="B"/>"#,
            r#"<w:rPr>{}</w:rPr>{}</w:style>"#
        ),
        rpr, tail
    )
}

#[test]
fn the_size_of_the_table_style_reaches_the_text() {
    let table = style(r#"<w:sz w:val="32"/>"#, "");
    assert_eq!(rows(&table, USED, "").0, 16.0);
    assert_eq!(rows(&table, "", "").0, 12.0, "no style, no size");
    // The paragraph style stands above it.
    let own = r#"<w:pStyle w:val="P"/>"#;
    assert_eq!(rows(&table, USED, own).0, 10.0);
    // Nor does a table style without a name (L4-076, L5-172).
    let nameless = table.replace(r#"<w:name w:val="T"/>"#, "");
    assert_eq!(rows(&nameless, USED, "").0, 12.0);
    // The parent of the table style does not count.
    assert_eq!(rows(&style("", ""), USED, "").0, 12.0);
}

#[test]
fn a_condition_gives_its_size_over_the_style() {
    let condition =
        r#"<w:tblStylePr w:type="firstCol"><w:rPr><w:sz w:val="28"/></w:rPr></w:tblStylePr>"#;
    let table = style(r#"<w:sz w:val="32"/>"#, condition);
    let look = format!(r#"{USED}<w:tblLook w:firstColumn="1" w:val="0080"/>"#);
    assert_eq!(rows(&table, &look, "").0, 14.0);
    let no_look = format!(r#"{USED}<w:tblLook w:firstColumn="0" w:val="0000"/>"#);
    assert_eq!(rows(&table, &no_look, "").0, 16.0);
}

#[test]
fn the_lead_below_a_cell_reads_the_size_of_the_table_style() {
    // L2-027: the text is 10 pt, half of an 11 pt standard line stays below
    // it, not half of a 12 pt one.
    let lines = r#"<w:spacing w:line="360" w:lineRule="auto"/>"#;
    let ten = r#"<w:sz w:val="20"/>"#;
    let step = |rpr: &str| rows_of(&style(rpr, ""), USED, lines, ten).1;
    assert_eq!(step("") - step(r#"<w:sz w:val="22"/>"#), 11);
}

/// L-NORMALSIZE (L2-19): the size of a cell whose text follows `Normal`.
#[test]
fn the_table_beats_a_normal_of_eleven_or_twelve_points() {
    let size = |normal: u32, setting, table: &str, tblpr: &str, ppr: &str| {
        let normal = format!(r#"<w:sz w:val="{normal}"/>"#);
        rows_under(&normal, setting, table, tblpr, ppr, "").0
    };
    let sized = style(r#"<w:sz w:val="32"/>"#, "");
    for setting in [None, Some(0)] {
        for normal in [22, 24] {
            assert_eq!(size(normal, setting, &sized, USED, ""), 16.0);
        }
        // A table style without a size leaves the defaults, 12 pt here.
        assert_eq!(size(22, setting, &style("", ""), USED, ""), 12.0);
        // Any other size of `Normal` stands, and so does any without a
        // table style.
        assert_eq!(size(20, setting, &sized, USED, ""), 10.0);
        assert_eq!(size(23, setting, &sized, USED, ""), 11.5);
        assert_eq!(size(22, setting, &sized, "", ""), 11.0);
        // Another paragraph style keeps its own size.
        let own = r#"<w:pStyle w:val="P"/>"#;
        assert_eq!(size(22, setting, &sized, USED, own), 10.0);
    }
    assert_eq!(size(22, Some(1), &sized, USED, ""), 11.0);
    assert_eq!(size(24, Some(1), &sized, USED, ""), 12.0);
}

#[test]
fn a_style_based_on_normal_keeps_the_size_it_inherits() {
    let based = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Q"><w:name w:val="Q"/>"#,
        r#"<w:basedOn w:val="N"/></w:style>"#
    );
    let styles = style(r#"<w:sz w:val="32"/>"#, "") + based;
    let used = r#"<w:pStyle w:val="Q"/>"#;
    let normal = r#"<w:sz w:val="22"/>"#;
    assert_eq!(rows_under(normal, None, &styles, USED, used, "").0, 11.0);
    // The direct size of the run stands above everything.
    let direct = r#"<w:sz w:val="18"/>"#;
    assert_eq!(rows_under(normal, None, &styles, USED, "", direct).0, 9.0);
}
