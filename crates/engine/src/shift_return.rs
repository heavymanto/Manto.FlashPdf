// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-SHIFTRETURN (R-05): the line before a manual break of a justified
//! paragraph fills its box like a wrapped one, unless the document sets
//! `w:doNotExpandShiftReturn`.

use std::cell::Cell;

use ooxml_pkg::Package;

use crate::xmltree::Node;

thread_local! {
    /// The document under composition on this thread forbids the stretch.
    static FORBIDDEN: Cell<bool> = const { Cell::new(false) };
}

/// Clears the setting of the document once its composition ends.
pub(crate) struct ShiftReturnGuard;

impl Drop for ShiftReturnGuard {
    fn drop(&mut self) {
        FORBIDDEN.set(false);
    }
}

/// Reads the setting of the document this thread composes. A settings part
/// that is missing or unreadable forbids nothing.
pub(crate) fn install(package: &Package) -> ShiftReturnGuard {
    let forbidden = package
        .settings_part()
        .and_then(|info| package.read_part(&info.name).ok())
        .and_then(|bytes| Node::parse(&bytes))
        .and_then(|settings| settings.child("compat")?.flag("doNotExpandShiftReturn"));
    FORBIDDEN.set(forbidden.unwrap_or(false));
    ShiftReturnGuard
}

/// Whether a justified line that a manual break closes fills its box.
pub(crate) fn fills_the_box() -> bool {
    !FORBIDDEN.get()
}
