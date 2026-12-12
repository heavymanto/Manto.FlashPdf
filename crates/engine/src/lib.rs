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
pub mod compose;
mod image;
pub mod labels;
mod math;
mod pgframe;
mod tiff;

use std::path::Path;

use docx_model::{Document, Feature};
use docx_styles::Styles;
use fonts::{FontStore, FontStoreConfig};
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
        let model = docx_model::parse(&package)?;
        let styles = Styles::from_package(&package)?;
        let mut walked =
            compose::compose_document(&model, &styles, &self.store, &self.shaper, &package)?;
        let pages = paginate(&walked.layout)?;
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
        let document = assemble_document(
            &walked.section_sizes,
            &walked.lines,
            &pages,
            &walked.tables,
            &walked.hf,
            walked.fonts.finish(),
            walked.table_fonts.finish(),
            walked.images.finish(),
            metadata(&model.properties, &producer()),
            &walked.textbox_lines,
            &walked.layout,
            &line_numbers,
            &pgframe::section_frames(&model),
        )?;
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
