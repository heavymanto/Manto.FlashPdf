// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-VLINE-WRAP, lotto 22, verbale
//! `TMP\g3\wt-vline-anchor\verbale.md`): the `v:line` half of the
//! topAndBottom barrier - the coda the L-TXBX-FOOTPRINT delivery
//! (lotto 18) declared as its measured lacuna 1. The law (the
//! wt-txbxfp L1 probe, re-measured on the L5-200 carrier at passo 0
//! of this lotto): a `v:line` with `w10:wrap type="topAndBottom"`
//! and `mso-position-vertical-relative:paragraph` is a barrier
//! whose region is the STROKE BOX `[host_top + y - w/2,
//! host_top + y + w/2]` (the from-y in pt, the strokeweight in pt,
//! the wrap distances 0 on every censused instance) - the same
//! N2-1 machine the textbox joined, one `Barrier` entry with
//! `offset = y - w/2` and `height = w`. On the carrier the blue
//! line (y 14.67 pt, weight 1 pt) pushes everything below it by
//! exactly 3.05 pt in LibreOffice (the mutation decomposition:
//! yellow 0 - its region falls in a flow gap - blue 3.05 uniform,
//! textbox 57.9 on the OFFICE table only).
//!
//! RED stage: runtime - `v:line` is not parsed at all (the pict
//! emits the honest `w:pict` reason, nothing the vocabulary models)
//! so no barrier ever arms and the following paragraph places at
//! its natural baseline: the pushed assertion fails for the
//! intended reason.
//!
//! DELIVERY NOTE (lotto 22): this RED is committed WITHOUT its
//! GREEN by design. The measured companion (the "+4.8 pt anchor
//! overshoot" of the brief) is NOT an anchor-form defect: the
//! anchor form (the host paragraph's line-box top, L-ANCH-V) is
//! exact - the overshoot is accumulated flow drift, dominated by
//! the L-ENTRY-BT defect measured at passo 0 (the table's top
//! border displaces our row-0 content anchor by `sz/8` pt while
//! LibreOffice's row never moves, a linear nil..32 sweep). The
//! GREEN needs the compose collection site (VMERGE-CLOSE in
//! flight) and the entry law its own lotto: both o none (the
//! brief's rule) - implementing the push alone moves the carrier's
//! Ask residual from +1.7 to +4.8.

mod support;

use engine::{Composed, Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The fixture styles: the probe face at 11 pt, zero spacing (the
/// vml_txbx_barrier.rs twin this suite mirrors).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    )
}

/// `n` six-letter words separated by single spaces.
fn words(n: usize) -> String {
    vec!["aaaaaa"; n].join(" ")
}

/// A plain text paragraph.
fn text_paragraph(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        text = text,
    )
}

/// The anchor paragraph carrying a `v:line` (the wt-txbxfp L1
/// fixture shape, verbatim): the style is paragraph-relative, the
/// `from`/`to` pair carries the y in pt, the strokeweight the
/// stroke box half-height, and the `w10:wrap` element the
/// topAndBottom wrap.
fn vline_paragraph(y_pt: i32, weight_pt: i32, wrap: bool) -> String {
    let w = if wrap {
        r#"<w10:wrap type="topAndBottom"/>"#
    } else {
        ""
    };
    format!(
        concat!(
            r##"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"##,
            r##"<w:r><w:pict><v:line style="position:absolute;"##,
            r##"mso-position-horizontal-relative:text;mso-position-vertical-relative:paragraph;"##,
            r##"z-index:0;mso-wrap-distance-left:0;mso-wrap-distance-right:0" "##,
            r##"from="72pt,{y}pt" to="400pt,{y}pt" stroked="true" strokeweight="{weight}pt" "##,
            r##"strokecolor="#0072bc"><v:stroke dashstyle="solid"/>{wrap}</v:line>"##,
            r##"</w:pict></w:r></w:p>"##,
        ),
        y = y_pt,
        weight = weight_pt,
        wrap = w,
    )
}

fn compose(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The baselines of every body line of page 0, in placement order.
fn baselines(composed: &Composed) -> Vec<i32> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn a_vline_wrap_pushes_the_following_lines_below_the_stroke_box() {
    // The stroke-box law (wt-txbxfp probe L1): y 20 pt, weight
    // 4 pt -> the region [720 + 400 - 40, 720 + 400 + 40] =
    // [1080, 1160] from the host paragraph's line-box top 720.
    // The host pilcrow [720, 940] ends ABOVE the region top (not
    // pushed - the P1 precision); the following paragraph's first
    // line box [973, 1193] crosses the region -> it lands one
    // ascent below the region bottom at 1160 + 176 + 33 = 1369
    // (the 276 leading, L-BESIDEBEFORE, `sonda206.py`), the
    // following lines keep the rhythm.
    let dir = TempDir::new("vml-line-topbot");
    let dir_twin = TempDir::new("vml-line-topbot-twin");
    let pushed = compose(
        &dir,
        &(vline_paragraph(20, 4, true) + &text_paragraph(&words(60))),
    );
    let natural = compose(
        &dir_twin,
        &(vline_paragraph(20, 4, false) + &text_paragraph(&words(60))),
    );

    let b_pushed = baselines(&pushed);
    let b_natural = baselines(&natural);
    assert_eq!(b_pushed.len(), b_natural.len(), "same line count");

    // The host pilcrow stays at the natural baseline (its box ends
    // above the region top).
    assert_eq!(b_pushed[0], b_natural[0]);
    assert_eq!(b_natural[0], 896);

    // Fixture validity: the natural first line of the following
    // paragraph crosses the region (its box [973, 1193]).
    assert!(
        b_natural[1] - 176 < 1160 && b_natural[1] + 44 > 1080,
        "the natural first line crosses the stroke-box region: {}",
        b_natural[1]
    );

    // The push: one ascent below the region bottom.
    assert_eq!(
        b_pushed[1],
        1160 + 176 + 33,
        "the following paragraph's first line is pushed below the stroke-box bottom"
    );
    let shift = b_pushed[1] - b_natural[1];
    assert!(shift > 0, "the line moved below the region");
    assert_eq!(
        b_pushed[2] - b_natural[2],
        shift,
        "the following lines keep the natural rhythm"
    );
}

#[test]
fn a_vline_without_wrap_never_arms_a_barrier() {
    // The control twin of the IMGWRAP boundary: without the
    // `w10:wrap` element the line is no barrier - the host behaves
    // exactly like a pilcrow-only paragraph and the flow stays
    // natural (this passes before AND after the law, the gate
    // against a blanket push).
    let dir = TempDir::new("vml-line-nowrap");
    let dir_ref = TempDir::new("vml-line-nowrap-ref");
    let bare = compose(
        &dir,
        &(vline_paragraph(20, 4, false) + &text_paragraph(&words(60))),
    );
    let reference = compose(
        &dir_ref,
        &(r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr></w:p>"#
            .to_string()
            + &text_paragraph(&words(60))),
    );

    assert_eq!(
        baselines(&bare),
        baselines(&reference),
        "the unwrapped line leaves the flow identical to a pilcrow-only host"
    );
}
