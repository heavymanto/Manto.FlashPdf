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

//! Conversion orchestration and fallback control (interface I-08,
//! ratified 11 Nov 2026): the single-document door from a `.docx`
//! package to PDF bytes. The engine owns the production walk that
//! the T12 CLI lived in until here (package -> model -> styles ->
//! fonts -> shaping -> layout -> composition -> render) plus the
//! shareable resources that walk used to reopen per document: the
//! font store and the shaper, built once in [`Engine::new`] and
//! reused across documents (the passo 0 probe measured the store
//! scan at 85-95% of the per-document cost).
//!
//! The fallback decision is typed and informative in T13 (I-08
//! Q4): every `UnsupportedFeature` of I-02 becomes a
//! [`FallbackReason`] and the decision travels with the result -
//! it never routes the file. LibreOffice invocation is deferred.
//!
//! Implemented in T13 (RED `acc23cd`).

pub mod align;
pub mod bidi;
mod box_align;
mod canonical_page;
mod cell_box;
mod cell_clip;
mod cell_tail;
mod center_tab;
mod chart;
mod clear_break;
mod columns;
pub mod compose;
mod drawing;
mod drop_cap;
mod emf;
mod figure;
mod fixed_margin;
mod frame_box;
pub mod hidden_mark;
mod image;
pub mod labels;
mod math;
mod mirror;
mod named_font;
mod page_side;
mod part_frame;
mod pgframe;
mod picture_bullet;
mod relief;
mod run_walk;
pub mod script;
mod shadow;
mod shift_return;
mod styleref;
mod text_area;
mod tiff;
mod vertical_page;
mod wmf;
mod wordart;
mod xmltree;

use std::collections::BTreeMap;
use std::path::Path;

use docx_model::{
    Block, Document, Feature, FontFamilyClass, FontPitch, Paragraph, Run, RunContent,
};
use docx_styles::Styles;
use fonts::{FontClass, FontPitchKind, FontStore, FontStoreConfig};
use layout::paginate;
use ooxml_pkg::Package;
use pdf_out::{RenderDocument, render};
use shaping::Shaper;

use compose::{assemble_document, metadata, producer};

/// The stack of the composition thread (DOCX-NEW causa 7, law
/// L-BIGSTACK): reserved, lazily committed - the recursive walks of
/// the real deep-nesting documents (the 5000-level nested-table
/// L0-05) need far more than the default stack.
const COMPOSITION_STACK_BYTES: usize = 512 * 1024 * 1024;

/// Options of the engine, typed (I-08 Q3): the JSON lives at the
/// FFI boundary (I-10), not here. No speculative policy fields -
/// the fallback triggers are the I-02 unsupported list itself
/// (amendment ratified 11 Nov 2026).
#[derive(Debug, Clone)]
pub struct EngineOptions {
    /// Configuration of the font store (I-04): font directories,
    /// system fonts, bundle. Passthrough, no new semantics.
    pub fonts: FontStoreConfig,
}

impl Default for EngineOptions {
    /// The production default: the system fonts are in the cascade,
    /// plus the product bundle next to the executable when the
    /// layout carries one (ADR-0018 — OpenSymbol, lowest
    /// precedence). The hermetic tests build their own configuration
    /// with `include_system: false` (I-04 Q4 precedent).
    fn default() -> Self {
        Self {
            fonts: FontStoreConfig {
                include_system: true,
                bundle_dir: fonts::default_bundle_dir(),
                ..FontStoreConfig::default()
            },
        }
    }
}

/// The engine (I-08 Q2): shared resources - the font store and the
/// shaper - built once in `new`, reused by every `convert`/`compose`.
/// `Send + Sync` by construction (both resources are, by their own
/// contracts), ready for the rayon batch of T14 (Q12); the methods
/// take `&self` and leave no per-document state behind.
pub struct Engine {
    store: FontStore,
    shaper: Shaper,
}

impl Engine {
    /// Builds the shared resources: one font store scan (the
    /// expensive part, once) and an empty shaper.
    pub fn new(options: &EngineOptions) -> Result<Engine, EngineError> {
        Ok(Engine {
            store: FontStore::open(&options.fonts)?,
            shaper: Shaper::new(),
        })
    }

