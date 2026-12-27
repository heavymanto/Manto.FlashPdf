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

//! L-HYPHENATE (R-47): where an English word may be divided, after the
//! patterns of hyph-utf8 (ADR-0023) read with the method F. M. Liang
//! published in 1983: every pattern found in the word votes on the places
//! it covers, the highest vote wins and an odd one allows the division.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The letters a division leaves at least on either side.
const LEFT_LETTERS: usize = 2;
const RIGHT_LETTERS: usize = 3;

/// The longest word looked up; a longer run of letters is no word.
const LONGEST_WORD: usize = 128;

/// The languages with patterns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HyphenLanguage {
    BritishEnglish,
    AmericanEnglish,
}

impl HyphenLanguage {
    /// The patterns a `w:lang` value reads: the American ones for `en-US`
    /// and a bare `en`, the British ones for any other English.
    pub fn of_tag(tag: &str) -> Option<Self> {
        let tag = tag.trim().to_ascii_lowercase();
        match tag.as_str() {
            "en" | "en-us" => Some(Self::AmericanEnglish),
            _ => tag.starts_with("en-").then_some(Self::BritishEnglish),
        }
    }

    fn patterns(self) -> &'static Patterns {
        static BRITISH: OnceLock<Patterns> = OnceLock::new();
        static AMERICAN: OnceLock<Patterns> = OnceLock::new();
        match self {
            Self::BritishEnglish => {
                BRITISH.get_or_init(|| Patterns::read(include_str!("../data/hyph/hyph-en-gb.tex")))
            }
            Self::AmericanEnglish => {
                AMERICAN.get_or_init(|| Patterns::read(include_str!("../data/hyph/hyph-en-us.tex")))
            }
        }
    }

    /// The places a word may be divided at, as byte offsets in order.
    /// Whatever is no letter counts as an end of word for the patterns.
    pub fn divisions(self, word: &str) -> Vec<usize> {
        let starts: Vec<usize> = word.char_indices().map(|(at, _)| at).collect();
        let count = starts.len();
        if !(LEFT_LETTERS + RIGHT_LETTERS..=LONGEST_WORD).contains(&count) {
            return Vec::new();
        }
        // What closes the word behind its last letter does not count.
        let letters = word.trim_end_matches(|character: char| !character.is_alphabetic());
        let letters = letters.chars().count();
        if letters < LEFT_LETTERS + RIGHT_LETTERS {
            return Vec::new();
        }
        let allowed = LEFT_LETTERS..=letters - RIGHT_LETTERS;
        let patterns = self.patterns();
        if let Some(places) = patterns.exceptions.get(&word.to_ascii_lowercase()) {
            let kept = places.iter().filter(|place| allowed.contains(place));
            return kept.copied().collect();
        }
        let mut framed = String::from(".");
        // The byte every character of the frame starts at, and the end.
        let mut bounds = vec![0];
        for character in word.chars().chain(['.']) {
            bounds.push(framed.len());
            framed.push(match character.is_alphabetic() {
                true => character.to_ascii_lowercase(),
                false => '.',
            });
        }
        bounds.push(framed.len());
        let mut votes = vec![0_u8; bounds.len()];
        for start in 0..bounds.len() - 1 {
            let last = (bounds.len() - 1).min(start + patterns.longest);
            for end in start + 1..=last {
                if let Some(found) = patterns.votes.get(&framed[bounds[start]..bounds[end]]) {
                    for (vote, &given) in votes[start..].iter_mut().zip(found) {
                        *vote = (*vote).max(given);
                    }
                }
            }
        }
        // The frame's dot shifts every place by one.
        allowed
            .filter(|place| votes[place + 1] % 2 == 1)
            .map(|place| starts[place])
            .collect()
    }
}

