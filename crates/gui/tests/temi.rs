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

//! T15p RED: the six MantoPad themes, copied to the letter
//! (ADR-0014, reviser decision 19 nov 2026: «i temi di MantoPad,
//! senza reinventarteli copili»). The expected colors are written
//! BY HAND from the MantoPad sources (the ANSI palette of the
//! Windows console in `mrp-tui\src\cells.rs` and the theme values
//! in `mrp-tui\src\theme.rs`) - the ARCH pattern of
//! `mrp-gui\tests\stile_temi.rs`: never read from the code under
//! test. Pure additive module: the nwg shell and the old two-theme
//! `theme.rs` are not touched by this task (series plan T15p-T15t).

use eframe::egui::Color32;
use gui::temi::stile::Tavolozza;
use gui::temi::term::ThemeId;

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

#[test]
fn the_six_themes_exist_in_menu_order_with_codes_and_parse() {
    // the menu order of MantoPad (mrp-tui ThemeId::ALL)
    assert_eq!(
        ThemeId::ALL,
        [
            ThemeId::Night,
            ThemeId::Debian,
            ThemeId::Console,
            ThemeId::Minimal,
            ThemeId::Dark,
            ThemeId::Light,
        ]
    );
    // the factory default of the new GUI is Dark (reviser, Q6)
    assert_eq!(ThemeId::DEFAULT, ThemeId::Dark);
    // only Light is light
    for id in ThemeId::ALL {
        assert_eq!(id.is_dark(), id != ThemeId::Light, "{id:?}");
    }
    // the stable codes of settings.txt
    for (id, code) in [
        (ThemeId::Night, "night"),
        (ThemeId::Debian, "debian"),
        (ThemeId::Console, "console"),
        (ThemeId::Minimal, "minimal"),
        (ThemeId::Dark, "dark"),
        (ThemeId::Light, "light"),
    ] {
        assert_eq!(id.code(), code);
        assert_eq!(ThemeId::parse(code), Some(id));
    }
    // tolerant parse, unknown is None
    assert_eq!(ThemeId::parse("  DARK "), Some(ThemeId::Dark));
    assert_eq!(ThemeId::parse("nope"), None);
}

/// The expected palette of one theme, hand-written from the
/// MantoPad theme values mapped through the Windows console ANSI
/// palette.
struct Atteso {
    tema: ThemeId,
    schermo_bg: [u8; 3],
    schermo_fg: [u8; 3],
    popup_bg: [u8; 3],
    popup_fg: [u8; 3],
    risalto_bg: [u8; 3],
    risalto_fg: [u8; 3],
    bordo: [u8; 3],
    log_errore: [u8; 3],
    log_avviso: [u8; 3],
    log_info: [u8; 3],
    log_debug: [u8; 3],
}

#[rustfmt::skip]
const ATTESI: [Atteso; 6] = [
    // Night: the Norton/Total Commander blue, yellow selection
    // (black on yellow)
    Atteso { tema: ThemeId::Night,   schermo_bg: [0, 0, 170], schermo_fg: [242, 242, 242], popup_bg: [0, 0, 170], popup_fg: [242, 242, 242], risalto_bg: [193, 156, 0], risalto_fg: [12, 12, 12], bordo: [193, 156, 0], log_errore: [231, 72, 86], log_avviso: [193, 156, 0], log_info: [22, 198, 12], log_debug: [204, 204, 204] },
    // Debian: blue screen, light gray debconf dialogs with black
    // text, red accents and selection
    Atteso { tema: ThemeId::Debian,  schermo_bg: [0, 0, 170], schermo_fg: [242, 242, 242], popup_bg: [204, 204, 204], popup_fg: [12, 12, 12], risalto_bg: [197, 15, 31], risalto_fg: [242, 242, 242], bordo: [197, 15, 31], log_errore: [231, 72, 86], log_avviso: [193, 156, 0], log_info: [22, 198, 12], log_debug: [204, 204, 204] },
    // Console: black on white, yellow accents, light green
    // selection (black on green)
    Atteso { tema: ThemeId::Console, schermo_bg: [12, 12, 12], schermo_fg: [242, 242, 242], popup_bg: [12, 12, 12], popup_fg: [242, 242, 242], risalto_bg: [22, 198, 12], risalto_fg: [12, 12, 12], bordo: [193, 156, 0], log_errore: [231, 72, 86], log_avviso: [193, 156, 0], log_info: [19, 161, 14], log_debug: [59, 120, 255] },
    // Minimal: no color imposed - the ANSI defaults (light gray on
    // almost black), even the selection
    Atteso { tema: ThemeId::Minimal, schermo_bg: [12, 12, 12], schermo_fg: [204, 204, 204], popup_bg: [12, 12, 12], popup_fg: [204, 204, 204], risalto_bg: [12, 12, 12], risalto_fg: [204, 204, 204], bordo: [204, 204, 204], log_errore: [204, 204, 204], log_avviso: [204, 204, 204], log_info: [204, 204, 204], log_debug: [204, 204, 204] },
    // Dark: soft dark gray, light gray text, blue selection, blue
    // border (VS Code-like)
    Atteso { tema: ThemeId::Dark,    schermo_bg: [30, 30, 30], schermo_fg: [212, 212, 212], popup_bg: [37, 37, 38], popup_fg: [212, 212, 212], risalto_bg: [9, 71, 113], risalto_fg: [255, 255, 255], bordo: [86, 156, 214], log_errore: [231, 72, 86], log_avviso: [193, 156, 0], log_info: [19, 161, 14], log_debug: [59, 120, 255] },
    // Light: white page, almost black text, blue accents and
    // selection
    Atteso { tema: ThemeId::Light,   schermo_bg: [255, 255, 255], schermo_fg: [31, 31, 31], popup_bg: [243, 243, 243], popup_fg: [31, 31, 31], risalto_bg: [0, 96, 192], risalto_fg: [255, 255, 255], bordo: [4, 81, 165], log_errore: [163, 21, 21], log_avviso: [152, 104, 1], log_info: [9, 134, 88], log_debug: [0, 102, 191] },
];

