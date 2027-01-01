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

//! The WordprocessingML parser (task T07, rule R-13, interface
//! I-02): a streaming pull-parse of the main document part into
//! the model vocabulary built in T06.
//!
//! Design:
//! - the part is read once with [`Package::read_part`] (a single
//!   decompression; the streamed [`Package::open_stream`] re-opens
//!   and re-decompresses the entry on every refill) and parsed
//!   event by event with `quick-xml`: no DOM, no tree;
//! - element names match on the full prefixed form (`w:p`): Word,
//!   LibreOffice and python-docx all serialize with the `w:`
//!   prefix (documented in the T07 report);
//! - what the parser does not know is never an error: benign
//!   allowlisted elements are skipped and counted (I-02 decision
//!   8), anything else becomes an [`UnsupportedFeature`] (I-02
//!   principle 2);
//! - a valid document is never refused (plan 13.2-5): errors are
//!   only for broken XML, broken encoding or hostile nesting.

mod body;
mod fonttable;
mod hidden_styles;
mod ink;
mod math;
mod notes;
mod paragraph;
mod part;
mod run;
mod sdt;
mod section;
mod settings;
mod table;
mod theme_ink;

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use quick_xml::Reader;
use quick_xml::events::{BytesDecl, BytesStart, Event};

use crate::document::{DocProperties, Document, HeaderFooterPart, NoteEntry};
use crate::error::ModelError;
use crate::run::Revision;
use hidden_styles::HiddenStyles;
use theme_ink::ThemeInk;

use crate::unsupported::{Feature, SkippedElement, Stage, UnsupportedFeature};
use ooxml_pkg::{Package, PkgError, RelKind, Relationship, TargetMode};

/// Maximum element nesting accepted in the document part (I-02
/// parser invariant). Real Word documents stay far below; anything
/// deeper stops the parse with [`ModelError::NestingTooDeep`],
/// never an unbounded walk. DOCX-NEW causa 7 (law L-BIGSTACK): the
/// cap rose from 256 to 65536 - LibreOffice renders a 5000-level
/// nested-table document (element depth 15005), and the recursive
/// consumers now run on a dedicated big-stack thread (the engine),
/// so the cap is a sanity guard only, never a stack proxy.
const MAX_ELEMENT_DEPTH: usize = 65_536;

/// One ST_TwipsMeasure value: a signed integer (twips) or a
/// DOCX-NEW causa 7 universal measure (a decimal with a unit
/// suffix, ECMA-376 Part 1 §22.9.2.15 - the strict-OOXML documents
/// write `612pt`, `1.5cm`). The conversion lives in
/// `mantoconvert_units::Twips::parse_measure` (law L-UMASURE), the
/// shared home so the styles parser reads the same law.
pub(crate) fn parse_twips_measure(raw: &str) -> Result<mantoconvert_units::Twips, String> {
    mantoconvert_units::Twips::parse_measure(raw).ok_or_else(|| "not a measure".to_owned())
}

/// Benign elements skipped and counted wherever they appear (I-02
/// decision 8): Word writes them by the hundreds (revision
/// markers, spell-check state, bookmarks, render caches); they
/// carry no text and no layout meaning. `w:rsid*` attributes are
/// counted the same way, under one name.
///
/// `w:tblLook` LEFT this list in DOCX-NEW2 causa C5a: the
/// conditional-format flags now parse into `TableProps.look` (the
/// `w:tblStylePr` fills they select render since C5a) - a look
/// selecting conditions the style does not declare stays inert.
///
/// `w:separator`/`w:continuationSeparator` joined in T21a (verbale
/// lacuna 2): the marker runs of the notes-part boilerplate entries
/// carry no text and no layout meaning of their own - the separator
/// rectangle the golden master draws is synthesized by the engine
/// (T21b law L3), not by these runs.
///
/// `w:commentRangeStart`/`w:commentRangeEnd`/`w:commentReference`
/// joined in the «commenti Word» micro-task (serie qualità 1,
/// `TMP/commenti/passo0/`): LibreOffice headless does not render
/// the comment - its text is absent from the golden pdf of leg-10,
/// the only carrier of 128 documents - so the markers are
/// zero-width and benign. The `word/comments.xml` part stays
/// unread (declared lacuna L3: neither side renders the comment).
///
/// `w:tblCaption` joined in T28j (law L6): the caption string is
/// inert for the layout - the golden master emits byte-identical
/// content streams with and without it - so it is skipped and
/// counted, never a fallback reason.
const ALLOWLISTED_ELEMENTS: &[&str] = &[
    "w:proofErr",
    "w:bookmarkStart",
    "w:bookmarkEnd",
    "w:lastRenderedPageBreak",
    "w:tblCaption",
    "w:separator",
    "w:continuationSeparator",
    "w:commentRangeStart",
    "w:commentRangeEnd",
    "w:commentReference",
    // DOCX-NEW causa 18 (probe `passo0_c18_probe6.py`): the smartTag
    // property element - in its real shape a direct child of
    // `w:smartTag` - is inert in LibreOffice (the tag is transparent,
    // L-SMARTTAG).
    "w:smartTagPr",
];

