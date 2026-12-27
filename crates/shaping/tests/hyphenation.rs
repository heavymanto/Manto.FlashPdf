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

//! L-HYPHENATE (R-47): the divisions of single words, as LibreOffice
//! makes them (`sonda381.py`, `sonda382.py`).

use shaping::HyphenLanguage::{self, AmericanEnglish, BritishEnglish};

fn divided(language: HyphenLanguage, word: &str) -> String {
    let mut places = language.divisions(word);
    places.insert(0, 0);
    places.push(word.len());
    let parts: Vec<&str> = places
        .windows(2)
        .map(|pair| &word[pair[0]..pair[1]])
        .collect();
    parts.join("|")
}

#[test]
fn the_two_languages_divide_their_own_way() {
    assert_eq!(
        divided(BritishEnglish, "Recommendations"),
        "Re|com|mend|a|tions"
    );
    assert_eq!(
        divided(AmericanEnglish, "Recommendations"),
        "Rec|om|men|da|tions"
    );
    assert_eq!(divided(BritishEnglish, "photography"), "pho|to|graphy");
    assert_eq!(divided(AmericanEnglish, "photography"), "pho|tog|ra|phy");
}

#[test]
fn a_listed_word_follows_its_list() {
    assert_eq!(divided(AmericanEnglish, "associates"), "as|so|ciates");
    assert_eq!(divided(AmericanEnglish, "table"), "ta|ble");
}

#[test]
fn digits_and_points_end_a_word_for_the_patterns() {
    assert_eq!(
        divided(BritishEnglish, "recommendations2024"),
        "re|com|mend|a|tions2024"
    );
    let joined = divided(BritishEnglish, "recommendations.international");
    assert_eq!(joined, "re|com|mend|a|tion|s.in|ter|na|tional");
}

#[test]
fn no_word_is_too_strange() {
    for word in [
        "",
        "a",
        "it",
        "....",
        "2024",
        "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}",
    ] {
        assert_eq!(
            BritishEnglish.divisions(word),
            Vec::<usize>::new(),
            "{word}"
        );
    }
    assert!(
        BritishEnglish
            .divisions(&"recommend".repeat(4000))
            .is_empty()
    );
}

#[test]
fn only_english_has_patterns() {
    let read = HyphenLanguage::of_tag;
    assert_eq!(read("en-US"), Some(AmericanEnglish));
    assert_eq!(read("EN"), Some(AmericanEnglish));
    assert_eq!(read("en-GB"), Some(BritishEnglish));
    assert_eq!(read("en-au"), Some(BritishEnglish));
    assert_eq!(read("it-IT"), None);
    assert_eq!(read(""), None);
}
