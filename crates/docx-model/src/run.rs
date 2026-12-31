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

//! Run vocabulary (I-02): runs, run formatting, and the run content
//! kinds (text, breaks, tabs, images, hyperlinks, fields, footnote
//! references).

use crate::Paragraph;
use crate::image::AnchorWrap;
use crate::image::ImageRef;
use crate::math::MathZone;
use mantoconvert_units::Emu;
use mantoconvert_units::HalfPoints;

/// A run: one sequence of text with uniform formatting (I-02).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    /// Style id; resolution belongs to `docx-styles` (I-03).
    pub style_id: Option<String>,
    /// Direct character formatting.
    pub props: RunProps,
    /// What the run contains.
    pub content: Vec<RunContent>,
    /// The tracked-change mark (DOCX-NEW causa 19, REVISIONI-MARCHE):
    /// the wrapper the run was parsed inside. `None` on ordinary
    /// runs; the marks render from it (author color, strike,
    /// underline - the measured laws of `verbale-c19-passo0.md`).
    pub revision: Option<Revision>,
    /// Hidden text (L-FIX-210, law L-HIDDEN): the run's own `w:vanish`
    /// is on. Its content is dropped at parse time; the flag records
    /// that the run was hidden.
    pub hidden: bool,
    /// `w:specVanish` (I-02 amendment, law L-RUNIN, R-48): on a hidden
    /// paragraph mark, the paragraph is a run-in of the next one.
    pub run_in: bool,
    /// Whether the run opens a new stretch of text (I-02 amendment, law
    /// L-PORTIONFIT, R-03): its declared formatting differs from the
    /// previous run's, or a bookmark, a field or a hyperlink divides
    /// them.
    pub opens_portion: bool,
    /// `w:customMarkFollows` of the note reference of the run (I-02
    /// amendment, law L-NOTECUSTOM, R-27): the text after the reference is
    /// the mark of the note, in place of its number.
    pub custom_note_mark: bool,
}

/// The tracked-change mark of a run (I-02 amendment, causa 19).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Revision {
    /// Which wrapper the run came from.
    pub kind: RevisionKind,
    /// Index into `Document::revision_authors` - the order of first
    /// appearance decides the palette color (law L-PALETTE: the
    /// first-appearing author always takes (198,146,0), whatever
    /// the name - the swap probe `probe_c19_2.py`).
    pub author: u16,
}

/// The tracked-change kinds (I-02 amendment, causa 19): deletion,
/// insertion and the two halves of a move (the moved text renders
/// at BOTH source and destination, law L-MOVES).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RevisionKind {
    Delete,
    Insert,
    MoveFrom,
    MoveTo,
}

