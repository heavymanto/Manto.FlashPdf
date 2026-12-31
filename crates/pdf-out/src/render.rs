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

//! The render entry point (I-07): `render(&RenderDocument)` builds
//! the whole PDF through pdf-writer (ADR-0007). Pure, no I/O,
//! deterministic - no dates, no clocks, fixed object numbering.

use std::collections::BTreeSet;

use pdf_writer::types::{
    CidFontType, LineCapStyle, LineJoinStyle, Predictor, SystemInfo, TextRenderingMode, UnicodeCmap,
};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Settings, Str, TextStr};
use subsetter::GlyphRemapper;

use mantoconvert_units::Twips;

use crate::numbers::{color4, mm100_roundtrip, round4, trunc3};
use crate::revision::revision_mark_strokes;
use crate::types::{
    Color, DashCap, PdfOutError, PlacedRun, RenderDocument, RenderFont, RenderFreeform,
    RenderImage, RenderImagePixels, RenderImageXObject, RenderMath, RenderPage, StrokeDash,
    SyntheticStyle,
};
use crate::underline::underline_geometry;

/// The deterministic subset tag every embedded face carries
/// (I-07: no randomness in the /BaseFont).
const SUBSET_TAG: &[u8] = b"AAAAAA+";

/// Renders the document to PDF bytes (I-07). Fails only on an
/// incoherent composition (typed error, never a panic); an empty
/// document is a valid zero-page PDF.
pub fn render(document: &RenderDocument) -> Result<Vec<u8>, PdfOutError> {
    // Pass 1 - validation and subsetting. Every used glyph must have
    // its Unicode map entry - unless an ActualText span covers it
    // (T22g) - and every face must survive subsetting.
    // Errors surface before a single PDF byte is written.
    let glyph_usage = used_glyphs(document)?;
    // C1 (G3, L5-213): the spanless orphans - shaping substitutions
    // no cmap entry covers - map to U+FFFD: the glyph still renders,
    // the extraction reads the replacement character. The fonts are
    // patched on a clone (the document is data).
    let mut fonts = document.fonts.clone();
    for (index, ids) in glyph_usage.orphans.iter().enumerate() {
        for id in ids {
            fonts[index]
                .to_unicode
                .entry(*id)
                .or_insert_with(|| "\u{FFFD}".to_string());
        }
    }
    let subsets = subset_fonts(document, &glyph_usage.used)?;

    // Pass 2 - the PDF itself. Fixed object numbering, no dates:
    // the same document always renders to the same bytes. Compact
    // serialization (no pretty padding): smaller output, like the
    // reference.
    let mut pdf = Pdf::with_settings(Settings { pretty: false });
    let mut refs = Refs::new();
    let catalog_id = refs.next();
    let page_tree_id = refs.next();
    let font_ids: Vec<FontIds> = (0..document.fonts.len())
        .map(|_| FontIds {
            type0: refs.next(),
            cid: refs.next(),
            descriptor: refs.next(),
            file: refs.next(),
            cmap: refs.next(),
        })
        .collect();
    let image_ids: Vec<(Ref, Option<Ref>)> = document
        .images
        .iter()
        .map(|image| {
            let main = refs.next();
            // T28e: the split planes with a real alpha carry one
            // extra object - the SMask XObject.
            let smask = match &image.pixels {
                RenderImagePixels::SplitPlanes { alpha: Some(_), .. } => Some(refs.next()),
                _ => None,
            };
            (main, smask)
        })
        .collect();
    let page_ids: Vec<(Ref, Ref)> = (0..document.pages.len())
        .map(|_| (refs.next(), refs.next()))
        .collect();
    let info_id = refs.next();

    pdf.catalog(catalog_id).pages(page_tree_id);
    pdf.pages(page_tree_id)
        .kids(page_ids.iter().map(|&(page, _)| page))
        .count(page_ids.len() as i32);

    for (index, font) in fonts.iter().enumerate() {
        write_font(&mut pdf, &font_ids[index], font, &subsets[index]);
    }
    // The imported PDF forms (T31h): the BBox of every form, aligned
    // with the image table - the placement scales it into the drawn
    // box (law L4).
    let mut form_boxes: Vec<Option<Rect>> = Vec::with_capacity(document.images.len());
    for (index, image) in document.images.iter().enumerate() {
        let (main, smask) = image_ids[index];
        let form_box = write_image_xobject(&mut pdf, &mut refs, main, smask, image)?;
        form_boxes.push(form_box);
    }

    let main_image_ids: Vec<Ref> = image_ids.iter().map(|&(main, _)| main).collect();
    let context = PageContext {
        document,
        font_ids: &font_ids,
        image_ids: &main_image_ids,
        form_boxes: &form_boxes,
        subsets: &subsets,
    };
    for ((page_id, content_id), page) in page_ids.iter().zip(&document.pages) {
        write_page(
            &mut pdf,
            *page_id,
            *content_id,
            page_tree_id,
            page,
            &context,
        );
    }

    let mut info = pdf.document_info(info_id);
    if let Some(title) = &document.metadata.title {
        info.title(TextStr(title));
    }
    if let Some(author) = &document.metadata.author {
        info.author(TextStr(author));
    }
    if let Some(subject) = &document.metadata.subject {
        info.subject(TextStr(subject));
    }
    info.producer(TextStr(&document.metadata.producer));
    info.finish();

    Ok(pdf.finish())
}

/// The five objects every embedded face needs.
struct FontIds {
    type0: Ref,
    cid: Ref,
    descriptor: Ref,
    file: Ref,
    cmap: Ref,
}

/// Sequential object numbering: deterministic by construction.
struct Refs {
    next: i32,
}

impl Refs {
    fn new() -> Self {
        Self { next: 1 }
    }

    fn next(&mut self) -> Ref {
        let r = Ref::new(self.next);
        self.next += 1;
        r
    }
}

/// A face subset: the remapper (old glyph id -> subset id) and the
/// subsetted program bytes.
struct FontSubset {
    remapper: GlyphRemapper,
    program: Vec<u8>,
}

/// The pass-1 result: the used glyph ids per font and the spanless
/// orphans per font (the C1 U+FFFD fill).
struct UsedGlyphs {
    used: Vec<BTreeSet<u16>>,
    orphans: Vec<Vec<u16>>,
}

/// Collects the glyph ids each font must carry, validating the run
/// references on the way. Returns the used ids per font and the
/// SPANLESS ORPHANS per font - used glyphs the cluster map does not
/// cover (C1, G3: the NirmalaUI Indic substitutions): the render
/// fills them with U+FFFD instead of failing (the T22g decomposition
/// glyphs stay out - their ActualText span owns the extraction).
fn used_glyphs(document: &RenderDocument) -> Result<UsedGlyphs, PdfOutError> {
    let mut used: Vec<BTreeSet<u16>> = vec![BTreeSet::new(); document.fonts.len()];
    let mut orphans: Vec<Vec<u16>> = vec![Vec::new(); document.fonts.len()];
    for (page_index, page) in document.pages.iter().enumerate() {
        let boxed = page.textboxes.iter().flat_map(|textbox| &textbox.lines);
        for line in page.lines.iter().chain(boxed) {
            for image in &line.images {
                if image.image >= document.images.len() {
                    return Err(PdfOutError::InvalidDocument(format!(
                        "page {page_index}: line references image {} but the document has {}",
                        image.image,
                        document.images.len()
                    )));
                }
            }
            for run in &line.runs {
                note_used_run(run, document, page_index, "body", &mut used, &mut orphans)?;
            }
            // T27c (R-16): the math atoms subset like the body
            // glyphs (pattern T22f) - every atom glyph must carry
            // its ToUnicode entry and /W width before a single PDF
            // byte is written.
            for math in &line.math {
                note_used_math(math, document, page_index, &mut used, &mut orphans)?;
            }
        }
        // T22f: the textbox lines subset like the body ones - a
        // glyph shown inside a box must be in the subset too.
        for textbox in &page.textboxes {
            for line in &textbox.lines {
                for run in &line.runs {
                    note_used_run(
                        run,
                        document,
                        page_index,
                        "textbox",
                        &mut used,
                        &mut orphans,
                    )?;
                }
            }
        }
    }
    Ok(UsedGlyphs { used, orphans })
}

