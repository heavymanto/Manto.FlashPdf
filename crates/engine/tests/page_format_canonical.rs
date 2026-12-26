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

//! L1 tests of the canonical page format (task L-DIAG-196, stem
//! L2-049-scientifico-readme-for-supplementarytables1withgbnumbers).
//! Law measured on the LibreOffice golden master: a `w:pgSz` that
//! names a paper size within a small tolerance of A4 or Letter is
//! emitted at the canonical size. The L2-049 landscape declares
//! 16840 x 11900 tw; the reference page box is 16838 x 11906 tw
//! (841.8898 x 595.3039 pt, the A4 landscape). The census over the
//! G3 corpus: 43 landscape documents, every A4 variant lands on the
//! canonical box and the residue of the literal size is the only
//! difference. Visible behavior only: the page size of the composed
//! document.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// One plain probe paragraph of `text` at 11 pt.
fn paragraph(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text,
    )
}

/// A landscape section that declares the L2-049 literal size.
const LANDSCAPE_16840_11900: &str = concat!(
    r#"<w:sectPr><w:pgSz w:w="16840" w:h="11900" w:orient="landscape"/>"#,
    r#"<w:pgMar w:top="1800" w:right="1440" w:bottom="1800" w:left="1440""#,
    r#" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr>"#,
);

#[test]
fn a4_landscape_literal_size_composes_at_the_canonical_box() {
    // LibreOffice emits the A4 landscape at 16838 x 11906 tw
    // (841.8898 x 595.3039 pt), not the literal 16840 x 11900.
    let dir = TempDir::new("canonical-landscape");
    write_probe_font(&dir);
    let body = paragraph("Alpha beta");
    let spec = DocxSpec::a4(&[&body]).with_sectpr(LANDSCAPE_16840_11900);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = composed
        .document
        .pages
        .first()
        .expect("the fixture places a page");
    assert_eq!(
        (page.width_tw.get(), page.height_tw.get()),
        (16838, 11906),
        "the landscape A4 must take the canonical page box"
    );
}

/// The page box and the left end of a right-aligned word (margins of
/// 1000 tw) for a declared `w:pgSz`.
fn composed(width: i32, height: i32) -> (i32, i32, i32) {
    let dir = TempDir::new("paper-snap");
    write_probe_font(&dir);
    let body = paragraph("AB").replace("<w:p>", r#"<w:p><w:pPr><w:jc w:val="right"/></w:pPr>"#);
    let section = format!(
        concat!(
            r#"<w:sectPr><w:pgSz w:w="{}" w:h="{}"/><w:pgMar w:top="1000" w:right="1000""#,
            r#" w:bottom="1000" w:left="1000" w:header="0" w:footer="0" w:gutter="0"/></w:sectPr>"#,
        ),
        width, height,
    );
    let spec = DocxSpec::a4(&[&body]).with_sectpr(&section);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let page = &composed.document.pages[0];
    let line = page.lines.last().expect("the line");
    let x = line.runs[0].x_tw.get();
    (page.width_tw.get(), page.height_tw.get(), x)
}

#[test]
fn the_layout_uses_the_paper_side_too() {
    // L-PAPERSIDE (`sonda177.py`): the text of an 11899 tw page fills
    // the 11906 tw of an A4.
    let exact = composed(11906, 16838);
    assert_eq!(composed(11899, 16834), exact);
    assert_eq!(composed(11920, 16840), exact);
}

#[test]
fn every_side_goes_to_its_own_paper() {
    // `sonda177.py` and `sonda178.py`: the declared and the drawn sides.
    let cases = [
        ((11881, 16817), (11906, 16838)),
        ((11876, 16813), (11876, 16813)),
        ((11928, 16859), (11906, 16838)),
        ((11931, 16863), (11931, 16863)),
        ((11900, 16900), (11906, 16900)),
        ((12000, 16840), (12000, 16838)),
        ((12234, 15846), (12240, 15840)),
        ((12191, 15876), (12200, 15874)),
        ((8385, 11912), (8391, 11906)),
        // Two papers in reach: the order decides, not the distance.
        ((7920, 12960), (7937, 12983)),
        ((12216, 15864), (12240, 15840)),
    ];
    for ((width, height), expected) in cases {
        let page = composed(width, height);
        assert_eq!((page.0, page.1), expected, "{width} x {height}");
    }
}