/// Direct character formatting (I-02). Every field is optional:
/// `None` means "inherit from the style chain".
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunProps {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<UnderlineStyle>,
    /// Requested font family; substitution happens in `fonts`
    /// (R-10).
    pub font_family: Option<String>,
    /// Theme reference of the ascii slot (R-01 par. 4.4, I-02
    /// amendment 9 Nov 2026): declared by `w:asciiTheme`, resolved
    /// against the theme by `docx-styles` (I-03). An explicit
    /// [`font_family`](Self::font_family) wins over it (R-01 D1).
    pub font_theme: Option<ThemeFontKind>,
    /// Font size in half points (24 = 12 pt).
    pub font_size: Option<HalfPoints>,
    /// Text color.
    pub color: Option<Color>,
    /// `w:color w:val="auto"` (law L-AUTOCOLOR, R-36): no color of its
    /// own, and none from the styles.
    pub color_auto: bool,
    /// Highlight background color.
    pub highlight: Option<Color>,
    /// Superscript/subscript (T12d law, ratified 12 Nov 2026): the
    /// composition reduces the size and shifts the baseline; since
    /// then a modeled feature, no longer in the I-02 unsupported
    /// vocabulary.
    pub vert_align: Option<VertAlign>,
    /// `w:position` (I-02 amendment, law L-POSITION): half points above
    /// the baseline, negative below it. It wins over `vert_align`.
    pub position: Option<i32>,
    /// The size of the style that declares `position` (I-02 amendment,
    /// L-POSITION): the shift is a share of it. `None` = the run's own.
    pub position_base: Option<HalfPoints>,
    /// Character tracking (T12e, I-02 amendment ratified 13 Nov
    /// 2026): raw `w:rPr/w:spacing` value in twentieths of a point
    /// (tracking per glyph = val/20 pt, independent of the body
    /// size). Consumed additively with the kern by shaping.
    pub tracking: Option<i32>,
    /// Pair kerning (T12e, I-02 amendment ratified 13 Nov 2026):
    /// raw `w:kern` value. The consumption is boolean on val > 0
    /// (K1, observed on the golden master: the ECMA half-point
    /// threshold is ignored), the raw value survives the parse so
    /// an explicit zero can override a style declaration.
    pub kern: Option<i32>,
    /// All caps (DOCX-NEW causa 8, law L-CAPS): the run text
    /// uppercases at composition - the golden renders the glyphs
    /// and the text layer uppercase alike. The cascade OR-merges
    /// it like bold.
    pub caps: Option<bool>,
    /// Small caps (DOCX-NEW causa 10, law L-SMALLCAPS): the run text
    /// uppercases with the originally-lowercase letters at 0.8x the
    /// run size (measured on the LO probe: Tf 9.6 on a 12 pt run) -
    /// the originally-uppercase letters and the non-letters stay at
    /// full size. The cascade OR-merges it like caps.
    pub small_caps: Option<bool>,
    /// The `w:w` text scale (G3, law L-WSCALE): an integer percent
    /// that scales every horizontal glyph advance of the run by
    /// N/100 - the vertical metrics stay natural (the verbale's
    /// W1/W2/W3 probes on LibreOffice). The cascade overlays it
    /// like the size; the shaping consumes it.
    pub text_scale: Option<u32>,
    /// Complex-script size (G3 series SCRIPT-COMPLESSI, law
    /// L-SIZCS): `w:szCs` in half points - the CTL text of the run
    /// shapes at THIS size when declared (the L5-174 title renders
    /// 48 pt from `w:szCs="96"`, never the 170 pt of `w:sz`).
    pub font_size_cs: Option<HalfPoints>,
    /// Complex-script bold (L-SIZCS): `w:bCs` bolds the CTL segment
    /// - and `w:b` alone never does (the `lo-ctl` matrix case 04).
    pub bold_cs: Option<bool>,
    /// Complex-script italic (L-SIZCS): `w:iCs`, the italic twin of
    /// [`bold_cs`](Self::bold_cs).
    pub italic_cs: Option<bool>,
    /// The `w:cs` font slot (G3 series SCRIPT-COMPLESSI, law
    /// L-SCRIPTSLOT): the family the CTL text of the run resolves
    /// through - the explicit attribute only (a `w:cstheme`
    /// reference on the run is unmeasured, counted as skipped).
    /// Resolution through the style chain belongs to `docx-styles`.
    pub font_family_cs: Option<String>,
    /// The `w:eastAsia` font slot (L-SCRIPTSLOT): the family the CJK
    /// text of the run resolves through.
    pub font_family_east_asia: Option<String>,
    /// The `w:eastAsiaTheme` reference of the run (I-02 amendment,
    /// law L-EATHEME): it beats the explicit name beside it when the
    /// theme resolves it. `docx-styles` consumes it.
    pub font_theme_east_asia: Option<ThemeFontKind>,
    /// The `w:hint` attribute of `w:rFonts` (L-SCRIPTSLOT): with
    /// `eastAsia` the whitespace resolves through the eastAsia slot
    /// (the `lo-ctl3` case 08).
    pub font_hint: Option<FontHint>,
    /// The `w:lang/@w:val` of the run (law L-HYPHENATE, R-47).
    pub language: Option<String>,
}

impl RunProps {
    /// Completes the properties `self` leaves open with those of `other`
    /// (law L-FIELDFORMAT).
    pub(crate) fn completed_by(self, other: RunProps) -> RunProps {
        let own_color = self.color.is_some() || self.color_auto;
        RunProps {
            color: if own_color { self.color } else { other.color },
            color_auto: if own_color {
                self.color_auto
            } else {
                other.color_auto
            },
            bold: self.bold.or(other.bold),
            italic: self.italic.or(other.italic),
            underline: self.underline.or(other.underline),
            font_family: self.font_family.or(other.font_family),
            font_theme: self.font_theme.or(other.font_theme),
            font_size: self.font_size.or(other.font_size),
            highlight: self.highlight.or(other.highlight),
            vert_align: self.vert_align.or(other.vert_align),
            position: self.position.or(other.position),
            position_base: self.position_base.or(other.position_base),
            tracking: self.tracking.or(other.tracking),
            kern: self.kern.or(other.kern),
            caps: self.caps.or(other.caps),
            small_caps: self.small_caps.or(other.small_caps),
            text_scale: self.text_scale.or(other.text_scale),
            font_size_cs: self.font_size_cs.or(other.font_size_cs),
            bold_cs: self.bold_cs.or(other.bold_cs),
            italic_cs: self.italic_cs.or(other.italic_cs),
            font_family_cs: self.font_family_cs.or(other.font_family_cs),
            font_family_east_asia: self.font_family_east_asia.or(other.font_family_east_asia),
            font_theme_east_asia: self.font_theme_east_asia.or(other.font_theme_east_asia),
            font_hint: self.font_hint.or(other.font_hint),
            language: self.language.or(other.language),
        }
    }
}

