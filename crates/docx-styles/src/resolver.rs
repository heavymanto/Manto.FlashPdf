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

//! The resolver (I-03): the immutable style tables of one package
//! and the two pure resolution calls. Construction reads the parts
//! once, scans the style references of the document part and
//! precomputes one merge per referenced style (docDefaults + its
//! `basedOn` chain, root to leaf), so [`Styles::resolve_paragraph`]
//! and [`Styles::resolve_run`] only fold the last levels (R-01
//! par. 4).
//!
//! The character layers (the default character style, a `w:rStyle`)
//! overlay the chain declarations of the character style only:
//! docDefaults enters the cascade exactly once, at the bottom, and
//! re-overlaying it there would let the document defaults override
//! the paragraph style (a run of a Title paragraph must keep the
//! Title size, not fall back to the docDefaults size).
//!
//! The report is complete after construction: notes and dropped
//! counts cover the closure of the document references (I-03
//! extension, 9 Nov 2026); the resolution adds nothing.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use docx_model::{
    Color, Indent, Paragraph, ParagraphProps, Run, RunContent, RunProps, Table, TableBorders,
};
use mantoconvert_units::{HalfPoints, Twips};
use ooxml_pkg::{Package, RelKind, TargetMode};
use quick_xml::events::Event;

use crate::cascade::{CascadeParagraph, CascadeRun, CascadeTable, SlotRef};
use crate::error::StylesError;
use crate::numbering::NumberingInstance;
use crate::part::{self, Declaration, RawStyle, StylesPart};
use crate::report::{StyleNote, StyleReport, StyleType, ThemeSlot};
use crate::theme::{Theme, ThemeFontLangs, theme_font_langs};
use crate::xml::{Scanner, attribute, attribute_u32};

/// The names of the styles of the note marks (`w:style/w:name`).
const FOOTNOTE_MARK: &str = "footnote reference";
const ENDNOTE_MARK: &str = "endnote reference";

fn is_note_reference(name: &str) -> bool {
    [FOOTNOTE_MARK, ENDNOTE_MARK].contains(&name)
}

/// Styles and theme of one package, ready for resolution (I-03):
/// built once per document, immutable, `Send + Sync`.
pub struct Styles {
    report: StyleReport,
    theme: Theme,
    /// Precomputed merges per style id (referenced styles and
    /// defaults only: what the document can reach).
    entries: HashMap<String, StyleEntry>,
    default_paragraph: Option<String>,
    default_character: Option<String>,
    /// The default table style (T17b): what a table without a
    /// `w:tblStyle` - or with an unknown one - resolves through.
    default_table: Option<String>,
    /// docDefaults (empty when the styles part is missing).
    base_paragraph: CascadeParagraph,
    base_run: CascadeRun,
    /// Whether a table style takes the size of a text of `Normal` at 11
    /// or 12 points (L-NORMALSIZE, R-44).
    table_size_over_normal: bool,
    /// G3 L-FONTTABLE (b): the raw font graph, document order - one
    /// node per parsed style with its own ascii slot declaration and
    /// its `basedOn` parent (the merge chains are precomputed per
    /// referenced style, but the class-inheritance law walks the
    /// declarations in ORDER: the first literal below the request
    /// point, which the merged overlays cannot answer). Every parsed
    /// style keeps a node, referenced or not: a chain parent outside
    /// the document's closure still declares a literal.
    font_slots: Vec<FontSlotNode>,
    /// The font-graph index: style id → node, first declaration
    /// wins on duplicate ids (the `index_styles` semantics).
    font_slots_by_id: HashMap<String, usize>,
    /// The numbering index (T16b, I-03 amendment): every numId
    /// `word/numbering.xml` defines, with the levels of its
    /// abstractNum and the startOverride table. Every other numId -
    /// including 0 - dangles and suppresses the style-chain indent
    /// of its paragraphs (R-05 par. 4.6 errata, T12f); a defined
    /// numId takes the level geometry (T16b). Empty when the part
    /// is missing: everything dangles.
    numberings: HashMap<u32, NumberingInstance>,
}

/// One node of the raw font graph (G3 L-FONTTABLE (b)): a style's
/// own ascii slot declaration and its `basedOn` parent.
struct FontSlotNode {
    id: String,
    based_on: Option<String>,
    ascii: Option<SlotRef>,
}

/// One precomputed style (I-03: chains merged at construction).
struct StyleEntry {
    style_type: StyleType,
    /// The display name (`w:name`): read by the exact-name laws
    /// (G3 L-HLSZ - the "Hyperlink" character style).
    name: Option<String>,
    /// docDefaults + `basedOn` chain, paragraph side.
    para_merge: CascadeParagraph,
    /// docDefaults + `basedOn` chain, run side: where the runs of
    /// a paragraph with this style start (R-01 par. 4.2.3).
    run_base: CascadeRun,
    /// What a `w:rStyle` toward this style overlays on top of the
    /// paragraph base: the chain declarations of the style itself,
    /// with the linked character style's chain on top for a
    /// paragraph style (D4). No docDefaults in here - it already
    /// sits at the bottom of the base.
    char_overlay: CascadeRun,
    /// The `basedOn` chain alone, run side: what stands above the table
    /// style in a cell (L-TBLSTYLETEXT).
    run_chain: CascadeRun,
    /// What the style itself declares, without its parents
    /// (L-TBLSTYLETEXT).
    own_run: CascadeRun,
    /// The chain declarations only, root to leaf (T17b): the
    /// underlay a cell paragraph resolves on top of - docDefaults
    /// sits below it, the paragraph style chain above.
    para_chain: CascadeParagraph,
    /// The indent this style's list resolves on top of the numbering
    /// level (law L-LISTIND, see [`overlay_list_indent`]).
    list_indent: Indent,
    /// The `w:tblPr` merge of the chain (T17b): borders, cell
    /// margins and indent of the table style.
    table: CascadeTable,
}

/// The resolved formatting of one table (T17b, I-03 amendment;
/// T28j: the direct declarations fuse over the chain): what
/// [`Styles::resolve_table`] returns. The borders reuse the I-02
/// vocabulary - a side declared in the table's `w:tblPr` wins over
/// the chain, per side, `none` included (law L1); the cell margins
/// always carry four sides (law L5: a direct side wins, the chain
/// fills when it declares all four, the ECMA-376 defaults
/// 0/108/0/08 fill the rest); the indent is wholesale (law L4: a
/// direct declaration wins).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TableResolution {
    pub borders: TableBorders,
    pub cell_margins: CellMargins,
    pub indent: Option<Twips>,
    /// C3c (G3, law L-TFFLOATX): the `w:tblStyle` reference
    /// reached a real table style - the floating-table border law
    /// reads it (a resolved reference floats the border at the
    /// filo plus the indent, no cellMar subtraction).
    pub style_resolves: bool,
    /// The conditional formats of the style chain (DOCX-NEW2 causa
    /// C5a/C5b, laws L-BAND1..3): the `w:tblStylePr` blocks per
    /// condition - the closest style of the chain declaring a
    /// condition wins it. The table's `w:tblLook` (I-02) selects
    /// which conditions apply; a resolution without conditional
    /// formats carries all-empty props.
    pub conditional: TableConditional,
}

/// The run properties one `w:tblStylePr` condition declares (C5b):
/// they underlay the cell runs of the rows/columns the look
/// selects - the paragraph-style chain and the direct properties
/// win (Word's precedence).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableCondProps {
    /// The cell fill (`w:tcPr/w:shd`, C5a).
    pub shd: Option<Color>,
    /// `w:b` of the condition's `w:rPr`.
    pub bold: Option<bool>,
    /// `w:i` of the condition's `w:rPr` (L-CONDORDER, R-44).
    pub italic: Option<bool>,
    /// `w:caps` of the condition's `w:rPr` (L-CONDORDER, R-44).
    pub caps: Option<bool>,
    /// `w:color` of the condition's `w:rPr`.
    pub color: Option<Color>,
    /// `w:sz` of the condition's `w:rPr` (L-TBLSTYLETEXT, R-44).
    pub font_size: Option<HalfPoints>,
    /// The ascii slot of its `w:rFonts` (L-TBLSTYLETEXT).
    pub(crate) ascii: Option<SlotRef>,
    /// The table style whose own `w:rPr` underlies the text of every cell
    /// (L-TBLSTYLETEXT). Only on [`TableConditional::whole`].
    pub style_id: Option<String>,
    /// The condition's `w:tcBorders/w:insideH` (C5c, law
    /// L-BT-SUPPRESS): a declared side - `nil` included - replaces
    /// the table's for the rows the condition covers; the row's bt
    /// and the drawn filetti follow.
    pub inside_h: Option<docx_model::Border>,
    /// The condition's `w:tcBorders/w:bottom` (C5c-bis, the
    /// boundary law): the DEPARTING row's own bottom filetto - it
    /// owns the boundary with the row below (the firstRow of
    /// MediumShading1 declares `bottom sz8` and LibreOffice charges
    /// it there, the personnel replica's first step).
    pub bottom: Option<docx_model::Border>,
    /// The condition's `w:trPr/w:tblHeader` (G3 lotto 33, law
    /// L-TBLHEADER-STYLE, verbale `TMP\g3\wt-wrapcella\verbale.md`
    /// RED-2): row 0 of a table whose look-selected firstRow
    /// condition declares it repeats at the top of every
    /// continuation page, like a direct `w:tblHeader` (the T28c
    /// machine). `None` = the condition's `w:trPr` does not
    /// declare it (a nearer block without it inherits the chain's,
    /// per-field nearest-wins); `Some(false)` = an explicit
    /// `w:val="0"` (the PBB value precedent). Parsed for every
    /// condition, consumed from firstRow only (the L4-161
    /// DHSCtable measurement).
    pub tbl_header: Option<bool>,
    /// The condition's `w:pPr/w:keepNext` (law L-CONDKEEP): it
    /// underlays the paragraph style of the cells it covers.
    pub keep_next: Option<bool>,
}