    /// The full conversion of one document: exactly
    /// `render(compose(docx))` (pinned by a parity test). The same
    /// file converts to the same bytes, engine fresh or reused.
    pub fn convert(&self, docx: &Path) -> Result<Conversion, EngineError> {
        let composed = self.compose(docx)?;
        Ok(Conversion {
            pdf: render(&composed.document)?,
            decision: composed.decision,
        })
    }

    /// The document composed and paginated, before the render, with
    /// the fallback decision next to it (I-07 amendment for the
    /// I-09 merge: the batch needs decision and document together,
    /// without rendering twice).
    ///
    /// DOCX-NEW causa 7 (law L-BIGSTACK): the composition runs on a
    /// dedicated big-stack thread - the recursive parse/compose/
    /// layout walks overflow the default stack on the real
    /// deep-nesting documents (the 5000-level nested-table L0-05,
    /// which LibreOffice renders over 105 pages). The stack is
    /// reserved, lazily committed; the spawn costs a few dozen
    /// microseconds per document.
    pub fn compose(&self, docx: &Path) -> Result<Composed, EngineError> {
        if !docx.is_file() {
            return Err(EngineError::Io(format!(
                "{}: not a readable file",
                docx.display()
            )));
        }
        std::thread::scope(|scope| {
            std::thread::Builder::new()
                .stack_size(COMPOSITION_STACK_BYTES)
                .spawn_scoped(scope, || self.compose_on_thread(docx))
                .expect("the composition thread spawns")
                .join()
                .unwrap_or_else(|_| {
                    Err(EngineError::Incoherent(
                        "the composition thread panicked".to_owned(),
                    ))
                })
        })
    }

