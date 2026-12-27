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

//! L-BLANKBREAK (R-28, `sonda376.py`): the line a `w:br` closes empty is as
//! tall as the run of the break, the line behind the last break as the
//! paragraph mark, spaces in it or not. Each form is held against the same
//! lines written as paragraphs, in the body, in a cell and in a text box.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

#[derive(Clone, Copy, Debug)]
enum Place {
    Body,
    Cell,
    Box,
}

fn styles() -> String {
    format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    )
}

/// A paragraph with a mark and runs of their own sizes, in half-points.
fn par(mark: u32, runs: &[(u32, &str)]) -> String {
    let runs: String = runs
        .iter()
        .map(|(size, content)| {
            format!(r#"<w:r><w:rPr><w:sz w:val="{size}"/></w:rPr>{content}</w:r>"#)
        })
        .collect();
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:rPr><w:sz w:val="{}"/></w:rPr>"#,
            r#"</w:pPr>{}</w:p>"#
        ),
        mark, runs
    )
}

/// The baseline of the text behind `paragraphs` in `place`.
fn next_line(place: Place, paragraphs: &str) -> i32 {
    let content = format!("{paragraphs}{}", par(22, &[(22, "<w:t>next</w:t>")]));
    let body = match place {
        Place::Body => content,
        Place::Cell => format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="dxa"/></w:tblPr><w:tblGrid>"#,
                r#"<w:gridCol w:w="5000"/></w:tblGrid><w:tr><w:tc><w:tcPr>"#,
                r#"<w:tcW w:w="5000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl><w:p/>"#
            ),
            content
        ),
        Place::Box => format!(
            concat!(
                r##"<w:p><w:r><w:pict><v:shape id="b" type="#_x0000_t202" style="position:absolute;"##,
                r#"margin-left:0;margin-top:0;width:264pt;height:400pt">"#,
                r#"<v:textbox inset="0,0,0,0"><w:txbxContent>{}</w:txbxContent></v:textbox>"#,
                r#"</v:shape></w:pict></w:r></w:p>"#
            ),
            content
        ),
    };
    let dir = TempDir::new("blank-break");
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let page = &composed.document.pages[0];
    let baselines: Vec<i32> = match place {
        Place::Box => {
            let lines = page.textboxes[0].lines.iter();
            lines.map(|line| line.baseline_tw.get()).collect()
        }
        _ => {
            let lines = page.lines.iter().filter(|line| !line.runs.is_empty());
            lines.map(|line| line.baseline_tw.get()).collect()
        }
    };
    *baselines.last().expect("the line of the text")
}

const BR: &str = "<w:br/>";
const TEXT: &str = "<w:t>text</w:t>";
const BLANK: &str = r#"<w:t xml:space="preserve">  </w:t>"#;

/// The runs of one paragraph, all of size `run`, against the marks and the
/// texts of the paragraphs it reads as.
fn reads_as(contents: &[&str], lines: impl Fn(u32, u32) -> String) {
    for place in [Place::Body, Place::Cell, Place::Box] {
        for (run, mark) in [(20, 40), (40, 20)] {
            let runs: Vec<(u32, &str)> = contents.iter().map(|content| (run, *content)).collect();
            assert_eq!(
                next_line(place, &par(mark, &runs)),
                next_line(place, &lines(run, mark)),
                "{place:?}, run {run}, mark {mark}"
            );
        }
    }
}

#[test]
fn the_line_behind_the_last_break_is_the_mark() {
    reads_as(&[TEXT, BR], |run, mark| {
        par(mark, &[(run, TEXT)]) + &par(mark, &[])
    });
}

#[test]
fn a_bare_break_line_is_its_run() {
    reads_as(&[BR], |run, mark| par(run, &[]) + &par(mark, &[]));
    reads_as(&[BR, BR], |run, mark| {
        par(run, &[]).repeat(2) + &par(mark, &[])
    });
    reads_as(&[BR, TEXT], |run, mark| {
        par(run, &[]) + &par(mark, &[(run, TEXT)])
    });
}

#[test]
fn spaces_behind_the_last_break_read_the_mark() {
    reads_as(&[TEXT, BR, BLANK], |run, mark| {
        par(mark, &[(run, TEXT)]) + &par(mark, &[])
    });
}