/// `w:pPr` children known to WordprocessingML but not carried by
/// the I-02 paragraph vocabulary: skipped and **counted**, never
/// silent (R-01 D9 - the T07 slice skipped them silently). The
/// children the vocabulary does carry are parsed in `parse_ppr`
/// (T08); the paragraph-mark `w:rPr` has its own arm (R-01 D10).
/// Anything else inside `w:pPr` is unknown and becomes
/// `Feature::Other`.
const PPR_UNREPRESENTED_ELEMENTS: &[&str] = &[
    "w:keepLines",
    "w:suppressLineNumbers",
    // `w:pBdr` left this list in T11a (I-02 amendment, 11 Nov
    // 2026): its bottom side is parsed; the other sides are
    // counted under qualified names inside the subtree parser.
    "w:kinsoku",
    "w:wordWrap",
    "w:overflowPunct",
    "w:topLinePunct",
    "w:autoSpaceDE",
    "w:autoSpaceDN",
    "w:bidi",
    "w:adjustRightInd",
    "w:mirrorIndents",
    "w:suppressOverlap",
    "w:textDirection",
    "w:textAlignment",
    "w:textboxTightWrap",
    "w:outlineLvl",
    "w:divId",
    "w:cnfStyle",
];

/// `w:rPr` children known to WordprocessingML but not carried by
/// the I-02 run vocabulary: skipped and counted, never silent
/// (R-01 D6/D9). The run `w:spacing` (character tracking) and
/// `w:kern` left this list in T12e (I-02 amendment, 13 Nov 2026):
/// both are parsed into `RunProps`. Anything else inside `w:rPr`
/// is unknown and becomes `Feature::Other`.
const RPR_UNREPRESENTED_ELEMENTS: &[&str] = &[
    // Language (R-01 D9). The complex-script twins `w:bCs`/`w:iCs`/
    // `w:szCs` left this list for `RunProps` (G3 law L-SIZCS).
    "w:lang",
    // Common formatting the vocabulary does not carry (yet).
    "w:strike",
    "w:dstrike",
    // G3 (law L-WSCALE): `w:w` is the text scale, parsed above.
    "w:em",
    "w:fitText",
    "w:shd",
    // Benign editing/compat state.
    "w:noProof",
    "w:snapToGrid",
    "w:webHidden",
    "w:specVanish",
    "w:rtl",
    "w:cs",
    "w:rPrChange",
    // DOCX-NEW causa 18 (L-W14-INERT): the Word 2010 text effects are
    // inert in LibreOffice - the A/B probes on L6-64 and L4-125
    // render righe_ok 100% with the elements stripped - so they are
    // counted, never silent, but carry no `Feature::Other`. The
    // effect children (schemeClr, srgbClr, noFill...) live inside
    // the skipped subtree.
    "w14:glow",
    "w14:ligatures",
    "w14:shadow",
    "w14:textOutline",
    "w14:textFill",
    // Same family, measured on L5-103 (probe `passo0_c18_probe6.py`:
    // stripping both leaves righe_ok 100%).
    "w14:props3d",
    "w14:reflection",
    // DOCX-NEW causa 18 (probe `passo0_c18_probe6.py` on L4-44): the
    // smartTag property element in rPr is inert - the tag itself is
    // transparent (L-SMARTTAG), its run property carries nothing.
    "w:smartTagPr",
    // (The paragraph-mark `w:del`/`w:ins` left this list in causa 19:
    // they gained an explicit arm in parse_rpr that raises the
    // change-bar flag, L-CHANGE-BAR.)
];

