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

//! UX01 RED: the design tokens of the redesign (REDESIGN_UI.md §2,
//! study of design `DOC\UX-NEW`). Only two themes remain - Light and
//! Dark (§1: Night, Debian, Console and Minimal are ELIMINATED with
//! the code that defines them); each theme is a token set, and the
//! tint (cool the default, neutral and warm the variants) overrides
//! the grayscale subset of its set (§2.1/§2.2). The expected values
//! are written BY HAND from the spec tables - never read from the
//! code under test (the ARCH pattern of the retired `tests\temi.rs`).
//! RED: `gui::tema` does not exist yet (E0432) - the six-theme
//! `gui::temi` of ADR-0014 is still the theme of record.

use eframe::egui::{Color32, Context, Shadow};

use gui::tema::{self, ThemeId, Tinta, Token};

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The full token set of one (theme, tint), hand-written from the
/// tables of REDESIGN_UI.md §2.1 (Light) and §2.2 (Dark). Built by
/// function, not const: `Color32::from_rgba_unmultiplied` is not a
/// const fn (the Dark soft tokens carry an alpha).
struct Atteso {
    bg: [u8; 3],
    chrome: [u8; 3],
    card: [u8; 3],
    field: [u8; 3],
    border: [u8; 3],
    strong: [u8; 3],
    soft: [u8; 3],
    text: [u8; 3],
    muted: [u8; 3],
    faint: [u8; 3],
    accent: [u8; 3],
    on_accent: [u8; 3],
    accent_soft: Color32,
    ok: [u8; 3],
    warn: [u8; 3],
    warn_soft: Color32,
    danger: [u8; 3],
    track: [u8; 3],
}

/// Light, cool tint (§2.1 - the default of the light theme).
fn light_cool() -> Atteso {
    Atteso {
        bg: [0xE3, 0xE7, 0xED],
        chrome: [0xED, 0xF0, 0xF4],
        card: [0xFF, 0xFF, 0xFF],
        field: [0xF1, 0xF3, 0xF7],
        border: [0xD2, 0xD8, 0xE1],
        strong: [0xB9, 0xC1, 0xCE],
        soft: [0xE6, 0xE9, 0xEF],
        text: [0x16, 0x1A, 0x21],
        muted: [0x4F, 0x57, 0x66],
        faint: [0x68, 0x70, 0x80],
        accent: [0x2B, 0x4F, 0xD6],
        on_accent: [0xFF, 0xFF, 0xFF],
        accent_soft: Color32::from_rgb(0xEB, 0xEF, 0xFD),
        ok: [0x15, 0x7A, 0x3B],
        warn: [0xA6, 0x4B, 0x07],
        warn_soft: Color32::from_rgb(0xFF, 0xF7, 0xE8),
        danger: [0xB4, 0x23, 0x18],
        track: [0xDC, 0xE1, 0xE9],
    }
}

/// Dark, cool tint (§2.2 - the default of the dark theme): soft
/// slate gray, reduced contrast between levels, desaturated states.
/// `accentSoft` and `warnSoft` carry an alpha (rgba 0.14 / 0.08).
fn dark_cool() -> Atteso {
    Atteso {
        bg: [0x26, 0x2B, 0x33],
        chrome: [0x2C, 0x31, 0x3A],
        card: [0x31, 0x37, 0x41],
        field: [0x2A, 0x2F, 0x37],
        border: [0x43, 0x4A, 0x57],
        strong: [0x56, 0x60, 0x70],
        soft: [0x3A, 0x40, 0x4B],
        text: [0xEC, 0xEF, 0xF4],
        muted: [0xAE, 0xB5, 0xC2],
        faint: [0x8E, 0x97, 0xA5],
        accent: [0x8E, 0xA6, 0xFF],
        on_accent: [0x12, 0x1A, 0x3A],
        accent_soft: Color32::from_rgba_unmultiplied(0x8E, 0xA6, 0xFF, 36),
        ok: [0x6B, 0xDE, 0x96],
        warn: [0xF2, 0xC2, 0x5B],
        warn_soft: Color32::from_rgba_unmultiplied(0xF2, 0xC2, 0x5B, 20),
        danger: [0xC9, 0x35, 0x3A],
        track: [0x3E, 0x45, 0x50],
    }
}

