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

//! The cascade property bags (R-01 par. 4): the intermediate
//! representation the style tables merge, one level over the other,
//! before the final fold onto the I-02 vocabulary. The difference
//! from `ParagraphProps`/`RunProps`: every field stays optional
//! here (an explicit off is a value, distinct from absence, R-01
//! par. 4.5) and the ascii font slot is one composite (explicit
//! name or theme reference, D1/D5) resolved against the theme only
//! at the end.

use docx_model::{
    Alignment, BorderBottom, Color, Indent, LineSpacing, NumberingRef, ParagraphFill,
    ParagraphProps, RunProps, TabAlignment, TabStop, TableBorders, ThemeFontKind, UnderlineStyle,
    VertAlign,
};
use mantoconvert_units::{HalfPoints, Twips};

/// One ascii-slot declaration: an explicit family name or a theme
/// reference (D1: the explicit one wins inside a declaration).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SlotRef {
    Explicit(String),
    Theme(ThemeFontKind),
    /// A theme reference beside an explicit name that stands in when
    /// the theme resolves nothing (L-EATHEME).
    ThemeOr(ThemeFontKind, String),
}

impl SlotRef {
    /// The slot of one element whose theme reference beats its explicit
    /// name (L-EATHEME).
    pub(crate) fn theme_first(kind: Option<ThemeFontKind>, name: Option<String>) -> Option<Self> {
        match (kind, name) {
            (Some(kind), Some(name)) => Some(Self::ThemeOr(kind, name)),
            (Some(kind), None) => Some(Self::Theme(kind)),
            (None, name) => name.map(Self::Explicit),
        }
    }

    /// The typeface the slot resolves to, `None` when the theme resolves
    /// nothing and no name stands in.
    pub(crate) fn resolve<'a>(&'a self, theme: &'a crate::theme::Theme) -> Option<&'a str> {
        match self {
            Self::Explicit(name) => Some(name),
            Self::Theme(kind) => theme.resolve(*kind),
            Self::ThemeOr(kind, name) => theme.resolve(*kind).or(Some(name)),
        }
    }
}

/// The four `w:rFonts` slots of one declaration, raw (D5: only
/// ascii feeds `font_family`; the others are checked for
/// divergence and dropped from the vocabulary).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct FontSlots {
    pub ascii: Option<SlotRef>,
    pub h_ansi: Option<SlotRef>,
    pub east_asia: Option<SlotRef>,
    pub cs: Option<SlotRef>,
}

/// The `w:numPr` of one style declaration, per component (G3
/// batch 15, law L-NUMPARTIAL, `TMP\g3\diag-c8\verbale.md` par. 7):
/// a style may declare only `w:ilvl` or only `w:numId`. The two
/// components merge INDEPENDENTLY along the basedOn chain - the
/// measured law of the EM templates (L3-065: `EMLevel1Paragraph`
/// declares ilvl 1 without numId and LibreOffice numbers it 14/1,
/// inheriting the numId of `EMSectionHeading` while the wholesale
/// merge counted it as level 0).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CascadeNumbering {
    /// Numbering instance id (`w:numId`).
    pub num_id: Option<u32>,
    /// Level within the numbering (0-based).
    pub level: Option<u32>,
}

impl CascadeNumbering {
    /// The effective reference: a chain that never declares a
    /// `w:numId` carries no numbering at all (R-01 par. 5 - the
    /// Subtitle style of the corpus template renders no marker);
    /// a declared numId without any level in the chain is level 0.
    pub(crate) fn resolve(self) -> Option<NumberingRef> {
        self.num_id.map(|num_id| NumberingRef {
            num_id,
            level: self.level.unwrap_or(0),
        })
    }
}