/// Parse the main document part of `package` into the document
/// model (I-02). The T07 entry point.
///
/// Core properties (`docProps/core.xml`) are deliberately left
/// empty: they land in T12 (documented deferral in the T07
/// report).
pub fn parse(package: &Package) -> Result<Document, ModelError> {
    let part = package
        .document_part()
        .map(|info| info.name.clone())
        .ok_or_else(|| {
            ModelError::Package(PkgError::PartMissing {
                name: "word/document.xml".to_owned(),
            })
        })?;
    let bytes = package.read_part(&part)?;
    let xml = std::str::from_utf8(&bytes)
        .map_err(|err| ModelError::Encoding(format!("part '{part}' is not valid UTF-8: {err}")))?;
    // DOCX-NEW causa 3b (law L-SDT): the sdt shells read through -
    // one pass before the body walker, zero cost without wrappers
    // (the certified corpora).
    let xml = sdt::strip_sdt(xml, &part)?;
    let document_rels = package.relationships(&part)?;

    let hidden_styles = Rc::new(HiddenStyles::read(package));
    let theme = Rc::new(ThemeInk::read(package));
    let mut context =
        ParseContext::for_body(document_rels.to_vec(), hidden_styles.clone(), theme.clone());
    let mut scanner = Scanner::new(xml.as_ref(), part.clone());
    let sections = body::parse_body(&mut scanner, &mut context)?;

    // The header/footer parts referenced by some section (T20a,
    // R-09 slice): parsed with the run vocabulary, only when
    // referenced, each once. A referenced part missing from the
    // package is skipped silently (documented gap: the section
    // renders no header/footer and reports nothing about it).
    let mut header_footer_parts: BTreeMap<String, HeaderFooterPart> = BTreeMap::new();
    for section in &sections {
        for name in section.headers_footers.part_names() {
            if header_footer_parts.contains_key(name) {
                continue;
            }
            let Ok(bytes) = package.read_part(name) else {
                continue;
            };
            let xml = std::str::from_utf8(&bytes).map_err(|err| {
                ModelError::Encoding(format!("part '{name}' is not valid UTF-8: {err}"))
            })?;
            // L-SDT: the part reads through its sdt shells too.
            let xml = sdt::strip_sdt(xml, name)?;
            let rels = package.relationships(name)?.to_vec();
            let (parsed, part_context) = part::parse_part(
                xml.as_ref(),
                name,
                rels,
                hidden_styles.clone(),
                theme.clone(),
            )?;
            header_footer_parts.insert(name.to_owned(), parsed);
            context.append_reports(part_context);
        }
    }

    // T21a: the footnote/endnote parts referenced by the document
    // part, discovered through its relationships (the header/footer
    // law, minus the section indirection: the notes parts hang off
    // the document itself). Parsed with the run vocabulary, each
    // part once. A referenced part missing from the package is
    // skipped silently (documented gap, the T20a code shape).
    let mut footnotes: Vec<NoteEntry> = Vec::new();
    let mut endnotes: Vec<NoteEntry> = Vec::new();
    let mut parsed_note_parts: Vec<&str> = Vec::new();
    for relationship in document_rels {
        let (is_endnote, name) = match (&relationship.kind, relationship.target.as_str()) {
            (RelKind::Footnotes, name) => (false, name),
            (RelKind::Endnotes, name) => (true, name),
            _ => continue,
        };
        if relationship.mode != TargetMode::Internal || parsed_note_parts.contains(&name) {
            continue;
        }
        let Ok(bytes) = package.read_part(name) else {
            continue;
        };
        let xml = std::str::from_utf8(&bytes).map_err(|err| {
            ModelError::Encoding(format!("part '{name}' is not valid UTF-8: {err}"))
        })?;
        // L-SDT: the notes parts read through their sdt shells too.
        let xml = sdt::strip_sdt(xml, name)?;
        let rels = package.relationships(name)?.to_vec();
        let (mut parsed, part_context) = notes::parse_notes(
            xml.as_ref(),
            name,
            rels,
            hidden_styles.clone(),
            theme.clone(),
        )?;
        if is_endnote {
            endnotes.append(&mut parsed);
        } else {
            footnotes.append(&mut parsed);
        }
        context.append_reports(part_context);
        parsed_note_parts.push(name);
    }

    let mut document = Document::from_parts(
        sections,
        DocProperties::default(),
        context.unsupported,
        context.skipped,
        header_footer_parts,
        footnotes,
        endnotes,
    );
    // T28d, law HF-L2: the even/odd switch of the settings part -
    // set after `from_parts`, which defaults it off (the field is
    // public vocabulary: direct callers build the default).
    document.even_and_odd_headers = settings::even_and_odd_headers(package);
    document.compatibility_mode = settings::compatibility_mode(package);
    document.do_not_use_html_paragraph_auto_spacing =
        settings::do_not_use_html_paragraph_auto_spacing(package);
    document.web_view = settings::web_view(package);
    document.split_page_break = settings::split_page_break(package);
    document.balance_space_width = settings::balance_space_width(package);
    // DOCX-NEW causa 13 (law L-NUMTAB): the default tab grid step.
    document.default_tab_stop = settings::default_tab_stop(package);
    document.auto_hyphenation = settings::auto_hyphenation(package);
    // DOCX-NEW causa 19 (L-PALETTE): the tracked-change author
    // registry, body first then the parts' new authors.
    document.revision_authors = context.revision_authors;
    // G3 L-FONTTABLE (b): the font voices of the fontTable part
    // (the settings shape - an absent or malformed part reads as
    // empty).
    document.font_table = fonttable::parse(package);
    Ok(document)
}

