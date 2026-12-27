// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-ANCHORLEAD (R-45, `sonda414.py`, `sonda415.py`, the real L5-189): an
//! object placed by its paragraph starts below the space after of the
//! paragraph above. The space before and the top border of its own
//! paragraph stand below that origin.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, TempDir, docx_bytes, flat_png, font_config, write_probe_font};

const OFFSET_TW: i32 = 100;
const HEIGHT_TW: i32 = 1000;
const MEDIA: &str = "rIdMedia1";

fn picture(wrap: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" "#,
            r#"simplePos="0" relativeHeight="2" behindDoc="0" locked="0" layoutInCell="1" "#,
            r#"allowOverlap="1"><wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>3810000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>{}</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="635000" cy="{}"/><wp:{}/><wp:docPr id="1" name="p"/><a:graphic>"#,
            r#"<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic><pic:blipFill><a:blip r:embed="MEDIA"/></pic:blipFill></pic:pic>"#,
            r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#
        ),
        OFFSET_TW * 635,
        HEIGHT_TW * 635,
        wrap
    )
}

const BOX: &str = concat!(
    r##"<w:r><w:pict><v:shape id="b" type="#_x0000_t202" style="position:absolute;"##,
    r##"margin-left:300pt;margin-top:5pt;width:50pt;height:50pt;z-index:10;"##,
    r##"mso-position-horizontal-relative:text;mso-position-vertical-relative:text" stroked="f">"##,
    r#"<v:textbox><w:txbxContent><w:p><w:r><w:t>B</w:t></w:r></w:p></w:txbxContent>"#,
    r#"</v:textbox></v:shape></w:pict></w:r>"#
);

/// The tops of the object and of the first line of its paragraph.
fn tops(above: &str, props: &str, object: &str) -> (i32, i32) {
    let run = r#"<w:r><w:t>A</w:t></w:r>"#;
    let composed = compose(&format!(
        "{above}<w:p><w:pPr>{props}</w:pPr>{object}{run}</w:p>"
    ));
    let page = &composed.document.pages[0];
    let object = page.anchored_images.first().map(|image| image.y_tw.get());
    let object = object.or(page.textboxes.first().map(|area| area.y_tw.get()));
    let line = page.lines.last().expect("the paragraph has a line");
    (
        object.expect("the object is placed"),
        line.baseline_tw.get(),
    )
}

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("anchor-lead");
    write_probe_font(&dir);
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles);
    spec.extra_body = body.replace("MEDIA", MEDIA);
    spec.media = vec![("word/media/image1.png".to_string(), flat_png(2, 2, 2, 200))];
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
}