/// Paragraph properties as the cascade merges them (R-01 par. 4.1).
/// C3c (G3, law L-STYLETABS): the tab stops join the cascade -
/// merged by position, the more-direct declaration wins, a
/// `clear` removes the inherited stop (the L4-149 TOC entries
/// carry their stops in the toc styles; the LO merge probes:
/// `merge-distinct`, `same-pos-direct-wins`, `clear-removes`).
#[derive(Debug, Clone, Default)]
pub(crate) struct CascadeParagraph {
    pub alignment: Option<Alignment>,
    pub line_spacing: Option<LineSpacing>,
    pub spacing_before: Option<Twips>,
    pub spacing_after: Option<Twips>,
    pub indent: Option<Indent>,
    pub contextual_spacing: Option<bool>,
    pub snap_to_grid: Option<bool>,
    pub suppress_auto_hyphens: Option<bool>,
    pub page_break_before: Option<bool>,
    pub keep_with_next: Option<bool>,
    pub keep_lines: Option<bool>,
    pub widow_control: Option<bool>,
    pub numbering: Option<CascadeNumbering>,
    /// Paragraph frame (`w:framePr`, L-DIAG-210): merged field by
    /// field, so a direct frame carrying only x/y/wrap inherits the
    /// size and anchors of its style.
    pub frame: Option<docx_model::FrameProps>,
    /// The outline level (`w:outlineLvl`, T31s): the chapter
    /// classification the note-numbering restart reads - a style
    /// property, never folded into the I-02 formatting vocabulary.
    pub outline_lvl: Option<u8>,
    /// Bottom paragraph border (I-02 amendment, 11 Nov 2026): a
    /// declared `Nil` is a value and suppresses a lower `Single`.
    pub border_bottom: Option<BorderBottom>,
    /// Top paragraph border (L-BORDERTOP): same precedence as the bottom.
    pub border_top: Option<BorderBottom>,
    /// The side borders (law L-PBDRSIDE, R-26): same precedence.
    pub border_left: Option<Box<BorderBottom>>,
    pub border_right: Option<Box<BorderBottom>>,
    /// The paragraph fill (law L-PARASHD, R-26): `Clear` is a value and
    /// suppresses a lower colour.
    /// `w:pBdr/w:between` is declared, whatever its value.
    pub border_between: bool,
    pub shading: Option<ParagraphFill>,
    /// ERRATA L-LISTSPACING (batch 10, `TMP\g3\lsp-errata\
    /// verbale-passo0.md`): `w:beforeAutospacing` declared at this
    /// level. `Some` = present (the value is inert for the boundary,
    /// carried for the L-AUTOSPACE follow-up); the merged presence
    /// is what the engine reads.
    pub before_autospacing: Option<bool>,
    /// `w:afterAutospacing`, same contract as
    /// [`CascadeParagraph::before_autospacing`].
    pub after_autospacing: Option<bool>,
    /// The tab stops of this declaration level (C3c, L-STYLETABS).
    pub tabs: Vec<TabStop>,
}

/// The indent of two levels of the cascade, slot by slot (law L-INDMERGE,
/// R-05, `sonda464.py`): `firstLine` and `hanging` share one slot.
fn merged_indent(higher: Option<Indent>, lower: Option<Indent>) -> Option<Indent> {
    let (Some(higher), Some(lower)) = (higher, lower) else {
        return higher.or(lower);
    };
    let opening = match (higher.first_line, higher.hanging) {
        (None, None) => lower,
        _ => higher,
    };
    Some(Indent {
        left: higher.left.or(lower.left),
        right: higher.right.or(lower.right),
        first_line: opening.first_line,
        hanging: opening.hanging,
    })
}

