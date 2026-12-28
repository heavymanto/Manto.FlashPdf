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

//! L1 tests of the number formats of a list level (L-NUMFMT, R-05), measured
//! with `sonda502.py`..`sonda505.py`: the leading zeros, the formats that
//! count in decimal, the absent format, and the custom format LibreOffice
//! does not read, which leaves its default levels from there down.

mod common;

use common::{THEME, numbered_docx_with, wrap_body};
use docx_styles::{NumberingInstance, NumberingLevel, Styles};

const DECIMAL: &str = r#"<w:numFmt w:val="decimal"/>"#;

fn level(ilvl: u32, format: &str) -> String {
    format!(
        concat!(
            r#"<w:lvl w:ilvl="{0}"><w:start w:val="3"/>{1}<w:lvlText w:val="(%{2})"/>"#,
            r#"<w:pPr><w:ind w:left="2500" w:hanging="2400"/></w:pPr></w:lvl>"#,
        ),
        ilvl,
        format,
        ilvl + 1
    )
}

/// The list of three levels, the second one with `format`, by the abstract or
/// by an override.
fn list(format: &str, by_override: bool) -> NumberingInstance {
    let own = if by_override { DECIMAL } else { format };
    let replaced = if by_override {
        format!(
            r#"<w:lvlOverride w:ilvl="1">{}</w:lvlOverride>"#,
            level(1, format)
        )
    } else {
        String::new()
    };
    let numbering = format!(
        concat!(
            r#"<w:numbering xmlns:w="{}" "#,
            r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
            r#"<w:abstractNum w:abstractNumId="0">{}{}{}</w:abstractNum>"#,
            r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/>{}</w:num></w:numbering>"#,
        ),
        common::W_NS,
        level(0, DECIMAL),
        level(1, own),
        level(2, DECIMAL),
        replaced,
    );
    let styles = format!(r#"<w:styles xmlns:w="{}"/>"#, common::W_NS);
    let bytes = numbered_docx_with(
        &wrap_body("<w:p/>"),
        Some(&styles),
        Some(THEME),
        Some(&numbering),
    );
    let package = ooxml_pkg::Package::from_bytes(&bytes).expect("package opens");
    let styles = Styles::from_package(&package).expect("styles open");
    styles
        .numbering_instance(1)
        .expect("the list is there")
        .clone()
}

fn format(value: &str) -> String {
    format!(r#"<w:numFmt w:val="{value}"/>"#)
}

fn custom(pattern: &str) -> String {
    format!(r#"<w:numFmt w:val="custom" w:format="{pattern}"/>"#)
}

/// The Word shape: the custom format in the choice, decimal in the fallback.
fn wrapped(pattern: &str) -> String {
    format!(
        concat!(
            r#"<mc:AlternateContent><mc:Choice Requires="w14">{}</mc:Choice>"#,
            r#"<mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#
        ),
        custom(pattern),
        DECIMAL
    )
}

fn rendered(format: &str, values: &[u32]) -> Vec<String> {
    let list = list(format, false);
    let format = &list.levels[&1].num_fmt;
    assert!(format.is_counter());
    let values = values.iter();
    values
        .map(|value| format.render_counter(*value).expect("a number"))
        .collect()
}

#[test]
fn leading_zeros_fill_the_width_of_the_format() {
    let values = [3, 10, 99, 100, 1000];
    let zeros = rendered(&format("decimalZero"), &values);
    assert_eq!(zeros, ["03", "10", "99", "100", "1000"]);
    for pattern in [custom("001, 002, 003, ..."), wrapped("001, 002, 003, ...")] {
        let zeros = rendered(&pattern, &values);
        assert_eq!(zeros, ["003", "010", "099", "100", "1000"]);
    }
    let four = rendered(&custom("0001, 0002, 0003, ..."), &values);
    assert_eq!(four, ["0003", "0010", "0099", "0100", "1000"]);
    let five = rendered(&custom("00001, 00002, 00003, ..."), &[3]);
    assert_eq!(five, ["00003"]);
}

#[test]
fn plain_formats_and_no_format_count_in_decimal() {
    for value in ["hex", "numberInDash", "decimalFullWidth", "thaiNumbers"] {
        assert_eq!(rendered(&format(value), &[3, 27]), ["3", "27"], "{value}");
    }
    assert_eq!(rendered("", &[3, 27]), ["3", "27"]);
}

/// What the level draws and where: text, start, left, hanging.
fn shape(level: &NumberingLevel) -> (&str, u32, i32, i32) {
    let (left, hanging) = (level.left_tw.get(), level.hanging_tw.get());
    (&level.lvl_text, level.start, left, hanging)
}

#[test]
fn an_unknown_custom_format_leaves_the_default_levels() {
    for by_override in [false, true] {
        for pattern in [
            custom("α, β, γ, ..."),
            wrapped("α, β, γ, ..."),
            custom("01, 02, 03, ..."),
            format("custom"),
        ] {
            let list = list(&pattern, by_override);
            assert_eq!(shape(&list.levels[&0]), ("(%1)", 3, 2500, 2400));
            assert_eq!(shape(&list.levels[&1]), ("%2.", 1, 1080, 360), "{pattern}");
            assert_eq!(shape(&list.levels[&2]), ("%3.", 1, 1440, 360), "{pattern}");
            let counter = list.levels[&1].num_fmt.render_counter(7);
            assert_eq!(counter.as_deref(), Some("7"));
        }
    }
}
