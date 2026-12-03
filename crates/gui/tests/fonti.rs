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

//! UX01 RED: the UI fonts of the redesign (REDESIGN_UI.md §2.3,
//! reviser decision 28 nov 2026): **Inter** for the interface and
//! **JetBrains Mono** for numbers, times, paths and file sizes - both
//! OFL 1.1, pinned as static TTF assets in `assets/fonts/` (ADR-0019,
//! like OpenSymbol in ADR-0018; the sha256s live there). egui 0.32
//! has no weight axis (epaint TODO), so every weight is a NAMED
//! family: the base weights lead the default families (Inter leads
//! Proportional, JetBrains Mono leads Monospace) and the heavier
//! weights speak through their own `FontFamily::Name` - the paint
//! code of the new views picks them explicitly. RED: `gui::fonti`
//! does not exist yet (E0432).

use eframe::egui::{FontDefinitions, FontFamily};

use gui::fonti;

/// The registered font_data entries the window carries: name and the
/// minimal sanity of the bytes (the real parse happens when egui
/// builds its galley - a broken TTF would fail there, loudly).
#[test]
fn the_six_pinned_faces_are_registered_with_bytes() {
    let defs = fonti::definizioni();
    for nome in [
        "Inter",
        "Inter-Medium",
        "Inter-SemiBold",
        "Inter-Bold",
        "JetBrainsMono",
        "JetBrainsMono-SemiBold",
    ] {
        let dati = defs
            .font_data
            .get(nome)
            .unwrap_or_else(|| panic!("the face {nome:?} is registered"));
        assert!(
            dati.font.len() > 100_000,
            "the face {nome:?} carries real TTF bytes"
        );
    }
}

#[test]
fn inter_leads_the_proportional_family() {
    let defs = fonti::definizioni();
    let famiglia = defs
        .families
        .get(&FontFamily::Proportional)
        .expect("Proportional exists");
    assert_eq!(
        famiglia.first().map(String::as_str),
        Some("Inter"),
        "Inter leads the proportional chain: {famiglia:?}"
    );
    // The egui fallbacks stay behind it (emoji coverage).
    assert!(
        famiglia.iter().any(|f| f == "emoji-icon-font"),
        "the bundled emoji fallback stays: {famiglia:?}"
    );
}

#[test]
fn jetbrains_mono_leads_the_monospace_family() {
    let defs = fonti::definizioni();
    let famiglia = defs
        .families
        .get(&FontFamily::Monospace)
        .expect("Monospace exists");
    assert_eq!(
        famiglia.first().map(String::as_str),
        Some("JetBrainsMono"),
        "JetBrains Mono leads the monospace chain: {famiglia:?}"
    );
}

#[test]
fn every_weight_speaks_through_a_named_family() {
    // egui has no weight axis: Medium, SemiBold and Bold are named
    // families the paint code can pick with an explicit FontId.
    let defs = fonti::definizioni();
    for (nome_famiglia, volto) in [
        ("Inter-Medium", "Inter-Medium"),
        ("Inter-SemiBold", "Inter-SemiBold"),
        ("Inter-Bold", "Inter-Bold"),
        ("JetBrainsMono-SemiBold", "JetBrainsMono-SemiBold"),
    ] {
        let famiglia = defs
            .families
            .get(&FontFamily::Name(nome_famiglia.into()))
            .unwrap_or_else(|| panic!("the family {nome_famiglia:?} exists"));
        assert_eq!(
            famiglia,
            &vec![volto.to_owned()],
            "the family {nome_famiglia:?} speaks only its face"
        );
    }
}

#[test]
fn the_icon_family_survives_the_new_fonts() {
    // The dedicated icon family of the bolt door (T15-icone) keeps
    // speaking only the bundled emoji-icon-font: no fallback race
    // with Inter.
    let defs: FontDefinitions = fonti::definizioni();
    let famiglia = defs
        .families
        .get(&FontFamily::Name(gui::icone::FAMIGLIA.into()))
        .expect("the icon family stays registered");
    assert_eq!(
        famiglia,
        &vec!["emoji-icon-font".to_owned()],
        "the icon family speaks only the bundled font"
    );
}