    /// The composition body, running on the big-stack thread.
    fn compose_on_thread(&self, docx: &Path) -> Result<Composed, EngineError> {
        let package = Package::open(docx)?;
        let mut model = docx_model::parse(&package)?;
        // L-PAPERSIDE: the whole layout reads the paper's own sides.
        for section in &mut model.sections {
            section.page.width = canonical_page::paper_side(section.page.width);
            section.page.height = canonical_page::paper_side(section.page.height);
        }
        hidden_mark::join_document(&mut model);
        let styles = Styles::from_package(&package)?;
        named_font::mark_named(&mut model, &styles);
        hidden_mark::drop_empty_marks(&mut model, &styles);
        cell_tail::drop_cell_tails(&mut model);
        frame_box::box_frames(&mut model, &styles);
        let unturned = vertical_page::stand_upright(&mut model, &styles);
        compose::keep_side_margins(&mut model, &styles);
        let mut cleared = clear_break::split_document(&mut model, &styles);
        let hidden_numbers = hidden_mark::take_counted(&mut model, &styles, &mut cleared);
        // G3 L-FONTTABLE (b): the document font context - the
        // fontTable voices, the theme-reached families and the
        // style-chain inheritance - installed on THIS thread for the
        // whole composition (the walk's `store.select` calls inside
        // `compose` consult it without a signature change; the
        // guard clears it on drop, panic included). The composition
        // thread is per-document (L-BIGSTACK), so the rayon batch
        // never shares it.
        let _font_context = fonts::set_document_context(font_request_context(&model, &styles));
        drop_cap::raise(&mut model, &styles, &self.store, &self.shaper);
        let undrawn = wordart::draw(&mut model, &styles, &self.store);
        let _shift_return = shift_return::install(&package);
        let _titles = styleref::install(&model, &package);
        let _sides = page_side::install(&model, &package);
        let _source_name = compose::set_source_file_name(
            docx.file_name()
                .map(|name| name.to_string_lossy().into_owned()),
        );
        let walk = |parted: &BTreeMap<usize, usize>,
                    above: &BTreeMap<usize, compose::FirstLineDown>,
                    plan: &columns::ColumnPlan| {
            compose::compose_document(
                &model,
                &styles,
                &self.store,
                &self.shaper,
                &package,
                &cleared,
                &hidden_numbers,
                parted,
                above,
                &plan.runs,
            )
        };
        let mut plan = columns::ColumnPlan::default();
        let mut walked = walk(&BTreeMap::new(), &BTreeMap::new(), &plan)?;
        let mut pages = paginate(&walked.layout)?;
        // L-PAGEWRAP (R-29): an object placed on the page meets the lines at
        // its own height, wherever its paragraph stands.
        let above = compose::first_lines_down(&walked.page_wraps, &walked.layout.sections, &pages);
        if !above.is_empty() {
            walked = walk(&BTreeMap::new(), &above, &plan)?;
            pages = paginate(&walked.layout)?;
        }
        // L-BANDPAGE (R-29): the text runs beside an object of its own page
        // only, and the walk learns the pages here. Once is enough.
        let parted = compose::parted_from_anchor(&walked.beside, &pages);
        if !parted.is_empty() {
            walked = walk(&parted, &above, &plan)?;
            pages = paginate(&walked.layout)?;
        }
        // L-COLFLOW (R-24): a line wraps at the width of the column it
        // stands in, which the pages tell too.
        for _ in 0..columns::MAX_PASSES {
            if !plan.learn(&walked.layout, &pages) {
                break;
            }
            walked = walk(&parted, &above, &plan)?;
            plan.hold(&mut walked.layout);
            pages = paginate(&walked.layout)?;
        }
        // L-PAGESIDE (R-12): a blank sheet turns the even headers, and the
        // room they leave.
        page_side::learn(&model, &pages);
        if page_side::turn(&mut walked.layout.sections, &pages) {
            pages = paginate(&walked.layout)?;
            page_side::learn(&model, &pages);
        }
        // T20b (law L6): the per-page header/footer values compose
        // between the pagination and the assembly - PAGE needs the
        // page numbers, NUMPAGES the total - and their reasons join
        // the decision, so the decision is built after this pass.
        // The font table stays open until then: the values can
        // carry glyphs the representative composition never met.
        compose::resolve_hf_pages(
            &model,
            &styles,
            &self.store,
            &self.shaper,
            &package,
            &pages,
            &mut walked,
        )?;
        walked.fallback_reasons.extend(unturned);
        walked.fallback_reasons.extend(undrawn);
        let decision = fallback_decision(&model, std::mem::take(&mut walked.fallback_reasons));
        // C3a (G3, law L-LN): the line-numbering context of the
        // assembly - the effective declaration and the text left
        // edge its number column hangs from (the layout frames
        // mirror the document sections). G3 (law L-LN2-bis,
        // `TMP\g3\lnnum\verbale.md` §4): the declaration is
        // DOCUMENT-wide - a `w:lnNumType` in ANY section numbers
        // every section's pages, the body counter continuing
        // through the non-declaring ones (first-wins; diverging
        // multiple declarations are a declared lacuna, zero
        // instances in the park).
        let document_numbering = model
            .sections
            .iter()
            .find_map(|section| section.line_numbering);
        // G3 (law LNNUM-DRIFT, `TMP\g3\lnnumdrift\verbale-passo0.md`
        // section 3): the column's font - the DOCUMENT-DEFAULT run
        // (the rPrDefault resolved alone), selected once through the
        // still-open walk font table before the assembly closes it.
        let default_font = document_numbering
            .map(|_| compose::number_column_font(&styles, &self.store, &mut walked.fonts))
            .transpose()?;
        let line_numbers = compose::LineNumberCtx {
            shaper: Some(&self.shaper),
            sections: model
                .sections
                .iter()
                .zip(walked.layout.sections.iter())
                .map(|(declared, frame)| compose::SectionLineNumbers {
                    numbering: document_numbering.or(declared.line_numbering),
                    text_left_tw: frame.text_left_tw,
                })
                .collect(),
            default_font,
        };
        let _mirror = mirror::install(&model, &package, &mut pages);
        let mut document = assemble_document(
            &walked.section_sizes,
            &walked.lines,
            &pages,
            &walked.tables,
            &walked.hf,
            walked.fonts.finish(),
            walked.table_fonts.finish(),
            walked.images.finish(&self.store, &self.shaper)?,
            metadata(&model.properties, &producer()),
            &walked.textbox_lines,
            &walked.inline_textboxes,
            &walked.layout,
            &line_numbers,
            &pgframe::section_frames(&model),
        )?;
        mirror::turn(&mut document.pages);
        for (page, placed) in document.pages.iter_mut().zip(&pages) {
            let section = model.sections.get(placed.section);
            if section.is_some_and(vertical_page::is_turned) {
                vertical_page::turn_page(page);
            }
        }
        Ok(Composed {
            document,
            decision,
            tables: walked.tables,
        })
    }
}

