// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The composition (task T12, CLI): the production promotion of the
//! T10/T11 bench walk - the same segments, the same thread, the same
//! breaking and pagination - extended with the placement side the
//! gates never needed: the glyph data of every broken line (I-05
//! amendment), the `w:jc` law ([`crate::align`]), the render font
//! table with its ToUnicode maps (I-07) and the metadata.
//!
//! Declared simplifications, all inherited from the frozen gates:
//! tables are skipped (not part of the T12 text-only scope);
//! `w:keepLines` is not in the I-02 vocabulary yet (micro-task
//! T11b); `w:pageBreakBefore` is parsed but not consumed;
//! first-line and hanging indents shape no line box (the T10
//! lacuna); inside a segment a tab or a hard line break mirrors as
//! one space (the R-13 channel lacuna); GPOS placement offsets are
//! parsed by the shaper but not placed (I-07 `PlacedGlyph` carries
//! no offsets - a declared gap, marks render at their advance
//! position).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use docx_model::{
    Alignment, Block, BreakKind as WordBreak, Color as DocxColor, DocProperties, Document,
    LineSpacing, Paragraph, ParagraphProps, Run, RunContent, Section, parse,
};
use docx_styles::Styles;
use fonts::{FontFace, FontStore, FontStoreConfig, FontStyle};
use layout::{Document as LayoutDocument, LineFlow, Page, ParagraphFlow, SectionFrame, paginate};
use ooxml_pkg::Package;
use pdf_out::{
    Metadata, PostUnderline, RenderDocument, RenderFont, RenderLine, RenderPage, render,
};
use shaping::{BreakKind, LineMetrics, LineRule, ShapeRun, ShapedText, Shaper};

use crate::align::{ComposedLine, LineGlyph, LineRun, place_line};

/// Builds the glyph-to-Unicode map (I-07 `to_unicode`) from the
/// shaper clusters: one entry per glyph id - a ligature covers one
/// or more characters, a decomposition shares its cluster and
/// leaves no entry of its own. First write wins: a glyph met again
/// through a different cluster keeps its first mapping.
#[derive(Debug, Default)]
pub struct ToUnicodeBuilder {
    map: BTreeMap<u16, String>,
}

impl ToUnicodeBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Notes the Unicode text one glyph covers.
    pub fn note(&mut self, id: u16, cluster: &str) {
        if !cluster.is_empty() {
            self.map.entry(id).or_insert_with(|| cluster.to_string());
        }
    }

    /// The finished map.
    pub fn finish(self) -> BTreeMap<u16, String> {
        self.map
    }
}

/// The fill color of a run: the u8 RGB of the model mapped to the
/// unit range; a run without a color fills black (the Word default
/// text color).
pub fn fill_color(color: Option<DocxColor>) -> pdf_out::Color {
    match color {
        Some(color) => pdf_out::Color {
            r: f64::from(color.r) / 255.0,
            g: f64::from(color.g) / 255.0,
            b: f64::from(color.b) / 255.0,
        },
        None => pdf_out::Color::default(),
    }
}

/// The Info dict fields (I-07 Q4) from the core properties; the
/// producer is fixed by the product (no dates, binary determinism).
pub fn metadata(properties: &DocProperties, producer: &str) -> Metadata {
    Metadata {
        title: properties.title.clone(),
        author: properties.author.clone(),
        subject: properties.subject.clone(),
        producer: producer.to_string(),
    }
}

/// The PostScript-style name of an embedded face: the family and,
/// unless the subfamily is the plain one, the subfamily - spaces
/// stripped (`Carlito`, `Cambria-BoldItalic`).
pub fn postscript_name(family: &str, subfamily: &str) -> String {
    let family: String = family.chars().filter(|c| !c.is_whitespace()).collect();
    let subfamily: String = subfamily.chars().filter(|c| !c.is_whitespace()).collect();
    if subfamily.eq_ignore_ascii_case("regular") {
        family
    } else {
        format!("{family}-{subfamily}")
    }
}

/// The width of one glyph in the 1000-unit glyph space (I-07
/// amendment): the natural advance in pt, normalized by the body
/// size that produced it. Size-independent by construction
/// (the advance scales with the size), and the shaped advance is
/// the natural one because kerning is off (the T10 policy) - so
/// any run of the face fixes the entry. Rounded half away from
/// zero, like every MRP rounding law (R-06 spirit).
pub fn glyph_width_units(advance_pt: f64, size_pt: f64) -> u16 {
    (advance_pt / size_pt * 1000.0).round() as u16
}

