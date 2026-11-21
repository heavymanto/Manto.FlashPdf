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