/// One piece of run content (I-02). Non-exhaustive: the parser
/// maps unknown run content to `Feature::Other`, and future kinds
/// (e.g. drawings) may join without a breaking change.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum RunContent {
    /// Literal text. Unicode-clean UTF-8, no normalization (I-02
    /// principle 5).
    Text(String),
    /// A line/page/column break.
    Break(BreakKind),
    /// A tab character.
    Tab,
    /// The non-breaking hyphen (G3, lotto 19, law L-NOBREAKHYPHEN,
    /// verbale `TMP\g3\nobreakhyphen\`): the `<w:noBreakHyphen/>`
    /// element renders a plain U+002D hyphen - the same glyph and
    /// width as the literal one (probe S1: the reference's
    /// `non-FAS/FGF` token reads 002D in the text channel, 69.26 pt
    /// against the literal's 69.29) - but is NEVER a break
    /// opportunity of R-03: the reference moves the whole token to
    /// the next line where the literal hyphen divides (probe S2,
    /// the knife-edge sweep). The suppression rides the engine walk
    /// (the chunk flag) into the shaper's opportunity filter.
    NoBreakHyphen,
    /// An image reference (inline is the MVP).
    Image(ImageRef),
    /// A hyperlink with its own runs (decision 10).
    Hyperlink(Hyperlink),
    /// A dynamic field reference: parsed, rendered post-MVP.
    Field(FieldRef),
    /// A footnote reference (T21a, I-02 amendment): parsed model
    /// vocabulary - the reference names the note entry of the
    /// `word/footnotes.xml` part by id. The note areas render in
    /// T21b; until then the engine walk owns the honest
    /// `Feature::Footnote` reason at the carrying paragraph.
    FootnoteRef(FootnoteId),
    /// An endnote reference (T21a, I-02 amendment): the endnote
    /// twin of [`FootnoteRef`](RunContent::FootnoteRef) - the entry
    /// of the `word/endnotes.xml` part, the engine walk owning the
    /// honest `Feature::Endnote` reason until T21b.
    EndnoteRef(FootnoteId),
    /// A VML textbox (`w:pict` with `v:shape` + `v:textbox` + `w:txbxContent`).
    /// The textbox contains its own paragraphs with independent
    /// formatting, positioned absolutely via the VML shape attributes.
    Textbox(Textbox),
    /// A `wps:wsp` connector (L-CONNECTOR-MAP2): the textless straight
    /// shape served as a painted segment, see [`Connector`].
    Connector(Connector),
    /// A textless `wps:wsp` member of a `wpg:wgp` group carrying an
    /// open `a:custGeom` path (L-WPG-LINES, I-02 additive), see
    /// [`WpgLine`].
    WpgLine(WpgLine),
    /// A `v:line` shape (G3, law L-VLINE-WRAP, lotto 25, verbale
    /// `TMP\g3\wt-vline-anchor\verbale.md`): the stroke-box barrier
    /// of the topAndBottom wrap, the declared lacuna 1 of the
    /// L-TXBX-FOOTPRINT delivery (lotto 18). The content carries no
    /// text, no glyph and no line of its own - the composition walk
    /// reads it transparently and only the body collection arms the
    /// layout barrier; the stroke itself never renders (the
    /// wt-txbxfp lacuna 5, the parser's benign `v:line` skip keeps
    /// the census signal - lot 28 discharges the honest reason).
    VmlLine(VmlLine),
    /// A plain stroked `v:line` (L-VLINE-EMIT): the painted filet of a
    /// line with no topAndBottom barrier - the golden draws it as a
    /// horizontal path at the from-y, weight `strokeweight`, color
    /// `strokecolor`.
    VmlStroke(VmlStroke),
    /// An OMML math zone (I-02 amendment, 22 Nov 2026, T27): the
    /// typed tree of the minimum perimeter - the rendering laws
    /// live in R-16 and land in T27b/T27c; until then the zone
    /// renders nothing and the engine walk owns the honest
    /// `Feature::Math` reasons at the host paragraph.
    Math(MathZone),
    /// A positional tab (DOCX-NEW causa 3a, law L-PTAB): `w:ptab`
    /// segments the line of a header/footer part - the text after
    /// it sits centered on the text filo (`center`) or ends at its
    /// right edge (`right`), `relativeTo=margin`. The ptab itself
    /// renders nothing. Any other attribute value stays out of the
    /// vocabulary and keeps the honest `Feature::Other("w:ptab")`
    /// reason at the parser.
    PositionalTab(PositionalTab),
    /// A symbol character (DOCX-NEW causa 8, law L-SYM): the hex
    /// `w:char` value renders verbatim as one Unicode codepoint
    /// (private use for the F0xx range - the golden's text channel
    /// reads U+F0BC for char="F0BC") shaped by the declared
    /// `w:font` family at the run's own resolved size. A malformed
    /// element (missing font or char) keeps the honest generic
    /// reason at the parser.
    Symbol { family: String, codepoint: u32 },
    /// A legacy form checkbox (G3, law L-FORMCHECK,
    /// `TMP\g3\formcheck\verbale.md`): the `w:checkBox` of a
    /// `w:ffData` inside a complex field, materialized on the run
    /// that closes the field - the run LibreOffice resolves the
    /// control font from (the sonda 3 probe: `w:sz` on the `end`
    /// run alone moves the square). The checkbox composes as an
    /// unbreakable inline atom of width lineHeight (hhea
    /// asc+gap+desc of the control font) with the square inset
    /// 25 tw inside that box; the field renders, so the honest
    /// `Feature::Field` of an uncached field is discharged. Every
    /// other `w:ffData` kind (`w:textInput`, `w:ddList`) keeps the
    /// honest reason.
    CheckBox(CheckBox),
    /// An sdt boundary marker (G3, law L-SDT-ROOM,
    /// `TMP\g3\sdtroom\`): the parser's sdt strip (law L-SDT)
    /// injects one marker run per `w:sdt` shell edge - `open` tells
    /// the opening tag from the closing one. The marker carries no
    /// text and no layout of its own: the engine walk reads the
    /// edge positions to decide whether a whitespace-only run is
    /// BLOCKED (inside an sdt, or with an edge between it and the
    /// next non-blank run of the segment) - a blocked blank counts
    /// its own R-02 metrics in the line box, the measured
    /// LibreOffice behaviour the transparent strip used to lose.
    SdtEdge { open: bool },
    /// A painted VML freeform (G3, lotto 30, law L-VMFREEFORM,
    /// verbale `TMP\g3\wt-checkbox-group\verbale.md` §2): a
    /// `v:shape` whose `path` carries polygon ink (fill and/or
    /// stroke) with no textbox and no `v:imagedata` (zero
    /// coexistence in the whole park, the census) - the decorative
    /// illustrations the lot-28 bisect isolated as L5-200's last
    /// `Other(w:pict)` source. The shape is an ANCHORED polygon with
    /// ZERO flow consumption: the parse keeps the path in the
    /// shape's own coordinate space plus the box and (for a group
    /// member) the group transform, the engine walk owns the
    /// normalization and the placement. A declared color the
    /// vocabulary cannot parse (the L5-230 theme syntax) keeps the
    /// shape out - the honest `Other(w:pict)` reason stays.
    VmlFreeform(VmlFreeform),
    /// A `v:textpath` shape (L-WORDART, I-02 amendment): its text, its
    /// fill and its stroke. It is drawn as outlines and holds no text of
    /// the document.
    WordArt(Box<Textbox>),
}