/// Shared parse state: the relationships of the part being parsed
/// (hyperlink and header/footer targets, I-01), the two
/// transparency reports of I-02 - deduplicated within one part -
/// and the location the reports carry ("body" for the document
/// part, the canonical part name for a header/footer part, T20a:
/// the reports never deduplicate across parts).
pub(crate) struct ParseContext {
    rels: Vec<Relationship>,
    location: String,
    unsupported: Vec<UnsupportedFeature>,
    skipped: Vec<SkippedElement>,
    /// The table nesting depth (T28n): 0 outside tables, 1 inside a
    /// top-level `w:tbl`, deeper for nesting. The pct `w:tblW` is
    /// vocabulary at the top level only - a nested percentage keeps
    /// the honest `Feature::Table` (law W1 is top-level).
    table_depth: usize,
    /// The tracked-change authors in order of first appearance
    /// (causa 19, L-PALETTE): the index decides the palette color.
    revision_authors: Vec<String>,
    /// The stack of open tracked-change wrappers (causa 19): runs
    /// parsed inside take the top of the stack.
    revision_stack: Vec<Revision>,
    /// A `w:del`/`w:ins` was met inside an rPr (causa 19): the
    /// paragraph-MARK change - read and reset by `parse_ppr` after
    /// the mark rPr. A run rPr never carries them (schema), so the
    /// flag can only come from the pilcrow.
    revision_mark_in_rpr: bool,
    /// The style ids of the headings the `\t` switch of a TOC field
    /// names (causa C2, law L-C2, R-04): their paragraphs carry the
    /// `after_toc_field` flag - LibreOffice resolves their direct
    /// `w:spacing` from the style.
    toc_headings: Vec<String>,
    /// A TOC field is open across paragraph boundaries (law
    /// L-TOCLINK): the TOC result spans many paragraphs, so its state
    /// lives on the context, not in the per-paragraph `FieldState`.
    toc_open: bool,
    /// The `w:after` the open paragraph declares itself, in twips: its
    /// inline VML pictures keep it below them (L-VMLAFTER, R-30).
    pub(crate) space_after_tw: i32,
    /// The styles that hide their text (L-STYLEHIDDEN, R-48).
    pub(crate) hidden_styles: Rc<HiddenStyles>,
    /// What the theme draws the shapes with (L-THEMEINK, R-29).
    pub(crate) theme: Rc<ThemeInk>,
    /// Whether the style of the open paragraph is one of them.
    pub(crate) paragraph_hidden: bool,
    /// The `w:vanish` the last `w:rPr` declared itself.
    pub(crate) declared_vanish: Option<bool>,
}

