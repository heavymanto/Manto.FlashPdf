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

//! L-HYPHENATE (R-47, `sonda380.py`, `sonda381.py`): with
//! `w:autoHyphenation` an English word that does not fit is divided where
//! its patterns allow, two letters before and three behind at least.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The lines of `body` on a column of `width` letters (110 tw each).
fn lines(settings: &str, width: i32, body: &str) -> Vec<String> {
    let dir = TempDir::new("auto-hyphen");
    let face = FaceSpec::probe().with_glyph('-', 500);
    dir.write("Probe.ttf", &ttf(&face));
    let ns = support::W_NS;
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"<w:lang w:val="en-GB"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        ns
    );
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles)
        .with_settings(&format!(
            r#"<w:settings xmlns:w="{ns}">{settings}</w:settings>"#
        ));
    spec.page = (1440 + width * 110 + 10, 16838);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let fonts = &composed.document.fonts;
    let pages = composed.document.pages.iter();
    pages
        .flat_map(|page| &page.lines)
        .map(|line| {
            let mut text = String::new();
            for run in &line.runs {
                for (index, glyph) in run.glyphs.iter().enumerate() {
                    let span = run.spans.iter().find(|span| span.start == index);
                    let known = fonts[run.font].to_unicode.get(&glyph.id);
                    text += span
                        .map(|span| &span.text)
                        .or(known)
                        .map_or("?", String::as_str);
                }
            }
            text.trim_end().to_string()
        })
        .collect()
}

fn para(ppr: &str, rpr: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr><w:r><w:rPr>{}</w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#
        ),
        ppr, rpr, text
    )
}

const ON: &str = "<w:autoHyphenation/>";
const TEXT: &str = "the recommendations";

#[test]
fn a_word_that_does_not_fit_is_divided() {
    // Three letters and a space of half a letter leave room for nine
    // letters and the hyphen; the next cut needs one more.
    let divided = lines(ON, 14, &para("", "", TEXT));
    assert_eq!(divided, ["the recommend-", "ations"]);
}