/// The fixed producer string (I-07 Q4): the product name and
/// version, deterministic per build.
fn producer() -> String {
    format!("MRP {}", env!("CARGO_PKG_VERSION"))
}

/// Assembles the render document (I-07) from the paginator output
/// (I-06): every page takes the size of its section, every placed
/// line its composed glyphs through the `w:jc` law. Pages only
/// materialize with content, so an empty `pages` slice renders a
/// zero-page document.
pub fn assemble_document(
    section_sizes: &[(i32, i32)],
    paragraphs: &[Vec<ComposedLine>],
    pages: &[Page],
    fonts: Vec<RenderFont>,
    metadata: Metadata,
) -> RenderDocument {
    let pages = pages
        .iter()
        .map(|page| {
            let (width_tw, height_tw) = section_sizes[page.section];
            let lines = page
                .lines
                .iter()
                .map(|placed| {
                    let composed = &paragraphs[placed.paragraph][placed.line];
                    RenderLine {
                        baseline_tw: mrp_units::Twips::new(placed.baseline_tw),
                        runs: place_line(composed, placed.box_tw.x0_tw, placed.box_tw.width_tw),
                    }
                })
                .collect();
            RenderPage {
                width_tw: mrp_units::Twips::new(width_tw),
                height_tw: mrp_units::Twips::new(height_tw),
                lines,
            }
        })
        .collect();
    RenderDocument {
        pages,
        fonts,
        metadata,
    }
}

/// Failures of the conversion (typed, never a panic): each stage
/// keeps its own error, plus the composition guarantees.
#[non_exhaustive]
#[derive(Debug)]
pub enum ConvertError {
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
}

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConvertError::Open(err) => write!(f, "the package does not open: {err}"),
            ConvertError::Parse(err) => write!(f, "the document does not parse: {err}"),
            ConvertError::Styles(err) => write!(f, "the styles do not resolve: {err}"),
            ConvertError::FontStore(err) => write!(f, "the font store does not open: {err:?}"),
            ConvertError::FontLoad(err) => write!(f, "the face does not load: {err:?}"),
            ConvertError::Shape(err) => write!(f, "the run does not shape: {err}"),
            ConvertError::Layout(err) => write!(f, "the document does not paginate: {err}"),
            ConvertError::Render(err) => write!(f, "the document does not render: {err}"),
            ConvertError::Incoherent(message) => {
                write!(f, "the document does not compose: {message}")
            }
        }
    }
}

impl std::error::Error for ConvertError {}

impl From<ooxml_pkg::PkgError> for ConvertError {
    fn from(err: ooxml_pkg::PkgError) -> Self {
        ConvertError::Open(err)
    }
}

impl From<docx_model::ModelError> for ConvertError {
    fn from(err: docx_model::ModelError) -> Self {
        ConvertError::Parse(err)
    }
}

impl From<docx_styles::StylesError> for ConvertError {
    fn from(err: docx_styles::StylesError) -> Self {
        ConvertError::Styles(err)
    }
}

impl From<fonts::FontStoreError> for ConvertError {
    fn from(err: fonts::FontStoreError) -> Self {
        ConvertError::FontStore(err)
    }
}

impl From<fonts::FontError> for ConvertError {
    fn from(err: fonts::FontError) -> Self {
        ConvertError::FontLoad(err)
    }
}

impl From<shaping::ShapingError> for ConvertError {
    fn from(err: shaping::ShapingError) -> Self {
        ConvertError::Shape(err)
    }
}

impl From<layout::LayoutError> for ConvertError {
    fn from(err: layout::LayoutError) -> Self {
        ConvertError::Layout(err)
    }
}

impl From<pdf_out::PdfOutError> for ConvertError {
    fn from(err: pdf_out::PdfOutError) -> Self {
        ConvertError::Render(err)
    }
}

/// Converts one `.docx` package to PDF bytes (the T12 entry point):
/// the whole pipeline - package, model, styles, fonts, shaping,
/// breaking, pagination, placement, rendering. The same file
/// converts to the same bytes (I-07 determinism); nothing panics
/// and nothing hangs (the package limits of I-01 apply).
pub fn convert(docx: &Path) -> Result<Vec<u8>, ConvertError> {
    let package = Package::open(docx)?;
    let document = parse(&package)?;
    let styles = Styles::from_package(&package)?;
    let store = FontStore::open(&FontStoreConfig {
        include_system: true,
        ..FontStoreConfig::default()
    })?;
    let shaper = Shaper::new();
    let composed = compose(&document, &styles, &store, &shaper)?;
    let pages = paginate(&composed.layout)?;
    let render_document = assemble_document(
        &composed.section_sizes,
        &composed.lines,
        &pages,
        composed.fonts,
        metadata(&document.properties, &producer()),
    );
    Ok(render(&render_document)?)
}