impl CascadeParagraph {
    /// Overlay a higher-precedence declaration: a field it declares
    /// replaces the lower one, a field it leaves out passes through
    /// (R-01 par. 4: property by property).
    pub(crate) fn overlay(&mut self, higher: &CascadeParagraph) {
        self.alignment = higher.alignment.or(self.alignment);
        self.line_spacing = higher.line_spacing.or(self.line_spacing);
        self.spacing_before = higher.spacing_before.or(self.spacing_before);
        self.spacing_after = higher.spacing_after.or(self.spacing_after);
        self.indent = merged_indent(higher.indent, self.indent);
        self.contextual_spacing = higher.contextual_spacing.or(self.contextual_spacing);
        self.snap_to_grid = higher.snap_to_grid.or(self.snap_to_grid);
        self.suppress_auto_hyphens = higher.suppress_auto_hyphens.or(self.suppress_auto_hyphens);
        self.page_break_before = higher.page_break_before.or(self.page_break_before);
        self.keep_with_next = higher.keep_with_next.or(self.keep_with_next);
        self.keep_lines = higher.keep_lines.or(self.keep_lines);
        self.widow_control = higher.widow_control.or(self.widow_control);
        self.frame = merge_frame(higher.frame.as_ref(), self.frame.as_ref());
        // L-NUMPARTIAL: the numPr components merge per component -
        // the leaf's declared numId (resp. level) wins, the other
        // slot survives from the chain.
        self.numbering = match (higher.numbering, self.numbering) {
            (Some(higher), Some(lower)) => Some(CascadeNumbering {
                num_id: higher.num_id.or(lower.num_id),
                level: higher.level.or(lower.level),
            }),
            (higher, lower) => higher.or(lower),
        };
        self.outline_lvl = higher.outline_lvl.or(self.outline_lvl);
        self.border_bottom = higher.border_bottom.clone().or(self.border_bottom.take());
        self.border_top = higher.border_top.clone().or(self.border_top.take());
        self.border_left = higher.border_left.clone().or(self.border_left.take());
        self.border_right = higher.border_right.clone().or(self.border_right.take());
        self.border_between |= higher.border_between;
        self.shading = higher.shading.or(self.shading);
        self.before_autospacing = higher.before_autospacing.or(self.before_autospacing);
        self.after_autospacing = higher.after_autospacing.or(self.after_autospacing);
        merge_tabs(&mut self.tabs, &higher.tabs);
    }

    /// Fold the cascade onto the direct properties of one
    /// paragraph (R-01 par. 4.1): the I-02 vocabulary is the output.
    pub(crate) fn finish(&self, direct: &ParagraphProps) -> ParagraphProps {
        ParagraphProps {
            alignment: direct.alignment.or(self.alignment),
            line_spacing: direct
                .line_spacing
                .or(self.line_spacing)
                .map(percent_or_single),
            spacing_before: direct.spacing_before.or(self.spacing_before),
            spacing_after: direct.spacing_after.or(self.spacing_after),
            // G3 (law L-IND-PERSIDE, verbale
            // `TMP\g3\tblind-direct\verbale-passo0.md` par. 2): the
            // direct `w:ind` merges with the style chain PER SIDE -
            // a declared slot wins, an undeclared slot SURVIVES from
            // the chain (a right-only direct `w:ind` does not switch
            // the chain `left` off; the herm3 probe renders rows
            // with and without the direct right at the same twip in
            // LibreOffice, both compatibility modes, slope 1 on the
            // style's own ind). The wholesale `or` lost every chain
            // slot whenever any direct `w:ind` existed.
            indent: merged_indent(direct.indent, self.indent),
            // The two remaining plain flags conflate "absent"
            // with "off" in the vocabulary (I-02): the direct
            // parser cannot tell them apart, so the merge is an OR
            // - a declaration on at any level stays on. Declared
            // limitation, recorded in the T08 report.
            // G3 (law L-CTX-BEFORE, batch 16, `TMP\g3\consentement\
            // verbale.md` law D1, the L-PBB-DIRECT pattern):
            // `w:contextualSpacing` left that group - the direct
            // declaration is a VALUE, it wins wholesale (an
            // explicit off suppressing a style-declared on, the
            // L5-178 [89]/[91] shape; absent inherits the chain).
            contextual_spacing: direct.contextual_spacing.or(self.contextual_spacing),
            snap_to_grid: direct.snap_to_grid.or(self.snap_to_grid),
            suppress_auto_hyphens: direct.suppress_auto_hyphens.or(self.suppress_auto_hyphens),
            // G3 (law L-PBB-DIRECT, `TMP\g3\diag-c8\verbale.md`
            // par. 1): `w:pageBreakBefore` is a VALUE - the direct
            // declaration wins wholesale, an explicit off
            // suppressing a style-declared on (the L4-105 "Index"
            // shape) and a direct on beating a style-declared off
            // (probeB). Absent inherits the chain (probeC); the
            // engine normalizes the merged flag (`unwrap_or(false)`,
            // the `w:widowControl` contract).
            page_break_before: direct.page_break_before.or(self.page_break_before),
            keep_with_next: self.keep_with_next.unwrap_or(false) || direct.keep_with_next,
            keep_lines: self.keep_lines.unwrap_or(false) || direct.keep_lines,
            widow_control: direct.widow_control.or(self.widow_control),
            frame: merge_frame(direct.frame.as_ref(), self.frame.as_ref()),
            // The direct numPr is complete by vocabulary (I-02: a
            // missing ilvl parses as 0) and wins wholesale - the
            // per-component law lives in the style cascade only.
            numbering: direct
                .numbering
                .or(self.numbering.and_then(CascadeNumbering::resolve)),
            // The change-bar flag is direct-only (causa 19): a style
            // cannot declare a tracked change.
            mark_revision: direct.mark_revision,
            // C3c (G3, law L-STYLETABS): the direct stops merge
            // onto the chain's by position - the direct one wins,
            // `clear` removes (the finish twin of the overlay).
            tabs: {
                let mut tabs = self.tabs.clone();
                merge_tabs(&mut tabs, &direct.tabs);
                tabs
            },
            border_bottom: direct
                .border_bottom
                .clone()
                .or_else(|| self.border_bottom.clone()),
            border_top: direct
                .border_top
                .clone()
                .or_else(|| self.border_top.clone()),
            border_left: direct
                .border_left
                .clone()
                .or_else(|| self.border_left.clone()),
            border_right: direct
                .border_right
                .clone()
                .or_else(|| self.border_right.clone()),
            border_between: direct.border_between,
            border_between_inherited: self.border_between,
            indent_chars: direct.indent_chars,
            shading: direct.shading.or(self.shading),
            // ERRATA L-LISTSPACING: the direct declaration wins, an
            // absent attribute inherits - and the merged PRESENCE is
            // the payload (LibreOffice ignores the value: a direct
            // "0" over a style "1" keeps the auto mode on, matrix
            // b-noauto-style / auto0-both).
            before_autospacing: direct.before_autospacing.or(self.before_autospacing),
            before_declared_directly: direct.before_declared_directly,
            after_autospacing: direct.after_autospacing.or(self.after_autospacing),
        }
    }
}

