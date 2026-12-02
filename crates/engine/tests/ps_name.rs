// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L1 test of the PostScript name law at the composition site (DOCX-NEW
//! campaign, causa 14 L-PSNAME): the `RenderFont` entry — the name the
//! embedded font carries in the PDF — is the face's REAL PostScript
//! name (nameID 6), not the constructed family/subfamily pair. The
//! probe face has family "Probe", subfamily "Regular": the support
//! builder writes its nameID 6 as "Probe-Regular", while the old
//! construction dropped the plain subfamily and produced "Probe".
//! LibreOffice emits the real names (`TimesNewRomanPSMT`, `SymbolMT`…)
//! and the M3_font channel of the campaign compares them - the
//! near-B documents' ceiling.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

#[test]
fn the_embedded_font_name_is_the_face_postscript_name() {
    let dir = TempDir::new("ps-name");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[r#"<w:p><w:r><w:t>text</w:t></w:r></w:p>"#])
        .with_styles(&format!(
            concat!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
                r#"<w:styles xmlns:w="{}">"#,
                r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
                r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
                r#"<w:sz w:val="22"/></w:rPr></w:rPrDefault>"#,
                r#"</w:styles>"#,
            ),
            support::W_NS
        ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        composed.document.fonts[0].name, "Probe-Regular",
        "the embedded name is the face's nameID 6, not the construction"
    );
}
