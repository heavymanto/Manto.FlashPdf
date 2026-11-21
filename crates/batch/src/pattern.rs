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

//! The glob law of the batch (I-09 Q7): a hand-rolled `*`/`?`
//! subset that matches the file name only, case-insensitively (the
//! Windows law), anchored to the whole name. No `glob` crate, no
//! character classes, no alternation - the smallest deterministic
//! vocabulary the product needs.

use crate::BatchError;

/// One compiled name pattern: `*` matches any sequence within the
/// name, `?` exactly one character, everything else matches itself
/// (case-insensitively). The match is anchored: no implicit
/// prefix/suffix star.
#[derive(Debug, Clone)]
pub struct Pattern {
    /// The compiled tokens, lowercased (the match is
    /// case-insensitive).
    tokens: Vec<Token>,
}

#[derive(Debug, Clone)]
enum Token {
    /// A literal run of characters, lowercased.
    Literal(String),
    /// `*`: any sequence, possibly empty.
    Star,
    /// `?`: exactly one character.
    Question,
}

impl Pattern {
    /// Compiles `text`. Rejects the empty pattern and any pattern
    /// containing a path separator (`/` or `\`): the pattern speaks
    /// about one file name, never about a path.
    pub fn new(text: &str) -> Result<Pattern, BatchError> {
        if text.is_empty() {
            return Err(BatchError::InvalidPattern(
                "the pattern is empty".to_string(),
            ));
        }
        if text.contains(['/', '\\']) {
            return Err(BatchError::InvalidPattern(format!(
                "the pattern {text:?} contains a path separator"
            )));
        }

        let lowered = text.to_lowercase();
        let mut tokens = Vec::new();
        let mut literal = String::new();
        for character in lowered.chars() {
            match character {
                '*' => {
                    if !literal.is_empty() {
                        tokens.push(Token::Literal(std::mem::take(&mut literal)));
                    }
                    // Consecutive stars collapse into one.
                    if !matches!(tokens.last(), Some(Token::Star)) {
                        tokens.push(Token::Star);
                    }
                }
                '?' => {
                    if !literal.is_empty() {
                        tokens.push(Token::Literal(std::mem::take(&mut literal)));
                    }
                    tokens.push(Token::Question);
                }
                _ => literal.push(character),
            }
        }
        if !literal.is_empty() {
            tokens.push(Token::Literal(literal));
        }
        Ok(Pattern { tokens })
    }

    /// Whether `name` (a file name, never a path) matches the
    /// pattern, case-insensitively, over the whole name.
    pub fn matches(&self, name: &str) -> bool {
        let chars: Vec<char> = name.to_lowercase().chars().collect();
        match_from(&self.tokens, &chars)
    }
}

/// The recursive matcher: token by token, with star backtracking.
/// File names are short - the plain algorithm reads better than any
/// clever one.
fn match_from(tokens: &[Token], chars: &[char]) -> bool {
    match tokens.first() {
        None => chars.is_empty(),
        Some(Token::Star) => {
            for skip in 0..=chars.len() {
                if match_from(&tokens[1..], &chars[skip..]) {
                    return true;
                }
            }
            false
        }
        Some(Token::Question) => !chars.is_empty() && match_from(&tokens[1..], &chars[1..]),
        Some(Token::Literal(wanted)) => {
            let wanted: Vec<char> = wanted.chars().collect();
            chars.len() >= wanted.len()
                && chars[..wanted.len()] == wanted[..]
                && match_from(&tokens[1..], &chars[wanted.len()..])
        }
    }
}
