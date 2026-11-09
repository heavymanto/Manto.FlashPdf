// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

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
    /// Superscript/subscript rendering comes in a later phase.
    VertAlign,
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