impl TableCondProps {
    /// Whether the condition changes the text of its cells.
    pub fn formats_text(&self) -> bool {
        self.bold.is_some()
            || self.italic.is_some()
            || self.caps.is_some()
            || self.color.is_some()
            || self.font_size.is_some()
            || self.ascii.is_some()
            || self.style_id.is_some()
    }

    /// Takes the text properties this condition leaves open from the
    /// next one in the order of L-CONDORDER (R-44).
    pub fn fill_text_from(&mut self, next: &TableCondProps) {
        self.bold = self.bold.or(next.bold);
        self.italic = self.italic.or(next.italic);
        self.caps = self.caps.or(next.caps);
        self.color = self.color.or(next.color);
        self.font_size = self.font_size.or(next.font_size);
        self.ascii = self.ascii.take().or_else(|| next.ascii.clone());
        self.style_id = self.style_id.take().or_else(|| next.style_id.clone());
    }
}

/// The conditional formats of a table style (I-03, DOCX-NEW2 cause
/// C5a/C5b): one slot per `w:tblStylePr` condition. Default props =
/// the condition is not declared (the look selecting it changes
/// nothing).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableConditional {
    /// The style itself, below every condition (L-TBLSTYLETEXT, R-44).
    pub whole: TableCondProps,
    /// `w:tblStylePr w:type="firstRow"`.
    pub first_row: TableCondProps,
    /// `w:tblStylePr w:type="lastRow"`.
    pub last_row: TableCondProps,
    /// `w:tblStylePr w:type="firstCol"`.
    pub first_col: TableCondProps,
    /// `w:tblStylePr w:type="lastCol"`.
    pub last_col: TableCondProps,
    /// `w:tblStylePr w:type="band1Horz"`.
    pub band1_horz: TableCondProps,
    /// `w:tblStylePr w:type="band2Horz"`.
    pub band2_horz: TableCondProps,
    /// `w:tblStylePr w:type="band1Vert"`.
    pub band1_vert: TableCondProps,
    /// `w:tblStylePr w:type="band2Vert"`.
    pub band2_vert: TableCondProps,
}

/// The resolved cell margins of a table (T17b/T28j): the four
/// sides, in twips. The default is the ECMA-376 table default
/// (law L8 of the T28j passo 0: top 0, left 108, bottom 0, right
/// 108) - what nothing declares resolves to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellMargins {
    pub top: Twips,
    pub bottom: Twips,
    pub left: Twips,
    pub right: Twips,
}

impl Default for CellMargins {
    fn default() -> Self {
        CellMargins {
            top: Twips::new(0),
            bottom: Twips::new(0),
            left: Twips::new(108),
            right: Twips::new(108),
        }
    }
}

/// How the document part references a style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RefKind {
    Paragraph,
    Run,
    Table,
}

