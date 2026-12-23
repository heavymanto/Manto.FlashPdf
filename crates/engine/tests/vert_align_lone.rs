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

//! L1 tests of the lone-superscript box law (task T12d-lone, evidence
//! `TMP\l-ssim-141-098\verbale-giro2.md`): a line whose vertAlign run
//! is its only determinant takes the box of the NOMINAL body size, not
//! of the reduced one (0,58x). The golden master spaces the lone
//! superscript line 2x the nominal pitch (20 sup 11,39/11,71 pt); the
//! twin beside body text is unchanged (the box law is invisible there).
//!
//! The RED reads the public output (I-06 `Page::lines[i].baseline_tw`
//! after compose + paginate), never the intermediate metrics.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

const RPR: &str = r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#;

/// Three body paragraphs; the middle one is a single line holding a
/// superscript run (the lone-superscript shape of the golden).
fn lone_body() -> String {
    format!(
        r#"<w:p><w:r>{RPR}<w:t>aa</w:t></w:r></w:p><w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:vertAlign w:val="superscript"/></w:rPr><w:t>n</w:t></w:r></w:p><w:p><w:r>{RPR}<w:t>cc</w:t></w:r></w:p>"#
    )
}

fn engine(dir: &TempDir) -> Engine {
    let options = EngineOptions {
        fonts: font_config(dir),
    };
    Engine::new(&options).expect("the hermetic engine builds")
}

fn baselines_pt(body: &str, tag: &str) -> Vec<f64> {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[]).with_extra_body(body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = engine(&dir).compose(&docx).expect("the fixture composes");
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| f64::from(line.baseline_tw.get()) / 20.0)
        .collect()
}

fn plain_body() -> String {
    format!(
        r#"<w:p><w:r>{RPR}<w:t>aa</w:t></w:r></w:p><w:p><w:r>{RPR}<w:t>n</w:t></w:r></w:p><w:p><w:r>{RPR}<w:t>cc</w:t></w:r></w:p>"#
    )
}

#[test]
fn a_lone_superscript_line_keeps_the_nominal_box() {
    // The plain twin (same three paragraphs, no vertAlign) fixes the
    // nominal pitch of the body box. The lone superscript line must
    // advance baseline-to-baseline like the nominal box, not like the
    // reduced 0,58x box: the golden spaces it at twice the nominal
    // pitch, so the superscript step is strictly larger than the
    // plain step and the step out of it stays at the nominal pitch.
    let plain = baselines_pt(&plain_body(), "lone-plain");
    let lone = baselines_pt(&lone_body(), "lone-sup");
    assert_eq!(lone.len(), 3, "three single lines");
    let plain_step = plain[1] - plain[0];
    let lone_step_in = lone[1] - lone[0];
    let lone_step_out = lone[2] - lone[1];
    assert!(
        (lone_step_in - plain_step).abs() < 1e-9,
        "the lone superscript line holds the nominal box: step in {lone_step_in} vs plain {plain_step}"
    );
    assert!(
        (lone_step_out - plain[2] + plain[1]).abs() < 1e-9,
        "the step out of the lone superscript line keeps the nominal box"
    );
}
