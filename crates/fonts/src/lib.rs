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
mod context;
mod embedded;
mod index;
mod store;
mod types;

pub use config::{FontStoreConfig, bundle_dir_under, default_bundle_dir};
pub use context::{
    ContextGuard, DocumentFontContext, FontClass, FontPitchKind, set_document_context,
};
pub use embedded::{EmbeddedFont, deobfuscate_odttf, embedded_face};
pub use store::FontStore;
pub use types::{
    ClassResolution, FaceInfo, FontError, FontFace, FontMetrics, FontNote, FontOrigin, FontReport,
    FontResolution, FontStoreError, FontStyle, GlyphContours, GlyphInk, MissingFonts, PostMetrics,
    ResolvedFamily, SelectedFont, Substitution, VMetrics, WinMetrics,
};
