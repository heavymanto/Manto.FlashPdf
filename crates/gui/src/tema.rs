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

//! The design tokens of the redesign (UX01, ADR-0019): two themes -
//! Light and Dark - each a set of tokens, with the tint (cool the
//! default, neutral and warm the variants) overriding the grayscale
//! subset of its set. The values come verbatim from the tables of the
//! study of design (`DOC\UX-NEW\REDESIGN_UI.md` §2.1/§2.2); the tests
//! of `tests\tema.rs` pin them by hand, never from here. This module
//! retires the MantoPad port (`gui::temi`, ADR-0014): one palette per
//! theme, mapped onto the egui visuals and registered in the context
//! for the popups.

use eframe::egui::{Color32, Context, CornerRadius, Margin, Shadow, Stroke, Style, Visuals};

/// The identity of a theme: what the title bar will toggle (UX03) and
/// what `settings.txt` remembers as an option - a fresh install
/// carries none and follows the Windows theme (reviser decision,
/// 28 nov 2026).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeId {
    /// The light theme: a toned background with white cards.
    Light,
    /// The dark theme: soft slate gray, not black.
    Dark,
}

impl ThemeId {
    /// Both themes, in menu order.
    pub const ALL: [ThemeId; 2] = [ThemeId::Light, ThemeId::Dark];

    /// Whether the theme is dark: the base the egui controls follow.
    pub fn is_dark(self) -> bool {
        self == ThemeId::Dark
    }

    /// The stable code of `settings.txt`.
    pub fn code(self) -> &'static str {
        match self {
            ThemeId::Light => "light",
            ThemeId::Dark => "dark",
        }
    }

    /// The tolerant parse: unknown values are `None` (the reader then
    /// follows the system). The codes of the retired six-theme shell
    /// MIGRATE instead of failing (§11 of the spec, reviser decision
    /// 28 nov 2026: the removed dark themes become Dark, Minimal and
    /// Light become Light) - a hand edit in Notepad cannot lose the
    /// user's theme.
    pub fn parse(s: &str) -> Option<ThemeId> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" | "minimal" => Some(ThemeId::Light),
            "dark" | "night" | "debian" | "console" => Some(ThemeId::Dark),
            _ => None,
        }
    }
}

/// The tint of a theme (§2): cool is the default, neutral and warm
/// override the grayscale tokens of their set. The extension point of
/// the palette - the selector arrives with the title bar (UX03).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tinta {
    /// The default tint.
    Cool,
    /// The neutral variant.
    Neutral,
    /// The warm variant.
    Warm,
}

impl Tinta {
    /// All the tints, in selector order.
    pub const ALL: [Tinta; 3] = [Tinta::Cool, Tinta::Neutral, Tinta::Warm];

    /// The factory default.
    pub const DEFAULT: Tinta = Tinta::Cool;

    /// The stable code of `settings.txt`.
    pub fn code(self) -> &'static str {
        match self {
            Tinta::Cool => "cool",
            Tinta::Neutral => "neutral",
            Tinta::Warm => "warm",
        }
    }

    /// The tolerant parse: unknown values are `None`.
    pub fn parse(s: &str) -> Option<Tinta> {
        match s.trim().to_ascii_lowercase().as_str() {
            "cool" => Some(Tinta::Cool),
            "neutral" => Some(Tinta::Neutral),
            "warm" => Some(Tinta::Warm),
            _ => None,
        }
    }
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The token set of one (theme, tint): every color the surface paints
/// with, by name - never a scattered literal (§2 of the spec).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    /// The window background (toned, never white in Light).
    pub bg: Color32,
    /// The title bar and the bottom bar.
    pub chrome: Color32,
    /// The panels and the cards.
    pub card: Color32,
    /// The input fields and the table headers.
    pub field: Color32,
    /// The borders of cards and fields.
    pub border: Color32,
    /// The border of secondary buttons and the dashed drop zone.
    pub strong: Color32,
    /// The row separators.
    pub soft: Color32,
    /// The main text.
    pub text: Color32,
    /// The secondary text, the labels.
    pub muted: Color32,
    /// The placeholders, the "—", the disabled text.
    pub faint: Color32,
    /// The primary buttons, the selections, the progress.
    pub accent: Color32,
    /// The text over accent.
    pub on_accent: Color32,
    /// The background of a selected option, the completed step
    /// circles (an alpha in Dark).
    pub accent_soft: Color32,
    /// The Done state.
    pub ok: Color32,
    /// The Fallback state.
    pub warn: Color32,
    /// The background of fallback rows (an alpha in Dark).
    pub warn_soft: Color32,
    /// The "Clear and convert" button only.
    pub danger: Color32,
    /// The track of the progress bars.
    pub track: Color32,
    /// The card shadow: Light only (`0 1px 2px rgba(20,30,50,0.07)`),
    /// never in Dark.
    pub shadow: Option<Shadow>,
}

