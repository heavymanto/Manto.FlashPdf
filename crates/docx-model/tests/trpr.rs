// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the row-properties parser (task T28c, campaign DOCK-ADV,
//! I-02 amendment - ratifica differita alla revisione di serie, pattern
//! batch T12). The laws come from the T28c passo 0 black-box probes on
//! the golden master (`TMP\t28\t28c\passo0\verbale-passo0.md`):
//!
//! - **L7**: `w:trHeight` without `w:hRule` is `atLeast` (ECMA-376
//!   default, measured: atlexp1500 == atl1500);
//! - the rules `atLeast`/`exact`/`auto` map to the typed vocabulary;
//!   anything else keeps the honest `Feature::Table` reason;
//! - `w:tblHeader` is an ST_OnOff flag (R-01 par. 4.5 precedent);
//! - a `w:trPr` carrying only the measured children raises NO
//!   `Feature::Table` (pattern docGrid/VertAlign: the C-T1 verbale
//!   cause); `w:cantSplit` joined the measured vocabulary with
//!   L-ATSPLIT (G3, the m4cantsp probe) - unmodeled children like
//!   `w:hidden` keep the reason.
//!
//! RED stage: runtime - the `TableRow.tr_height`/`TableRow.tbl_header`
//! vocabulary exists but the parser does not fill it yet.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Document, Feature, HeightRule, TrHeight};
use mantoconvert_units::Twips;
use ooxml_pkg::Package;

/// Parse a body fragment wrapped into a full single-section document.
fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The unsupported features, for assertions.
fn features(document: &Document) -> Vec<&Feature> {
    document
        .unsupported_features()
        .iter()
        .map(|found| &found.feature)
        .collect()
}

/// The first body block as a table, or panic.
fn first_table(document: &Document) -> &docx_model::Table {
    let Block::Table(table) = &document.sections[0].body[0] else {
        panic!("the first body block is not a table");
    };
    table
}

use docx_model::Block;

const TABLE_PR: &str = r#"<w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#;
const TABLE_GRID: &str = r#"<w:tblGrid><w:gridCol w:w="4675"/><w:gridCol w:w="4675"/></w:tblGrid>"#;

#[test]
fn trheight_without_hrule_is_atleast() {
    // Law L7: the absent rule is `atLeast` (atlexp1500 == atl1500).
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:trHeight w:val="2000"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    let row = &first_table(&document).rows[0];
    assert_eq!(
        row.tr_height,
        Some(TrHeight {
            val: Twips::new(2000),
            rule: HeightRule::AtLeast,
        }),
        "law L7: absent hRule means atLeast"
    );
}

#[test]
fn trheight_explicit_rules_map_to_the_vocabulary() {
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:trHeight w:val="284" w:hRule="exact"/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:tr><w:trPr><w:trHeight w:val="906" w:hRule="atLeast"/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:tr><w:trPr><w:trHeight w:val="400" w:hRule="auto"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    let rows = &first_table(&document).rows;
    assert_eq!(
        rows[0].tr_height,
        Some(TrHeight {
            val: Twips::new(284),
            rule: HeightRule::Exact,
        })
    );
    assert_eq!(
        rows[1].tr_height,
        Some(TrHeight {
            val: Twips::new(906),
            rule: HeightRule::AtLeast,
        })
    );
    assert_eq!(
        rows[2].tr_height,
        Some(TrHeight {
            val: Twips::new(400),
            rule: HeightRule::Auto,
        })
    );
}

#[test]
fn trheight_val_saturates_at_the_i32_bound() {
    // The sz/space precedent: values beyond the numeric range
    // saturate instead of failing the parse.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:trHeight w:val="9999999999"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert_eq!(
        first_table(&document).rows[0].tr_height,
        Some(TrHeight {
            val: Twips::new(i32::MAX),
            rule: HeightRule::AtLeast,
        })
    );
}

#[test]
fn trheight_without_val_is_zero() {
    // A bare `w:trHeight` declares a zero minimum: inert for
    // atLeast (law L2), a zero-height box for exact (degenerate but
    // typed, never a parse error).
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:trHeight/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert_eq!(
        first_table(&document).rows[0].tr_height,
        Some(TrHeight {
            val: Twips::new(0),
            rule: HeightRule::AtLeast,
        })
    );
}

#[test]
fn tblheader_flag_is_on_by_default() {
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    let rows = &first_table(&document).rows;
    assert!(rows[0].tbl_header, "the bare element means on");
    assert!(!rows[1].tbl_header, "absent element means off");
}

#[test]
fn tblheader_val_off_is_false() {
    // ST_OnOff (R-01 par. 4.5): `w:val="0"` is an explicit off,
    // distinct from the element being absent.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:tblHeader w:val="0"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(!first_table(&document).rows[0].tbl_header);
}

#[test]
fn measured_trpr_children_raise_no_table_reason() {
    // Pattern docGrid/VertAlign: `w:trHeight` and `w:tblHeader` are
    // in the measured vocabulary - a `w:trPr` carrying only them
    // must not raise `Feature::Table` (the honest reason of the
    // C-T1 verbale cause descends).
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:trHeight w:val="284" w:hRule="exact"/><w:tblHeader/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "the measured trPr children are not a fallback reason"
    );
    assert_eq!(first_table(&document).rows.len(), 1);
}

#[test]
fn unmodeled_trpr_children_keep_the_table_reason() {
    // ERRATA (L-ATSPLIT, G3 verbale `TMP\g3\diag-tbl\verbale.md`
    // section (A), probe m4cantsp): this pin used `w:cantSplit` as
    // THE example of an unmodeled child. cantSplit entered the
    // measured vocabulary as the law's atomicity co-requirement
    // (LibreOffice keeps the carrying rows whole - without the
    // parse, rendering the split more aggressive would REGRESS the
    // 15 carrier documents); `w:hidden` takes its place here as
    // the unmodeled example.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:hidden/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(features(&document).contains(&&Feature::Table));
    assert_eq!(first_table(&document).rows.len(), 1);
}

#[test]
fn cantsplit_parses_to_the_row_flag() {
    // L-ATSPLIT co-requirement (probe m4cantsp): `w:cantSplit` is
    // an ST_OnOff flag (the tblHeader precedent) - the bare
    // element means on, `w:val="0"` is an explicit off, an absent
    // element means off.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:tr><w:trPr><w:cantSplit w:val="0"/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    let rows = &first_table(&document).rows;
    assert!(rows[0].cant_split, "the bare element means on");
    assert!(!rows[1].cant_split, "w:val=\"0\" is an explicit off");
    assert!(!rows[2].cant_split, "absent element means off");
}

#[test]
fn cantsplit_raises_no_table_reason() {
    // Pattern docGrid/VertAlign (the T28c C-T1 precedent): a
    // `w:trPr` carrying only measured children must not raise
    // `Feature::Table` - cantSplit joined trHeight and tblHeader
    // in the vocabulary.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:trHeight w:val="2239"/><w:cantSplit/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "the measured trPr children are not a fallback reason"
    );
    assert_eq!(first_table(&document).rows.len(), 1);
}

#[test]
fn unknown_hrule_keeps_the_table_reason() {
    // An hRule outside the ECMA-376 vocabulary is unmodeled
    // behavior: honest reason, structure still parsed.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:trHeight w:val="400" w:hRule="weird"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(features(&document).contains(&&Feature::Table));
    assert_eq!(first_table(&document).rows.len(), 1);
}
