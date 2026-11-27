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

//! T31a RED — the product layout law (ADR-0018): a font shipped in
//! the `fonts\` directory next to the executable is part of the
//! cascade on a machine where it is not installed. The law is proved
//! end-to-end with a synthetic bundle-only family (a real
//! not-installed font), so the test is hermetic on every machine.

#[path = "../../engine/tests/support/mod.rs"]
mod support;

use std::path::PathBuf;
use std::process::Command;

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, ttf};

/// The product layout: a copied CLI exe plus `fonts\BundleOnly.ttf`.
/// The document's only run requests the bundle-only family; without
/// the exe-relative bundle the family is absent from every source
/// and the text renders from the LastResort face — the PDF then does
/// not carry the family name. With the bundle it does.
#[test]
fn a_bundle_font_next_to_the_exe_is_in_the_cascade() {
    let prod = TempDir::new("prod-layout");
    let exe = prod.path().join("MantoConvertPdf-CLI.exe");
    std::fs::copy(
        PathBuf::from(env!("CARGO_BIN_EXE_MantoConvertPdf-CLI")),
        &exe,
    )
    .expect("copy the product exe");
    std::fs::create_dir(prod.path().join("fonts")).expect("the fonts dir");
    let mut spec = FaceSpec::probe();
    spec.family = "BundleOnly".to_string();
    prod.write("fonts/BundleOnly.ttf", &ttf(&spec));

    let dir = TempDir::new("prod-doc");
    let docx = dir.write(
        "bundle.docx",
        &docx_bytes(
            &DocxSpec::a4(&[]).with_extra_body(
                r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="BundleOnly" w:hAnsi="BundleOnly"/><w:sz w:val="22"/></w:rPr><w:t>bundle</w:t></w:r></w:p>"#,
            ),
        ),
    );
    let out = dir.path().join("bundle.pdf");
    let status = Command::new(&exe)
        .arg(&docx)
        .arg(&out)
        .status()
        .expect("run the product exe");
    assert!(status.success(), "the product exe converts the document");

    let pdf = std::fs::read(&out).expect("the pdf exists");
    assert!(
        pdf.windows(b"BundleOnly".len()).any(|w| w == b"BundleOnly"),
        "the bundle-only family must render from the exe-relative bundle"
    );
}
