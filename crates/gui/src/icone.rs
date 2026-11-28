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

//! The icon buttons (T15-icone, reviser request 20 nov 2026): the
//! glyphs of the doors when the window wears icons instead of
//! written labels. The glyphs speak a DEDICATED egui family that
//! carries only the `emoji-icon-font` already bundled in the tree
//! (eframe `default_fonts` feature, MIT): no fallback race - in the
//! default Proportional chain NotoEmoji would win every natural
//! emoji codepoint and paint an outline emoji instead of the solid
//! icon (passo 0, `TMP\t15-icone\passo0\sonda-glyphs.txt`). Zero new
//! crates: the font bytes are already registered, the family only
//! points at them.

//! (`emoji-icon-font` already bundled, MIT). The family registration
//! itself lives in `crate::fonti` since UX01.

/// The name of the dedicated family of the icon buttons.
pub const FAMIGLIA: &str = "icone";

/// The glyph of the "add documents" door (the inbox tray).
pub const ADD_FILES: &str = "\u{1F4E5}";

/// The glyph of the "add folder" door (the closed folder).
pub const ADD_FOLDER: &str = "\u{1F5C0}";

/// The glyph of the "refresh" door (the circular arrows).
pub const REFRESH: &str = "\u{1F503}";

/// The glyph of the "settings" door (the gear).
pub const SETTINGS: &str = "\u{2699}";

/// The glyph of the "choose output" door (the open folder).
pub const CHOOSE_OUTPUT: &str = "\u{1F5C1}";

/// The glyph of the "open output" door (the outbox tray).
pub const OPEN_OUTPUT: &str = "\u{1F4E4}";

/// The glyph of the CONVERTI door (the lightning bolt): the door of
/// the window keeps its word BESIDE the bolt (T15-icone-ter, reviser
/// 20 nov 2026 - and UX01 makes it the design: the button style
/// setting is gone, the door always wears both).
pub const CONVERTI: &str = "\u{26A1}";

/// The glyphs of the title bar (UX03, §3). The theme toggle speaks
/// the OPPOSITE of what is worn - the sun offers the dark theme to a
/// light window, the crescent moon offers the light one - and both
/// are emoji, so they speak the icon family. The window commands are
/// plain typography (they speak the default family).
pub const SOLE: &str = "\u{2600}";
/// The crescent moon: the dark window is offered to a light one.
pub const LUNA: &str = "\u{1F319}";
/// The en dash of the minimize button.
pub const MINIMIZZA: &str = "\u{2013}";
/// The empty square of the maximize button.
pub const MASSIMIZZA: &str = "\u{25A1}";
/// The multiplication cross of the close button.
pub const CHIUDI: &str = "\u{00D7}";
/// The waste bin: the Recycle Bin speaks in the clear-destination
/// modal (UX06, section 8.2).
pub const CESTINO: &str = "\u{1F5D1}";
/// The body of an icon button: "icone un po' grandi" (reviser Q3) -
/// bigger than the 12.5 body of the surface, as big as the CONVERTI
/// door (`FONTE_CONVERTI`).
pub const CORPO: f32 = 18.0;

// The font definitions of the window (the icon family included) live
// in `crate::fonti` since UX01: Inter and JetBrains Mono joined the
// party (ADR-0019), and one door owns them all.