/// The state of one legacy form checkbox (G3, law L-FORMCHECK):
/// whether the field is checked - `w:checked` wins over `w:default`,
/// `val` 0/false is unchecked (the park carries `default val="0"`
/// alone, 293 checkboxes over 10 G3 documents, zero in the certified
/// corpora).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckBox {
    /// Whether the box renders its check mark (the corner-to-corner
    /// X of the sonda 2 probe).
    pub checked: bool,
}

/// One positional tab (I-02 amendment, DOCX-NEW causa 3a): the
/// alignment of the segment the tab opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionalTab {
    /// Where the segment after the tab sits.
    pub alignment: PtabAlignment,
    /// What the alignment measures against - `margin` is the only
    /// vocabulary value (the text filo of the part).
    pub relative_to: PtabRelative,
}

/// The alignment of a positional-tab segment (I-02 minor enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PtabAlignment {
    /// Centered on the text filo.
    Center,
    /// Ending at the filo's right edge.
    Right,
}

/// The reference of a positional tab (I-02 minor enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PtabRelative {
    /// The text margin (the part's filo).
    Margin,
}

/// Break kinds inside a run (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BreakKind {
    /// Soft line break (`w:br` without type).
    Line,
    /// Line break with `w:clear="all"` (I-02 amendment, law
    /// L-BRCLEAR): the next line starts below the floating tables.
    LineClear,
    /// Hard page break.
    Page,
    /// Column break.
    Column,
}

/// Underline styles (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnderlineStyle {
    /// Declared off: clears the line a style draws (R-01 D8).
    None,
    Single,
    Double,
    Dotted,
    Dashed,
    Wavy,
}

