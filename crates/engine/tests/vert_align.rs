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

//! L1 tests of the vertAlign rendering law (task T12d, ratified 12
//! Nov 2026): superscript/subscript runs render at a reduced body
//! size on a shifted baseline, in `engine::compose` before the
//! shaping (glyphs and widths at the reduced size, I-08 unchanged).
//!
//! The law (evidence `TMP\t12d\passo0\`, black-box probes on the
//! golden master and fresh LibreOffice conversions, no LO source
//! read): with `s` the resolved size of the run and
//! `va = round0.1(0.58 * s)`,
//!
//! - superscript: size `va`, baseline raised by
//!   `round0.1((hhea asc + gap)_em * (s - va))` pt;
//! - subscript: size `va`, baseline lowered by
//!   `round0.1(|hhea desc|_em * (s - va))` pt;
//!
//! both on the hhea metrics of the run's face. The reduced run
//! aligns its top (superscript) or bottom (subscript) with the body
//! run's, so it never dominates the line box: R-02/R-04 line
//! metrics are untouched.
//!
//! Frozen points below are measured points where the law and the
//! reference agree exactly: ref sci-03 (+4.400/-1.000 at Cambria 11)
//! and the probe5 curve at 26 pt on both faces. The Cambria 9 pt row
//! pins the law (3.6) against the reference's 3.7 - the declared
//! +/-0.1 pt wobble lacuna (bozza section 5).
//!
//! RED stage: compile-time (`engine::compose::vert_align_run`,
//! `PlacedRun::baseline_offset_tw`).

mod support;

use docx_model::VertAlign;
use engine::compose::vert_align_run;
use engine::{Engine, EngineOptions, FallbackDecision};
use fonts::VMetrics;

use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

// (units per em, hhea ascender, descender, line gap) of the two
// bench faces (TMP/t11 metrics; the Windows cambria.ttc parse is
// unreliable, the bench value is authoritative).
const CAMBRIA: (u16, i16, i16, i16) = (2048, 1946, -455, 0);
const CALIBRI: (u16, i16, i16, i16) = (2048, 1536, -512, 452);

fn metrics(face: (u16, i16, i16, i16)) -> VMetrics {
    VMetrics {
        ascender: face.1,
        descender: face.2,
        line_gap: face.3,
    }
}

/// One frozen point of the law.
struct FrozenPoint {
    face: (u16, i16, i16, i16),
    /// Body size in pt.
    size: f64,
    kind: VertAlign,
    /// Expected reduced size.
    want_size: f64,
    /// Expected baseline offset in twips.
    want_offset: i32,
}

#[rustfmt::skip]
const FROZEN: [FrozenPoint; 8] = [
    // ref sci-03, Cambria 11: +4.400 / -1.000 pt measured exactly.
    FrozenPoint { face: CAMBRIA, size: 11.0, kind: VertAlign::Superscript, want_size: 6.4, want_offset: 88 },
    FrozenPoint { face: CAMBRIA, size: 11.0, kind: VertAlign::Subscript, want_size: 6.4, want_offset: -20 },
    // probe5 curve, Cambria 26: raise 10.4 / drop 2.4 pt measured.
    FrozenPoint { face: CAMBRIA, size: 26.0, kind: VertAlign::Superscript, want_size: 15.1, want_offset: 208 },
    FrozenPoint { face: CAMBRIA, size: 26.0, kind: VertAlign::Subscript, want_size: 15.1, want_offset: -48 },
    // probe5 curve, Calibri 26: raise 10.6 / drop 2.7 pt measured.
    FrozenPoint { face: CALIBRI, size: 26.0, kind: VertAlign::Superscript, want_size: 15.1, want_offset: 212 },
    FrozenPoint { face: CALIBRI, size: 26.0, kind: VertAlign::Subscript, want_size: 15.1, want_offset: -54 },
    // probe5, Calibri 11 subscript: drop 1.2 pt measured.
    FrozenPoint { face: CALIBRI, size: 11.0, kind: VertAlign::Subscript, want_size: 6.4, want_offset: -24 },
    // The 0.1 pt grid: 0.58 * 9 = 5.22 -> 5.2; the law pins 3.6
    // where the reference emits 3.7 (declared wobble lacuna).
    FrozenPoint { face: CAMBRIA, size: 9.0, kind: VertAlign::Superscript, want_size: 5.2, want_offset: 72 },
];

#[test]
fn the_law_reproduces_the_frozen_points() {
    for point in &FROZEN {
        let placement = vert_align_run(point.size, metrics(point.face), point.face.0, point.kind);
        assert!(
            (placement.size_pt - point.want_size).abs() < 1e-9,
            "reduced size at {} pt ({:?}, face {:?}): got {}, want {}",
            point.size,
            point.kind,
            point.face,
            placement.size_pt,
            point.want_size
        );
        assert_eq!(
            placement.baseline_offset_tw, point.want_offset,
            "baseline offset at {} pt ({:?}, face {:?})",
            point.size, point.kind, point.face
        );
    }
}

#[test]
fn the_offset_lives_on_the_tenth_of_a_point_grid() {
    // 0.58 * 7 = 4.06 -> 4.1; delta 2.9; Cambria ascent 0.950195 em:
    // 2.7556 -> 2.8 pt = 56 twips; descent 0.222168 em: 0.6443 ->
    // 0.6 pt = 12 twips.
    let super_run = vert_align_run(7.0, metrics(CAMBRIA), CAMBRIA.0, VertAlign::Superscript);
    assert!((super_run.size_pt - 4.1).abs() < 1e-9);
    assert_eq!(super_run.baseline_offset_tw, 56);
    let sub_run = vert_align_run(7.0, metrics(CAMBRIA), CAMBRIA.0, VertAlign::Subscript);
    assert_eq!(sub_run.baseline_offset_tw, -12);
}

