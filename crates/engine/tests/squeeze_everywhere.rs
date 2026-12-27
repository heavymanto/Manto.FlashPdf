// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-SQUEEZEALL (R-03, `sonda331.py`, `sonda332.py`): from
//! compatibility mode 15 a justified line squeezes its spaces in the
//! notes, in the headers and in the text boxes just as in the body.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, W_NS, docx_bytes, font_config, ttf};

const TEXT: &str = "aaaa aaa aaaaaa aa aaaaaaa aaa aaaa aaaaa aa aaaaaa aaa aaaaaaaa aaaa aa aaaaa aaa aaaaaa \
                    aaaa aaaaaaa aa aaa aaaaa aaaa aaaaaa aa aaaaaaa aaaa aaa aaaaa aaaaaa aaa aa aaaaaaaa";

#[derive(Clone, Copy, Debug)]
enum Place {
    Body,
    Note,
    Header,
    Textbox,
}

/// The glyphs of every line of the text after the first, standing in
/// `place`: the first line of a note also holds its number, and a line
/// that ends elsewhere changes the next ones.
fn line_lengths(place: Place, mode: u32, right_tw: i32) -> Vec<usize> {
    let text = format!(
        r#"<w:p><w:pPr><w:ind w:right="{right_tw}"/><w:jc w:val="both"/></w:pPr><w:r><w:t>{TEXT}</w:t></w:r></w:p>"#
    );
    let root =
        |name: &str, inner: &str| format!(r#"<w:{name} xmlns:w="{W_NS}">{inner}</w:{name}>"#);
    let styles = root(
        "styles",
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>"#,
    );
    let settings = root(
        "settings",
        &format!(
            r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat>"#
        ),
    );
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_settings(&settings);
    let host = |inner: &str| format!("<w:p><w:r><w:t>b</w:t></w:r>{inner}</w:p>");
    let spec = match place {
        Place::Body => DocxSpec {
            extra_body: text,
            ..spec
        },
        Place::Note => DocxSpec {
            extra_body: host(r#"<w:r><w:footnoteReference w:id="2"/></w:r>"#),
            ..spec
        }
        .with_footnotes(&root(
            "footnotes",
            &format!(r#"<w:footnote w:id="2">{text}</w:footnote>"#),
        )),
        Place::Header => DocxSpec {
            extra_body: host(""),
            ..spec
        }
        .with_header(&root("hdr", &text)),
        Place::Textbox => DocxSpec {
            extra_body: host(&format!(
                r#"<w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor behindDoc="0" distT="0" distB="0" distL="0" distR="0" simplePos="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="column"><wp:posOffset>0</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>400000</wp:posOffset></wp:positionV><wp:extent cx="6645910" cy="2540000"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:docPr id="2" name="Box"/><wp:wrapNone/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:txbx><w:txbxContent>{text}</w:txbxContent></wps:txbx><wps:bodyPr lIns="0" tIns="0" rIns="0" bIns="0"/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice></mc:AlternateContent></w:r>"#
            )),
            ..spec
        },
    };
    let dir = TempDir::new(&format!("squeeze-{place:?}-{mode}-{right_tw}"));
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = &composed.document.pages[0];
    page.lines
        .iter()
        .chain(page.textboxes.iter().flat_map(|textbox| &textbox.lines))
        .map(|line| line.runs.iter().map(|run| run.glyphs.len()).sum())
        // The host line holds one letter and at most a note number.
        .filter(|&glyphs: &usize| glyphs > 3)
        .skip(1)
        .collect()
}

#[test]
fn every_justified_line_squeezes_like_the_body() {
    let mut squeezed = 0;
    for right_tw in (3000..3600).step_by(60) {
        let body = line_lengths(Place::Body, 15, right_tw);
        let loose = line_lengths(Place::Body, 14, right_tw);
        squeezed += usize::from(body != loose);
        for place in [Place::Note, Place::Header, Place::Textbox] {
            assert_eq!(
                line_lengths(place, 14, right_tw),
                loose,
                "{place:?} 14 {right_tw}"
            );
            assert_eq!(
                line_lengths(place, 15, right_tw),
                body,
                "{place:?} 15 {right_tw}"
            );
        }
    }
    assert!(squeezed > 0, "the sweep meets the squeeze");
}