impl ParseContext {
    /// The context of the main document part.
    pub(crate) fn for_body(
        rels: Vec<Relationship>,
        hidden_styles: Rc<HiddenStyles>,
        theme: Rc<ThemeInk>,
    ) -> Self {
        Self {
            rels,
            location: "body".to_owned(),
            unsupported: Vec::new(),
            skipped: Vec::new(),
            table_depth: 0,
            revision_authors: Vec::new(),
            revision_stack: Vec::new(),
            revision_mark_in_rpr: false,
            toc_headings: Vec::new(),
            toc_open: false,
            space_after_tw: 0,
            hidden_styles,
            theme,
            paragraph_hidden: false,
            declared_vanish: None,
        }
    }

    /// The context of one header/footer part (T20a): its own
    /// relationships and its canonical name as the report location.
    pub(crate) fn for_part(
        rels: Vec<Relationship>,
        location: String,
        hidden_styles: Rc<HiddenStyles>,
        theme: Rc<ThemeInk>,
    ) -> Self {
        Self {
            rels,
            location,
            unsupported: Vec::new(),
            skipped: Vec::new(),
            table_depth: 0,
            revision_authors: Vec::new(),
            revision_stack: Vec::new(),
            revision_mark_in_rpr: false,
            toc_headings: Vec::new(),
            toc_open: false,
            space_after_tw: 0,
            hidden_styles,
            theme,
            paragraph_hidden: false,
            declared_vanish: None,
        }
    }

    /// Whether this context parses a header/footer part (T20b):
    /// the part mode changes the complex-field law - a PAGE/NUMPAGES
    /// field becomes an evaluable placeholder instead of an honest
    /// reason (law L6 of the T20 passo-0 verbale).
    pub(crate) fn is_part(&self) -> bool {
        self.location != "body"
    }

    /// Merge the reports of a finished part context into this one
    /// (T20a): a plain append - the same feature found in the body
    /// and in a part, or in two parts, stays on one line each,
    /// located where it was found.
    pub(crate) fn append_reports(&mut self, other: ParseContext) {
        self.unsupported.extend(other.unsupported);
        self.skipped.extend(other.skipped);
        // Causa 19: the parts append their NEW authors after the
        // body's (L-PALETTE - dedup by name, first appearance wins).
        for author in other.revision_authors {
            if !self.revision_authors.contains(&author) {
                self.revision_authors.push(author);
            }
        }
    }

    /// The index of a tracked-change author, registering it on
    /// first sight (causa 19, L-PALETTE: the order of first
    /// appearance decides the palette color).
    pub(crate) fn revision_author_index(&mut self, author: &str) -> u16 {
        if let Some(index) = self.revision_authors.iter().position(|a| a == author) {
            index as u16
        } else {
            self.revision_authors.push(author.to_owned());
            (self.revision_authors.len() - 1) as u16
        }
    }

    /// Open a tracked-change wrapper (causa 19): the runs parsed
    /// inside take this revision.
    pub(crate) fn push_revision(&mut self, revision: Revision) {
        self.revision_stack.push(revision);
    }

    /// Close the innermost tracked-change wrapper.
    pub(crate) fn pop_revision(&mut self) {
        self.revision_stack.pop();
    }

    /// The revision of the innermost open wrapper, if any.
    pub(crate) fn current_revision(&self) -> Option<Revision> {
        self.revision_stack.last().cloned()
    }

    /// A `w:del`/`w:ins` met inside an rPr (causa 19): the
    /// paragraph-mark change raises the change-bar flag.
    pub(crate) fn note_revision_mark_in_rpr(&mut self) {
        self.revision_mark_in_rpr = true;
    }

