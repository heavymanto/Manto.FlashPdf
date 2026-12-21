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

//! L1 suite of the multi-column amendment (task T22a, campaign "50
//! uguali", I-02 amendment - ratifica differita alla revisione di
//! campagna, pattern batch T12). The equal-width column grid becomes
//! a modeled, benign layout: the parser reads the gap (`w:space`,
//! ECMA-376 default 720 twips) into `ColumnLayout::Multiple` and
//! stops reporting `Feature::MultiColumn` for it - the reason
//! survives only for the explicit unequal grid (`w:col` children),
//! where the engine still degrades. R-15 (ratified 10 Nov 2026,
//! micro-task T10a folded into T22a) also reaches the parser here:
//! duplicated `w:cols` in one sectPr, the first wins.
//!
//! Evidence behind the laws (`TMP\t22\passo0\colwidth.txt`): the
//! campaign twins declare `<w:cols w:num="2" w:space="720"/>` with
//! no `w:col` children, and the golden master fills both columns of
//! an equal grid.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{ColumnLayout, Document, Feature};
use mantoconvert_units::Twips;
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn columns_of(document: &Document) -> ColumnLayout {
    document.sections[0].columns
}

fn has_multicolumn_reason(document: &Document) -> bool {
    document
        .unsupported_features()
        .iter()
        .any(|found| matches!(found.feature, Feature::MultiColumn))
}

#[test]
fn two_equal_columns_parse_with_the_default_gap() {
    // No `w:space`: the ECMA-376 default is 720 twips (0.5"). The
    // equal grid is now modeled, so no unsupported reason stands.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:cols w:num="2"/></w:sectPr>"#,
    );
    match columns_of(&document) {
        ColumnLayout::Multiple { count, space_tw } => {
            assert_eq!(count, 2);
            assert_eq!(space_tw, Twips::new(720));
        }
        other => panic!("a 2-column sectPr must parse as Multiple, got {other:?}"),
    }
    assert!(
        !has_multicolumn_reason(&document),
        "the equal-width grid is modeled: no MultiColumn reason"
    );
}

#[test]
fn column_gap_reads_the_space_attribute() {
    // The corpus twins declare the gap explicitly; the laundered
    // campaign twins carry 720, the synthetic corpus twins 425.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:cols w:num="3" w:space="425"/></w:sectPr>"#,
    );
    match columns_of(&document) {
        ColumnLayout::Multiple { count, space_tw } => {
            assert_eq!(count, 3);
            assert_eq!(space_tw, Twips::new(425));
        }
        other => panic!("a 3-column sectPr must parse as Multiple, got {other:?}"),
    }
    assert!(!has_multicolumn_reason(&document));
}

#[test]
fn single_column_stays_single_without_reason() {
    // `w:cols` without `w:num` (or with num=1) is the Word
    // boilerplate: one column, never a reason.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:cols w:space="720"/></w:sectPr>"#,
    );
    assert_eq!(columns_of(&document), ColumnLayout::Single);
    assert!(!has_multicolumn_reason(&document));
}

#[test]
fn duplicated_cols_first_wins() {
    // R-15 (ratified 10 Nov 2026): when one sectPr carries more than
    // one `w:cols`, the first wins and the rest are ignored - the
    // shape of the synthetic corpus twins (mkt-09, mkt-10, tec-10),
    // where the golden master renders the first element's 2 columns
    // and ignores the second's gap entirely.
    let document = parse_body(concat!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr>"#,
        r#"<w:cols w:num="2" w:space="425"/>"#,
        r#"<w:cols w:space="720"/>"#,
        r#"</w:sectPr>"#,
    ));
    match columns_of(&document) {
        ColumnLayout::Multiple { count, space_tw } => {
            assert_eq!(count, 2);
            assert_eq!(space_tw, Twips::new(425));
        }
        other => panic!("the first w:cols must win, got {other:?}"),
    }
    assert!(!has_multicolumn_reason(&document));
}

#[test]
fn explicit_col_children_carry_their_own_spaces() {
    // L-COLWIDTH: the `w:space` of each `w:col` is the gap AFTER that
    // column (the L5-187 section 5 shape: col1 5233 + space 386, then
    // col2 5310 with no space). The per-column gaps travel with the
    // widths; the section-level `w:space` is the default for a gap
    // the `w:col` does not declare.
    let document = parse_body(concat!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr>"#,
        r#"<w:cols w:num="2" w:space="720">"#,
        r#"<w:col w:w="5233" w:space="386"/>"#,
        r#"<w:col w:w="5310"/>"#,
        r#"</w:cols></w:sectPr>"#,
    ));
    assert_eq!(
        document.sections[0].column_spaces,
        vec![Twips::new(386), Twips::new(720)]
    );
}

#[test]
fn explicit_col_children_carry_their_widths_and_no_reason() {
    // L-COLW (I-02 amendment): an explicit unequal grid is modeled -
    // the per-column widths travel with the section, and the
    // `MultiColumn` reason no longer stands (errata of the T22a pin).
    let document = parse_body(concat!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr>"#,
        r#"<w:cols w:num="2" w:space="360">"#,
        r#"<w:col w:w="4000"/>"#,
        r#"<w:col w:w="2000"/>"#,
        r#"</w:cols></w:sectPr>"#,
    ));
    match columns_of(&document) {
        ColumnLayout::Multiple { count, space_tw } => {
            assert_eq!(count, 2);
            assert_eq!(space_tw, Twips::new(360));
        }
        other => panic!("the declared count and gap must parse, got {other:?}"),
    }
    assert_eq!(
        document.sections[0].column_widths,
        vec![Twips::new(4000), Twips::new(2000)]
    );
    assert!(
        !has_multicolumn_reason(&document),
        "the unequal grid is modeled: no honest reason stands"
    );
}