/// Run properties as the cascade merges them (R-01 par. 4.2).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct CascadeRun {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<UnderlineStyle>,
    /// The ascii slot, as one composite (D1/D5).
    pub ascii: Option<SlotRef>,
    pub font_size: Option<HalfPoints>,
    pub color: Option<Color>,
    /// `w:color w:val="auto"` (law L-AUTOCOLOR, R-36): a declaration
    /// that clears the color below it.
    pub color_auto: bool,
    pub highlight: Option<Color>,
    pub vert_align: Option<VertAlign>,
    /// `w:position` in half points (law L-POSITION).
    pub position: Option<i32>,
    /// The size where `position` was declared (law L-POSITION).
    pub position_base: Option<HalfPoints>,
    /// Character tracking, raw twentieths of a point (T12e, I-03
    /// amendment 13 Nov 2026).
    pub tracking: Option<i32>,
    /// Pair kerning, raw value (T12e; boolean consumption on
    /// val > 0, so an explicit zero must survive the cascade).
    pub kern: Option<i32>,
    /// All caps (DOCX-NEW causa 8, law L-CAPS).
    pub caps: Option<bool>,
    /// Small caps (DOCX-NEW causa 10, law L-SMALLCAPS).
    pub small_caps: Option<bool>,
    /// The `w:w` text scale percent (G3, law L-WSCALE).
    pub text_scale: Option<u32>,
    /// The `w:lang/@w:val` (law L-HYPHENATE, R-47).
    pub language: Option<String>,
    /// Complex-script size (G3 SCRIPT-COMPLESSI, law L-SIZCS):
    /// `w:szCs`, the twin of `font_size` for the CTL segment.
    pub font_size_cs: Option<HalfPoints>,
    /// Complex-script bold (L-SIZCS): `w:bCs`.
    pub bold_cs: Option<bool>,
    /// Complex-script italic (L-SIZCS): `w:iCs`.
    pub italic_cs: Option<bool>,
    /// The `w:cs` slot (G3 SCRIPT-COMPLESSI, law L-SCRIPTSLOT): as
    /// one composite, the twin of `ascii` - the CTL text resolves
    /// through it.
    pub cs: Option<SlotRef>,
    /// The `w:eastAsia` slot (L-SCRIPTSLOT): the CJK text resolves
    /// through it.
    pub east_asia: Option<SlotRef>,
    /// The `w:hint` of `w:rFonts` (L-SCRIPTSLOT): the style chain
    /// carries it like the run does.
    pub font_hint: Option<docx_model::FontHint>,
    /// G3 (laws L-HLSZ + L-HLINK-RPR): the exact-name "Hyperlink"
    /// character style reserves the SIZE slot - the direct `w:sz` of
    /// the run does not override the style's size. ERRATA L-HLINK-RPR:
    /// the reservation lives only in LibreOffice's merged shape (a
    /// hyperlink boundary run facing an immediately adjacent sibling
    /// with the same rPr, `hyperlink_merge`); every other shape
    /// honours the direct size - the L-HLSZ measurement generalised
    /// the merge quirk (its evidence URL was L4-095's merged p3
    /// shape, its M2/P1 probes mutated both runs of the pair). A
    /// control flag, never a cascade declaration.
    pub(crate) reserved_size: bool,
}