impl Styles {
    /// Open `word/styles.xml` and the theme of one package (I-03).
    /// Missing parts are not errors: the resolution works on
    /// direct properties only and the report carries the notes.
    /// The style references of the document part are scanned here,
    /// so the report is complete when construction ends and the
    /// resolution stays pure.
    pub fn from_package(pkg: &Package) -> Result<Styles, StylesError> {
        let mut report = StyleReport::default();

        // The theme part, when related: it resolves the `w:rFonts`
        // references (R-01 par. 4.4). The themeFontLang bindings of
        // the settings part (L-MAJORBIDI, L-EATHEME) travel with it:
        // the theme references resolve the per-script entries keyed
        // by those languages. The settings part is
        // optional - unreadable or absent means no binding, never
        // a construction error.
        let (langs, table_size_over_normal) = pkg
            .settings_part()
            .and_then(|part| {
                let xml = read_as_text(pkg, &part.name).ok()?;
                let langs = theme_font_langs(&xml, &part.name);
                Some((langs, !overrides_table_style_size(&xml, &part.name)))
            })
            .unwrap_or_else(|| (ThemeFontLangs::default(), true));
        let theme = match pkg.theme_part() {
            Some(part) => {
                let xml = read_as_text(pkg, &part.name)?;
                Theme::parse(&xml, &part.name, langs)?
            }
            None => Theme::empty(),
        };

        // The styles part: optional in OOXML, canonical fallback
        // through the package layer (I-01).
        let parsed = match pkg.styles_part() {
            Some(part) => {
                let xml = read_as_text(pkg, &part.name)?;
                Some(part::parse(&xml, &part.name)?)
            }
            None => {
                report.note(StyleNote::StylesPartMissing);
                None
            }
        };

        // Style references of the document part (I-03 Q1: the
        // report is built here, `resolve_*` never notes).
        let references = scan_references(pkg)?;

        let IndexedStyles {
            defaults,
            styles,
            default_paragraph,
            default_character,
            default_table,
            by_id,
        } = index_styles(parsed, &mut report);

        // Roots of the closure: every referenced style (found or
        // not) plus the defaults of the two types the cascade
        // uses. Unknown references note and fall back at
        // resolution (D2); wrong types note too (R-01 par. 5, D4).
        let mut roots: Vec<usize> = Vec::new();
        let mut in_roots: HashSet<usize> = HashSet::new();
        for (kind, id) in &references {
            match by_id.get(id.as_str()) {
                None => report.note(StyleNote::UnknownStyleRef {
                    style_id: id.clone(),
                }),
                Some(&index) => {
                    note_wrong_type(&mut report, *kind, &styles[index]);
                    if in_roots.insert(index) {
                        roots.push(index);
                    }
                }
            }
        }
        for id in [&default_paragraph, &default_character, &default_table]
            .into_iter()
            .flatten()
        {
            if let Some(&index) = by_id.get(id.as_str())
                && in_roots.insert(index)
            {
                roots.push(index);
            }
        }

        // Chains of the roots, leaf first: cycles truncate at the
        // first repeated style, missing parents end the walk (D3).
        // Every member joins the closure (its declarations count).
        let mut closure: HashSet<usize> = HashSet::new();
        let mut chains: Vec<Vec<usize>> = Vec::with_capacity(roots.len());
        for &root in &roots {
            let path = walk_chain(root, &styles, &by_id, &mut report);
            closure.extend(path.iter().copied());
            chains.push(path);
        }

        // The transparency report: dropped declarations and
        // declaration-level notes of the closure plus docDefaults
        // (deduplicated per variant, I-03 extension).
        for (index, style) in styles.iter().enumerate() {
            if closure.contains(&index) {
                collect_declaration(&mut report, &style.declaration, &theme);
            }
        }
        collect_declaration(&mut report, &defaults, &theme);

        // L-NOTEMARK (R-27): the mark of a note resolves through the
        // style of its kind even when nothing refers to it.
        for (index, style) in styles.iter().enumerate() {
            if style.name.as_deref().is_some_and(is_note_reference) && in_roots.insert(index) {
                roots.push(index);
                chains.push(walk_chain_silently(index, &styles, &by_id));
            }
        }

        // Precomputed merges, one entry per root.
        let mut entries = HashMap::with_capacity(roots.len());
        for (&root, path) in roots.iter().zip(&chains) {
            let style = &styles[root];
            // The chain declarations only, root to leaf: the
            // character layers overlay these; docDefaults enters
            // the cascade once, at the bottom.
            let mut para_chain = CascadeParagraph::default();
            let mut list_indent = Indent::default();
            let mut run_chain = CascadeRun::default();
            let mut table_chain = CascadeTable::default();
            for &index in path.iter().rev() {
                para_chain.overlay(&styles[index].declaration.paragraph);
                overlay_list_indent(&mut list_indent, &styles[index].declaration.paragraph);
                run_chain.overlay(&styles[index].declaration.run);
                // L-POSITION (R-04): a paragraph style's position is a
                // share of the size the style has at that point.
                if style.style_type == StyleType::Paragraph
                    && styles[index].declaration.run.position.is_some()
                {
                    run_chain.position_base = run_chain.font_size.or(defaults.run.font_size);
                }
                table_chain.overlay(&styles[index].declaration.table);
            }
            let mut para_merge = defaults.paragraph.clone();
            para_merge.overlay(&para_chain);
            let mut run_base = defaults.run.clone();
            run_base.overlay(&run_chain);
            // D4: an rStyle toward a paragraph style resolves
            // through the linked character style. Without a link
            // (or toward a missing one) the paragraph style's own
            // run formatting applies - untested path, documented
            // in the T08 report.
            let mut char_overlay = run_chain.clone();
            if style.style_type == StyleType::Paragraph
                && let Some(link) = &style.link
                && let Some(&linked) = by_id.get(link.as_str())
            {
                let link_path = walk_chain_silently(linked, &styles, &by_id);
                let mut linked_chain = CascadeRun::default();
                for &index in link_path.iter().rev() {
                    linked_chain.overlay(&styles[index].declaration.run);
                }
                char_overlay.overlay(&linked_chain);
            }
            entries.insert(
                style.id.clone(),
                StyleEntry {
                    style_type: style.style_type,
                    name: style.name.clone(),
                    para_merge,
                    run_base,
                    char_overlay,
                    run_chain,
                    own_run: style.declaration.run.clone(),
                    para_chain,
                    list_indent,
                    table: table_chain,
                },
            );
        }

        // The numbering part, when present: the full index of the
        // numIds it defines (T16b, I-03 amendment) feeds the indent
        // laws of R-05 par. 4.6 - the dangling suppression (T12f)
        // and the level geometry (T16b). Without the part every
        // numId dangles.
        // G3 lotto 16 (law L-NUMSTYLELINK): the OWN numPr numId of
        // every defined style - the link target an abstractNum's
        // `w:numStyleLink` resolves through. The own declaration, not
        // the basedOn merge: a numbering style carries its numId
        // itself (the L4-088 `NumbList*` shapes have no basedOn), and
        // a style whose numPr declares no numId is no link target.
        let style_num_ids: HashMap<String, u32> = styles
            .iter()
            .filter_map(|style| {
                style
                    .declaration
                    .paragraph
                    .numbering
                    .and_then(|numbering| numbering.num_id)
                    .map(|num_id| (style.id.clone(), num_id))
            })
            .collect();
        let numberings = match pkg.numbering_part() {
            Some(part) => {
                let xml = read_as_text(pkg, &part.name)?;
                let links = pkg.relationships(&part.name).unwrap_or(&[]);
                let media = |id: &str| {
                    let link = links.iter().find(|link| link.id == id);
                    link.filter(|link| link.mode == ooxml_pkg::TargetMode::Internal)
                        .map(|link| link.target.clone())
                };
                crate::numbering::parse_numberings(&xml, &part.name, &style_num_ids, &media)?
            }
            None => HashMap::new(),
        };

        // G3 L-FONTTABLE (b): the raw font graph, document order,
        // every parsed style (first declaration wins on duplicate
        // ids, the `index_styles` semantics).
        let mut font_slots: Vec<FontSlotNode> = Vec::with_capacity(styles.len());
        let mut font_slots_by_id: HashMap<String, usize> = HashMap::with_capacity(styles.len());
        for (index, style) in styles.iter().enumerate() {
            font_slots.push(FontSlotNode {
                id: style.id.clone(),
                based_on: style.based_on.clone(),
                ascii: style.declaration.run.ascii.clone(),
            });
            font_slots_by_id.entry(style.id.clone()).or_insert(index);
        }

        let mut styles = Styles {
            report,
            theme,
            entries,
            default_paragraph,
            default_character,
            default_table,
            base_paragraph: defaults.paragraph,
            base_run: defaults.run,
            table_size_over_normal,
            font_slots,
            font_slots_by_id,
            numberings,
        };
        // The transparency note counts at construction: the report
        // is complete when construction ends and the resolution
        // adds nothing (I-03 Q1).
        let suppressed = styles.count_suppressed_indents(pkg)?;
        if suppressed > 0 {
            styles
                .report
                .note(StyleNote::NumberingIndentSuppressed { count: suppressed });
        }
        Ok(styles)
    }

    /// The effective properties of one paragraph (R-01 par. 4.1):
    /// docDefaults + paragraph style chain + direct pPr.
    pub fn resolve_paragraph(&self, paragraph: &Paragraph) -> ParagraphProps {
        let entry = self.paragraph_entry(paragraph.style_id.as_deref());
        let base = entry
            .map(|entry| &entry.para_merge)
            .unwrap_or(&self.base_paragraph);
        let direct = self.with_char_indent(&paragraph.props);
        let mut props = base.finish(&direct);
        props.before_declared_directly = paragraph.props.before_declared_directly;
        // Causa C2 (law L-C2, `TMP\docx-new2\verbale-c2.md`): on a
        // document carrying a TOC field, LibreOffice resolves the
        // direct `w:spacing` before/after of the paragraphs after
        // the field from the STYLE chain - the direct values are
        // replaced, not clamped (measured with direct before
        // 0/280/320/2000: fixed at the style's 320). The exemption:
        // a paragraph without a resolved style, or whose chain
        // declares no spacing, keeps the direct values (the golden
        // renders the styleless paragraphs' direct spacing
        // unchanged).
        if paragraph.after_toc_field && entry.is_some() {
            if base.spacing_before.is_some() {
                props.spacing_before = base.spacing_before;
            }
            if base.spacing_after.is_some() {
                props.spacing_after = base.spacing_after;
            }
        }
        self.apply_numbering_indent(&direct, entry, &mut props);
        props
    }