    /// Read and reset the paragraph-mark revision flag.
    pub(crate) fn take_revision_mark_in_rpr(&mut self) -> bool {
        std::mem::take(&mut self.revision_mark_in_rpr)
    }

    /// Record an unsupported feature once per distinct feature:
    /// one line per feature in the report, not one per encounter.
    pub(crate) fn note_unsupported(&mut self, feature: Feature) {
        if !self
            .unsupported
            .iter()
            .any(|found| found.feature == feature)
        {
            self.unsupported.push(UnsupportedFeature {
                feature,
                stage: Stage::Parser,
                location: self.location.clone(),
            });
        }
    }

    /// Count one more allowlisted element (I-02 decision 8).
    pub(crate) fn note_skipped(&mut self, element: &str) {
        let name = element.to_owned();
        if let Some(found) = self.skipped.iter_mut().find(|found| found.element == name) {
            found.count += 1;
        } else {
            self.skipped.push(SkippedElement {
                element: name,
                count: 1,
            });
        }
    }

    /// Count the `w:rsid*` attributes of one element (I-02
    /// decision 8): revision identifiers, no layout meaning. All
    /// the variants (`w:rsidR`, `w:rsidRPr`, ...) aggregate under
    /// one report line.
    pub(crate) fn count_rsid_attributes(&mut self, element: &BytesStart<'_>) {
        let count = element
            .attributes()
            .flatten()
            .filter(|attribute| attribute.key.as_ref().starts_with("w:rsid"))
            .count();
        for _ in 0..count {
            self.note_skipped("w:rsid*");
        }
    }

    /// The relationship with this id, if any (hyperlink and
    /// header/footer targets).
    pub(crate) fn relationship(&self, id: &str) -> Option<&Relationship> {
        self.rels.iter().find(|rel| rel.id == id)
    }
}

/// Event source with depth tracking (the nesting limit) and typed
/// error conversion. Events borrow the source text: nothing is
/// copied per event.
pub(crate) struct Scanner<'a> {
    reader: Reader<&'a [u8]>,
    depth: usize,
    part: String,
    xml_version: quick_xml::XmlVersion,
    portions: PortionTracker,
    /// The open elements that declare `xml:space`: depth, preserved.
    spaces: Vec<(usize, bool)>,
}

/// What divides the text into stretches of equal formatting (law
/// L-PORTIONFIT, R-03): the declared `w:rPr` of the run being read,
/// that of the last run with content, and whether something between
/// them divides the text whatever their formatting.
#[derive(Default)]
struct PortionTracker {
    declared: DefaultHasher,
    rpr_depth: Option<usize>,
    last: Option<u64>,
    divided: bool,
}

impl PortionTracker {
    /// An element starts (`depth` counts it) or stands empty.
    fn enter(&mut self, element: &BytesStart<'_>, depth: Option<usize>) {
        match element.name().as_ref() {
            "w:p" => self.last = None,
            "w:r" => self.declared = DefaultHasher::new(),
            "w:rPr" => self.rpr_depth = depth.or(self.rpr_depth),
            "w:bookmarkStart" | "w:bookmarkEnd" | "w:hyperlink" | "w:fldChar" | "w:fldSimple" => {
                self.divided = true;
            }
            "w:noProof" => {}
            _ if self.rpr_depth.is_some() => {
                let raw: &str = element;
                raw.trim_end().hash(&mut self.declared);
            }
            _ => {}
        }
    }

    /// An element ends; `depth` still counts it.
    fn leave(&mut self, name: &str, depth: usize) {
        if self.rpr_depth == Some(depth) {
            self.rpr_depth = None;
        }
        self.divided |= matches!(name, "w:hyperlink" | "w:fldSimple");
    }
}

impl<'a> Scanner<'a> {
    pub(crate) fn new(xml: &'a str, part: String) -> Self {
        Self {
            reader: Reader::from_str(xml),
            depth: 0,
            part,
            xml_version: quick_xml::XmlVersion::Implicit1_0,
            portions: PortionTracker::default(),
            spaces: Vec::new(),
        }
    }

