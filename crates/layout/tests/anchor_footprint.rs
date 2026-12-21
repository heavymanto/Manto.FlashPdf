//! L-TBLROW-112 (RED): a row whose `atLeast` height is smaller than the
//! footprint of a margin-relative anchor placed in one of its cells
//! grows to that footprint (the L4-112 probe: declared 844 tw, anchor
//! posOffsetV 46990 EMU + cy 903605 EMU = 1497 tw; the title below
//! sits at 716.34 pt only when the row measures 1497 tw).

use docx_model::{HeightRule, TrHeight, VAlign};
use layout::{
    paginate, Document, FlowBlock, Notes, SectionFrame, TableCellFlow, TableFlow, TableRowFlow,
};
use mantoconvert_units::Twips;

fn frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw: 1000,
        column_width_tw: 6000,
        column_count: 1,
        column_gap_tw: 0,
        column_widths_tw: Vec::new(),
        header_extent_bottom_tw: None,
        footer_extent_top_tw: None,
        title_page: false,
        hf_variants: Default::default(),
    }
}

fn anchored_row(tr_val: i32, footprint: Option<i32>) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: Vec::new(),
            blocks: Vec::new(),
            v_align: VAlign::Top,
            vmerge_host: false,
        }],
        tr_height: Some(TrHeight {
            val: Twips::new(tr_val),
            rule: HeightRule::AtLeast,
        }),
        tbl_header: false,
        cant_split: false,
        border_top_tw: 0,
        cells_top_tw: 0,
        own_border_top_tw: 0,
        cells_own_top_tw: 0,
        border_bottom_tw: 0,
        cells_bottom_tw: 0,
        margin_top_tw: 0,
        margin_bottom_tw: 0,
        has_empty_cell: true,
        anchor_footprint_tw: footprint,
    }
}

fn document(tr_val: i32, footprint: Option<i32>) -> Document {
    Document {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        spacing_sum: false,
        vml_lines: Vec::new(),
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        sections: vec![frame()],
        notes: Notes::none(0),
        paragraphs: Vec::new(),
        tables: vec![TableFlow {
            floating_y_tw: None,
            top_float: None,
            section: 0,
            border_bottom_tw: 0,
            left_offset_tw: 0,
            grid: vec![6000],
            entry_bt_tw: 0,
            rows: vec![anchored_row(tr_val, footprint)],
            nested: None,
        }],
        blocks: vec![FlowBlock::Table(0)],
    }
}

fn first_row_height(tr_val: i32, footprint: Option<i32>) -> i32 {
    let pages = paginate(&document(tr_val, footprint)).expect("a valid document must paginate");
    pages[0].tables[0].rows[0].height_tw
}

#[test]
fn a_row_grows_to_a_margin_anchor_footprint_beyond_its_atleast_height() {
    // Arrange: declared 844 tw, footprint 1497 tw (the L4-112 law).
    // Act + Assert: the row measures the footprint, not the declared 844.
    assert_eq!(first_row_height(844, Some(1497)), 1497);
}

#[test]
fn without_a_footprint_the_atleast_height_still_rules() {
    assert_eq!(first_row_height(844, None), 844);
}

#[test]
fn a_footprint_below_the_atleast_height_changes_nothing() {
    assert_eq!(first_row_height(844, Some(500)), 844);
}