    /// The direct properties with the indent in characters turned into
    /// twips (law L-INDCHARS, R-05): it wins over the declared ones, and a
    /// hanging part stands on top of the left one. Zero leaves the twips.
    fn with_char_indent<'a>(&self, direct: &'a ParagraphProps) -> Cow<'a, ParagraphProps> {
        let chars = direct.indent_chars;
        let of = |slot: Option<i32>| slot.filter(|count| *count != 0);
        let (left, first_line, hanging) = (of(chars.left), of(chars.first_line), of(chars.hanging));
        if (left, first_line, hanging) == (None, None, None) {
            return Cow::Borrowed(direct);
        }
        // A character is as wide as the size of the default paragraph style.
        let normal = self.default_entry(self.default_paragraph.as_deref());
        let base = normal.map_or(&self.base_run, |entry| &entry.run_base);
        let size = base.font_size.map_or(20, |size| size.get());
        // Half points are ten twips.
        let twips =
            |count: i32| Twips::new((f64::from(count) * f64::from(size) / 10.0).round() as i32);
        let mut props = direct.clone();
        let mut indent = props.indent.unwrap_or_default();
        if left.is_some() || hanging.is_some() {
            indent.left = Some(twips(left.unwrap_or(0) + hanging.unwrap_or(0)));
        }
        if let Some(count) = hanging {
            (indent.first_line, indent.hanging) = (None, Some(twips(count)));
        } else if let Some(count) = first_line {
            (indent.first_line, indent.hanging) = (Some(twips(count)), None);
        }
        props.indent = Some(indent);
        Cow::Owned(props)
    }

    /// The indent of a numbered paragraph (R-05 par. 4.6 and 4.7), in
    /// the body and in a cell alike.
    ///
    /// An effective numPr (direct or from the style chain) whose numId
    /// is 0 or absent from word/numbering.xml switches off the whole
    /// `w:ind` of the style chain; the direct indent survives (T12f). A
    /// numPr without `w:numId` is no numbering at all (R-01 par. 5).
    ///
    /// A defined numId takes the LEVEL geometry (T16b): its `left` on
    /// every line, its `firstLine` when it carries one (L-FIRSTLINE-NUM),
    /// while its `hanging` stays the marker zone. Over the level win the
    /// slots of the style that carries the list (L-LISTIND), unless the
    /// paragraph declares its own numId, and over both the direct ones.
    /// The chain `right` survives.
    fn apply_numbering_indent(
        &self,
        own: &ParagraphProps,
        entry: Option<&StyleEntry>,
        props: &mut ParagraphProps,
    ) {
        let Some(numbering) = &props.numbering else {
            return;
        };
        let Some(instance) = self.numberings.get(&numbering.num_id) else {
            props.indent = own.indent;
            return;
        };
        let direct = own.indent.unwrap_or_default();
        let style = match (own.numbering, entry) {
            (None, Some(entry)) => entry.list_indent,
            _ => Indent::default(),
        };
        // An indent of the list style, or any of the paragraph, takes the
        // slots it leaves out from the styles below the list, docDefaults
        // included, before the level (`sonda463.py`).
        let declares = |indent: &Indent| {
            indent.left.is_some() || indent.first_line.is_some() || indent.hanging.is_some()
        };
        let below = match (own.numbering, entry) {
            (None, Some(entry)) if declares(&style) || own.indent.is_some() => {
                entry.para_merge.indent.unwrap_or_default()
            }
            _ => Indent::default(),
        };
        // L-INDCHARS: zero characters without twips drop the level's slot,
        // the first line only when neither left nor right is declared, and
        // the one of the style comes back.
        let zero = |chars: Option<i32>| chars == Some(0) && direct.left.is_none();
        let chars = own.indent_chars;
        let flat = (zero(chars.first_line) || zero(chars.hanging)) && direct.right.is_none();
        let chain = entry
            .and_then(|entry| entry.para_merge.indent)
            .unwrap_or_default();
        // L-OWNLISTIND: an indented paragraph with its own list takes from
        // the style the slots its level leaves at zero, and the left also
        // when it declares its first line (`sonda565.py`).
        let own_list = own.numbering.is_some() && (declares(&direct) || direct.right.is_some());
        let zero_first = instance.levels.get(&numbering.level).is_some_and(|level| {
            level.hanging_tw.get() == 0 && level.first_line_tw.is_none_or(|first| first.get() == 0)
        });
        let styled = Indent {
            left: None,
            right: None,
            ..chain
        };
        let styled = if own_list && zero_first {
            styled
        } else {
            Indent::default()
        };
        let level_left = crate::numbering::level_left_tw(instance, numbering.level);
        let level_left = if zero(chars.left) {
            chain.left.unwrap_or(Twips::new(0))
        } else if own_list && (direct.first_line.is_some() || level_left.get() == 0) {
            chain.left.unwrap_or(level_left)
        } else {
            level_left
        };
        let (first_line, hanging) = [direct, style, below, styled]
            .into_iter()
            .map(|indent| (indent.first_line, indent.hanging))
            .find(|slots| *slots != (None, None))
            .unwrap_or_else(|| {
                let first = crate::numbering::level_first_line_tw(instance, numbering.level);
                match (first, chain.hanging) {
                    (None, None) if flat => (chain.first_line.or(Some(Twips::new(0))), None),
                    (None, hanging) if flat => (None, hanging),
                    _ => (first, None),
                }
            });
        props.indent = Some(Indent {
            left: direct
                .left
                .or(style.left)
                .or(below.left)
                .or(Some(level_left)),
            right: props.indent.and_then(|indent| indent.right),
            first_line,
            hanging,
        });
    }

    /// The outline level of one paragraph's style chain (T31s):
    /// `Some(0)` is a Heading-1 chapter - what LibreOffice's
    /// `numRestart eachSect` restarts the note numbering on. A
    /// paragraph without a resolvable style carries no level (the
    /// direct `w:outlineLvl` of `w:pPr` is a declared lacuna).
    pub fn outline_level(&self, paragraph: &Paragraph) -> Option<u8> {
        self.paragraph_entry(paragraph.style_id.as_deref())
            .and_then(|entry| entry.para_merge.outline_lvl)
    }

    /// The theme's minor latin family (DOCX-NEW causa 1, L-DEF): the
    /// emergency family of a run whose whole cascade - docDefaults
    /// included - carries none. `None` when the theme or the slot is
    /// missing (the caller decides the final fallback).
    pub fn minor_latin(&self) -> Option<&str> {
        self.theme.minor_latin()
    }

    /// The theme's latin families (G3 L-FONTTABLE (b)): `(major,
    /// minor)` - the two families a theme reference can reach, the
    /// theme-bypass set of the structural law.
    pub fn theme_latin_families(&self) -> (Option<&str>, Option<&str>) {
        (self.theme.major_latin(), self.theme.minor_latin())
    }

    /// The theme's `a:clrScheme/a:accent1` colour (G3 law
    /// L-CONNECTOR-INK): the ink behind the `wps:style/a:lnRef
    /// schemeClr="accent1"` references of the wps connectors. The
    /// RGB bytes of the scheme slot; `None` when the theme, the
    /// scheme or the slot is missing (the caller decides the final
    /// fallback).
    pub fn theme_accent1(&self) -> Option<[u8; 3]> {
        self.theme.accent1()
    }

    /// The shadow of the theme effect an `a:effectRef/@idx` names
    /// (L-SHADOW, 1-based); `None` when that effect has none.
    pub fn theme_shadow(&self, index: u32) -> Option<docx_model::Shadow> {
        self.theme.shadow(index)
    }

    /// The width in EMU of the theme line an `a:lnRef/@idx` names
    /// (L-LINEEND, 1-based); `None` when the theme has no such line.
    pub fn theme_line_width(&self, index: u32) -> Option<i64> {
        self.theme.line_width(index)
    }

    /// Whether any style or the docDefaults declares a THEME ascii
    /// slot (G3 L-FONTTABLE (b)): with run-level theme references
    /// this is the document-level half of the theme-usage test (the
    /// engine walks the runs for the other half).
    pub fn uses_theme_slots(&self) -> bool {
        matches!(self.base_run.ascii, Some(SlotRef::Theme(_)))
            || self
                .font_slots
                .iter()
                .any(|node| matches!(node.ascii, Some(SlotRef::Theme(_))))
    }

    /// The literal ascii declarations of the style part, in
    /// document order (G3 L-FONTTABLE (b)): the style-level request
    /// points of the class-inheritance walk - `(family, style_id)`
    /// per declaring style.
    pub fn declared_ascii_families(&self) -> Vec<(String, String)> {
        self.font_slots
            .iter()
            .filter_map(|node| match &node.ascii {
                Some(SlotRef::Explicit(family)) => Some((family.clone(), node.id.clone())),
                _ => None,
            })
            .collect()
    }

    /// The first LITERAL ascii family at or below the given
    /// paragraph style (G3 L-FONTTABLE (b), the verbale §2.3 law):
    /// the style's own declaration first, then the `basedOn` chain
    /// upwards, then the docDefaults LITERAL - theme references do
    /// not inherit (P3) and the docDefaults literal feeds the chain
    /// (P6). `None` for the style id means the default paragraph
    /// style; an UNKNOWN style id walks from docDefaults only (the
    /// R-01 D2 fallback).
    pub fn chain_font_from(&self, style_id: Option<&str>) -> Option<String> {
        let index = match style_id {
            Some(id) => self.font_slots_by_id.get(id).copied(),
            None => self
                .default_paragraph
                .as_deref()
                .and_then(|id| self.font_slots_by_id.get(id).copied()),
        };
        self.chain_font_walk(index)
    }

    /// The same walk EXCLUDING the given style (G3 L-FONTTABLE
    /// (b)): the chain below a style-LEVEL request - a family
    /// declared by the style itself inherits from `basedOn` down,
    /// never from its own declaration.
    pub fn chain_font_below(&self, style_id: &str) -> Option<String> {
        let start = self
            .font_slots_by_id
            .get(style_id)
            .and_then(|&index| self.font_slots[index].based_on.as_deref())
            .and_then(|parent| self.font_slots_by_id.get(parent).copied());
        self.chain_font_walk(start)
    }

    /// The ordered walk: the first literal declaration from `start`
    /// up the `basedOn` chain, cycle-safe (the `walk_chain` D3
    /// semantics), with the docDefaults literal at the bottom.
    fn chain_font_walk(&self, start: Option<usize>) -> Option<String> {
        let mut visited: HashSet<usize> = HashSet::new();
        let mut index = start;
        while let Some(current) = index {
            if !visited.insert(current) {
                break;
            }
            let node = &self.font_slots[current];
            if let Some(SlotRef::Explicit(family)) = &node.ascii {
                return Some(family.clone());
            }
            index = node
                .based_on
                .as_deref()
                .and_then(|parent| self.font_slots_by_id.get(parent).copied());
        }
        match &self.base_run.ascii {
            Some(SlotRef::Explicit(family)) => Some(family.clone()),
            _ => None,
        }
    }

    /// G3 (law LNNUM-DRIFT, `TMP\g3\lnnumdrift\verbale-passo0.md`
    /// section 2): the document-default run the line-number column
    /// shapes on - the `w:rPrDefault` resolved ALONE (family through
    /// the theme, `w:sz` with the 10pt spec default left to the
    /// caller's L-DEF fallback). The LO matrix measured the column
    /// reading the docDefaults only: a Normal style carrying another
    /// family and size overlays the BODY but never the column, and a
    /// 28pt-bold body run leaves the numbers at the docDefaults' own
    /// family and size. The default character style's overlay is an
    /// unmeasured lacuna (the Default Paragraph Font is empty by
    /// Word convention, zero instances in the park).
    pub fn default_run(&self) -> RunProps {
        self.base_run.finish(&RunProps::default(), &self.theme)
    }

    /// The effective properties of one run in the context of its
    /// paragraph (R-01 par. 4.2): docDefaults + paragraph style
    /// chain rPr + character style chain rPr + direct rPr. The
    /// caller walks the runs nested in hyperlinks with the same
    /// call (I-03).
    pub fn resolve_run(&self, paragraph: &Paragraph, run: &Run) -> RunProps {
        let mut cascade = self
            .paragraph_entry(paragraph.style_id.as_deref())
            .map(|entry| entry.run_base.clone())
            .unwrap_or_else(|| self.base_run.clone());
        match run.style_id.as_deref() {
            // Without an rStyle the default character style applies
            // (usually empty, R-01 par. 4.2).
            None => self.overlay_default_character(&mut cascade),
            Some(id) => match self.entries.get(id) {
                // Unknown rStyle: the default of the type (D2).
                None => self.overlay_default_character(&mut cascade),
                Some(entry) => match entry.style_type {
                    // D4: ignored, the note is already in the report.
                    StyleType::Table | StyleType::Numbering => {}
                    StyleType::Paragraph | StyleType::Character => {
                        if !(entry.name.as_deref() == Some("Hyperlink")
                            && in_toc_link(paragraph, run))
                        {
                            cascade.overlay(&entry.char_overlay);
                        }
                        // G3 (laws L-HLSZ + L-HLINK-RPR): the
                        // exact-name "Hyperlink" character style that
                        // DECLARES a size reserves it over the direct
                        // `w:sz` ONLY in LibreOffice's merged shape -
                        // the run sits inside a `w:hyperlink` whose
                        // boundary run faces an immediately adjacent
                        // sibling carrying the SAME rPr (L4-095 p3).
                        // Every other shape honours the direct size
                        // (L4-099: the golden renders the GDPR link at
                        // the direct 11.0 pt; the L-HLSZ measurement
                        // generalised the merge quirk - its evidence
                        // URL was the merged p3 shape).
                        if entry.name.as_deref() == Some("Hyperlink")
                            && entry.char_overlay.font_size.is_some()
                            && hyperlink_merge(paragraph, run)
                        {
                            cascade.reserved_size = true;
                        }
                    }
                },
            },
        }
        cascade.finish(&run.props, &self.theme)
    }

    /// The effective run properties inside a table cell under a
    /// conditional format (C5b, I-03 amendment): docDefaults, the
    /// condition's `w:rPr` (the underlay), the paragraph-style
    /// chain, the character style and the direct properties - Word's
    /// precedence, the conditional losing to everything above it.
    /// Mirrors [`Styles::resolve_run`] with one extra layer.
    pub fn resolve_cell_run(
        &self,
        cond: &TableCondProps,
        paragraph: &Paragraph,
        run: &Run,
    ) -> RunProps {
        let mut cascade = self.base_run.clone();
        if let Some(style) = cond.style_id.as_deref().and_then(|id| self.entries.get(id)) {
            cascade.overlay(&style.own_run);
        }
        cascade.font_size = cond.font_size.or(cascade.font_size);
        cascade.ascii = cond.ascii.clone().or(cascade.ascii.take());
        // The conditional underlay (C5b): only what the condition
        // declares, below the paragraph chain.
        if let Some(bold) = cond.bold {
            cascade.bold = Some(bold);
        }
        cascade.italic = cond.italic.or(cascade.italic);
        cascade.caps = cond.caps.or(cascade.caps);
        if let Some(color) = cond.color {
            cascade.color = Some(color);
        }
        if let Some(entry) = self.paragraph_entry(paragraph.style_id.as_deref()) {
            let below = cascade.font_size;
            cascade.overlay(&entry.run_chain);
            if self.table_size_over_normal
                && cond.style_id.is_some()
                && matches!(
                    entry.run_chain.font_size.map(HalfPoints::get),
                    Some(22 | 24)
                )
                && self
                    .default_entry(self.default_paragraph.as_deref())
                    .is_some_and(|normal| std::ptr::eq(normal, entry))
            {
                cascade.font_size = below;
            }
        }
        match run.style_id.as_deref() {
            None => self.overlay_default_character(&mut cascade),
            Some(id) => match self.entries.get(id) {
                None => self.overlay_default_character(&mut cascade),
                Some(entry) => match entry.style_type {
                    StyleType::Table | StyleType::Numbering => {}
                    StyleType::Paragraph | StyleType::Character => {
                        if !(entry.name.as_deref() == Some("Hyperlink")
                            && in_toc_link(paragraph, run))
                        {
                            cascade.overlay(&entry.char_overlay);
                        }
                        // G3 (laws L-HLSZ + L-HLINK-RPR): the twin of
                        // `resolve_run` - the reservation lives only
                        // in the merged hyperlink shape.
                        if entry.name.as_deref() == Some("Hyperlink")
                            && entry.char_overlay.font_size.is_some()
                            && hyperlink_merge(paragraph, run)
                        {
                            cascade.reserved_size = true;
                        }
                    }
                },
            },
        }
        cascade.finish(&run.props, &self.theme)
    }

    /// The table style `table` names, when it declares text properties of
    /// its own (L-TBLSTYLETEXT): neither a parent of it, nor the default
    /// table style, nor a style without `w:name` counts. Under
    /// L-NORMALSIZE the style counts even when it declares none.
    fn style_text(&self, table: &Table) -> TableCondProps {
        let named = table.style_id.as_ref().filter(|id| {
            self.entries.get(*id).is_some_and(|entry| {
                entry.style_type == StyleType::Table
                    && entry.name.is_some()
                    && (self.table_size_over_normal || entry.own_run != CascadeRun::default())
            })
        });
        TableCondProps {
            style_id: named.cloned(),
            ..TableCondProps::default()
        }
    }

    /// The effective table formatting of one table (T17b, I-03
    /// amendment, law L7; T28j: the direct `w:tblPr` declarations
    /// fuse over the chain): the `w:tblPr` merge of its style
    /// chain (borders from the leaf, cell margins and indent
    /// surviving from the parents) overlaid with the table's own
    /// declarations - border sides per side with `none` included
    /// (law L1), cell-margin sides per side over the chain-or-ECMA
    /// base (law L5), the indent wholesale (law L4). The style is
    /// the table's `w:tblStyle` when known, else the default of the
    /// type (D2 mirrored); a package without table styles resolves
    /// on the direct declarations and the ECMA defaults alone.
    pub fn resolve_table(&self, table: &Table) -> TableResolution {
        let entry = self.table_entry(table.style_id.as_deref());
        let chain = entry.map(|entry| &entry.table);
        // T31q-A1: whether the reference reached a REAL table style
        // (the explicit-default case included) - only then does the
        // chain indent apply. A dangling or mistyped reference and
        // no reference at all follow the no-ref indent law.
        // G3 (law L-TBLIND-UNIFIED, verbale
        // `TMP\g3\recon-tblind\verbale.md` par. 1): the reference
        // must also reach a style that CARRIES `w:name` - an
        // unnamed `w:customStyle` loses the whole chain in
        // LibreOffice (neither its indent nor its cellMar, the V09/
        // V10 matrix rows), so it does not resolve.
        let style_resolves_to_table = table
            .style_id
            .as_deref()
            .and_then(|id| self.entries.get(id))
            .is_some_and(|entry| entry.style_type == StyleType::Table && entry.name.is_some());
        // The chain margins keep the ratified T17b law: they carry
        // only when the chain declares all four sides.
        let chain_margins = chain.and_then(|chain| {
            match (
                chain.margin_top,
                chain.margin_bottom,
                chain.margin_left,
                chain.margin_right,
            ) {
                (Some(top), Some(bottom), Some(left), Some(right)) => Some(CellMargins {
                    top,
                    bottom,
                    left,
                    right,
                }),
                _ => None,
            }
        });
        let base = chain_margins.unwrap_or_default();
        let direct = &table.props.cell_margins;
        let cell_margins = CellMargins {
            top: direct.top.unwrap_or(base.top),
            bottom: direct.bottom.unwrap_or(base.bottom),
            left: direct.left.unwrap_or(base.left),
            right: direct.right.unwrap_or(base.right),
        };
        // Law L1: the declared border sides win per side, `none`
        // included.
        let mut borders = chain.map(|chain| chain.borders.clone()).unwrap_or_default();
        let declared = &table.props.borders;
        if declared.top.is_some() {
            borders.top = declared.top.clone();
        }
        if declared.bottom.is_some() {
            borders.bottom = declared.bottom.clone();
        }
        if declared.left.is_some() {
            borders.left = declared.left.clone();
        }
        if declared.right.is_some() {
            borders.right = declared.right.clone();
        }
        if declared.inside_h.is_some() {
            borders.inside_h = declared.inside_h.clone();
        }
        if declared.inside_v.is_some() {
            borders.inside_v = declared.inside_v.clone();
        }
        TableResolution {
            borders,
            cell_margins,
            // C5a: the conditional fills of the chain, per
            // condition nearest-wins (the overlay in the cascade).
            conditional: TableConditional {
                whole: self.style_text(table),
                ..chain
                    .map(|chain| chain.conditional.clone())
                    .unwrap_or_default()
            },
            // T28x-d (the letters' OGGETTO tables, clean-pair probe
            // on the LO golden master): a table WITHOUT a
            // `w:tblStyle` reference does not read the default
            // table style's `tblInd` - the border edge sits at the
            // margin. The cell margins still resolve through the
            // default style; an explicit reference (even toward the
            // default style itself) restores the chain indent.
            // T31q-A1 (the arXiv figure tables, A/B on the real
            // 06399: removing the dangling FigureTable reference
            // moves LibreOffice's image by 0.00pt): a reference
            // that does not RESOLVE - dangling, or toward a
            // non-table style - is equivalent to no reference for
            // the indent; only a reference that reaches a real
            // table style reads the chain.
            indent: if style_resolves_to_table {
                table.props.indent.or(chain.and_then(|chain| chain.indent))
            } else {
                table.props.indent
            },
            // C3c (G3, law L-TFFLOATX): whether the `w:tblStyle`
            // reference reached a real table style - a FLOATING
            // table with a resolved reference anchors its border
            // at the filo plus the resolved indent, without the
            // in-flow cellMar subtraction (measured on L2-035:
            // the golden's first filetto at the filo, ours at
            // filo-108).
            style_resolves: style_resolves_to_table,
        }
    }

    /// The effective properties of one paragraph inside a table
    /// cell (T17b, law L7): docDefaults + the table style chain's
    /// `w:pPr` + the paragraph style chain (or the default of the
    /// type) + the direct properties. The measured corpus carries
    /// no `w:pStyle` inside cells: the paragraph-style layer is
    /// the Word hierarchy order, pinned by the tests and untested
    /// on the corpus (documented gap). A list paragraph takes the
    /// same indent as in the body (R-05 par. 4.6 and 4.7).
    pub fn resolve_cell_paragraph(&self, table: &Table, paragraph: &Paragraph) -> ParagraphProps {
        self.resolve_conditional_paragraph(&TableCondProps::default(), table, paragraph)
    }

    /// [`resolve_cell_paragraph`](Self::resolve_cell_paragraph) under
    /// the table-style condition that covers the cell (L-CONDKEEP).
    pub fn resolve_conditional_paragraph(
        &self,
        condition: &TableCondProps,
        table: &Table,
        paragraph: &Paragraph,
    ) -> ParagraphProps {
        let mut base = self.base_paragraph.clone();
        if let Some(entry) = self.table_entry(table.style_id.as_deref()) {
            base.overlay(&entry.para_chain);
        }
        base.keep_with_next = condition.keep_next.or(base.keep_with_next);
        let paragraph_style = match paragraph.style_id.as_deref() {
            Some(id) => self
                .entries
                .get(id)
                .or_else(|| self.default_entry(self.default_paragraph.as_deref())),
            None => self.default_entry(self.default_paragraph.as_deref()),
        };
        if let Some(entry) = paragraph_style {
            base.overlay(&entry.para_chain);
        }
        let direct = self.with_char_indent(&paragraph.props);
        let mut props = base.finish(&direct);
        self.apply_numbering_indent(&direct, paragraph_style, &mut props);
        props
    }

    /// The anomalies and dropped properties of the resolution,
    /// aggregated per document (I-03).
    pub fn report(&self) -> &StyleReport {
        &self.report
    }

    /// The style of the note marks (L-NOTEMARK, R-27): the character
    /// style named "footnote reference" or "endnote reference".
    pub fn note_mark_style(&self, endnote: bool) -> Option<&str> {
        let name = if endnote { ENDNOTE_MARK } else { FOOTNOTE_MARK };
        self.entries
            .iter()
            .filter(|(_, entry)| entry.style_type == StyleType::Character)
            .filter(|(_, entry)| entry.name.as_deref() == Some(name))
            .map(|(id, _)| id.as_str())
            .min()
    }

    /// The numbering instance a numId resolves to (T16b, I-03
    /// amendment): the levels of its abstractNum and the
    /// startOverride table. `None` means the numId dangles (or is
    /// 0) - the T12f suppression applies and no marker renders.
    pub fn numbering_instance(&self, num_id: u32) -> Option<&NumberingInstance> {
        self.numberings.get(&num_id)
    }

    /// The media parts of the picture bullets, sorted (L-PICBULLET, R-05).
    pub fn picture_bullets(&self) -> std::collections::BTreeSet<&str> {
        self.numberings
            .values()
            .flat_map(|instance| instance.levels.values())
            .filter_map(|level| Some(level.picture.as_ref()?.part.as_str()))
            .collect()
    }

    /// G3 (law L-LISTSPACING, `TMP\g3\diag-c2\verbale.md` law 2):
    /// the effective list numId of a resolved paragraph - direct
    /// or from the style chain, non-zero and defined in
    /// `word/numbering.xml` (the same discriminator the T16c
    /// marker machine reads). `None` when the paragraph is not a
    /// list item: a zero or dangling numId switches the whole
    /// numbering off (R-05 par. 4.6 errata), so it is no list
    /// identity. The engine feeds this into `ParagraphFlow` and
    /// the layout boundary suppresses the R-04 spacing between two
    /// paragraphs of the same list.
    pub fn effective_num_id(&self, props: &ParagraphProps) -> Option<u32> {
        props
            .numbering
            .filter(|numbering| numbering.num_id != 0)
            .filter(|numbering| self.numberings.contains_key(&numbering.num_id))
            .map(|numbering| numbering.num_id)
    }

    /// G3 (law L-LN3-bis, `TMP\g3\lnnum\verbale.md` §5): whether
    /// `style_id` names a style the document's styles.xml DEFINES.
    /// The closure precomputes every referenced style, so a
    /// defined id is always here. The hf numbering predicate reads
    /// the DEFINITION, not the reference: a dangling `Footer`
    /// reference numbers, a defined one does not (sonde B2/B3).
    pub fn style_defined(&self, style_id: &str) -> bool {
        self.entries.contains_key(style_id)
    }

    /// The style entry a paragraph resolves through: its pStyle
    /// when known, else the default of the type (D2 - an unknown
    /// reference resolves as if absent).
    fn paragraph_entry(&self, style_id: Option<&str>) -> Option<&StyleEntry> {
        match style_id {
            Some(id) => self
                .entries
                .get(id)
                .or_else(|| self.default_entry(self.default_paragraph.as_deref())),
            None => self.default_entry(self.default_paragraph.as_deref()),
        }
    }

    fn default_entry(&self, id: Option<&str>) -> Option<&StyleEntry> {
        id.and_then(|id| self.entries.get(id))
    }

    /// The style entry a table resolves through: its `w:tblStyle`
    /// when it points at a table style, else the default of the
    /// type (D2 mirrored on the table kind). A reference toward a
    /// non-table style has no table declarations to use "as if it
    /// were one" (unlike the pStyle law, R-01 par. 5): it resolves
    /// as if absent, the note is already in the report.
    fn table_entry(&self, style_id: Option<&str>) -> Option<&StyleEntry> {
        let fallback = self.default_entry(self.default_table.as_deref());
        match style_id {
            // G3 (law L-TBLIND-UNIFIED): an UNNAMED style entry does
            // not resolve either - LibreOffice loses its whole chain
            // (the V09/V10 matrix rows), so the reference reads as
            // absent and the default of the type underlays.
            Some(id) => match self.entries.get(id) {
                Some(entry) if entry.style_type == StyleType::Table && entry.name.is_some() => {
                    Some(entry)
                }
                _ => fallback,
            },
            None => fallback,
        }
    }

    /// Count the document paragraphs whose resolved indent the
    /// dangling-numPr suppression drops (R-05 par. 4.6 errata):
    /// the input of the transparency note. Mirrors
    /// [`Styles::resolve_paragraph`] exactly - same base, same
    /// effective numbering - so the count is what the resolution
    /// would drop. A flat walk with per-paragraph collectors:
    /// paragraphs nest only inside textbox content (a `w:p` within
    /// a run's drawing), tracked by depth so the inner paragraphs
    /// count as their own.
    fn count_suppressed_indents(&self, pkg: &Package) -> Result<usize, StylesError> {
        let Some(document) = pkg.document_part() else {
            return Ok(0);
        };
        let xml = read_as_text(pkg, &document.name)?;
        let mut scanner = Scanner::new(&xml, &document.name);
        let mut count = 0usize;
        let mut depth = 0usize;
        let mut style_id: Option<String> = None;
        let mut direct_num_id: Option<u32> = None;
        let mut direct_indent = false;
        loop {
            match scanner.next()? {
                Event::Start(element) => match element.name().as_ref() {
                    "w:p" => {
                        depth += 1;
                        if depth == 1 {
                            style_id = None;
                            direct_num_id = None;
                            direct_indent = false;
                        }
                    }
                    "w:pStyle" if depth > 0 => {
                        style_id = attribute(&scanner, &element, "w:val")?;
                    }
                    "w:numId" if depth > 0 => {
                        direct_num_id = attribute_u32(&scanner, &element, "w:val")?;
                    }
                    "w:ind" if depth > 0 => {
                        direct_indent = true;
                    }
                    _ => {}
                },
                Event::Empty(element) => {
                    match element.name().as_ref() {
                        // An empty paragraph carries nothing worth
                        // counting.
                        "w:p" => {}
                        "w:pStyle" if depth > 0 => {
                            style_id = attribute(&scanner, &element, "w:val")?;
                        }
                        "w:numId" if depth > 0 => {
                            direct_num_id = attribute_u32(&scanner, &element, "w:val")?;
                        }
                        "w:ind" if depth > 0 => {
                            direct_indent = true;
                        }
                        _ => {}
                    }
                }
                Event::End(element) if element.name().as_ref() == "w:p" => {
                    if depth == 1 {
                        let base = self
                            .paragraph_entry(style_id.as_deref())
                            .map(|entry| &entry.para_merge)
                            .unwrap_or(&self.base_paragraph);
                        let dangling = match direct_num_id {
                            Some(num_id) => num_id == 0 || !self.numberings.contains_key(&num_id),
                            // No direct numPr: the effective one is
                            // the chain's, if any (L-NUMPARTIAL: a
                            // chain without any numId is no
                            // numbering, not a dangling one).
                            None => base
                                .numbering
                                .and_then(|numbering| numbering.num_id)
                                .is_some_and(|num_id| {
                                    num_id == 0 || !self.numberings.contains_key(&num_id)
                                }),
                        };
                        if dangling && !direct_indent && base.indent.is_some() {
                            count += 1;
                        }
                    }
                    depth = depth.saturating_sub(1);
                }
                Event::Eof => return Ok(count),
                _ => {}
            }
        }
    }

    fn overlay_default_character(&self, cascade: &mut CascadeRun) {
        if let Some(entry) = self.default_entry(self.default_character.as_deref()) {
            cascade.overlay(&entry.char_overlay);
        }
    }
}