/// The run-level law of pass 1: the referenced face exists and
/// every used glyph carries ToUnicode and /W - except the glyphs of
/// an ActualText span (T22g): a decomposition group extracts through
/// the span, so its cids carry no ToUnicode entry (the golden
/// master's mirror). The glyph is marked used for the subsetting.
/// The `where_label` names the path in
/// the diagnostics ("body" / "textbox").
fn note_used_run(
    run: &PlacedRun,
    document: &RenderDocument,
    page_index: usize,
    where_label: &str,
    used: &mut [BTreeSet<u16>],
    orphans: &mut [Vec<u16>],
) -> Result<(), PdfOutError> {
    let Some(font) = document.fonts.get(run.font) else {
        return Err(PdfOutError::InvalidDocument(format!(
            "page {page_index} ({where_label}): run references font {} but the document has {}",
            run.font,
            document.fonts.len()
        )));
    };
    for span in &run.spans {
        if span.start >= span.end || span.end > run.glyphs.len() {
            return Err(PdfOutError::InvalidDocument(format!(
                "page {page_index} ({where_label}): font {} ({}): span {:?}..{:?} outside the run glyphs (0..{})",
                run.font,
                font.name,
                span.start,
                span.end,
                run.glyphs.len()
            )));
        }
    }
    for (index, glyph) in run.glyphs.iter().enumerate() {
        let spanned = run
            .spans
            .iter()
            .any(|span| span.start <= index && index < span.end);
        if !font.to_unicode.contains_key(&glyph.id) && !spanned {
            // C1 (G3, L5-213): a spanless orphan - a shaping
            // substitution no cmap entry covers - renders with
            // U+FFFD as its ToUnicode text (the render patches the
            // map before writing the CMap).
            orphans[run.font].push(glyph.id);
        }
        if !font.widths.contains_key(&glyph.id) {
            return Err(PdfOutError::InvalidDocument(format!(
                "font {} ({}): glyph {} is used but has no /W width entry",
                run.font, font.name, glyph.id
            )));
        }
        used[run.font].insert(glyph.id);
    }
    Ok(())
}

/// The math-zone law of pass 1 (T27c, R-16): the referenced face
/// exists and every atom glyph carries ToUnicode and /W - the
/// textbox pattern of T22f, with the zone named in the diagnostics.
/// C1: the spanless orphan law of `note_used_run` applies (the
/// U+FFFD fill).
fn note_used_math(
    math: &RenderMath,
    document: &RenderDocument,
    page_index: usize,
    used: &mut [BTreeSet<u16>],
    orphans: &mut [Vec<u16>],
) -> Result<(), PdfOutError> {
    for atom in &math.atoms {
        let Some(font) = document.fonts.get(atom.font) else {
            return Err(PdfOutError::InvalidDocument(format!(
                "page {page_index} (math): atom references font {} but the document has {}",
                atom.font,
                document.fonts.len()
            )));
        };
        if !font.to_unicode.contains_key(&atom.glyph) {
            orphans[atom.font].push(atom.glyph);
        }
        if !font.widths.contains_key(&atom.glyph) {
            return Err(PdfOutError::InvalidDocument(format!(
                "page {page_index} (math): font {} ({}): math atom glyph {} is used but has no /W width entry",
                atom.font, font.name, atom.glyph
            )));
        }
        used[atom.font].insert(atom.glyph);
    }
    Ok(())
}

/// Subsets every face to its used glyphs (ADR-0007: subsetter
/// without default features). The remapper keeps .notdef at 0 and
/// assigns the used ids in ascending order - the PDF content and
/// the ToUnicode map speak the subset ids.
fn subset_fonts(
    document: &RenderDocument,
    used: &[BTreeSet<u16>],
) -> Result<Vec<FontSubset>, PdfOutError> {
    let mut subsets = Vec::with_capacity(document.fonts.len());
    for (index, font) in document.fonts.iter().enumerate() {
        validate_face_index(font, index)?;
        let glyphs: Vec<u16> = used[index].iter().copied().collect();
        let remapper = GlyphRemapper::new_from_glyphs_sorted(&glyphs);
        let mut program =
            subsetter::subset(&font.bytes, font.face_index, &remapper).map_err(|error| {
                PdfOutError::InvalidDocument(format!(
                    "font {} ({}): subsetting failed: {error}",
                    index, font.name
                ))
            })?;
        crate::font_box::narrow(&mut program);
        subsets.push(FontSubset { remapper, program });
    }
    Ok(subsets)
}

