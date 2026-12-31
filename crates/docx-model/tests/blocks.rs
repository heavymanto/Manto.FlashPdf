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
//! the block-level vocabulary — paragraphs, runs, tables, images —
//! and the assembly of a full document.

use std::collections::BTreeMap;

use docx_model::{
    Alignment, Block, Border, BorderStyle, BreakKind, CellBorderDecls, CellMarginDecls, Color,
    ColumnLayout, Dimensions, DocProperties, Document, Feature, FieldRef, FootnoteId,
    FootnoteNumRestart, HeadersFooters, Hyperlink, ImageRef, Indent, LineSpacing, Margins,
    NumberingRef, Orientation, PageNumFmt, PageSetup, Paragraph, ParagraphProps, Run, RunContent,
    RunProps, Section, SectionBreakKind, SkippedElement, Stage, TabAlignment, TabLeader, TabStop,
    Table, TableBorders, TableCell, TableLook, TableProps, TableRow, TableWidth, UnderlineStyle,
    UnsupportedFeature, VAlign, VMerge, VertAlign, WrapKind,
};
use mantoconvert_units::{Emu, HalfPoints, Twips};

#[test]
fn paragraph_carries_style_props_and_tabs() {
    let paragraph = Paragraph {
        style_id: Some("Heading1".to_owned()),
        mark: None,
        mark_revision: false,
        after_toc_field: false,
        props: ParagraphProps {
            border_top: None,
            border_left: None,
            border_right: None,
            border_between: false,
            border_between_inherited: false,
            indent_chars: Default::default(),
            shading: None,
            after_autospacing: None,
            before_autospacing: None,
            before_declared_directly: false,
            alignment: Some(Alignment::Justify),
            line_spacing: Some(LineSpacing::Multiple(1.15)),
            spacing_before: Some(Twips::new(240)),
            spacing_after: Some(Twips::new(120)),
            indent: Some(Indent {
                left: Some(Twips::new(720)),
                right: None,
                first_line: Some(Twips::new(360)),
                hanging: None,
            }),
            contextual_spacing: None,
            snap_to_grid: None,
            suppress_auto_hyphens: None,
            mark_revision: false,
            page_break_before: Some(true),
            keep_with_next: true,
            keep_lines: true,
            frame: None,
            widow_control: Some(false),
            numbering: Some(NumberingRef {
                num_id: 3,
                level: 1,
            }),
            tabs: vec![TabStop {
                position: Twips::new(7200),
                alignment: TabAlignment::Right,
                leader: Some(TabLeader::Dots),
            }],
            border_bottom: None,
        },
        runs: Vec::new(),
    };
    assert_eq!(paragraph.style_id.as_deref(), Some("Heading1"));
    let props = &paragraph.props;
    assert!(matches!(props.alignment, Some(Alignment::Justify)));
    assert!(matches!(
        props.line_spacing,
        Some(LineSpacing::Multiple(f)) if (f - 1.15).abs() < 1e-6
    ));
    assert_eq!(props.spacing_after, Some(Twips::new(120)));
    assert_eq!(props.indent.as_ref().unwrap().left, Some(Twips::new(720)));
    assert_eq!(
        props.indent.as_ref().unwrap().first_line,
        Some(Twips::new(360))
    );
    assert_eq!(props.page_break_before, Some(true));
    assert!(props.keep_with_next);
    assert!(props.keep_lines);
    assert_eq!(props.contextual_spacing, None);
    assert_eq!(props.widow_control, Some(false));
    assert_eq!(props.numbering.as_ref().unwrap().num_id, 3);
    assert_eq!(props.numbering.as_ref().unwrap().level, 1);
    assert_eq!(props.tabs[0].position, Twips::new(7200));
    assert!(matches!(props.tabs[0].alignment, TabAlignment::Right));
    assert!(matches!(props.tabs[0].leader, Some(TabLeader::Dots)));
}

#[test]
fn line_spacing_covers_the_three_rules() {
    // R-02: exact / at_least / multiple.
    assert!(matches!(
        LineSpacing::Exact(Twips::new(276)),
        LineSpacing::Exact(t) if t == Twips::new(276)
    ));
    assert!(matches!(
        LineSpacing::AtLeast(Twips::new(240)),
        LineSpacing::AtLeast(t) if t == Twips::new(240)
    ));
    assert!(matches!(
        LineSpacing::Multiple(1.5),
        LineSpacing::Multiple(f) if f == 1.5
    ));
}