// ------------------------------------------------------------ end to end

/// The run properties every fixture run carries: the probe face at
/// 11 pt (`w:sz` in half points).
const RPR: &str = r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#;

/// `qq [super n] rr`: the corpus shape of a superscript run. The
/// vertAlign text is a letter because the probe face maps letters
/// and the space, not digits.
fn super_body() -> String {
    format!(
        r#"<w:p><w:r>{RPR}<w:t xml:space="preserve">qq </w:t></w:r><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:vertAlign w:val="superscript"/></w:rPr><w:t>n</w:t></w:r><w:r>{RPR}<w:t xml:space="preserve"> rr</w:t></w:r></w:p>"#
    )
}

/// `qq [sub n] rr`: the corpus shape of a subscript run.
fn sub_body() -> String {
    format!(
        r#"<w:p><w:r>{RPR}<w:t xml:space="preserve">qq </w:t></w:r><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:vertAlign w:val="subscript"/></w:rPr><w:t>n</w:t></w:r><w:r>{RPR}<w:t xml:space="preserve"> rr</w:t></w:r></w:p>"#
    )
}

/// The plain twin of the vertAlign fixtures: same text, same three
/// runs, no `w:vertAlign`.
fn plain_body() -> String {
    format!(
        r#"<w:p><w:r>{RPR}<w:t xml:space="preserve">qq </w:t></w:r><w:r>{RPR}<w:t>n</w:t></w:r><w:r>{RPR}<w:t xml:space="preserve"> rr</w:t></w:r></w:p>"#
    )
}

fn fixture(tag: &str, body: &str) -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[]).with_extra_body(body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    (dir, docx)
}

fn engine(dir: &TempDir) -> Engine {
    let options = EngineOptions {
        fonts: font_config(dir),
    };
    Engine::new(&options).expect("the hermetic engine builds")
}

#[test]
fn a_superscript_run_composes_reduced_and_raised() {
    let (dir, docx) = fixture("super", &super_body());
    let engine = engine(&dir);

    let composed = engine.compose(&docx).expect("the fixture composes");
    let runs = &composed.document.pages[0].lines[0].runs;
    assert_eq!(runs.len(), 3, "three runs: body, superscript, body");
    // The probe face (upem 1000, hhea 800/-200/0) at 11 pt:
    // va = 6.4, raise = round0.1(0.8 * 4.6) = 3.7 pt = 74 twips.
    assert!(
        (runs[1].size_pt - 6.4).abs() < 1e-9,
        "the superscript run carries the reduced size, got {}",
        runs[1].size_pt
    );
    assert_eq!(
        runs[1].baseline_offset_tw.get(),
        74,
        "the superscript baseline rises by 3.7 pt"
    );
    // The glyph is measured at the reduced size: the probe advance
    // is 500 units = half an em, 3.2 pt at 6.4 pt (5.5 at 11).
    assert!(
        (runs[1].glyphs[0].advance_pt - 3.2).abs() < 1e-9,
        "the width shrinks with the size, got {}",
        runs[1].glyphs[0].advance_pt
    );
    // The body runs stay untouched.
    for index in [0, 2] {
        assert!((runs[index].size_pt - 11.0).abs() < 1e-9);
        assert_eq!(runs[index].baseline_offset_tw.get(), 0);
    }
}

#[test]
fn a_subscript_run_composes_reduced_and_dropped() {
    let (dir, docx) = fixture("sub", &sub_body());
    let engine = engine(&dir);

    let composed = engine.compose(&docx).expect("the fixture composes");
    let runs = &composed.document.pages[0].lines[0].runs;
    // Drop = round0.1(0.2 * 4.6) = 0.9 pt = 18 twips below.
    assert!((runs[1].size_pt - 6.4).abs() < 1e-9);
    assert_eq!(runs[1].baseline_offset_tw.get(), -18);
}

#[test]
fn a_vertalign_run_does_not_change_the_line_box() {
    // The law aligns tops and bottoms with the body run, so the
    // reduced run never dominates the line box: the pagination of
    // the vertAlign fixture and of its plain twin must be identical
    // (R-02/R-04 untouched, ratified with the law).
    let (plain_dir, plain_docx) = fixture("twin-plain", &plain_body());
    let (va_dir, va_docx) = fixture("twin-va", &super_body());
    let plain = engine(&plain_dir)
        .compose(&plain_docx)
        .expect("plain composes");
    let va = engine(&va_dir).compose(&va_docx).expect("va composes");

    assert_eq!(
        plain.document.pages.len(),
        va.document.pages.len(),
        "same page count"
    );
    for (plain_page, va_page) in plain.document.pages.iter().zip(&va.document.pages) {
        assert_eq!(plain_page.lines.len(), va_page.lines.len());
        for (plain_line, va_line) in plain_page.lines.iter().zip(&va_page.lines) {
            assert_eq!(
                plain_line.baseline_tw.get(),
                va_line.baseline_tw.get(),
                "the vertAlign run must not move the baselines"
            );
        }
    }
}

#[test]
fn a_vertalign_document_stays_a_convert_decision() {
    // I-02 amendment (ratified with the law): vertAlign is modeled
    // end to end, so it is not an unsupported feature anymore and
    // cannot recommend the fallback.
    let (dir, docx) = fixture("decision", &super_body());
    let engine = engine(&dir);

    let conversion = engine.convert(&docx).expect("the fixture converts");
    assert_eq!(
        conversion.decision,
        FallbackDecision::Convert,
        "a vertAlign document converts without fallback"
    );
}
