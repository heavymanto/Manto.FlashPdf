// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-NAMEDFONT (R-10): a run that names a missing family reads the class
//! the font table gives it, also where the theme reaches the same family
//! and reads the serif default. The mark behind the name keeps the two
//! apart through the style cascade.

use docx_model::Document;
use docx_styles::Styles;

/// A character that no family name holds and that draws nothing.
const MARK: char = '\u{2060}';

/// The families whose theme reading is not the one of their class.
const THEME_FAMILIES: [&str; 2] = ["aptos", "aptos display"];

/// The name without its mark; `None` for a family the theme gave.
pub(crate) fn plain_name(family: &str) -> Option<&str> {
    family.strip_suffix(MARK)
}

/// Marks the families of the theme where a run names them.
pub(crate) fn mark_named(document: &mut Document, styles: &Styles) {
    let (major, minor) = styles.theme_latin_families();
    let families: Vec<String> = [major, minor]
        .into_iter()
        .flatten()
        .map(|name| name.trim().to_lowercase())
        .filter(|name| THEME_FAMILIES.contains(&name.as_str()))
        .collect();
    let voices = document.font_table.iter();
    let marked: Vec<_> = voices
        .filter(|font| families.contains(&font.key()))
        .map(|font| {
            let mut font = font.clone();
            font.name = format!("{}{MARK}", font.name.trim());
            font
        })
        .collect();
    // Without a class of its own the name has nothing else to read.
    let families: Vec<String> = marked
        .iter()
        .filter(|font| font.family.is_some())
        .map(|font| font.key().trim_end_matches(MARK).to_string())
        .collect();
    if families.is_empty() {
        return;
    }
    document.font_table.extend(marked);
    crate::run_walk::each_run(document, &mut |run| {
        if let Some(name) = &mut run.props.font_family
            && families.contains(&name.trim().to_lowercase())
        {
            *name = format!("{}{MARK}", name.trim());
        }
    });
}