#[test]
fn run_carries_formatting() {
    let run = Run {
        style_id: Some("Emphasis".to_owned()),
        revision: None,
        hidden: false,
        custom_note_mark: false,
        opens_portion: false,
        run_in: false,
        props: RunProps {
            bold: Some(true),
            italic: Some(false),
            underline: Some(UnderlineStyle::Double),
            font_family: Some("Georgia".to_owned()),
            font_theme: None,
            font_size: Some(HalfPoints::new(21)),
            color: Some(Color {
                r: 0x1F,
                g: 0x49,
                b: 0x7D,
            }),
            highlight: Some(Color {
                r: 0xFF,
                g: 0xFF,
                b: 0x00,
            }),
            vert_align: Some(VertAlign::Subscript),
            position: None,
            position_base: None,
            color_auto: false,
            tracking: None,
            kern: None,
            caps: None,
            small_caps: None,
            text_scale: None,
            language: None,
            font_size_cs: None,
            bold_cs: None,
            italic_cs: None,
            font_family_cs: None,
            font_family_east_asia: None,
            font_theme_east_asia: None,
            font_hint: None,
        },
        content: vec![RunContent::Text("rare".to_owned())],
    };
    assert_eq!(run.style_id.as_deref(), Some("Emphasis"));
    assert_eq!(run.props.bold, Some(true));
    assert_eq!(run.props.italic, Some(false));
    assert!(matches!(run.props.underline, Some(UnderlineStyle::Double)));
    assert_eq!(run.props.font_family.as_deref(), Some("Georgia"));
    assert_eq!(run.props.font_size, Some(HalfPoints::new(21)));
    assert_eq!(
        run.props.color,
        Some(Color {
            r: 0x1F,
            g: 0x49,
            b: 0x7D
        })
    );
    assert!(matches!(run.props.vert_align, Some(VertAlign::Subscript)));
}

#[test]
fn run_content_covers_the_contract_kinds() {
    let contents = [
        RunContent::Text("hello".to_owned()),
        RunContent::Break(BreakKind::Page),
        RunContent::Tab,
        RunContent::Image(ImageRef {
            part: "word/media/image1.png".to_owned(),
            dimensions: Dimensions {
                width: Emu::new(1_905_000),
                height: Emu::new(1_428_750),
            },
            wrap: WrapKind::Inline,
            dist_left: Emu::new(0),
            dist_right: Emu::new(0),
            src_rect: None,
            group_member: false,
        }),
        RunContent::Hyperlink(Hyperlink {
            target: "https://example.com/page".to_owned(),
            external: true,
            in_toc: false,
            runs: vec![Run {
                style_id: None,
                revision: None,
                hidden: false,
                custom_note_mark: false,
                opens_portion: false,
                run_in: false,
                props: RunProps::default(),
                content: vec![RunContent::Text("link text".to_owned())],
            }],
        }),
        RunContent::Field(FieldRef {
            instruction: "PAGE".to_owned(),
        }),
        RunContent::FootnoteRef(FootnoteId(2)),
    ];
    assert!(matches!(&contents[0], RunContent::Text(t) if t == "hello"));
    assert!(matches!(&contents[1], RunContent::Break(BreakKind::Page)));
    assert!(matches!(&contents[2], RunContent::Tab));
    match &contents[3] {
        RunContent::Image(image) => {
            assert_eq!(image.part, "word/media/image1.png");
            assert_eq!(image.dimensions.width, Emu::new(1_905_000));
            assert_eq!(image.dimensions.height, Emu::new(1_428_750));
            assert!(matches!(image.wrap, WrapKind::Inline));
        }
        other => panic!("expected image, got {other:?}"),
    }
    match &contents[4] {
        RunContent::Hyperlink(link) => {
            assert_eq!(link.target, "https://example.com/page");
            assert!(link.external);
            assert_eq!(link.runs.len(), 1);
        }
        other => panic!("expected hyperlink, got {other:?}"),
    }
    assert!(matches!(
        &contents[5],
        RunContent::Field(field) if field.instruction == "PAGE"
    ));
    assert!(matches!(&contents[6], RunContent::FootnoteRef(id) if id.0 == 2));
}