impl Token {
    /// The token set of a (theme, tint): the cool table of the theme,
    /// with the grayscale subset overridden by the tint when it is
    /// not the default one.
    pub fn di(tema: ThemeId, tinta: Tinta) -> Token {
        let mut t = match tema {
            ThemeId::Light => Token {
                bg: rgb([0xE3, 0xE7, 0xED]),
                chrome: rgb([0xED, 0xF0, 0xF4]),
                card: rgb([0xFF, 0xFF, 0xFF]),
                field: rgb([0xF1, 0xF3, 0xF7]),
                border: rgb([0xD2, 0xD8, 0xE1]),
                strong: rgb([0xB9, 0xC1, 0xCE]),
                soft: rgb([0xE6, 0xE9, 0xEF]),
                text: rgb([0x16, 0x1A, 0x21]),
                muted: rgb([0x4F, 0x57, 0x66]),
                faint: rgb([0x68, 0x70, 0x80]),
                accent: rgb([0x2B, 0x4F, 0xD6]),
                on_accent: rgb([0xFF, 0xFF, 0xFF]),
                accent_soft: rgb([0xEB, 0xEF, 0xFD]),
                ok: rgb([0x15, 0x7A, 0x3B]),
                warn: rgb([0xA6, 0x4B, 0x07]),
                warn_soft: rgb([0xFF, 0xF7, 0xE8]),
                danger: rgb([0xB4, 0x23, 0x18]),
                track: rgb([0xDC, 0xE1, 0xE9]),
                shadow: Some(Shadow {
                    offset: [0, 1],
                    blur: 2,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(20, 30, 50, 18),
                }),
            },
            ThemeId::Dark => Token {
                bg: rgb([0x26, 0x2B, 0x33]),
                chrome: rgb([0x2C, 0x31, 0x3A]),
                card: rgb([0x31, 0x37, 0x41]),
                field: rgb([0x2A, 0x2F, 0x37]),
                border: rgb([0x43, 0x4A, 0x57]),
                strong: rgb([0x56, 0x60, 0x70]),
                soft: rgb([0x3A, 0x40, 0x4B]),
                text: rgb([0xEC, 0xEF, 0xF4]),
                muted: rgb([0xAE, 0xB5, 0xC2]),
                faint: rgb([0x8E, 0x97, 0xA5]),
                accent: rgb([0x8E, 0xA6, 0xFF]),
                on_accent: rgb([0x12, 0x1A, 0x3A]),
                accent_soft: Color32::from_rgba_unmultiplied(0x8E, 0xA6, 0xFF, 36),
                ok: rgb([0x6B, 0xDE, 0x96]),
                warn: rgb([0xF2, 0xC2, 0x5B]),
                warn_soft: Color32::from_rgba_unmultiplied(0xF2, 0xC2, 0x5B, 20),
                danger: rgb([0xC9, 0x35, 0x3A]),
                track: rgb([0x3E, 0x45, 0x50]),
                shadow: None,
            },
        };
        // The tint overrides the grayscale subset (§2.1/§2.2 tables);
        // the state colors and the shadow stay the cool ones.
        #[rustfmt::skip]
        let (bg, chrome, card, field, border, strong, soft, text, muted, faint, track) =
            match (tema, tinta) {
                (ThemeId::Light, Tinta::Neutral) => (
                    [0xE6, 0xE6, 0xE3], [0xEF, 0xEF, 0xED], [0xFF, 0xFF, 0xFF], [0xF3, 0xF3, 0xF1],
                    [0xD5, 0xD5, 0xD0], [0xBD, 0xBD, 0xB7], [0xE8, 0xE8, 0xE5], [0x1A, 0x1A, 0x19],
                    [0x53, 0x53, 0x4E], [0x6A, 0x6A, 0x64], [0xDE, 0xDE, 0xDA],
                ),
                (ThemeId::Light, Tinta::Warm) => (
                    [0xE9, 0xE3, 0xD9], [0xF2, 0xED, 0xE5], [0xFF, 0xFD, 0xF9], [0xF6, 0xF1, 0xE9],
                    [0xD9, 0xD0, 0xC1], [0xC4, 0xB9, 0xA6], [0xED, 0xE6, 0xDA], [0x1E, 0x1B, 0x16],
                    [0x58, 0x51, 0x45], [0x6D, 0x65, 0x58], [0xE1, 0xD9, 0xCB],
                ),
                (ThemeId::Dark, Tinta::Neutral) => (
                    [0x29, 0x29, 0x2C], [0x2F, 0x2F, 0x33], [0x35, 0x35, 0x39], [0x2C, 0x2C, 0x30],
                    [0x48, 0x48, 0x4E], [0x5A, 0x5A, 0x61], [0x3E, 0x3E, 0x43], [0xEE, 0xEE, 0xF0],
                    [0xB1, 0xB1, 0xB7], [0x92, 0x92, 0x98], [0x42, 0x42, 0x47],
                ),
                (ThemeId::Dark, Tinta::Warm) => (
                    [0x2B, 0x28, 0x25], [0x32, 0x2E, 0x2B], [0x38, 0x34, 0x30], [0x2F, 0x2B, 0x28],
                    [0x4D, 0x47, 0x42], [0x61, 0x5A, 0x53], [0x43, 0x3E, 0x39], [0xF1, 0xEC, 0xE5],
                    [0xB8, 0xB0, 0xA5], [0x99, 0x91, 0x86], [0x47, 0x42, 0x3C],
                ),
                _ => return t,
            };
        t.bg = rgb(bg);
        t.chrome = rgb(chrome);
        t.card = rgb(card);
        t.field = rgb(field);
        t.border = rgb(border);
        t.strong = rgb(strong);
        t.soft = rgb(soft);
        t.text = rgb(text);
        t.muted = rgb(muted);
        t.faint = rgb(faint);
        t.track = rgb(track);
        t
    }