/// Law L-TOCLINK: whether the run sits inside an internal anchor
/// hyperlink that the parser flagged as inside a TOC field. LibreOffice
/// renders those runs with the plain character formatting (no styled
/// hyperlink colour or underline).
fn in_toc_link(paragraph: &Paragraph, run: &Run) -> bool {
    paragraph.runs.iter().any(|host| {
        host.content.iter().any(|content| match content {
            RunContent::Hyperlink(link) => {
                link.in_toc && link.runs.iter().any(|inner| std::ptr::eq(inner, run))
            }
            _ => false,
        })
    })
}

/// G3 (law L-HLINK-RPR): whether the run being resolved sits at the
/// boundary of a `w:hyperlink` whose immediately adjacent sibling run
/// carries the SAME rStyle and direct properties - LibreOffice's
/// merged-portions shape. Only there does the reserved "Hyperlink"
/// style size beat the run's direct `w:sz` (the L4-095 p3 URL renders
/// at the style's 12.0 pt while the p6 URL - no sibling - renders at
/// the direct 11.0 pt); every other shape honours the direct size
/// (L4-099). The sibling itself never merges (the golden's adjacent
/// '.' keeps its direct size) and neither do two identical runs with
/// no hyperlink around them (the nohl-pair probe).
///
/// Model shape: the parser attaches a hyperlink to the last run
/// parsed, so the XML sibling BEFORE the hyperlink is the host run
/// itself and the one AFTER it is the next model run. The identity is
/// the modeled vocabulary (rStyle + direct props) - unmodeled rPr
/// attributes (`w:rFonts w:cs`, `w:szCs`, `w:lang`) can false-positive
/// a merge LibreOffice would not make; the park census measured zero
/// such cases (126 simple runs vs 1 merged, `TMP\g3\wt-hlink-rpr\`).
/// A `run` the caller did not borrow from this paragraph never
/// matches: the simple case is the default.
fn hyperlink_merge(paragraph: &Paragraph, run: &Run) -> bool {
    fn same_props(a: &Run, b: &Run) -> bool {
        a.style_id == b.style_id && a.props == b.props
    }
    for (index, host) in paragraph.runs.iter().enumerate() {
        for content in &host.content {
            let RunContent::Hyperlink(link) = content else {
                continue;
            };
            let Some(first) = link.runs.first() else {
                continue;
            };
            let Some(last) = link.runs.last() else {
                continue;
            };
            // The sibling before the hyperlink: the host run itself.
            if same_props(host, first) && std::ptr::eq(run, first) {
                return true;
            }
            // The sibling after it: the next model run.
            if paragraph
                .runs
                .get(index + 1)
                .is_some_and(|next| same_props(next, last))
                && std::ptr::eq(run, last)
            {
                return true;
            }
        }
    }
    false
}