#[test]
fn the_palette_of_every_theme_carries_the_mantopad_colors() {
    for a in &ATTESI {
        let t = Tavolozza::di(a.tema);
        assert_eq!(t.schermo_bg, rgb(a.schermo_bg), "{:?} schermo_bg", a.tema);
        assert_eq!(t.schermo_fg, rgb(a.schermo_fg), "{:?} schermo_fg", a.tema);
        assert_eq!(t.popup_bg, rgb(a.popup_bg), "{:?} popup_bg", a.tema);
        assert_eq!(t.popup_fg, rgb(a.popup_fg), "{:?} popup_fg", a.tema);
        assert_eq!(t.risalto_bg, rgb(a.risalto_bg), "{:?} risalto_bg", a.tema);
        assert_eq!(t.risalto_fg, rgb(a.risalto_fg), "{:?} risalto_fg", a.tema);
        assert_eq!(t.bordo, rgb(a.bordo), "{:?} bordo", a.tema);
        assert_eq!(t.log_errore, rgb(a.log_errore), "{:?} log_errore", a.tema);
        assert_eq!(t.log_avviso, rgb(a.log_avviso), "{:?} log_avviso", a.tema);
        assert_eq!(t.log_info, rgb(a.log_info), "{:?} log_info", a.tema);
        assert_eq!(t.log_debug, rgb(a.log_debug), "{:?} log_debug", a.tema);
        assert_eq!(t.scuro, a.tema.is_dark(), "{:?} scuro", a.tema);
    }
}

#[test]
fn the_visuals_paint_panels_windows_and_selection_with_the_theme() {
    for a in &ATTESI {
        let t = Tavolozza::di(a.tema);
        let v = gui::temi::stile::visuals(&t);
        assert_eq!(v.dark_mode, t.scuro, "{:?}", a.tema);
        assert_eq!(v.panel_fill, rgb(a.schermo_bg), "{:?} panel_fill", a.tema);
        assert_eq!(v.window_fill, rgb(a.popup_bg), "{:?} window_fill", a.tema);
        assert_eq!(
            v.window_stroke.color,
            rgb(a.bordo),
            "{:?} window_stroke",
            a.tema
        );
        assert_eq!(
            v.selection.bg_fill,
            rgb(a.risalto_bg),
            "{:?} selection",
            a.tema
        );
    }
}

#[test]
fn the_text_fields_of_the_popups_follow_the_light_of_the_dialog() {
    // light dialogs get white fields, dark dialogs get a darker
    // field than the popup itself
    assert_eq!(Tavolozza::di(ThemeId::Debian).campo_bg, Color32::WHITE);
    assert_eq!(Tavolozza::di(ThemeId::Light).campo_bg, Color32::WHITE);
    // Dark: [37,37,38] brought 35% toward black = [24,24,25]
    assert_eq!(Tavolozza::di(ThemeId::Dark).campo_bg, rgb([24, 24, 25]));
    // Console/Minimal: [12,12,12] brought 35% toward black = [8,8,8]
    assert_eq!(Tavolozza::di(ThemeId::Console).campo_bg, rgb([8, 8, 8]));
    assert_eq!(Tavolozza::di(ThemeId::Minimal).campo_bg, rgb([8, 8, 8]));
}
