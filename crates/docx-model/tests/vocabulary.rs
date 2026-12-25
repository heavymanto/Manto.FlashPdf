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

//! Coverage-phase tests (T06): the contract variants that the
//! construction tests do not touch. The vocabulary *is* the public
//! behavior of this crate, so every variant of every contract enum
//! is pinned here: constructible, cloneable, debuggable, comparable.
//! If a variant disappears or a derive is lost, this fails.

use docx_model::{
    Alignment, Border, BorderStyle, BreakKind, Feature, FieldRef, RunContent, Stage, TabAlignment,
    TabLeader, UnderlineStyle, VMerge, VertAlign, WrapKind,
};
use mantoconvert_units::Twips;

#[test]
fn every_feature_variant_is_part_of_the_vocabulary() {
    // Feature drives the fallback decision (decision 7): a lost or
    // renamed variant would silently change engine behavior.
    let features = [
        Feature::MultiColumn,
        Feature::AnchoredImage,
        Feature::TextBox,
        Feature::Field,
        Feature::Footnote,
        Feature::Endnote,
        Feature::Comment,
        Feature::Table,
        Feature::Numbering,
        Feature::Other("w:fancy".to_owned()),
    ];
    for feature in &features {
        let cloned = feature.clone();
        assert_eq!(&cloned, feature);
        assert!(!format!("{feature:?}").is_empty());
    }
}

#[test]
fn every_stage_variant_is_part_of_the_vocabulary() {
    let stages = [Stage::Parser, Stage::Layout, Stage::Engine];
    for stage in stages {
        assert_eq!(stage, stage.clone());
        assert!(!format!("{stage:?}").is_empty());
    }
}

#[test]
fn every_run_and_border_variant_is_part_of_the_vocabulary() {
    let breaks = [
        BreakKind::Line,
        BreakKind::LineClear,
        BreakKind::Page,
        BreakKind::Column,
    ];
    let underlines = [
        UnderlineStyle::None,
        UnderlineStyle::Single,
        UnderlineStyle::Double,
        UnderlineStyle::Dotted,
        UnderlineStyle::Dashed,
        UnderlineStyle::Wavy,
    ];
    let vert_aligns = [VertAlign::Superscript, VertAlign::Subscript];
    let border_styles = [
        BorderStyle::Nil,
        BorderStyle::Single,
        BorderStyle::Double,
        BorderStyle::Dashed,
        BorderStyle::Dotted,
        BorderStyle::Other("waveDotted".to_owned()),
    ];
    for kind in breaks {
        assert!(!format!("{kind:?}").is_empty());
    }
    for style in &underlines {
        assert_eq!(style.clone(), *style);
    }
    for kind in vert_aligns {
        assert!(!format!("{kind:?}").is_empty());
    }
    for style in &border_styles {
        assert_eq!(&style.clone(), style);
    }
    // A border carrying the exotic style survives a round trip.
    let border = Border {
        style: BorderStyle::Other("waveDotted".to_owned()),
        size_eighths: 8,
        color: None,
    };
    assert_eq!(border.clone(), border);
    assert!(format!("{border:?}").contains("waveDotted"));
}

#[test]
fn every_tab_alignment_and_leader_variant_is_part_of_the_vocabulary() {
    let alignments = [
        TabAlignment::Left,
        TabAlignment::Center,
        TabAlignment::Right,
        TabAlignment::Decimal,
        TabAlignment::Bar,
    ];
    let leaders = [
        TabLeader::None,
        TabLeader::Dots,
        TabLeader::Hyphens,
        TabLeader::Underscore,
    ];
    let paragraph_alignments = [
        Alignment::Left,
        Alignment::Center,
        Alignment::Right,
        Alignment::Justify,
    ];
    for alignment in alignments {
        assert!(!format!("{alignment:?}").is_empty());
    }
    for leader in leaders {
        assert!(!format!("{leader:?}").is_empty());
    }
    for alignment in paragraph_alignments {
        assert!(!format!("{alignment:?}").is_empty());
    }
}

#[test]
fn anchored_wrap_and_field_content_are_constructible() {
    // WrapKind::Anchored and RunContent::Field/FootnoteRef are the
    // "reported as unsupported, still representable" paths.
    let anchored = WrapKind::Anchored;
    assert_ne!(anchored, WrapKind::Inline);
    let field = RunContent::Field(FieldRef {
        instruction: "DATE".to_owned(),
    });
    assert!(format!("{field:?}").contains("DATE"));
    let v_merges = [VMerge::None, VMerge::Restart, VMerge::Continue];
    for merge in v_merges {
        assert!(!format!("{merge:?}").is_empty());
    }
    // Sanity: default margins are all-zero twips, default table
    // width is Auto (the #[default] attributes of the contract).
    assert_eq!(
        docx_model::TableWidth::default(),
        docx_model::TableWidth::Auto
    );
    assert_eq!(
        docx_model::Margins::default(),
        docx_model::Margins {
            top: Twips::new(0),
            right: Twips::new(0),
            bottom: Twips::new(0),
            left: Twips::new(0),
            header: Twips::new(0),
            footer: Twips::new(0),
            gutter: Twips::new(0),
        }
    );
}
