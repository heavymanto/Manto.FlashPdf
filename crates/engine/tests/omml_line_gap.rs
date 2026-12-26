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

//! L1 tests of the line gap in the math zone's line rooms (T31f,
//! Phase 2): the main-baseline pavement of a math zone reads the
//! hhea ascent WITH the line gap, the same R-02 convention the
//! text lines use (the plain 11 pt lines sit at 12.65 = (1825+443+
//! 87)/2048 x 11 in BOTH engines; the parametric probe
//! `pad-probe.txt` measures LibreOffice's flat zone line box at
//! 13.82 = 2355/2048 x 12, gap included, where the bare-hhea
//! reading gives 13.29 - the missing 0.53 pt per room is part of
//! the paper flow drift).
//!
//! ERRATA (T31r, the sci-10 clips): the per-row flat rooms of the
//! T27c errata read the BARE hhea ascent whenever the row sits OFF
//! the main baseline (a fraction's num, a script's sup) - the line
//! gap belongs to the zone line ONCE, through the main-baseline
//! pavement. The golden master's own Formula clips measure the
//! rooms: the sci-10 fraction box tops out at 6.839 + 10.693 =
//! 17.53 pt above the line baseline (the gapped reading gives
//! 18.04) and the E=mc2 sSup at 6.0 + 6.416 = 12.42 (gapped
//! 12.72) - the two line-advance excesses (9.2 and 4.8 tw) that
//! dragged sci-10 page 5 down by a constant 0.7 pt.
//!
//! Fixture: the math faces carry hhea (1825, -443, 87) - the real
//! Liberation Serif gap. The flat zone's line baseline lands at
//! 720 + round(1912/2048 x 12 x 20) = 944 (934 with the gap
//! ignored); the two-row matrix's row room grows to 13.798828125
//! (row pitch 14.848828125).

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

/// The math italic face with the REAL Liberation Serif line gap
/// (1825, -443, 87) - the omml probes' face carries gap 0.
fn math_italic_with_gap() -> FaceSpec {
    let mut spec = FaceSpec::math_italic();
    spec.hhea = (1825, -443, 87);
    spec
}

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&math_italic_with_gap()));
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

/// The zone of the single line of the single page.
fn zone(composed: &engine::Composed) -> &pdf_out::RenderMath {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the math paragraph is one line");
    assert_eq!(page.lines[0].math.len(), 1, "one zone per line");
    &page.lines[0].math[0]
}

/// L-MATHSEAT corrects the L8 pavement: a formula object has no line gap,
/// only a twentieth of a point of room: 720 + round((1825/2048 x 12 + 0.05)
/// x 20) = 935 (`sonda241.py`: the line is 13.40 pt tall, not 13.82).
#[test]
fn the_zone_pavement_has_no_line_gap() {
    let dir = TempDir::new("gap-pavement");
    let composed = compose(
        &dir,
        "<w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p>",
    );
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let baseline = composed.document.pages[0].lines[0].baseline_tw.get();
    assert_eq!(baseline, 935, "the pavement reads the bare ascent");
}

/// The fraction's den attaches at the BARE ascent (T31g-4): the
/// line gap is not part of the fraction's internal geometry (the
/// gap-once law of T31g-1) - the golden's measured num-den gap is
/// 15.10 pt (num 3.20 above the bar top, the den 11.29 = bare
/// ascent + 0.05 em below the bar bottom) where the gapped reading
/// gives 15.60.
#[test]
fn the_fraction_den_attaches_at_the_bare_ascent() {
    let dir = TempDir::new("gap-frac");
    let composed = compose(
        &dir,
        concat!(
            "<w:p><m:oMath><m:f>",
            "<m:num><m:r><m:t>b</m:t></m:r></m:num>",
            "<m:den><m:r><m:t>b</m:t></m:r></m:den>",
            "</m:f></m:oMath></w:p>",
        ),
    );
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "num and den");
    let num = math
        .atoms
        .iter()
        .find(|a| a.baseline_pt < 0.0)
        .expect("the num above");
    let den = math
        .atoms
        .iter()
        .find(|a| a.baseline_pt > 0.0)
        .expect("the den below");
    // The num: the bar top 3.6396 up, its baseline a further
    // (descent 2.595703125 + 0.6) above -> 6.835303125 up (the
    // golden's measured num sits 6.84 above the line baseline -
    // already matching).
    assert!(
        (num.baseline_pt - (-6.835303125)).abs() < 1e-9,
        "the num at the bar gap: {}",
        num.baseline_pt
    );
    // The den: the bar bottom 3.0396 UP, its baseline a further
    // BARE ascent room (10.693359375) + 0.6 BELOW -> 8.253759375
    // down (the golden's measured den sits 8.26 below the line
    // baseline; the gapped reading gives 8.76 - the num-den gap
    // 15.09 vs the golden's 15.10).
    assert!(
        (den.baseline_pt - 8.253759375).abs() < 1e-9,
        "the den at the bare ascent: {}",
        den.baseline_pt
    );
}