/// Whether `compatSetting` declares
/// `overrideTableStyleFontSizeAndJustification` at 1 (L-NORMALSIZE).
fn overrides_table_style_size(xml: &str, part: &str) -> bool {
    let mut scanner = Scanner::new(xml, part);
    loop {
        match scanner.next() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                let read = |name| attribute(&scanner, &element, name).ok().flatten();
                if element.name().as_ref() == "w:compatSetting"
                    && read("w:name").as_deref()
                        == Some("overrideTableStyleFontSizeAndJustification")
                {
                    return read("w:val").is_some_and(|value| value.trim() == "1");
                }
            }
            // quick-xml keeps answering Eof once the input is over.
            Ok(Event::Eof) | Err(_) => return false,
            Ok(_) => continue,
        }
    }
}

/// Read one part as UTF-8 text (the encoding every Word part of
/// the corpus uses; anything else is broken).
fn read_as_text(pkg: &Package, name: &str) -> Result<String, StylesError> {
    let bytes = pkg.read_part(name)?;
    std::str::from_utf8(&bytes)
        .map(str::to_owned)
        .map_err(|_| StylesError::Encoding(name.to_owned()))
}

/// The parsed styles part indexed for the closure walk: the
/// document-order styles, the first-wins id index and the defaults
/// of the two types the cascade uses.
struct IndexedStyles {
    defaults: Declaration,
    styles: Vec<RawStyle>,
    default_paragraph: Option<String>,
    default_character: Option<String>,
    default_table: Option<String>,
    by_id: HashMap<String, usize>,
}

