// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-ENDHANG (R-05): the blanks that end a line stay out of the width a
//! right alignment reads, as they do for the centre. L-SLANTPLACE (R-05):
//! from compatibility mode 15 on, the room of an italic line end
//! (L-SLANTFIT) counts when the line is placed. L-ENDFIELD (R-05): one
//! blank right after the field that ends a line counts.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// A twelfth of the 220 tw line of the probe face at 11 pt.
const ROOM_TW: i32 = 18;
const ITALIC: &str = r#"<w:rPr><w:i/></w:rPr>"#;

/// Where the last run with letters of the only line of the document starts.
fn start(mode: &str, ppr: &str, runs: &str) -> i32 {
    start_in(false, mode, ppr, runs)
}

/// The same line in the header of the page.
fn start_in_header(mode: &str, ppr: &str, runs: &str) -> i32 {
    start_in(true, mode, ppr, runs)
}

fn start_in(header: bool, mode: &str, ppr: &str, runs: &str) -> i32 {
    let dir = TempDir::new("line-end-align");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut italic = FaceSpec::probe();
    italic.subfamily = "Italic".to_string();
    dir.write("ProbeItalic.ttf", &ttf(&italic));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    );
    let settings = format!(
        concat!(
            r#"<w:settings xmlns:w="{}"><w:compat><w:compatSetting"#,
            r#" w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word""#,
            r#" w:val="{}"/></w:compat></w:settings>"#
        ),
        support::W_NS,
        mode
    );
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_settings(&settings);
    let paragraph = format!("<w:p><w:pPr>{ppr}</w:pPr>{runs}</w:p>");
    let spec = if header {
        let part = format!(r#"<w:hdr xmlns:w="{}">{paragraph}</w:hdr>"#, support::W_NS);
        let section = concat!(
            r#"<w:sectPr><w:headerReference w:type="default" r:id="rIdH1"/>"#,
            r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440""#,
            r#" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>"#,
            r#"</w:sectPr>"#
        );
        spec.with_header(&part).with_sectpr(section)
    } else {
        spec.with_extra_body(&paragraph)
    };
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    if !header {
        assert_eq!(lines.len(), 1, "the fixture holds one line");
    }
    let runs = lines[0].runs.iter();
    runs.filter(|run| run.glyphs.len() >= 4)
        .map(|run| run.x_tw.get())
        .next_back()
        .expect("the line carries a word")
}