/// The composed document: the paginator input plus everything the
/// placement needs that `layout` deliberately does not carry (I-06:
/// no text in the layout input).
struct Composed {
    layout: LayoutDocument,
    /// Per paragraph, its lines in the same order as
    /// `ParagraphFlow::lines` - the placement key of I-06.
    lines: Vec<Vec<ComposedLine>>,
    /// Page size per section index, in twips.
    section_sizes: Vec<(i32, i32)>,
    /// The finished render fonts (with their ToUnicode maps).
    fonts: Vec<RenderFont>,
}

/// Composes one document into the layout input plus the placement
/// data: every section as a frame (R-12 D1), every top-level
/// paragraph with its resolved properties (R-04) and its broken
/// lines (I-05) - the same walk the T10/T11 gates froze, now
/// retaining the glyphs. Tables are skipped: they are not
/// pagination anchors in the text-only scope (declared lacuna).
fn compose(
    document: &Document,
    styles: &Styles,
    store: &FontStore,
    shaper: &Shaper,
) -> Result<Composed, ConvertError> {
    let sections: Vec<SectionFrame> = document
        .sections
        .iter()
        .map(|section| {
            let page = &section.page;
            SectionFrame {
                text_top_tw: page.margins.top.get(),
                text_bottom_tw: page.height.get() - page.margins.bottom.get(),
                text_left_tw: page.margins.left.get(),
                column_width_tw: page.width.get()
                    - page.margins.left.get()
                    - page.margins.right.get(),
            }
        })
        .collect();
    let section_sizes: Vec<(i32, i32)> = document
        .sections
        .iter()
        .map(|section| (section.page.width.get(), section.page.height.get()))
        .collect();

    let mut table = FontTable::new();
    let mut paragraphs: Vec<ParagraphFlow> = Vec::new();
    let mut lines: Vec<Vec<ComposedLine>> = Vec::new();

    for (section_index, section) in document.sections.iter().enumerate() {
        for block in &section.body {
            let Block::Paragraph(paragraph) = block else {
                continue; // tables: not part of the T12 text-only scope
            };
            let resolved = styles.resolve_paragraph(paragraph);
            let (box_left_tw, box_width_tw, width_pt) = thread(section, &resolved);
            let walk = Walk {
                paragraph,
                styles,
                shaper,
                store,
                alignment: resolved.alignment.unwrap_or_default(),
                box_left_tw,
                box_width_tw,
                width_pt,
            };

            let mut segment_list = segments(paragraph);
            // A paragraph ENDING with a page break closes the page
            // after its last line: the trailing empty segment would
            // place a phantom line on the next page, so it is
            // dropped and its break transfers to the last real
            // segment (R-12 D8).
            let mut break_at_end = false;
            if segment_list.len() > 1
                && segment_list
                    .last()
                    .is_some_and(|segment| segment.is_empty())
            {
                segment_list.pop();
                break_at_end = true;
            }
            let segment_count = segment_list.len();

            let mut flow_lines: Vec<LineFlow> = Vec::new();
            let mut placed_lines: Vec<ComposedLine> = Vec::new();
            for (number, chunks) in segment_list.iter().enumerate() {
                // Every segment but the last closes the page after
                // its last line; with a trailing break the last one
                // does too.
                let closes_page = break_at_end || number + 1 < segment_count;

                let (shape_runs, line_runs) = walk.runs(chunks, &mut table)?;
                let shaped = if shape_runs.is_empty() {
                    None
                } else {
                    Some(shaper.shape(&shape_runs)?)
                };
                let mut pairs: Vec<(LineFlow, ComposedLine)> = Vec::new();
                match &shaped {
                    None => pairs.push(walk.pilcrow(&mut table)?),
                    Some(shaped) => {
                        let broken = shaped.break_lines(width_pt);
                        if broken.is_empty() {
                            pairs.push(walk.pilcrow(&mut table)?);
                        } else {
                            for line in &broken {
                                pairs.push(walk.line(shaped, line, &line_runs, &mut table)?);
                            }
                        }
                    }
                }
                if closes_page && let Some((flow, _)) = pairs.last_mut() {
                    flow.page_break_after = true;
                }
                for (flow, placed) in pairs {
                    flow_lines.push(flow);
                    placed_lines.push(placed);
                }
            }

            paragraphs.push(ParagraphFlow {
                section: section_index,
                spacing_before_tw: resolved.spacing_before.map(|t| t.get()).unwrap_or(0),
                spacing_after_tw: resolved.spacing_after.map(|t| t.get()).unwrap_or(0),
                line_rule: line_rule(resolved.line_spacing),
                keep_with_next: resolved.keep_with_next,
                keep_lines: false, // w:keepLines is not in I-02 yet (T11b)
                widow_control: resolved.widow_control.unwrap_or(true), // R-12 D5 default on
                border_bottom: resolved.border_bottom.clone(),
                lines: flow_lines,
            });
            lines.push(placed_lines);
        }
    }

    Ok(Composed {
        layout: LayoutDocument {
            sections,
            paragraphs,
        },
        lines,
        section_sizes,
        fonts: table.finish(),
    })
}