    /// Whether the innermost `xml:space` above this point preserves the
    /// blanks (L-XMLSPACE).
    pub(crate) fn preserves_blanks(&self) -> bool {
        self.spaces.last().is_some_and(|(_, preserved)| *preserved)
    }

    /// Whether the run just read opens a new stretch of text. Only a
    /// run with content counts; `ends_in_text` tells that the next one may go on
    /// from it.
    pub(crate) fn opens_portion(&mut self, ends_in_text: bool) -> bool {
        let declared = Some(self.portions.declared.finish());
        let opens = self.portions.divided || self.portions.last != declared;
        self.portions.last = declared;
        self.portions.divided = !ends_in_text;
        opens
    }

    /// The next event. `Start` grows the depth (checked against
    /// the nesting limit), `End` shrinks it, a declaration fixes
    /// the XML version used for attribute-value normalization.
    pub(crate) fn next(&mut self) -> Result<Event<'a>, ModelError> {
        let event = self.reader.read_event().map_err(|_| self.xml_error())?;
        match &event {
            Event::Start(element) => {
                self.depth += 1;
                if self.depth > MAX_ELEMENT_DEPTH {
                    return Err(ModelError::NestingTooDeep {
                        location: self.part.clone(),
                        depth: self.depth,
                        limit: MAX_ELEMENT_DEPTH,
                    });
                }
                self.portions.enter(element, Some(self.depth));
                let raw: &str = element;
                if raw.contains("xml:space") {
                    let declared = self.attribute(element, "xml:space")?;
                    let preserved = declared.as_deref() == Some("preserve");
                    self.spaces.push((self.depth, preserved));
                }
            }
            Event::Empty(element) => self.portions.enter(element, None),
            Event::End(element) => {
                self.portions.leave(element.name().as_ref(), self.depth);
                if self.spaces.last().is_some_and(|(at, _)| *at == self.depth) {
                    self.spaces.pop();
                }
                self.depth = self.depth.saturating_sub(1);
            }
            Event::Decl(decl) => self.xml_version = xml_version_of(decl),
            _ => {}
        }
        Ok(event)
    }

    /// Skip the rest of an element whose `Start` was just read:
    /// the balanced subtree is consumed, nesting-safe.
    pub(crate) fn skip_subtree(&mut self) -> Result<(), ModelError> {
        let depth = self.depth;
        loop {
            match self.next()? {
                Event::End(_) if self.depth < depth => return Ok(()),
                Event::Eof => return Err(self.xml_error()),
                _ => {}
            }
        }
    }

    /// Skip the content of an element that was just matched,
    /// unless it was self-closing (`Empty`): nothing to skip.
    pub(crate) fn skip_content(&mut self, empty: bool) -> Result<(), ModelError> {
        if empty { Ok(()) } else { self.skip_subtree() }
    }

    /// Malformed or truncated XML at the current position.
    pub(crate) fn xml_error(&self) -> ModelError {
        ModelError::XmlInvalid {
            part: self.part.clone(),
            position: usize::try_from(self.reader.buffer_position()).unwrap_or(usize::MAX),
        }
    }

    /// One attribute value, unescaped, as an owned string.
    pub(crate) fn attribute(
        &self,
        element: &BytesStart<'_>,
        key: &str,
    ) -> Result<Option<String>, ModelError> {
        for attribute in element.attributes() {
            let attribute = attribute.map_err(|_| self.xml_error())?;
            if attribute.key.as_ref() == key {
                let value = attribute
                    .normalized_value(self.xml_version)
                    .map_err(|_| self.xml_error())?;
                return Ok(Some(value.into_owned()));
            }
        }
        Ok(None)
    }

    /// One attribute value as twips (a signed integer, or a
    /// DOCX-NEW causa 7 universal measure: a decimal with a unit
    /// suffix - ECMA-376 Part 1 §22.9.2.15, the strict-OOXML flavor
    /// writes `612pt`, `155.85pt`). The units convert at their
    /// factors, rounded to the nearest twip.
    pub(crate) fn attribute_twips(
        &self,
        element: &BytesStart<'_>,
        key: &str,
    ) -> Result<Option<mantoconvert_units::Twips>, ModelError> {
        self.attribute(element, key)?
            .map(|value| parse_twips_measure(&value))
            .transpose()
            .map_err(|_| self.xml_error())
    }

    /// One attribute value as an unsigned integer.
    pub(crate) fn attribute_u32(
        &self,
        element: &BytesStart<'_>,
        key: &str,
    ) -> Result<Option<u32>, ModelError> {
        self.attribute(element, key)?
            .map(|value| value.parse::<u32>())
            .transpose()
            .map_err(|_| self.xml_error())
    }

    /// Resolve one entity or character reference (R-13 par. 3:
    /// entities are unescaped, nothing else changes). docx has no
    /// DTD, so only the predefined entities and numeric character
    /// references are legal.
    pub(crate) fn resolve_reference(
        &self,
        reference: &quick_xml::events::BytesRef<'_>,
    ) -> Result<char, ModelError> {
        let name: &str = reference;
        let resolved = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            other => {
                if let Some(hex) = other
                    .strip_prefix("#x")
                    .or_else(|| other.strip_prefix("#X"))
                {
                    u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                } else if let Some(decimal) = other.strip_prefix('#') {
                    decimal.parse::<u32>().ok().and_then(char::from_u32)
                } else {
                    None
                }
            }
        };
        resolved.ok_or_else(|| self.xml_error())
    }

    /// The XML version of the document (for EOL and attribute
    /// normalization).
    pub(crate) fn xml_version(&self) -> quick_xml::XmlVersion {
        self.xml_version
    }
}