#[test]
fn table_carries_grid_merges_borders_and_nested_blocks() {
    let table = Table {
        grid: vec![Twips::new(4675), Twips::new(4675)],
        rows: vec![
            TableRow {
                cells: vec![TableCell {
                    grid_span: 2,
                    v_merge: VMerge::Restart,
                    shd: None,
                    solid_shd: None,
                    shd_declared: false,
                    width: TableWidth::Auto,
                    borders: CellBorderDecls::default(),
                    cell_margins: CellMarginDecls::default(),
                    v_align: VAlign::Top,
                    text_direction: None,
                    absent: false,
                    content: vec![Block::Paragraph(Paragraph::default())],
                }],
                tr_height: None,
                tbl_header: false,
                cant_split: false,
            },
            TableRow {
                cells: vec![
                    TableCell {
                        grid_span: 1,
                        v_merge: VMerge::Continue,
                        shd: None,
                        solid_shd: None,
                        shd_declared: false,
                        width: TableWidth::Auto,
                        borders: CellBorderDecls::default(),
                        cell_margins: CellMarginDecls::default(),
                        v_align: VAlign::Top,
                        text_direction: None,
                        absent: false,
                        content: Vec::new(),
                    },
                    TableCell {
                        grid_span: 1,
                        v_merge: VMerge::None,
                        shd: Some(Color {
                            r: 0xF2,
                            g: 0xDC,
                            b: 0xDB,
                        }),
                        solid_shd: None,
                        shd_declared: false,
                        width: TableWidth::Fixed(Twips::new(4675)),
                        borders: CellBorderDecls::default(),
                        cell_margins: CellMarginDecls::default(),
                        v_align: VAlign::Top,
                        text_direction: None,
                        absent: false,
                        // Nested tables live in the structure
                        // (I-02 decision 3); rendering decides later.
                        content: vec![Block::Table(Table {
                            grid: vec![Twips::new(2000)],
                            rows: Vec::new(),
                            style_id: None,
                            props: TableProps::default(),
                        })],
                    },
                ],
                tr_height: None,
                tbl_header: false,
                cant_split: false,
            },
        ],
        style_id: Some("Grigliatabella".to_owned()),
        props: TableProps {
            floating: None,
            alignment: None,
            look: TableLook::default(),
            width: TableWidth::Fixed(Twips::new(9350)),
            borders: TableBorders {
                top: Some(Border {
                    style: BorderStyle::Single,
                    size_eighths: 4,
                    color: Some(Color {
                        r: 0x00,
                        g: 0x00,
                        b: 0x00,
                    }),
                }),
                ..TableBorders::default()
            },
            indent: None,
            cell_margins: CellMarginDecls::default(),
        },
    };
    assert_eq!(table.grid.len(), 2);
    assert_eq!(table.rows[0].cells[0].grid_span, 2);
    assert!(matches!(table.rows[0].cells[0].v_merge, VMerge::Restart));
    assert!(matches!(table.rows[1].cells[0].v_merge, VMerge::Continue));
    assert!(matches!(table.rows[1].cells[1].v_merge, VMerge::None));
    assert!(matches!(
        &table.rows[1].cells[1].content[0],
        Block::Table(_)
    ));
    assert!(matches!(
        table.rows[0].cells[0].content[0],
        Block::Paragraph(_)
    ));
    assert!(matches!(
        table.props.width,
        TableWidth::Fixed(t) if t == Twips::new(9350)
    ));
    assert!(matches!(
        table.props.borders.top.as_ref().unwrap().style,
        BorderStyle::Single
    ));
    assert_eq!(table.props.borders.top.as_ref().unwrap().size_eighths, 4);
    assert_eq!(table.style_id.as_deref(), Some("Grigliatabella"));
    assert_eq!(
        table.rows[1].cells[1].shd,
        Some(Color {
            r: 0xF2,
            g: 0xDC,
            b: 0xDB
        })
    );
    assert_eq!(
        table.rows[1].cells[1].width,
        TableWidth::Fixed(Twips::new(4675))
    );
}

#[test]
fn image_is_a_lazy_part_reference() {
    // I-02 decision 4: the bytes stay in the package; the model
    // carries the reference and the declared dimensions only.
    let image = ImageRef {
        part: "word/media/image2.png".to_owned(),
        dimensions: Dimensions {
            width: Emu::new(952_500),
            height: Emu::new(952_500),
        },
        wrap: WrapKind::Inline,
        dist_left: Emu::new(0),
        dist_right: Emu::new(0),
        src_rect: None,
        group_member: false,
    };
    assert_eq!(image.part, "word/media/image2.png");
    assert_eq!(image.dimensions.width, Emu::new(952_500));
    assert_eq!(image.dimensions.height, Emu::new(952_500));
    assert!(matches!(image.wrap, WrapKind::Inline));
}

#[test]
fn full_document_assembles() {
    let document = Document::from_parts(
        vec![Section {
            page: PageSetup {
                width: Twips::new(11_906),
                height: Twips::new(16_838),
                orientation: Orientation::Portrait,
                margins: Margins::default(),
            },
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
            body: vec![
                Block::Paragraph(Paragraph {
                    style_id: None,
                    mark: None,
                    mark_revision: false,
                    after_toc_field: false,
                    props: ParagraphProps::default(),
                    runs: vec![Run {
                        style_id: None,
                        revision: None,
                        hidden: false,
                        custom_note_mark: false,
                        opens_portion: false,
                        run_in: false,
                        props: RunProps::default(),
                        content: vec![RunContent::Text("body text".to_owned())],
                    }],
                }),
                Block::Table(Table::default()),
            ],
        }],
        DocProperties {
            title: Some("Full assembly".to_owned()),
            author: None,
            subject: None,
        },
        vec![UnsupportedFeature {
            feature: Feature::Table,
            stage: Stage::Parser,
            location: "body[1]".to_owned(),
        }],
        vec![SkippedElement {
            element: "w:bookmarkStart".to_owned(),
            count: 4,
        }],
        BTreeMap::new(),
        Vec::new(),
        Vec::new(),
    );
    assert_eq!(document.sections[0].body.len(), 2);
    assert!(matches!(
        &document.sections[0].body[0],
        Block::Paragraph(p) if p.runs.len() == 1
    ));
    assert!(matches!(&document.sections[0].body[1], Block::Table(_)));
    assert_eq!(document.unsupported_features().len(), 1);
    assert!(matches!(
        document.unsupported_features()[0].feature,
        Feature::Table
    ));
    assert_eq!(document.skipped_elements()[0].count, 4);
}
