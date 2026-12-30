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

//! L1 tests of the law L-CHART: a DrawingML chart (`c:chart r:id`)
//! draws from its own cached data as an embedded vector figure. Before
//! the law the whole drawing was dropped with the reason `w:drawing`
//! (L5-225 lost five charts, L5-231 two, L5-207 and L5-212 one).

mod support;

use std::io::Read;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use pdf_out::RenderImagePixels;

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles, as in the TIFF suite.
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
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One inline chart of 400 x 200 pt.
const CHART: &str = concat!(
    r#"<w:p><w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">"#,
    r#"<wp:extent cx="5080000" cy="2540000"/><wp:docPr id="1" name="Chart 1"/>"#,
    r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">"#,
    r#"<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" "#,
    r#"r:id="rIdMedia1"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#,
);

fn points(kind: &str, values: &[&str]) -> String {
    let mut out = format!(r#"<c:{kind}><c:ptCount val="{}"/>"#, values.len());
    for (index, value) in values.iter().enumerate() {
        out.push_str(&format!(r#"<c:pt idx="{index}"><c:v>{value}</c:v></c:pt>"#));
    }
    format!("{out}</c:{kind}>")
}

fn fill(tag: &str, color: &str) -> String {
    format!(r#"<c:{tag}><a:solidFill><a:srgbClr val="{color}"/></a:solidFill></c:{tag}>"#)
}

fn chart_space(plot: &str, rest: &str) -> String {
    format!(
        concat!(
            r#"<c:chartSpace xmlns:c="c" xmlns:a="a"><c:chart><c:autoTitleDeleted val="1"/>"#,
            r#"<c:plotArea><c:layout/>{}</c:plotArea>{}</c:chart><c:txPr><a:bodyPr/><a:p><a:pPr>"#,
            r#"<a:defRPr sz="1000"><a:latin typeface="Probe"/></a:defRPr></a:pPr></a:p></c:txPr>"#,
            r#"</c:chartSpace>"#
        ),
        plot, rest
    )
}

fn bars(direction: &str) -> String {
    let series = format!(
        "<c:ser>{}<c:cat>{}</c:cat><c:val>{}</c:val></c:ser>",
        fill("spPr", "FF0000"),
        points("strLit", &["ab", "bc"]),
        points("numLit", &["10", "5"]),
    );
    chart_space(
        &format!(
            concat!(
                r#"<c:barChart><c:barDir val="{}"/><c:grouping val="clustered"/>{}"#,
                r#"<c:gapWidth val="100"/></c:barChart>"#,
                r#"<c:catAx><c:delete val="1"/></c:catAx><c:valAx><c:delete val="1"/></c:valAx>"#
            ),
            direction, series
        ),
        "",
    )
}

fn fixture(chart: &str) -> Composed {
    let dir = TempDir::new("chart");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe().with_glyph('-', 500)));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            extra_body: CHART.to_string(),
            styles_xml: Some(styles()),
            media: vec![(
                "word/charts/chart1.xml".to_string(),
                chart.as_bytes().to_vec(),
            )],
            ..DocxSpec::a4(&["Body text"])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The first content stream of the figure page, inflated: the one
/// deflated stream that carries drawing operators.
fn figure_content(pdf: &[u8]) -> String {
    let mut from = 0;
    while let Some(at) = pdf[from..].windows(7).position(|w| w == b"stream\n") {
        from += at + 7;
        let mut out = Vec::new();
        let _ = flate2::read::ZlibDecoder::new(&pdf[from..]).read_to_end(&mut out);
        if out.windows(3).any(|w| w == b"BT\n") {
            return String::from_utf8_lossy(&out).into_owned();
        }
    }
    panic!("the figure has no page content");
}

fn drawn(chart: &str) -> String {
    let composed = fixture(chart);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let RenderImagePixels::Pdf(pdf) = &composed.document.images[0].pixels else {
        panic!("the chart travels as a PDF figure");
    };
    figure_content(pdf)
}

/// The (width, height) of every closed shape filled with `color`.
fn boxes(content: &str, color: &str) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    let mut inside = false;
    let mut points: Vec<(f64, f64)> = Vec::new();
    for line in content.lines() {
        if line.ends_with(" rg") {
            inside = line == format!("{color} rg");
            points.clear();
        } else if line.ends_with(" m") || line.ends_with(" l") {
            let mut numbers = line.split(' ').filter_map(|n| n.parse().ok());
            points.extend(numbers.next().zip(numbers.next()));
        } else if line == "f*" && inside {
            let span = |axis: fn(&(f64, f64)) -> f64| {
                let values: Vec<f64> = points.iter().map(axis).collect();
                values.iter().copied().fold(f64::MIN, f64::max)
                    - values.iter().copied().fold(f64::MAX, f64::min)
            };
            found.push((span(|p| p.0), span(|p| p.1)));
            points.clear();
        }
    }
    found
}

#[test]
fn column_heights_are_proportional_to_the_values() {
    let bars = boxes(&drawn(&bars("col")), "1 0 0");
    assert_eq!(bars.len(), 2, "one column per value");
    assert!((bars[0].1 / bars[1].1 - 2.0).abs() < 0.02, "{bars:?}");
    assert!((bars[0].0 - bars[1].0).abs() < 0.02, "{bars:?}");
}

#[test]
fn horizontal_bars_grow_along_the_width() {
    let bars = boxes(&drawn(&bars("bar")), "1 0 0");
    assert_eq!(bars.len(), 2, "one bar per value");
    assert!((bars[0].0 / bars[1].0 - 2.0).abs() < 0.02, "{bars:?}");
}

#[test]
fn a_pie_draws_its_slices_and_its_legend() {
    let point = |index: usize, color: &str| {
        format!(
            r#"<c:dPt><c:idx val="{index}"/>{}</c:dPt>"#,
            fill("spPr", color)
        )
    };
    let content = drawn(&chart_space(
        &format!(
            r#"<c:pieChart><c:varyColors val="1"/><c:ser>{}{}<c:cat>{}</c:cat><c:val>{}</c:val></c:ser></c:pieChart>"#,
            point(0, "00FF00"),
            point(1, "0000FF"),
            points("strLit", &["ab", "bca"]),
            points("numLit", &["1", "1"]),
        ),
        r#"<c:legend><c:legendPos val="r"/></c:legend>"#,
    ));
    // Two half discs, then the two legend keys.
    let green = boxes(&content, "0 1 0");
    assert_eq!(green.len(), 2, "{green:?}");
    assert!((green[0].1 / green[0].0 - 2.0).abs() < 0.02, "{green:?}");
    assert_eq!(content.matches("Tj").count(), 5, "the legend names");
}

#[test]
fn an_unknown_chart_kind_is_an_honest_rejection() {
    let composed = fixture(&chart_space("<c:surfaceChart/>", ""));
    let FallbackDecision::Fallback(reasons) = &composed.decision else {
        panic!("an unsupported chart keeps its reason");
    };
    assert!(format!("{reasons:?}").contains("chart:"), "{reasons:?}");
}

#[test]
fn hostile_numbers_never_panic() {
    for value in ["NaN", "inf", "-1e308", "1e308", "", "x"] {
        for direction in ["col", "bar"] {
            fixture(&bars(direction).replace("<c:v>10<", &format!("<c:v>{value}<")));
        }
    }
    fixture(&bars("col")[..200]);
}

/// Two scatter points joined by a red line, and what follows the plot.
fn scatter(line: &str, marker: &str, rest: &str) -> String {
    let red = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;
    let series = format!(
        concat!(
            r#"<c:ser><c:tx><c:v>ab</c:v></c:tx><c:spPr><a:ln{}>{}</a:ln></c:spPr>"#,
            r#"<c:marker>{}</c:marker><c:xVal>{}</c:xVal><c:yVal>{}</c:yVal></c:ser>"#
        ),
        line,
        red,
        marker,
        points("numLit", &["1", "2"]),
        points("numLit", &["1", "2"]),
    );
    let axis = r#"<c:valAx><c:delete val="1"/></c:valAx>"#;
    chart_space(
        &format!("<c:scatterChart>{series}</c:scatterChart>{axis}{axis}"),
        rest,
    )
}

const NO_MARKER: &str = r#"<c:symbol val="none"/>"#;

/// The widths of the red strokes, in points (the figure draws at 4x).
fn red_strokes(content: &str) -> Vec<f64> {
    let mut red = false;
    let mut width = 0.0;
    let mut found = Vec::new();
    for line in content.lines() {
        if line.ends_with(" RG") {
            red = line == "1 0 0 RG";
        } else if let Some(value) = line.strip_suffix(" w") {
            width = value.parse::<f64>().expect("a stroke width") / 4.0;
        } else if line == "S" && red {
            found.push(width);
        }
    }
    found
}

#[test]
fn a_line_without_a_declared_width_is_one_point() {
    let content = drawn(&scatter("", NO_MARKER, ""));
    assert_eq!(red_strokes(&content), [1.0]);
    let content = drawn(&scatter(r#" w="25400""#, NO_MARKER, ""));
    assert_eq!(red_strokes(&content), [2.0]);
}

#[test]
fn a_marker_takes_the_color_of_its_line() {
    for own in [
        "<a:noFill/>",
        r#"<a:solidFill><a:srgbClr val="0000FF"/></a:solidFill>"#,
    ] {
        let marker = format!(r#"<c:symbol val="square"/><c:size val="10"/><c:spPr>{own}</c:spPr>"#);
        let content = drawn(&scatter("", &marker, ""));
        assert_eq!(boxes(&content, "1 0 0"), [(40.0, 40.0); 2], "{own}");
    }
}

#[test]
fn the_legend_of_a_line_shows_its_marker() {
    let marker = r#"<c:symbol val="square"/><c:size val="10"/>"#;
    let legend = r#"<c:legend><c:legendPos val="r"/></c:legend>"#;
    let content = drawn(&scatter("", marker, legend));
    let squares = boxes(&content, "1 0 0");
    // Two points, then a key of six tenths of the 10 pt text.
    assert_eq!(squares.len(), 3, "{squares:?}");
    assert!((squares[2].0 - 24.0).abs() < 0.3, "{squares:?}");
    assert_eq!(red_strokes(&content), [1.0, 1.0]);
}

#[test]
fn a_dashed_series_draws_its_line_and_its_key_in_dashes() {
    // L-DASH (R-29); carriers L5-119, L5-207. The figure draws at 4x.
    let legend = r#"<c:legend><c:legendPos val="r"/></c:legend>"#;
    let dashed = scatter(r#" w="12700""#, NO_MARKER, legend).replace(
        "</a:solidFill></a:ln>",
        r#"</a:solidFill><a:prstDash val="sysDash"/></a:ln>"#,
    );
    let content = drawn(&dashed);
    let patterns: Vec<&str> = content.lines().filter(|l| l.ends_with(" d")).collect();
    assert_eq!(patterns, ["[12 4] 0 d"; 2]);
    assert_eq!(red_strokes(&content), [1.0, 1.0]);
}

#[test]
fn title_lines_advance_by_the_font_height_without_its_gap() {
    let paragraph = r#"<a:p><a:r><a:rPr sz="1800"/><a:t>ab</a:t></a:r></a:p>"#;
    let title = format!("<c:title><c:tx><c:rich>{paragraph}{paragraph}</c:rich></c:tx></c:title>");
    let content = drawn(&scatter("", NO_MARKER, &title));
    let mut rows: Vec<f64> = content
        .lines()
        .filter_map(|line| line.strip_suffix(" Tm")?.split(' ').nth(5)?.parse().ok())
        .collect();
    rows.dedup();
    assert_eq!(rows.len(), 2, "{rows:?}");
    // The probe face is 0.8 + 0.2 em tall, its win box 1.1 em.
    assert!((rows[0] - rows[1] - 72.0).abs() < 0.3, "{rows:?}");
}

/// The title "the recommendations" as (left edge, baseline) of its lines in
/// ems; its paper takes seven ems.
fn title_rows(runs: &[(&str, &str)]) -> Vec<(f64, f64)> {
    let runs: String = runs
        .iter()
        .map(|(lang, text)| format!(r#"<a:r><a:rPr sz="4400"{lang}/><a:t>{text}</a:t></a:r>"#))
        .collect();
    let title = format!("<c:title><c:tx><c:rich><a:p>{runs}</a:p></c:rich></c:tx></c:title>");
    let content = drawn(&scatter("", NO_MARKER, &title));
    let mut rows: Vec<(f64, f64)> = Vec::new();
    for line in content.lines() {
        let Some(matrix) = line.strip_suffix(" Tm") else {
            continue;
        };
        let numbers: Vec<f64> = matrix.split(' ').filter_map(|n| n.parse().ok()).collect();
        let (x, y) = (numbers[4], numbers[5]);
        if rows.last().is_none_or(|row| row.1 != y) {
            rows.push((x, y));
        }
    }
    rows
}

#[test]
fn a_title_divides_its_english_words() {
    // L-CHARTHYPHEN (R-47, `sonda462.py`): the document does not ask for it.
    let em = 4.0 * 4400.0 / 100.0;
    let step = |rows: &[(f64, f64)]| (rows[1].0 - rows[0].0) / em;
    let english = r#" lang="en-GB""#;
    let plain = title_rows(&[("", "the recommendations")]);
    // "the" over "recommendations": six ems shorter.
    assert!((step(&plain) + 3.0).abs() < 0.05, "{plain:?}");
    let divided = title_rows(&[(english, "the recommendations")]);
    // "the recommend-" over "ations": 3.75 ems longer.
    assert!((step(&divided) - 1.875).abs() < 0.05, "{divided:?}");
    // A word in two runs is one word.
    let split = title_rows(&[(english, "the recom"), (english, "mendations")]);
    assert!((step(&split) - 1.875).abs() < 0.05, "{split:?}");
}