    /// Whether the set is light: the egui `dark_mode` flag follows
    /// the tokens, not the enum (a tint can only shuffle grays, but
    /// the law reads what is painted).
    pub fn is_light(&self) -> bool {
        let c = self.bg;
        0.299_f32 * f32::from(c.r()) + 0.587_f32 * f32::from(c.g()) + 0.114_f32 * f32::from(c.b())
            > 128.0_f32
    }
}

/// The egui `Style` of a token set: the panels wear `bg`, the
/// windows (the popups) wear `card` with a `border` stroke and the
/// Light shadow, the selections wear the soft accent, the plain text
/// `text`, the labels `muted`, the fields `field`, the hyperlinks
/// `accent`. The frame-less widgets keep the TEXT color on hover
/// (the T15v law, here by construction: only the filled widgets
/// paint the accent reversal). The SPACING lives here too (the
/// mockup-fidelity skill §2): the caller must `set_style` the WHOLE
/// thing - `set_visuals` would throw the breathing away (the bug the
/// user's review caught: everything looked like before).
pub fn stile(t: &Token) -> Style {
    let mut stile = Style {
        visuals: if t.is_light() {
            Visuals::light()
        } else {
            Visuals::dark()
        },
        ..Style::default()
    };
    let v = &mut stile.visuals;
    v.dark_mode = !t.is_light();
    v.override_text_color = Some(t.text);
    v.panel_fill = t.bg;
    v.window_fill = t.card;
    v.window_stroke = Stroke::new(1.0_f32, t.border);
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(10);
    v.extreme_bg_color = t.field;
    v.faint_bg_color = t.field;
    v.hyperlink_color = t.accent;
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = Stroke::new(1.0_f32, t.accent);
    if let Some(ombra) = t.shadow {
        v.window_shadow = ombra;
        v.popup_shadow = ombra;
    } else {
        v.window_shadow = Shadow {
            offset: [0, 1],
            blur: 2,
            spread: 0,
            color: Color32::from_black_alpha(18),
        };
        v.popup_shadow = Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(36),
        };
    }
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = t.bg;
    w.noninteractive.weak_bg_fill = t.bg;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.soft);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.muted);
    w.inactive.bg_fill = t.card;
    w.inactive.weak_bg_fill = t.card;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, t.border);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, t.text);
    w.inactive.corner_radius = CornerRadius::same(8);
    w.hovered.bg_fill = t.field;
    w.hovered.weak_bg_fill = t.field;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, t.strong);
    w.hovered.fg_stroke = Stroke::new(1.0_f32, t.text);
    w.hovered.corner_radius = CornerRadius::same(8);
    w.active.bg_fill = t.soft;
    w.active.weak_bg_fill = t.soft;
    w.active.bg_stroke = Stroke::new(1.0_f32, t.strong);
    w.active.fg_stroke = Stroke::new(1.0_f32, t.text);
    w.active.corner_radius = CornerRadius::same(8);
    w.open.bg_fill = t.soft;
    w.open.weak_bg_fill = t.soft;
    w.open.fg_stroke = Stroke::new(1.0_f32, t.text);
    w.open.corner_radius = CornerRadius::same(8);
    for parte in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        parte.expansion = 0.0;
    }
    // The breathing of the surface (the mockup-fidelity skill §2):
    // egui's defaults (item_spacing 8x3, button_padding 4x1) read
    // like a debug tool - the mockups live on 12-24 pt of air.
    let sp = &mut stile.spacing;
    sp.item_spacing = eframe::egui::vec2(12.0, 12.0);
    sp.button_padding = eframe::egui::vec2(14.0, 8.0);
    sp.interact_size = eframe::egui::vec2(36.0, 36.0);
    sp.icon_width = 16.0;
    sp.icon_spacing = 8.0;
    sp.window_margin = Margin::same(20);
    stile
}

/// Remembers the token set of the pass in the context: the popups
/// read it with [`corrente`] without receiving it from their caller
/// (the retired `stile::registra` law, ported to the tokens).
pub fn registra(ctx: &Context, t: &Token) {
    ctx.data_mut(|d| d.insert_temp(eframe::egui::Id::new("mcp_token"), *t));
}

/// The token set registered in this pass (the cool Light set when
/// nobody registered one - the same safe default the retired
/// `stile::corrente` carried).
pub fn corrente(ctx: &Context) -> Token {
    ctx.data(|d| d.get_temp(eframe::egui::Id::new("mcp_token")))
        .unwrap_or_else(|| Token::di(ThemeId::Light, Tinta::Cool))
}
