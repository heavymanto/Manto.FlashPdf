// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-ANCHOR-TXBX (G3, lotto 16, `TMP\g3\wt-anchortxbx\verbale-passo0.md`):
//! the placement law of a textbox anchored in a BODY paragraph.
//!
//! The measured law (double-checked on the L5-186 wps anchors and the
//! mkt-10 VML carrier, both against the golden master):
//!
//! 1. PAGE: the box renders on the page of the host paragraph's FIRST
//!    line - the anchor run rides the paragraph's first portion (the
//!    L5-186 cover anchors sit BEFORE a mid-paragraph page break and
//!    stay on page 1). The paragraph->page map must not read table
//!    CELL lines: `PageCellLine.paragraph` is a PER-CELL index (the
//!    cell walk's own counter), a different space from the body walk
//!    indices every collected anchor carries - the last table on a
//!    later page overwrote `para_to_page[0]` and threw the whole
//!    family's boxes to the end of the flow.
//! 2. V ORIGIN: the box top is the host paragraph's first line BOX TOP
//!    plus the posV offset - the L-ANCH-V law of the anchored images,
//!    not the first line's baseline (L5-186: the host's first line is
//!    the cover image, 63.75 pt tall; the golden rect sits at
//!    text_top + posV, not image_baseline + posV).
//! 3. FIRST BASELINE INSIDE: one effective ascent of the box's own
//!    first line below the top inset - a normal first line. The old
//!    "baseline at the inset" reading (T22f) measured a carrier whose
//!    host-pilcrow ascent equaled the box's first-line ascent: the
//!    two errors cancelled on the text (mkt-10 is byte-exact) while
//!    the box RECT sat one pilcrow ascent below the golden.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The probe face's effective ascent at 11 pt: hhea 800/1000 with no
/// line gap -> 0.8 x 11 pt = 8.8 pt = 176 tw.
const ASCENT_11PT_TW: i32 = 176;
/// The same at 22 pt (sz 44): 0.8 x 22 pt = 352 tw.
const ASCENT_22PT_TW: i32 = 352;
/// The fixture's top text position: `DocxSpec::a4` margins are 720 tw.
const TEXT_TOP_TW: i32 = 720;
/// The top inset of the declared `v:textbox` (7.2/3.6 pt insets).
const TINS_TW: i32 = 72;

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#
        ),
        W = support::W_NS
    )
}

/// One absolute VML textbox anchored to its host paragraph: the
/// `mso-position-vertical-relative:text` vertical axis (the L5-186
/// fallback shape), `margin-top` in points, real Word insets.
fn pict(top_pt: i32, text: &str, sz_half: u32) -> String {
    format!(
        concat!(
            r#"<w:r><w:pict>"#,
            r#"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe">"#,
            r#"<v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"#,
            r##"<v:shape id="tbx" type="#_x0000_t202" style="position:absolute;margin-left:0pt;"##,
            r##"margin-top:{top}pt;width:120pt;height:40pt;z-index:10;"##,
            r##"mso-position-horizontal-relative:text;mso-position-vertical-relative:text" stroked="f">"##,
            r#"<v:textbox inset="7.2pt,3.6pt,7.2pt,3.6pt"><w:txbxContent>"#,
            r#"<w:p><w:pPr><w:rPr><w:sz w:val="{sz}"/></w:rPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:sz w:val="{sz}"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict></w:r>"#
        ),
        top = top_pt,
        sz = sz_half,
        text = text,
    )
}

/// A run of text at the given half-point size.
fn run(text: &str, sz_half: u32) -> String {
    format!(
        r#"<w:r><w:rPr><w:sz w:val="{sz}"/></w:rPr><w:t>{text}</w:t></w:r>"#,
        sz = sz_half,
        text = text,
    )
}

const PAGE_BREAK_RUN: &str = r#"<w:r><w:br w:type="page"/></w:r>"#;

/// The minimal one-cell table (T17a vocabulary): its CELL paragraph
/// index is per-cell - the pollution source.
const ONE_CELL_TABLE: &str = concat!(
    r#"<w:tbl><w:tblPr/>"#,
    r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
    r#"<w:tr><w:tc><w:tcPr/>"#,
    r#"<w:p><w:r><w:t>CELL</w:t></w:r></w:p>"#,
    r#"</w:tc></w:tr></w:tbl>"#,
);