#[test]
fn only_where_the_document_asks_for_it() {
    let whole = ["the", "recommendations"];
    assert_eq!(lines("", 15, &para("", "", TEXT)), whole);
    let off = r#"<w:autoHyphenation w:val="0"/>"#;
    assert_eq!(lines(off, 15, &para("", "", TEXT)), whole);
    let kept = para("<w:suppressAutoHyphens/>", "", TEXT);
    assert_eq!(lines(ON, 15, &kept), whole);
    let italian = para("", r#"<w:lang w:val="it-IT"/>"#, TEXT);
    assert_eq!(lines(ON, 15, &italian), whole);
    let caps = para("", "<w:caps/>", TEXT);
    assert_eq!(lines(ON, 15, &caps), ["THE", "RECOMMENDATIONS"]);
}

#[test]
fn american_patterns_differ() {
    let american = para("", r#"<w:lang w:val="en-US"/>"#, "the photography");
    assert_eq!(
        lines(ON, 12, &american),
        ["the photog-", "raphy"],
        "pho-tog-ra-phy"
    );
}

#[test]
fn the_zone_keeps_a_word_whole() {
    // Ten letters and a half of 110 tw stay free behind the space.
    let zone = |tw: i32| format!(r#"{ON}<w:hyphenationZone w:val="{tw}"/>"#);
    let body = para("", "", TEXT);
    assert_eq!(lines(&zone(1150), 14, &body).len(), 2);
    assert_eq!(lines(&zone(1150), 14, &body)[0], "the recommend-");
    assert_eq!(lines(&zone(1180), 14, &body)[0], "the");
}

#[test]
fn the_limit_counts_the_lines_in_a_row() {
    let limit = format!(r#"{ON}<w:consecutiveHyphenLimit w:val="1"/>"#);
    let body = para(
        "",
        "",
        "the recommendations recommendations of recommendations",
    );
    let ends = |settings: &str| {
        let found = lines(settings, 14, &body);
        found
            .windows(2)
            .filter(|pair| pair.iter().all(|line| line.ends_with('-')))
            .count()
    };
    assert!(ends(ON) > 0);
    assert_eq!(ends(&limit), 0);
}

#[test]
fn capital_words_divide_unless_the_document_refuses() {
    let body = para("", "", "THE RECOMMENDATIONS");
    assert_eq!(lines(ON, 14, &body)[0], "THE RECOMMEND-");
    let refused = format!("{ON}<w:doNotHyphenateCaps/>");
    assert_eq!(lines(&refused, 14, &body)[0], "THE");
}

#[test]
fn an_address_stays_whole() {
    let address = "the www.recommendations.org";
    assert_eq!(lines(ON, 24, &para("", "", address))[0], "the");
    let mail = "the recommendations@example.org";
    assert_eq!(lines(ON, 24, &para("", "", mail))[0], "the");
}

#[test]
fn a_paragraph_that_asks_for_it_knows_no_zone_and_no_limit() {
    let settings = concat!(
        r#"<w:autoHyphenation/><w:hyphenationZone w:val="2000"/>"#,
        r#"<w:consecutiveHyphenLimit w:val="1"/>"#
    );
    let asked = para(r#"<w:suppressAutoHyphens w:val="0"/>"#, "", TEXT);
    assert_eq!(lines(settings, 14, &asked)[0], "the recommend-");
    assert_eq!(lines(settings, 14, &para("", "", TEXT))[0], "the");
}

#[test]
fn a_paragraph_that_asks_for_it_needs_no_word_of_the_document() {
    // `sonda461.py`; carrier L4-156.
    let asks = r#"<w:suppressAutoHyphens w:val="0"/>"#;
    let divided = ["the recommend-", "ations"];
    let off = r#"<w:autoHyphenation w:val="0"/>"#;
    let zone = r#"<w:hyphenationZone w:val="1500"/>"#;
    for settings in ["", off, zone] {
        assert_eq!(lines(settings, 14, &para(asks, "", TEXT)), divided);
    }
    // Nor does the refusal of the capitals count.
    let refuses = "<w:doNotHyphenateCaps/>";
    let capitals = para(asks, "", "the RECOMMENDATIONS");
    assert_eq!(lines(refuses, 14, &capitals), ["the RECOMMEND-", "ATIONS"]);
}

#[test]
fn only_the_word_that_overflows_is_divided() {
    // The first word fits: nothing of the second one does.
    let body = para("", "", "the recommendations:communications");
    assert_eq!(
        lines(ON, 21, &body),
        ["the", "recommendations:commu-", "nications"]
    );
}

#[test]
fn points_digits_and_underscores_stay_in_the_word() {
    let body = para("", "", "the recommendations_communications");
    assert_eq!(lines(ON, 22, &body)[0], "the recommendations_-");
    let accent = para("", "", "the recommendations\u{e9}");
    assert_eq!(lines(ON, 14, &accent)[0], "the recommend-");
}

#[test]
fn a_slash_ends_the_line_where_words_are_divided() {
    let body = para("", "", "the either/orrrrrrrr");
    assert_eq!(lines(ON, 15, &body), ["the either/", "orrrrrrrr"]);
    assert_eq!(lines("", 15, &body)[0], "the");
}

#[test]
fn a_cut_between_two_formats_keeps_the_zone_free() {
    let run = |rpr: &str, text: &str| {
        format!(r#"<w:r><w:rPr>{rpr}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
    };
    let red = r#"<w:color w:val="FF0000"/>"#;
    let two = |rpr: &str| {
        let runs = run("", "the recommend") + &run(rpr, "ations");
        lines(ON, 14, &format!("<w:p>{runs}</w:p>"))
    };
    assert_eq!(two("")[0], "the recommend-");
    assert_eq!(two(red)[0], "the recom-");
}
