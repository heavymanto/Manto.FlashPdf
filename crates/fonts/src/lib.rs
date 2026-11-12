// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Font discovery, resolution, substitution and metrics (T09).
//!
//! The store translates the family names produced by the style
//! cascade (I-03) into resolved font files: it indexes the sources of
//! the R-10 cascade (configured directories, system fonts, OFL
//! bundle) reading each face identity from the font name table,
//! applies the 5-row metric-compatible substitution table when a
//! family is absent everywhere, and falls back to a deterministic
//! LastResort face so the rendering never stops.
//!
//! - Built once by [`FontStore::open`], immutable index, `Send + Sync`.
//! - [`FontStore::resolve`] and [`FontStore::select`] never fail: the
//!   worst outcome is LastResort plus a note in [`FontStore::report`].
//! - [`FontStore::require`] is the strict channel: it fails listing
//!   every family that fell back to LastResort.
//! - [`FontStore::load`] is the only I/O after `open`, stateless.
//!
//! Metrics are exposed in font units (fractions of em); converting
//! them to points is the layout's job (R-06 par. 4.7), so this crate
//! does not depend on `mantoconvert-units`.

mod config;
mod index;
mod store;
mod types;

pub use config::FontStoreConfig;
pub use store::FontStore;
pub use types::{
    FaceInfo, FontError, FontFace, FontMetrics, FontNote, FontOrigin, FontReport, FontResolution,
    FontStoreError, FontStyle, MissingFonts, PostMetrics, ResolvedFamily, SelectedFont,
    Substitution, VMetrics, WinMetrics,
};
