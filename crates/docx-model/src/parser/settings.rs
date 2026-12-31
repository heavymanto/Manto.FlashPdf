// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The `word/settings.xml` slice (task T28d, DOCK-ADV series, law
//! HF-L2): the `w:evenAndOddHeaders` switch that activates the
//! `even` header/footer references. The settings part is
//! configuration, not content: this slice reads one flag and
//! reports nothing - no unsupported feature, no skip count.

use crate::document::AutoHyphenation;
use quick_xml::events::Event;

use ooxml_pkg::Package;

use super::{Scanner, on_off};

/// Whether `w:evenAndOddHeaders` is switched on (ST_OnOff). A
/// missing settings part, an unreadable or non-UTF-8 one, or a
/// broken XML all leave the flag off (documented gap, the T20a
/// part shape): the converter then renders the default variants
/// only, never a wrong one - the references stay inert, as
/// ECMA-376 wants without the switch.
pub(crate) fn even_and_odd_headers(package: &Package) -> bool {
    let Some(info) = package.settings_part() else {
        return false;
    };
    let Ok(bytes) = package.read_part(&info.name) else {
        return false;
    };
    let Ok(xml) = std::str::from_utf8(&bytes) else {
        return false;
    };
    let mut scanner = Scanner::new(xml, info.name.clone());
    loop {
        match scanner.next() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                if element.name().as_ref() == "w:evenAndOddHeaders" {
                    return on_off(&scanner, &element).unwrap_or(false);
                }
            }
            // quick-xml keeps answering Eof once the input is over:
            // exit, never loop.
            Ok(Event::Eof) | Err(_) => return false,
            Ok(_) => continue,
        }
    }
}

/// Whether `w:doNotUseHTMLParagraphAutoSpacing` is switched on
/// (ST_OnOff; G3, law L-SPACINGSUM): with the flag, the paragraph
/// boundary step sums `after_A + before_B` instead of taking the
/// max (R-04 D1 stays the law without it). The same inert-gap
/// discipline of [`even_and_odd_headers`]: a missing part, an
/// unreadable one or broken XML leave the flag off.
pub(crate) fn do_not_use_html_paragraph_auto_spacing(package: &Package) -> bool {
    switched_on(package, "w:doNotUseHTMLParagraphAutoSpacing")
}

/// Whether `w:splitPgBreakAndParaMark` is switched on (L-SPLITBREAK).
pub(crate) fn split_page_break(package: &Package) -> bool {
    switched_on(package, "w:splitPgBreakAndParaMark")
}

/// Whether `w:balanceSingleByteDoubleByteWidth` is switched on
/// (L-BALANCESPACE).
pub(crate) fn balance_space_width(package: &Package) -> bool {
    switched_on(package, "w:balanceSingleByteDoubleByteWidth")
}

/// The first `name` switch of the settings part (ST_OnOff).
fn switched_on(package: &Package, name: &str) -> bool {
    let Some(info) = package.settings_part() else {
        return false;
    };
    let Ok(bytes) = package.read_part(&info.name) else {
        return false;
    };
    let Ok(xml) = std::str::from_utf8(&bytes) else {
        return false;
    };
    let mut scanner = Scanner::new(xml, info.name.clone());
    loop {
        match scanner.next() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                if element.name().as_ref() == name {
                    return on_off(&scanner, &element).unwrap_or(false);
                }
            }
            Ok(Event::Eof) | Err(_) => return false,
            Ok(_) => continue,
        }
    }
}

/// Whether `w:view` declares the web view (L-WEBSPACE).
pub(crate) fn web_view(package: &Package) -> bool {
    setting_value(package, "w:view").is_some_and(|view| view.trim() == "web")
}

/// The last `w:val` the settings part gives to `name`; a part that is
/// missing or broken gives what was read before.
fn setting_value(package: &Package, name: &str) -> Option<String> {
    let info = package.settings_part()?;
    let bytes = package.read_part(&info.name).ok()?;
    let xml = std::str::from_utf8(&bytes).ok()?;
    let mut scanner = Scanner::new(xml, info.name.clone());
    let mut value = None;
    loop {
        match scanner.next() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                if element.name().as_ref() == name
                    && let Some(text) = scanner.attribute(&element, "w:val").ok().flatten()
                {
                    value = Some(text.to_string());
                }
            }
            Ok(Event::Eof) | Err(_) => return value,
            Ok(_) => continue,
        }
    }
}

