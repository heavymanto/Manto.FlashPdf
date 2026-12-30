// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L1 tests of the header extent floor (G3, law L-HEADER-FLOOR, the
//! `TMP\g3\l4106-bisect\verbale.md` diagnosis): the T20a clamp read
//! only `anchor + A + D + after` and never the FIRST paragraph's
//! leading `before` nor the line-rule auto extra - so a header whose
//! height is all spacing (the L4-106 shape: `titlePg`, `pgMar top
//! 850`, `w:header 0`, one EMPTY header paragraph with `before=709
//! after=170 line=360 auto`) left the body pinned at the bare margin.
//! LibreOffice pushes the body below the header's effective bottom:
//! `w:header + before + line box (single + auto extra) + after` =
//! 0 + 709 + 604 + 170 = 1282 tw > 850, first body baseline 765.04 pt
//! bottom-up (1537 tw from the top) where ours sat at 786.35 pt
//! (1113 tw) - the uniform dy -21.2 pt of the bisect.
//!
//! The law is the mirror of L-FOOTER-AFTER (causa 15, the footer
//! side already ratified): the extent bottom carries the first
//! paragraph's `before` above and the LAST paragraph's auto-line
//! extra below its last line, `trunc((line - 240) / 240 * single)`,
//! exactly where `line_advance_tw` puts that extra. The header text
//! opens below that `before` (L-HEADER-BEFORE, 24 Dec 2026).
//!
//! Fixture arithmetic (probe face at 11 pt: A = 176, D = 44, single
//! = 220; the standard line at 11 pt is 253, L-PARTEXTRA in R-33):
//! extent = 0 + 709 + (176 + 44 + 126) + 170 = 1225 tw; pgMar top 850
//! -> the body top lifts to 1225, first body baseline 1401.
//! Page 1 under `titlePg` with no first header stays at the margin
//! (1026). A short header (extent 453 < 850) never fires the clamp.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (line 240 auto).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// A header part with ONE paragraph carrying the given spacing; an
/// empty `text` writes the L4-106 shape (no run at all, the
/// paragraph's whole height is spacing).
fn header(before: i32, after: i32, line: i32, text: &str) -> String {
    let run = if text.is_empty() {
        String::new()
    } else {
        format!(r#"<w:r>{RPR}<w:t xml:space="preserve">{text}</w:t></w:r>"#)
    };
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:hdr xmlns:w="{}">"#,
            r#"<w:p><w:pPr><w:spacing w:before="{}" w:after="{}""#,
            r#" w:line="{}" w:lineRule="auto"/></w:pPr>{}</w:p></w:hdr>"#,
        ),
        support::W_NS,
        before,
        after,
        line,
        run
    )
}

/// The L4-106 section shape: `titlePg`, a default header reference,
/// `pgMar top 850` and `w:header 0` (the header anchor at the page
/// top).
fn spec(header_xml: &str) -> DocxSpec {
    DocxSpec::a4(&[])
        .with_styles(&styles())
        .with_header(header_xml)
        .with_sectpr(concat!(
            r#"<w:sectPr><w:headerReference w:type="default" r:id="rIdH1"/>"#,
            r#"<w:titlePg/>"#,
            r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="850" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="0" w:footer="720" w:gutter="0"/></w:sectPr>"#,
        ))
}

/// Two body pages, one paragraph each, split by a hard page break
/// (the probe run at 11 pt, A = 176).
fn paged_body(pages: &[&str]) -> String {
    let mut body = String::new();
    for (index, text) in pages.iter().enumerate() {
        let br = if index + 1 == pages.len() {
            ""
        } else {
            r#"<w:r><w:br w:type="page"/></w:r>"#
        };
        body.push_str(&format!(
            concat!(r#"<w:p><w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>{}</w:p>"#,),
            RPR, text, br
        ));
    }
    body
}

/// The per-page line baselines of the composed fixture.
fn page_baselines(dir: &TempDir, header_xml: &str) -> Vec<Vec<i32>> {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&spec(header_xml).with_extra_body(&paged_body(&["prima", "seconda"]))),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed
        .document
        .pages
        .iter()
        .map(|page| {
            page.lines
                .iter()
                .map(|line| line.baseline_tw.get())
                .collect()
        })
        .collect()
}