#[test]
fn an_object_stands_above_the_space_before_of_its_paragraph() {
    let above = |after: i32| {
        format!(
            r#"<w:p><w:pPr><w:spacing w:after="{after}"/></w:pPr><w:r><w:t>A</w:t></w:r></w:p>"#
        )
    };
    let table = concat!(
        r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:tcPr/>"#,
        r#"<w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
    );
    let objects = [
        picture("wrapNone"),
        picture("wrapSquare wrapText=\"bothSides\""),
        picture("wrapTopAndBottom"),
        BOX.to_string(),
    ];
    let spacing = |before: i32| format!(r#"<w:spacing w:before="{before}"/>"#);
    let border = concat!(
        r#"<w:pBdr><w:top w:val="single" w:sz="8" w:space="4" w:color="FF0000"/></w:pBdr>"#,
        r#"<w:spacing w:before="240"/>"#
    );
    for object in &objects {
        for over in ["", &above(0), &above(120), table] {
            let (origin, text) = tops(over, &spacing(0), object);
            let (moved, below) = tops(over, &spacing(240), object);
            assert_eq!(moved, origin, "{over} {object}");
            let room = if over.contains("120") { 120 } else { 240 };
            assert_eq!(below - text, room, "{over} {object}");
            let (bordered, lower) = tops(over, border, object);
            assert_eq!(bordered, origin, "{over} {object}");
            assert!(lower > below, "{over} {object}");
        }
        // The space after of the paragraph above moves the object.
        let near = tops(&above(0), &spacing(240), object).0;
        assert_eq!(tops(&above(120), &spacing(240), object).0 - near, 120);
    }
}

#[test]
fn an_object_does_not_cut_the_sentence_it_is_anchored_in() {
    // L-ANCHORFIRST (R-29, `sonda418.py`): the place of the anchor in the
    // text does not count.
    let words = |count: usize| vec!["AAAA"; count].join(" ");
    let run = |text: &str| format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let spots = |body: &str| {
        let composed = compose(&format!("<w:p>{body}</w:p>"));
        let lines = composed.document.pages[0].lines.iter();
        lines
            .map(|line| {
                let glyphs: usize = line.runs.iter().map(|run| run.glyphs.len()).sum();
                (line.baseline_tw.get(), line.runs[0].x_tw.get(), glyphs)
            })
            .collect::<Vec<_>>()
    };
    let objects = [
        picture("wrapNone"),
        picture("wrapSquare wrapText=\"bothSides\""),
        picture("wrapTopAndBottom"),
        BOX.to_string(),
    ];
    for object in &objects {
        let whole = spots(&format!("{object}{}", run(&words(90))));
        for before in [3, 60, 89] {
            let (head, tail) = (words(before) + " ", words(90 - before));
            let cut = spots(&format!("{}{object}{}", run(&head), run(&tail)));
            assert_eq!(cut, whole, "{before} {object}");
        }
        let last = spots(&format!("{}{object}", run(&words(90))));
        assert_eq!(last, whole, "{object}");
        // A tab in the sentence changes nothing.
        let tab = r#"<w:r><w:tab/></w:r>"#;
        let cut = spots(&format!("{}{tab}{object}{}", run("A"), run("B")));
        let plain = spots(&format!("{object}{}{tab}{}", run("A"), run("B")));
        assert_eq!(cut, plain, "{object}");
        assert_eq!(cut.len(), 1, "{object}");
        // The paragraph behind a line with a tab stays beside the object.
        if object.contains("wrapSquare") {
            let behind = spots(&format!(
                "{}{tab}{object}</w:p><w:p>{}",
                run("A"),
                run(&words(90))
            ));
            assert_eq!(behind[1].0, behind[2].0, "both sides of one line");
        }
    }
}

#[test]
fn an_object_behind_the_text_of_a_cell_adds_no_line() {
    // L-ANCHORFIRST (R-29, `sonda419.py`).
    let below = |inner: &str| {
        let composed = compose(&format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="5000" w:type="dxa"/></w:tcPr><w:p>{inner}</w:p></w:tc></w:tr></w:tbl><w:p><w:r><w:t>B</w:t></w:r></w:p>"#
        ));
        let line = composed.document.pages[0].lines.last();
        line.expect("the text below the table").baseline_tw.get()
    };
    let run = r#"<w:r><w:t>A</w:t></w:r>"#;
    for object in [picture("wrapNone"), BOX.to_string()] {
        assert_eq!(
            below(&format!("{run}{object}")),
            below(&format!("{object}{run}"))
        );
        assert_eq!(below(&format!("{run}{object}{run}")), below(run));
    }
}

#[test]
fn a_line_of_a_box_sits_by_its_own_line_rule() {
    // L-BOXLINE (R-29, `sonda422.py`, `sonda423.py`): 220 twips of line,
    // 176 above the baseline.
    let bases = |rules: &[(&str, i32)]| {
        let paras: String = rules
            .iter()
            .map(|(rule, line)| {
                format!(
                    r#"<w:p><w:pPr><w:spacing w:line="{line}" w:lineRule="{rule}"/></w:pPr><w:r><w:t>B</w:t></w:r></w:p>"#
                )
            })
            .collect();
        let start = BOX.find("<w:txbxContent>").expect("the content") + "<w:txbxContent>".len();
        let end = BOX.find("</w:txbxContent>").expect("the content ends");
        let object = format!("{}{paras}{}", &BOX[..start], &BOX[end..]);
        let composed = compose(&format!("<w:p>{object}<w:r><w:t>A</w:t></w:r></w:p>"));
        let area = &composed.document.pages[0].textboxes[0];
        let lines = area.lines.iter().map(|line| &line.runs[0]);
        lines
            .map(|run| run.baseline_offset_tw.get())
            .collect::<Vec<_>>()
    };
    let plain = bases(&[("auto", 240), ("auto", 240)]);
    let top = plain[0] - 176;
    assert_eq!(bases(&[("exact", 300)]), [top + 240]);
    assert_eq!(bases(&[("exact", 200)]), [top + 160]);
    assert_eq!(bases(&[("atLeast", 300)]), [top + 80 + 176]);
    assert_eq!(bases(&[("atLeast", 200)]), [top + 176]);
    let mixed = bases(&[("exact", 300), ("auto", 240), ("exact", 200)]);
    assert_eq!(mixed, [top + 240, top + 300 + 176, top + 300 + 220 + 160]);
}
