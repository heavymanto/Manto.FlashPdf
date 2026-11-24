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