/// One theme font slot of `w:rFonts` (ST_ThemeFont, R-01 par. 4.4):
/// which font scheme of the theme the slot points to. The parser
/// only carries the reference; the resolution against `theme1.xml`
/// belongs to `docx-styles` (I-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ThemeFontKind {
    MajorAscii,
    MajorHAnsi,
    MajorEastAsia,
    MajorBidi,
    MinorAscii,
    MinorHAnsi,
    MinorEastAsia,
    MinorBidi,
}

/// The `w:hint` attribute of `w:rFonts` (G3 series
/// SCRIPT-COMPLESSI, law L-SCRIPTSLOT): which script's slot the
/// ambiguous characters resolve through - `eastAsia` forces the
/// whitespace onto the eastAsia face (the `lo-ctl3` case 08), the
/// other values are inert today (counted, never silent).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FontHint {
    Default,
    EastAsia,
    Cs,
}

/// Vertical alignment of the run (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum VertAlign {
    Superscript,
    Subscript,
}

/// An RGB color (I-02 minor type, decision 6). No alpha:
/// WordprocessingML text colors are opaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// A hyperlink with its own runs (I-02 decision 10).
#[derive(Debug, Clone, PartialEq)]
pub struct Hyperlink {
    /// External URL (via relationship) or internal anchor.
    pub target: String,
    /// True when the target came from an external relationship
    /// (I-01 `TargetMode`).
    pub external: bool,
    /// True for an internal anchor inside an open `TOC` field (law
    /// L-TOCLINK): LibreOffice renders its runs without the styled
    /// hyperlink formatting.
    pub in_toc: bool,
    /// The visible content of the link.
    pub runs: Vec<Run>,
}

/// Reference to a dynamic field (I-02): the raw instruction (e.g.
/// `PAGE`), resolved by the engine in a later phase.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldRef {
    /// Field instruction as written in the document.
    pub instruction: String,
}

/// Footnote/endnote identity: the `w:id` of the notes part entry
/// the reference names (I-02; the endnote twin shares the type,
/// T21a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FootnoteId(pub u32);

/// Position and size of a VML textbox (T22e).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextboxPosition {
    /// Left offset in twips from the anchor (paragraph left edge).
    pub left_tw: i32,
    /// Top offset in twips from the anchor (paragraph baseline).
    pub top_tw: i32,
    /// Width in twips.
    pub width_tw: i32,
    /// Height in twips.
    pub height_tw: i32,
    /// Horizontal relative origin (text, margin, page).
    pub h_relative: TextboxRelative,
    /// Vertical relative origin (text, margin, page, line).
    pub v_relative: TextboxRelative,
    /// Z-index (higher = above).
    pub z_index: i32,
    /// Text insets (T22f second cycle): the padding between the box
    /// edge and the text, twips - the VML `v:textbox/@inset`
    /// ("left,top,right,bottom"). The Word defaults (0.1in left and
    /// right = 144 tw, 0.05in top and bottom = 72 tw) apply when the
    /// attribute is absent.
    pub inset_left_tw: i32,
    pub inset_top_tw: i32,
    pub inset_right_tw: i32,
    pub inset_bottom_tw: i32,
    /// L-DIAG-136 (I-02 amendment, additive): the left/right insets
    /// the wps `bodyPr` DECLARED (`lIns`/`rIns`), `None` when absent.
    /// The VML twin takes them only when declared; otherwise its own
    /// `inset` value stands.
    pub inset_left_declared: Option<i32>,
    pub inset_right_declared: Option<i32>,
    /// L-WPS-BOTTOM (I-02 amendment): the `wps:bodyPr/@anchor="b"` of
    /// an anchored shape - the text stack hangs from the box bottom
    /// (the last baseline rides `height - bIns`), not from the top
    /// inset. `false` for every other shape.
    pub text_bottom_anchored: bool,
    /// L-BOXANCHOR (R-29, I-02 amendment): the `anchor="ctr"` twin - the
    /// text stands in the middle of the room between the insets.
    pub text_middle_anchored: bool,
    /// L-BOXCLIP (R-29, I-02 amendment): the box grows with its text
    /// (`a:spAutoFit`, VML `mso-fit-shape-to-text:t`); a fixed box hides
    /// the lines below its bottom.
    pub fits_text: bool,
    /// L-BOXNOWRAP (R-29, I-02 amendment): `wps:bodyPr/@wrap="none"`, the
    /// text does not wrap at the width of the box.
    pub no_wrap: bool,
    /// L-WORDART (R-49, I-02 amendment): the `a:prstTxWarp` that bends the
    /// text of the box; `None` for a plain one (`textNoShape`).
    pub text_warp: Option<TextWarp>,
    /// L-WORDART (I-02 amendment): `wp:anchor/@layoutInCell` off, a shape
    /// anchored in a cell may leave it.
    pub outside_cell: bool,
    /// L-FRAMEBOX (R-29, I-02 amendment): `height_tw` is the least height
    /// of a box that fits its text (a frame with a height of its own).
    pub least_height: bool,
    /// `wp:effectExtent` of the anchor: left, top, right, bottom
    /// (L-BOXEFFECT, R-29). It widens the wrap distances.
    pub effect_extent: [Emu; 4],
    /// L-ROUNDRECT-INSET (I-02 amendment): the `a:gd name="adj"` of a
    /// `roundRect` preset (or `flowChartAlternateProcess`, the same
    /// outline), 16667 when undeclared (ST_GeomGuideFormula `val N`,
    /// 100000 = half the short side). `None` = the rect reading (no
    /// corner inset) and every other preset.
    pub round_adj: Option<u32>,
    /// The wrap style of the anchor (N2-5 stage B, law L-WPS3): the
    /// DrawingML `wp:anchor` wrap element, parsed as DATA - the
    /// image law L-HFANCHOR mirror, the consumers decide. The VML
    /// `w:pict` never carries one (`None`, floating).
    pub wrap: AnchorWrap,
    /// The four wrap distances of the `wp:anchor` (EMU verbatim;
    /// N2-1 law L-W1). The absent attribute is 0 (ECMA default).
    pub dist_top: Emu,
    pub dist_bottom: Emu,
    pub dist_left: Emu,
    pub dist_right: Emu,
    /// The DrawingML alignment keyword of `wp:positionH/wp:align`
    /// (N2-5 stage B): `left`, `center`, `right`, ... - the axis
    /// alternative to `wp:posOffset`. `None` = the offset.
    pub h_align: Option<String>,
    /// The DrawingML alignment keyword of `wp:positionV/wp:align`.
    pub v_align: Option<String>,
    /// Whether the box is an INLINE as-character object (G3, lotto
    /// 32, law INLINE-WPS, `TMP\g3\wt-inlinewps\verbale.md`): a
    /// `wp:inline` drawing whose `wps:wsp` shape the reference
    /// treats as a very tall word - the line-box law (the T19
    /// image's twin with the box growing DOWN from the line top)
    /// is the engine's, the parse marks the channel.
    pub inline: bool,
    /// The DrawingML rotation of the shape, in 60,000ths of a degree
    /// (G3, lotto 32, law INLINE-WPS): `a:xfrm/@rot` verbatim, 0 when
    /// absent. The consumer swaps the extent for the line-box at
    /// ±90°/270° (the L5-211 carrier: rot 16200000, the content
    /// composes non-rotated).
    pub rotation_60000: i64,
    /// Whether the shape is the horizontal line of Word (`o:hr`) with no
    /// width of its own: it fills the column (law L-HRULE, R-17).
    pub horizontal_rule: bool,
    /// The dashes of the outline; `None` is a solid line (law L-DASH,
    /// R-29).
    pub line_dash: Option<Box<crate::LineDash>>,
}