/// The per-paragraph context of the walk: the resolved geometry and
/// the services the segment passes need. Exists to keep the walk
/// readable - the alternative is a dozen loose arguments.
struct Walk<'a> {
    paragraph: &'a Paragraph,
    styles: &'a Styles,
    shaper: &'a Shaper,
    store: &'a FontStore,
    alignment: Alignment,
    box_left_tw: i32,
    box_width_tw: i32,
    width_pt: f64,
}

impl Walk<'_> {
    /// The runs of one segment: the shaper input and the placement
    /// data, in the same order (empty chunks skipped on both sides,
    /// so the indices stay aligned).
    fn runs(
        &self,
        chunks: &[Chunk<'_>],
        table: &mut FontTable,
    ) -> Result<(Vec<ShapeRun>, Vec<LineRun>), ConvertError> {
        let mut shape_runs = Vec::new();
        let mut line_runs = Vec::new();
        for chunk in chunks {
            if chunk.text.is_empty() {
                continue;
            }
            let props = self.styles.resolve_run(self.paragraph, chunk.run);
            let family = props.font_family.clone().ok_or_else(|| {
                ConvertError::Incoherent(
                    "a resolved run carries no font family (docDefaults, R-01)".to_string(),
                )
            })?;
            let size_pt = props
                .font_size
                .map(|size| size.to_points())
                .ok_or_else(|| {
                    ConvertError::Incoherent(
                        "a resolved run carries no font size (docDefaults, R-01)".to_string(),
                    )
                })?;
            let (face, font_index) = table.select(
                self.store,
                &family,
                props.bold.unwrap_or(false),
                props.italic.unwrap_or(false),
            )?;
            shape_runs.push(ShapeRun {
                text: chunk.text.clone(),
                face,
                size_pt,
            });
            line_runs.push(LineRun {
                font: font_index,
                size_pt,
                color: fill_color(props.color),
                underline: props.underline.is_some(),
            });
        }
        Ok((shape_runs, line_runs))
    }

    /// One broken line as a flow/placement pair: the glyphs read
    /// back from the shaper (I-05 amendment) with their clusters
    /// noted into the font's ToUnicode map.
    ///
    /// The justify exemption follows the reference: the line that
    /// closes a segment - the paragraph's last line, or the line
    /// before an embedded page break - is not stretched.
    fn line(
        &self,
        shaped: &ShapedText,
        broken_line: &shaping::Line,
        line_runs: &[LineRun],
        table: &mut FontTable,
    ) -> Result<(LineFlow, ComposedLine), ConvertError> {
        let mut glyphs = Vec::with_capacity(broken_line.glyph_end - broken_line.glyph_start);
        for index in broken_line.glyph_start..broken_line.glyph_end {
            let data = shaped.glyph(index);
            let id = u16::try_from(data.id).map_err(|_| {
                ConvertError::Incoherent(format!("glyph id {} exceeds the u16 face range", data.id))
            })?;
            let stretchable = is_space_cluster(data.cluster);
            glyphs.push(LineGlyph {
                id,
                advance_pt: data.advance_pt,
                run: data.run,
                stretchable,
            });
            table.note(
                line_runs[data.run].font,
                id,
                data.cluster,
                data.advance_pt,
                line_runs[data.run].size_pt,
            );
        }
        Ok((
            LineFlow {
                metrics: broken_line.metrics,
                box_left_tw: self.box_left_tw,
                box_width_tw: self.box_width_tw,
                page_break_after: false,
            },
            ComposedLine {
                alignment: self.alignment,
                last_line: matches!(broken_line.break_kind, BreakKind::ParagraphEnd),
                runs: line_runs.to_vec(),
                glyphs,
                width_pt: broken_line.width_pt,
            },
        ))
    }

    /// The flow/placement pair of an empty paragraph or segment
    /// (R-04 D3: one pilcrow step, no visible glyph).
    fn pilcrow(&self, table: &mut FontTable) -> Result<(LineFlow, ComposedLine), ConvertError> {
        let metrics = self.pilcrow_metrics(table)?;
        Ok((
            LineFlow {
                metrics,
                box_left_tw: self.box_left_tw,
                box_width_tw: self.box_width_tw,
                page_break_after: false,
            },
            ComposedLine {
                alignment: self.alignment,
                last_line: true,
                runs: Vec::new(),
                glyphs: Vec::new(),
                width_pt: 0.0,
            },
        ))
    }

    /// The vertical metrics of an empty paragraph's single line
    /// (R-04 D3): the paragraph's default run - `Run::default()`
    /// resolved through the style cascade - shaped on a probe
    /// glyph.
    fn pilcrow_metrics(&self, table: &mut FontTable) -> Result<LineMetrics, ConvertError> {
        let props = self.styles.resolve_run(self.paragraph, &Run::default());
        let family = props.font_family.clone().ok_or_else(|| {
            ConvertError::Incoherent(
                "a resolved run carries no font family (docDefaults, R-01)".to_string(),
            )
        })?;
        let size_pt = props
            .font_size
            .map(|size| size.to_points())
            .ok_or_else(|| {
                ConvertError::Incoherent(
                    "a resolved run carries no font size (docDefaults, R-01)".to_string(),
                )
            })?;
        let (face, _) = table.select(
            self.store,
            &family,
            props.bold.unwrap_or(false),
            props.italic.unwrap_or(false),
        )?;
        let shaped = self.shaper.shape(&[ShapeRun {
            text: "x".to_string(),
            face,
            size_pt,
        }])?;
        shaped
            .break_lines(self.width_pt)
            .into_iter()
            .next()
            .map(|line| line.metrics)
            .ok_or_else(|| {
                ConvertError::Incoherent("the pilcrow probe glyph produced no line".to_string())
            })
    }
}