/// The per-row flat boxes (the T27c errata) include the line gap
/// ONCE, in the zone's closing room - NOT in the row stacking
/// heights (T31g-1, the finer law: LibreOffice's two-row matrix
/// box is bare-pitch 14.3390625 + the closing room, the row pitch
/// itself stays at the bare hhea + the 1.05 row gap).
#[test]
fn the_row_rooms_carry_one_gap() {
    let dir = TempDir::new("gap-rows");
    let composed = compose(
        &dir,
        concat!(
            "<w:p><m:oMath><m:m>",
            "<m:mr><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr>",
            "<m:mr><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr>",
            "</m:m></m:oMath></w:p>",
        ),
    );
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "two rows");
    assert!(
        (math.atoms[0].baseline_pt).abs() < 1e-9,
        "row 1 rides the line baseline: {}",
        math.atoms[0].baseline_pt
    );
    assert!(
        (math.atoms[1].baseline_pt - 14.3390625).abs() < 1e-9,
        "row 2 at the BARE row pitch (the gap is not a row height): {}",
        math.atoms[1].baseline_pt
    );
    // The zone line anchors on the FIRST ROW's bare room (the
    // T31q-C part 2 errata of this pin): the sonda measures the
    // matrix zone's line-box ascent at the bare room - the step
    // from the previous plain line is D_prev + 10.75 (bare 10.693 +
    // LibreOffice's fixed ~10-font-unit formula quirk, 0.058 pt,
    // declared noise) where the gapped pavement reads 11.203. The
    // T31g-1 "gapped pavement" reading was an inference carried
    // over from T31f's flat-zone law, never a measurement of a
    // matrix zone; the flat zone KEEPS the gapped pavement (the
    // `the_zone_pavement_has_no_line_gap` pin).
    let baseline = composed.document.pages[0].lines[0].baseline_tw.get();
    assert_eq!(baseline, 935, "the row's bare room anchors the zone line");
}

/// The sci-10 errata (T31r), case 1 - the script's sup room: a row
/// off the main baseline reserves the BARE hhea ascent, never the
/// gapped one. The E=mc2 zone of the real document measures the
/// law: the sup sits 6.0 pt above the line baseline at the 0.60x
/// size, and the golden's Formula clip tops out at 12.45 pt
/// (6.0 + 0.8911 x 7.2 = 12.42 up to the clip's own rounding)
/// where the gapped reading gives 12.72 - the 4.8-tw line-advance
/// excess. The line baseline: 720 + round(12.416 x 20) = 968 (the
/// gapped reading gives 974).
#[test]
fn the_script_sup_room_reads_the_bare_ascent() {
    let dir = TempDir::new("gap-sup-room");
    let composed = compose(
        &dir,
        concat!(
            "<w:p><m:oMath><m:sSup>",
            "<m:e><m:r><m:t>x</m:t></m:r></m:e>",
            "<m:sup><m:r><m:t>x</m:t></m:r></m:sup>",
            "</m:sSup></m:oMath></w:p>",
        ),
    );
    assert_eq!(composed.document.pages.len(), 1, "one page");
    assert_eq!(
        composed.document.pages[0].lines.len(),
        1,
        "the math paragraph is one line"
    );
    let baseline = composed.document.pages[0].lines[0].baseline_tw.get();
    assert_eq!(
        baseline, 969,
        "the sup room at the bare ascent (the gapped reading gives 974)"
    );
}

/// The sci-10 errata (T31r), case 2 - the fraction's num room: the
/// num row sits 6.835 pt above the line baseline and reserves its
/// flat room at the BARE ascent, 6.835 + 0.8911 x 12 = 17.53 pt
/// (the golden's Formula clip measures 17.54 up to its own 0.01
/// rounding) where the gapped reading gives 18.04 - the 9.2-tw
/// line-advance excess that opened sci-10 page 5's constant
/// 0.7-pt drag. The line baseline: 720 + round(17.529 x 20) = 1071
/// (the gapped reading gives 1081).
#[test]
fn the_fraction_num_room_reads_the_bare_ascent() {
    let dir = TempDir::new("gap-num-room");
    let composed = compose(
        &dir,
        concat!(
            "<w:p><m:oMath><m:f>",
            "<m:num><m:r><m:t>b</m:t></m:r></m:num>",
            "<m:den><m:r><m:t>b</m:t></m:r></m:den>",
            "</m:f></m:oMath></w:p>",
        ),
    );
    assert_eq!(composed.document.pages.len(), 1, "one page");
    assert_eq!(
        composed.document.pages[0].lines.len(),
        1,
        "the math paragraph is one line"
    );
    let baseline = composed.document.pages[0].lines[0].baseline_tw.get();
    assert_eq!(
        baseline, 1072,
        "the num room at the bare ascent (the gapped reading gives 1081)"
    );
}
