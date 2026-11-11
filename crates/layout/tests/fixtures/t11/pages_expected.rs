// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The frozen expected page counts of the T11 L3 corpus gate
//! (R-14): the MRP page count of every document of the gate, with
//! the reason when it diverges from the reference count in the
//! golden artifact. The gate asserts the exact equality of the
//! measured and these frozen counts, and of their document sets,
//! both directions: a document that starts or stops diverging fails
//! the gate, so no regression and no improvement passes silently
//! (Sacra 5).
//!
//! RED STAGE: EMPTY. The first full run of
//! `crates/layout/tests/corpus_pages.rs` has not measured the
//! corpus yet; `tools/fixgen_t11_l3.py` freezes the measured
//! classes once the run is green on the composition side (the
//! T10 fixgen procedure). Regenerating after the freeze is a
//! deliberate act justified in the TDD report.

/// The expected page count of one document.
pub struct ExpectedDoc {
    pub tier: &'static str,
    pub id: &'static str,
    /// The frozen MRP page count of the freeze run.
    pub pages: usize,
    /// Why MRP differs from the reference page count, when it does
    /// (`None` when the counts agree).
    pub reason: Option<&'static str>,
}

/// The frozen expectations, one entry per document of the gate.
pub const EXPECTED: &[ExpectedDoc] = &[];