/// One full comparison of a built token set against its table.
fn confronta(tema: ThemeId, tinta: Tinta, a: &Atteso) -> Token {
    let t = Token::di(tema, tinta);
    let lbl = format!("{tema:?}+{tinta:?}");
    assert_eq!(t.bg, rgb(a.bg), "{lbl} bg");
    assert_eq!(t.chrome, rgb(a.chrome), "{lbl} chrome");
    assert_eq!(t.card, rgb(a.card), "{lbl} card");
    assert_eq!(t.field, rgb(a.field), "{lbl} field");
    assert_eq!(t.border, rgb(a.border), "{lbl} border");
    assert_eq!(t.strong, rgb(a.strong), "{lbl} strong");
    assert_eq!(t.soft, rgb(a.soft), "{lbl} soft");
    assert_eq!(t.text, rgb(a.text), "{lbl} text");
    assert_eq!(t.muted, rgb(a.muted), "{lbl} muted");
    assert_eq!(t.faint, rgb(a.faint), "{lbl} faint");
    assert_eq!(t.accent, rgb(a.accent), "{lbl} accent");
    assert_eq!(t.on_accent, rgb(a.on_accent), "{lbl} on_accent");
    assert_eq!(t.accent_soft, a.accent_soft, "{lbl} accent_soft");
    assert_eq!(t.ok, rgb(a.ok), "{lbl} ok");
    assert_eq!(t.warn, rgb(a.warn), "{lbl} warn");
    assert_eq!(t.warn_soft, a.warn_soft, "{lbl} warn_soft");
    assert_eq!(t.danger, rgb(a.danger), "{lbl} danger");
    assert_eq!(t.track, rgb(a.track), "{lbl} track");
    t
}

#[test]
fn only_two_themes_remain_with_codes_and_legacy_migration() {
    // §1: only Light and Dark survive the redesign, in this order.
    assert_eq!(ThemeId::ALL, [ThemeId::Light, ThemeId::Dark]);
    assert!(!ThemeId::Light.is_dark());
    assert!(ThemeId::Dark.is_dark());
    // The stable codes of settings.txt.
    assert_eq!(ThemeId::Light.code(), "light");
    assert_eq!(ThemeId::Dark.code(), "dark");
    assert_eq!(ThemeId::parse("light"), Some(ThemeId::Light));
    assert_eq!(ThemeId::parse("dark"), Some(ThemeId::Dark));
    // Tolerant parse; an unknown value is None.
    assert_eq!(ThemeId::parse("  DARK "), Some(ThemeId::Dark));
    assert_eq!(ThemeId::parse("nope"), None);
    // §11 migration: a settings.txt written by the six-theme shell
    // still speaks - the removed dark themes become Dark, Minimal and
    // Light become Light (reviser decision, 28 nov 2026).
    assert_eq!(ThemeId::parse("night"), Some(ThemeId::Dark));
    assert_eq!(ThemeId::parse("debian"), Some(ThemeId::Dark));
    assert_eq!(ThemeId::parse("console"), Some(ThemeId::Dark));
    assert_eq!(ThemeId::parse("minimal"), Some(ThemeId::Light));
}

#[test]
fn the_three_tints_carry_the_default_cool() {
    // §2: cool is the default tint; neutral and warm are the declared
    // extension point (their tables live in the spec).
    assert_eq!(Tinta::ALL, [Tinta::Cool, Tinta::Neutral, Tinta::Warm]);
    assert_eq!(Tinta::DEFAULT, Tinta::Cool);
    assert_eq!(Tinta::Cool.code(), "cool");
    assert_eq!(Tinta::Neutral.code(), "neutral");
    assert_eq!(Tinta::Warm.code(), "warm");
    assert_eq!(Tinta::parse("cool"), Some(Tinta::Cool));
    assert_eq!(Tinta::parse(" NEUTRAL "), Some(Tinta::Neutral));
    assert_eq!(Tinta::parse("warm"), Some(Tinta::Warm));
    assert_eq!(Tinta::parse("nope"), None);
}