/// The preset that bends the text of a box (L-WORDART).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextWarp {
    /// The `a:prstTxWarp/@prst` name.
    pub preset: String,
    /// The first adjustment (`adj` or `adj1`), in 100,000ths.
    pub adjust: Option<i32>,
}

/// Relative origin for textbox positioning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextboxRelative {
    #[default]
    Text,
    Margin,
    Page,
    Line,
}

/// A VML textbox content: paragraphs with independent formatting
/// (T22e). The textbox is a mini-document with its own flow.
#[derive(Debug, Clone, PartialEq)]
pub struct Textbox {
    /// The paragraphs inside the textbox (from `w:txbxContent`).
    pub paragraphs: Vec<Paragraph>,
    /// The content blocks in document order (G3, law L-TXBX-TBL):
    /// paragraphs and tables - the `HeaderFooterPart::blocks`
    /// precedent. The `paragraphs` field above stays the report view
    /// (the top-level paragraphs only).
    pub blocks: Vec<crate::document::Block>,
    /// Position and size of the textbox box.
    pub position: TextboxPosition,
    /// Background fill color (from `fillcolor`).
    pub fill: Option<Color>,
    /// Border stroke color (from `strokecolor` when `stroked=t`).
    pub stroke: Option<Color>,
    /// Border stroke width in twips.
    pub stroke_width_tw: i32,
    /// The `a:prstGeom/@prst` of a wps shape (G3 lotto 33, law
    /// L-ANCSHAPE-CELL): the preset geometry the Choice declared -
    /// `None` on every VML textbox (the VML vocabulary renders the
    /// rect frame by construction). The in-cell anchored-shape law
    /// reads it: `rect` (or `None`) places, every other preset keeps
    /// the honest reason (the L5-230 arrows).
    pub prst_geom: Option<String>,
}

