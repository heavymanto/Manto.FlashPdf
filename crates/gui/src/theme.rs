// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The themes of the shell (T15j, series verbale
//! `TMP\t15i\passo0\verbale-serie.md`). Reviser decision, 19 nov 2026:
//! a **semi-dark** theme - the controls that can take a background
//! (`background_color`: Label, RadioButton, CheckBox, TextInput,
//! ListView, RichLabel - verified on the nwg 1.0.13 source) go dark
//! with light text; the window, the buttons, the frames and the title
//! bar stay with the system. The technique is recycled from
//! Manto.RustPad (`mrp-tui\src\theme.rs`): the theme is an enum, the
//! code is what `settings.txt` stores.

/// A theme of the shell. The variant order is the combo order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeId {
    /// Light: today's look, not a pixel moves.
    Light,
    /// Dark: the semi-dark surfaces of the ratified decision.
    Dark,
}

impl ThemeId {
    /// Both themes, in combo order.
    pub const ALL: [ThemeId; 2] = [ThemeId::Light, ThemeId::Dark];

    /// The default: light, the look the reviser has been reviewing
    /// since T15d.
    pub const DEFAULT: ThemeId = ThemeId::Light;

    /// The stable code - what `settings.txt` carries.
    pub fn code(self) -> &'static str {
        match self {
            ThemeId::Light => "light",
            ThemeId::Dark => "dark",
        }
    }

    /// The tolerant parse for `settings.txt`: an unknown code is
    /// `None` and the caller falls back to the default.
    pub fn from_code(code: &str) -> Option<ThemeId> {
        ThemeId::ALL.into_iter().find(|theme| theme.code() == code)
    }

    /// True for the dark theme.
    pub fn is_dark(self) -> bool {
        matches!(self, ThemeId::Dark)
    }

    /// The palette of the theme.
    pub fn palette(self) -> Palette {
        match self {
            ThemeId::Light => Palette::LIGHT,
            ThemeId::Dark => Palette::DARK,
        }
    }
}

/// The colors a theme decides. Every field is the `[u8; 3]` that
/// `background_color` and the rich-label markup want - no conversion
/// at the call site (T15l wires these to the controls).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// The background of the colorable controls.
    pub surface: [u8; 3],
    /// The text that sits on the surface.
    pub text: [u8; 3],
    /// The status line when everything went well.
    pub status_ok: [u8; 3],
    /// The status line of a run with errors.
    pub status_failed: [u8; 3],
    /// The status line when the filter is stale.
    pub status_stale: [u8; 3],
}

impl Palette {
    /// Today's look, exactly: the status colors are the ones `texts`
    /// has declared since T15d, pinned by a test.
    pub const LIGHT: Palette = Palette {
        surface: [255, 255, 255],
        text: [0, 0, 0],
        status_ok: crate::texts::COLOR_OK,
        status_failed: crate::texts::COLOR_FAILED,
        status_stale: crate::texts::COLOR_STALE,
    };

    /// The semi-dark surfaces of the ratified decision: a calm dark
    /// gray, white text, and the status colors lifted to stay
    /// readable on it.
    pub const DARK: Palette = Palette {
        surface: [45, 45, 48],
        text: [240, 240, 240],
        status_ok: [96, 211, 148],
        status_failed: [240, 105, 97],
        status_stale: [240, 178, 90],
    };

    /// The color of the status line for the state the core decides
    /// (T15l): the light theme keeps today's colors (not a pixel
    /// moves), the dark one lifts them onto its surface.
    pub fn status_color(&self, state: crate::core::StatusState) -> [u8; 3] {
        match state {
            crate::core::StatusState::Ok => self.status_ok,
            crate::core::StatusState::Stale => self.status_stale,
            crate::core::StatusState::Failed => self.status_failed,
        }
    }
}
