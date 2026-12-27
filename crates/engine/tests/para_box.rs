// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-PBDRSIDE and L-PARASHD (R-26): the side borders and the fill of a
//! paragraph. LibreOffice probes `TMP\\confronto\\sonde\\sonda140.py`,
//! `sonda141.py`, `sonda142.py`, `sonda143.py`.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// `x0, y0, x1, y1`: x0 from the text left, x1 from the text right, y from
/// the top of the second paragraph's room.
type Rect = (i32, i32, i32, i32);

/// One plain paragraph, then one per `ppr`.
fn compose(pprs: &[&str]) -> pdf_out::RenderDocument {
    let dir = TempDir::new("para-box");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut body = String::from("<w:p><w:r><w:t>AB</w:t></w:r></w:p>");
    for ppr in pprs {
        body += &format!("<w:p><w:pPr>{ppr}</w:pPr><w:r><w:t>AB</w:t></w:r></w:p>");
    }
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:styleId="Grey"><w:name w:val="Grey"/>"#,
            r#"<w:pPr><w:pBdr><w:left w:val="single" w:sz="12" w:space="4"/></w:pBdr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="E0E0E0"/></w:pPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Open"><w:name w:val="Open"/>"#,
            r#"<w:pPr><w:pBdr><w:between w:val="nil"/></w:pBdr></w:pPr></w:style>"#,
            r#"</w:styles>"#
        ),
        support::W_NS
    );
    let level = r#"<w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr>"#;
    let numbering = format!(
        concat!(
            r#"<w:numbering xmlns:w="{}"><w:abstractNum w:abstractNumId="1">"#,
            r#"<w:lvl w:ilvl="0">{}</w:lvl></w:abstractNum>"#,
            r#"<w:num w:numId="1"><w:abstractNumId w:val="1"/></w:num></w:numbering>"#
        ),
        support::W_NS,
        level
    );
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_numbering(&numbering)
        .with_extra_body(&body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
    .document
}

/// The upright rules and the fills of the page: one plain paragraph, then
/// one per `ppr`. Every line is 220 tw tall, 176 above the baseline.
fn drawn(pprs: &[&str]) -> (Vec<Rect>, Vec<Rect>) {
    let document = compose(pprs);
    let page = &document.pages[0];
    // The pen starts 2 tw inside the text left.
    let left = page.lines[0].runs[0].x_tw.get() - 2;
    let right = page.width_tw.get() - left;
    let top = page.lines[0].baseline_tw.get() + 44;
    let rect = |x0: i32, y0: i32, x1: i32, y1: i32| (x0 - left, y0 - top, x1 - right, y1 - top);
    let sides = page
        .rules
        .iter()
        .filter(|rule| rule.x1_tw.get() - rule.x0_tw.get() < rule.thickness_tw.get())
        .map(|rule| {
            let (y, x) = (rule.top_tw.get(), rule.x0_tw.get());
            rect(x, y, rule.x1_tw.get(), y + rule.thickness_tw.get())
        })
        .collect();
    let fills = page
        .tables
        .iter()
        .flat_map(|table| &table.fills)
        .map(|fill| {
            rect(
                fill.x0_tw.get(),
                fill.y0_tw.get(),
                fill.x1_tw.get(),
                fill.y1_tw.get(),
            )
        })
        .collect();
    (sides, fills)
}

const GREY: &str = r#"<w:shd w:val="clear" w:color="auto" w:fill="E0E0E0"/>"#;
const BLUE: &str = r#"<w:shd w:val="clear" w:color="auto" w:fill="0000FF"/>"#;
const APART: &str = r#"<w:spacing w:before="200"/>"#;