/// The render font table under construction: selections memoized by
/// (family, style) request - the corpus repeats a handful of
/// families over thousands of paragraphs and loading re-parses the
/// face - faces deduplicated by (effective family, subfamily), the
/// ToUnicode maps and the /W width maps accumulated per face.
struct FontTable {
    by_request: HashMap<(String, bool, bool), usize>,
    by_face: HashMap<(String, String), usize>,
    faces: Vec<FontFace>,
    fonts: Vec<RenderFont>,
    builders: Vec<ToUnicodeBuilder>,
    /// Per-glyph widths in the 1000-unit glyph space (I-07
    /// amendment), accumulated per face.
    widths: Vec<BTreeMap<u16, u16>>,
}

impl FontTable {
    fn new() -> Self {
        Self {
            by_request: HashMap::new(),
            by_face: HashMap::new(),
            faces: Vec::new(),
            fonts: Vec::new(),
            builders: Vec::new(),
            widths: Vec::new(),
        }
    }

    /// Selects and loads the face for one (family, style) request,
    /// creating its render font on first sight. Returns the face
    /// for the shaper and the render font index for placement.
    fn select(
        &mut self,
        store: &FontStore,
        family: &str,
        bold: bool,
        italic: bool,
    ) -> Result<(FontFace, usize), ConvertError> {
        let request = (family.to_string(), bold, italic);
        if let Some(&index) = self.by_request.get(&request) {
            return Ok((self.faces[index].clone(), index));
        }
        let selected = store.select(family, FontStyle { bold, italic });
        let face_key = (selected.family.clone(), selected.subfamily.clone());
        let index = match self.by_face.get(&face_key) {
            Some(&index) => index,
            None => {
                let face = store.load(&selected)?;
                let index = self.fonts.len();
                self.fonts.push(RenderFont {
                    name: postscript_name(&selected.family, &selected.subfamily),
                    bytes: face.bytes.clone(),
                    face_index: face.face_index,
                    units_per_em: selected.metrics.units_per_em,
                    underline: PostUnderline {
                        position_units: selected.metrics.post.underline_position,
                        thickness_units: selected.metrics.post.underline_thickness,
                    },
                    to_unicode: BTreeMap::new(),
                    widths: BTreeMap::new(),
                });
                self.builders.push(ToUnicodeBuilder::new());
                self.widths.push(BTreeMap::new());
                self.faces.push(face);
                self.by_face.insert(face_key, index);
                index
            }
        };
        self.by_request.insert(request, index);
        Ok((self.faces[index].clone(), index))
    }