fn run(rpr: &str, text: &str) -> String {
    format!(r#"<w:r>{rpr}<w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

const RIGHT: &str = r#"<w:jc w:val="right"/>"#;
const CENTER: &str = r#"<w:jc w:val="center"/>"#;

#[test]
fn the_blanks_that_end_a_right_line_hang() {
    for mode in ["14", "15"] {
        let word = start(mode, RIGHT, &run("", "ABAB"));
        assert_eq!(start(mode, RIGHT, &run("", "ABAB ")), word);
        assert_eq!(start(mode, RIGHT, &run("", "ABAB   ")), word);
        let apart = run("", "ABAB") + &run(ITALIC, " ");
        assert_eq!(start(mode, RIGHT, &apart), word);
    }
}

#[test]
fn an_italic_end_leaves_its_room_on_the_right() {
    let word = start("15", RIGHT, &run("", "ABAB"));
    assert_eq!(start("15", RIGHT, &run(ITALIC, "ABAB")), word - ROOM_TW);
    // The last visible letter decides, not the blank after it.
    let apart = run(ITALIC, "ABAB") + &run("", " ");
    assert_eq!(start("15", RIGHT, &apart), word - ROOM_TW);
    assert_eq!(start("14", RIGHT, &run(ITALIC, "ABAB")), word);
}

#[test]
fn an_italic_end_moves_the_centre_by_half_its_room() {
    let word = start("15", CENTER, &run("", "ABAB"));
    assert_eq!(
        start("15", CENTER, &run(ITALIC, "ABAB")),
        word - ROOM_TW / 2
    );
    assert_eq!(start("14", CENTER, &run(ITALIC, "ABAB")), word);
}

#[test]
fn an_italic_end_leaves_a_left_line_alone() {
    let word = start("15", "", &run("", "ABAB"));
    assert_eq!(start("15", "", &run(ITALIC, "ABAB")), word);
}

#[test]
fn a_right_stop_reads_the_same_width() {
    let stop = r#"<w:tabs><w:tab w:val="right" w:pos="6000"/></w:tabs>"#;
    let tabbed = |rpr: &str, text: &str| {
        let runs = run("", "A") + "<w:r><w:tab/></w:r>" + &run(rpr, text);
        start("15", stop, &runs)
    };
    let word = tabbed("", "ABAB");
    assert_eq!(tabbed("", "ABAB "), word);
    assert_eq!(tabbed(ITALIC, "ABAB"), word - ROOM_TW);
}

#[test]
fn the_tabs_that_end_a_line_fill_it() {
    // Probe 573, the header of L4-118: the tabs count, unlike the blanks.
    let tab = "<w:r><w:tab/></w:r>";
    for (jc, share) in [(RIGHT, 1), (CENTER, 2)] {
        let stops = r#"<w:tabs><w:tab w:val="left" w:pos="3000"/></w:tabs>"#;
        let word = start("15", jc, &run("", "ABAB"));
        let tabbed = start("15", &format!("{stops}{jc}"), &(run("", "ABAB") + tab));
        // The line is 3000 tw wide instead of the 440 of the word.
        assert_eq!(word - tabbed, (3000 - 440) / share);
        // So does a blank with nothing but the tab before it.
        let runs = run("", "ABAB") + tab + &run("", " ");
        let blank = start("15", &format!("{stops}{jc}"), &runs);
        // An anchored line has no origin bias of 2 tw.
        assert_eq!(word - blank, (3000 + 55 - 440 + share - 1) / share + 2);
    }
}

#[test]
fn a_line_with_a_tab_ends_like_the_others() {
    let line = |jc: &str, rpr: &str, text: &str| {
        let runs = run("", "A") + "<w:r><w:tab/></w:r>" + &run(rpr, text);
        start("15", jc, &runs)
    };
    for (jc, share) in [(RIGHT, 1), (CENTER, 2)] {
        let word = line(jc, "", "ABAB");
        assert_eq!(line(jc, "", "ABAB "), word);
        assert_eq!(line(jc, ITALIC, "ABAB"), word - ROOM_TW / share);
    }
}

/// A word ending in the number of the page, the field of the footer of
/// L4-076, and what follows it.
fn numbered(rpr: &str, rest: &str) -> String {
    let field = |inner: &str| format!("<w:r>{rpr}{inner}</w:r>");
    [
        run(rpr, "ABAB"),
        field(r#"<w:fldChar w:fldCharType="begin"/>"#),
        field("<w:instrText>PAGE</w:instrText>"),
        field(r#"<w:fldChar w:fldCharType="separate"/>"#),
        run(rpr, "1"),
        field(r#"<w:fldChar w:fldCharType="end"/>"#),
        rest.to_string(),
    ]
    .concat()
}

#[test]
fn one_blank_after_a_field_counts() {
    // Probe 576: 60 tw of 12 pt blank on the right, half of it centred.
    for mode in ["14", "15"] {
        for (jc, share) in [(RIGHT, 1), (CENTER, 2)] {
            let at = |rest: &str| start_in_header(mode, jc, &numbered("", rest));
            let bare = at("");
            let one = at(&run("", " "));
            assert_eq!(bare - one, 55 / share);
            assert_eq!(at(&run("", "   ")), one);
            // Text after the field ends the line as usual.
            let word = at(&run("", "A"));
            assert_eq!(at(&run("", "A ")), word);
        }
    }
}

#[test]
fn a_blank_after_an_italic_field_drops_its_room() {
    let bare = start_in_header("15", RIGHT, &numbered(ITALIC, ""));
    let blank = start_in_header("15", RIGHT, &numbered(ITALIC, &run("", " ")));
    assert_eq!(bare - blank, 55 - ROOM_TW);
}
