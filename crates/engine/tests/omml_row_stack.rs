// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or
// modify it under the terms of the GNU Affero General Public
// License, version 3, as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the row stacking law (T31q-C part 2, the sonda
//! `TMP\t31\t31q-c\part2\part2_row_probe2.py`): LibreOffice stacks
//! the rows of `m:m`/`m:eqArr` by FLAT rooms, never by glyph ink -
//!
//! ```text
//! pitch(k -> k+1) = below_rooms_k + gap + above_rooms_{k+1}
//! ```
//!
//! where the above rooms read max(bare ascent at the row's main,
//! the content's flat room above it: the fraction's num room, the
//! script's sup room) and the below rooms max(descent, the den/sub
//! rooms). All four probe variants land within 0.06 pt of the law
//! (v3 fraction-first 22.59, v14 fraction-second 21.18, v15 sub
//! 16.10, v16 sup 14.34).
//!
//! The current placement aligns the cell's INK top to the row
//! slot, so the pitch carries a spurious glyph-dependent term
//! `(slack_k - slack_{k+1})` (slack = flat room - ink): v16
//! measures -3.54 pt (the sup slack 1.65 against the plain slack
//! 5.19) while v3/v14/v15 only look right because their probe
//! glyphs carry near-equal inks. The fixtures here use CONTRASTED
//! inks (`b` at 0.875 em against `c` at 0.4375 em) so the law and
//! the ink reading differ by whole points.
//!
//! The companion anchor law (L-ROWANCHOR): the zone line box of a
//! matrix reads the first row's flat room - the gapped main
//! pavement of T31f does NOT floor it (the measured -0.45 anchor
//! error of the sonda is exactly 11.203 - 10.693). The flat zone
//! keeps the gapped pavement (the T31f law, pinned by
//! `omml_line_gap`); the census found zero `m:m`/`m:eqArr` in the
//! 78-document corpus, so the byte gate is immune by construction.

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

/// Row 1 = a fraction whose num is the TALL `b` (ink 0.875 em),
/// row 2 = the short `c` (ink 0.4375 em): the flat law and the ink
/// reading differ by 5.25 pt.
const ZONE_FRAC_TALL: &str = concat!(
    r#"<m:oMath><m:m>"#,
    r#"<m:mr><m:e><m:f><m:num><m:r><m:t>b</m:t></m:r></m:num>"#,
    r#"<m:den><m:r><m:t>x</m:t></m:r></m:den></m:f></m:e></m:mr>"#,
    r#"<m:mr><m:e><m:r><m:t>c</m:t></m:r></m:e></m:mr>"#,
    r"</m:m></m:oMath>",
);

/// Row 1 = `sSup(x, 2)` (the sup's flat room 12.412, its ink
/// 12.30), row 2 = the short `c`.
const ZONE_SUP_TALL: &str = concat!(
    r#"<m:oMath><m:m>"#,
    r#"<m:mr><m:e><m:sSup><m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
    r#"<m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:e></m:mr>"#,
    r#"<m:mr><m:e><m:r><m:t>c</m:t></m:r></m:e></m:mr>"#,
    r"</m:m></m:oMath>",
);

/// The eqArr shape of the sup fixture.
const ZONE_EQARR_SUP: &str = concat!(
    r#"<m:oMath><m:eqArr>"#,
    r#"<m:e><m:sSup><m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
    r#"<m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:e>"#,
    r#"<m:e><m:r><m:t>c</m:t></m:r></m:e>"#,
    r#"</m:eqArr></m:oMath>"#,
);

/// Two plain `x` rows (the anchor fixture shape of T31e).
const ZONE_M2: &str = concat!(
    r#"<m:oMath><m:m>"#,
    r#"<m:mr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:mr>"#,
    r#"<m:mr><m:e><m:r><m:t>c</m:t></m:r></m:e></m:mr>"#,
    r"</m:m></m:oMath>",
);

