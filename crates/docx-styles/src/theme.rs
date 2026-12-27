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

//! The font scheme of the theme part (R-01 par. 4.4): the six
//! slots behind the `w:rFonts` theme references. Only the latin,
//! east-asian and complex-script typefaces of `a:majorFont` and
//! `a:minorFont` matter here; colors and effects are D7/out of
//! scope. An empty `typeface` or a missing theme part mean "slot
//! unresolved" - EXCEPT the complex-script slots: a DECLARED-EMPTY
//! `a:cs` is a name, the empty name (G3 law L-EMPTYFONT, 8 Dec
//! 2026: LibreOffice renders `asciiTheme="majorBidi"` runs over an
//! empty cs slot from its empty-name fallback, and the
//! `w:ascii=""` mutant of the L2-035 carrier is identical to the
//! original golden). The latin and east-asian slots keep the
//! R-01 par. 4.4 reading: their declared-empty case is unmeasured.
//!
//! G3 law L-MAJORBIDI (10 Dec 2026): the bidi references take the
//! PER-SCRIPT entries of their side when the settings part binds a
//! `w:themeFontLang w:bidi` language - see [`Theme::resolve`].

use quick_xml::events::{BytesStart, Event};
use std::collections::BTreeMap;

use crate::error::StylesError;
use crate::xml::{Scanner, attribute};

/// The `w:themeFontLang` bindings of one settings part: the languages
/// the bidi (L-MAJORBIDI) and the eastAsia (L-EATHEME) theme references
/// resolve through. `None` when the element, the attribute or the value
/// is absent - never an error (the bindings are optional).
#[derive(Debug, Clone, Default)]
pub(crate) struct ThemeFontLangs {
    bidi: Option<String>,
    east_asia: Option<String>,
}

pub(crate) fn theme_font_langs(xml: &str, part: &str) -> ThemeFontLangs {
    let mut scanner = Scanner::new(xml, part);
    loop {
        match scanner.next() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                if element.name().as_ref() == "w:themeFontLang" {
                    let lang = |name| {
                        attribute(&scanner, &element, name)
                            .ok()
                            .flatten()
                            .filter(|lang| !lang.is_empty())
                    };
                    return ThemeFontLangs {
                        bidi: lang("w:bidi"),
                        east_asia: lang("w:eastAsia"),
                    };
                }
            }
            // quick-xml keeps answering Eof once the input is over.
            Ok(Event::Eof) | Err(_) => return ThemeFontLangs::default(),
            Ok(_) => continue,
        }
    }
}

/// The font scheme of a theme part, or the empty scheme when the
/// part is missing.
#[derive(Debug, Clone, Default)]
pub(crate) struct Theme {
    major_latin: Option<String>,
    major_east_asia: Option<String>,
    major_cs: Option<String>,
    major_scripts: BTreeMap<String, String>,
    minor_latin: Option<String>,
    minor_east_asia: Option<String>,
    minor_cs: Option<String>,
    minor_scripts: BTreeMap<String, String>,
    /// The `w:themeFontLang` bindings of `word/settings.xml`.
    langs: ThemeFontLangs,
    /// The `a:clrScheme/a:accent1` slot (G3 law L-CONNECTOR-INK):
    /// the colour behind the `wps:style/a:lnRef
    /// schemeClr="accent1"` references - the L5-201 connectors'
    /// ink (4F81BD, the standard Office scheme). `None` when the
    /// scheme, the slot or the value is absent.
    accent1: Option<[u8; 3]>,
    /// The `a:lnStyleLst/a:ln/@w` widths, in EMU, in list order
    /// (L-LINEEND): what `a:lnRef/@idx` counts, from 1.
    line_widths: Vec<i64>,
    /// The shadow of every `a:effectStyleLst/a:effectStyle`, in list
    /// order (L-SHADOW): what `a:effectRef/@idx` counts, from 1.
    shadows: Vec<Option<docx_model::Shadow>>,
}

impl Theme {
    /// The scheme with every slot unresolved (theme part missing:
    /// R-01 par. 4.4, references stay undeclared and noted).
    pub(crate) fn empty() -> Self {
        Self::default()
    }

