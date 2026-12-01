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

//! L1 tests of the deep-nesting tolerance (DOCX-NEW campaign, causa
//! 7 ANNIDAMENTO, law L-BIGSTACK - the L0-05 golden): LibreOffice
//! parses and RENDERS a 5000-level nested-table document (105 pages
//! of "Nested level N" text, `TMP\docx-new\passo0_c7_diagnosi.py`);
//! our scanner refused at element depth 257 (the 256 cap) and, with
//! the cap raised, the recursive walks overflow the default 8 MB
//! stack (the probe: `thread 'main' has overflowed its stack`).
//!
//! The law: the scan limit rises to 65536 elements (a sanity guard
//! only - the scanner is iterative), and the composition runs on a
//! dedicated big-stack thread (reserved, lazily committed), so the
//! recursive parse/compose/layout walks survive any real-world
//! nesting. The fixture nests 300 tables (element depth ~900, far
//! past the old cap); the real 5000-level document is the campaign
//! measure's business.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:styles xmlns:w="{}">"#,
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

/// `levels` tables nested one inside the next: each level's cell
/// carries a marker paragraph, the deepest one the text.
fn nested_tables(levels: usize) -> String {
    let mut xml = String::new();
    for _ in 0..levels {
        xml.push_str(
            r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="dxa"/></w:tblPr>"#,
        );
        xml.push_str(r#"<w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid>"#);
        xml.push_str(r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="5000" w:type="dxa"/></w:tcPr>"#);
    }
    xml.push_str(r#"<w:p><w:r><w:t>fondo</w:t></w:r></w:p>"#);
    for level in (0..levels).rev() {
        let _ = level;
        xml.push_str(r#"</w:tc></w:tr></w:tbl>"#);
    }
    xml
}

#[test]
fn deeply_nested_tables_compose() {
    // 300 nested tables (element depth ~900): the document parses
    // and composes - pages exist, no typed error, no stack
    // overflow. The honest reasons of the deep geometry (the
    // nested-table vocabulary) are the campaign's business, not
    // this law's.
    let dir = TempDir::new("deep-nesting");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles())
        .with_extra_body(&nested_tables(300));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine
        .compose(&docx)
        .expect("300 nested tables compose without a depth refusal");
    assert!(
        !composed.document.pages.is_empty(),
        "the deep document still produces pages"
    );
}
