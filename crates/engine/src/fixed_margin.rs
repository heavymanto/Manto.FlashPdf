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

//! L-FIXMARGIN (R-29): a negative top or bottom margin is an exact
//! distance. The header or the footer does not push the text, it only
//! keeps a sliver when it starts beyond the margin.

use docx_model::PageSetup;

/// The height a header or a footer keeps whatever it holds: a millimetre.
const SLIVER_TW: i32 = 57;

/// Where the text may begin below a header that ends at `edge_tw`.
pub(crate) fn header_bottom(edge_tw: Option<i32>, page: &PageSetup) -> Option<i32> {
    if page.margins.top.get() >= 0 {
        return edge_tw;
    }
    edge_tw.map(|_| page.margins.header.get() + SLIVER_TW)
}

/// Where the text must end above a footer that starts at `edge_tw`.
pub(crate) fn footer_top(edge_tw: Option<i32>, page: &PageSetup) -> Option<i32> {
    if page.margins.bottom.get() >= 0 {
        return edge_tw;
    }
    edge_tw.map(|_| page.height.get() - page.margins.footer.get() - SLIVER_TW)
}
