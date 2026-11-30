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

//! L1 tests of the n-ary operator's room law (T31g-2, Phase 2): the
//! Tm probe of LibreOffice's own PDF (`nary_tm3.py`, the full nary
//! zone) measures the operator at **17.5 pt** on a 12 pt body (not
//! the 18 of NARY_SCALE 1.5) and the limits attached **ROOM to
//! INK** - the sup's room bottom sits at the operator's ink top,
//! the sub's room top at the operator's ink bottom (our ink-to-ink
//! law put the sub ~5 pt too high) - so the zone's line box is the
//! envelope of the LIMITS' rooms (the operator's ink and the base's
//! room live inside: LibreOffice's nary box barely moves between
//! the empty and the full structure, `naryv-probe.txt`).
//!
//! Fixture arithmetic (the omml probes, 12 pt math, regular `∑`
//! ink y [-768, 2560] em/2048, scripts at 7.2 pt): the operator at
//! 17.5 pt has ink top 21.875 / bottom 6.5625; the sup baseline
//! lands at -21.875 - 1.5574 (its descent room) = -23.4324, the
//! sub baseline at 6.5625 + 6.7219 (its gapped ascent room) =
//! 13.2844; the envelope: the sup room top 30.154 -> the line
//! baseline 1323.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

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

/// The full nary: `∑` with the sub `c` and the sup `a`.
const ZONE_NARY: &str = concat!(
    r#"<m:oMath><m:nary><m:naryPr><m:chr m:val="&#8721;"/></m:naryPr>"#,
    r#"<m:sub><m:r><m:t>c</m:t></m:r></m:sub>"#,
    r#"<m:sup><m:r><m:t>a</m:t></m:r></m:sup>"#,
    r#"<m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
    r#"</m:nary></m:oMath>"#,
);

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The zone of the single line of the single page, and its atoms by
/// text.
fn zone(composed: &engine::Composed) -> &pdf_out::RenderMath {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the math paragraph is one line");
    assert_eq!(page.lines[0].math.len(), 1, "one zone per line");
    &page.lines[0].math[0]
}

/// The operator renders at the measured 17.5 pt (the golden's own
/// Tm, not the 1.5 x 12 scale) with its ink centered on the row's
/// flat-room center (T31q-C part 3): the ink center 0.4375 em x
/// 17.5 = 7.65625 minus the flat center 4.048828125 -> the
/// baseline 3.607421875 BELOW the main.
#[test]
fn the_operator_renders_at_the_measured_size() {
    let dir = TempDir::new("nary-size");
    let composed = compose(&dir, &format!("<w:p>{ZONE_NARY}</w:p>"));
    let math = zone(&composed);
    let op = math
        .atoms
        .iter()
        .find(|atom| atom.text == '\u{2211}')
        .expect("the operator");
    assert_eq!(op.size_pt, 17.5, "the golden's own operator size");
    assert!(
        (op.baseline_pt - 3.607421875).abs() < 1e-9,
        "the operator centers its ink on the flat center: {}",
        op.baseline_pt
    );
}

/// The limits attach ROOM to INK plus the 0.9 pt gap (T31q-C part
/// 3): the sup's room bottom at the operator's ink top less the
/// gap (baseline -20.725), the sub's room top at the ink bottom
/// plus it (baseline 17.4859375) - all from the sunk operator
/// baseline 3.607421875.
#[test]
fn the_limits_attach_room_to_ink() {
    let dir = TempDir::new("nary-attach");
    let composed = compose(&dir, &format!("<w:p>{ZONE_NARY}</w:p>"));
    let math = zone(&composed);
    let sup = math
        .atoms
        .iter()
        .find(|atom| atom.text == 'a')
        .expect("the sup limit");
    let sub = math
        .atoms
        .iter()
        .find(|atom| atom.text == 'c')
        .expect("the sub limit");
    assert!(
        (sup.baseline_pt - (-20.725)).abs() < 1e-9,
        "the sup's room bottom at the operator's ink top less the gap: {}",
        sup.baseline_pt
    );
    assert!(
        (sub.baseline_pt - 17.4859375).abs() < 1e-9,
        "the sub's room top at the operator's ink bottom plus the gap: {}",
        sub.baseline_pt
    );
}

/// The zone's line box is the envelope of the limits' rooms: the
/// sup room top 27.141015625 above the baseline (the sunk sup
/// 20.725 + the fixture's gap-0 ascent room 6.416015625) -> the
/// line baseline 720 + round(542.82) = 1263.
#[test]
fn the_zone_box_is_the_limits_envelope() {
    let dir = TempDir::new("nary-box");
    let composed = compose(&dir, &format!("<w:p>{ZONE_NARY}</w:p>"));
    let baseline = composed.document.pages[0].lines[0].baseline_tw.get();
    assert_eq!(baseline, 1263, "the limits' rooms own the line box");
}