#[test]
fn the_light_cool_tokens_carry_the_spec_table() {
    let t = confronta(ThemeId::Light, Tinta::Cool, &light_cool());
    // §2.1: the shadow of the cards exists only in Light -
    // `0 1px 2px rgba(20,30,50,0.07)`.
    assert_eq!(
        t.shadow,
        Some(Shadow {
            offset: [0, 1],
            blur: 2,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(20, 30, 50, 18),
        }),
        "the Light shadow is the spec shadow"
    );
}

#[test]
fn the_dark_cool_tokens_carry_the_spec_table() {
    let t = confronta(ThemeId::Dark, Tinta::Cool, &dark_cool());
    // §2.2: no shadow in Dark.
    assert_eq!(t.shadow, None, "the Dark theme casts no shadow");
}

#[test]
fn the_tints_override_only_the_grayscale_subset() {
    // §2.1/§2.2: neutral and warm override the eleven grayscale
    // tokens of their theme (bg, chrome, card, field, border, strong,
    // soft, text, muted, faint, track) and leave every state color
    // (accent, on_accent, accent_soft, ok, warn, warn_soft, danger)
    // and the shadow exactly as the cool tint painted them.
    #[rustfmt::skip]
    let casi: [(ThemeId, Tinta, [[u8; 3]; 11]); 4] = [
        // Light, neutral (§2.1)
        (ThemeId::Light, Tinta::Neutral, [
            [0xE6, 0xE6, 0xE3], [0xEF, 0xEF, 0xED], [0xFF, 0xFF, 0xFF], [0xF3, 0xF3, 0xF1],
            [0xD5, 0xD5, 0xD0], [0xBD, 0xBD, 0xB7], [0xE8, 0xE8, 0xE5], [0x1A, 0x1A, 0x19],
            [0x53, 0x53, 0x4E], [0x6A, 0x6A, 0x64], [0xDE, 0xDE, 0xDA],
        ]),
        // Light, warm (§2.1)
        (ThemeId::Light, Tinta::Warm, [
            [0xE9, 0xE3, 0xD9], [0xF2, 0xED, 0xE5], [0xFF, 0xFD, 0xF9], [0xF6, 0xF1, 0xE9],
            [0xD9, 0xD0, 0xC1], [0xC4, 0xB9, 0xA6], [0xED, 0xE6, 0xDA], [0x1E, 0x1B, 0x16],
            [0x58, 0x51, 0x45], [0x6D, 0x65, 0x58], [0xE1, 0xD9, 0xCB],
        ]),
        // Dark, neutral (§2.2)
        (ThemeId::Dark, Tinta::Neutral, [
            [0x29, 0x29, 0x2C], [0x2F, 0x2F, 0x33], [0x35, 0x35, 0x39], [0x2C, 0x2C, 0x30],
            [0x48, 0x48, 0x4E], [0x5A, 0x5A, 0x61], [0x3E, 0x3E, 0x43], [0xEE, 0xEE, 0xF0],
            [0xB1, 0xB1, 0xB7], [0x92, 0x92, 0x98], [0x42, 0x42, 0x47],
        ]),
        // Dark, warm (§2.2)
        (ThemeId::Dark, Tinta::Warm, [
            [0x2B, 0x28, 0x25], [0x32, 0x2E, 0x2B], [0x38, 0x34, 0x30], [0x2F, 0x2B, 0x28],
            [0x4D, 0x47, 0x42], [0x61, 0x5A, 0x53], [0x43, 0x3E, 0x39], [0xF1, 0xEC, 0xE5],
            [0xB8, 0xB0, 0xA5], [0x99, 0x91, 0x86], [0x47, 0x42, 0x3C],
        ]),
    ];
    for (tema, tinta, valori) in casi {
        let lbl = format!("{tema:?}+{tinta:?}");
        let t = Token::di(tema, tinta);
        let freddo = Token::di(tema, Tinta::Cool);
        let nomi = [
            "bg", "chrome", "card", "field", "border", "strong", "soft", "text", "muted", "faint",
            "track",
        ];
        for (nome, valore) in nomi.iter().copied().zip(valori) {
            let effettivo = match nome {
                "bg" => t.bg,
                "chrome" => t.chrome,
                "card" => t.card,
                "field" => t.field,
                "border" => t.border,
                "strong" => t.strong,
                "soft" => t.soft,
                "text" => t.text,
                "muted" => t.muted,
                "faint" => t.faint,
                _ => t.track,
            };
            assert_eq!(effettivo, rgb(valore), "{lbl} {nome}");
        }
        // The state colors and the shadow stay the cool ones.
        assert_eq!(t.accent, freddo.accent, "{lbl} accent");
        assert_eq!(t.on_accent, freddo.on_accent, "{lbl} on_accent");
        assert_eq!(t.accent_soft, freddo.accent_soft, "{lbl} accent_soft");
        assert_eq!(t.ok, freddo.ok, "{lbl} ok");
        assert_eq!(t.warn, freddo.warn, "{lbl} warn");
        assert_eq!(t.warn_soft, freddo.warn_soft, "{lbl} warn_soft");
        assert_eq!(t.danger, freddo.danger, "{lbl} danger");
        assert_eq!(t.shadow, freddo.shadow, "{lbl} shadow");
    }
}

