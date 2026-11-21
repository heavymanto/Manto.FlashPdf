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

//! L1 tests of the language foundation (T15j): the languages the GUI
//! speaks, in code, English by default. Pure data - no window, no
//! catalog wiring (that is T15k).

#[test]
fn the_default_language_is_english() {
    // Ratified by the reviser (19 nov 2026): the default is en, no
    // system language detection.
    assert_eq!(gui::lang::Lang::DEFAULT, gui::lang::Lang::En);
}

#[test]
fn every_language_has_a_stable_code() {
    assert_eq!(gui::lang::Lang::En.code(), "en");
    assert_eq!(gui::lang::Lang::It.code(), "it");
}

#[test]
fn codes_round_trip() {
    for lang in gui::lang::Lang::ALL {
        assert_eq!(
            gui::lang::Lang::from_code(lang.code()),
            Some(lang),
            "the code of {:?} comes back",
            lang
        );
    }
}

#[test]
fn unknown_codes_are_rejected() {
    // Tolerant parse: an unknown code is None, the caller falls back
    // to the default (pattern mrp-tui settings.rs).
    assert_eq!(gui::lang::Lang::from_code("xx"), None);
    assert_eq!(gui::lang::Lang::from_code(""), None);
}

#[test]
fn the_menu_lists_both_languages_english_first() {
    assert_eq!(
        gui::lang::Lang::ALL,
        [gui::lang::Lang::En, gui::lang::Lang::It]
    );
}

#[test]
fn every_language_names_itself_in_the_menu() {
    // The combo shows the language's own name, not a translation of
    // "English" - an Italian sees "Italiano".
    assert_eq!(gui::lang::Lang::En.name(), "English");
    assert_eq!(gui::lang::Lang::It.name(), "Italiano");
}