/// XML version of a declaration; 1.0 without one. Same logic as
/// the internal helper of `ooxml-pkg`.
fn xml_version_of(decl: &BytesDecl<'_>) -> quick_xml::XmlVersion {
    match decl.version().as_deref() {
        Ok("1.1") => quick_xml::XmlVersion::Explicit1_1,
        Ok(_) => quick_xml::XmlVersion::Explicit1_0,
        Err(_) => quick_xml::XmlVersion::Implicit1_0,
    }
}

/// Is this element name in the I-02 allowlist (skip and count)?
pub(crate) fn is_allowlisted(name: &str) -> bool {
    ALLOWLISTED_ELEMENTS.contains(&name)
}

/// Is this `w:pPr` child known but not carried by the vocabulary
/// (R-01 D9: counted, never silent)?
pub(crate) fn is_ppr_unrepresented(name: &str) -> bool {
    PPR_UNREPRESENTED_ELEMENTS.contains(&name)
}

/// Is this `w:rPr` child known but not carried by the vocabulary
/// (R-01 D6/D9: counted, never silent)?
pub(crate) fn is_rpr_unrepresented(name: &str) -> bool {
    RPR_UNREPRESENTED_ELEMENTS.contains(&name)
}

/// ST_OnOff (R-01 par. 4.5): a missing `w:val` means on, and so do
/// `true`/`1`/`on`; `false`/`0`/`off` mean off. The explicit off is
/// a value, distinct from the element being absent.
pub(crate) fn on_off(scanner: &Scanner<'_>, element: &BytesStart<'_>) -> Result<bool, ModelError> {
    let off = matches!(
        scanner.attribute(element, "w:val")?.as_deref(),
        Some("false") | Some("0") | Some("off")
    );
    Ok(!off)
}

/// An ST_OnOff ATTRIBUTE (ERRATA L-LISTSPACING): absent -> `None`
/// (inherit), present -> `Some(value)` with the same true/false
/// mapping as [`on_off`]. The presence is the payload the boundary
/// law reads - the value is inert in LibreOffice (matrix
/// `TMP\g3\lsp-errata`, auto0-both == auto1-both).
pub(crate) fn on_off_attribute(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    key: &str,
) -> Result<Option<bool>, ModelError> {
    match scanner.attribute(element, key)? {
        None => Ok(None),
        Some(value) => Ok(Some(!matches!(value.as_str(), "false" | "0" | "off"))),
    }
}

/// The `Feature::Other` payload for an unknown element name.
pub(crate) fn feature_other(name: &str) -> Feature {
    Feature::Other(name.to_owned())
}
