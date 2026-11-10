// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The frozen expected classes of the T10 L3 corpus gate (R-14):
//! which paragraphs of each document the channel cannot compare,
//! and which comparable paragraphs break differently from the
//! golden, with the reason. The gate asserts the exact equality of
//! the measured and these frozen sets, both directions: a paragraph
//! that starts or stops diverging fails the gate, so no regression
//! and no improvement passes silently (Sacra 5).
//!
//! Frozen once from the first full run of
//! `crates/shaping/tests/corpus_lines.rs`; regenerating is a
//! deliberate act justified in the TDD report, and every reason
//! must match the structural flags the report carries.

/// The expected classes of one document.
pub struct ExpectedDoc {
    pub tier: &'static str,
    pub id: &'static str,
    /// Paragraphs the channel cannot reconstruct (`U` in the golden
    /// artifact): the set must equal the artifact's, so the frozen
    /// measurement and the frozen expectations describe the same
    /// alignment.
    pub not_comparable: &'static [usize],
    /// Comparable paragraphs whose `Line::text` sequence diverges
    /// from the golden, with the frozen reason.
    pub divergent: &'static [(usize, &'static str)],
}

/// The frozen expectations, one entry per document that has any;
/// a document without an entry defaults to nothing divergent and
/// nothing not comparable.
pub const EXPECTED: &[ExpectedDoc] = &[
    // First run: empty on purpose - the gate measures, the classes
    // are frozen from its report.
];