#[test]
fn spacing_only_header_pushes_the_body_below_the_floor() {
    // The L4-106 shape (law L-HEADER-FLOOR): the extent bottom is
    // `anchor(0) + before(709) + line box(176 + 44 + 126, half a
    // standard line for `line=360`) + after(170)` = 1225 tw > pgMar 850
    // - the body top lifts to 1225 and page 2's first body baseline
    // sits at 1401 (before the law the clamp read 390 and the body stayed at
    // 1026: the uniform -21.2 pt of the golden). Page 1 under
    // `titlePg` carries no header (the blank first slot stays lifted)
    // and keeps the body at the margin, 1026.
    let dir = TempDir::new("hdr-floor");
    let pages = page_baselines(&dir, &header(709, 170, 360, ""));
    assert_eq!(pages.len(), 2, "the fixture paginates into two pages");
    assert!(
        pages[0].contains(&1026),
        "page 1 (titlePg, no first header) keeps the body at the margin: {:?}",
        pages[0]
    );
    assert!(
        pages[1].contains(&1401),
        "the spacing-only header floor must push page 2's body to 1401: {:?}",
        pages[1]
    );
    assert!(
        !pages[1].contains(&1026),
        "page 2's body must not sit at the bare margin: {:?}",
        pages[1]
    );
}

#[test]
fn short_header_keeps_the_body_at_the_margin() {
    // The pin: a header whose extent fits the margin never fires the
    // clamp - extent = 100 + 176 + 44 + 100 + 33 (the `line=276`
    // extra) = 453 < 850, so page 2's body stays at the margin
    // (1026). The header text opens below its own `before` (0 + 100
    // + 176 = 276): the pin read 176 until probe J15-100-100-276
    // measured this very case on LO 26.2.6.3 (L-HEADER-BEFORE).
    let dir = TempDir::new("hdr-pin");
    let pages = page_baselines(&dir, &header(100, 100, 276, "hdr"));
    assert_eq!(pages.len(), 2, "the fixture paginates into two pages");
    assert!(
        pages[1].contains(&276),
        "the header text opens below its before (0 + 100 + 176): {:?}",
        pages[1]
    );
    assert!(
        pages[1].contains(&1026),
        "a header that fits the margin leaves the body at the margin: {:?}",
        pages[1]
    );
}

#[test]
fn the_leading_before_moves_the_header_text() {
    // Law L-HEADER-BEFORE (probes I15-prima/due/tre, LO 26.2.6.3):
    // the first header line sits below its paragraph's `before` -
    // 0 + 300 + 176 = 476, not 176. The extent does not change.
    let dir = TempDir::new("hdr-before");
    let spaced = page_baselines(&dir, &header(300, 0, 240, "testa"));
    assert_eq!(spaced[1], vec![476, 1026]);
    let dir = TempDir::new("hdr-before-tall");
    let tall = page_baselines(&dir, &header(1000, 0, 240, "testa"));
    assert_eq!(tall[1], vec![1176, 1396]);
}

/// The body baseline of page 2 under a header paragraph of double line
/// spacing, 100 tw before and 900 after, whose mark and text have the
/// given half points.
fn body_under(mark: i32, text: Option<i32>) -> i32 {
    let rpr = |size: i32| format!(r#"<w:rPr><w:sz w:val="{size}"/></w:rPr>"#);
    let run = text.map_or(String::new(), |size| {
        format!("<w:r>{}<w:t>testa</w:t></w:r>", rpr(size))
    });
    let part = format!(
        concat!(
            r#"<?xml version="1.0"?><w:hdr xmlns:w="{}"><w:p><w:pPr>"#,
            r#"<w:spacing w:before="100" w:after="900" w:line="480" w:lineRule="auto"/>"#,
            r#"{}</w:pPr>{}</w:p></w:hdr>"#
        ),
        support::W_NS,
        rpr(mark),
        run
    );
    let dir = TempDir::new("hdr-extra");
    *page_baselines(&dir, &part)[1].last().expect("a body line")
}

#[test]
fn the_extra_of_the_last_line_reads_the_style_not_the_text() {
    // L-PARTEXTRA (probes 568, 569): the text is 22 pt tall (440 tw) and
    // the style 11 pt: the double spacing adds a standard line of 253.
    let body = 100 + 440 + 253 + 900 + 176;
    assert_eq!(body_under(44, Some(44)), body);
    assert_eq!(body_under(22, Some(44)), body);
}

#[test]
fn the_extra_of_an_empty_last_line_reads_the_mark() {
    // L-PARTEXTRA (probe 572): 2355/2048 of 22 pt are 506 tw.
    assert_eq!(body_under(44, None), 100 + 440 + 506 + 900 + 176);
}
