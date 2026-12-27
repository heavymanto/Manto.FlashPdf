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

//! L1 tests of the composition pieces (task T12, CLI): the
//! glyph-to-Unicode map from the shaper clusters, the Info dict
//! metadata, the u8-to-unit color mapping, the PostScript names of
//! the embedded faces, the page assembly from the paginator output,
//! and the file-level entry point signature.
//!
//! RED stage: compile-time (the `cli::compose` module and the entry
//! point do not exist yet).

use std::collections::BTreeMap;

use cli::align::{ComposedLine, LineGlyph, LineRun};
use cli::compose::{ToUnicodeBuilder, assemble_document, fill_color, metadata, postscript_name};
use docx_model::{Alignment, Color as DocxColor, DocProperties};
use layout::{
    Box, Document as LayoutDocument, HfVariantClamps, Notes, Page, PageLine, SectionFrame,
};
use mantoconvert_units::Twips;
use pdf_out::{Color, Metadata};

fn black_run() -> LineRun {
    LineRun {
        font: 0,
        size_pt: 11.0,
        color: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        },
        underline: false,
        highlight: None,
        baseline_offset_tw: 0,
        units_per_em: 1000,
        tracking_tw: 0,
        revision: None,
        scale: 1.0,
        zero_ink: false,
        glyph_scale: 1.0,
    }
}

#[test]
fn to_unicode_takes_the_cluster_of_every_glyph() {
    let mut builder = ToUnicodeBuilder::new();
    builder.note(40, "a");
    builder.note(41, "fi"); // a ligature covers both characters
    builder.note(42, ""); // a decomposition shares its cluster: no entry
    let map = builder.finish();
    let expected = BTreeMap::from([(40u16, "a".to_string()), (41, "fi".to_string())]);
    assert_eq!(map, expected);
}

#[test]
fn to_unicode_keeps_the_first_write_of_a_glyph() {
    let mut builder = ToUnicodeBuilder::new();
    builder.note(40, "a");
    builder.note(40, "b");
    let map = builder.finish();
    assert_eq!(map[&40], "a", "the first cluster of a glyph wins");
}

#[test]
fn metadata_maps_the_core_properties() {
    let properties = DocProperties {
        title: Some("Preventivo n. 2026/1".to_string()),
        author: Some("Davide Rinaldi".to_string()),
        subject: Some("Offerta commerciale".to_string()),
    };
    let mapped = metadata(&properties, "MantoFlashPdf 0.1.0");
    assert_eq!(mapped.title.as_deref(), Some("Preventivo n. 2026/1"));
    assert_eq!(mapped.author.as_deref(), Some("Davide Rinaldi"));
    assert_eq!(mapped.subject.as_deref(), Some("Offerta commerciale"));
    assert_eq!(mapped.producer, "MantoFlashPdf 0.1.0");
}

#[test]
fn absent_core_properties_stay_absent() {
    let mapped = metadata(&DocProperties::default(), "MantoFlashPdf 0.1.0");
    assert_eq!(mapped.title, None);
    assert_eq!(mapped.author, None);
    assert_eq!(mapped.subject, None);
    assert_eq!(
        mapped.producer, "MantoFlashPdf 0.1.0",
        "the producer is fixed"
    );
}

#[test]
fn colors_map_from_u8_to_the_unit_range() {
    let red = fill_color(Some(DocxColor { r: 255, g: 0, b: 0 }));
    assert_eq!(red.r, 1.0);
    assert_eq!(red.g, 0.0);
    let amber = fill_color(Some(DocxColor {
        r: 255,
        g: 128,
        b: 0,
    }));
    assert_eq!(amber.r, 1.0);
    assert_eq!(amber.g, 128.0 / 255.0);
    assert_eq!(amber.b, 0.0);
}

#[test]
fn a_run_without_a_color_fills_black() {
    let black = fill_color(None);
    assert_eq!(black.r, 0.0);
    assert_eq!(black.g, 0.0);
    assert_eq!(black.b, 0.0);
}

#[test]
fn postscript_names_join_family_and_subfamily() {
    assert_eq!(postscript_name("Carlito", "Regular"), "Carlito");
    assert_eq!(
        postscript_name("Cambria", "Bold Italic"),
        "Cambria-BoldItalic"
    );
    assert_eq!(
        postscript_name("Times New Roman", "Bold"),
        "TimesNewRoman-Bold"
    );
}

