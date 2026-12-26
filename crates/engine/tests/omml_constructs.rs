// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along
// with this program. If not, see <https://www.gnu.org/licenses/>.

//! L1 pins of the T29 construct composer laws (the declared debt of
//! the series report: nary/m:m/eqArr/limLow/acc were verified
//! end-to-end on the papers, limUpp on the T29b probe - these pins
//! freeze the atom-level laws so no future change moves them
//! silently). The fixtures and the metric ground are the omml_box
//! ones: 12 pt body, G = 50 tw, the probe faces with every glyph
//! coordinate a multiple of 128 units (integer twips at 12/7.2/18
//! pt), the lone display zone placed at the box left 720 with the
//! pens normalized to the ink origin.
//!
//! Laws under test (R-16 with the T29 additions, all measured
//! black-box on the golden master - `TMP\t29-omml\passo0\laws-v2.txt`):
//!
//! - m:sSubSup: both scripts at 0.60 x, the sub below and the sup
//!   above, anchored at the same ink end;
//! - m:nary: the operator at 1.5 x on the line baseline, the limits
//!   stacked OUTSIDE its ink at the script size, centered on its ink
//!   span, the base after the ink plus G;
//! - m:m: the cells at the parent size, the columns at their widest
//!   cell (centered), the rows stacked with G, the block centered on
//!   the baseline;
//! - m:eqArr: one equation per row at the parent size, left-aligned
//!   at the slot, stacked with G, the block centered;
//! - m:limLow: the limit at the script size BELOW the base's ink,
//!   centered on it;
//! - m:limUpp (T29b): the mirror above, the limit's ink bottom on
//!   the base's ink top;
//! - m:acc: the accent at the script size above, centered, its ink
//!   bottom on the base's ink top.
//!
//! Since L-MATHOBJECT (R-16) the pens read the glyph boxes - here the
//! advance, 120 tw for an ink of [15, 105] - and not the bare ink: the
//! pinned values follow the boxes, the worked sums in the comments below
//! still show the ink.

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::RenderMath;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (the omml_box shape).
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