#[test]
fn the_visuals_paint_the_token_surfaces() {
    // The egui mapping: the panels wear bg, the windows (popups) wear
    // card, the selections wear accent, the window borders wear
    // border - on both themes (the successor of the `stile::visuals`
    // law of the MantoPad port).
    for theme in ThemeId::ALL {
        let t = Token::di(theme, Tinta::Cool);
        let v = tema::stile(&t).visuals;
        assert_eq!(v.dark_mode, theme.is_dark(), "{theme:?} dark_mode");
        assert_eq!(v.panel_fill, t.bg, "{theme:?} panel_fill");
        assert_eq!(v.window_fill, t.card, "{theme:?} window_fill");
        assert_eq!(v.window_stroke.color, t.border, "{theme:?} window_stroke");
        // The selection speaks the soft accent with an accent stroke
        // (the mockup-fidelity skill §2).
        assert_eq!(v.selection.bg_fill, t.accent_soft, "{theme:?} selection");
        assert_eq!(
            v.selection.stroke.color, t.accent,
            "{theme:?} selection stroke"
        );
    }
}

/// The WCAG relative luminance of a sRGB color (0..1).
fn luminanza(c: Color32) -> f64 {
    let canale = |v: u8| {
        let s = f64::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * canale(c.r()) + 0.7152 * canale(c.g()) + 0.0722 * canale(c.b())
}

/// The WCAG contrast ratio of two colors (>= 1.0).
fn contrasto(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminanza(a), luminanza(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[test]
fn the_text_tokens_keep_the_readability_contrast() {
    // §2.4: text and muted keep a WCAG contrast >= 4.5:1 on every
    // surface they can sit on; faint (placeholders, "—", disabled
    // text) keeps >= 3:1 - the honest WCAG floor for that role: the
    // light faint-on-field pair measures 4.48:1, and the spec table
    // is the authority (never lighten muted/faint to fix a test).
    for theme in ThemeId::ALL {
        for tinta in Tinta::ALL {
            let lbl = format!("{theme:?}+{tinta:?}");
            let t = Token::di(theme, tinta);
            for superficie in [t.bg, t.chrome, t.card, t.field] {
                assert!(
                    contrasto(t.text, superficie) >= 4.5,
                    "{lbl}: text contrast {:.*}",
                    2,
                    contrasto(t.text, superficie)
                );
                assert!(
                    contrasto(t.muted, superficie) >= 4.5,
                    "{lbl}: muted contrast {:.*}",
                    2,
                    contrasto(t.muted, superficie)
                );
                assert!(
                    contrasto(t.faint, superficie) >= 3.0,
                    "{lbl}: faint contrast {:.*}",
                    2,
                    contrasto(t.faint, superficie)
                );
            }
        }
    }
}

#[test]
fn the_registered_token_of_a_pass_is_the_current_one() {
    // The popups read the token of the pass through the context (the
    // `stile::registra`/`corrente` law, ported to the tokens).
    let ctx = Context::default();
    for theme in ThemeId::ALL {
        let t = Token::di(theme, Tinta::Cool);
        tema::registra(&ctx, &t);
        assert_eq!(tema::corrente(&ctx), t, "{theme:?} registered");
    }
}
