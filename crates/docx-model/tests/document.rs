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

//! L1 tests of `docx-model` (interface I-02, task T06 — cycle 2):
//! the document-level vocabulary. Construction round-trips and the
//! unsupported/skipped reports; the parser itself arrives in T07.

use std::collections::BTreeMap;

use docx_model::{
    ColumnLayout, DocProperties, Document, Feature, FootnoteNumRestart, HeadersFooters, Margins,
    ModelError, Orientation, PageNumFmt, PageSetup, Section, SectionBreakKind, SkippedElement,
    Stage, UnsupportedFeature,
};
use mantoconvert_units::Twips;
use ooxml_pkg::PkgError;

/// A4 portrait with Word's default 1-inch margins.
fn a4_portrait() -> PageSetup {
    PageSetup {
        width: Twips::new(11_906),
        height: Twips::new(16_838),
        orientation: Orientation::Portrait,
        margins: Margins {
            top: Twips::new(1440),
            right: Twips::new(1440),
            bottom: Twips::new(1440),
            left: Twips::new(1440),
            header: Twips::new(720),
            footer: Twips::new(720),
            gutter: Twips::new(0),
        },
    }
}

fn empty_section() -> Section {
    Section {
        page: a4_portrait(),
        headers_footers: HeadersFooters::default(),
        title_page: false,
        columns: ColumnLayout::Single,
        page_borders: None,
        footnote_num_restart: FootnoteNumRestart::Continuous,
        page_num_start: None,
        column_widths: Vec::new(),
        column_spaces: Vec::new(),
        page_num_fmt: PageNumFmt::Decimal,
        break_kind: SectionBreakKind::NextPage,
        text_direction: None,
        grid_line_pitch: None,
        grid_char_space: None,
        line_numbering: None,
        body: Vec::new(),
    }
}

#[test]
fn minimal_document_round_trips() {
    let document = Document::from_parts(
        vec![empty_section()],
        DocProperties::default(),
        Vec::new(),
        Vec::new(),
        BTreeMap::new(),
        Vec::new(),
        Vec::new(),
    );
    assert_eq!(document.sections.len(), 1);
    assert_eq!(document.sections[0].page.width, Twips::new(11_906));
    assert_eq!(document.sections[0].page.height, Twips::new(16_838));
    assert_eq!(document.sections[0].page.margins.left, Twips::new(1440));
    assert!(matches!(
        document.sections[0].page.orientation,
        Orientation::Portrait
    ));
    assert!(document.unsupported_features().is_empty());
    assert!(document.skipped_elements().is_empty());
    assert!(document.properties.title.is_none());
}

#[test]
fn landscape_section_carries_headers_and_columns() {
    let section = Section {
        page: PageSetup {
            width: Twips::new(16_838),
            height: Twips::new(11_906),
            orientation: Orientation::Landscape,
            margins: Margins::default(),
        },
        headers_footers: HeadersFooters {
            default_header: Some("word/header1.xml".to_owned()),
            default_footer: Some("word/footer1.xml".to_owned()),
            even_header: None,
            even_footer: None,
            first_header: None,
            first_footer: None,
        },
        title_page: false,
        columns: ColumnLayout::Multiple {
            count: 2,
            space_tw: Twips::new(720),
        },
        page_borders: None,
        footnote_num_restart: FootnoteNumRestart::Continuous,
        page_num_start: None,
        column_widths: Vec::new(),
        column_spaces: Vec::new(),
        page_num_fmt: PageNumFmt::Decimal,
        break_kind: SectionBreakKind::NextPage,
        text_direction: None,
        grid_line_pitch: None,
        grid_char_space: None,
        line_numbering: None,
        body: Vec::new(),
    };
    let document = Document::from_parts(
        vec![section],
        DocProperties::default(),
        Vec::new(),
        Vec::new(),
        BTreeMap::new(),
        Vec::new(),
        Vec::new(),
    );
    let section = &document.sections[0];
    assert!(matches!(section.page.orientation, Orientation::Landscape));
    assert_eq!(section.page.width, Twips::new(16_838));
    assert_eq!(
        section.headers_footers.default_header.as_deref(),
        Some("word/header1.xml")
    );
    assert!(matches!(
        section.columns,
        ColumnLayout::Multiple { count: 2, .. }
    ));
}

#[test]
fn document_exposes_unsupported_and_skipped() {
    let unsupported = vec![
        UnsupportedFeature {
            feature: Feature::MultiColumn,
            stage: Stage::Parser,
            location: "section 1".to_owned(),
        },
        UnsupportedFeature {
            feature: Feature::Other("w:fancyShape".to_owned()),
            stage: Stage::Layout,
            location: "body".to_owned(),
        },
    ];
    let skipped = vec![
        SkippedElement {
            element: "w:proofErr".to_owned(),
            count: 3,
        },
        SkippedElement {
            element: "w:rsidR".to_owned(),
            count: 1,
        },
    ];
    let document = Document::from_parts(
        vec![empty_section()],
        DocProperties::default(),
        unsupported,
        skipped,
        BTreeMap::new(),
        Vec::new(),
        Vec::new(),
    );
    assert_eq!(document.unsupported_features().len(), 2);
    assert!(matches!(
        document.unsupported_features()[0].feature,
        Feature::MultiColumn
    ));
    assert!(matches!(
        document.unsupported_features()[1].stage,
        Stage::Layout
    ));
    assert_eq!(document.skipped_elements()[0].element, "w:proofErr");
    assert_eq!(document.skipped_elements()[1].count, 1);
}

#[test]
fn doc_properties_hold_core_metadata() {
    // core.xml metadata that flows into the PDF (I-02, §13.2-6);
    // lastModifiedBy deliberately has no field in the contract.
    let properties = DocProperties {
        title: Some("Quarterly report".to_owned()),
        author: Some("Ada Byron".to_owned()),
        subject: Some("Bench measurements".to_owned()),
    };
    let document = Document::from_parts(
        vec![empty_section()],
        properties,
        Vec::new(),
        Vec::new(),
        BTreeMap::new(),
        Vec::new(),
        Vec::new(),
    );
    assert_eq!(
        document.properties.title.as_deref(),
        Some("Quarterly report")
    );
    assert_eq!(document.properties.author.as_deref(), Some("Ada Byron"));
    assert_eq!(
        document.properties.subject.as_deref(),
        Some("Bench measurements")
    );
}

#[test]
fn model_error_wraps_package_error_with_source() {
    let error = ModelError::Package(PkgError::NotAZip);
    assert!(!error.to_string().is_empty());
    let source = std::error::Error::source(&error).expect("package error has a source");
    assert!(source.downcast_ref::<PkgError>().is_some());
    // From<PkgError>: the parser can use `?` straight from the
    // package layer.
    let converted: ModelError = PkgError::NotAZip.into();
    assert!(matches!(converted, ModelError::Package(PkgError::NotAZip)));
}

#[test]
fn model_error_carries_part_position_and_nesting_details() {
    let xml = ModelError::XmlInvalid {
        part: "word/document.xml".to_owned(),
        position: 42,
    };
    assert!(xml.to_string().contains("word/document.xml"));
    let nesting = ModelError::NestingTooDeep {
        location: "table cell".to_owned(),
        depth: 64,
        limit: 32,
    };
    assert!(nesting.to_string().contains("64"));
    assert!(matches!(
        nesting,
        ModelError::NestingTooDeep {
            depth: 64,
            limit: 32,
            ..
        }
    ));
}

#[test]
fn document_is_send_sync() {
    // The model is immutable after parsing and crosses thread
    // boundaries (I-02 ownership rules).
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Document>();
}