/// One textless line member of a `wpg:wgp` group (L-WPG-LINES, I-02
/// additive): an open `a:custGeom` path with a solid `a:ln` stroke.
/// The points are already in the ANCHOR frame of the group, in twips
/// (the group transform of L-GROUP-IMG, folded at collection), so the
/// engine never reads the group.
#[derive(Debug, Clone, PartialEq)]
pub struct WpgLine {
    /// The anchor-relative box holding the path (its origin is the
    /// first point; the points are relative to it).
    pub position: TextboxPosition,
    /// The open subpaths, each a list of `(x, y)` points in twips
    /// relative to `position`.
    pub subpaths: Vec<Vec<(i32, i32)>>,
    /// The `a:ln` solid colour as six-digit hex, verbatim.
    pub stroke_hex: Option<String>,
    /// The `a:ln/@w` stroke width in twips (EMU / 635).
    pub stroke_width_tw: i32,
}

/// A `wps:wsp` connector (L-CONNECTOR-MAP2, I-02 additive): a textless
/// shape with a straight preset (`straightConnector1` or `line`). The
/// segment runs along the box diagonal; the paint is the `a:ln` solid
/// colour as hex, verbatim; `head_triangle` marks an `a:tailEnd`.
#[derive(Debug, Clone, PartialEq)]
pub struct Connector {
    /// The anchor-relative box of the connector.
    pub position: TextboxPosition,
    /// The `a:ln` solid colour as six-digit hex, verbatim.
    pub stroke_hex: Option<String>,
    /// The `a:ln/@w` stroke width in twips (EMU / 635).
    pub stroke_width_tw: i32,
    /// Whether the `a:tailEnd` draws a triangle head.
    pub head_triangle: bool,
    /// The `wps:style/a:lnRef/a:schemeClr/@val` scheme name (G3 law
    /// L-CONNECTOR-INK): the theme reference the REAL carriers'
    /// bare `a:ln` hangs its paint on (10/10 connectors of L5-201:
    /// `accent1`). The theme resolves the name downstream; the
    /// explicit `a:ln` paint, when present, keeps winning.
    pub style_scheme: Option<String>,
    /// The `wps:style/a:lnRef/@idx`: which line of the theme gives the
    /// width the `a:ln` does not declare (L-LINEEND, 1-based).
    pub style_line: Option<u32>,
    /// `a:xfrm/@flipH` and `@flipV`: the diagonal the line runs along.
    pub flip_h: bool,
    pub flip_v: bool,
    /// The `a:headEnd`, drawn where the line starts.
    pub start: Option<LineEnd>,
    /// The `a:tailEnd`, drawn where the line stops.
    pub end: Option<LineEnd>,
    /// The `a:outerShdw` of the shape itself (L-SHADOW, R-29).
    pub shadow: Option<Shadow>,
    /// The `wps:style/a:effectRef/@idx`: which effect of the theme
    /// gives the shadow the shape does not declare (1-based).
    pub style_effect: Option<u32>,
}

/// An `a:outerShdw` in a plain color (L-SHADOW).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shadow {
    /// How far the edge spreads (`@blurRad`), EMU.
    pub blur_emu: i64,
    /// How far the shadow lies from the shape (`@dist`), EMU.
    pub distance_emu: i64,
    /// Which way (`@dir`), 60000ths of a degree clockwise from right.
    pub direction_60000: i32,
    pub color: Color,
    /// The `a:alpha/@val`, 1000ths of a percent.
    pub alpha_1000: u32,
}

/// The ornament at one end of a line (L-LINEEND).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineEnd {
    pub shape: LineEndShape,
    /// Across the line (`@w`).
    pub width: LineEndSize,
    /// Along the line (`@len`).
    pub length: LineEndSize,
}

/// The served `ST_LineEndType` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEndShape {
    Triangle,
    Stealth,
    Diamond,
    Oval,
}

/// `ST_LineEndWidth` and `ST_LineEndLength`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEndSize {
    Small,
    #[default]
    Medium,
    Large,
}

/// A plain stroked `v:line` (L-VLINE-EMIT): the painted filet, emitted
/// when the line carries no topAndBottom barrier.
#[derive(Debug, Clone, PartialEq)]
pub struct VmlStroke {
    /// The stroke color (`None` when `strokecolor` is absent).
    pub stroke: Option<Color>,
    /// The stroke thickness, twips (`strokeweight`).
    pub weight_tw: i32,
    /// The horizontal extent, twips from the anchor paragraph's left.
    pub from_x_tw: i32,
    pub to_x_tw: i32,
    /// The stroke centre, twips from the anchor paragraph's line top.
    pub from_y_tw: i32,
    /// The shape's anchor and relatives (`style`), the placement law
    /// the textbox twin reads.
    pub position: TextboxPosition,
}