/// Validates that the face index exists in the font file: a plain
/// sfnt carries exactly one face (index 0), a collection declares
/// its count at offset 8. The subsetter silently ignores the index
/// on a plain sfnt, so the check is ours.
fn validate_face_index(font: &RenderFont, font_index: usize) -> Result<(), PdfOutError> {
    let exists = match font.bytes.get(..4) {
        // `ttcf`: a collection, valid indices are 0..numFonts.
        Some([b't', b't', b'c', b'f']) => font
            .bytes
            .get(8..12)
            .map(|slice| u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
            .map(|num_fonts| font.face_index < num_fonts)
            .unwrap_or(false),
        // Any other sfnt flavor: one face, index 0 only.
        Some(_) => font.face_index == 0,
        None => false,
    };
    if exists {
        Ok(())
    } else {
        Err(PdfOutError::InvalidDocument(format!(
            "font {} ({}): face index {} does not exist in the program",
            font_index, font.name, font.face_index
        )))
    }
}

/// Writes the five objects of one face: Type0 font, CIDFontType2
/// descendant, font descriptor, FontFile2 stream and ToUnicode CMap.
fn write_font(pdf: &mut Pdf, ids: &FontIds, font: &RenderFont, subset: &FontSubset) {
    // The /BaseFont name with the deterministic subset tag.
    let mut base = Vec::with_capacity(SUBSET_TAG.len() + font.name.len());
    base.extend_from_slice(SUBSET_TAG);
    // L-SYNTHSTYLE (R-10): one face, another subset, another tag.
    base[5] += u8::from(font.synthetic.bold) + 2 * u8::from(font.synthetic.italic);
    base.extend_from_slice(font.name.as_bytes());
    let base_font = Name(&base);

    let identity = SystemInfo {
        registry: Str(b"Adobe"),
        ordering: Str(b"Identity"),
        supplement: 0,
    };

    pdf.type0_font(ids.type0)
        .base_font(base_font)
        .encoding_predefined(Name(b"Identity-H"))
        .descendant_font(ids.cid)
        .to_unicode(ids.cmap);

    {
        let mut cid_font = pdf.cid_font(ids.cid);
        cid_font
            .subtype(CidFontType::Type2)
            .base_font(base_font)
            .system_info(identity)
            .font_descriptor(ids.descriptor)
            .default_width(1000.0);

        // The /W array (I-07 amendment): per-glyph widths in the
        // 1000-unit glyph space, translated to the subset ids with
        // the same remapper the content stream and ToUnicode
        // speak. The map iterates in ascending original-id order
        // and the remapper assigns the subset ids in that same
        // order, so contiguous subset runs collapse into one
        // `c [w1 w2 ...]` entry; widths of glyphs the pages never
        // use stay out of the subset.
        let mut widths = cid_font.widths();
        // One pending consecutive run: its first subset id and its
        // widths, flushed when the next id is not contiguous.
        let mut pending: Option<(u16, Vec<f32>)> = None;
        for (old, width) in &font.widths {
            let Some(new) = subset.remapper.get(*old) else {
                continue;
            };
            let width = f32::from(*width);
            match pending.take() {
                Some((start, mut values)) if start + values.len() as u16 == new => {
                    values.push(width);
                    pending = Some((start, values));
                }
                Some((start, values)) => {
                    widths.consecutive(start, values);
                    pending = Some((new, vec![width]));
                }
                None => pending = Some((new, vec![width])),
            }
        }
        if let Some((start, values)) = pending {
            widths.consecutive(start, values);
        }
    }

    // L-FDASC: the vertical extent the text channel reads. The win
    // pair of the face (OS/2, composition data like the underline
    // pair), scaled to the 1000-unit glyph space with truncation
    // toward zero and the descent negated - the exact values
    // LibreOffice declares in its reference PDFs (probe
    // `TMP\g3\fdasc-impl\lo_fd_discriminator.py`: wherever hhea and
    // win differ, LO declares win; Arial 1854/434@2048 -> 905/-211,
    // Tahoma 2049/423@2048 -> 1000/-206). Integer division IS the
    // truncation; without the pair poppler computes the word boxes
    // from the font program (~1.30 em) and adjacent lines at a
    // 1.12 em pitch fuse or split in the M4 channel.
    let upem = i64::from(font.units_per_em);
    let ascent = (1000 * i64::from(font.win.ascent_units) / upem) as f32;
    let descent = -(1000 * i64::from(font.win.descent_units) / upem) as f32;
    pdf.font_descriptor(ids.descriptor)
        .name(base_font)
        .ascent(ascent)
        .descent(descent)
        .font_file2(ids.file);

    // The font program stream, uncompressed (declared gap: no
    // compression in T12). /Length1 is the uncompressed length.
    let mut file = pdf.stream(ids.file, &subset.program);
    file.pair(Name(b"Length1"), subset.program.len() as i32);
    file.finish();

    // ToUnicode (I-07: always present): subset glyph id -> Unicode.
    let mut cmap = UnicodeCmap::new(
        Name(b"MantoFlashPdf-Identity-UCS"),
        SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"UCS"),
            supplement: 0,
        },
    );
    for (old, text) in &font.to_unicode {
        // Only the used glyphs made it into the subset; the map
        // covers exactly those (validated in pass 1).
        if let Some(new) = subset.remapper.get(*old) {
            cmap.pair_with_multiple(new, text.chars());
        }
    }
    let cmap_data = cmap.finish();
    pdf.cmap(ids.cmap, cmap_data.as_slice())
        .name(Name(b"MantoFlashPdf-Identity-UCS"))
        .system_info(SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"UCS"),
            supplement: 0,
        })
        .finish();
}

/// Everything a page needs beyond its own data: the document (font
/// programs and metadata of the underline law) and the per-font
/// object ids and subsets. The T31h amendment: `form_boxes` carries
/// the BBox of every imported PDF image (indexed like the image
/// table; `None` for the PNG kinds, whose space is the unit square).
struct PageContext<'a> {
    document: &'a RenderDocument,
    font_ids: &'a [FontIds],
    image_ids: &'a [Ref],
    form_boxes: &'a [Option<Rect>],
    subsets: &'a [FontSubset],
}

/// Emits one placed image XObject (I-07 amendment, T19; L-SRCRECT,
/// G3 law 4 of `TMP\g3\diag-c2\verbale.md`): `q [clip] w 0 0 h x y
/// cm /ImN Do Q` - the unit square (or the form BBox, T31h) scaled
/// to the drawn box. With a crop the drawn box is the FULL frame
/// `extent / (1 - crop%)` around the visible one and an `re W* n`
/// clip keeps the visible region - the measured LibreOffice
/// emission (`q 57 269.35 407.25 171.8 re W* n q 446 0 0 248.9 57
/// 226.35 cm /Im20 Do Q` on the L2-038 carrier): the cropped bands
/// never ink, even when the frame runs off the page.
/// `bottom_topdown_pt` is the top-down y of the VISIBLE box's
/// bottom edge (the inline baseline; the floating box bottom).
fn emit_image(
    content: &mut Content,
    image: &RenderImage,
    ylaw: &YLaw,
    height: f64,
    bottom_topdown_pt: f64,
    scale: (f64, f64),
) {
    let (sx, sy) = scale;
    let x = round4(image.x_tw.to_points());
    let width = round4(image.width_tw.to_points());
    let visible_height = round4(image.height_tw.to_points());
    let visible_bottom = ylaw.y(height - bottom_topdown_pt);
    // The full frame: the visible box extended by the crop sides.
    // The x/width operands stay twip-exact, every page-space y
    // keeps the T22h law.
    let (frame_x, frame_width, frame_bottom, frame_height) = match &image.crop {
        None => (x, width, visible_bottom, visible_height),
        Some(crop) => {
            let left = crop.left_tw.to_points();
            let top = crop.top_tw.to_points();
            let right = crop.right_tw.to_points();
            let bottom = crop.bottom_tw.to_points();
            (
                round4(x - left),
                round4(width + left + right),
                ylaw.y(height - bottom_topdown_pt - bottom),
                round4(visible_height + top + bottom),
            )
        }
    };
    content.save_state();
    if image.crop.is_some() {
        content.rect(
            x as f32,
            visible_bottom as f32,
            width as f32,
            visible_height as f32,
        );
        content.clip_even_odd();
        // Errata L-SRCRECT: the clip only engages when the path
        // ends - the `n` terminator of the reference emission
        // (`re W* n`). Without it poppler/mupdf ignore the clip and
        // the cropped frame paints over the page text (L5-197).
        content.end_path();
    }
    content.transform([
        round4(frame_width * sx) as f32,
        0.0,
        0.0,
        round4(frame_height * sy) as f32,
        frame_x as f32,
        frame_bottom as f32,
    ]);
    let name = format!("Im{}", image.image);
    content.x_object(Name(name.as_bytes()));
    content.restore_state();
}

/// The BBox scale of one placed image (T31h, law L4): the pixel
/// kinds paint the unit square (`(1.0, 1.0)` - the image space of
/// an image XObject), a form scales its own BBox into the drawn
/// box, so `cm w*sx 0 0 h*sy x y` maps the BBox onto the box.
fn form_scale(context: &PageContext, image: &RenderImage) -> (f64, f64) {
    match context.form_boxes.get(image.image) {
        Some(Some(rect)) => {
            let width = f64::from(rect.x2 - rect.x1);
            let height = f64::from(rect.y2 - rect.y1);
            if width > 0.0 && height > 0.0 {
                (1.0 / width, 1.0 / height)
            } else {
                (1.0, 1.0)
            }
        }
        _ => (1.0, 1.0),
    }
}

