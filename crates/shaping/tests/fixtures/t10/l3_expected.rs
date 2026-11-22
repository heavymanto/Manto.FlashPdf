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

//! The frozen expected classes of the T10 L3 corpus gate (R-14):
//! which paragraphs of each document the channel cannot compare,
//! and which comparable paragraphs break differently from the
//! golden, with the reason. The gate asserts the exact equality of
//! the measured and these frozen sets, both directions: a paragraph
//! that starts or stops diverging fails the gate, so no regression
//! and no improvement passes silently (Sacra 5).
//!
//! Frozen once from the first full run of
//! `crates/shaping/tests/corpus_lines.rs` (report
//! `testbench/reports/lines-l3.txt`, 10 Nov 2026); regenerating is a
//! deliberate act justified in the TDD report. Every reason is
//! backed by the structural flags of the report or by the session
//! evidence (TMP probes): a documented lacuna of the breaking slice
//! (vertAlign; the numbering, tracking/kerning, first-line,
//! hard-line-break and multi-column lacunas closed with
//! T12f/T12e/T18a/T18b/T22a) or
//! a mirror limit of the text extract
//! (hard page breaks as spaces).
const R_BR_PAGE: &str = "hard page break (w:br type=page) mirrored as a space by the text extract";
const R_VERT_ALIGN: &str = "super/subscript runs (w:vertAlign) shaped at full size";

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
    ExpectedDoc {
        tier: "features",
        id: "f-02",
        not_comparable: &[2],
        divergent: &[],
    },
    ExpectedDoc {
        tier: "features",
        id: "f-03",
        not_comparable: &[],
        divergent: &[(1, R_VERT_ALIGN)],
    },
    ExpectedDoc {
        tier: "features",
        id: "f-12",
        not_comparable: &[],
        divergent: &[(4, R_BR_PAGE), (9, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-04",
        not_comparable: &[],
        divergent: &[(23, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-05",
        not_comparable: &[],
        divergent: &[(25, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-06",
        not_comparable: &[],
        divergent: &[(26, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-07",
        not_comparable: &[],
        divergent: &[(27, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-08",
        not_comparable: &[],
        divergent: &[(28, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-09",
        not_comparable: &[3],
        divergent: &[(29, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-10",
        not_comparable: &[3],
        divergent: &[(30, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-04",
        not_comparable: &[],
        divergent: &[(22, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-05",
        not_comparable: &[],
        divergent: &[(25, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-06",
        not_comparable: &[],
        divergent: &[(31, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-07",
        not_comparable: &[],
        divergent: &[(31, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-08",
        not_comparable: &[],
        divergent: &[(32, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-09",
        not_comparable: &[],
        divergent: &[(32, R_BR_PAGE), (53, R_VERT_ALIGN)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-10",
        not_comparable: &[],
        divergent: &[(33, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-04",
        not_comparable: &[],
        divergent: &[(10, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-05",
        not_comparable: &[],
        divergent: &[(10, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-06",
        not_comparable: &[],
        divergent: &[(11, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-07",
        not_comparable: &[],
        divergent: &[(11, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-08",
        not_comparable: &[],
        divergent: &[(12, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-09",
        not_comparable: &[],
        divergent: &[(12, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-10",
        not_comparable: &[37, 38, 39, 40, 48, 49, 50],
        divergent: &[(13, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-04",
        not_comparable: &[],
        divergent: &[(17, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-05",
        not_comparable: &[],
        divergent: &[(17, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-06",
        not_comparable: &[],
        divergent: &[(17, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-07",
        not_comparable: &[],
        divergent: &[(17, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-08",
        not_comparable: &[],
        divergent: &[(17, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-09",
        not_comparable: &[],
        divergent: &[(17, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-10",
        not_comparable: &[48, 49],
        divergent: &[(17, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-04",
        not_comparable: &[],
        divergent: &[(16, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-05",
        not_comparable: &[],
        divergent: &[(16, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-06",
        not_comparable: &[],
        divergent: &[(16, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-07",
        not_comparable: &[],
        divergent: &[(16, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-08",
        not_comparable: &[],
        divergent: &[(16, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-09",
        not_comparable: &[],
        divergent: &[(16, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-10",
        not_comparable: &[42, 43, 44, 45, 49, 50],
        divergent: &[(16, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "stress",
        id: "com-long",
        not_comparable: &[],
        divergent: &[(26, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "stress",
        id: "sci-long",
        not_comparable: &[],
        divergent: &[(17, R_BR_PAGE)],
    },
    ExpectedDoc {
        tier: "stress",
        id: "tec-long",
        not_comparable: &[],
        divergent: &[(16, R_BR_PAGE)],
    },
];
