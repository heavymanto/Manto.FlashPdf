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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The UI fonts of the redesign (UX01, ADR-0019): **Inter** for the
//! interface, **JetBrains Mono** for numbers, times, paths and file
//! sizes (REDESIGN_UI.md §2.3) - both OFL 1.1, pinned as static TTF
//! assets in `assets/fonts/` with their license files and
//! `THIRD-PARTY-NOTICES.md`. egui 0.32 has no weight axis (epaint
//! TODO), so every weight is a NAMED family: Inter leads the
//! Proportional chain and JetBrains Mono the Monospace one (the egui
//! fallbacks stay behind them), while Medium, SemiBold and Bold speak
//! through their own `FontFamily::Name` - the paint code of the new
//! views picks them with an explicit `FontId`. Zero new crates: the
//! bytes are `include_bytes!` (`include_bytes!` takes literals only,
//! so the six faces are spelled out).

use std::sync::Arc;

use eframe::egui::{FontData, FontDefinitions, FontFamily};

/// The font definitions of the window: egui's defaults, with Inter
/// leading Proportional, JetBrains Mono leading Monospace, every
/// extra weight as a named family of its own, and the dedicated icon
/// family of the doors (T15-icone) still speaking only the bundled
/// `emoji-icon-font`. Registered once at creation (`main`) and by the
/// first pass of a headless context.
pub fn definizioni() -> FontDefinitions {
    let mut definizioni = FontDefinitions::default();
    // The six pinned faces (ADR-0019 carries the sha256 of each).
    definizioni.font_data.insert(
        "Inter".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Regular.ttf"
        ))),
    );
    definizioni.font_data.insert(
        "Inter-Medium".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Medium.ttf"
        ))),
    );
    definizioni.font_data.insert(
        "Inter-SemiBold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-SemiBold.ttf"
        ))),
    );
    definizioni.font_data.insert(
        "Inter-Bold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Bold.ttf"
        ))),
    );
    definizioni.font_data.insert(
        "JetBrainsMono".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/JetBrainsMono-Regular.ttf"
        ))),
    );
    definizioni.font_data.insert(
        "JetBrainsMono-SemiBold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/JetBrainsMono-SemiBold.ttf"
        ))),
    );
    // The named families: each extra weight speaks only its face (the
    // paint code picks the family by name).
    for nome in [
        "Inter-Medium",
        "Inter-SemiBold",
        "Inter-Bold",
        "JetBrainsMono-SemiBold",
    ] {
        definizioni
            .families
            .insert(FontFamily::Name(nome.into()), vec![nome.to_owned()]);
    }
    // Inter leads the proportional chain, ahead of the egui fallbacks
    // (the emoji coverage stays).
    if let Some(catena) = definizioni.families.get_mut(&FontFamily::Proportional) {
        catena.insert(0, "Inter".to_owned());
    }
    // JetBrains Mono leads the monospace chain.
    if let Some(catena) = definizioni.families.get_mut(&FontFamily::Monospace) {
        catena.insert(0, "JetBrainsMono".to_owned());
    }
    // The icon family of the doors: only the bundled emoji-icon-font,
    // no fallback race (T15-icone Q2).
    definizioni.families.insert(
        FontFamily::Name(crate::icone::FAMIGLIA.into()),
        vec!["emoji-icon-font".to_owned()],
    );
    definizioni
}
