// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The typed error of the style resolution (I-03). A valid document
//! is never refused: these are only for parts that cannot be read
//! (package layer) or XML that cannot be parsed. Sick-but-valid
//! styles (cycles, broken references, duplicates) are notes in the
//! [`StyleReport`](crate::StyleReport), never errors.

use ooxml_pkg::PkgError;

/// Everything that can stop `Styles::from_package` (I-03).
#[derive(Debug)]
#[non_exhaustive]
pub enum StylesError {
    /// A part could not be read through the package layer (I-01
    /// reuse).
    Package(PkgError),
    /// `word/styles.xml` or the theme part is malformed or
    /// truncated, with the byte position where parsing stopped.
    XmlInvalid { part: String, position: usize },
    /// A part is not valid UTF-8 (Word writes UTF-8 or UTF-16 with
    /// a declaration; anything else is broken).
    Encoding(String),
}

impl std::error::Error for StylesError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StylesError::Package(error) => Some(error),
            _ => None,
        }
    }
}

impl std::fmt::Display for StylesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StylesError::Package(error) => write!(f, "package error: {error}"),
            StylesError::XmlInvalid { part, position } => {
                write!(f, "malformed XML in {part} at byte {position}")
            }
            StylesError::Encoding(detail) => write!(f, "invalid encoding: {detail}"),
        }
    }
}

impl From<PkgError> for StylesError {
    fn from(error: PkgError) -> Self {
        StylesError::Package(error)
    }
}