/// The single-document outcome: the bytes plus the decision.
#[derive(Debug)]
pub struct Conversion {
    /// The rendered PDF.
    pub pdf: Vec<u8>,
    /// The fallback decision (informative in T13, I-08 Q4).
    pub decision: FallbackDecision,
}

/// The compose outcome (I-08 amendment): the render document and
/// the decision, together. The composed tables (T17c) travel
/// alongside for the gates - since T17e their content also lives
/// in the document pages (cell lines, strokes, fills) and their
/// fonts merged into the document table.
#[derive(Debug)]
pub struct Composed {
    /// The composed, paginated document (I-07 input).
    pub document: RenderDocument,
    /// The fallback decision of the same document.
    pub decision: FallbackDecision,
    /// The composed tables (T17c, I-08 amendment): the cell
    /// composition the render consumed (T17e) - the gates read it
    /// back from the result.
    pub tables: Vec<compose::ComposedTable>,
}

/// The fallback decision (I-08 Q4), typed and informative in T13:
/// it travels in the report, it does not route the file.
#[derive(Debug, Clone, PartialEq)]
pub enum FallbackDecision {
    /// Inside the MVP perimeter: MantoFlashPdf converted it.
    Convert,
    /// Beyond the perimeter: LibreOffice is recommended, with the
    /// reasons.
    Fallback(Vec<FallbackReason>),
}

/// One reason to recommend the fallback (trigger table ratified
/// 11 Nov 2026): one per `UnsupportedFeature` of I-02 - no
/// thresholds, no judgement calls, full transparency.
#[derive(Debug, Clone, PartialEq)]
pub struct FallbackReason {
    /// The feature family beyond the perimeter (I-02 vocabulary).
    pub feature: Feature,
    /// The location I-02 already reports (e.g. "body[3]").
    pub location: String,
}

/// The trigger table: every unsupported feature of the model is a
/// reason, plus the walk's own contributions (T16c: the numbering
/// levels that do not count in decimal) - an empty list converts.
fn fallback_decision(model: &Document, extra: Vec<FallbackReason>) -> FallbackDecision {
    let mut reasons: Vec<FallbackReason> = model
        .unsupported_features()
        .iter()
        .map(|unsupported| FallbackReason {
            feature: unsupported.feature.clone(),
            location: unsupported.location.clone(),
        })
        .collect();
    reasons.extend(extra);
    if reasons.is_empty() {
        FallbackDecision::Convert
    } else {
        FallbackDecision::Fallback(reasons)
    }
}

