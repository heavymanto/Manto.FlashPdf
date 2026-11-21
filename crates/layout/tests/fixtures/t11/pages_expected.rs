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
//! justified in the TDD report. Re-frozen 13 Nov 2026 (T17d): the
//! table block in the paginator closed the last two divergences
//! (sci-long, tec-long) - 29/29 match, no reason remains.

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
        pages: 119,
        reason: None,
    },
    ExpectedDoc {
        tier: "stress",
        id: "tec-long",
        pages: 105,
        reason: None,
    },
];
