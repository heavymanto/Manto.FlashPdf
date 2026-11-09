// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Errors of the model layer (I-02). A valid-but-unsupported
//! document is **never** an error here: it is an
//! [`UnsupportedFeature`](crate::UnsupportedFeature) in the
//! document; errors mean the input is broken beyond parsing.

use std::fmt;

use ooxml_pkg::PkgError;

/// Failure of the parsing/model stage (I-02).
#[derive(Debug)]
#[non_exhaustive]
pub enum ModelError {
    /// Failure of the package layer.
    Package(PkgError),
    /// Malformed XML or broken encoding in a part.
    XmlInvalid {
        /// Canonical name of the offending part.
        part: String,
        /// Approximate byte position of the failure.
        position: usize,
    },
    /// The part could not be decoded as text.
    Encoding(String),
    /// Block nesting beyond the configured limit: the file is valid
    /// but over threshold - the engine decides the fallback
    /// (§13.2-5). Never a stack overflow.
    NestingTooDeep {
        location: String,
        depth: usize,
        limit: usize,
    },
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelError::Package(err) => write!(f, "package error: {err}"),
            ModelError::XmlInvalid { part, position } => {
                write!(f, "invalid XML in part '{part}' at byte {position}")
            }
            ModelError::Encoding(detail) => write!(f, "encoding error: {detail}"),
            ModelError::NestingTooDeep {
                location,
                depth,
                limit,
            } => write!(
                f,
                "nesting too deep at {location}: depth {depth} exceeds the limit of {limit}"
            ),
        }
    }
}

impl std::error::Error for ModelError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ModelError::Package(err) => Some(err),
            _ => None,
        }
    }
}

impl From<PkgError> for ModelError {
    fn from(err: PkgError) -> Self {
        ModelError::Package(err)
    }
}