/// The `w:defaultTabStop` value (DOCX-NEW causa 13, law L-NUMTAB):
/// the step in twips of the default tab grid - the grid the
/// numbering tab lands on when the marker's pen passes the level's
/// text position (the parametric probe `passo0_c13_param.py`
/// measured the grid following the declaration exactly, on both the
/// 708 and 720 declarations; the goldens L2-16 k=2, L2-14 k=3,
/// L4-69 every level). A missing part or an unreadable one read as `None` - the caller then applies
/// LibreOffice's metric fallback (1.25 cm = 709 tw, the c9 probe
/// evidence). L-TABSTEP (R-20): a part that says nothing means half an
/// inch, and a negative step is worth a zero one.
pub(crate) fn default_tab_stop(package: &Package) -> Option<u32> {
    const HALF_INCH_TW: u32 = 720;
    let info = package.settings_part()?;
    let bytes = package.read_part(&info.name).ok()?;
    let xml = std::str::from_utf8(&bytes).ok()?;
    let mut scanner = Scanner::new(xml, info.name.clone());
    let mut stop = Some(HALF_INCH_TW);
    loop {
        match scanner.next() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                if element.name().as_ref() == "w:defaultTabStop"
                    && let Some(text) = scanner.attribute(&element, "w:val").ok().flatten()
                    && let Ok(parsed) = text.trim().parse::<i64>()
                {
                    stop = Some(u32::try_from(parsed.max(0)).unwrap_or(u32::MAX));
                }
            }
            // quick-xml keeps answering Eof once the input is over:
            // exit, never loop.
            Ok(Event::Eof) | Err(_) => return stop,
            Ok(_) => continue,
        }
    }
}

/// The `w:compatSetting w:name="compatibilityMode"` value (T28x-e,
/// letters of 27 Nov 2026): the Word compatibility generation the
/// document declares. The value gates the justified-compression
/// break - LibreOffice compresses the spaces of a justified line
/// rather than breaking from mode 15 on (the measured law,
/// `TMP\t28\t28x\t28e`); the corpus generator writes mode 14, so
/// the budget never fires there. A missing part, a missing setting
/// or an unparsable value all read as `None`.
pub(crate) fn compatibility_mode(package: &Package) -> Option<u32> {
    let info = package.settings_part()?;
    let bytes = package.read_part(&info.name).ok()?;
    let xml = std::str::from_utf8(&bytes).ok()?;
    let mut scanner = Scanner::new(xml, info.name.clone());
    let mut mode = None;
    loop {
        match scanner.next() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                if element.name().as_ref() == "w:compatSetting" {
                    let name = scanner.attribute(&element, "w:name").ok().flatten();
                    let value = scanner.attribute(&element, "w:val").ok().flatten();
                    if name.as_deref() == Some("compatibilityMode")
                        && let Some(text) = value
                        && let Ok(parsed) = text.trim().parse::<u32>()
                    {
                        mode = Some(parsed);
                    }
                }
            }
            // quick-xml keeps answering Eof once the input is over:
            // exit, never loop.
            Ok(Event::Eof) | Err(_) => return mode,
            Ok(_) => continue,
        }
    }
}

/// The division of words the document asks for (law L-HYPHENATE).
pub(crate) fn auto_hyphenation(package: &Package) -> Option<AutoHyphenation> {
    if !switched_on(package, "w:autoHyphenation") {
        return None;
    }
    let info = package.settings_part()?;
    let bytes = package.read_part(&info.name).ok()?;
    let xml = std::str::from_utf8(&bytes).ok()?;
    let mut scanner = Scanner::new(xml, info.name.clone());
    let mut rule = AutoHyphenation {
        zone_tw: 360,
        consecutive_limit: 0,
        keep_capitals: switched_on(package, "w:doNotHyphenateCaps"),
    };
    loop {
        match scanner.next() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                let slot = match element.name().as_ref() {
                    "w:hyphenationZone" => &mut rule.zone_tw,
                    "w:consecutiveHyphenLimit" => &mut rule.consecutive_limit,
                    _ => continue,
                };
                let raw = scanner.attribute(&element, "w:val").ok().flatten();
                if let Some(value) = raw.and_then(|raw| raw.trim().parse().ok()) {
                    *slot = value;
                }
            }
            Ok(Event::Eof) | Err(_) => return Some(rule),
            Ok(_) => continue,
        }
    }
}