/// A `v:line` shape (G3, law L-VLINE-WRAP, lotto 25, verbale
/// `TMP\g3\wt-vline-anchor\verbale.md`): the `v:line` half of the
/// topAndBottom barrier - the declared lacuna 1 of the
/// L-TXBX-FOOTPRINT delivery (lotto 18). The law (the wt-txbxfp L1
/// probe, re-measured on the L5-200 carrier at the lotto 22 passo
/// 0): a horizontal, paragraph-relative, stroked `v:line` with
/// `w10:wrap type="topAndBottom"` is a barrier whose region is the
/// STROKE BOX `[host_top + y - w/2, host_top + y + w/2]` (the
/// from-y in pt, the strokeweight in pt, the wrap distances 0 on
/// every censused instance) - the same N2-1 machine the textbox
/// joined, one `Barrier` entry with `offset = y - w/2`, `height =
/// w`, `dist 0`. The stroke itself never renders (the wt-txbxfp
/// lacuna 5); without the wrap element the line is no barrier (the
/// IMGWRAP boundary twin).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VmlLine {
    /// The stroke box top, twips from the anchor paragraph's
    /// line-box top: the from-y minus half the strokeweight.
    pub region_top_tw: i32,
    /// The stroke box height, twips: the strokeweight.
    pub region_height_tw: i32,
    /// Whether the `w10:wrap type="topAndBottom"` child arms the
    /// barrier (every other wrap type, and the wrap's absence,
    /// keeps the line inert - the IMGWRAP family's boundary).
    pub wrap: bool,
}

/// A painted VML freeform (G3, lotto 30, law L-VMFREEFORM): the
/// polygon ink of a `v:shape` whose `path` the reference draws as
/// one even-odd fill plus one stroke per subpath. The parse keeps
/// everything RAW - the path points in the shape's own coordinate
/// space, the box in the PARENT space (anchor twips for a top-level
/// shape, raw group-local units for a member) and the group
/// transform riding along - the engine walk owns the normalization
/// (the measured L5-200 chain, verified to the twip on the golden).
#[derive(Debug, Clone, PartialEq)]
pub struct VmlFreeform {
    /// The subpaths, each a list of points in the shape's own
    /// `coordorigin`/`coordsize` space, in path order.
    pub subpaths: Vec<Vec<(f64, f64)>>,
    /// Whether each subpath closed with `x` (the fill-drop
    /// predicate and the stroke closepath read it).
    pub subpaths_closed: Vec<bool>,
    /// The fill color; `None` when the shape is unfilled or the
    /// fill-drop predicate fired (a filled shape with >=2 subpaths
    /// whose LAST subpath is not closed with `x`, or without the
    /// trailing `e` - the measured member-5 matrix, 1/513 shapes).
    pub fill: Option<Color>,
    /// The stroke color; `None` when unstroked. A stroked shape
    /// without `strokecolor` is BLACK (the Word default).
    pub stroke: Option<Color>,
    /// The stroke width in twips, quantized as measured (probe A):
    /// the declared weight rounds to 1/100 mm, then to twips.
    pub stroke_width_tw: i32,
    /// The shape's `coordorigin` (the VML default is 0,0).
    pub coord_origin: (f64, f64),
    /// The shape's `coordsize` (the VML default is 1000x1000 -
    /// 507 of the 513 censused shapes).
    pub coord_size: (f64, f64),
    /// The shape's box in the PARENT coordinate space: anchor
    /// twips for a top-level shape, raw group-local units for a
    /// member of a `v:group`.
    pub position: TextboxPosition,
    /// The parent-space to anchor mapping of the enclosing group
    /// (`None` on a top-level shape: the parent space IS the anchor
    /// space).
    pub group: Option<VmlGroupTransform>,
}

/// The group transform of one painted member (G3, lotto 30, law
/// L-VMFREEFORM): the `v:group`'s anchor box and coordinate window -
/// a member point at group-local `x` lands at
/// `left_tw + (x - origin_x) * scale_x` anchor twips. Measured on
/// the L5-200 golden (the purple circle at page x 945..1619 tw, the
/// member-2 box at 64.15/94.15 pt, both to the twip).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VmlGroupTransform {
    /// The group's anchor box left, in twips - the style's
    /// `margin-left` through the mm100 round-trip (28.346901 pt ->
    /// 567 tw; plain rounding would say the same here but the
    /// banner at 479.381012 pt lands at 9587 tw, not 9588).
    pub left_tw: i32,
    /// The group's anchor box top, in twips (the same law).
    pub top_tw: i32,
    /// The group's `coordorigin` x.
    pub origin_x: f64,
    /// The group's `coordorigin` y.
    pub origin_y: f64,
    /// The group's x scale: anchor box width (plain twip rounding)
    /// over `coordsize` x.
    pub scale_x: f64,
    /// The group's y scale.
    pub scale_y: f64,
}
