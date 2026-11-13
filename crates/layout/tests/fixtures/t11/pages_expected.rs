// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The frozen expected page counts of the T11 L3 corpus gate (R-14):
//! the MantoConvertPdf page count of every document of the gate, with the reason
//! when it diverges from the reference count in the golden artifact.
//! The gate asserts the exact equality of the measured and these
//! frozen counts, and of their document sets, both directions: a
//! document that starts or stops diverging fails the gate, so no
//! regression and no improvement passes silently (Sacra 5).
//!
//! Frozen once from the first full run of
//! `crates/layout/tests/corpus_pages.rs` (report
//! `testbench/reports/pages-l3.txt`, 11 Nov 2026), by
//! `tools/fixgen_t11_l3.py`; regenerating is a deliberate act
//! justified in the TDD report.

const R_TABLES: &str = "tables not modeled (T11 slice lacuna): the reference spends their height, MantoConvertPdf paginates the text alone";
const R_TABLES_AND_LEADING_BREAK: &str = "tables not modeled (T11 slice lacuna) and a page break at the start of an empty paragraph: the reference leaves a text-less page before the keepNext heading, MantoConvertPdf keeps the paragraph mark on the previous page";

/// The expected page count of one document.
pub struct ExpectedDoc {
    pub tier: &'static str,
    pub id: &'static str,
    /// The frozen MantoConvertPdf page count of the freeze run.
    pub pages: usize,
    /// Why MantoConvertPdf differs from the reference page count, when it does
    /// (`None` when the counts agree).
    pub reason: Option<&'static str>,
}

/// The frozen expectations, one entry per document of the gate.
pub const EXPECTED: &[ExpectedDoc] = &[
    ExpectedDoc {
        tier: "features",
        id: "f-01",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "features",
        id: "f-02",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "features",
        id: "f-04",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "features",
        id: "f-05",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "features",
        id: "f-06",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "features",
        id: "f-07",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-01",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-02",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-01",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-02",
        pages: 2,
        reason: None,
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-01",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-02",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-01",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-02",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-01",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-02",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "laundered",
        id: "com-01",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "laundered",
        id: "com-02",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "laundered",
        id: "leg-01",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "laundered",
        id: "leg-02",
        pages: 2,
        reason: None,
    },
    ExpectedDoc {
        tier: "laundered",
        id: "mkt-01",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "laundered",
        id: "mkt-02",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "laundered",
        id: "sci-01",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "laundered",
        id: "sci-02",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "laundered",
        id: "tec-01",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "laundered",
        id: "tec-02",
        pages: 1,
        reason: None,
    },
    ExpectedDoc {
        tier: "stress",
        id: "com-long",
        pages: 118,
        reason: None,
    },
    ExpectedDoc {
        tier: "stress",
        id: "sci-long",
        pages: 118,
        reason: Some(R_TABLES_AND_LEADING_BREAK),
    },
    ExpectedDoc {
        tier: "stress",
        id: "tec-long",
        pages: 104,
        reason: Some(R_TABLES),
    },
];
