// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MRP composition library (task T12): the production pipeline that
//! turns a `.docx` package into PDF bytes - the same walk the T10/T11
//! gates froze (package, model, styles, fonts, shaping, breaking,
//! pagination) plus the T12 placement side: the `w:jc` law, the
//! glyph-to-Unicode map from the shaper clusters, the metadata and
//! the `pdf-out` render document.
//!
//! The binary (`src/main.rs`) is a thin wrapper over [`convert`].

pub mod align;
pub mod compose;

pub use compose::{ConvertError, convert};
