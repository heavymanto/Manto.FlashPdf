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

//! Typed errors of the package layer (I-01).

use std::fmt;

use zip::result::ZipError;

/// Failure of a package operation (I-01). No panic crosses the crate
/// boundary: every failure is a typed value.
///
/// [`PkgError::NotAZip`] covers both a bad magic (the bytes are not a
/// ZIP at all) and a structurally broken archive (e.g. a truncated
/// central directory): the ZIP layer reports both as
/// `InvalidArchive` and this crate does not distinguish or repair.
#[derive(Debug)]
#[non_exhaustive]
pub enum PkgError {
    /// The bytes are not a ZIP archive (bad magic or broken structure).
    NotAZip,
    /// `[Content_Types].xml` is not in the package.
    ContentTypesMissing,
    /// `[Content_Types].xml` is present but unreadable or incoherent
    /// with the parts (message describes the specific problem).
    ContentTypesInvalid(String),
    /// A relationships part (`.rels`) is present but unreadable or
    /// malformed (message names the part). Proposed by ADR-0004.
    RelsInvalid(String),
    /// No part with this canonical name.
    PartMissing { name: String },
    /// An internal relationship points to a part that is not in the
    /// package.
    RelationshipBroken { id: String, target: String },
    /// Too many parts (anti zip bomb, measure 1).
    TooManyParts { count: usize, limit: usize },
    /// A single part declares more than the allowed uncompressed size
    /// (anti zip bomb, measure 2).
    PartTooLarge { name: String, size: u64, limit: u64 },
    /// The declared uncompressed total exceeds the limit (anti zip
    /// bomb, measure 3).
    TotalTooLarge { total: u64, limit: u64 },
    /// The ZIP container is encrypted.
    Encrypted,
    /// Unknown compression method.
    UnsupportedCompression(String),
    /// I/O failure.
    Io(std::io::Error),
}

impl fmt::Display for PkgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PkgError::NotAZip => {
                write!(f, "not a ZIP archive (bad magic or broken structure)")
            }
            PkgError::ContentTypesMissing => {
                write!(f, "[Content_Types].xml is missing from the package")
            }
            PkgError::ContentTypesInvalid(msg) => {
                write!(f, "invalid [Content_Types].xml: {msg}")
            }
            PkgError::RelsInvalid(msg) => {
                write!(f, "invalid relationships: {msg}")
            }
            PkgError::PartMissing { name } => {
                write!(f, "part '{name}' not found in the package")
            }
            PkgError::RelationshipBroken { id, target } => write!(
                f,
                "relationship '{id}' points to '{target}', which is not a part of the package"
            ),
            PkgError::TooManyParts { count, limit } => {
                write!(f, "package has {count} parts (limit: {limit})")
            }
            PkgError::PartTooLarge { name, size, limit } => write!(
                f,
                "part '{name}' declares {size} uncompressed bytes (limit: {limit})"
            ),
            PkgError::TotalTooLarge { total, limit } => write!(
                f,
                "package declares {total} uncompressed bytes in total (limit: {limit})"
            ),
            PkgError::Encrypted => {
                write!(f, "the package is encrypted (password-protected ZIP)")
            }
            PkgError::UnsupportedCompression(method) => {
                write!(f, "unsupported compression method: {method}")
            }
            PkgError::Io(err) => write!(f, "i/o error: {err}"),
        }
    }
}

impl std::error::Error for PkgError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PkgError::Io(err) => Some(err),
            _ => None,
        }
    }
}

/// Map a failure of the ZIP layer onto the typed contract. The ZIP
/// layer only sees the container, so every `InvalidArchive` becomes
/// [`PkgError::NotAZip`]; encrypted entries and unsupported
/// compression methods surface as their dedicated variants.
pub(crate) fn map_zip_error(err: ZipError) -> PkgError {
    match err {
        ZipError::Io(err) => PkgError::Io(err),
        ZipError::InvalidArchive(_) => PkgError::NotAZip,
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => PkgError::Encrypted,
        ZipError::UnsupportedArchive(msg) => PkgError::UnsupportedCompression(msg.to_string()),
        ZipError::FileNotFound => PkgError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "zip entry not found (index inconsistency)",
        )),
        ZipError::InvalidPassword => PkgError::Encrypted,
        // `ZipError` is non-exhaustive: an unknown future variant is
        // surfaced as an i/o error rather than swallowed.
        _ => PkgError::Io(std::io::Error::other(err.to_string())),
    }
}