/// Writes one image XObject (I-07 amendment, T19): the IDAT payload
/// verbatim as a `/FlateDecode` stream with the PNG predictors
/// declared in `/DecodeParms` - the passthrough law, no re-encoding
/// (the reference re-encodes: pixel-identical output, declared
/// difference).
///
/// The T28e amendment: a split-planes image writes its raw RGB rows
/// deflated (no predictors - our own stream) plus a DeviceGray
/// `/SMask` XObject of the alpha plane when the alpha is real, both
/// at a fixed deflate level so the emission stays byte-deterministic
/// (the reference re-encodes DCT instead: declared difference).
///
/// The T31h amendment: an embedded PDF image imports as a Form
/// XObject (the raw copy of law L3) - the returned `Rect` is its
/// BBox, `None` for the pixel kinds.
fn write_image_xobject(
    pdf: &mut Pdf,
    refs: &mut Refs,
    id: Ref,
    smask: Option<Ref>,
    image: &RenderImageXObject,
) -> Result<Option<Rect>, PdfOutError> {
    match &image.pixels {
        RenderImagePixels::PassthroughIdat(idat) => {
            let mut xobject = pdf.image_xobject(id, idat);
            xobject
                .width(image.width_px as i32)
                .height(image.height_px as i32)
                .color_space_name(Name(b"DeviceRGB"))
                .bits_per_component(8)
                .filter(Filter::FlateDecode);
            let mut parms = xobject.decode_parms();
            parms
                .predictor(Predictor::PngOptimum)
                .colors(3)
                .columns(image.width_px as i32)
                .bits_per_component(8);
            Ok(None)
        }
        RenderImagePixels::SplitPlanes { rgb, alpha } => {
            let deflated = deflate(rgb);
            {
                let mut xobject = pdf.image_xobject(id, &deflated);
                xobject
                    .width(image.width_px as i32)
                    .height(image.height_px as i32)
                    .color_space_name(Name(b"DeviceRGB"))
                    .bits_per_component(8);
                if let Some(smask) = smask {
                    xobject.s_mask(smask);
                }
                xobject.filter(Filter::FlateDecode);
            }
            if let (Some(smask), Some(alpha)) = (smask, alpha) {
                let deflated_alpha = deflate(alpha);
                let mut mask = pdf.image_xobject(smask, &deflated_alpha);
                mask.width(image.width_px as i32)
                    .height(image.height_px as i32)
                    .color_space_name(Name(b"DeviceGray"))
                    .bits_per_component(8)
                    .filter(Filter::FlateDecode);
            }
            Ok(None)
        }
        RenderImagePixels::Pdf(bytes) => {
            let mut alloc = || refs.next();
            let bbox = crate::pdf_form::write_form(pdf, &mut alloc, id, bytes)
                .map_err(PdfOutError::InvalidPdfForm)?;
            Ok(Some(bbox))
        }
        // L-JPEG (DOCX-NEW causa 2): the whole file verbatim behind
        // the native JPEG decoder, the colorspace from the SOF count.
        RenderImagePixels::Dct { data, components } => {
            let mut xobject = pdf.image_xobject(id, data);
            xobject
                .width(image.width_px as i32)
                .height(image.height_px as i32)
                .color_space_name(if *components == 1 {
                    Name(b"DeviceGray")
                } else {
                    Name(b"DeviceRGB")
                })
                .bits_per_component(8)
                .filter(Filter::DctDecode);
            Ok(None)
        }
    }
}

/// The deterministic deflate of one raw plane (T28e, ADR-0017):
/// zlib at the fixed default level, rust backend - the same input
/// always yields the same bytes (the merge parity of the batch pins
/// it). The PDF forms deflate their content with it too (T31h).
pub(crate) fn deflate(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder
        .write_all(data)
        .expect("an in-memory deflate cannot fail");
    encoder.finish().expect("an in-memory deflate cannot fail")
}

/// The T22h y law of one page (ratifica differita): LibreOffice
/// emits the page height through the mm100 round-trip and every
/// page-space y operand as `trunc3(y + r)` where `r` is the
/// round-trip residue (`H_full - H_pt`: +0.0039 landscape, -0.0102
/// portrait on A4). The x operands stay twip-exact - the reference
/// emits them the same way and no horizontal residue exists. The
/// consequence measured on the campaign: a baseline that is a
/// multiple of 72 twips lands exactly on a 100-dpi pixel boundary,
/// and the trunc3 residue keeps the ink on the same side of the
/// boundary as the reference (com-10 p5 +0.029 SSIM in the
/// simulation, `TMP\t22\residui-diag\campaign-ypatch.txt`).
struct YLaw {
    residue: f64,
}

impl YLaw {
    fn new(height_tw: i32) -> Self {
        let pt = height_tw as f64 / 20.0;
        Self {
            residue: mm100_roundtrip(pt) - pt,
        }
    }

    /// One page-space y operand: the rounded flip plus the residue,
    /// truncated to three decimals.
    fn y(&self, v: f64) -> f64 {
        trunc3(round4(v) + self.residue)
    }
}

/// Writes one page object and its content stream.
fn write_page(
    pdf: &mut Pdf,
    page_id: Ref,
    content_id: Ref,
    page_tree_id: Ref,
    page: &RenderPage,
    context: &PageContext<'_>,
) {
    // T22h: the MediaBox dimensions go through LibreOffice's mm100
    // round-trip (11906 tw -> 595.303937..., 16838 tw ->
    // 841.889763...), not the plain twip-exact points. The value
    // keeps R-06's four decimals - an f32 of the full round-trip
    // would serialize with five (the colors law test catches
    // exactly that), and the 4e-5 pt difference from the reference
    // is 0.006% of the residue margin the y law relies on.
    let width = round4(mm100_roundtrip(page.width_tw.to_points()));
    let height = round4(mm100_roundtrip(page.height_tw.to_points()));

    let mut page_writer = pdf.page(page_id);
    page_writer
        .parent(page_tree_id)
        .media_box(Rect::new(0.0, 0.0, width as f32, height as f32))
        .contents(content_id);
    {
        let mut resources = page_writer.resources();
        let mut fonts = resources.fonts();
        for (index, ids) in context.font_ids.iter().enumerate() {
            let name = format!("F{index}");
            fonts.pair(Name(name.as_bytes()), ids.type0);
        }
        fonts.finish();
        if !context.image_ids.is_empty() {
            let mut xobjects = resources.x_objects();
            for (index, id) in context.image_ids.iter().enumerate() {
                let name = format!("Im{index}");
                xobjects.pair(Name(name.as_bytes()), *id);
            }
            xobjects.finish();
        }
        resources.finish();
    }
    page_writer.finish();

    let content = page_content(page, context);
    let content = content.finish();
    // C3c (G3, the 18x bloat of com-long, verbale
    // `TMP\g3\verbale-c3c-gonfiore.md`): the page content streams
    // deflate - ours was the only uncompressed output in the park
    // (16.2 MB for com-long where LibreOffice makes 879 KB). The
    // deterministic `deflate` (ADR-0017) keeps the emission
    // byte-stable; the naive test reader and every consumer
    // inflate transparently.
    let deflated = deflate(content.as_slice());
    let mut stream = pdf.stream(content_id, &deflated);
    stream.filter(Filter::FlateDecode);
    stream.finish();
}

/// One stroke to paint after the text objects (the underline law
/// and the pBdr rules): the line width, the endpoints and the
/// color.
struct PageStroke {
    width_pt: f64,
    from: (f64, f64),
    to: (f64, f64),
    color: Color,
}

/// Opens the simulated bold of a run (law L-SYNTHSTYLE, R-10): its glyphs
/// are filled and stroked in the text color, size / 30 wide.
fn begin_synthetic(content: &mut Content, synthetic: SyntheticStyle, run: &PlacedRun) {
    if synthetic.bold {
        content.set_text_rendering_mode(TextRenderingMode::FillStroke);
        content.set_line_width(round4(run.size_pt / 30.0) as f32);
        content.set_stroke_rgb(
            color4(run.color.r) as f32,
            color4(run.color.g) as f32,
            color4(run.color.b) as f32,
        );
    }
}

/// Closes it: the next run fills again.
fn end_synthetic(content: &mut Content, synthetic: SyntheticStyle) {
    if synthetic.bold {
        content.set_text_rendering_mode(TextRenderingMode::Fill);
    }
}

