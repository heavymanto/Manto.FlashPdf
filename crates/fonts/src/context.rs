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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The per-document font context (G3 L-FONTTABLE (b), I-04/R-10
//! §4.3 amendment, 12 Dec 2026, verbale `TMP\g3\wt-fonttable\
//! verbale.md` §3): the document-side half of the structural law -
//! the fontTable voices, the families reached through the theme and
//! the style-chain inheritance of the auto/no-entry voices. The
//! engine builds it once per document (model + styles) and installs
//! it on the COMPOSITION THREAD for the whole compose: every
//! `store.select` the walk performs consults it without a signature
//! change (the composition runs on the dedicated L-BIGSTACK
//! thread, so the thread-local is per-document by construction and
//! the rayon batch stays race-free; the guard clears it on drop,
//! panic included).
//!
//! The context is PER-FAMILY by design: the engine's font table
//! memoizes by `(family, bold, italic)`, so a family rendered
//! differently per request path (theme vs direct) is inexpressible
//! one document at a time anyway - the aggregation is exactly as
//! expressive as the architecture allows (a declared
//! approximation: on a mixed document the theme path wins).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::index::fold;

/// The fontTable class of a family as the substitution reads it
/// (the verbale's M1 matrix). `Auto` is deliberately absent: an
/// auto voice behaves exactly like no voice (the class comes from
/// the style chain), so the engine maps the model's `Auto` to
/// `None` when it builds the context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontClass {
    Swiss,
    Roman,
    Modern,
    Script,
    Decorative,
}

/// The pitch of a fontTable voice: only `Fixed` on a swiss class
/// changes the mapping (the mono posture, Consolas on the bench).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontPitchKind {
    Default,
    Fixed,
    Variable,
}

/// The document-side font context: the voices of
/// `word/fontTable.xml`, the theme-reached families and the
/// chain-literal map of the auto/no-entry voices.
#[derive(Debug, Clone, Default)]
pub struct DocumentFontContext {
    /// Folded family name → its voice (class, pitch).
    voices: HashMap<String, (Option<FontClass>, Option<FontPitchKind>)>,
    /// The folded families a theme reference reaches (the theme's
    /// latin slots, when the document uses theme references at
    /// all): the bypass set of the law.
    theme_families: HashSet<String>,
    /// Folded family name → the chain literal its class inherits
    /// from (`None` = the walk found no literal: a theme-only
    /// chain, P3). Absent keys never consulted the chain.
    chain_fonts: HashMap<String, Option<String>>,
}

impl DocumentFontContext {
    /// Build the context from the engine's walk: the voices (one
    /// per fontTable declaration), the theme-reached families and
    /// the per-family chain literals.
    pub fn new(
        voices: Vec<(String, Option<FontClass>, Option<FontPitchKind>)>,
        theme_families: Vec<String>,
        chain_fonts: Vec<(String, Option<String>)>,
    ) -> Self {
        Self {
            voices: voices
                .into_iter()
                .map(|(name, class, pitch)| (fold(&name), (class, pitch)))
                .collect(),
            theme_families: theme_families.into_iter().map(|name| fold(&name)).collect(),
            chain_fonts: chain_fonts
                .into_iter()
                .map(|(name, literal)| (fold(&name), literal))
                .collect(),
        }
    }

    /// The class of a family's own voice, when it declares a
    /// usable one (auto and unknown read as absent - the chain
    /// speaks instead).
    pub(crate) fn voice_class(&self, family: &str) -> Option<FontClass> {
        self.voices.get(&fold(family)).and_then(|(class, _)| *class)
    }

    /// The pitch of a family's own voice.
    pub(crate) fn voice_pitch(&self, family: &str) -> Option<FontPitchKind> {
        self.voices.get(&fold(family)).and_then(|(_, pitch)| *pitch)
    }

    /// The chain literal a family's class inherits from: the walk
    /// answer for its request points, `None` when the family never
    /// consulted the chain or the chain holds no literal.
    pub(crate) fn chain_font(&self, family: &str) -> Option<&str> {
        match self.chain_fonts.get(&fold(family)) {
            Some(Some(literal)) => Some(literal.as_str()),
            _ => None,
        }
    }

    /// Whether the family is reached through the theme (the bypass
    /// set).
    pub(crate) fn is_theme(&self, family: &str) -> bool {
        self.theme_families.contains(&fold(family))
    }
}

thread_local! {
    /// The installed context of the composition running on THIS
    /// thread: one document at a time (the composition thread is
    /// per-document, L-BIGSTACK), `None` between composes and on
    /// every direct store consumer.
    static DOCUMENT_CONTEXT: RefCell<Option<Arc<DocumentFontContext>>> = const { RefCell::new(None) };
}

/// Installs the context on the current thread for the guard's
/// lifetime: the engine calls this once per composition, around
/// the whole walk.
pub fn set_document_context(context: DocumentFontContext) -> ContextGuard {
    let context = Arc::new(context);
    DOCUMENT_CONTEXT.with_borrow_mut(|slot| *slot = Some(context));
    ContextGuard { _private: () }
}

/// The RAII owner of an installed context: dropping it clears the
/// thread (a nested install would be lost on the inner drop -
/// the engine never nests).
pub struct ContextGuard {
    _private: (),
}

impl Drop for ContextGuard {
    fn drop(&mut self) {
        DOCUMENT_CONTEXT.with_borrow_mut(|slot| *slot = None);
    }
}

/// The context of the composition running on this thread, when one
/// is.
pub(crate) fn current() -> Option<Arc<DocumentFontContext>> {
    DOCUMENT_CONTEXT.with_borrow(|slot| slot.clone())
}