fn compose(dir: &TempDir, zone: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&format!("<w:p>{zone}</w:p>"))
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The zone of the single line of the single page.
fn zone(composed: &engine::Composed) -> &pdf_out::RenderMath {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the math paragraph is one line");
    assert_eq!(page.lines[0].math.len(), 1, "one zone per line");
    &page.lines[0].math[0]
}

#[track_caller]
fn atom(math: &pdf_out::RenderMath, text: char) -> &pdf_out::RenderMathAtom {
    math.atoms
        .iter()
        .find(|atom| atom.text == text)
        .unwrap_or_else(|| panic!("the {text} atom"))
}

/// The fraction row's pitch reads the flat rooms: the den room
/// 10.8494625 + the gap 1.05 + the plain row's bare ascent
/// 10.693359375 = 22.592821875. The ink reading gives
/// 28.378125 + 1.05 + 5.25 - 17.335303125 = 17.342821875 (the num
/// `b`'s tall ink pulls row 2 up by the whole slack difference).
#[test]
fn matrix_fraction_row_pitch_reads_flat_rooms() {
    let dir = TempDir::new("row-frac");
    let composed = compose(&dir, ZONE_FRAC_TALL);
    let math = zone(&composed);
    assert!(
        (atom(math, 'c').baseline_pt - 22.592821875).abs() < 1e-9,
        "row 2 stacks at the flat-room pitch: {}",
        atom(math, 'c').baseline_pt
    );
}

/// The script row's pitch reads the flat rooms: the plain descent
/// 2.595703125 + the gap 1.05 + the bare ascent 10.693359375 =
/// 14.3390625 - the sup's flat room stays on row 1's OWN top side.
/// The ink reading gives 15.00771875 + 1.05 + 5.25 - 12.3 =
/// 9.00771875.
#[test]
fn matrix_script_row_pitch_reads_flat_rooms() {
    let dir = TempDir::new("row-sup");
    let composed = compose(&dir, ZONE_SUP_TALL);
    let math = zone(&composed);
    assert!(
        (atom(math, '2').baseline_pt + 6.0).abs() < 1e-9,
        "the sup rides row 1's main baseline: {}",
        atom(math, '2').baseline_pt
    );
    assert!(
        (atom(math, 'c').baseline_pt - 14.3390625).abs() < 1e-9,
        "row 2 stacks at the flat-room pitch: {}",
        atom(math, 'c').baseline_pt
    );
}

/// The eqArr rows stack by the same flat-room law with the eqArr
/// gap 0.6: 2.595703125 + 0.6 + 10.693359375 = 13.8890625.
#[test]
fn eqarr_rows_stack_by_flat_rooms() {
    let dir = TempDir::new("row-eqarr");
    let composed = compose(&dir, ZONE_EQARR_SUP);
    let math = zone(&composed);
    assert!(
        (atom(math, 'c').baseline_pt - 13.8890625).abs() < 1e-9,
        "row 2 stacks at the flat-room pitch: {}",
        atom(math, 'c').baseline_pt
    );
}

/// The zone line box of a matrix reads the FIRST ROW's flat room,
/// not the gapped main pavement: on the real-gap faces (hhea
/// 1825/-443/87) the plain row's bare ascent 10.693359375 puts the
/// line baseline at 720 + 214 = 934 - the gapped pavement reading
/// gives 944 (the measured -0.45 anchor error of the sonda).
#[test]
fn matrix_zone_line_box_reads_the_row_room_not_the_pavement() {
    let dir = TempDir::new("row-anchor");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut italic = FaceSpec::math_italic();
    italic.hhea = (1825, -443, 87);
    dir.write("LiberationSerif-Italic.ttf", &ttf(&italic));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&format!("<w:p>{ZONE_M2}</w:p>"))
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        composed.document.pages[0].lines[0].baseline_tw.get(),
        935,
        "the matrix zone anchors on the row's bare room, not the gapped pavement"
    );
}