fn compose_body(tag: &str, body: &str) -> engine::Composed {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("fixture.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The text of one rendered textbox, through the merged font's
/// ToUnicode map (the text channel).
fn textbox_text(composed: &engine::Composed, page: usize, textbox: usize) -> String {
    let tb = &composed.document.pages[page].textboxes[textbox];
    let fonts = &composed.document.fonts;
    let mut out = String::new();
    for line in &tb.lines {
        for run in &line.runs {
            for glyph in &run.glyphs {
                out.push_str(
                    &fonts[run.font]
                        .to_unicode
                        .get(&glyph.id)
                        .cloned()
                        .unwrap_or_default(),
                );
            }
        }
    }
    out
}

#[test]
fn anchored_textbox_stays_on_the_host_page_despite_later_table_cells() {
    // The L5-186 family core: the host paragraph lives on page 1, a
    // table on page 2 carries a CELL paragraph whose per-cell index
    // collides with the host's body index - the box must stay on
    // page 1 (the pollution threw it to the table's page).
    let body = format!(
        concat!(
            r#"<w:p>{}{}</w:p>"#,
            r#"<w:p>{}</w:p>"#,
            r#"{}"#,
        ),
        pict(0, "BOX", 22),
        run("HEAD", 22),
        PAGE_BREAK_RUN,
        ONE_CELL_TABLE,
    );
    let composed = compose_body("anchortxbx-pollution", &body);
    let pages = &composed.document.pages;
    assert!(pages.len() >= 2, "the fixture paginates");
    assert_eq!(
        pages[0].textboxes.len(),
        1,
        "the box renders on the host paragraph's page (page 1)"
    );
    assert!(
        pages[1].textboxes.is_empty(),
        "the later table's cell lines never capture the box"
    );
    assert!(
        textbox_text(&composed, 0, 0).contains("BOX"),
        "the page-1 box carries its own text"
    );
}

#[test]
fn anchored_textbox_rides_the_host_paragraph_first_portion() {
    // The anchor run sits BEFORE a mid-paragraph page break (the
    // L5-186 cover shape): the paragraph's lines span pages 1 and 2,
    // the box belongs to the FIRST portion.
    let body = format!(
        concat!(
            r#"<w:p>{}{}{}{}</w:p>"#,
            r#"<w:p>{}</w:p>"#,
        ),
        pict(0, "BOX", 22),
        run("HEAD", 22),
        PAGE_BREAK_RUN,
        run("TAIL", 22),
        run("AFTER", 22),
    );
    let composed = compose_body("anchortxbx-firstwins", &body);
    let pages = &composed.document.pages;
    assert!(pages.len() >= 2, "the page break splits the paragraph");
    assert_eq!(
        pages[0].textboxes.len(),
        1,
        "the box rides the paragraph's first portion (before the break)"
    );
    assert!(pages[1].textboxes.is_empty());
}

#[test]
fn anchored_textbox_origin_is_the_host_first_line_box_top() {
    // The host's first line is TALL (22 pt text): the box top reads
    // the line's BOX TOP (the text top) plus posV, not the line's
    // baseline (L-ANCH-V, the anchored-image law). posV = 100 pt =
    // 2000 tw: expected 720 + 2000.
    let body = format!(
        r#"<w:p>{}{}</w:p>"#,
        run("BBBBBBB", 44),
        pict(100, "BOX", 22),
    );
    let composed = compose_body("anchortxbx-origin", &body);
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].textboxes.len(), 1);
    let tb = &pages[0].textboxes[0];
    assert_eq!(
        tb.y_tw.get(),
        TEXT_TOP_TW + 2000,
        "the box top is the first line's box top (720) plus posV (2000), not the baseline"
    );
}

#[test]
fn textbox_first_line_sits_one_ascent_below_the_top_inset() {
    // The box's own first line (22 pt) sits one effective ascent
    // below the top inset - a normal first line, not a baseline
    // glued to the inset. inset top = 3.6 pt = 72 tw, ascent at
    // 22 pt = 352 tw.
    let body = format!(r#"<w:p>{}</w:p>"#, pict(0, "BOX", 44));
    let composed = compose_body("anchortxbx-firstbaseline", &body);
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].textboxes.len(), 1);
    let tb = &pages[0].textboxes[0];
    assert_eq!(tb.lines.len(), 1, "one line at the 120 pt box");
    assert_eq!(
        tb.lines[0].baseline_tw.get(),
        TINS_TW + ASCENT_22PT_TW,
        "the first baseline is one 22 pt ascent below the top inset: {}",
        tb.lines[0].baseline_tw.get()
    );
}

#[test]
fn same_metrics_textbox_keeps_the_text_and_lifts_the_box_to_the_top() {
    // The mkt-10 cancellation pin: host pilcrow and box first line
    // share the metrics (11 pt). The TEXT keeps its absolute
    // baseline (the two law changes cancel) while the box RECT lifts
    // to the line box top - the golden's rect, one pilcrow ascent
    // above the old one.
    let body = format!(r#"<w:p>{}</w:p>"#, pict(0, "BOX", 22));
    let composed = compose_body("anchortxbx-cancellation", &body);
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].textboxes.len(), 1);
    let tb = &pages[0].textboxes[0];
    assert_eq!(
        tb.y_tw.get(),
        TEXT_TOP_TW,
        "the box top is the pilcrow line's box top (the text top)"
    );
    assert_eq!(
        tb.lines[0].baseline_tw.get(),
        TINS_TW + ASCENT_11PT_TW,
        "the first baseline keeps the absolute seat: {} + {} tw",
        TINS_TW,
        ASCENT_11PT_TW
    );
    // The absolute text baseline is invariant: 720 + 72 + 176 = 968
    // tw, exactly the old (pilcrow baseline + inset) seat.
    assert_eq!(
        tb.y_tw.get() + tb.lines[0].baseline_tw.get(),
        TEXT_TOP_TW + ASCENT_11PT_TW + TINS_TW,
        "the mkt-10 cancellation: the text never moves"
    );
}
