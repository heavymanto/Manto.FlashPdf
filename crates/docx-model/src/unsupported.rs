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

//! The unsupported/skipped reports (I-02 principles 2 and 3): what
//! the model does not handle is explicit, never hidden, and never
//! an error. The engine merges these contributions with its own to
//! decide the fallback (decision 7: single source of truth).

/// A WordprocessingML feature that is not handled end-to-end (I-02).
/// The enum grows with the roadmap: `Other` carries the raw element
/// or attribute name for anything outside the known vocabulary.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Feature {
    /// Sections with more than one text column.
    MultiColumn,
    /// Images anchored to the page (not inline).
    AnchoredImage,
    /// Text boxes.
    TextBox,
    /// Dynamic fields (PAGE, TOC, ...).
    Field,
    /// Footnotes.
    Footnote,
    /// Endnotes.
    Endnote,
    /// Comments.
    Comment,
    /// Table layout not available yet (double threshold: structure
    /// is parsed, rendering is not - decision 2).
    Table,
    /// List numbering rendering not available yet (double
    /// threshold - decision 9).
    Numbering,
    /// An OMML construct outside the minimum perimeter (T27, R-16
    /// Q1/Q3): the `m:` element name, the `Other` pattern. The
    /// parser records the names on the zone; the engine walk owns
    /// the reason at the host paragraph, once per kind - the
    /// fallback statistic distinguishes math from the rest.
    Math(String),
    /// Anything outside the known vocabulary, raw name preserved.
    Other(String),
}

/// The pipeline stage that found the unsupported feature (I-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Stage {
    /// Found while parsing the package.
    Parser,
    /// Found while laying out the document.
    Layout,
    /// Found by the engine itself.
    Engine,
}

/// One unsupported feature with its provenance (I-02): the single
/// source of truth for the fallback decision, contributed by every
/// stage.
#[derive(Debug, Clone, PartialEq)]
pub struct UnsupportedFeature {
    /// What is not handled.
    pub feature: Feature,
    /// Who found it.
    pub stage: Stage,
    /// Approximate location in the document (e.g. "section 1",
    /// "body[3]").
    pub location: String,
}

/// One benign allowlisted element skipped by the parser, with its
/// count (I-02 decision 8): transparency for the report, not an
/// error and not unsupported.
#[derive(Debug, Clone, PartialEq)]
pub struct SkippedElement {
    /// Element name, e.g. `w:proofErr`.
    pub element: String,
    /// How many times it was skipped.
    pub count: usize,
}
