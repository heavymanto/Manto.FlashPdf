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
//! `crates/shaping/tests/corpus_lines.rs` (report
//! `testbench/reports/lines-l3.txt`, 10 Nov 2026); regenerating is a
//! deliberate act justified in the TDD report. Every reason is
//! backed by the structural flags of the report or by the session
//! evidence (TMP probes): a documented lacuna of the breaking slice
//! (numbering, first-line geometry, tracking/kerning, vertAlign,
//! multi-column sections) or a mirror limit of the text extract
//! (hard breaks as spaces).
const R_NUMBERING: &str = "numbered paragraph with dangling numId: the reference renders it unindented, the model resolves the ListParagraph indent";
const R_BR_PAGE: &str = "hard page break (w:br type=page) mirrored as a space by the text extract";
const R_BR_LINE: &str = "hard line break (w:br type=line) mirrored as a space by the text extract";
const R_HANGING: &str = "hanging indent: the first-line geometry is outside the breaking thread";
const R_FIRST_LINE: &str = "first-line indent: the first-line geometry is outside the breaking thread";
const R_VERT_ALIGN: &str = "super/subscript runs (w:vertAlign) shaped at full size";
const R_TITLE_TRACKING: &str = "character tracking and kerning of the title style (w:spacing/w:kern) unmodeled";
const R_COLUMNS: &str = "two-column section with duplicate w:cols: the reference honors the first (2 columns), the model the last (single)";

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
        divergent: &[
            (0, R_TITLE_TRACKING),
            (1, R_VERT_ALIGN),
        ],
    },
    ExpectedDoc {
        tier: "features",
        id: "f-05",
        not_comparable: &[],
        divergent: &[
            (4, R_FIRST_LINE),
            (5, R_FIRST_LINE),
            (6, R_FIRST_LINE),
        ],
    },
    ExpectedDoc {
        tier: "features",
        id: "f-08",
        not_comparable: &[],
        divergent: &[
            (2, R_NUMBERING),
            (11, R_NUMBERING),
            (12, R_NUMBERING),
            (15, R_NUMBERING),
        ],
    },
    ExpectedDoc {
        tier: "features",
        id: "f-09",
        not_comparable: &[],
        divergent: &[
            (3, R_NUMBERING),
        ],
    },
    ExpectedDoc {
        tier: "features",
        id: "f-11",
        not_comparable: &[],
        divergent: &[
            (0, R_TITLE_TRACKING),
        ],
    },
    ExpectedDoc {
        tier: "features",
        id: "f-12",
        not_comparable: &[],
        divergent: &[
            (0, R_TITLE_TRACKING),
            (4, R_BR_PAGE),
            (9, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "features",
        id: "f-14",
        not_comparable: &[],
        divergent: &[
            (0, R_TITLE_TRACKING),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-02",
        not_comparable: &[],
        divergent: &[
            (13, R_BR_LINE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-03",
        not_comparable: &[],
        divergent: &[
            (20, R_NUMBERING),
            (21, R_NUMBERING),
            (22, R_BR_LINE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-04",
        not_comparable: &[],
        divergent: &[
            (20, R_NUMBERING),
            (21, R_NUMBERING),
            (22, R_NUMBERING),
            (23, R_BR_PAGE),
            (26, R_BR_LINE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-05",
        not_comparable: &[],
        divergent: &[
            (22, R_NUMBERING),
            (23, R_NUMBERING),
            (24, R_NUMBERING),
            (25, R_BR_PAGE),
            (29, R_BR_LINE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-06",
        not_comparable: &[],
        divergent: &[
            (23, R_NUMBERING),
            (24, R_NUMBERING),
            (25, R_NUMBERING),
            (26, R_BR_PAGE),
            (34, R_BR_LINE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-07",
        not_comparable: &[],
        divergent: &[
            (24, R_NUMBERING),
            (25, R_NUMBERING),
            (26, R_NUMBERING),
            (27, R_BR_PAGE),
            (35, R_BR_LINE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-08",
        not_comparable: &[],
        divergent: &[
            (25, R_NUMBERING),
            (26, R_NUMBERING),
            (27, R_NUMBERING),
            (28, R_BR_PAGE),
            (36, R_BR_LINE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-09",
        not_comparable: &[3],
        divergent: &[
            (26, R_NUMBERING),
            (27, R_NUMBERING),
            (29, R_BR_PAGE),
            (37, R_BR_LINE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "com-10",
        not_comparable: &[3],
        divergent: &[
            (27, R_NUMBERING),
            (29, R_NUMBERING),
            (30, R_BR_PAGE),
            (38, R_BR_LINE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-03",
        not_comparable: &[],
        divergent: &[
            (5, R_NUMBERING),
            (9, R_NUMBERING),
            (10, R_NUMBERING),
            (13, R_NUMBERING),
            (15, R_NUMBERING),
            (17, R_NUMBERING),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-04",
        not_comparable: &[],
        divergent: &[
            (5, R_NUMBERING),
            (6, R_NUMBERING),
            (7, R_NUMBERING),
            (9, R_NUMBERING),
            (10, R_NUMBERING),
            (11, R_NUMBERING),
            (12, R_NUMBERING),
            (15, R_NUMBERING),
            (16, R_NUMBERING),
            (17, R_NUMBERING),
            (22, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-05",
        not_comparable: &[],
        divergent: &[
            (5, R_NUMBERING),
            (6, R_NUMBERING),
            (8, R_NUMBERING),
            (10, R_NUMBERING),
            (12, R_NUMBERING),
            (13, R_NUMBERING),
            (15, R_NUMBERING),
            (17, R_NUMBERING),
            (18, R_NUMBERING),
            (19, R_NUMBERING),
            (20, R_NUMBERING),
            (21, R_HANGING),
            (22, R_HANGING),
            (23, R_HANGING),
            (25, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-06",
        not_comparable: &[],
        divergent: &[
            (5, R_NUMBERING),
            (6, R_NUMBERING),
            (8, R_NUMBERING),
            (10, R_NUMBERING),
            (12, R_NUMBERING),
            (13, R_NUMBERING),
            (15, R_NUMBERING),
            (17, R_NUMBERING),
            (18, R_NUMBERING),
            (20, R_NUMBERING),
            (23, R_NUMBERING),
            (28, R_HANGING),
            (31, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-07",
        not_comparable: &[],
        divergent: &[
            (5, R_NUMBERING),
            (6, R_NUMBERING),
            (7, R_NUMBERING),
            (10, R_NUMBERING),
            (12, R_NUMBERING),
            (13, R_NUMBERING),
            (15, R_NUMBERING),
            (17, R_NUMBERING),
            (18, R_NUMBERING),
            (20, R_NUMBERING),
            (22, R_NUMBERING),
            (23, R_NUMBERING),
            (25, R_NUMBERING),
            (26, R_HANGING),
            (27, R_HANGING),
            (28, R_HANGING),
            (29, R_HANGING),
            (31, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-08",
        not_comparable: &[],
        divergent: &[
            (5, R_NUMBERING),
            (6, R_NUMBERING),
            (8, R_NUMBERING),
            (10, R_NUMBERING),
            (12, R_NUMBERING),
            (13, R_NUMBERING),
            (14, R_NUMBERING),
            (15, R_NUMBERING),
            (17, R_NUMBERING),
            (22, R_NUMBERING),
            (23, R_NUMBERING),
            (25, R_NUMBERING),
            (26, R_HANGING),
            (27, R_HANGING),
            (28, R_HANGING),
            (30, R_HANGING),
            (31, R_HANGING),
            (32, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-09",
        not_comparable: &[],
        divergent: &[
            (5, R_NUMBERING),
            (6, R_NUMBERING),
            (7, R_NUMBERING),
            (8, R_NUMBERING),
            (10, R_NUMBERING),
            (12, R_NUMBERING),
            (13, R_NUMBERING),
            (17, R_NUMBERING),
            (22, R_NUMBERING),
            (24, R_NUMBERING),
            (25, R_NUMBERING),
            (26, R_HANGING),
            (27, R_HANGING),
            (28, R_HANGING),
            (30, R_HANGING),
            (32, R_BR_PAGE),
            (53, R_VERT_ALIGN),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "leg-10",
        not_comparable: &[],
        divergent: &[
            (5, R_NUMBERING),
            (7, R_NUMBERING),
            (10, R_NUMBERING),
            (11, R_NUMBERING),
            (12, R_NUMBERING),
            (15, R_NUMBERING),
            (17, R_NUMBERING),
            (22, R_NUMBERING),
            (23, R_NUMBERING),
            (24, R_NUMBERING),
            (25, R_NUMBERING),
            (26, R_HANGING),
            (27, R_HANGING),
            (28, R_HANGING),
            (29, R_HANGING),
            (30, R_HANGING),
            (31, R_HANGING),
            (32, R_HANGING),
            (33, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-04",
        not_comparable: &[],
        divergent: &[
            (10, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-05",
        not_comparable: &[],
        divergent: &[
            (10, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-06",
        not_comparable: &[],
        divergent: &[
            (11, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-07",
        not_comparable: &[],
        divergent: &[
            (11, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-08",
        not_comparable: &[],
        divergent: &[
            (12, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-09",
        not_comparable: &[],
        divergent: &[
            (12, R_BR_PAGE),
            (37, R_COLUMNS),
            (38, R_COLUMNS),
            (39, R_COLUMNS),
            (40, R_COLUMNS),
            (41, R_COLUMNS),
            (42, R_COLUMNS),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "mkt-10",
        not_comparable: &[37, 38, 39, 40, 48, 49, 50],
        divergent: &[
            (13, R_BR_PAGE),
            (41, R_COLUMNS),
            (42, R_COLUMNS),
            (43, R_COLUMNS),
            (47, R_COLUMNS),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-01",
        not_comparable: &[],
        divergent: &[
            (0, R_TITLE_TRACKING),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-02",
        not_comparable: &[],
        divergent: &[
            (0, R_TITLE_TRACKING),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-04",
        not_comparable: &[],
        divergent: &[
            (17, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-05",
        not_comparable: &[],
        divergent: &[
            (17, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-06",
        not_comparable: &[],
        divergent: &[
            (0, R_TITLE_TRACKING),
            (17, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-07",
        not_comparable: &[],
        divergent: &[
            (17, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-08",
        not_comparable: &[],
        divergent: &[
            (17, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-09",
        not_comparable: &[],
        divergent: &[
            (0, R_TITLE_TRACKING),
            (17, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "sci-10",
        not_comparable: &[],
        divergent: &[
            (17, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-04",
        not_comparable: &[],
        divergent: &[
            (16, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-05",
        not_comparable: &[],
        divergent: &[
            (10, R_NUMBERING),
            (11, R_NUMBERING),
            (12, R_NUMBERING),
            (16, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-06",
        not_comparable: &[],
        divergent: &[
            (16, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-07",
        not_comparable: &[],
        divergent: &[
            (10, R_NUMBERING),
            (11, R_NUMBERING),
            (14, R_NUMBERING),
            (16, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-08",
        not_comparable: &[],
        divergent: &[
            (9, R_NUMBERING),
            (16, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-09",
        not_comparable: &[],
        divergent: &[
            (16, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "synthetic",
        id: "tec-10",
        not_comparable: &[42, 43, 44, 45, 49, 50],
        divergent: &[
            (16, R_BR_PAGE),
            (46, R_COLUMNS),
            (47, R_COLUMNS),
            (48, R_VERT_ALIGN),
        ],
    },
    ExpectedDoc {
        tier: "laundered",
        id: "com-02",
        not_comparable: &[],
        divergent: &[
            (13, R_BR_LINE),
        ],
    },
    ExpectedDoc {
        tier: "laundered",
        id: "sci-01",
        not_comparable: &[],
        divergent: &[
            (0, R_TITLE_TRACKING),
        ],
    },
    ExpectedDoc {
        tier: "laundered",
        id: "sci-02",
        not_comparable: &[],
        divergent: &[
            (0, R_TITLE_TRACKING),
        ],
    },
    ExpectedDoc {
        tier: "stress",
        id: "com-long",
        not_comparable: &[],
        divergent: &[
            (23, R_NUMBERING),
            (24, R_NUMBERING),
            (25, R_NUMBERING),
            (26, R_BR_PAGE),
            (34, R_BR_LINE),
        ],
    },
    ExpectedDoc {
        tier: "stress",
        id: "sci-long",
        not_comparable: &[],
        divergent: &[
            (0, R_TITLE_TRACKING),
            (17, R_BR_PAGE),
        ],
    },
    ExpectedDoc {
        tier: "stress",
        id: "tec-long",
        not_comparable: &[],
        divergent: &[
            (16, R_BR_PAGE),
        ],
    },
];