impl CascadeRun {
    /// Overlay a higher-precedence declaration (R-01 par. 4).
    pub(crate) fn overlay(&mut self, higher: &CascadeRun) {
        self.bold = higher.bold.or(self.bold);
        self.italic = higher.italic.or(self.italic);
        self.underline = higher.underline.or(self.underline);
        self.ascii = higher.ascii.clone().or(self.ascii.take());
        self.font_size = higher.font_size.or(self.font_size);
        self.color = higher.color.or(self.color.filter(|_| !higher.color_auto));
        self.color_auto = higher.color.is_none() && (higher.color_auto || self.color_auto);
        self.highlight = higher.highlight.or(self.highlight);
        self.vert_align = higher.vert_align.or(self.vert_align);
        if higher.position.is_some() {
            self.position = higher.position;
            self.position_base = higher.position_base;
        }
        self.tracking = higher.tracking.or(self.tracking);
        self.kern = higher.kern.or(self.kern);
        self.caps = higher.caps.or(self.caps);
        self.small_caps = higher.small_caps.or(self.small_caps);
        self.text_scale = higher.text_scale.or(self.text_scale);
        self.language = higher.language.clone().or(self.language.take());
        self.font_size_cs = higher.font_size_cs.or(self.font_size_cs);
        self.bold_cs = higher.bold_cs.or(self.bold_cs);
        self.italic_cs = higher.italic_cs.or(self.italic_cs);
        self.cs = higher.cs.clone().or(self.cs.take());
        self.east_asia = higher.east_asia.clone().or(self.east_asia.take());
        self.font_hint = higher.font_hint.or(self.font_hint);
    }