/// Index the styles by id, first-wins in document order, and find
/// the defaults of the types the cascade uses (D3: the first
/// default wins, duplicates note). The numbering default is not
/// tracked: that style type never joins the resolution.
fn index_styles(parsed: Option<StylesPart>, report: &mut StyleReport) -> IndexedStyles {
    let Some(parsed) = parsed else {
        return IndexedStyles {
            defaults: Declaration::default(),
            styles: Vec::new(),
            default_paragraph: None,
            default_character: None,
            default_table: None,
            by_id: HashMap::new(),
        };
    };
    let StylesPart {
        mut defaults,
        has_run_defaults,
        styles,
    } = parsed;
    if !has_run_defaults {
        defaults.undeclared_run();
    }
    let mut by_id: HashMap<String, usize> = HashMap::with_capacity(styles.len());
    let mut default_paragraph = None;
    let mut default_character = None;
    let mut default_table = None;
    for (index, style) in styles.iter().enumerate() {
        if by_id.contains_key(&style.id) {
            report.note(StyleNote::DuplicateStyleId {
                style_id: style.id.clone(),
            });
            continue;
        }
        by_id.insert(style.id.clone(), index);
        if !style.is_default {
            continue;
        }
        match style.style_type {
            StyleType::Paragraph => {
                if default_paragraph.is_some() {
                    report.note(StyleNote::DuplicateDefault {
                        style_type: StyleType::Paragraph,
                    });
                } else {
                    default_paragraph = Some(style.id.clone());
                }
            }
            StyleType::Character => {
                if default_character.is_some() {
                    report.note(StyleNote::DuplicateDefault {
                        style_type: StyleType::Character,
                    });
                } else {
                    default_character = Some(style.id.clone());
                }
            }
            StyleType::Table => {
                if default_table.is_some() {
                    report.note(StyleNote::DuplicateDefault {
                        style_type: StyleType::Table,
                    });
                } else {
                    default_table = Some(style.id.clone());
                }
            }
            StyleType::Numbering => {}
        }
    }
    IndexedStyles {
        defaults,
        styles,
        default_paragraph,
        default_character,
        default_table,
        by_id,
    }
}

