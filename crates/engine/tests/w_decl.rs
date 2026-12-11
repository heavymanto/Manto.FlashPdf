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

//! L1 end-to-end tests of the `/W` declaration law (L-WDECL, lotto
//! 20, verbale `TMP\g3\diag-c10\verbale.md` legge 4): the CIDFont
//! `/W` array must declare the NATURAL hmtx advance of every used
//! glyph - the same width the embedded subset program carries in its
//! own `hmtx` table, floored to the 1000-unit glyph space by the
//! T22g per-mille law.
//!
//! The defect (black-box evidence `step2g`: L4-131, TimesNewRomanPSMT
//! upem 2048 - /W 'T' = 541 vs hmtx 1251 units = 610, /W 'V' = 611
//! vs 1479 = 722): the walk notes the SHAPED advance of the glyph,
//! which on a `w:kern > 0` run carries the GPOS pair adjustment of
//! one particular occurrence (the measured deltas are exactly the
//! TNR kern pairs: T+a = -143, V+a = -227). First-write-wins then
//! poisons the entry for the whole document, so a later UNKERNED
//! occurrence of the same glyph meets a renderer (poppler) that
//! computes the word boxes from the wrong width - the phantom gap
//! splits the word in the text channel (23 G3 carriers, 128
//! intra-word splits, `step3f`).
//!
//! RED stage: runtime - the kerned fixture face notes the split
//! pair halves (460 units) into `/W`, the law expects the natural
//! 500.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf, write_probe_font};

/// The kerned twin of the probe face (the T12e fixture): pair
/// (A, V) = -80 font units, so a `w:kern > 0` run shapes both
/// glyphs at 460 units while their natural hmtx advance is 500.
fn kerned_spec() -> FaceSpec {
    FaceSpec {
        family: "ProbeKerned".to_string(),
        ..FaceSpec::probe()
    }
    .with_kern_pair('A', 'V', -80)
}

/// A fixture directory with the plain probe font and the kerned twin.
fn kerned_dir(tag: &str) -> TempDir {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    dir.write("ProbeKerned.ttf", &ttf(&kerned_spec()));
    dir
}

/// One paragraph of one kern-enabled run.
fn kerned_paragraph(text: &str) -> String {
    format!(
        r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="ProbeKerned" w:hAnsi="ProbeKerned"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:kern w:val="28"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
    )
}

/// The `/W` map of the single face of a one-paragraph document.
fn widths_of(tag: &str, body: &str) -> (std::collections::BTreeMap<u16, u16>, FaceSpec) {
    let dir = kerned_dir(tag);
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec::a4(&[]).with_extra_body(body)),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        composed.document.fonts.len(),
        1,
        "the fixture uses exactly one face"
    );
    (composed.document.fonts[0].widths.clone(), kerned_spec())
}

#[test]
fn the_w_declares_the_natural_advance_of_a_kerned_glyph() {
    // The kern pair (A, V) = -80 shapes both glyphs at 460 units
    // (the rustybuzz split halves); the /W must declare the natural
    // hmtx advance (500), the width the embedded subset program
    // carries - never the pair adjustment of this occurrence.
    let (widths, spec) = widths_of(
        "wdecl-kerned",
        &kerned_paragraph("AV"),
    );
    let a = glyph_id(&spec, 'A').expect("A is mapped");
    let v = glyph_id(&spec, 'V').expect("V is mapped");
    assert_eq!(
        widths.get(&a),
        Some(&500),
        "the /W of A is its natural hmtx advance, not the kerned 460"
    );
    assert_eq!(
        widths.get(&v),
        Some(&500),
        "the /W of V is its natural hmtx advance, not the kerned 460"
    );
}

#[test]
fn a_kerned_occurrence_does_not_poison_the_plain_later_one() {
    // The '(VR)' mechanism of L4-131: the first (kerned) occurrence
    // of a glyph must not poison its /W entry for the later plain
    // occurrence - first-write-wins over a kerned shaped advance is
    // exactly the phantom gap that splits words in the text channel.
    let body = concat!(
        r#"<w:p>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="ProbeKerned" w:hAnsi="ProbeKerned"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/><w:kern w:val="28"/></w:rPr>"#,
        r#"<w:t xml:space="preserve">AV</w:t></w:r>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="ProbeKerned" w:hAnsi="ProbeKerned"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
        r#"<w:t xml:space="preserve">V</w:t></w:r>"#,
        r#"</w:p>"#,
    );
    let (widths, spec) = widths_of("wdecl-poison", body);
    let v = glyph_id(&spec, 'V').expect("V is mapped");
    assert_eq!(
        widths.get(&v),
        Some(&500),
        "the plain V after the kerned pair keeps the natural /W"
    );
}
