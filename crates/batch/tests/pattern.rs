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

//! L1 tests of the glob law of the batch (task T13, interface I-09,
//! Q7): a hand-rolled `*`/`?` subset that matches the file name
//! only, case-insensitively (Windows law), anchored to the whole
//! name.
//!
//! RED stage: compile-time. The `batch` contract types do not exist
//! yet (E0432).

use batch::{BatchError, Pattern};

fn pattern(text: &str) -> Pattern {
    Pattern::new(text).expect("a valid pattern builds")
}

#[test]
fn star_matches_any_sequence_within_one_name() {
    let any = pattern("*");
    assert!(any.matches("a.docx"));
    assert!(any.matches("weekly-report-final.docx"));
}

#[test]
fn question_mark_matches_exactly_one_character() {
    let one = pattern("report?.docx");
    assert!(one.matches("report1.docx"));
    assert!(!one.matches("report12.docx"), "two characters do not fit");
    assert!(!one.matches("report.docx"), "zero characters do not fit");
}

#[test]
fn patterns_anchor_to_the_whole_file_name() {
    let whole = pattern("report.docx");
    assert!(whole.matches("report.docx"));
    assert!(!whole.matches("xreport.docx"), "no implicit star prefix");
    assert!(!whole.matches("report.docx.bak"), "no implicit star suffix");
}

#[test]
fn patterns_match_case_insensitively() {
    let upper = pattern("*REPORT*");
    assert!(upper.matches("weekly-report.docx"));
    let lower = pattern("*report*");
    assert!(lower.matches("Weekly-REPORT.docx"));
}

#[test]
fn a_pattern_may_not_contain_path_separators() {
    for invalid in ["a/b.docx", "a\\b.docx", "dir/*"] {
        let error = Pattern::new(invalid).expect_err("separators are rejected");
        assert!(
            matches!(error, BatchError::InvalidPattern(_)),
            "got {error:?} for {invalid:?}"
        );
    }
}

#[test]
fn an_empty_pattern_is_invalid() {
    let error = Pattern::new("").expect_err("an empty pattern is rejected");
    assert!(matches!(error, BatchError::InvalidPattern(_)));
}
