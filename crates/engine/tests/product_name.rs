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

//! The product name in the emitted PDF (micro-task T14c, the
//! MantoConvertPdf rename): the Info-dict producer follows the
//! product name (I-07 Q4: "the product name and version") and the
//! ToUnicode CMap carries the product name too. Both are visible
//! bytes of every conversion, so the rename is pinned here.
//!
//! RED stage: runtime - the strings still say MantoConvertPdf.
//!
//! Hermetic by construction: the same fixture directory pattern of
//! the engine suite (probe font only, no system fonts).

#[path = "support/mod.rs"]
mod support;

use engine::{Engine, EngineOptions};

use support::{TempDir, font_config, write_docx, write_probe_font};

#[test]
fn the_pdf_names_the_product_mantoconvertpdf() {
    let dir = TempDir::new("t14c-product");
    write_probe_font(&dir);
    let docx = write_docx(&dir, "input.docx", &["Hello world"]);
    let options = EngineOptions {
        fonts: font_config(&dir),
    };
    let engine = Engine::new(&options).expect("the hermetic engine builds");

    let conversion = engine.convert(&docx).expect("the fixture converts");
    let pdf = &conversion.pdf;
    // I-07 Q4: the producer is the product name and version. The
    // product is MantoConvertPdf since the 12 Nov 2026 rename.
    let expected_producer = format!("Producer(MantoConvertPdf {}", env!("CARGO_PKG_VERSION"));
    assert!(
        pdf.windows(expected_producer.len())
            .any(|window| window == expected_producer.as_bytes()),
        "the Info dict must name the product: expected {expected_producer:?}"
    );
    assert!(
        !pdf.windows(b"Producer(MRP ".len())
            .any(|window| window == b"Producer(MRP "),
        "the old MRP producer must be gone"
    );
    // The ToUnicode CMap name carries the product name as well.
    assert!(
        pdf.windows(b"MantoConvertPdf-Identity-UCS".len())
            .any(|window| window == b"MantoConvertPdf-Identity-UCS"),
        "the CMap name must name the product"
    );
    assert!(
        !pdf.windows(b"MRP-Identity-UCS".len())
            .any(|window| window == b"MRP-Identity-UCS"),
        "the old MRP CMap name must be gone"
    );
}