    /// Fold the cascade onto the direct properties of one run and
    /// resolve the theme reference of the ascii slot (R-01
    /// par. 4.2/4.4). `font_theme` is consumed: the output carries
    /// the resolved family, never the reference.
    pub(crate) fn finish(&self, direct: &RunProps, theme: &crate::theme::Theme) -> RunProps {
        // D1 at the direct level: an explicit family beats the
        // direct theme reference; either beats the cascade slot.
        let slot = if let Some(family) = &direct.font_family {
            Some(SlotRef::Explicit(family.clone()))
        } else {
            direct
                .font_theme
                .map(SlotRef::Theme)
                .or_else(|| self.ascii.clone())
        };
        let family_of =
            |slot: Option<&SlotRef>| slot.and_then(|slot| slot.resolve(theme)).map(str::to_owned);
        let east_asia = SlotRef::theme_first(
            direct.font_theme_east_asia,
            direct.font_family_east_asia.clone(),
        );
        let font_family = family_of(slot.as_ref());
        RunProps {
            bold: direct.bold.or(self.bold),
            italic: direct.italic.or(self.italic),
            underline: direct.underline.or(self.underline),
            font_family,
            font_theme: None,
            font_size: if self.reserved_size {
                // G3 (law L-HLSZ): the reserved slot inverts the
                // precedence - the style's size wins, the direct
                // one fills only when the style carries none.
                self.font_size.or(direct.font_size)
            } else {
                direct.font_size.or(self.font_size)
            },
            color: direct.color.or(self.color.filter(|_| !direct.color_auto)),
            color_auto: direct.color_auto,
            highlight: direct.highlight.or(self.highlight),
            vert_align: direct.vert_align.or(self.vert_align),
            position: direct.position.or(self.position),
            position_base: match direct.position {
                Some(_) => direct.position_base,
                None => self.position_base,
            },
            tracking: direct.tracking.or(self.tracking),
            kern: direct.kern.or(self.kern),
            caps: direct.caps.or(self.caps),
            small_caps: direct.small_caps.or(self.small_caps),
            text_scale: direct.text_scale.or(self.text_scale),
            language: direct.language.clone().or_else(|| self.language.clone()),
            font_size_cs: direct.font_size_cs.or(self.font_size_cs),
            bold_cs: direct.bold_cs.or(self.bold_cs),
            italic_cs: direct.italic_cs.or(self.italic_cs),
            // L-SCRIPTSLOT: the per-script slots resolve like the
            // ascii one (D1 at the direct level: an explicit family
            // beats the cascade slot, theme references resolve
            // against the theme). An UNRESOLVABLE slot (the empty
            // theme cs the Office schemes carry) stays `None` - the
            // engine's CTL default owns that regime.
            font_family_cs: direct
                .font_family_cs
                .clone()
                .or_else(|| family_of(self.cs.as_ref())),
            font_family_east_asia: family_of(east_asia.as_ref().or(self.east_asia.as_ref())),
            font_theme_east_asia: None,
            font_hint: direct.font_hint.or(self.font_hint),
        }
    }
}

/// Table properties as the cascade merges them (T17b, I-03
/// amendment): the `w:tblPr` of a table style. Every slot stays
/// optional - an explicit `nil` border is a value, distinct from
/// absence (R-01 par. 4.5) - and the border sides reuse the I-02
/// [`TableBorders`], optional by construction.
#[derive(Debug, Clone, Default)]
pub(crate) struct CascadeTable {
    pub borders: TableBorders,
    pub margin_top: Option<Twips>,
    pub margin_bottom: Option<Twips>,
    pub margin_left: Option<Twips>,
    pub margin_right: Option<Twips>,
    pub indent: Option<Twips>,
    /// The conditional formats (`w:tblStylePr`, DOCX-NEW2 causa
    /// C5a): per condition, the nearest style declaring it wins.
    pub conditional: crate::resolver::TableConditional,
}

impl CascadeTable {
    /// Overlay one level of the chain, root to leaf: a declared
    /// slot replaces the one below, an absent one leaves it.
    pub(crate) fn overlay(&mut self, higher: &CascadeTable) {
        for (mine, theirs) in [
            (&mut self.borders.top, &higher.borders.top),
            (&mut self.borders.bottom, &higher.borders.bottom),
            (&mut self.borders.left, &higher.borders.left),
            (&mut self.borders.right, &higher.borders.right),
            (&mut self.borders.inside_h, &higher.borders.inside_h),
            (&mut self.borders.inside_v, &higher.borders.inside_v),
        ] {
            if theirs.is_some() {
                *mine = theirs.clone();
            }
        }
        for (mine, theirs) in [
            (&mut self.margin_top, &higher.margin_top),
            (&mut self.margin_bottom, &higher.margin_bottom),
            (&mut self.margin_left, &higher.margin_left),
            (&mut self.margin_right, &higher.margin_right),
            (&mut self.indent, &higher.indent),
        ] {
            if theirs.is_some() {
                *mine = *theirs;
            }
        }
        // C5a: the conditional fills, per condition nearest-wins.
        for (mine, theirs) in [
            (
                &mut self.conditional.first_row,
                &higher.conditional.first_row,
            ),
            (&mut self.conditional.last_row, &higher.conditional.last_row),
            (
                &mut self.conditional.first_col,
                &higher.conditional.first_col,
            ),
            (&mut self.conditional.last_col, &higher.conditional.last_col),
            (
                &mut self.conditional.band1_horz,
                &higher.conditional.band1_horz,
            ),
            (
                &mut self.conditional.band2_horz,
                &higher.conditional.band2_horz,
            ),
            (
                &mut self.conditional.band1_vert,
                &higher.conditional.band1_vert,
            ),
            (
                &mut self.conditional.band2_vert,
                &higher.conditional.band2_vert,
            ),
        ] {
            // C5a/C5b: the conditional props, per condition
            // nearest-wins (each declared field).
            if theirs.shd.is_some() {
                mine.shd = theirs.shd;
            }
            if theirs.bold.is_some() {
                mine.bold = theirs.bold;
            }
            mine.italic = theirs.italic.or(mine.italic);
            mine.caps = theirs.caps.or(mine.caps);
            mine.font_size = theirs.font_size.or(mine.font_size);
            mine.ascii = theirs.ascii.clone().or(mine.ascii.take());
            if theirs.color.is_some() {
                mine.color = theirs.color;
            }
            if theirs.inside_h.is_some() {
                mine.inside_h = theirs.inside_h.clone();
            }
            if theirs.bottom.is_some() {
                mine.bottom = theirs.bottom.clone();
            }
            // L-TBLHEADER-STYLE (G3 lotto 33): the header flag is a
            // declared field like the others - per-condition
            // nearest-declared-wins, an explicit `val="0"` a value.
            if theirs.tbl_header.is_some() {
                mine.tbl_header = theirs.tbl_header;
            }
            if theirs.keep_next.is_some() {
                mine.keep_next = theirs.keep_next;
            }
        }
    }
}