/// One paragraph with a justified line then its last line, and an
/// empty (pilcrow) paragraph, laid out on one A4 page. The glyphs
/// are law-neutral (a 500-unit letter walks exactly 110 twips and
/// emits its W; T22g): the scenario isolates the assembly, not the
/// placement law.
fn two_paragraph_page() -> (Vec<Vec<ComposedLine>>, Page) {
    let first = ComposedLine {
        centre_pt: None,
        checkboxes: Vec::new(),
        alignment: Alignment::Justify,
        last_line: false,
        compressed: false,
        marker: None,
        anchors: Vec::new(),
        runs: vec![black_run()],
        glyphs: vec![
            LineGlyph {
                id: 40,
                advance_pt: 5.5,
                run: 0,
                stretchable: false,
                advance_units: 500,
                x_offset_pt: 0.0,
                gap_tw: 0,
                east_asian: false,
            },
            LineGlyph {
                id: 3,
                advance_pt: 2.75,
                run: 0,
                stretchable: true,
                advance_units: 250,
                x_offset_pt: 0.0,
                gap_tw: 0,
                east_asian: false,
            },
            LineGlyph {
                id: 41,
                advance_pt: 5.5,
                run: 0,
                stretchable: false,
                advance_units: 500,
                x_offset_pt: 0.0,
                gap_tw: 0,
                east_asian: false,
            },
        ],
        images: Vec::new(),
        math: Vec::new(),
        actual: Vec::new(),
        uses: Vec::new(),
        width_pt: 13.75,
    };
    let last = ComposedLine {
        centre_pt: None,
        checkboxes: Vec::new(),
        alignment: Alignment::Justify,
        last_line: true,
        compressed: false,
        marker: None,
        anchors: Vec::new(),
        runs: vec![black_run()],
        glyphs: vec![LineGlyph {
            id: 42,
            advance_pt: 5.5,
            run: 0,
            stretchable: false,
            advance_units: 500,
            x_offset_pt: 0.0,
            gap_tw: 0,
            east_asian: false,
        }],
        images: Vec::new(),
        math: Vec::new(),
        actual: Vec::new(),
        uses: Vec::new(),
        width_pt: 5.5,
    };
    let pilcrow = ComposedLine {
        centre_pt: None,
        checkboxes: Vec::new(),
        alignment: Alignment::Left,
        last_line: true,
        compressed: false,
        marker: None,
        anchors: Vec::new(),
        runs: Vec::new(),
        glyphs: Vec::new(),
        actual: Vec::new(),
        uses: Vec::new(),
        images: Vec::new(),
        math: Vec::new(),
        width_pt: 0.0,
    };
    let paragraphs = vec![vec![first, last], vec![pilcrow]];
    let page = Page {
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        index: 0,
        section: 0,
        lines: vec![
            PageLine {
                paragraph: 0,
                line: 0,
                baseline_tw: 1000,
                box_tw: Box {
                    x0_tw: 1440,
                    y0_tw: 900,
                    width_tw: 7200,
                    height_tw: 280,
                },
            },
            PageLine {
                paragraph: 0,
                line: 1,
                baseline_tw: 1400,
                box_tw: Box {
                    x0_tw: 1440,
                    y0_tw: 1300,
                    width_tw: 7200,
                    height_tw: 280,
                },
            },
            PageLine {
                paragraph: 1,
                line: 0,
                baseline_tw: 1800,
                box_tw: Box {
                    x0_tw: 1440,
                    y0_tw: 1700,
                    width_tw: 7200,
                    height_tw: 280,
                },
            },
        ],
        fills: Vec::new(),
        rules: Vec::new(),
        tables: Vec::new(),
        footnotes: Vec::new(),
        footnote_separators: Vec::new(),
        endnotes: Vec::new(),
        endnote_separator: None,
    };
    (paragraphs, page)
}

/// A minimal layout document for the assembly calls (DOCX-NEW causa
/// 19: the change bars read its paragraphs and sections).
fn layout_document() -> LayoutDocument {
    LayoutDocument {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        empty_box_hosts: Vec::new(),
        line_drops: Vec::new(),
        spacing_sum: false,
        web_view: false,
        vml_lines: Vec::new(),
        freeforms: Vec::new(),
        sections: vec![SectionFrame {
            text_top_tw: 1440,
            text_bottom_tw: 15398,
            text_left_tw: 1440,
            column_width_tw: 9026,
            column_count: 1,
            column_gap_tw: 0,
            column_widths_tw: Vec::new(),
            column_gaps_tw: Vec::new(),
            header_extent_bottom_tw: None,
            footer_extent_top_tw: None,
            title_page: false,
            hf_variants: HfVariantClamps {
                first_header_bottom_tw: None,
                first_footer_top_tw: None,
                even_header_bottom_tw: None,
                even_footer_top_tw: None,
                even_active: false,
            },
            break_kind: docx_model::SectionBreakKind::NextPage,
            grid_line_pitch_tw: None,
        }],
        paragraphs: Vec::new(),
        tables: Vec::new(),
        blocks: Vec::new(),
        notes: Notes::none(0),
        anchored_images: Vec::new(),
        textboxes: Vec::new(),
    }
}

