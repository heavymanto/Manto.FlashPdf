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

//! Law L-CENTERTAB (R-05): the center stops the tabs of a body paragraph
//! honour.

use docx_model::{Run, RunContent, TabAlignment, TabStop, WrapKind};

/// Whether a picture or a formula stands in the line: the text behind a
/// center tab is placed by its letters alone.
fn holds_object(run: &Run) -> bool {
    run.content.iter().any(|content| match content {
        RunContent::Image(image) => !matches!(image.wrap, WrapKind::Floating(_)),
        RunContent::Math(_) => true,
        RunContent::Hyperlink(link) => link.runs.iter().any(holds_object),
        _ => false,
    })
}

/// The center stops of a paragraph, none when its line holds an object.
pub(crate) fn stops(tabs: &[TabStop], runs: &[Run]) -> Vec<TabStop> {
    if runs.iter().any(holds_object) {
        return Vec::new();
    }
    tabs.iter()
        .filter(|stop| stop.alignment == TabAlignment::Center)
        .copied()
        .collect()
}