/// How much a simulated italic leans (law L-SYNTHSTYLE).
const ITALIC_SLANT: f32 = 0.3463;

/// The slant of the text matrix, a simulated italic (law L-SYNTHSTYLE).
fn slant(synthetic: SyntheticStyle) -> f32 {
    if synthetic.italic { ITALIC_SLANT } else { 0.0 }
}

/// Paints the collected strokes, one saved state each.
fn paint_strokes(content: &mut Content, strokes: Vec<PageStroke>) {
    for stroke in strokes {
        content.save_state();
        content.set_line_width(round4(stroke.width_pt) as f32);
        // T12b: same floor-safe law as the fill of the owning run.
        content.set_stroke_rgb(
            color4(stroke.color.r) as f32,
            color4(stroke.color.g) as f32,
            color4(stroke.color.b) as f32,
        );
        content.move_to(stroke.from.0 as f32, stroke.from.1 as f32);
        content.line_to(stroke.to.0 as f32, stroke.to.1 as f32);
        content.stroke();
        content.restore_state();
    }
}

/// Builds the content stream of one page: per-glyph absolute `Tm`
/// placement (the MantoFlashPdf emission dialect - no kerning math in the
/// stream, every glyph carries its own matrix) plus the underline
/// strokes of the law, the pBdr bottom rules (I-07 amendment,
/// 12 Nov 2026) and the table strokes (I-07 amendment, T17e),
/// painted outside the text objects (path operators are not
/// allowed between BT and ET). Paint order (T17e law): the cell
/// fills first - a fill never covers the text - then the text,
/// then the strokes: underlines, pBdr rules, table horizontals,
/// table verticals.
fn page_content(page: &RenderPage, context: &PageContext<'_>) -> Content {
    let height = round4(page.height_tw.to_points());
    // T22h: every page-space y operand below goes through the law.
    let ylaw = YLaw::new(page.height_tw.get());
    let mut content = Content::new();
    let mut strokes: Vec<PageStroke> = Vec::new();

    // L-BEHIND (R-17): what lies behind the text paints before
    // everything else, so it never covers a cell fill or a letter.
    for image in &page.anchored_images {
        if image.floating && image.behind_doc {
            emit_image(
                &mut content,
                image,
                &ylaw,
                height,
                image.y_tw.to_points() + image.height_tw.to_points(),
                form_scale(context, image),
            );
        }
    }

    // The painted freeforms with a negative z-index (G3, lotto 30,
    // law L-VMFREEFORM): behind the document text, the anchored
    // images' channel (the placement of the two L5-170 carriers is
    // the declared lacuna of the verbale §5.2).
    for freeform in &page.freeforms {
        if freeform.behind_text {
            paint_freeform(&mut content, freeform, &ylaw, height);
        }
    }

    // The table cell fills (I-07 amendment, T17e): one exact
    // rectangle per `w:shd` cell, in its own saved state so the
    // fill color never leaks into the text. Emitted before the
    // text objects and whatever the border thickness is.
    for table in &page.tables {
        for fill in &table.fills {
            let x = round4(fill.x0_tw.to_points());
            let y = ylaw.y(height - fill.y1_tw.to_points());
            let width = round4((fill.x1_tw.get() - fill.x0_tw.get()) as f64 / 20.0);
            let fill_height = round4((fill.y1_tw.get() - fill.y0_tw.get()) as f64 / 20.0);
            content.save_state();
            // T12b: the floor-safe color law, like every channel.
            content.set_fill_rgb(
                color4(fill.color.r) as f32,
                color4(fill.color.g) as f32,
                color4(fill.color.b) as f32,
            );
            content.rect(x as f32, y as f32, width as f32, fill_height as f32);
            content.fill_nonzero();
            content.restore_state();
        }
    }

    // The highlight fills (I-07 amendment, T23): one rectangle per
    // highlighted run, painted before the text objects so the fill
    // never covers the glyphs (probe-zorder.txt: the reference
    // paints `rg/re/f*` before its BT) and after the cell fills (a
    // highlight wins over the cell shading, declared lacuna). The
    // law (probe-highlight-2.txt): horizontal extent = the run
    // extent, pen start to pen end with the same round4 accumulation
    // the glyphs use; vertical extent = the OS/2 win box of the
    // run's face at the run's effective size, on the run's effective
    // baseline (the vertAlign channel of T12d). The reference floors
    // the box to whole twips (12.85 pt for Cambria 11): we emit the
    // exact box, a declared <= 1 twip residual like the pBdr filetto
    // of T12c.
    for line in &page.lines {
        let baseline = round4(line.baseline_tw.to_points());
        for run in &line.runs {
            let Some(color) = run.highlight else { continue };
            if run.glyphs.is_empty() {
                continue;
            }
            let font = &context.document.fonts[run.font];
            let scale = run.size_pt / f64::from(font.units_per_em);
            let ascent_pt = round4(f64::from(font.win.ascent_units) * scale);
            let descent_pt = round4(f64::from(font.win.descent_units) * scale);
            let y_raw = round4(height - baseline + run.baseline_offset_tw.to_points());
            let mut x = round4(run.x_tw.to_points());
            let run_start = x;
            for glyph in &run.glyphs {
                x = round4(x + glyph.advance_pt);
            }
            content.save_state();
            // T12b: the floor-safe color law, like every channel.
            content.set_fill_rgb(
                color4(color.r) as f32,
                color4(color.g) as f32,
                color4(color.b) as f32,
            );
            let (length, across) = (round4(x - run_start), round4(ascent_pt + descent_pt));
            if line.rotated {
                // The box turns with the text: the pen starts at the
                // baseline and the descent is left of a line running down.
                let start = ylaw.y(round4(height - baseline));
                let (left, bottom) = if line.downward {
                    (run_start - descent_pt, start - length)
                } else {
                    (run_start - ascent_pt, start)
                };
                content.rect(
                    round4(left) as f32,
                    round4(bottom) as f32,
                    across as f32,
                    length as f32,
                );
            } else {
                content.rect(
                    run_start as f32,
                    ylaw.y(y_raw - descent_pt) as f32,
                    length as f32,
                    across as f32,
                );
            }
            content.fill_nonzero();
            content.restore_state();
        }
    }

    content.begin_text();
    for line in &page.lines {
        let baseline = round4(line.baseline_tw.to_points());
        for run in &line.runs {
            let font_name = format!("F{}", run.font);
            content.set_font(Name(font_name.as_bytes()), round4(run.size_pt) as f32);
            // T12d: the vertAlign offset shifts this run's baseline
            // (positive = up in the y-up emission space); the line
            // baseline itself stays untouched. T22h: the emitted y
            // carries the trunc3 residue; the raw value stays for
            // the underline arithmetic below (the law applies once,
            // to the final page-space operand).
            let y_raw = round4(height - baseline + run.baseline_offset_tw.to_points());
            let y = ylaw.y(y_raw);
            // T12b: color components use the floor-safe law, not the
            // positional round4.
            content.set_fill_rgb(
                color4(run.color.r) as f32,
                color4(run.color.g) as f32,
                color4(run.color.b) as f32,
            );

            let synthetic = context.document.fonts[run.font].synthetic;
            begin_synthetic(&mut content, synthetic, run);
            let slant = slant(synthetic);

            let mut x = round4(run.x_tw.to_points());
            let mut run_start = x;
            // C3c (G3, law L-BTLR, stage 4): the ROTATED line - the
            // run's x is the VERTICAL baseline (the assembly baked
            // the ascent into it) and the pen starts at the line's y
            // (the content floor) advancing UP by each glyph's
            // advance: one Tm `[0 1 -1 0 e f]` per glyph, the measured
            // LibreOffice form. The strokes of the run
            // turn with it (L-TBRL).
            let rotated = line.rotated;
            let vertical_x = x;
            if rotated {
                x = y;
                run_start = y;
            }
            // T22g (ratifica differita): the ActualText spans. A
            // decomposition group opens a `/Span` before its base
            // and closes it after its last mark; the extraction
            // channel reads the span text for the whole group (the
            // golden master's own mechanism, probe
            // `TMP\t22\fix3\loprobe\out\cam-reg.pdf`).
            let mut next_span = 0usize;
            let mut open_until: Option<usize> = None;
            for (index, glyph) in run.glyphs.iter().enumerate() {
                if open_until.is_none()
                    && let Some(span) = run.spans.get(next_span)
                    && span.start == index
                {
                    {
                        let mut marked =
                            content.begin_marked_content_with_properties(Name(b"Span"));
                        marked.properties().actual_text(TextStr(&span.text));
                    }
                    open_until = Some(span.end);
                    next_span += 1;
                }
                // T22g (ratifica differita): a mark glyph emits its
                // Tm at the pen plus its GPOS offset while the pen
                // stays - the pull-back adjustment the golden master
                // writes as a TJ number (verbale section 12).
                let emit_x = if glyph.x_offset_pt != 0.0 {
                    round4(x + glyph.x_offset_pt)
                } else {
                    x
                };
                if rotated && line.downward {
                    content.set_text_matrix([
                        0.0,
                        -(run.text_scale as f32),
                        1.0,
                        -slant,
                        vertical_x as f32,
                        round4(2.0 * x - emit_x) as f32,
                    ]);
                } else if rotated {
                    content.set_text_matrix([
                        0.0,
                        run.text_scale as f32,
                        -1.0,
                        slant,
                        vertical_x as f32,
                        emit_x as f32,
                    ]);
                } else {
                    content.set_text_matrix([
                        run.text_scale as f32,
                        0.0,
                        slant,
                        1.0,
                        emit_x as f32,
                        y as f32,
                    ]);
                }
                let cid = context.subsets[run.font]
                    .remapper
                    .get(glyph.id)
                    .expect("pass 1 validated every used glyph");
                content.show(Str(&cid.to_be_bytes()));
                x = if rotated && line.downward {
                    round4(x - glyph.advance_pt)
                } else {
                    round4(x + glyph.advance_pt)
                };
                if open_until == Some(index + 1) {
                    content.end_marked_content();
                    open_until = None;
                }
            }

            end_synthetic(&mut content, synthetic);

            // A stroke along the run, `offset` above its baseline.
            let along = |width_pt: f64, offset: f64, color: Color| {
                if !rotated {
                    let y = ylaw.y(y_raw + offset);
                    return PageStroke {
                        width_pt,
                        from: (run_start, y),
                        to: (x, y),
                        color,
                    };
                }
                let side = if line.downward { offset } else { -offset };
                let across = round4(vertical_x + side);
                PageStroke {
                    width_pt,
                    from: (across, run_start),
                    to: (across, x),
                    color,
                }
            };

            // The underline law stroke, in the run color, spanning
            // the run extent.
            if run.underline && !run.glyphs.is_empty() {
                let geometry = underline_geometry(&context.document.fonts[run.font], run.size_pt);
                strokes.push(along(geometry.thickness_pt, geometry.offset_pt, run.color));
            }

            // DOCX-NEW causa 19 (REVISIONI-MARCHE): the
            // tracked-change strokes - strike above, underline
            // below, doubles for the moves - in the mark color,
            // spanning the run extent like the underline law.
            if let Some(mark) = &run.revision
                && !run.glyphs.is_empty()
            {
                for (width, offset) in
                    revision_mark_strokes(mark.kind, &context.document.fonts[run.font], run.size_pt)
                {
                    strokes.push(along(width, offset, mark.color));
                }
            }
        }

        // T27c (R-16 L11): the math atoms draw like body glyphs -
        // one Tf/Tm/show per atom, the subset cid on the atom's own
        // baseline. The `baseline_pt` is down-positive from the line
        // baseline, the page-space y goes through the T22h law like
        // every operand. The ink is black: R-16 does not model the
        // zone color and the only carrier's ink is black (declared
        // lacuna, like the pBdr filetto default of T12c). The
        // unmapped characters emit nothing - they are composition
        // transparency, not ink.
        for math in &line.math {
            if !math.atoms.is_empty() {
                content.set_fill_rgb(0.0, 0.0, 0.0);
            }
            for atom in &math.atoms {
                let font_name = format!("F{}", atom.font);
                content.set_font(Name(font_name.as_bytes()), round4(atom.size_pt) as f32);
                let x = round4(atom.x_tw.to_points());
                let y = ylaw.y(round4(height - baseline - atom.baseline_pt));
                // T31d (the grown-delimiter law L2): the vertical
                // scale rides the Tm's d element - 1.0 on every plain
                // atom (byte-identical), the y/x ratio of a stretched
                // delimiter. DOCX-NEW causa 17: the horizontal scale
                // rides the a element the same way (the radical
                // sign's 0.8125 squash, the group char's cover
                // stretch) - 1.0 on every atom that predates it.
                let sy = (atom.y_size_pt / atom.size_pt) as f32;
                let sx = (atom.x_size_pt / atom.size_pt) as f32;
                let lean = if atom.slanted { ITALIC_SLANT } else { 0.0 };
                content.set_text_matrix([sx, 0.0, lean, sy, x as f32, y as f32]);
                let cid = context.subsets[atom.font]
                    .remapper
                    .get(atom.glyph)
                    .expect("pass 1 validated every math atom");
                content.show(Str(&cid.to_be_bytes()));
            }
        }

        // G3 (law L-FORMCHECK): the checkbox squares of the line -
        // four hairline segments on the stroke channel (the measured
        // reference `168.25 391.239 11.3 11.3 re S`, `0 0 0 RG`, the
        // `w 0.1` page hairline), a checked box adding the two
        // corner-to-corner diagonals (inset 1 tw, sonda 2). Black is
        // byte-exact through color4; the y operands ride the T22h law
        // like every page-space stroke.
        for checkbox in &line.checkboxes {
            let x = round4(checkbox.x_tw.to_points());
            let side = round4(checkbox.side_tw.to_points());
            let top = round4(checkbox.top_tw.to_points());
            let y_top = ylaw.y(round4(height - baseline + top));
            let y_bottom = ylaw.y(round4(height - baseline + top - side));
            let black = Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
            };
            let square = [
                (x, y_top, x + side, y_top),
                (x + side, y_top, x + side, y_bottom),
                (x + side, y_bottom, x, y_bottom),
                (x, y_bottom, x, y_top),
            ];
            for (x0, y0, x1, y1) in square {
                strokes.push(PageStroke {
                    width_pt: 0.1,
                    from: (x0, y0),
                    to: (x1, y1),
                    color: black,
                });
            }
            if checkbox.checked {
                // The X: corner to corner, inset 1 tw (0.05 pt) - the
                // measured `168.25 402.539 m 179.5 391.289 l S`.
                let inset = round4(0.05);
                let diagonals = [
                    (x + inset, y_top - inset, x + side - inset, y_bottom + inset),
                    (x + side - inset, y_top - inset, x + inset, y_bottom + inset),
                ];
                for (x0, y0, x1, y1) in diagonals {
                    strokes.push(PageStroke {
                        width_pt: 0.1,
                        from: (x0, y0),
                        to: (x1, y1),
                        color: black,
                    });
                }
            }
        }
    }
    content.end_text();

    // T27c (R-16 L3): every fraction bar is one black `f*` filled
    // rectangle - the golden master's own channel (`re` ... `f*`,
    // `TMP\t27\passo0\sci10-golden-stream-report.txt`: w=39.550
    // h=0.598). The `top_pt` is down-positive from the line
    // baseline; the rect's bottom-left sits `top + thickness` below
    // the top, through the T22h y law like every page-space operand.
    for line in &page.lines {
        let baseline = round4(line.baseline_tw.to_points());
        for math in &line.math {
            for bar in &math.bars {
                let x = round4(bar.x0_tw.to_points());
                let y = ylaw.y(round4(height - baseline - bar.top_pt - bar.thickness_pt));
                let width = round4(bar.x1_tw.to_points() - bar.x0_tw.to_points());
                content.save_state();
                content.set_fill_rgb(0.0, 0.0, 0.0);
                content.rect(
                    x as f32,
                    y as f32,
                    width as f32,
                    round4(bar.thickness_pt) as f32,
                );
                content.fill_nonzero();
                content.restore_state();
            }
        }
    }

    // The image XObjects (I-07 amendment, T19): one saved state per
    // image, `q w 0 0 h x y cm /ImN Do Q` - the unit square scaled
    // to the drawn box, its bottom on the line baseline, painted
    // outside the text objects like the strokes (XObjects are not
    // allowed between BT and ET either). The T31h amendment: a form
    // scales its BBox into the drawn box instead of the unit square.
    // The L-SRCRECT amendment: a crop draws the full frame inside
    // an extent clip (`emit_image`).
    for line in &page.lines {
        for image in &line.images {
            emit_image(
                &mut content,
                image,
                &ylaw,
                height,
                round4(line.baseline_tw.to_points()),
                form_scale(context, image),
            );
        }
    }

    // The floating (anchored) images with behind_doc=false:
    // drawn AFTER the text but BEFORE strokes (Z-order: above document).
    for image in &page.anchored_images {
        if image.floating && !image.behind_doc {
            emit_image(
                &mut content,
                image,
                &ylaw,
                height,
                image.y_tw.to_points() + image.height_tw.to_points(),
                form_scale(context, image),
            );
        }
    }

    // The VML textboxes (T22e): drawn after floating images but before
    // strokes. Each textbox is a box with optional fill, stroke, and
    // text lines inside.
    for tb in &page.textboxes {
        let x = round4(tb.x_tw.to_points());
        let y = round4(height - tb.y_tw.to_points()); // y_tw is top-down from page top
        let w = round4(tb.width_tw.to_points());
        let h = round4(tb.height_tw.to_points());

        content.save_state();
        // Translate to textbox origin. T22h: only the f operand of
        // the transform is page-space y - the box-local operands
        // (the fill/stroke rects at 0,0 and the text baselines)
        // stay twip-exact.
        content.transform([1.0, 0.0, 0.0, 1.0, x as f32, ylaw.y(y - h) as f32]);

        // Background fill
        if let Some(fill) = tb.fill {
            content.set_fill_rgb(
                color4(fill.r) as f32,
                color4(fill.g) as f32,
                color4(fill.b) as f32,
            );
            box_path(&mut content, w, h, tb.corner_radius_tw.to_points());
            content.fill_nonzero();
        }

        // Border stroke
        if let Some(stroke) = tb.stroke {
            let thickness = round4(tb.stroke_width_tw.to_points());
            if thickness > 0.0 {
                content.set_stroke_rgb(
                    color4(stroke.r) as f32,
                    color4(stroke.g) as f32,
                    color4(stroke.b) as f32,
                );
                content.set_line_width(thickness as f32);
                set_dash(&mut content, tb.dash.as_ref());
                box_path(&mut content, w, h, tb.corner_radius_tw.to_points());
                content.stroke();
            }
        }

        // The text lines inside the box (T22f): the same
        // per-glyph `Tm` law as the page text, in box space - the
        // box transform above makes the box's bottom-left the
        // origin (y-up), so a baseline `b` tw below the box top
        // sits at `h - b` pt. The run-offset channel carries the
        // line baseline here (stamped by `place_textbox_line`),
        // consumed once by the `RenderLine.baseline_tw` mapping.
        let mut box_strokes: Vec<PageStroke> = Vec::new();
        content.begin_text();
        for line in &tb.lines {
            let line_baseline = round4(h - line.baseline_tw.to_points());
            for run in &line.runs {
                let font_name = format!("F{}", run.font);
                content.set_font(Name(font_name.as_bytes()), round4(run.size_pt) as f32);
                content.set_fill_rgb(
                    color4(run.color.r) as f32,
                    color4(run.color.g) as f32,
                    color4(run.color.b) as f32,
                );
                let synthetic = context.document.fonts[run.font].synthetic;
                begin_synthetic(&mut content, synthetic, run);
                let slant = slant(synthetic);
                let mut x = round4(run.x_tw.to_points());
                for glyph in &run.glyphs {
                    content.set_text_matrix([
                        run.text_scale as f32,
                        0.0,
                        slant,
                        1.0,
                        x as f32,
                        line_baseline as f32,
                    ]);
                    let cid = context.subsets[run.font]
                        .remapper
                        .get(glyph.id)
                        .expect("pass 1 validated every used glyph");
                    content.show(Str(&cid.to_be_bytes()));
                    x = round4(x + glyph.advance_pt);
                }
                end_synthetic(&mut content, synthetic);
                // L-BOXUNDER (R-29): the page's underline law, in box
                // space.
                if run.underline && !run.glyphs.is_empty() {
                    let geometry =
                        underline_geometry(&context.document.fonts[run.font], run.size_pt);
                    let y = line_baseline + geometry.offset_pt;
                    box_strokes.push(PageStroke {
                        width_pt: geometry.thickness_pt,
                        from: (round4(run.x_tw.to_points()), y),
                        to: (x, y),
                        color: run.color,
                    });
                }
            }
        }
        content.end_text();
        paint_strokes(&mut content, box_strokes);

        content.restore_state();

        // L-BOXIMAGE (R-29): the images of the lines, over the fill.
        for line in &tb.lines {
            for image in &line.images {
                let mut placed = image.clone();
                placed.x_tw = Twips::new(tb.x_tw.get() + image.x_tw.get());
                let bottom_tw = Twips::new(tb.y_tw.get() + line.baseline_tw.get());
                let scale = form_scale(context, image);
                emit_image(
                    &mut content,
                    &placed,
                    &ylaw,
                    height,
                    round4(bottom_tw.to_points()),
                    scale,
                );
            }
        }
    }

    // The pBdr bottom rules (I-07 amendment):
    // stroke per rule, after the underline strokes. The centerline
    // sits at top edge + thickness/2 in page coordinates (from the
    // top), flipped at emission.
    for rule in &page.rules {
        let top = round4(rule.top_tw.to_points());
        let thickness = round4(rule.thickness_tw.to_points());
        strokes.push(PageStroke {
            width_pt: thickness,
            from: (
                round4(rule.x0_tw.to_points()),
                ylaw.y(height - top - thickness / 2.0),
            ),
            to: (
                round4(rule.x1_tw.to_points()),
                ylaw.y(height - top - thickness / 2.0),
            ),
            // The Word default of a colorless border is black.
            color: rule.color.unwrap_or_default(),
        });
    }

    // The change bars (DOCX-NEW causa 19, law L-CHANGE-BAR): one
    // 0.1 pt black vertical stroke per changed paragraph, after the
    // rules. The geometry is resolved by the engine; here it is
    // pure drawing.
    for bar in &page.change_bars {
        strokes.push(PageStroke {
            width_pt: 0.1,
            from: (
                round4(bar.x_tw.to_points()),
                ylaw.y(height - round4(bar.top_tw.to_points())),
            ),
            to: (
                round4(bar.x_tw.to_points()),
                ylaw.y(height - round4(bar.bottom_tw.to_points())),
            ),
            color: Color::default(),
        });
    }

    // The page border frame (h24, law L-PGBORDERS): one stroke
    // per frame side, after the change bars - the same post-text
    // path, with the T22h y law on both endpoints of the
    // centerline. The Word default of a colorless side is black
    // (the shadow bands ride it).
    if let Some(frame) = &page.frame {
        for stroke in &frame.strokes {
            strokes.push(PageStroke {
                width_pt: round4(stroke.thickness_tw.to_points()),
                from: (
                    round4(stroke.x0_tw.to_points()),
                    ylaw.y(height - round4(stroke.y0_tw.to_points())),
                ),
                to: (
                    round4(stroke.x1_tw.to_points()),
                    ylaw.y(height - round4(stroke.y1_tw.to_points())),
                ),
                color: stroke.color.unwrap_or_default(),
            });
        }
    }

    // The table strokes (I-07 amendment, T17e): the horizontals
    // first, then the verticals, both after the pBdr rules. A
    // zero-thickness stroke is no stroke at all (a borderless
    // table draws nothing - the text and the fills survive).
    for table in &page.tables {
        for horizontal in &table.horizontals {
            if horizontal.thickness_tw.get() == 0 {
                continue;
            }
            let top = round4(horizontal.top_tw.to_points());
            let thickness = round4(horizontal.thickness_tw.to_points());
            strokes.push(PageStroke {
                width_pt: thickness,
                from: (
                    round4(horizontal.x0_tw.to_points()),
                    ylaw.y(height - top - thickness / 2.0),
                ),
                to: (
                    round4(horizontal.x1_tw.to_points()),
                    ylaw.y(height - top - thickness / 2.0),
                ),
                // The Word default of a colorless border is black.
                color: horizontal.color.unwrap_or_default(),
            });
        }
        for vertical in &table.verticals {
            if vertical.thickness_tw.get() == 0 {
                continue;
            }
            strokes.push(PageStroke {
                width_pt: round4(vertical.thickness_tw.to_points()),
                from: (
                    round4(vertical.x_tw.to_points()),
                    ylaw.y(height - vertical.y0_tw.to_points()),
                ),
                to: (
                    round4(vertical.x_tw.to_points()),
                    ylaw.y(height - vertical.y1_tw.to_points()),
                ),
                color: vertical.color.unwrap_or_default(),
            });
        }
    }

    paint_strokes(&mut content, strokes);

    // The painted freeforms above the text (G3, lotto 30, law
    // L-VMFREEFORM): LAST in the stream, the measured golden order
    // (the anchored shapes paint after every text object and every
    // rule of the page).
    for freeform in &page.freeforms {
        if !freeform.behind_text {
            paint_freeform(&mut content, freeform, &ylaw, height);
        }
    }

    content
}