    /// Parse `theme1.xml`. Unknown structure yields the slots found
    /// so far, never an error: a theme without a font scheme
    /// resolves nothing. The `langs` are the
    /// `w:themeFontLang` bindings of the settings part.
    pub(crate) fn parse(
        xml: &str,
        part: &str,
        langs: ThemeFontLangs,
    ) -> Result<Theme, StylesError> {
        let mut scanner = Scanner::new(xml, part);
        let mut theme = Theme {
            langs,
            ..Theme::default()
        };
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    match element.name().as_ref() {
                        "a:majorFont" => {
                            theme.read_font_side(&mut scanner, true, "a:majorFont", empty)?;
                        }
                        "a:minorFont" => {
                            theme.read_font_side(&mut scanner, false, "a:minorFont", empty)?;
                        }
                        // G3 (law L-CONNECTOR-INK): the colour
                        // scheme - only the accent1 slot the law
                        // consults. The rest of the scheme's slots
                        // walk through untouched.
                        "a:clrScheme" => {
                            theme.read_clr_scheme(&mut scanner, empty)?;
                        }
                        "a:lnStyleLst" => {
                            theme.read_line_styles(&mut scanner, empty)?;
                        }
                        "a:effectStyleLst" => {
                            theme.read_effect_styles(&mut scanner, empty)?;
                        }
                        // Everything else (`a:theme`, `a:themeElements`,
                        // `a:fontScheme`, the per-script `a:font`
                        // entries): walked through - the font scheme
                        // sits nested inside its ancestors, and
                        // skipping one of them would swallow it.
                        _ => {}
                    }
                }
                Event::Eof => return Ok(theme),
                _ => {}
            }
        }
    }

    /// Read the `a:latin`/`a:ea`/`a:cs` typefaces of one font side
    /// (`a:majorFont` or `a:minorFont`), until its matching `End`.
    fn read_font_side(
        &mut self,
        scanner: &mut Scanner<'_>,
        major: bool,
        side_name: &str,
        empty: bool,
    ) -> Result<(), StylesError> {
        let mut latin = None;
        let mut east_asia = None;
        let mut cs = None;
        let mut scripts = BTreeMap::new();
        if !empty {
            loop {
                let event = scanner.next()?;
                let empty = matches!(event, Event::Empty(_));
                match event {
                    Event::Start(element) | Event::Empty(element) => {
                        match element.name().as_ref() {
                            "a:latin" => latin = typeface(scanner, &element)?,
                            // L-EATHEME: a declared-empty slot is the
                            // empty name, like `a:cs` below.
                            "a:ea" => east_asia = attribute(scanner, &element, "typeface")?,
                            // G3 law L-EMPTYFONT: a DECLARED-EMPTY
                            // complex-script slot is a name - the
                            // empty name - not an unresolved slot.
                            // A run referencing it
                            // (asciiTheme="majorBidi") carries the
                            // empty family to the store, where the
                            // measured LibreOffice fallback resolves
                            // it (Liberation Serif regular / Bodoni
                            // MT Black bold). A missing `a:cs`
                            // element or a missing theme part stay
                            // unresolved (None): only the DECLARED
                            // empty slot names the empty family.
                            "a:cs" => cs = attribute(scanner, &element, "typeface")?,
                            // G3 law L-MAJORBIDI: the per-script
                            // entries of the side - the table the
                            // bidi theme references resolve through
                            // when the settings bind a language
                            // (`w:themeFontLang w:bidi`). Entries
                            // with an empty typeface are absent
                            // names, not families: only non-empty
                            // ones enter the table.
                            "a:font" => {
                                if let (Some(script), Some(face)) = (
                                    attribute(scanner, &element, "script")?
                                        .filter(|script| !script.is_empty()),
                                    attribute(scanner, &element, "typeface")?
                                        .filter(|face| !face.is_empty()),
                                ) {
                                    scripts.insert(script, face);
                                }
                            }
                            _ => {}
                        }
                        scanner.skip_content(empty)?;
                    }
                    Event::End(element) if element.name().as_ref() == side_name => break,
                    Event::Eof => return Err(scanner.xml_error()),
                    _ => {}
                }
            }
        }
        let side = if major {
            (
                &mut self.major_latin,
                &mut self.major_east_asia,
                &mut self.major_cs,
                &mut self.major_scripts,
            )
        } else {
            (
                &mut self.minor_latin,
                &mut self.minor_east_asia,
                &mut self.minor_cs,
                &mut self.minor_scripts,
            )
        };
        *side.0 = latin;
        *side.1 = east_asia;
        *side.2 = cs;
        *side.3 = scripts;
        Ok(())
    }

    /// The `a:clrScheme/a:accent1` slot (G3 law L-CONNECTOR-INK):
    /// read until the scheme's matching `End`, resolving only the
    /// accent1 slot - the colour the `wps:style/a:lnRef
    /// schemeClr="accent1"` references draw in (the L5-201
    /// connectors' ink, 4F81BD in the carrier's standard Office
    /// scheme). A missing slot or value resolves nothing - never
    /// an error (the font-scheme precedent).
    fn read_clr_scheme(
        &mut self,
        scanner: &mut Scanner<'_>,
        empty: bool,
    ) -> Result<(), StylesError> {
        if empty {
            return Ok(());
        }
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    if element.name().as_ref() == "a:accent1" {
                        self.accent1 = read_scheme_colour(scanner, empty)?;
                    }
                }
                Event::End(element) if element.name().as_ref() == "a:clrScheme" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
        Ok(())
    }

    /// The widths of the theme lines, until the list's `End`. A line
    /// without a width is the 9525 EMU of the schema default.
    fn read_line_styles(
        &mut self,
        scanner: &mut Scanner<'_>,
        empty: bool,
    ) -> Result<(), StylesError> {
        if empty {
            return Ok(());
        }
        loop {
            match scanner.next()? {
                Event::Start(element) | Event::Empty(element)
                    if element.name().as_ref() == "a:ln" =>
                {
                    let width = attribute(scanner, &element, "w")?;
                    let width = width.and_then(|raw| raw.trim().parse().ok());
                    self.line_widths.push(width.unwrap_or(9_525));
                }
                Event::End(element) if element.name().as_ref() == "a:lnStyleLst" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
        Ok(())
    }

    /// The outer shadows of the theme effects, until the list's `End`.
    /// Only a plain `a:srgbClr` colors one.
    fn read_effect_styles(
        &mut self,
        scanner: &mut Scanner<'_>,
        empty: bool,
    ) -> Result<(), StylesError> {
        if empty {
            return Ok(());
        }
        let mut open: Option<docx_model::Shadow> = None;
        loop {
            match scanner.next()? {
                Event::Start(element) | Event::Empty(element) => {
                    let number = |key| -> Result<Option<i64>, StylesError> {
                        let raw = attribute(scanner, &element, key)?;
                        Ok(raw.and_then(|raw| raw.trim().parse().ok()))
                    };
                    match element.name().as_ref() {
                        "a:effectStyle" => {
                            self.shadows.push(None);
                            open = None;
                        }
                        "a:outerShdw" => {
                            open = Some(docx_model::Shadow {
                                blur_emu: number("blurRad")?.unwrap_or(0).max(0),
                                distance_emu: number("dist")?.unwrap_or(0).max(0),
                                direction_60000: number("dir")?
                                    .and_then(|dir| i32::try_from(dir).ok())
                                    .unwrap_or(0),
                                color: docx_model::Color { r: 0, g: 0, b: 0 },
                                alpha_1000: 100_000,
                            });
                        }
                        "a:srgbClr" => {
                            let raw = attribute(scanner, &element, "val")?;
                            let value = raw.and_then(|raw| u32::from_str_radix(&raw, 16).ok());
                            if let (Some(mut shadow), Some(value)) = (open, value) {
                                let [_, r, g, b] = value.to_be_bytes();
                                shadow.color = docx_model::Color { r, g, b };
                                if let Some(last) = self.shadows.last_mut() {
                                    *last = Some(shadow);
                                }
                            }
                        }
                        "a:alpha" if open.is_some() => {
                            let value = number("val")?.and_then(|val| u32::try_from(val).ok());
                            if let (Some(Some(last)), Some(value)) =
                                (self.shadows.last_mut(), value)
                            {
                                last.alpha_1000 = value;
                            }
                        }
                        _ => {}
                    }
                }
                Event::End(element) => match element.name().as_ref() {
                    "a:outerShdw" => open = None,
                    "a:effectStyleLst" => break,
                    _ => {}
                },
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
        Ok(())
    }

    /// The shadow of the 1-based theme effect `index`.
    pub(crate) fn shadow(&self, index: u32) -> Option<docx_model::Shadow> {
        let slot = usize::try_from(index).ok()?.checked_sub(1)?;
        self.shadows.get(slot).copied().flatten()
    }

    /// The width of the 1-based theme line `index`, in EMU.
    pub(crate) fn line_width(&self, index: u32) -> Option<i64> {
        let slot = usize::try_from(index).ok()?.checked_sub(1)?;
        self.line_widths.get(slot).copied()
    }

    /// The accent1 colour of the parsed theme, if the scheme
    /// declared one.
    pub(crate) fn accent1(&self) -> Option<[u8; 3]> {
        self.accent1
    }

    /// Resolve one theme font reference (ST_ThemeFont, R-01
    /// par. 4.4): `None` when the slot is absent or the theme is
    /// missing. Exception (G3 L-EMPTYFONT): the complex-script
    /// slots resolve a DECLARED-EMPTY typeface to the empty name
    /// (`Some("")`), which the store maps to the measured
    /// LibreOffice fallback. Exception (G3 L-MAJORBIDI): when the
    /// settings bind a `w:themeFontLang w:bidi` language, the bidi
    /// references resolve the PER-SCRIPT entry of their side for
    /// the bound language's script (he-IL -> Hebr -> the
    /// majorFont "Times New Roman" of the Office schemes - the
    /// L4-150 golden), falling back to the cs-slot reading when
    /// the script has no entry or the language maps to no known
    /// script (probe D5).
    pub(crate) fn resolve(&self, kind: docx_model::ThemeFontKind) -> Option<&str> {
        use docx_model::ThemeFontKind::*;
        match kind {
            MajorAscii | MajorHAnsi => self.major_latin.as_deref(),
            MajorEastAsia => self.resolve_east_asia(true),
            MajorBidi => self.resolve_bidi(true),
            MinorAscii | MinorHAnsi => self.minor_latin.as_deref(),
            MinorEastAsia => self.resolve_east_asia(false),
            MinorBidi => self.resolve_bidi(false),
            // The enum is non-exhaustive (I-02): a future slot
            // kind resolves to nothing until this crate learns it.
            _ => None,
        }
    }

    /// The per-script entry of one side for one bound language.
    fn script_entry(&self, major: bool, lang: Option<&str>) -> Option<&str> {
        let scripts = if major {
            &self.major_scripts
        } else {
            &self.minor_scripts
        };
        scripts.get(script_of(lang?)?).map(String::as_str)
    }

    /// The eastAsia theme reference of one side (L-EATHEME, R-10): the
    /// per-script entry of the bound language, even over a declared
    /// `a:ea`, which holds otherwise.
    fn resolve_east_asia(&self, major: bool) -> Option<&str> {
        self.script_entry(major, self.langs.east_asia.as_deref())
            .or(if major {
                self.major_east_asia.as_deref()
            } else {
                self.minor_east_asia.as_deref()
            })
    }

    /// The bidi theme reference of one side (L-MAJORBIDI): the
    /// per-script entry of the bound language when the binding and
    /// the entry exist, the cs-slot reading otherwise (which a
    /// declared-empty slot turns into the empty name of
    /// L-EMPTYFONT).
    fn resolve_bidi(&self, major: bool) -> Option<&str> {
        self.script_entry(major, self.langs.bidi.as_deref())
            .or(if major {
                self.major_cs.as_deref()
            } else {
                self.minor_cs.as_deref()
            })
    }

    /// The minor latin family, `None` when the slot is empty or the
    /// theme is missing (DOCX-NEW causa 1, L-DEF emergency family).
    pub(crate) fn minor_latin(&self) -> Option<&str> {
        self.minor_latin.as_deref()
    }

    /// The major latin family (G3 L-FONTTABLE (b)): the display
    /// theme slot, the twin of [`minor_latin`](Self::minor_latin).
    pub(crate) fn major_latin(&self) -> Option<&str> {
        self.major_latin.as_deref()
    }
}

/// The `typeface` attribute of one font slot element, `None` when
/// empty or absent.
fn typeface(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
) -> Result<Option<String>, StylesError> {
    Ok(attribute(scanner, element, "typeface")?.filter(|name| !name.is_empty()))
}

/// The colour of one scheme slot (G3 law L-CONNECTOR-INK):
/// `a:srgbClr/@val` (the hex form) or `a:sysClr/@lastClr` (the
/// system form Word writes for the standard slots). The first
/// colour element of the slot wins; a slot carrying neither
/// spelling resolves nothing.
fn read_scheme_colour(
    scanner: &mut Scanner<'_>,
    slot_empty: bool,
) -> Result<Option<[u8; 3]>, StylesError> {
    let mut colour = None;
    if !slot_empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    match element.name().as_ref() {
                        "a:srgbClr" => {
                            if let Some(raw) = attribute(scanner, &element, "val")? {
                                colour = theme_hex(&raw);
                            }
                        }
                        "a:sysClr" => {
                            if let Some(raw) = attribute(scanner, &element, "lastClr")? {
                                colour = theme_hex(&raw);
                            }
                        }
                        _ => {}
                    }
                    scanner.skip_content(empty)?;
                }
                Event::End(element) if element.name().as_ref() == "a:accent1" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(colour)
}

/// A six-digit `RRGGBB` hex colour, case-insensitive; `None` when
/// malformed (a declared approximation, never an error).
fn theme_hex(raw: &str) -> Option<[u8; 3]> {
    if raw.len() != 6 || !raw.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |range: &str| u8::from_str_radix(range, 16).ok();
    Some([byte(&raw[0..2])?, byte(&raw[2..4])?, byte(&raw[4..6])?])
}

/// The ISO 15924 script of one language's primary subtag, for the
/// scripts the Office font schemes carry per-script entries for
/// (L-MAJORBIDI). Partial BY DESIGN: a language with no row (every
/// Latin-script one included - the schemes keep no `Latn` entry)
/// resolves no script, and the bidi reference keeps the cs-slot
/// reading; the park's bindings are `he-IL` and `ar-SA`, both
/// mapped, and the th-TH probe measured the Thai row. Case-folded
/// like the attribute values arrive (BCP 47 tags are
/// case-insensitive).
///
/// Chinese has two scripts (L-EATHEME): the region or the script
/// subtag tells the traditional one.
fn script_of(lang: &str) -> Option<&'static str> {
    let lang = lang.to_ascii_lowercase();
    let mut subtags = lang.split('-');
    let primary = subtags.next().unwrap_or("");
    if primary == "zh" {
        let traditional = subtags.any(|tag| matches!(tag, "tw" | "hk" | "mo" | "hant"));
        return Some(if traditional { "Hant" } else { "Hans" });
    }
    LANG_SCRIPTS
        .iter()
        .find(|(tag, _)| *tag == primary)
        .map(|(_, script)| *script)
}

const LANG_SCRIPTS: &[(&str, &str)] = &[
    ("ja", "Jpan"),
    ("ko", "Hang"),
    ("ar", "Arab"),
    ("fa", "Arab"),
    ("ur", "Arab"),
    ("ps", "Arab"),
    ("sd", "Arab"),
    ("ku", "Arab"),
    ("he", "Hebr"),
    ("yi", "Hebr"),
    ("th", "Thai"),
    ("lo", "Laoo"),
    ("km", "Khmr"),
    ("my", "Mymr"),
    ("hi", "Deva"),
    ("ne", "Deva"),
    ("mr", "Deva"),
    ("sa", "Deva"),
    ("bn", "Beng"),
    ("pa", "Guru"),
    ("gu", "Gujr"),
    ("or", "Orya"),
    ("ta", "Taml"),
    ("te", "Telu"),
    ("kn", "Knda"),
    ("ml", "Mlym"),
    ("si", "Sinh"),
    ("dv", "Thaa"),
    ("am", "Ethi"),
    ("ti", "Ethi"),
    ("ka", "Geor"),
    ("hy", "Armn"),
    ("el", "Grek"),
    ("ru", "Cyrl"),
    ("uk", "Cyrl"),
    ("bg", "Cyrl"),
    ("sr", "Cyrl"),
    ("mk", "Cyrl"),
    ("mn", "Mong"),
    ("bo", "Tibt"),
    ("dz", "Tibt"),
    ("chr", "Cher"),
];
