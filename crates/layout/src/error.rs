// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layout error (I-06): the typed failure for incoherent
//! composition. Valid geometry never fails.

/// Failures of `paginate` (I-06): valid inputs never fail - the
/// error exists for composition assembled badly (a paragraph
/// citing a section that does not exist, a paragraph without
/// lines, a section without a usable text area), never as an
/// outcome of the calculation. No panic crosses the boundary.
#[non_exhaustive]
#[derive(Debug)]
pub enum LayoutError {
    /// The composed document is incoherent; the message says
    /// which part and why.
    InvalidDocument(String),
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LayoutError::InvalidDocument(message) => {
                write!(f, "invalid document: {message}")
            }
        }
    }
}

impl std::error::Error for LayoutError {}