/// Paint one freeform (G3, lotto 30, law L-VMFREEFORM, the measured
/// LibreOffice form of the L5-200 golden): the fill first - ONE
/// even-odd `f*` statement with every subpath concatenated, each
/// closed with `h` (the banner's letters are holes of the same
/// statement) - then one stroke statement per subpath, each in its
/// own `q <w> w 0 J 1 j` state (butt cap, round join, the quantized
/// strokeweight, the closepath riding every subpath).
fn paint_freeform(content: &mut Content, freeform: &RenderFreeform, ylaw: &YLaw, height: f64) {
    let box_x = freeform.x_tw.to_points();
    let box_y = freeform.y_tw.to_points();
    if let Some(fill) = freeform.fill {
        content.set_fill_rgb(
            color4(fill.r) as f32,
            color4(fill.g) as f32,
            color4(fill.b) as f32,
        );
        for subpath in &freeform.subpaths {
            emit_freeform_subpath(content, subpath, true, box_x, box_y, ylaw, height);
        }
        content.fill_even_odd();
    }
    if let Some(stroke) = freeform.stroke {
        content.set_stroke_rgb(
            color4(stroke.r) as f32,
            color4(stroke.g) as f32,
            color4(stroke.b) as f32,
        );
        for (index, subpath) in freeform.subpaths.iter().enumerate() {
            content.save_state();
            content.set_line_width(round4(freeform.stroke_width_tw.to_points()) as f32);
            content.set_line_cap(LineCapStyle::ButtCap);
            content.set_line_join(LineJoinStyle::RoundJoin);
            set_dash(content, freeform.dash.as_ref());
            // The way back would ink the gaps of an open dashed line.
            let closed = freeform.dash.is_none()
                || freeform.subpaths_closed.get(index).copied().unwrap_or(true);
            emit_freeform_subpath(content, subpath, closed, box_x, box_y, ylaw, height);
            content.stroke();
            content.restore_state();
        }
    }
}