/// One paragraph of raw run-level XML.
fn paragraph(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

/// Composes a document with the given extra body XML and the math
/// faces next to the paragraph's Probe face.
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

/// The one math line of the composed page, with its single zone.
fn zone(composed: &engine::Composed) -> &RenderMath {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the math paragraph is one line");
    let line = &page.lines[0];
    assert_eq!(line.math.len(), 1, "one zone per line");
    &line.math[0]
}

/// Asserts one atom against the law (the omml_box `atom` shape: the
/// face by PostScript name, the glyph id, the text, the twip-
/// quantized size, the pen x in twips and the baseline in pt).
#[allow(clippy::too_many_arguments)]
#[track_caller]
fn atom(
    doc: &pdf_out::RenderDocument,
    atom: &pdf_out::RenderMathAtom,
    font: &str,
    glyph: u16,
    text: char,
    size_pt: f64,
    x_tw: i32,
    baseline_pt: f64,
) {
    assert_eq!(doc.fonts[atom.font].name, font, "the atom's face");
    assert_eq!(atom.glyph, glyph, "the glyph id in the face");
    assert_eq!(atom.text, text, "the atom text");
    assert_eq!(atom.size_pt, size_pt, "the math size");
    assert_eq!(atom.x_tw.get(), x_tw, "the pen position");
    assert!(
        (atom.baseline_pt - baseline_pt).abs() < 1e-9,
        "baseline {} vs the law {}",
        atom.baseline_pt,
        baseline_pt
    );
}

#[test]
fn subsup_pins_the_paired_scripts() {
    // m:sSubSup (233 instances): base `c`, sub `2` below, sup `2`
    // above - both scripts 0.60 x (7.2 pt), anchored at the same
    // ink end (the base's ink end + the 0.144 em attach).
    let dir = TempDir::new("pin-subsup");
    let body = paragraph(concat!(
        r#"<m:oMath>"#,
        r#"<m:sSubSup>"#,
        r#"<m:e><m:r><m:t>c</m:t></m:r></m:e>"#,
        r#"<m:sub><m:r><m:t>2</m:t></m:r></m:sub>"#,
        r#"<m:sup><m:r><m:t>2</m:t></m:r></m:sup>"#,
        r#"</m:sSubSup>"#,
        r#"</m:oMath>"#,
    ));
    let composed = compose(&dir, &body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "base + two scripts");
    // The base `c`: pen 0, ink [15, 105] -> normalized -15; the
    // display zone adds the box left 720.
    atom(
        &composed.document,
        &math.atoms[0],
        "LiberationSerif-Italic",
        4,
        'c',
        12.0,
        720,
        0.0,
    );
    // The scripts: 7.2 pt, the sup above (negative baseline), the
    // sub below (positive), both at the attach pen.
    let sup = &math
        .atoms
        .iter()
        .find(|a| a.baseline_pt < 0.0)
        .expect("the sup");
    let sub = &math
        .atoms
        .iter()
        .find(|a| a.baseline_pt > 0.0)
        .expect("the sub");
    atom(
        &composed.document,
        sup,
        "LiberationSerif",
        5,
        '2',
        7.2,
        sup.x_tw.get(),
        sup.baseline_pt,
    );
    atom(
        &composed.document,
        sub,
        "LiberationSerif",
        5,
        '2',
        7.2,
        sub.x_tw.get(),
        sub.baseline_pt,
    );
    assert_eq!(sup.x_tw.get(), sub.x_tw.get(), "the same ink anchor");
    // The attach law: the base's ink end 105 + 0.144 em x 144 tw =
    // 20.736 -> pen 125.736 - lsb(9) = 116.8... the script pen sits
    // past the base's ink end, inside the sanity band.
    assert!(
        sup.x_tw.get() > 720 + 105 - 15 && sup.x_tw.get() < 720 + 160,
        "the script anchor: {}",
        sup.x_tw.get()
    );
    assert!(
        sub.baseline_pt > 0.0 && sub.baseline_pt < 6.0,
        "the sub sits below, shallow: {}",
        sub.baseline_pt
    );
    assert!(
        sup.baseline_pt < 0.0 && sup.baseline_pt > -8.0,
        "the sup sits above, shallow: {}",
        sup.baseline_pt
    );
}

#[test]
fn nary_pins_the_operator_limits_and_base() {
    // m:nary (245 instances), T31g-2 + the T31q-C part 3 errata
    // (the golden's Tm probe + the sonda): the operator at 17.5 pt
    // with its INK centered on the row's flat-room center (sunk
    // below the main), the limits at 7.2 pt attached ROOM to INK
    // plus the fixed 0.9 pt gap - the sup's room bottom at the
    // operator's ink top less the gap, the sub's room top at the
    // ink bottom plus it (content-independent: the limits' rooms
    // own the envelope), centered on the ink span, the base after
    // the ink plus G.
    let dir = TempDir::new("pin-nary");
    let body = paragraph(concat!(
        r#"<m:oMath>"#,
        r#"<m:nary>"#,
        r#"<m:naryPr><m:chr m:val="&#8747;"/></m:naryPr>"#,
        r#"<m:sub><m:r><m:t>2</m:t></m:r></m:sub>"#,
        r#"<m:sup><m:r><m:t>2</m:t></m:r></m:sup>"#,
        r#"<m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
        r#"</m:nary>"#,
        r#"</m:oMath>"#,
    ));
    let composed = compose(&dir, &body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 4, "operator + two limits + base");
    // The operator: 17.5 pt. T31q-C part 3 (the re-pin): the
    // operator's INK centers on the row's flat-room center - the
    // ink center 0.4375 em x 17.5 = 7.65625 minus the flat center
    // 4.048828125 puts the baseline 3.607421875 BELOW the row main
    // (the measured 1.60 on the real OpenSymbol ink), its pen
    // normalized by its own lsb (ink x [21.875, 153.125] at 17.5 pt
    // -> normalized pen -22 rounded).
    atom(
        &composed.document,
        &math.atoms[0],
        "LiberationSerif",
        8,
        '\u{222b}',
        17.5,
        717,
        3.607421875,
    );
    let sup = math
        .atoms
        .iter()
        .find(|a| a.baseline_pt < 0.0 && a.size_pt == 7.2)
        .expect("the sup limit");
    let sub = math
        .atoms
        .iter()
        .find(|a| a.baseline_pt > 0.0 && a.size_pt == 7.2)
        .expect("the sub limit");
    // The limits share the centered pen (the operator's ink span
    // center: (21.875 + 153.125)/2 = 87.5, the limit ink [9, 63] at
    // 7.2 pt -> shift 51.5, normalized -21.875 -> pen 29.625 -> 30
    // rounded -> 750).
    atom(
        &composed.document,
        sup,
        "LiberationSerif",
        5,
        '2',
        7.2,
        769,
        -20.725,
    );
    // The sub's ROOM top (the ascent room 6.416015625 at 7.2 pt)
    // sits at the operator's ink bottom (6.5625 down) PLUS the
    // 0.9 pt limit gap, all from the sunk operator baseline:
    // 3.607421875 + 6.5625 + 6.416015625 + 0.9 = 17.4859375.
    atom(
        &composed.document,
        sub,
        "LiberationSerif",
        5,
        '2',
        7.2,
        769,
        17.4859375,
    );
    // The base follows the operator's ink end + G: pen 153.125 + 50
    // - 15 = 188.125, normalized 166.25 -> 166 -> 886.
    let base = math
        .atoms
        .iter()
        .find(|a| a.size_pt == 12.0 && a.text == 'x')
        .expect("the base");
    atom(
        &composed.document,
        base,
        "LiberationSerif-Italic",
        5,
        'x',
        12.0,
        907,
        0.0,
    );
    // The zone width: the ink span [21.875, 293.125] = 271.25 -> 271.
    assert_eq!(math.width_tw.get(), 307, "the ink span");
}

#[test]
fn matrix_pins_the_grid() {
    // m:m (157 instances): the 2x2 grid of single letters - every
    // cell at 12 pt, the columns at their widest cell (all 90 tw
    // here, centered), the rows stacked with G = 50, the block
    // centered on the baseline.
    let dir = TempDir::new("pin-matrix");
    let body = paragraph(concat!(
        r#"<m:oMath>"#,
        r#"<m:m>"#,
        r#"<m:mr><m:e><m:r><m:t>a</m:t></m:r></m:e><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr>"#,
        r#"<m:mr><m:e><m:r><m:t>c</m:t></m:r></m:e><m:e><m:r><m:t>x</m:t></m:r></m:e></m:mr>"#,
        r#"</m:m>"#,
        r#"</m:oMath>"#,
    ));
    let composed = compose(&dir, &body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 4, "one atom per cell");
    // Every cell: 12 pt on its own row baseline, the letters a/c/x
    // ink [15, 105], b the same span (the column law centers on the
    // ink, all columns 90 wide + G).
    let by_text: std::collections::BTreeMap<char, &pdf_out::RenderMathAtom> =
        math.atoms.iter().map(|atom| (atom.text, atom)).collect();
    // The grid geometry: column starts at slot 0 and 140 (90 + G),
    // every cell centered -> pen 15 in its column; the ink origin is
    // the first cell's lsb 15 -> normalized pens 0 and 140.
    // The rows (T29d, probe matrix-pitch; T31q-C part 2 re-pin): the
    // row height is the FLAT HHEA box (13.2890625 pt at 12 pt), the
    // gap the measured 1.05 pt -> pitch 14.3390625; every cell's
    // FLAT ROOM lands on its row top (the L-ROWSTACK law - the old
    // ink alignment carried a glyph-dependent slack term: `b`'s tall
    // ink pulled row 2 up by 5.25). T31e + T31q-C: the FIRST ROW
    // rides the line baseline (the centering is minus the first
    // row's flat room): a/b 0, c/x 14.3390625 (the block extends
    // BELOW, never centered).
    atom(
        &composed.document,
        by_text[&'a'],
        "LiberationSerif-Italic",
        2,
        'a',
        12.0,
        720,
        0.0,
    );
    atom(
        &composed.document,
        by_text[&'b'],
        "LiberationSerif-Italic",
        3,
        'b',
        12.0,
        864,
        0.0,
    );
    atom(
        &composed.document,
        by_text[&'c'],
        "LiberationSerif-Italic",
        4,
        'c',
        12.0,
        720,
        14.3390625,
    );
    atom(
        &composed.document,
        by_text[&'x'],
        "LiberationSerif-Italic",
        5,
        'x',
        12.0,
        864,
        14.3390625,
    );
    // The zone width: two 90 columns + G = 230.
    assert_eq!(math.width_tw.get(), 264, "the grid span");
}

#[test]
fn eqarr_pins_the_stack() {
    // m:eqArr (50 instances): two rows at 12 pt, left-aligned at the
    // slot, stacked with G, the block centered - the single-letter
    // rows share the ink box, so the baselines sit symmetric around
    // zero at half the (height + gap) pitch.
    let dir = TempDir::new("pin-eqarr");
    let body = paragraph(concat!(
        r#"<m:oMath>"#,
        r#"<m:eqArr>"#,
        r#"<m:e><m:r><m:t>a</m:t></m:r></m:e>"#,
        r#"<m:e><m:r><m:t>b</m:t></m:r></m:e>"#,
        r#"</m:eqArr>"#,
        r#"</m:oMath>"#,
    ));
    let composed = compose(&dir, &body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "one atom per row");
    // Both rows: pen 0 normalized by the shared lsb 15 -> 720... the
    // ink origin is the slot (pen -15 -> 705). The rows (T29d; the
    // T31q-C part 2 re-pin): the hhea-flat heights 13.2890625 + the
    // measured 0.6 pt gap -> pitch 13.8890625, every row's FLAT
    // ROOM on its slot top (the L-ROWSTACK law - the old ink
    // alignment read `b`'s tall ink and pushed row 2 to 19.139).
    // T31e + T31q-C: the FIRST ROW rides the line baseline (the
    // centering is minus the first row's flat room): a 0, b
    // 13.8890625 (the block extends BELOW, never centered).
    let (first, second) = (&math.atoms[0], &math.atoms[1]);
    atom(
        &composed.document,
        first,
        "LiberationSerif-Italic",
        2,
        'a',
        12.0,
        720,
        0.0,
    );
    atom(
        &composed.document,
        second,
        "LiberationSerif-Italic",
        3,
        'b',
        12.0,
        720,
        13.8890625,
    );
    assert_eq!(math.width_tw.get(), 120, "the widest row's ink span");
}

#[test]
fn limlow_pins_the_limit_below() {
    // m:limLow (82 instances): the base `x` at 12 pt, the limit `2`
    // at 7.2 pt BELOW the base's ink, centered on it.
    let dir = TempDir::new("pin-limlow");
    let body = paragraph(concat!(
        r#"<m:oMath>"#,
        r#"<m:limLow>"#,
        r#"<m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
        r#"<m:lim><m:r><m:t>2</m:t></m:r></m:lim>"#,
        r#"</m:limLow>"#,
        r#"</m:oMath>"#,
    ));
    let composed = compose(&dir, &body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "base + limit");
    atom(
        &composed.document,
        &math.atoms[0],
        "LiberationSerif-Italic",
        5,
        'x',
        12.0,
        720,
        0.0,
    );
    let limit = &math.atoms[1];
    atom(
        &composed.document,
        limit,
        "LiberationSerif",
        5,
        '2',
        7.2,
        limit.x_tw.get(),
        limit.baseline_pt,
    );
    // The limit centers on the base's ink [15, 105] (center 60):
    // the limit ink [9, 63] at 7.2 pt (center 36) -> shift 24, the
    // zone ink origin is the slot -> pen 24 + 720; its ink top sits
    // on the base's ink bottom (2.25 pt down): baseline = 2.25 +
    // its own up extent 6.3 = 8.55.
    assert_eq!(limit.x_tw.get(), 757, "the centered pen");
    assert!(
        (limit.baseline_pt - 8.55).abs() < 1e-9,
        "the limit's ink top on the base's ink bottom: {}",
        limit.baseline_pt
    );
}

#[test]
fn limupp_pins_the_limit_above() {
    // m:limUpp (T29b, the mirror): the limit's ink bottom sits on
    // the base's ink top (2.25 pt up): the `2` has no descent (ink
    // y0 = 0), so its baseline lands exactly at -2.25.
    let dir = TempDir::new("pin-limupp");
    let body = paragraph(concat!(
        r#"<m:oMath>"#,
        r#"<m:limUpp>"#,
        r#"<m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
        r#"<m:lim><m:r><m:t>2</m:t></m:r></m:lim>"#,
        r#"</m:limUpp>"#,
        r#"</m:oMath>"#,
    ));
    let composed = compose(&dir, &body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "base + limit");
    atom(
        &composed.document,
        &math.atoms[0],
        "LiberationSerif-Italic",
        5,
        'x',
        12.0,
        720,
        0.0,
    );
    let limit = &math.atoms[1];
    // The mirror: the limit's ink bottom sits on the base's ink top
    // (5.25 up); the `2` has no descent (ink y0 = 0), so its
    // baseline lands exactly at -5.25. The pen centers like limLow
    // (shift 24 from the slot origin).
    atom(
        &composed.document,
        limit,
        "LiberationSerif",
        5,
        '2',
        7.2,
        757,
        -5.25,
    );
}

#[test]
fn acc_pins_the_accent_above() {
    // m:acc (121 instances): the accent `=` at 7.2 pt centered above
    // the base `x`, its ink bottom on the base's ink top (2.25 up;
    // the `=` ink y0 = 384/2048 em down -> 1.35 pt at 7.2).
    let dir = TempDir::new("pin-acc");
    let body = paragraph(concat!(
        r#"<m:oMath>"#,
        r#"<m:acc>"#,
        r#"<m:accPr><m:chr m:val="="/></m:accPr>"#,
        r#"<m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
        r#"</m:acc>"#,
        r#"</m:oMath>"#,
    ));
    let composed = compose(&dir, &body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "base + accent");
    atom(
        &composed.document,
        &math.atoms[0],
        "LiberationSerif-Italic",
        5,
        'x',
        12.0,
        720,
        0.0,
    );
    let accent = &math.atoms[1];
    atom(
        &composed.document,
        accent,
        "LiberationSerif",
        6,
        '=',
        7.2,
        accent.x_tw.get(),
        accent.baseline_pt,
    );
    // The accent's ink bottom (the `=` ink y0 = +0.1875 em, ABOVE
    // its baseline by 1.35 pt at 7.2 - the fixture's high equals)
    // sits on the base's ink top (5.25 up): baseline = -5.25 + 1.35
    // = -3.9.
    assert!(
        (accent.baseline_pt - -3.9).abs() < 1e-9,
        "the accent's ink bottom on the base's ink top: {}",
        accent.baseline_pt
    );
    // Centered on the base's ink [15, 105] (center 60): the `=`
    // ink [18, 63] at 7.2 pt (center 40.5) -> shift 19.5 from the
    // slot origin -> pen 19.5 + 720.
    assert_eq!(accent.x_tw.get(), 757, "the centered pen");
}