/// Failures of the conversion (typed, never a panic): each stage
/// keeps its own error, plus the composition guarantees and the
/// input readability check.
#[non_exhaustive]
#[derive(Debug)]
pub enum EngineError {
    /// The package could not be opened (I-01).
    Open(ooxml_pkg::PkgError),
    /// The document part could not be parsed (I-02).
    Parse(docx_model::ModelError),
    /// The style tables could not be read (I-03).
    Styles(docx_styles::StylesError),
    /// The font store could not be opened (I-04).
    FontStore(fonts::FontStoreError),
    /// A selected face could not be loaded (I-04).
    FontLoad(fonts::FontError),
    /// A run could not be shaped (I-05).
    Shape(shaping::ShapingError),
    /// The document does not paginate (I-06).
    Layout(layout::LayoutError),
    /// The render document is incoherent (I-07).
    Render(pdf_out::PdfOutError),
    /// The document violates a composition guarantee: a resolved
    /// run without family or size (docDefaults, R-01), a glyph id
    /// beyond u16. The message names the cause.
    Incoherent(String),
    /// The input path is not a readable file.
    Io(String),
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineError::Open(err) => write!(f, "the package does not open: {err}"),
            EngineError::Parse(err) => write!(f, "the document does not parse: {err}"),
            EngineError::Styles(err) => write!(f, "the styles do not resolve: {err}"),
            EngineError::FontStore(err) => write!(f, "the font store does not open: {err:?}"),
            EngineError::FontLoad(err) => write!(f, "the face does not load: {err:?}"),
            EngineError::Shape(err) => write!(f, "the run does not shape: {err}"),
            EngineError::Layout(err) => write!(f, "the document does not paginate: {err}"),
            EngineError::Render(err) => write!(f, "the document does not render: {err}"),
            EngineError::Incoherent(message) => {
                write!(f, "the document does not compose: {message}")
            }
            EngineError::Io(message) => write!(f, "the input is not readable: {message}"),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<ooxml_pkg::PkgError> for EngineError {
    fn from(err: ooxml_pkg::PkgError) -> Self {
        EngineError::Open(err)
    }
}

impl From<docx_model::ModelError> for EngineError {
    fn from(err: docx_model::ModelError) -> Self {
        EngineError::Parse(err)
    }
}

impl From<docx_styles::StylesError> for EngineError {
    fn from(err: docx_styles::StylesError) -> Self {
        EngineError::Styles(err)
    }
}

impl From<fonts::FontStoreError> for EngineError {
    fn from(err: fonts::FontStoreError) -> Self {
        EngineError::FontStore(err)
    }
}

impl From<fonts::FontError> for EngineError {
    fn from(err: fonts::FontError) -> Self {
        EngineError::FontLoad(err)
    }
}

impl From<shaping::ShapingError> for EngineError {
    fn from(err: shaping::ShapingError) -> Self {
        EngineError::Shape(err)
    }
}

impl From<layout::LayoutError> for EngineError {
    fn from(err: layout::LayoutError) -> Self {
        EngineError::Layout(err)
    }
}

impl From<pdf_out::PdfOutError> for EngineError {
    fn from(err: pdf_out::PdfOutError) -> Self {
        EngineError::Render(err)
    }
}

// I-08 "Ownership and concurrency": the contract made executable.
// Shared by the rayon batch of T14 (Q12).
const _: fn() = || {
    fn require_send_sync<T: Send + Sync>() {}
    require_send_sync::<Engine>();
};

/// The document font context of the structural fontTable law (G3
/// L-FONTTABLE (b), verbale `TMP\g3\wt-fonttable\verbale.md` §3):
/// the fontTable voices, the families a theme reference reaches and
/// the style-chain literal each requested family inherits its class
/// from. Built once per document from (model, styles) and installed
/// on the composition thread for the whole compose - the store's
/// resolution consults it (`fonts::DocumentFontContext`).
///
/// The request points of the chain walk: every RUN carrying a
/// literal ascii family (the paragraph's style chain, inclusive)
/// and every style DECLARING a literal (the chain below the
/// declaring style) - the body, the nested tables, the
/// header/footer parts, the notes, the hyperlink runs, the textbox
/// blocks and the paragraph-MARK runs; math zones stay out (their
/// faces resolve through their own law, R-16).
fn font_request_context(model: &Document, styles: &Styles) -> fonts::DocumentFontContext {
    // The voices: every fontTable declaration (auto and unknown
    // read as absent - the law treats them like no voice).
    let voices: Vec<(String, Option<FontClass>, Option<FontPitchKind>)> = model
        .font_table
        .iter()
        .map(|font| {
            let class = match font.family {
                Some(FontFamilyClass::Swiss) => Some(FontClass::Swiss),
                Some(FontFamilyClass::Roman) => Some(FontClass::Roman),
                Some(FontFamilyClass::Modern) => Some(FontClass::Modern),
                Some(FontFamilyClass::Script) => Some(FontClass::Script),
                Some(FontFamilyClass::Decorative) => Some(FontClass::Decorative),
                Some(FontFamilyClass::Auto) | None => None,
            };
            let pitch = match font.pitch {
                Some(FontPitch::Default) => Some(FontPitchKind::Default),
                Some(FontPitch::Fixed) => Some(FontPitchKind::Fixed),
                Some(FontPitch::Variable) => Some(FontPitchKind::Variable),
                None => None,
            };
            (font.name.clone(), class, pitch)
        })
        .collect();

    // The walk: the request points, in document order (the first
    // request of a family fixes its chain; later ones agree in the
    // park - a declared approximation on documents that mix chains
    // for one family).
    let mut walk = RequestWalk {
        theme_used: styles.uses_theme_slots(),
        requests: Vec::new(),
        seen: std::collections::HashSet::new(),
    };
    for section in &model.sections {
        walk.blocks(&section.body);
    }
    for part in model.header_footer_parts.values() {
        walk.blocks(&part.blocks);
    }
    for entry in model.footnotes.iter().chain(model.endnotes.iter()) {
        for paragraph in &entry.paragraphs {
            walk.paragraph(paragraph);
        }
    }
    let mut chain_fonts: Vec<(String, Option<String>)> = walk
        .requests
        .into_iter()
        .map(|(family, style_id)| {
            let chain = styles.chain_font_from(style_id.as_deref());
            (family, chain)
        })
        .collect();
    // The style-level declarations fill the families no run asks
    // for directly (the census's style_fams half).
    for (family, style_id) in styles.declared_ascii_families() {
        if !chain_fonts.iter().any(|(name, _)| name == &family) {
            chain_fonts.push((family, styles.chain_font_below(&style_id)));
        }
    }

    // The theme set: the theme's latin families when the document
    // uses theme references at all (docDefaults, any style, or any
    // run of the walk).
    let theme_families: Vec<String> = if walk.theme_used {
        styles
            .theme_latin_families()
            .0
            .into_iter()
            .chain(styles.theme_latin_families().1)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect()
    } else {
        Vec::new()
    };

    fonts::DocumentFontContext::new(voices, theme_families, chain_fonts)
}

/// The accumulating walk of the font request points.
struct RequestWalk {
    /// Whether any theme reference was met (docDefaults and styles
    /// are `Styles::uses_theme_slots`; this half is the runs').
    theme_used: bool,
    /// (family, the paragraph style id of the request point) in
    /// document order, first request per family.
    requests: Vec<(String, Option<String>)>,
    /// The families already requested (folded).
    seen: std::collections::HashSet<String>,
}

impl RequestWalk {
    fn blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => self.paragraph(paragraph),
                Block::Table(table) => {
                    for row in &table.rows {
                        for cell in &row.cells {
                            self.blocks(&cell.content);
                        }
                    }
                }
                // The enum is non-exhaustive by design (I-02): any
                // future block kind walks in when it carries runs.
                _ => {}
            }
        }
    }

    fn paragraph(&mut self, paragraph: &Paragraph) {
        // The paragraph-MARK run is a request point too (the
        // pilcrow of an empty paragraph resolves through it).
        if let Some(mark) = &paragraph.mark {
            self.run(mark, paragraph);
        }
        for run in &paragraph.runs {
            self.run(run, paragraph);
        }
    }

    fn run(&mut self, run: &Run, paragraph: &Paragraph) {
        // Any theme reference of the ascii slot marks the theme as
        // used (the set itself stays the latin families).
        if run.props.font_theme.is_some() {
            self.theme_used = true;
        }
        if let Some(family) = run
            .props
            .font_family
            .as_deref()
            .filter(|name| !name.is_empty())
            && self.seen.insert(family.trim().to_lowercase())
        {
            self.requests
                .push((family.to_string(), paragraph.style_id.clone()));
        }
        for content in &run.content {
            match content {
                RunContent::Hyperlink(hyperlink) => {
                    for inner in &hyperlink.runs {
                        self.run(inner, paragraph);
                    }
                }
                RunContent::Textbox(textbox) => self.blocks(&textbox.blocks),
                // Math zones resolve their faces through their own
                // law (R-16); images, breaks and fields carry no
                // family.
                _ => {}
            }
        }
    }
}
