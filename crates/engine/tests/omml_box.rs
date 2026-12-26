// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the OMML math box geometry (task T27b, the
//! composition half of R-16; ratifica differita alla revisione di
//! serie T27). The suite pins the I-07 amendment surface `RenderMath`
//! — atoms with pen positions and baselines, fraction bars, the
//! unmapped characters and the ink width — placed on the line through
//! the `place_images` mirror: left lines start at the box left,
//! centered lines split the slack, right lines take it all.
//!
//! Every number is hand-computed from R-16 (L1–L8 with the passo-0
//! errate of `probe-fracnum-analysis.txt`) on the probe faces
//! `FaceSpec::math_italic` / `math_regular`: upem 2048, hhea
//! 1825/-443/0, every glyph coordinate a multiple of 128 units so
//! each em x size lands on an integer twip at 12 and 7.2 pt.
//!
//! At 12 pt (240 tw/em), per the L1 map and the fixture metrics:
//!
//! - G = 5/24 em = 50 tw (L7);
//! - letters (`a b c x`, LSI): advance 120, lsb 15, ink end 105;
//! - `±` (LSI): lsb 0, ink [0, 120]; `√` (LSI): lsb 30, ink [30, 120];
//!   `Δ` (LSI): lsb 30, ink [30, 90];
//! - `2` (LS): lsb 15, ink [15, 105]; `=`/`+` (LS): lsb 30, ink
//!   [30, 105], advance 120; `-` (LS): advance 60, ink [15, 45];
//! - the space (LSI, blank glyph): advance 60, ink [0, 60] — the
//!   blank law [lsb, advance], a declared convention (space is not
//!   in the measured L1 map).
//!
//! The pen law (L7, errata L5): `pen(next) = ink_end(prev) + G −
//! lsb(next)`; merged runs (same `m:t`, same literal class) walk the
//! advance instead. The box is ink-normalized after composition
//! (shift by −ink_min, `width_tw` = ink span) and placed at the box
//! left 720 (A4, pgMar 720, column 10466), so a left line's atoms
//! sit at 720 + pen.
//!
//! The fraction law (L3 + errata L4): the bar starts at the slot
//! (ink_end of the previous atom + G), its width is
//! `max(ink_w num, ink_w den) + G`; the num is flush when its first
//! glyph is an ASCII `+`/`-`, the den centered otherwise-independent;
//! the baselines are `num = −6.835303125`, `den = +8.253759375`,
//! bar top `−3.6396`, thickness `0.6` pt (down-positive from the
//! main baseline). The script law (L5 errata): size
//! `round_twips(0.60 × parent)` = 144 tw = 7.2 pt, ink-to-ink attach
//! `0.144 em × S_script`, sup baseline `−0.5 × S_base`.
//!
//! RED stage: compile-time — `RenderMath`, `RenderMathAtom`,
//! `RenderMathBar` and `RenderLine::math` do not exist yet (E0432),
//! so this binary cannot build until the I-07 amendment lands.
//!
//! Since L-MATHOBJECT (R-16) the pens read the glyph boxes - here the
//! advance, 120 tw for an ink of [15, 105] - and not the bare ink: the
//! pinned values follow the boxes, the worked sums in the comments below
//! still show the ink.

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::{RenderDocument, RenderMathAtom, RenderMathBar};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (the omml_walk
/// shape — no line rule, so a math boundary carries no extra).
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

/// One centered paragraph of raw run-level XML.
#[track_caller]
fn centered_paragraph(content: &str) -> String {
    format!(r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>{content}</w:p>"#)
}

/// The flat zone of the L1 map probes: one italic letter.
const ZONE_FLAT: &str = "<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>";

/// The merge probes: consecutive letters, then consecutive digits
/// (L7 regime a — one run each, the advance walks without gap).
const ZONE_LETTERS: &str = "<m:oMath><m:r><m:t>ab</m:t></m:r></m:oMath>";
const ZONE_DIGITS: &str = "<m:oMath><m:r><m:t>22</m:t></m:r></m:oMath>";

/// The sci-10 fraction shape plus a trailing `+a` (the fraction as
/// an atom: the next pen starts at the bar end plus G).
const ZONE_FRACTION: &str = concat!(
    r#"<m:oMath>"#,
    r#"<m:r><m:t>x=</m:t></m:r>"#,
    r#"<m:f>"#,
    r#"<m:num><m:r><m:t>-b&#177;&#8730;&#916;</m:t></m:r></m:num>"#,
    r#"<m:den><m:r><m:t>2a</m:t></m:r></m:den>"#,
    r#"</m:f>"#,
    r#"<m:r><m:t>+a</m:t></m:r>"#,
    r#"</m:oMath>"#,
);

/// One superscript structure: base `c`, script `2` at 0.60 x 12.
const ZONE_SUP: &str = concat!(
    r#"<m:oMath>"#,
    r#"<m:sSup>"#,
    r#"<m:e><m:r><m:t>c</m:t></m:r></m:e>"#,
    r#"<m:sup><m:r><m:t>2</m:t></m:r></m:sup>"#,
    r#"</m:sSup>"#,
    r#"</m:oMath>"#,
);

/// The transparent-parenthesis probe (T29 errata: '(' joined the L1
/// map as a delimiter, so the probe moved to '§', still off-map):
/// the letters close with a single G as if it were not there.
const ZONE_UNMAPPED: &str = "<m:oMath><m:r><m:t>a&#167;b</m:t></m:r></m:oMath>";

/// The T29 delimiter probe: `m:d` around the content `ac`.
const ZONE_DELIM: &str = concat!(
    r#"<m:oMath>"#,
    r#"<m:d><m:e><m:r><m:t>ac</m:t></m:r></m:e></m:d>"#,
    r#"</m:oMath>"#,
);

/// The blank-glyph probe: the space is an atom whose ink is the
/// [lsb, advance] span, never merged.
const ZONE_SPACE: &str = "<m:oMath><m:r><m:t>a b</m:t></m:r></m:oMath>";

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

/// The one math line of the composed page.
fn math_line(composed: &engine::Composed) -> &pdf_out::RenderLine {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the math paragraph is one line");
    &page.lines[0]
}

/// Asserts one atom against the law: the face resolves to `font` (by
/// PostScript name through the font table), the glyph id, the text,
/// the twip-quantized size, the pen x in twips and the baseline in
/// pt (down-positive from the line baseline; the f64 stays exact,
/// so the comparison keeps a 1e-9 tolerance for the constant chains).
// Eight knobs: one assertion per law face of the atom.
#[allow(clippy::too_many_arguments)]
#[track_caller]
fn atom(
    doc: &RenderDocument,
    atom: &RenderMathAtom,
    font: &str,
    glyph: u16,
    text: char,
    size_pt: f64,
    x_tw: i32,
    baseline_pt: f64,
) {
    assert_eq!(doc.fonts[atom.font].name, font, "the atom's face (L1 map)");
    assert_eq!(atom.glyph, glyph, "the glyph id in the face");
    assert_eq!(atom.text, text, "the atom text");
    assert_eq!(atom.size_pt, size_pt, "the math size (twip-quantized)");
    assert_eq!(atom.x_tw.get(), x_tw, "the pen position");
    assert!(
        (atom.baseline_pt - baseline_pt).abs() < 1e-9,
        "baseline {} vs the law {}",
        atom.baseline_pt,
        baseline_pt
    );
}

/// Asserts one fraction bar: the filetto span in twips, the top and
/// the thickness in pt (L3).
#[track_caller]
fn bar(bar: &RenderMathBar, x0_tw: i32, x1_tw: i32, top_pt: f64, thickness_pt: f64) {
    assert_eq!(bar.x0_tw.get(), x0_tw, "the bar start (the slot)");
    assert_eq!(bar.x1_tw.get(), x1_tw, "the bar end (max ink + G)");
    assert!(
        (bar.top_pt - top_pt).abs() < 1e-9,
        "bar top {} vs the law {}",
        bar.top_pt,
        top_pt
    );
    assert!(
        (bar.thickness_pt - thickness_pt).abs() < 1e-9,
        "thickness {} vs the law {}",
        bar.thickness_pt,
        thickness_pt
    );
}

#[test]
fn flat_zone_places_one_atom_at_the_ink_origin() {
    // `x`: pen 0, ink [15, 105] -> normalized pen -15, width 90;
    // left line -> 720 - 15 = 705.
    let dir = TempDir::new("omml-box-flat");
    let composed = compose(&dir, &paragraph(ZONE_FLAT));
    let line = math_line(&composed);
    assert!(line.runs.is_empty(), "no pilcrow on a math line");
    assert_eq!(line.math.len(), 1, "one zone per line");
    let math = &line.math[0];
    assert_eq!(math.atoms.len(), 1);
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
    assert!(math.bars.is_empty());
    assert!(math.unmapped.is_empty());
    assert_eq!(math.width_tw.get(), 120, "ink span 105 - 15");
}

#[test]
fn merged_letters_walk_the_advance() {
    // "ab": one m:t, one literal class -> pen('b') = pen('a') +
    // advance 120 (the G law would say 125: the regimes differ).
    let dir = TempDir::new("omml-box-letters");
    let composed = compose(&dir, &paragraph(ZONE_LETTERS));
    let math = &math_line(&composed).math[0];
    assert_eq!(math.atoms.len(), 2);
    atom(
        &composed.document,
        &math.atoms[0],
        "LiberationSerif-Italic",
        2,
        'a',
        12.0,
        720,
        0.0,
    );
    atom(
        &composed.document,
        &math.atoms[1],
        "LiberationSerif-Italic",
        3,
        'b',
        12.0,
        840,
        0.0,
    );
    assert_eq!(math.width_tw.get(), 240, "ink [15, 225] shifted by -15");
}

#[test]
fn merged_digits_walk_the_advance() {
    // "22": the digit class of the map, same merge law, upright face.
    let dir = TempDir::new("omml-box-digits");
    let composed = compose(&dir, &paragraph(ZONE_DIGITS));
    let math = &math_line(&composed).math[0];
    assert_eq!(math.atoms.len(), 2);
    atom(
        &composed.document,
        &math.atoms[0],
        "LiberationSerif",
        5,
        '2',
        12.0,
        720,
        0.0,
    );
    atom(
        &composed.document,
        &math.atoms[1],
        "LiberationSerif",
        5,
        '2',
        12.0,
        840,
        0.0,
    );
    assert_eq!(math.width_tw.get(), 240);
}

#[test]
fn fraction_zone_composes_the_full_law() {
    // Local pens: 'x' 0 (ink [15, 105]); '=' = 105 + 50 - 30 = 125
    // (ink [155, 230]); slot = 230 + 50 = 280; bar [280, 920]
    // (width max(590, 230) + 50 = 640); num flush at the bar start
    // (shift 265: pens 265/345/500/640/780, ink [280, 870]); den
    // centered (shift 470: pens 470/610, ink [485, 715]); '+' = 920
    // + 50 - 30 = 940 (ink [970, 1045]); 'a' = 1045 + 50 - 15 = 1080
    // (ink [1095, 1185]). Ink span [15, 1185] -> shift -15, width
    // 1170, left line -> +720.
    let dir = TempDir::new("omml-box-fraction");
    let composed = compose(&dir, &paragraph(ZONE_FRACTION));
    let math = &math_line(&composed).math[0];
    assert_eq!(math.atoms.len(), 11, "x = -b±√Δ over 2a, then +a");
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
    atom(
        &composed.document,
        &math.atoms[1],
        "LiberationSerif",
        6,
        '=',
        12.0,
        864,
        0.0,
    );
    // The numerator: flush (the leading '-'), baseline -6.835303125.
    atom(
        &composed.document,
        &math.atoms[2],
        "LiberationSerif",
        4,
        '-',
        12.0,
        1008,
        -6.835303125,
    );
    atom(
        &composed.document,
        &math.atoms[3],
        "LiberationSerif-Italic",
        3,
        'b',
        12.0,
        1092,
        -6.835303125,
    );
    atom(
        &composed.document,
        &math.atoms[4],
        "LiberationSerif-Italic",
        6,
        '\u{b1}',
        12.0,
        1249,
        -6.835303125,
    );
    atom(
        &composed.document,
        &math.atoms[5],
        "LiberationSerif-Italic",
        8,
        '\u{221a}',
        12.0,
        1406,
        -6.835303125,
    );
    atom(
        &composed.document,
        &math.atoms[6],
        "LiberationSerif-Italic",
        7,
        '\u{394}',
        12.0,
        1563,
        -6.835303125,
    );
    // The denominator: centered, baseline +8.253759375.
    atom(
        &composed.document,
        &math.atoms[7],
        "LiberationSerif",
        5,
        '2',
        12.0,
        1239,
        8.253759375,
    );
    atom(
        &composed.document,
        &math.atoms[8],
        "LiberationSerif-Italic",
        2,
        'a',
        12.0,
        1383,
        8.253759375,
    );
    // The fraction as an atom: the trailing run starts at the bar end.
    atom(
        &composed.document,
        &math.atoms[9],
        "LiberationSerif",
        3,
        '+',
        12.0,
        1757,
        0.0,
    );
    atom(
        &composed.document,
        &math.atoms[10],
        "LiberationSerif-Italic",
        2,
        'a',
        12.0,
        1901,
        0.0,
    );
    assert_eq!(math.bars.len(), 1);
    bar(&math.bars[0], 1021, 1720, -3.6396, 0.6);
    assert!(math.unmapped.is_empty());
    assert_eq!(math.width_tw.get(), 1301);
}

#[test]
fn superscript_zone_attaches_ink_to_ink() {
    // 'c' pen 0 (ink [15, 105]); the script: size round_twips(0.6 x
    // 12) = 144 tw = 7.2 pt, ink_x0 = 105 + round_twips(0.144 x 7.2)
    // = 105 + 21 = 126, pen = 126 - 9 = 117 (lsb 128/2048 em at
    // 7.2 pt); baseline -0.5 x 12 = -6.0. Ink span [15, 180] ->
    // shift -15, width 165, left line -> +720.
    let dir = TempDir::new("omml-box-sup");
    let composed = compose(&dir, &paragraph(ZONE_SUP));
    let math = &math_line(&composed).math[0];
    assert_eq!(math.atoms.len(), 2);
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
    atom(
        &composed.document,
        &math.atoms[1],
        "LiberationSerif",
        5,
        '2',
        7.2,
        840,
        -6.0,
    );
    assert!(math.bars.is_empty());
    assert_eq!(math.width_tw.get(), 192);
}

#[test]
fn centered_zone_splits_the_slack() {
    // The same fraction on a centered paragraph: slack = 10466 -
    // 1170 = 9296, half 4648 -> the box origin moves to 720 + 4648
    // = 5368 and every pen shifts with it (the place_images law).
    let dir = TempDir::new("omml-box-center");
    let composed = compose(&dir, &centered_paragraph(ZONE_FRACTION));
    let math = &math_line(&composed).math[0];
    assert_eq!(math.atoms.len(), 11);
    atom(
        &composed.document,
        &math.atoms[0],
        "LiberationSerif-Italic",
        5,
        'x',
        12.0,
        5303,
        0.0,
    );
    atom(
        &composed.document,
        &math.atoms[2],
        "LiberationSerif",
        4,
        '-',
        12.0,
        5591,
        -6.835303125,
    );
    bar(&math.bars[0], 5604, 6303, -3.6396, 0.6);
    assert_eq!(math.width_tw.get(), 1301, "the width is placement-free");
}

#[test]
fn unmapped_characters_are_transparent() {
    // "a(b": '(' is off the L1 map -> no atom, listed as unmapped;
    // the neighbors close with a single G: pen('b') = 105 + 50 - 15
    // = 140, ink span [15, 245] -> width 230, +720.
    let dir = TempDir::new("omml-box-unmapped");
    let composed = compose(&dir, &paragraph(ZONE_UNMAPPED));
    let math = &math_line(&composed).math[0];
    assert_eq!(math.atoms.len(), 2, "the parenthesis composes no atom");
    atom(
        &composed.document,
        &math.atoms[0],
        "LiberationSerif-Italic",
        2,
        'a',
        12.0,
        720,
        0.0,
    );
    atom(
        &composed.document,
        &math.atoms[1],
        "LiberationSerif-Italic",
        3,
        'b',
        12.0,
        864,
        0.0,
    );
    assert_eq!(
        math.unmapped,
        vec!['\u{a7}'],
        "the off-map character is listed"
    );
    assert_eq!(math.width_tw.get(), 264);
}

#[test]
fn delimiter_zone_scales_the_parens_around_the_content() {
    // T29 (m:d, 226 instances on the papers) as amended by T31d,
    // T31g-3 and the T31q-C RECT errata (part 1 + its cover
    // correction): the content `ac` composes at the parent size;
    // the rooms (10.6934 up / 2.5957 down) inflate to the RECT
    // (5% of the 13.2891 span per side -> 11.3578 up / 3.2602
    // down), and each paren's ink covers the rect shrunk by one
    // rect-border per side (the measured law on five zones: the
    // cover ink = the rect - 2 x 0.05 em x parent) - target
    // 13.418 pt over the 1.125 em glyph = the y size 11.95 pt -
    // while the x geometry stays at the parent size. The glyph
    // center 0.3125 em above its baseline puts the paren baseline
    // 3.7344 - 4.0488 = -0.314453125 pt (0.31 pt ABOVE the line -
    // every symmetric box keeps the content center).
    // Pen: '(' 0 (ink [15, 45] at 12 pt), the content shifted to
    // 45 + 50 - 15 = 80 ('a' 0 -> 80, 'c' +120 -> 200, ink end 305),
    // ')' at 305 + 50 - 15 = 340 (ink [355, 385]). Width 385 - 15
    // = 370.
    let dir = TempDir::new("omml-box-delim");
    let composed = compose(&dir, &paragraph(ZONE_DELIM));
    let math = &math_line(&composed).math[0];
    assert_eq!(math.atoms.len(), 4, "two parens, two letters");
    atom(
        &composed.document,
        &math.atoms[0],
        "LiberationSerif",
        1,
        '(',
        12.0,
        718,
        -0.314453125,
    );
    atom(
        &composed.document,
        &math.atoms[1],
        "LiberationSerif-Italic",
        2,
        'a',
        12.0,
        800,
        0.0,
    );
    atom(
        &composed.document,
        &math.atoms[2],
        "LiberationSerif-Italic",
        4,
        'c',
        12.0,
        920,
        0.0,
    );
    atom(
        &composed.document,
        &math.atoms[3],
        "LiberationSerif",
        2,
        ')',
        12.0,
        1062,
        -0.314453125,
    );
    // The vertical cover scale (T31g-3 + the T31q-C rect, cover
    // errata): the parens stretch to 11.95 pt vertically (the rect
    // shrunk by one border per side), the letters stay flat.
    assert_eq!(math.atoms[0].y_size_pt, 11.95, "the paren y scale");
    assert_eq!(math.atoms[3].y_size_pt, 11.95, "the paren y scale");
    assert_eq!(math.atoms[1].y_size_pt, 12.0, "the letters stay flat");
    assert!(math.bars.is_empty());
    assert!(math.unmapped.is_empty());
    assert_eq!(math.width_tw.get(), 400);
}

#[test]
fn the_space_is_a_blank_atom() {
    // "a b": the space is an LSI atom with a blank glyph — ink
    // [lsb, advance] = [0, 60] — never merged: pen(' ') = 105 + 50 -
    // 0 = 155, pen('b') = 215 + 50 - 15 = 250. Ink span [15, 355] ->
    // width 340, +720.
    let dir = TempDir::new("omml-box-space");
    let composed = compose(&dir, &paragraph(ZONE_SPACE));
    let math = &math_line(&composed).math[0];
    assert_eq!(math.atoms.len(), 3);
    atom(
        &composed.document,
        &math.atoms[0],
        "LiberationSerif-Italic",
        2,
        'a',
        12.0,
        720,
        0.0,
    );
    atom(
        &composed.document,
        &math.atoms[1],
        "LiberationSerif-Italic",
        1,
        ' ',
        12.0,
        877,
        0.0,
    );
    atom(
        &composed.document,
        &math.atoms[2],
        "LiberationSerif-Italic",
        3,
        'b',
        12.0,
        974,
        0.0,
    );
    assert_eq!(math.width_tw.get(), 374);
}
