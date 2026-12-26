// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not,
// see <https://www.gnu.org/licenses/>.

//! L1 tests of the simulated styles (law L-SYNTHSTYLE, R-10): the run
//! asks for a bold or an italic its family does not have.

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::SyntheticStyle;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn face(subfamily: &str) -> Vec<u8> {
    ttf(&FaceSpec {
        subfamily: subfamily.to_string(),
        ..FaceSpec::probe()
    })
}

/// The simulated style (bold, italic) of each run of one paragraph.
fn styles(dir: &TempDir, runs: &[&str]) -> Vec<(bool, bool)> {
    let runs: String = runs
        .iter()
        .map(|rpr| format!(r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>{rpr}</w:rPr><w:t>ab</w:t></w:r>"#))
        .collect();
    let spec = DocxSpec::a4(&[]).with_extra_body(&format!("<w:p>{runs}</w:p>"));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    let document = engine
        .compose(&docx)
        .expect("the fixture composes")
        .document;
    document.pages[0].lines[0]
        .runs
        .iter()
        .map(|run| {
            let SyntheticStyle { bold, italic } = document.fonts[run.font].synthetic;
            (bold, italic)
        })
        .collect()
}

#[test]
fn a_missing_style_is_simulated() {
    let dir = TempDir::new("synth-missing");
    dir.write("Probe.ttf", &face("Regular"));
    assert_eq!(
        styles(&dir, &["", "<w:b/>", "<w:i/>", "<w:b/><w:i/>"]),
        [(false, false), (true, false), (false, true), (true, true)]
    );
}

#[test]
fn a_real_style_is_not_simulated() {
    let dir = TempDir::new("synth-real");
    dir.write("Probe.ttf", &face("Regular"));
    dir.write("ProbeBold.ttf", &face("Bold"));
    assert_eq!(
        styles(&dir, &["<w:b/>", "<w:b/><w:i/>"]),
        [(false, false), (false, true)]
    );
}

#[test]
fn a_heavy_face_is_bold_enough() {
    // A weight of 600, the one of Segoe UI Semibold.
    let dir = TempDir::new("synth-heavy");
    let mut bytes = face("Regular");
    let tables = usize::from(u16::from_be_bytes([bytes[4], bytes[5]]));
    let record = (0..tables)
        .map(|table| 12 + 16 * table)
        .find(|&at| &bytes[at..at + 4] == b"OS/2")
        .expect("an OS/2 table");
    let offset = u32::from_be_bytes(bytes[record + 8..record + 12].try_into().unwrap()) as usize;
    bytes[offset + 4..offset + 6].copy_from_slice(&600u16.to_be_bytes());
    dir.write("Probe.ttf", &bytes);
    assert_eq!(styles(&dir, &["<w:b/>"]), [(false, false)]);
}