/// Emit one subpath of a freeform: the points as absolute page
/// coordinates (the x twip-exact, the y through the T22h page law)
/// and the closepath `h` (the fill statements carry it per
/// subpath in the golden, the strokes always).
fn emit_freeform_subpath(
    content: &mut Content,
    subpath: &[(Twips, Twips)],
    closed: bool,
    box_x: f64,
    box_y: f64,
    ylaw: &YLaw,
    height: f64,
) {
    for (index, &(dx, dy)) in subpath.iter().enumerate() {
        let x = round4(box_x + dx.to_points());
        let y = ylaw.y(height - round4(box_y + dy.to_points()));
        if index == 0 {
            content.move_to(x as f32, y as f32);
        } else {
            content.line_to(x as f32, y as f32);
        }
    }
    if closed {
        content.close_path();
    }
}

/// The dashes of the stroke that follows (law L-DASH, R-29).
fn set_dash(content: &mut Content, dash: Option<&StrokeDash>) {
    let Some(dash) = dash else {
        return;
    };
    content.set_line_cap(match dash.cap {
        DashCap::Flat => LineCapStyle::ButtCap,
        DashCap::Round => LineCapStyle::RoundCap,
        DashCap::Square => LineCapStyle::ProjectingSquareCap,
    });
    let lengths = dash.lengths_pt.iter().map(|&length| round4(length) as f32);
    content.set_dash_pattern(lengths, 0.0);
}