#[test]
fn the_assembly_places_lines_by_page_and_section() {
    let (paragraphs, page) = two_paragraph_page();
    let document = assemble_document(
        &[(11906, 16838)],
        &paragraphs,
        &[page],
        &[],
        &[],
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Metadata {
            title: Some("Assembly probe".to_string()),
            ..Metadata::default()
        },
        &[],
        // G3 (lotto 32, law INLINE-WPS): no inline shapes in this
        // probe.
        &[],
        &layout_document(),
        // C3a: the no-numbering context (no section declares, no
        // shaper needed).
        &cli::compose::LineNumberCtx {
            shaper: None,
            sections: Vec::new(),
            default_font: None,
        },
        // L-PGBORDERS: no page frames in this probe.
        &[],
    )
    .expect("the assembly succeeds");

    assert_eq!(document.pages.len(), 1);
    assert_eq!(document.pages[0].width_tw, Twips::new(11906));
    assert_eq!(document.pages[0].height_tw, Twips::new(16838));
    assert_eq!(document.pages[0].lines.len(), 3);
    assert_eq!(document.metadata.title.as_deref(), Some("Assembly probe"));

    // The justified line is stretched by the e-rule (T22g):
    // N = 275 over the content, e = floor((7200 + 1 - 275)/1) =
    // 6926, split 3463/3463 over the letter and the space.
    let stretched = &document.pages[0].lines[0];
    assert_eq!(stretched.baseline_tw, Twips::new(1000));
    assert_eq!(stretched.runs.len(), 1);
    assert_eq!(
        stretched.runs[0].glyphs[0].advance_pt, 178.64,
        "the assembly applies the placement law to the letter"
    );
    assert_eq!(
        stretched.runs[0].glyphs[1].advance_pt, 175.89,
        "the assembly applies the placement law to the space"
    );

    // The last line of the paragraph is exempt.
    let last = &document.pages[0].lines[1];
    assert_eq!(last.runs[0].glyphs[0].advance_pt, 5.5);

    // The pilcrow line places no runs.
    assert!(
        document.pages[0].lines[2].runs.is_empty(),
        "a pilcrow line carries no runs"
    );
}

#[test]
fn every_page_takes_the_size_of_its_section() {
    let (paragraphs, _page) = two_paragraph_page();
    let empty = Page {
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        index: 1,
        section: 1,
        lines: Vec::new(),
        fills: Vec::new(),
        rules: Vec::new(),
        tables: Vec::new(),
        footnotes: Vec::new(),
        footnote_separators: Vec::new(),
        endnotes: Vec::new(),
        endnote_separator: None,
    };
    let document = assemble_document(
        &[(11906, 16838), (10000, 14000)],
        &paragraphs,
        &[empty],
        &[],
        &[],
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Metadata::default(),
        &[],
        // G3 (lotto 32, law INLINE-WPS): no inline shapes in this
        // probe.
        &[],
        &layout_document(),
        // C3a: the no-numbering context.
        &cli::compose::LineNumberCtx {
            shaper: None,
            sections: Vec::new(),
            default_font: None,
        },
        // L-PGBORDERS: no page frames in this probe.
        &[],
    )
    .expect("the assembly succeeds");
    assert_eq!(document.pages[0].width_tw, Twips::new(10000));
    assert_eq!(document.pages[0].height_tw, Twips::new(14000));
}

// The library entry point (the I-12 surface, T14): pinned here so
// the signature cannot drift silently. Its behavior - the whole
// pipeline on real documents - is the L3 gate's territory (bench
// feature), not an L1 concern. The T12 `convert` entry point is
// gone: `run` owns the same behavior (single-document form), and
// `run_with` is the injected-engine half the hermetic suite
// exercises.
#[test]
fn run_is_a_typed_entry_point() {
    fn accepts<T: std::error::Error + Send + Sync + 'static>() {}
    accepts::<cli::ConvertError>();
    let _: fn(std::vec::IntoIter<std::ffi::OsString>) -> std::process::ExitCode = cli::run;
}

#[test]
fn glyph_widths_floor_from_the_font_units() {
    // The I-07 amendment law (T22g): the natural advance in font
    // units scaled by the units-per-em, FLOORED - the /W law of the
    // golden master (ENG-13: 1050 units at 2048 upem -> 512, where
    // the pt-based rounding of T12 gave 513).
    assert_eq!(cli::compose::glyph_width_units(1050, 2048), 512);
    assert_eq!(cli::compose::glyph_width_units(500, 1000), 500);
    // The floor, both directions.
    assert_eq!(cli::compose::glyph_width_units(2047, 2048), 999);
    assert_eq!(cli::compose::glyph_width_units(2050, 2048), 1000);
}
