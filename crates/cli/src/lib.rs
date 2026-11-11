// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MRP command line library (task T12; thin over `engine` since
//! T13, I-08 Q5): the composition modules live in the engine crate
//! now, re-exported here so the L1 suites keep their paths, and the
//! file-level entry point builds one engine per call - the
//! single-document CLI converts one file, exactly like the T12
//! walk did. The multi-file surface (batch, flags, JSON report) is
//! the T14 CLI.
//!
//! The binary (`src/main.rs`) is a thin wrapper over [`convert`].

pub use engine::{align, compose};

/// The conversion failure of the file-level entry point: the
/// engine error, under its historical CLI name.
pub use engine::EngineError as ConvertError;

use std::path::Path;

/// Converts one `.docx` package to PDF bytes: the whole pipeline
/// (package, model, styles, fonts, shaping, breaking, pagination,
/// placement, rendering) through one engine built with the
/// production defaults. The same file converts to the same bytes
/// (I-07 determinism, migration gate of I-08 Q11).
pub fn convert(docx: &Path) -> Result<Vec<u8>, ConvertError> {
    let engine = engine::Engine::new(&engine::EngineOptions::default())?;
    Ok(engine.convert(docx)?.pdf)
}
