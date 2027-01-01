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

//! L-PAGESIDE (R-12): a section that starts on an odd or an even page, or
//! that numbers its pages again, may leave a sheet blank. The sheet does not
//! print, it counts, and it turns the headers of the next pages
//! (`sonda693.py`).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

const STYLES: &str = concat!(
    r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>"#,
    r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
);

fn root(tag: &str, inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:{tag} xmlns:w="{}">{inner}</w:{tag}>"#,
        support::W_NS
    )
}

/// A section: how many pages, its `w:type`, its first number.
type Section = (usize, &'static str, Option<u32>);

/// The text every page carries above its own. With even headers, the even pages
/// carry none: the document declares the default header only.
fn sides(sections: &[Section], even_and_odd: bool, instruction: &str) -> Vec<String> {
    let dir = TempDir::new("page-side");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut body = String::new();
    let mut last = String::new();
    for (index, (pages, kind, start)) in sections.iter().enumerate() {
        let reference = if index == 0 {
            r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#
        } else {
            ""
        };
        let kind = match *kind {
            "" => String::new(),
            kind => format!(r#"<w:type w:val="{kind}"/>"#),
        };
        let start = start.map_or(String::new(), |start| format!(r#" w:start="{start}""#));
        let section = format!(
            r#"<w:sectPr>{reference}{kind}<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1400" w:right="700" w:bottom="1400" w:left="700" w:header="600" w:footer="600" w:gutter="0"/><w:pgNumType w:fmt="upperLetter"{start}/></w:sectPr>"#
        );
        for page in 0..*pages {
            let opens = if page > 0 { "<w:pageBreakBefore/>" } else { "" };
            let closes = page + 1 == *pages && index + 1 < sections.len();
            let section = if closes { section.as_str() } else { "" };
            body +=
                &format!(r#"<w:p><w:pPr>{opens}{section}</w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#);
        }
        last = section;
    }
    let settings = if even_and_odd {
        "<w:evenAndOddHeaders/>"
    } else {
        ""
    };
    let field = format!(
        r#"<w:p><w:fldSimple w:instr=" {instruction} "><w:r><w:t>z</w:t></w:r></w:fldSimple></w:p>"#
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&root("styles", STYLES))
        .with_settings(&root("settings", settings))
        .with_header(&root("hdr", &field))
        .with_sectpr(&last);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let pages = engine
        .compose(&docx)
        .expect("the fixture composes")
        .document
        .pages;
    let face = FaceSpec::probe();
    let names: Vec<(u16, char)> = (' '..='z')
        .filter_map(|letter| Some((glyph_id(&face, letter)?, letter)))
        .collect();
    pages
        .iter()
        .map(|page| {
            let above = page
                .lines
                .iter()
                .filter(|line| line.baseline_tw.get() < 1400);
            let glyphs = above
                .flat_map(|line| &line.runs)
                .flat_map(|run| &run.glyphs);
            glyphs
                .filter_map(|glyph| names.iter().find(|(id, _)| *id == glyph.id))
                .map(|(_, letter)| *letter)
                .collect()
        })
        .collect()
}

#[test]
fn a_section_on_an_odd_or_even_page_skips_a_number() {
    let page = |sections: &[Section]| sides(sections, false, "PAGE");
    assert_eq!(
        page(&[(2, "", None), (2, "oddPage", None)]),
        ["A", "B", "C", "D"]
    );
    assert_eq!(
        page(&[(1, "", None), (2, "oddPage", None)]),
        ["A", "C", "D"]
    );
    assert_eq!(
        page(&[
            (1, "", None),
            (2, "oddPage", None),
            (1, "oddPage", None),
            (2, "", None)
        ]),
        ["A", "C", "D", "E", "F", "G"]
    );
    assert_eq!(
        page(&[(2, "", None), (2, "evenPage", None)]),
        ["A", "B", "D", "E"]
    );
    assert_eq!(page(&[(1, "evenPage", None), (1, "", None)]), ["B", "C"]);
    // Its own first number wins over the count.
    assert_eq!(
        page(&[(1, "", None), (2, "oddPage", Some(2))]),
        ["A", "B", "C"]
    );
}

#[test]
fn the_blank_sheet_turns_the_even_headers() {
    let page = |sections: &[Section]| sides(sections, true, "PAGE");
    assert_eq!(
        page(&[(1, "", None), (3, "oddPage", None)]),
        ["A", "C", "", "E"]
    );
    // A section that starts again at one stands on an odd page.
    assert_eq!(
        page(&[(3, "", None), (2, "", Some(1))]),
        ["A", "", "C", "A", ""]
    );
    assert_eq!(page(&[(2, "", None), (2, "", Some(2))]), ["A", "", "", "C"]);
    assert_eq!(page(&[(1, "", None), (2, "", Some(2))]), ["A", "", "C"]);
    // The declared side comes before the one of the number.
    assert_eq!(
        page(&[(1, "", None), (3, "oddPage", Some(2))]),
        ["A", "B", "", "D"]
    );
    // The first page of the document is odd, whatever its number.
    assert_eq!(page(&[(3, "", Some(4))]), ["D", "", "F"]);
}

#[test]
fn the_format_switch_of_the_field_shapes_the_number() {
    let page = |instruction: &str| sides(&[(3, "", None)], false, instruction);
    assert_eq!(page(r"PAGE \* roman"), ["i", "ii", "iii"]);
    assert_eq!(page(r"PAGE \* ROMAN \* MERGEFORMAT"), ["I", "II", "III"]);
    assert_eq!(page(r"PAGE \* alphabetic"), ["a", "b", "c"]);
    assert_eq!(page(r"PAGE  \* MERGEFORMAT"), ["A", "B", "C"]);
    assert_eq!(page(r"NUMPAGES \* roman"), ["iii"; 3]);
}
