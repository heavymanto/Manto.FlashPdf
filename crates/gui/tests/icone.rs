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

//! UX01 (rewrite of the T15-icone suite): the ratified glyph map and
//! the icon family NAME survive the redesign - the bolt of the
//! Convert door speaks through the dedicated family (REDESIGN_UI.md
//! §2.3: stroke icons, and the door keeps its glyph beside its word).
//! The button STYLE setting is eliminated (§11: `StilePulsanti` and
//! its doors are gone) - the doors that survive wear their glyph by
//! design, not by a setting. The family registration itself moved to
//! `gui::fonti` and is pinned by `tests\fonti.rs`.

use gui::icone;

#[test]
fn the_ratified_map_of_glyphs_and_the_icon_body() {
    // Q4 of T15-icone: the glyph map the reviser ratified (passo 0
    // verbale §4, verified on the real font by the haiku subagent,
    // `TMP\t15-icone\passo0\glifi-strip2.png`). The glyphs of the
    // doors the redesign still speaks (the bolt of Convert, the
    // trays and folders of the input row of the new views).
    assert_eq!(icone::ADD_FILES, "\u{1F4E5}"); // the inbox tray
    assert_eq!(icone::ADD_FOLDER, "\u{1F5C0}"); // the closed folder
    assert_eq!(icone::REFRESH, "\u{1F503}"); // the circular arrows
    assert_eq!(icone::SETTINGS, "\u{2699}"); // the gear
    assert_eq!(icone::CHOOSE_OUTPUT, "\u{1F5C1}"); // the open folder
    assert_eq!(icone::OPEN_OUTPUT, "\u{1F4E4}"); // the outbox tray
    assert_eq!(icone::CONVERTI, "\u{26A1}"); // the lightning bolt
    // "icone un po' grandi" (reviser Q3): bigger than the body of the
    // surface, as big as the Convert door.
    assert_eq!(icone::CORPO, 18.0);
}

#[test]
fn the_chrome_glyphs_of_the_title_bar() {
    // UX03 (§3): the theme toggle speaks the OPPOSITE of what is worn
    // (the sun on a dark window, the moon on a light one) and the
    // window commands minimize, maximize and close. The theme glyphs
    // are emoji (they speak the icon family); the commands are plain
    // typography (they speak the default family).
    assert_eq!(icone::SOLE, "\u{2600}"); // the sun offers the dark theme
    assert_eq!(icone::LUNA, "\u{1F319}"); // the crescent moon offers the light theme
    assert_eq!(icone::MINIMIZZA, "\u{2013}"); // the en dash of minimize
    assert_eq!(icone::MASSIMIZZA, "\u{25A1}"); // the empty square of maximize
    assert_eq!(icone::CHIUDI, "\u{00D7}"); // the multiplication cross of close
}
