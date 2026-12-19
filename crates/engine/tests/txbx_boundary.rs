// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TXBX-BOUNDARY (G3 lotto 33, the WRAP-BOTHSIDES completion): the
//! inter-paragraph boundary INSIDE a textbox reads the body's R-04
//! section 4.1 law - `boundary_advance_tw(prev last, next first,
//! prev rule) + max(after_prev, before_next)` - not the simplified
//! one-probe-single advance of the T22f walk.
//!
//! Black-box evidence (the verbale `TMP\g3\wt-wrap229232\verbale.md`
//! section 4 and the completion diagnosis, no LibreOffice source
//! read): the golden's label-to-text boundary inside the L5-217
//! summary boxes measures 22.5 pt against our 13.45 - the missing
//! term is the resolved `max(after, before)` (the docDefaults
//! `after=160` = 8 pt of that document). The drift is pre-existing
//! in every build; the SQ5 push-below law of the WRAP branch
//! exposes it on the fratelli (the under-consuming flow lands the
//! next box's host paragraph on the wrong page and the boxes
//! overlap).
//!
//! The measured twin on the L5-217 golden (AC5 box, p4): pitch
//! 14.5 pt, boundary 22.5 pt = 14.5 + 8 - the `max(after, before)`
//! term rides the boundary, exactly like the body.
//!
//! RED stage: runtime - the walk's tail advance is the probe's
//! `single_tw` (220 tw here), the boundary reads 220 + 160 = 380.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The probe face at 11 pt: ascent 8.8 pt = 176 tw, descent 2.2 pt =
/// 44 tw, single 11 pt = 220 tw.
const ASCENT_11PT_TW: i32 = 176;
const DESCENT_11PT_TW: i32 = 44;
const SINGLE_11PT_TW: i32 = ASCENT_11PT_TW + DESCENT_11PT_TW;
/// The fixture's declared `v:textbox` top inset (3.6 pt).
const TINS_TW: i32 = 72;
/// The docDefaults `after` of the fixture (the L5-217 twin: 8 pt).
const AFTER_TW: i32 = 160;

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="{after}" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#
        ),
        W = support::W_NS,
        after = AFTER_TW,
    )
}

/// One absolute VML textbox carrying the caller's txbxContent
/// paragraphs (the anchor_txbx fixture shape).
fn pict(content: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:pict>"#,
            r#"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe">"#,
            r#"<v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"#,
            r##"<v:shape id="tbx" type="#_x0000_t202" style="position:absolute;margin-left:0pt;"##,
            r##"margin-top:0pt;width:120pt;height:80pt;z-index:10;"##,
            r##"mso-position-horizontal-relative:text;mso-position-vertical-relative:text" stroked="f">"##,
            r#"<v:textbox inset="7.2pt,3.6pt,7.2pt,3.6pt"><w:txbxContent>"#,
            r#"{content}"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict></w:r>"#
        ),
        content = content,
    )
}

/// One plain paragraph of text at 11 pt.
fn para(text: &str) -> String {
    format!(
        r#"<w:p><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#,
        text = text,
    )
}

/// One paragraph with a direct `w:spacing before`.
fn para_before(text: &str, before: u32) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="{before}" w:after="{after}"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
        ),
        before = before,
        after = AFTER_TW,
        text = text,
    )
}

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

/// The baselines (tw) of the first page's first textbox lines.
fn baselines(composed: &engine::Composed) -> Vec<i32> {
    composed.document.pages[0].textboxes[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn a_the_boundary_carries_max_after_before() {
    // The law: the boundary between two box paragraphs is
    // D(prev) + A(next) + extra + max(after, before) - the R-04
    // 4.1 body law mirrored. Here: 44 + 176 + 0 + 160 = 380 tw.
    let body = format!(
        r#"<w:p>{}</w:p>"#,
        pict(&format!("{}{}", para("ALPHA"), para("BETA")))
    );
    let composed = compose_body("txbx-boundary-law", &body);
    assert_eq!(
        baselines(&composed),
        vec![
            TINS_TW + ASCENT_11PT_TW,
            TINS_TW + ASCENT_11PT_TW + SINGLE_11PT_TW + AFTER_TW
        ],
        "the box boundary carries the resolved max(after, before)"
    );
}

#[test]
fn b_a_direct_before_wins_the_max() {
    // The direct `w:spacing before` of the arriving paragraph wins
    // the max when it exceeds the departing after: 300 > 160.
    let body = format!(
        r#"<w:p>{}</w:p>"#,
        pict(&format!("{}{}", para("ALPHA"), para_before("BETA", 300)))
    );
    let composed = compose_body("txbx-boundary-before", &body);
    assert_eq!(
        baselines(&composed),
        vec![
            TINS_TW + ASCENT_11PT_TW,
            TINS_TW + ASCENT_11PT_TW + SINGLE_11PT_TW + 300
        ],
        "the direct before wins the boundary max"
    );
}

#[test]
fn e_the_first_paragraph_before_seats_the_first_line() {
    // L-TXBX-FIRST-BEFORE (G3, L5-170): the box's first paragraph
    // carries its own `w:spacing before` below the top inset - the
    // first line sits at inset + before + one effective ascent, as
    // the body's first line of a page does. Golden L5-170: the
    // "What is the survey about?" box (before = 79 tw) sits 5.6 pt
    // below our seat; the title box (before = 20 tw) 1.2 pt.
    let body = format!(
        r#"<w:p>{}</w:p>"#,
        pict(&para_before("ALPHA", 300))
    );
    let composed = compose_body("txbx-first-before", &body);
    assert_eq!(
        baselines(&composed),
        vec![TINS_TW + 300 + ASCENT_11PT_TW],
        "the first paragraph's before offsets the first line"
    );
}

#[test]
fn c_the_intra_paragraph_pitch_is_untouched() {
    // The pin: lines of ONE paragraph keep the T22f step law (the
    // hard break opens a fresh line at the intra advance).
    let content = concat!(
        r#"<w:p>"#,
        r#"<w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>AAA</w:t></w:r>"#,
        r#"<w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:br/></w:r>"#,
        r#"<w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>BBB</w:t></w:r>"#,
        r#"</w:p>"#
    );
    let body = format!(r#"<w:p>{}</w:p>"#, pict(content));
    let composed = compose_body("txbx-boundary-intra", &body);
    assert_eq!(
        baselines(&composed),
        vec![
            TINS_TW + ASCENT_11PT_TW,
            TINS_TW + ASCENT_11PT_TW + SINGLE_11PT_TW
        ],
        "the intra-paragraph pitch keeps the single advance"
    );
}

#[test]
fn d_an_empty_paragraph_consumes_its_pilcrow_line() {
    // The body's empty-paragraph law mirrored: an empty box
    // paragraph consumes one pilcrow line (its own metrics) and its
    // boundary - the L5-217 golden's consecutive empty paragraphs
    // (the Welfare gap) each cost pitch + after.
    let body = format!(
        r#"<w:p>{}</w:p>"#,
        pict(&format!("{}{}{}", para("ALPHA"), para(""), para("GAMMA")))
    );
    let composed = compose_body("txbx-boundary-empty", &body);
    // The empty paragraph renders no line of its own: the GAMMA
    // baseline sits two boundaries below ALPHA (the pilcrow of the
    // empty paragraph + its own arrival).
    assert_eq!(
        baselines(&composed),
        vec![
            TINS_TW + ASCENT_11PT_TW,
            TINS_TW + ASCENT_11PT_TW + 2 * (SINGLE_11PT_TW + AFTER_TW)
        ],
        "an empty paragraph consumes a pilcrow line plus its boundary"
    );
}
