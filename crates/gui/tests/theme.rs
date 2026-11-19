// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L1 tests of the theme foundation (T15j): the two themes and their
//! palettes, semi-dark by the ratified decision. Pure data - no
//! control is touched (that is T15l).

use gui::theme::{Palette, ThemeId};

/// The relative luminance of an RGB triple, 0..1 (the simple
/// Rec.601-ish weighted sum - enough to tell dark from light).
fn luminance(rgb: [u8; 3]) -> f64 {
    let [r, g, b] = rgb;
    (0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64) / 255.0
}

#[test]
fn the_default_theme_is_light() {
    assert_eq!(ThemeId::DEFAULT, ThemeId::Light);
}

#[test]
fn theme_codes_round_trip() {
    assert_eq!(ThemeId::Light.code(), "light");
    assert_eq!(ThemeId::Dark.code(), "dark");
    for theme in ThemeId::ALL {
        assert_eq!(ThemeId::from_code(theme.code()), Some(theme));
    }
    assert_eq!(ThemeId::from_code("blue"), None);
}

#[test]
fn only_the_dark_theme_is_dark() {
    assert!(!ThemeId::Light.is_dark());
    assert!(ThemeId::Dark.is_dark());
}

#[test]
fn the_dark_surface_is_dark_and_its_text_is_light() {
    let p = ThemeId::Dark.palette();
    assert!(
        luminance(p.surface) < 0.25,
        "the semi-dark surface stays dark: {:?}",
        p.surface
    );
    assert!(
        luminance(p.text) > 0.6,
        "the text on the dark surface stays readable: {:?}",
        p.text
    );
}

#[test]
fn the_light_palette_keeps_today_s_status_colors() {
    // The light theme must not move a pixel of the current look: the
    // status colors are exactly the ones `texts` declares today.
    let p = ThemeId::Light.palette();
    assert_eq!(p.status_ok, gui::texts::COLOR_OK);
    assert_eq!(p.status_failed, gui::texts::COLOR_FAILED);
    assert_eq!(p.status_stale, gui::texts::COLOR_STALE);
}

#[test]
fn the_status_colors_stay_readable_on_their_surface() {
    // The law of the status line on both themes: ok, failed and stale
    // keep a clear contrast against the surface they sit on.
    for theme in ThemeId::ALL {
        let p = theme.palette();
        let surface = luminance(p.surface);
        for (name, color) in [
            ("ok", p.status_ok),
            ("failed", p.status_failed),
            ("stale", p.status_stale),
        ] {
            let gap = (luminance(color) - surface).abs();
            assert!(
                gap > 0.25,
                "{name} stays readable on {:?}: {:?} (gap {gap:.2})",
                theme,
                color
            );
        }
    }
}

#[test]
fn the_palettes_agree_on_which_is_dark() {
    let light = ThemeId::Light.palette();
    let dark = ThemeId::Dark.palette();
    assert!(luminance(light.surface) > luminance(dark.surface));
}

#[test]
fn every_palette_field_is_a_color_the_shell_can_set() {
    // The palette speaks the type nwg wants (background_color takes
    // [u8; 3]) and every field is present: surface, text, and the
    // three status colors.
    for theme in ThemeId::ALL {
        let p: Palette = theme.palette();
        let _ = (
            p.surface,
            p.text,
            p.status_ok,
            p.status_failed,
            p.status_stale,
        );
    }
}

#[test]
fn the_status_color_follows_the_state_and_the_theme() {
    // T15l: the palette maps the state the core decides (Ok, Stale,
    // Failed) to the color of the line - the light theme must not
    // move a pixel (the texts constants), the dark one lifts them
    // onto its surface.
    use gui::core::StatusState;
    let light = ThemeId::Light.palette();
    assert_eq!(light.status_color(StatusState::Ok), gui::texts::COLOR_OK);
    assert_eq!(
        light.status_color(StatusState::Stale),
        gui::texts::COLOR_STALE
    );
    assert_eq!(
        light.status_color(StatusState::Failed),
        gui::texts::COLOR_FAILED
    );
    let dark = ThemeId::Dark.palette();
    assert_eq!(dark.status_color(StatusState::Ok), dark.status_ok);
    assert_eq!(dark.status_color(StatusState::Stale), dark.status_stale);
    assert_eq!(dark.status_color(StatusState::Failed), dark.status_failed);
}