/// A multiple of 0 or 1 parts of 240 rounds to no percentage: the line is
/// single (`sonda497.py`, R-37).
fn percent_or_single(spacing: LineSpacing) -> LineSpacing {
    match spacing {
        LineSpacing::Multiple(ratio) if (0.0..0.005).contains(&ratio) => LineSpacing::Multiple(1.0),
        _ => spacing,
    }
}

/// C3c (G3, law L-STYLETABS): merge tab stops by position - a
/// higher-precedence declaration REPLACES the lower one at the
/// same position, a clear REMOVES the inherited stop (and never
/// survives into the output). Measured with the LibreOffice merge
/// probes (TMP\g3\c3c_l4149_probe.py): merge-distinct (both
/// stops honored, in position order), same-pos-direct-wins (the
/// direct dot leader renders, the style plain does not),
/// clear-removes (the first tab skips the cleared stop).
pub(crate) fn merge_tabs(base: &mut Vec<TabStop>, higher: &[TabStop]) {
    for stop in higher {
        base.retain(|existing| existing.position != stop.position);
        if stop.alignment != TabAlignment::Clear {
            base.push(*stop);
        }
    }
    base.sort_by_key(|stop| stop.position.get());
}

/// Field-by-field merge of two frame declarations: the higher wins
/// each field it declares, the lower fills the gaps (L-DIAG-210).
fn merge_frame(
    higher: Option<&docx_model::FrameProps>,
    lower: Option<&docx_model::FrameProps>,
) -> Option<docx_model::FrameProps> {
    match (higher, lower) {
        (None, None) => None,
        (Some(only), None) | (None, Some(only)) => Some(only.clone()),
        (Some(high), Some(low)) => Some(docx_model::FrameProps {
            width: high.width.or(low.width),
            height: high.height.or(low.height),
            x: high.x.or(low.x),
            y: high.y.or(low.y),
            h_anchor: high.h_anchor.clone().or_else(|| low.h_anchor.clone()),
            v_anchor: high.v_anchor.clone().or_else(|| low.v_anchor.clone()),
            wrap: high.wrap.clone().or_else(|| low.wrap.clone()),
            // L-FRAMESTACK (R-29): a place of its own beats the
            // alignment it would inherit.
            x_align: high
                .x_align
                .clone()
                .or_else(|| low.x_align.clone().filter(|_| high.x.is_none())),
            y_align: high.y_align.clone().or_else(|| low.y_align.clone()),
            height_rule: high.height_rule.clone().or_else(|| low.height_rule.clone()),
            h_space: high.h_space.or(low.h_space),
            v_space: high.v_space.or(low.v_space),
            drop_cap: high.drop_cap.clone().or_else(|| low.drop_cap.clone()),
            lines: high.lines.or(low.lines),
        }),
    }
}