/// The words of a text, with the byte each starts at: letters, digits and
/// underscores, and the points and apostrophes between two of them.
pub(crate) fn words(text: &str) -> Vec<(usize, &str)> {
    let inner = |character: char| character.is_alphanumeric() || character == '_';
    let mut found = Vec::new();
    let mut open: Option<usize> = None;
    let mut before = false;
    let mut characters = text.char_indices().peekable();
    while let Some((at, character)) = characters.next() {
        let joins = matches!(character, '.' | '\'' | '\u{2019}')
            && before
            && characters.peek().is_some_and(|&(_, next)| inner(next));
        before = inner(character);
        if before || joins {
            open.get_or_insert(at);
        } else if let Some(start) = open.take() {
            found.push((start, &text[start..at]));
        }
    }
    if let Some(start) = open {
        found.push((start, &text[start..]));
    }
    found
}

/// Whether the text between two spaces is an address of the web or of the
/// mail, which stays whole.
pub(crate) fn is_address(text: &str) -> bool {
    let text = text.trim_start_matches(|character: char| !character.is_alphanumeric());
    let named = |(name, host): (&str, &str)| {
        name.ends_with(char::is_alphanumeric) && host.starts_with(char::is_alphanumeric)
    };
    text.contains("://")
        || text
            .get(..4)
            .is_some_and(|head| head.eq_ignore_ascii_case("www."))
        || text.split_once('@').is_some_and(named)
}

/// The patterns of one language.
struct Patterns {
    /// The letters of a pattern and its votes, one before every letter and
    /// one behind the last.
    votes: HashMap<String, Vec<u8>>,
    /// The words with divisions of their own.
    exceptions: HashMap<String, Vec<usize>>,
    /// The letters of the longest pattern.
    longest: usize,
}

impl Patterns {
    /// Reads the `\patterns` and `\hyphenation` lists of a TeX file.
    fn read(source: &str) -> Self {
        let plain: String = source
            .lines()
            .map(|line| line.split('%').next().unwrap_or(""))
            .fold(String::new(), |all, line| all + line + "\n");
        let list = |name: &str| {
            let (_, rest) = plain.split_once(name)?;
            Some(rest.split_once('}')?.0)
        };
        let mut votes = HashMap::new();
        for pattern in list("\\patterns{").unwrap_or("").split_whitespace() {
            let mut letters = String::new();
            let mut given = vec![0_u8];
            for character in pattern.chars() {
                match character.to_digit(10) {
                    Some(digit) => {
                        if let Some(last) = given.last_mut() {
                            *last = digit as u8;
                        }
                    }
                    None => {
                        letters.push(character);
                        given.push(0);
                    }
                }
            }
            votes.insert(letters, given);
        }
        let mut exceptions = HashMap::new();
        for word in list("\\hyphenation{").unwrap_or("").split_whitespace() {
            let mut places = Vec::new();
            let mut letters = String::new();
            for part in word.split('-') {
                if !letters.is_empty() {
                    places.push(letters.len());
                }
                letters.push_str(part);
            }
            exceptions.insert(letters, places);
        }
        let longest = votes.keys().map(String::len).max().unwrap_or(0);
        Self {
            votes,
            exceptions,
            longest,
        }
    }
}

/// What the document asks of the division of its words (I-05 amendment).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hyphenation {
    /// The room a line must have left, more than this, to take a part of
    /// the next word, in pt.
    pub zone_pt: f64,
    /// The most divided lines in a row; `None` for no limit.
    pub limit: Option<u32>,
    /// Whether a word all in capitals may be divided.
    pub capitals: bool,
}

/// The hyphen of a run that divides its words.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HyphenMark {
    pub language: HyphenLanguage,
    /// The glyph of `-` in the face of the run.
    pub glyph: u32,
    pub advance_pt: f64,
    pub advance_units: i32,
}

/// A place a line may end in the middle of a word.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Division {
    /// The glyph that opens the next line.
    pub(crate) glyph: usize,
    /// The glyph that opens the text between two spaces around it.
    pub(crate) stretch: usize,
    /// The glyph that opens its word.
    pub(crate) word: usize,
    pub(crate) mark: HyphenMark,
}

/// The divisions of a paragraph.
#[derive(Debug, Clone)]
pub(crate) struct Divisions {
    pub(crate) rule: Hyphenation,
    /// The glyphs that open the words, divided or not, in order.
    pub(crate) words: Vec<usize>,
    /// In the order of the text.
    pub(crate) places: Vec<Division>,
}
