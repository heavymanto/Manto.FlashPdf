// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Read-only access to OOXML packages: the ZIP container of a `.docx`,
//! its `[Content_Types].xml` and its relationships (interface I-01).
//!
//! This crate opens the package, checks its minimal OPC structure,
//! lists parts with their content types, resolves relationships
//! (package-level and part-level), and gives read access to part
//! bytes — owned via [`Package::read_part`], streamed via
//! [`Package::open_stream`]. It does **not** parse XML semantically:
//! that is `docx-model`'s job (I-02). It never repairs broken
//! packages: every failure is a typed [`PkgError`], never a panic.
//!
//! Guarantees (I-01):
//! - [`Package`] is immutable after opening and `Send + Sync`: parts
//!   can be read concurrently from many threads.
//! - No cache: [`Package::read_part`] returns owned bytes to the
//!   caller.
//! - Part names are canonical: `/` as separator, no leading `/`.
//! - Internal relationship targets are validated at opening; external
//!   targets are kept raw and never fetched.
//! - Anti zip-bomb limits ([`PackageOptions`]) are enforced both on
//!   declared sizes at opening and on the bytes actually served.

mod content_types;
mod error;
mod options;
mod package;
mod relationships;
mod xml;

pub use error::PkgError;
pub use options::PackageOptions;
pub use package::{Package, PartInfo, PartStream};
pub use relationships::{RelKind, Relationship, TargetMode};