fn boxed() -> String {
    let side = |name: &str| format!(r#"<w:{name} w:val="single" w:sz="12" w:space="4"/>"#);
    let sides = ["top", "left", "bottom", "right"].map(side).concat();
    format!("<w:pBdr>{sides}</w:pBdr>")
}

/// The text width of the page: an upright rule on the left reads its right
/// edge from the text right.
fn width() -> i32 {
    let (_, fills) = drawn(&[GREY]);
    let (sides, _) = drawn(&[r#"<w:pStyle w:val="Grey"/>"#]);
    assert_eq!(fills, [(0, 0, 0, 220)]);
    -80 - sides[0].2
}

#[test]
fn the_sides_run_from_the_top_rule_to_the_bottom_one() {
    let (sides, fills) = drawn(&[&(boxed() + GREY)]);
    let width = width();
    assert_eq!(
        sides,
        [(-110, 0, -80 - width, 440), (width + 80, 0, 110, 440)]
    );
    assert_eq!(fills, [(-110, 0, 110, 440)]);
}

#[test]
fn a_side_alone_does_not_widen_the_fill() {
    let (sides, fills) = drawn(&[r#"<w:pStyle w:val="Grey"/>"#]);
    assert_eq!((sides[0].0, sides[0].1, sides[0].3), (-110, 0, 220));
    assert_eq!(fills, [(0, 0, 0, 220)]);
}

#[test]
fn one_colour_fills_the_space_between_two_paragraphs() {
    let grey = format!("{GREY}{APART}");
    let blue = format!("{BLUE}{APART}");
    assert_eq!(
        drawn(&[&grey, &grey]).1,
        [(0, 200, 0, 420), (0, 420, 0, 840)]
    );
    assert_eq!(
        drawn(&[&grey, &blue]).1,
        [(0, 200, 0, 420), (0, 620, 0, 840)]
    );
}

#[test]
fn the_sides_of_one_box_do_not_break() {
    let boxed = format!("{}{APART}", boxed());
    let (sides, _) = drawn(&[&boxed, &boxed]);
    let spans: Vec<_> = sides.iter().map(|side| (side.1, side.3)).collect();
    assert_eq!(spans, [(200, 530), (200, 530), (530, 1060), (530, 1060)]);
}

#[test]
fn the_box_starts_at_the_indent_not_at_the_first_line() {
    let indent = r#"<w:ind w:left="500" w:firstLine="400"/>"#;
    let (_, fills) = drawn(&[&format!("{GREY}{indent}")]);
    assert_eq!(fills, [(500, 0, 0, 220)]);
    let hanging = r#"<w:ind w:left="900" w:hanging="400"/>"#;
    let (_, fills) = drawn(&[&format!("{GREY}{hanging}")]);
    assert_eq!(fills, [(500, 0, 0, 220)]);
}

#[test]
fn automatic_text_turns_white_on_a_dark_fill() {
    let ink = |fill: &str| {
        let shd = format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>"#);
        compose(&[&shd]).pages[0].lines[1].runs[0].color.r
    };
    assert_eq!((ink("0F124A"), ink("E0E0E0")), (1.0, 0.0));
}

#[test]
fn a_direct_auto_fill_clears_the_one_of_the_style() {
    let clear = r#"<w:pStyle w:val="Grey"/><w:shd w:val="clear" w:color="auto" w:fill="auto"/>"#;
    assert_eq!(drawn(&[clear]).1, []);
}

#[test]
fn a_declared_between_leaves_the_bottom_room_inside_the_box() {
    // L-PBDRBETWEEN (`sonda168.py`): the `w:space` of the bottom border,
    // 4 pt, without its rule - which must be there.
    let step = |boxed: &str| {
        let page = &compose(&[boxed, boxed]).pages[0];
        page.lines[2].baseline_tw.get() - page.lines[1].baseline_tw.get()
    };
    let with =
        |boxed: String, between: &str| boxed.replace("</w:pBdr>", &format!("{between}</w:pBdr>"));
    let nil = r#"<w:between w:val="nil"/>"#;
    assert_eq!(step(&boxed()), 220);
    assert_eq!(step(&with(boxed(), nil)), 220 + 80);
    let open = boxed().replace(r#"<w:bottom w:val="single""#, r#"<w:bottom w:val="nil""#);
    assert_eq!(step(&with(open, nil)), 220);
}

#[test]
fn a_neighbour_with_between_takes_the_room_of_the_outer_rules() {
    // L-PBDRBETWEEN (`sonda168b.py`): the paragraphs around the box have no
    // border but declare `w:between`: no room above, 4 pt below. The rules
    // are still drawn.
    let nil = r#"<w:between w:val="nil"/>"#;
    let plain = format!("<w:pBdr>{nil}</w:pBdr>");
    let boxed = boxed().replace("</w:pBdr>", &format!("{nil}</w:pBdr>"));
    let page = &compose(&[&plain, &boxed, &plain]).pages[0];
    let tops = [1, 2, 3].map(|index| page.lines[index].baseline_tw.get());
    assert_eq!([tops[1] - tops[0], tops[2] - tops[1]], [220, 220 + 80]);
    assert_eq!(page.rules.len(), 4);
}

#[test]
fn a_between_on_one_side_only_parts_the_boxes() {
    // L-PBDRBETWEEN, L4-090: 5.5 pt below the first box and above the
    // second one.
    let nil = r#"<w:between w:val="nil"/>"#;
    let with = boxed().replace("</w:pBdr>", &format!("{nil}</w:pBdr>"));
    let page = &compose(&[&with, &boxed()]).pages[0];
    let tops = [1, 2].map(|index| page.lines[index].baseline_tw.get());
    assert_eq!(tops[1] - tops[0], 220 + 2 * 110);
}

#[test]
fn an_inherited_between_keeps_every_box_apart() {
    // L-PBDRBETWEEN, L4-106 (`sonda435.py`): each box has its own top and
    // bottom rule, 5.5 pt each, unless the lower paragraph declares the
    // element itself.
    let open = format!(r#"<w:pStyle w:val="Open"/>{}"#, boxed());
    let step = |pprs: &[&str]| {
        let page = &compose(pprs).pages[0];
        let tops: Vec<_> = page
            .lines
            .iter()
            .map(|line| line.baseline_tw.get())
            .collect();
        (tops[2] - tops[1], page.rules.len())
    };
    assert_eq!(step(&[&open, &open]), (220 + 2 * 110, 8));
    let own = boxed().replace("</w:pBdr>", r#"<w:between w:val="nil"/></w:pBdr>"#);
    let own = format!(r#"<w:pStyle w:val="Open"/>{own}"#);
    assert_eq!(step(&[&open, &own]).0, 220 + 80);
    assert_eq!(step(&[&own, &open]).0, 220 + 2 * 110);
    // `sonda436.py`: only the upper paragraph's inherited one counts.
    assert_eq!(step(&[&open, &boxed()]).0, 220 + 2 * 110);
    assert_eq!(step(&[&boxed(), &open]).0, 220);
}

#[test]
fn a_page_does_not_open_a_box_with_between_again() {
    // L-PBDRBETWEEN, L4-089: the text starts at the page top.
    let nil = r#"<w:between w:val="nil"/>"#;
    let with = boxed().replace("</w:pBdr>", &format!("{nil}</w:pBdr>"));
    let first_line = |ppr: &str, count: usize| {
        let document = compose(&vec![ppr; count]);
        document.pages[1].lines[0].baseline_tw.get() - document.pages[0].lines[0].baseline_tw.get()
    };
    assert_eq!(first_line(&with, 80), 0);
    assert_eq!(first_line(&boxed(), 80), 110);
}

#[test]
fn the_box_of_a_list_item_starts_at_its_marker() {
    // `sonda201.py`: the hanging of the level counts like a declared one,
    // so the item shares the box of a plain neighbour at the marker.
    let item = |ind: &str| {
        let number = r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#;
        format!("{number}{}{ind}", boxed())
    };
    let sides = |second: &str| drawn(&[&boxed(), second]).0;
    let one_box = sides(&boxed());
    assert_eq!(sides(&item("")), one_box);
    let apart = sides(&item(r#"<w:ind w:firstLine="0"/>"#));
    assert_ne!(apart, one_box, "a first line drops the hanging");
}