/// Note a reference used where the style type does not fit: an
/// rStyle toward a table or numbering style is ignored (D4), a
/// pStyle toward a non-paragraph style is used as if it were one
/// (R-01 par. 5), a tblStyle toward a non-table style falls back
/// to the default of the type (T17b, D2 mirrored).
fn note_wrong_type(report: &mut StyleReport, kind: RefKind, style: &RawStyle) {
    let wrong = match kind {
        RefKind::Paragraph => style.style_type != StyleType::Paragraph,
        RefKind::Run => matches!(style.style_type, StyleType::Table | StyleType::Numbering),
        RefKind::Table => style.style_type != StyleType::Table,
    };
    if wrong {
        report.note(StyleNote::WrongStyleType {
            style_id: style.id.clone(),
        });
    }
}

/// The slots a style of a chain, visited root to leaf, leaves on top of
/// the numbering level (law L-LISTIND, R-05 par. 4.7): the style that
/// declares the `w:numId` starts over with its own `w:ind`, the ones
/// based on it add theirs. `firstLine` and `hanging` share one slot.
fn overlay_list_indent(list: &mut Indent, style: &CascadeParagraph) {
    if style.numbering.and_then(|own| own.num_id).is_some() {
        *list = Indent::default();
    }
    if let Some(own) = style.indent {
        list.left = own.left.or(list.left);
        if own.first_line.is_some() || own.hanging.is_some() {
            (list.first_line, list.hanging) = (own.first_line, own.hanging);
        }
    }
}

/// Walk the `basedOn` chain of one root, leaf first, noting the
/// anomalies (D3): a missing parent ends the walk, a cycle
/// truncates at the first repeated style and is attributed to the
/// referenced leaf.
fn walk_chain(
    root: usize,
    styles: &[RawStyle],
    by_id: &HashMap<String, usize>,
    report: &mut StyleReport,
) -> Vec<usize> {
    let mut path = vec![root];
    let mut current = root;
    loop {
        let parent = match &styles[current].based_on {
            Some(parent) => parent.clone(),
            None => return path,
        };
        let Some(&parent_index) = by_id.get(parent.as_str()) else {
            report.note(StyleNote::BasedOnMissing {
                style_id: styles[current].id.clone(),
                parent,
            });
            return path;
        };
        if path.contains(&parent_index) {
            report.note(StyleNote::BasedOnCycle {
                style_id: styles[root].id.clone(),
            });
            return path;
        }
        path.push(parent_index);
        current = parent_index;
    }
}

/// The same walk without notes: used for the chain of a linked
/// character style (D4), whose anomalies are not the referenced
/// leaf's.
fn walk_chain_silently(
    start: usize,
    styles: &[RawStyle],
    by_id: &HashMap<String, usize>,
) -> Vec<usize> {
    let mut path = vec![start];
    let mut current = start;
    loop {
        let parent = match &styles[current].based_on {
            Some(parent) => parent.clone(),
            None => return path,
        };
        let Some(&parent_index) = by_id.get(parent.as_str()) else {
            return path;
        };
        if path.contains(&parent_index) {
            return path;
        }
        path.push(parent_index);
        current = parent_index;
    }
}

/// Count the dropped declarations of one closure member and check
/// its declaration-level notes (theme slots, D5/D7/D8).
fn collect_declaration(report: &mut StyleReport, declaration: &Declaration, theme: &Theme) {
    for (property, count) in &declaration.dropped {
        report.drop(property.clone(), *count);
    }
    if declaration.underline_none {
        report.note(StyleNote::UnderlineNone);
    }
    if declaration.color_theme_without_val {
        report.note(StyleNote::ColorThemeWithoutVal);
    }
    if declaration.border_color_theme_without_val {
        report.note(StyleNote::BorderColorThemeWithoutVal);
    }
    let Some(fonts) = &declaration.fonts else {
        return;
    };
    let ascii = fonts.ascii.as_ref().and_then(|slot| slot.resolve(theme));
    for (slot, reference) in [
        (ThemeSlot::Ascii, &fonts.ascii),
        (ThemeSlot::HAnsi, &fonts.h_ansi),
        (ThemeSlot::EastAsia, &fonts.east_asia),
        (ThemeSlot::Cs, &fonts.cs),
    ] {
        let Some(reference) = reference else {
            continue;
        };
        let Some(value) = reference.resolve(theme) else {
            // Empty theme slot or missing theme: the reference
            // stays unresolved (R-01 par. 4.4).
            report.note(StyleNote::ThemeFontUnresolved { slot });
            continue;
        };
        // D5: a non-ascii slot resolving elsewhere than ascii is a
        // divergence the vocabulary cannot carry.
        if slot != ThemeSlot::Ascii && ascii.is_some_and(|ascii| ascii != value) {
            report.note(StyleNote::FontSlotDivergence { slot });
        }
    }
}

/// Scan the style references of the document part and of the
/// header/footer parts it references (T20a, law L7): a paragraph
/// inside a part resolves through the same chains, so a style used
/// only there must join the closure roots. The references come in
/// document order first, then part order (the unknown/wrong-type
/// notes come from here too).
fn scan_references(pkg: &Package) -> Result<Vec<(RefKind, String)>, StylesError> {
    let Some(document) = pkg.document_part() else {
        return Ok(Vec::new());
    };
    let mut references = Vec::new();
    let xml = read_as_text(pkg, &document.name)?;
    scan_part_references(&document.name, &xml, &mut references)?;
    // The header/footer parts, each once, in relationship order. A
    // referenced part missing from the package is the parser's
    // documented gap (the section renders nothing there): skipped
    // here as well, never an error. The NOTES parts join them
    // (T31k, law: the note paragraphs are document content - a
    // style referenced only from `word/footnotes.xml` /
    // `word/endnotes.xml` belongs to the closure; the certified
    // corpus reaches its note styles through `w:link` edges or
    // body references, the gap surfaced on the synthetic probes of
    // the paper campaign).
    let mut seen = vec![document.name.clone()];
    for rel in pkg.relationships(&document.name)? {
        if !matches!(
            rel.kind,
            RelKind::Header | RelKind::Footer | RelKind::Footnotes | RelKind::Endnotes
        ) || rel.mode != TargetMode::Internal
            || seen.contains(&rel.target)
        {
            continue;
        }
        seen.push(rel.target.clone());
        if let Ok(xml) = read_as_text(pkg, &rel.target) {
            scan_part_references(&rel.target, &xml, &mut references)?;
        }
    }
    Ok(references)
}

/// Scan one part's XML for `w:pStyle`/`w:rStyle`/`w:tblStyle`
/// references, appending them to `references`. `part` names the
/// source in scanner errors.
fn scan_part_references(
    part: &str,
    xml: &str,
    references: &mut Vec<(RefKind, String)>,
) -> Result<(), StylesError> {
    let mut scanner = Scanner::new(xml, part);
    loop {
        match scanner.next()? {
            Event::Start(element) | Event::Empty(element) => {
                let kind = match element.name().as_ref() {
                    "w:pStyle" => Some(RefKind::Paragraph),
                    "w:rStyle" => Some(RefKind::Run),
                    "w:tblStyle" => Some(RefKind::Table),
                    _ => None,
                };
                if let Some(kind) = kind
                    && let Some(id) = attribute(&scanner, &element, "w:val")?
                {
                    references.push((kind, id));
                }
            }
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}
