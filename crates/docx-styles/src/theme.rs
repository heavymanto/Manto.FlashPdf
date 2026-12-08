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

use quick_xml::events::{BytesStart, Event};

use crate::error::StylesError;
use crate::xml::{Scanner, attribute};

/// The font scheme of a theme part, or the empty scheme when the
/// part is missing.
#[derive(Debug, Clone, Default)]
pub(crate) struct Theme {
    major_latin: Option<String>,
    major_east_asia: Option<String>,
    major_cs: Option<String>,
    minor_latin: Option<String>,
    minor_east_asia: Option<String>,
    minor_cs: Option<String>,
}

impl Theme {
    /// The scheme with every slot unresolved (theme part missing:
    /// R-01 par. 4.4, references stay undeclared and noted).
    pub(crate) fn empty() -> Self {
        Self::default()
    }

    /// Parse `theme1.xml`. Unknown structure yields the slots found
    /// so far, never an error: a theme without a font scheme
    /// resolves nothing.
    pub(crate) fn parse(xml: &str, part: &str) -> Result<Theme, StylesError> {
        let mut scanner = Scanner::new(xml, part);
        let mut theme = Theme::default();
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
        if !empty {
            loop {
                let event = scanner.next()?;
                let empty = matches!(event, Event::Empty(_));
                match event {
                    Event::Start(element) | Event::Empty(element) => {
                        match element.name().as_ref() {
                            "a:latin" => latin = typeface(scanner, &element)?,
                            "a:ea" => east_asia = typeface(scanner, &element)?,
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
            )
        } else {
            (
                &mut self.minor_latin,
                &mut self.minor_east_asia,
                &mut self.minor_cs,
            )
        };
        *side.0 = latin;
        *side.1 = east_asia;
        *side.2 = cs;
        Ok(())
    }

    /// Resolve one theme font reference (ST_ThemeFont, R-01
    /// par. 4.4): `None` when the slot is absent or the theme is
    /// missing. Exception (G3 L-EMPTYFONT): the complex-script
    /// slots resolve a DECLARED-EMPTY typeface to the empty name
    /// (`Some("")`), which the store maps to the measured
    /// LibreOffice fallback.
    pub(crate) fn resolve(&self, kind: docx_model::ThemeFontKind) -> Option<&str> {
        use docx_model::ThemeFontKind::*;
        match kind {
            MajorAscii | MajorHAnsi => self.major_latin.as_deref(),
            MajorEastAsia => self.major_east_asia.as_deref(),
            MajorBidi => self.major_cs.as_deref(),
            MinorAscii | MinorHAnsi => self.minor_latin.as_deref(),
            MinorEastAsia => self.minor_east_asia.as_deref(),
            MinorBidi => self.minor_cs.as_deref(),
            // The enum is non-exhaustive (I-02): a future slot
            // kind resolves to nothing until this crate learns it.
            _ => None,
        }
    }

    /// The minor latin family, `None` when the slot is empty or the
    /// theme is missing (DOCX-NEW causa 1, L-DEF emergency family).
    pub(crate) fn minor_latin(&self) -> Option<&str> {
        self.minor_latin.as_deref()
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
