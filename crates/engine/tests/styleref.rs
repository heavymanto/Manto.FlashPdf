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

//! L-STYLEREF (R-13): a header or a footer that repeats a title takes it
//! from the page it stands on (`sonda692.py`).

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

const STYLES: &str = concat!(
    r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>"#,
    r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
    r#"<w:style w:type="paragraph" w:styleId="berschrift1"><w:name w:val="heading 1"/>"#,
    r#"<w:aliases w:val="Titel (UBR),hh"/><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:style>"#,
    r#"<w:style w:type="paragraph" w:styleId="Mio"><w:name w:val="Mio Stile"/></w:style>"#,
    r#"<w:style w:type="paragraph" w:styleId="Dopo"><w:name w:val="Dopo"/></w:style>"#,
    r#"<w:style w:type="paragraph" w:styleId="Cor"><w:name w:val="Cornice"/></w:style>"#,
    r#"<w:style w:type="character" w:styleId="Car"><w:name w:val="Segno"/></w:style>"#,
);

const NUMBERING: &str = concat!(
    r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="1"/>"#,
    r#"<w:numFmt w:val="upperLetter"/><w:lvlText w:val="Cap %1."/><w:lvlJc w:val="left"/></w:lvl></w:abstractNum>"#,
    r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
);

fn part(tag: &str, inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:{tag} xmlns:w="{}">{inner}</w:{tag}>"#,
        support::W_NS
    )
}

fn paragraph(style: &str, text: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

fn opens_page() -> &'static str {
    r#"<w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>nuova</w:t></w:r></w:p>"#
}

/// Page 1 has no title, page 2 two, page 3 none, page 4 one in a table and
/// one under it.
fn body() -> String {
    let cell = paragraph("berschrift1", "Gamma");
    [
        opens_page(),
        &paragraph("berschrift1", "Alfa"),
        &paragraph("berschrift1", "Beta"),
        &paragraph("Mio", "mio due"),
        r#"<w:p><w:r><w:t xml:space="preserve">la </w:t></w:r><w:r><w:rPr><w:rStyle w:val="Car"/></w:rPr><w:t xml:space="preserve">parte </w:t></w:r><w:r><w:rPr><w:rStyle w:val="Car"/><w:b/></w:rPr><w:t>segnata</w:t></w:r></w:p>"#,
        opens_page(),
        opens_page(),
        &format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{cell}</w:tc></w:tr></w:tbl>"#
        ),
        &paragraph("berschrift1", "Delta"),
        r#"<w:p><w:pPr><w:pStyle w:val="Cor"/><w:framePr w:w="3000" w:h="400" w:hRule="exact" w:wrap="around" w:vAnchor="page" w:hAnchor="margin" w:y="12000"/></w:pPr><w:r><w:t>in cornice</w:t></w:r></w:p>"#,
        &paragraph("Dopo", "dopo"),
    ]
    .concat()
}

fn compose(instruction: &str, footer: bool) -> Composed {
    let dir = TempDir::new("styleref");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let field = format!(
        r#"<w:p><w:fldSimple w:instr=" {} "><w:r><w:t>vecchio</w:t></w:r></w:fldSimple></w:p>"#,
        instruction.replace('"', "&quot;")
    );
    let wrap = |inner: &str| {
        format!(
            r#"<?xml version="1.0"?><w:{{}} xmlns:w="{}">{inner}</w:{{}}>"#,
            support::W_NS
        )
    };
    let spec = DocxSpec::a4(&["prima"])
        .with_extra_body(&body())
        .with_styles(&wrap(STYLES).replace("{}", "styles"))
        .with_numbering(&wrap(NUMBERING).replace("{}", "numbering"));
    let spec = if footer {
        spec.with_footer(&part("ftr", &field))
    } else {
        spec.with_header(&part("hdr", &field))
    };
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// What the field writes on every page: the text of the first line of the
/// page, or of the last one.
fn shown(instruction: &str, footer: bool) -> Vec<String> {
    let face = FaceSpec::probe();
    let names: Vec<(u16, char)> = (' '..='z')
        .filter_map(|letter| Some((glyph_id(&face, letter)?, letter)))
        .collect();
    let pages = compose(instruction, footer).document.pages;
    assert_eq!(pages.len(), 4);
    pages
        .iter()
        .map(|page| {
            let edge = |line: &&pdf_out::RenderLine| {
                let y = line.baseline_tw.get();
                if footer { -y } else { y }
            };
            let line = page.lines.iter().min_by_key(edge).expect("a line");
            let inside = if footer {
                line.baseline_tw.get() > 16100
            } else {
                line.baseline_tw.get() < 720
            };
            let glyphs = line.runs.iter().flat_map(|run| &run.glyphs);
            let text = glyphs.map(|glyph| {
                let found = names.iter().find(|(id, _)| *id == glyph.id);
                found.map_or('?', |(_, letter)| *letter)
            });
            if inside {
                text.collect()
            } else {
                String::new()
            }
        })
        .collect()
}

#[test]
fn the_first_title_of_the_page_or_the_last_one_before_it() {
    let expected = ["Alfa", "Alfa", "Beta", "Gamma"];
    assert_eq!(shown(r#"STYLEREF "heading 1""#, false), expected);
    assert_eq!(
        shown(r#"STYLEREF "Heading 1" \* MERGEFORMAT"#, true),
        expected
    );
    assert_eq!(shown(r#"styleref "Mio Stile""#, false), ["mio due"; 4]);
    // No page before holds one: the first that follows.
    assert_eq!(shown("STYLEREF Dopo", false), ["dopo"; 4]);
}

#[test]
fn the_last_switch_takes_the_last_title_of_the_page() {
    assert_eq!(
        shown(r#"STYLEREF "heading 1" \l"#, false),
        ["Alfa", "Beta", "Beta", "Delta"]
    );
}

#[test]
fn the_number_switches_write_the_number_without_its_last_dot() {
    for switch in ["\\n", "\\r", "\\w"] {
        assert_eq!(
            shown(
                &format!(r#"STYLEREF "heading 1"{switch}  \* MERGEFORMAT"#),
                false
            ),
            ["Cap A", "Cap A", "Cap B", "Cap C"]
        );
    }
    assert_eq!(shown(r#"STYLEREF "Mio Stile" \n"#, false), [""; 4]);
}

#[test]
fn a_style_answers_to_every_name_word_gives_it() {
    let expected = ["Alfa", "Alfa", "Beta", "Gamma"];
    for name in [
        "1",
        "berschrift1",
        "\"Titel (UBR)\"",
        "\"Überschrift 1;Titel (UBR)\"",
        "\"Überschrift 1\"",
        "\"heading 1,hh\"",
    ] {
        assert_eq!(
            shown(&format!("STYLEREF {name}"), false),
            expected,
            "{name}"
        );
    }
}

#[test]
fn a_title_in_a_frame_counts_like_the_others() {
    // `sonda694.py`: text boxes too.
    assert_eq!(shown("STYLEREF Cornice", false), ["in cornice"; 4]);
}

#[test]
fn a_character_style_gives_the_marked_text() {
    assert_eq!(shown("STYLEREF Segno", false), ["parte segnata"; 4]);
}

#[test]
fn a_style_without_text_writes_nothing_and_says_so() {
    let composed = compose("STYLEREF Assente", false);
    let engine::FallbackDecision::Fallback(reasons) = &composed.decision else {
        panic!("the missing title is a reason");
    };
    assert!(
        reasons
            .iter()
            .any(|reason| reason.location == "word/header1.xml")
    );
    assert_eq!(shown("STYLEREF Assente", false), [""; 4]);
}