/// The outline of a text box at the origin: a rect, or with a radius
/// the four sides joined by quarter circles (L-ROUNDBOX, R-29).
fn box_path(content: &mut Content, width: f64, height: f64, radius: f64) {
    let radius = radius.min(width / 2.0).min(height / 2.0);
    if radius <= 0.0 {
        content.rect(0.0, 0.0, width as f32, height as f32);
        return;
    }
    // The control points of the cubic closest to a quarter circle.
    let pull = radius * (1.0 - 0.552_284_75);
    let at = |x: f64, y: f64| (round4(x) as f32, round4(y) as f32);
    let (right, top) = (width - radius, height - radius);
    let start = at(radius, 0.0);
    content.move_to(start.0, start.1);
    for (side, first, second, corner_end) in [
        (
            at(right, 0.0),
            at(width - pull, 0.0),
            at(width, pull),
            at(width, radius),
        ),
        (
            at(width, top),
            at(width, height - pull),
            at(width - pull, height),
            at(right, height),
        ),
        (
            at(radius, height),
            at(pull, height),
            at(0.0, height - pull),
            at(0.0, top),
        ),
        (at(0.0, radius), at(0.0, pull), at(pull, 0.0), start),
    ] {
        content.line_to(side.0, side.1);
        content.cubic_to(
            first.0,
            first.1,
            second.0,
            second.1,
            corner_end.0,
            corner_end.1,
        );
    }
    content.close_path();
}
