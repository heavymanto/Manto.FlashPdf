// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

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

/// (theme, schermo_bg, schermo_fg, popup_bg, popup_fg, risalto_bg,
/// risalto_fg, bordo, log_errore, log_avviso, log_info, log_debug):
/// hand-written from the MantoPad theme values mapped through the
/// Windows console ANSI palette.
#[rustfmt::skip]
const ATTESI: [(ThemeId, [u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3]); 6] = [
    // Night: the Norton/Total Commander blue, cyan-free accents,
    // yellow selection (black on yellow)
    (ThemeId::Night,   [0, 0, 170], [242, 242, 242], [0, 0, 170], [242, 242, 242], [193, 156, 0], [12, 12, 12], [193, 156, 0], [231, 72, 86], [193, 156, 0], [22, 198, 12], [204, 204, 204]),
    // Debian: blue screen, light gray debconf dialogs with black
    // text, red accents and selection
    (ThemeId::Debian,  [0, 0, 170], [242, 242, 242], [204, 204, 204], [12, 12, 12], [197, 15, 31], [242, 242, 242], [197, 15, 31], [231, 72, 86], [193, 156, 0], [22, 198, 12], [204, 204, 204]),
    // Console: black on white, yellow accents, light green
    // selection (black on green)
    (ThemeId::Console, [12, 12, 12], [242, 242, 242], [12, 12, 12], [242, 242, 242], [22, 198, 12], [12, 12, 12], [193, 156, 0], [231, 72, 86], [193, 156, 0], [19, 161, 14], [59, 120, 255]),
    // Minimal: no color imposed - the ANSI defaults (light gray on
    // almost black), even the selection
    (ThemeId::Minimal, [12, 12, 12], [204, 204, 204], [12, 12, 12], [204, 204, 204], [12, 12, 12], [204, 204, 204], [204, 204, 204], [204, 204, 204], [204, 204, 204], [204, 204, 204], [204, 204, 204]),
    // Dark: soft dark gray, light gray text, blue selection, blue
    // border (VS Code-like)
    (ThemeId::Dark,    [30, 30, 30], [212, 212, 212], [37, 37, 38], [212, 212, 212], [9, 71, 113], [255, 255, 255], [86, 156, 214], [231, 72, 86], [193, 156, 0], [19, 161, 14], [59, 120, 255]),
    // Light: white page, almost black text, blue accents and
    // selection
    (ThemeId::Light,   [255, 255, 255], [31, 31, 31], [243, 243, 243], [31, 31, 31], [0, 96, 192], [255, 255, 255], [4, 81, 165], [163, 21, 21], [152, 104, 1], [9, 134, 88], [0, 102, 191]),
];

#[test]
fn the_palette_of_every_theme_carries_the_mantopad_colors() {
    for &(id, s_bg, s_fg, p_bg, p_fg, r_bg, r_fg, bordo, e, w, i, d) in &ATTESI {
        let t = Tavolozza::di(id);
        assert_eq!(t.schermo_bg, rgb(s_bg), "{id:?} schermo_bg");
        assert_eq!(t.schermo_fg, rgb(s_fg), "{id:?} schermo_fg");
        assert_eq!(t.popup_bg, rgb(p_bg), "{id:?} popup_bg");
        assert_eq!(t.popup_fg, rgb(p_fg), "{id:?} popup_fg");
        assert_eq!(t.risalto_bg, rgb(r_bg), "{id:?} risalto_bg");
        assert_eq!(t.risalto_fg, rgb(r_fg), "{id:?} risalto_fg");
        assert_eq!(t.bordo, rgb(bordo), "{id:?} bordo");
        assert_eq!(t.log_errore, rgb(e), "{id:?} log_errore");
        assert_eq!(t.log_avviso, rgb(w), "{id:?} log_avviso");
        assert_eq!(t.log_info, rgb(i), "{id:?} log_info");
        assert_eq!(t.log_debug, rgb(d), "{id:?} log_debug");
        assert_eq!(t.scuro, id.is_dark(), "{id:?} scuro");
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

#[test]
fn the_visuals_paint_panels_windows_and_selection_with_the_theme() {
    for &(id, s_bg, _, p_bg, _, r_bg, _, bordo, ..) in &ATTESI {
        let t = Tavolozza::di(id);
        let v = gui::temi::stile::visuals(&t);
        assert_eq!(v.dark_mode, t.scuro, "{id:?}");
        assert_eq!(v.panel_fill, rgb(s_bg), "{id:?} panel_fill");
        assert_eq!(v.window_fill, rgb(p_bg), "{id:?} window_fill");
        assert_eq!(v.window_stroke.color, rgb(bordo), "{id:?} window_stroke");
        assert_eq!(v.selection.bg_fill, rgb(r_bg), "{id:?} selection");
    }
}