    /// Notes a placed glyph into its font's maps: the Unicode
    /// cluster and the natural width in the 1000-unit glyph space
    /// (first write wins - the same glyph always carries the same
    /// font data).
    fn note(&mut self, font: usize, id: u16, cluster: &str, advance_pt: f64, size_pt: f64) {
        self.builders[font].note(id, cluster);
        self.widths[font]
            .entry(id)
            .or_insert_with(|| glyph_width_units(advance_pt, size_pt));
    }

    /// Finishes the render fonts with their Unicode maps and their
    /// per-glyph widths.
    fn finish(self) -> Vec<RenderFont> {
        self.fonts
            .into_iter()
            .zip(self.builders)
            .zip(self.widths)
            .map(|((mut font, builder), widths)| {
                font.to_unicode = builder.finish();
                font.widths = widths;
                font
            })
            .collect()
    }
}

/// The breaking thread of a paragraph (R-05): the line box in
/// integer twips (left edge and width) plus the same width in pt -
/// computed with the exact arithmetic the T10/T11 gates froze the
/// breaks with, so the lines here are the lines the gates measured.
fn thread(section: &Section, resolved: &ParagraphProps) -> (i32, i32, f64) {
    let page = &section.page;
    let mut width_tw = page.width.get() - page.margins.left.get() - page.margins.right.get();
    let mut width_pt =
        page.width.to_points() - page.margins.left.to_points() - page.margins.right.to_points();
    let mut left_tw = 0;
    if let Some(indent) = resolved.indent {
        if let Some(left) = indent.left {
            left_tw = left.get();
            width_tw -= left.get();
            width_pt -= left.to_points();
        }
        if let Some(right) = indent.right {
            width_tw -= right.get();
            width_pt -= right.to_points();
        }
    }
    (left_tw, width_tw, width_pt)
}

/// The line-spacing rule of a paragraph (R-02): the resolved I-02
/// spacing mapped onto the I-05 rule. `Multiple` is the auto rule -
/// the 240ths line of the XML comes back as a ratio and returns to
/// the 240th multiple here; absence is single spacing.
fn line_rule(spacing: Option<LineSpacing>) -> LineRule {
    match spacing {
        Some(LineSpacing::Multiple(ratio)) => LineRule::Auto {
            line: (ratio as f64 * 240.0).round() as i32,
        },
        Some(LineSpacing::AtLeast(twips)) => LineRule::AtLeast { twips: twips.get() },
        Some(LineSpacing::Exact(twips)) => LineRule::Exact { twips: twips.get() },
        None => LineRule::Auto { line: 240 },
    }
}

/// One text chunk of a segment: the run it comes from (for the
/// style resolution) and its visible text.
struct Chunk<'a> {
    run: &'a Run,
    text: String,
}

/// The paragraph text split at explicit page breaks (R-12 D8):
/// within a segment a tab or a hard line/column break mirrors as
/// one space (the R-13 channel lacuna of T10); the page break
/// itself is the segment boundary and contributes no text.
/// Hyperlink runs walk like top-level runs (R-13 par. 5). The
/// first segment is always present, possibly empty.
fn segments(paragraph: &Paragraph) -> Vec<Vec<Chunk<'_>>> {
    fn walk<'a>(run: &'a Run, out: &mut Vec<Vec<Chunk<'a>>>) {
        for content in &run.content {
            match content {
                RunContent::Text(value) => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .push(Chunk {
                            run,
                            text: value.clone(),
                        });
                }
                RunContent::Break(WordBreak::Page) => out.push(Vec::new()),
                RunContent::Tab | RunContent::Break(_) => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .push(Chunk {
                            run,
                            text: " ".to_string(),
                        });
                }
                RunContent::Hyperlink(hyperlink) => {
                    for nested in &hyperlink.runs {
                        walk(nested, out);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = vec![Vec::new()];
    for run in &paragraph.runs {
        walk(run, &mut out);
    }
    out
}

/// Whether a cluster is plain spaces (U+0020): the justify stretch
/// target. NBSP is kept in the line but never stretched.
fn is_space_cluster(cluster: &str) -> bool {
    !cluster.is_empty() && cluster.chars().all(|c| c == ' ')
}
