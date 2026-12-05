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

//! UX01 (rewrite of the T15q shell suite): the minimal egui shell
//! under the redesign tokens. The headless pattern of
//! `mrp-gui\tests\tema.rs` / `stile_temi.rs`:
//! `Context::default()` + `RawInput` + `ctx.run` - no window, no
//! desktop, this is fast lane. The expected colors are the token
//! values already pinned by `tests\tema.rs`; what these tests pin is
//! the SHELL law: the window wears the current theme, the rows and
//! the status line of the injected `Session` are carved at every
//! pass, and the status state reaches the painter as a token color
//! (ok / warn / danger - the state colors of REDESIGN_UI.md §2).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use batch::{BatchEvent, ExistingFiles};
use eframe::egui::{Color32, Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};

use gui::core::{OutputChoice, Session, SessionOptions, StatusState};
use gui::finestra::Finestra;
use gui::lang::Lang;
use gui::settings::{Destinazione, Layout, ModoUscita, Settings};
use gui::tema::{self, ThemeId, Tinta, Token};

/// The session the shell would build (the T15 shell's own options).
fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

/// A scratch directory of this test only (Sacra 2: isolation), with
/// placeholder `.docx` seeds - the session never parses them (the
/// discovery only looks at the extension, `tests\core.rs` precedent).
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Scratch {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("gui-finestra-{}-{}-{}", tag, std::process::id(), n));
        fs::create_dir_all(&root).expect("the scratch directory builds");
        Scratch { root }
    }

    fn docx(&self, name: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, b"placeholder").expect("the seed writes");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn finestra(session: Session, theme: ThemeId) -> (Finestra, Context) {
    {
        let ctx = Context::default();
        ctx.set_fonts(gui::fonti::definizioni());
        (Finestra::nuova(session, theme), ctx)
    }
}

/// One pass of the window, headless: the same `update` eframe calls.
fn giro(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// The texts of the last pass with the color each was painted with.
fn testi(o: &FullOutput) -> Vec<(String, Color32)> {
    fn visita(s: &Shape, v: &mut Vec<(String, Color32)>) {
        match s {
            Shape::Text(t) => {
                // The color the text will actually paint with: a
                // concrete section color wins over the shape
                // fallback (the epaint law).
                let colore = t
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|s| s.format.color)
                    .filter(|c| *c != Color32::PLACEHOLDER)
                    .unwrap_or(t.fallback_color);
                v.push((t.galley.text().to_string(), colore));
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, v)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, &mut v);
    }
    v
}

fn solo_testi(o: &FullOutput) -> Vec<String> {
    testi(o).into_iter().map(|(t, _)| t).collect()
}

#[test]
fn the_window_is_born_on_the_current_theme() {
    // Both themes of the redesign: the controls of egui (panels,
    // windows, selections) follow the tokens from the first pass, and
    // the token set of the pass is registered for the popups.
    for theme in ThemeId::ALL {
        let (mut f, ctx) = finestra(Session::new(options()), theme);
        giro(&mut f, &ctx);
        giro(&mut f, &ctx);
        let t = Token::di(theme, Tinta::Cool);
        let v = &ctx.style().visuals;
        assert_eq!(v.dark_mode, theme.is_dark(), "{theme:?}");
        assert_eq!(v.panel_fill, t.bg, "{theme:?} panels");
        assert_eq!(v.window_fill, t.card, "{theme:?} windows");
        // The selection speaks the SOFT accent (the mockup-fidelity
        // skill §2): a full-accent fill eats the selected text.
        assert_eq!(v.selection.bg_fill, t.accent_soft, "{theme:?} selection");
        assert_eq!(
            v.selection.stroke.color, t.accent,
            "{theme:?} selection stroke"
        );
        assert_eq!(
            tema::corrente(&ctx),
            t,
            "{theme:?} the token set is registered for the popups"
        );
    }
}

#[test]
fn the_theme_can_be_swapped_while_the_window_is_open() {
    // The settings popup (T15s) swaps the theme of a live window: the
    // next pass repaints with the new visuals, no rebuild.
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    giro(&mut f, &ctx);
    giro(&mut f, &ctx);
    assert!(ctx.style().visuals.dark_mode);
    f.set_theme(ThemeId::Light);
    giro(&mut f, &ctx);
    giro(&mut f, &ctx);
    let v = &ctx.style().visuals;
    assert!(!v.dark_mode, "the controls passed to light");
    assert_eq!(v.panel_fill, Token::di(ThemeId::Light, Tinta::Cool).bg);
    assert_eq!(
        tema::corrente(&ctx),
        Token::di(ThemeId::Light, Tinta::Cool),
        "the registered token set follows the swap"
    );
}

#[test]
fn the_row_list_draws_the_session_rows() {
    // The list is a pure carving of the injected session: names,
    // localized outcomes, times and the localized column headers.
    // UX05: the four-column carving lives in the Single screen - the
    // wizard review speaks Document/Folder/Size (§5.2, its own
    // tests in `tests\wizard.rs`).
    let d = Scratch::new("rows");
    let alpha = d.docx("alpha.docx");
    let beta = d.docx("beta.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha, beta]).expect("the add plans");
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 3,
        ms: 123,
    });
    let (mut f, ctx) = finestra(session, ThemeId::Dark);
    f.scegli_layout(Layout::SingleScreen);
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let texts = solo_testi(&out);
    for header in ["Document", "Status", "Time", "Fallback reasons"] {
        assert!(
            texts.iter().any(|t| t.contains(header)),
            "the {header} column is drawn: {texts:?}"
        );
    }
    assert!(
        texts.iter().any(|t| t.contains("alpha.docx")),
        "the first row by name: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("beta.docx")),
        "the second row by name: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("Done")),
        "the converted outcome: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("Queued")),
        "the pending outcome: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("123.0 ms")),
        "the conversion time: {texts:?}"
    );
}

/// The color the glyphs of a text shape will actually paint with: a
/// concrete color in the galley section wins over the shape fallback
/// (the epaint law), while a `Color32::PLACEHOLDER` section is
/// replaced by the fallback at tessellation time.
fn colori_effettivi(t: &eframe::egui::epaint::TextShape) -> Vec<Color32> {
    t.galley
        .job
        .sections
        .iter()
        .map(|s| {
            if s.format.color == Color32::PLACEHOLDER {
                t.fallback_color
            } else {
                s.format.color
            }
        })
        .collect()
}

#[test]
fn the_column_headers_wear_the_screen_text_of_the_theme() {
    // The user's first real run (19 nov 2026, theme light carried
    // over by the nwg-era settings.txt) opened a blank window: egui
    // paints `ui.strong` with `strong_text_color`, which the MantoPad
    // port sets to the ACTIVE widget stroke - the risalto of the
    // theme, white text on a blue selection in Chiaro. White headers
    // on the white panel: invisible. The law: the headers paint in
    // the screen text color of the theme, on every theme (MantoPad
    // paints plain or weak text on its panels; the strong color is
    // for the slider thumbs only, never for panel text). UX05: the
    // four headers live in the Single screen list.
    for theme in ThemeId::ALL {
        let (mut f, ctx) = finestra(Session::new(options()), theme);
        f.scegli_layout(Layout::SingleScreen);
        giro(&mut f, &ctx);
        let out = giro(&mut f, &ctx);
        let t = Token::di(theme, Tinta::Cool);
        for header in ["Document", "Status", "Time", "Fallback reasons"] {
            let mut paint = None;
            fn visita(s: &Shape, header: &str, paint: &mut Option<Vec<Color32>>) {
                match s {
                    Shape::Text(t) => {
                        // The header EXACTLY: the metric tile
                        // "Documents" is another word and another
                        // color, and it paints first.
                        if t.galley.text() == header && paint.is_none() {
                            *paint = Some(colori_effettivi(t));
                        }
                    }
                    Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, header, paint)),
                    _ => {}
                }
            }
            for c in &out.shapes {
                visita(&c.shape, header, &mut paint);
            }
            let colori =
                paint.unwrap_or_else(|| panic!("{theme:?}: the {header} header is not drawn"));
            // The mockup (light-06, §6.3): the table headers paint
            // 12/500 in the MUTED color on the field strip (the old
            // nwg law spoke the text color - the redesign moved the
            // headers onto the field and into the muted tone).
            assert!(
                colori.iter().all(|c| *c == t.muted),
                "{theme:?}: the {header} header paints in {:?}, the muted token is {:?}",
                colori,
                t.muted
            );
        }
    }
}

#[test]
fn the_navigation_bar_speaks_the_state_line_in_the_muted_color() {
    // UX05: the fused status strip is gone - the wizard's navigation
    // bar speaks the state of the step (§5.1: "Ready · engine
    // <version>" at rest) in the muted color of the theme. The
    // ok/danger mapping of the core states stays pinned as a pure
    // law below (`the_status_color_law_...`).
    let t = Token::di(ThemeId::Dark, Tinta::Cool);
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    assert!(
        testi(&out)
            .iter()
            .any(|(s, c)| s.contains("Ready · engine") && *c == t.muted),
        "the resting line of the navigation bar is painted in the muted color: {:?}",
        solo_testi(&out)
    );
}

#[test]
fn the_status_color_law_maps_the_core_state_onto_the_tokens() {
    // The T15l D5 law restated for the redesign tokens: ok is the ok
    // green, stale the warn amber, a failure the danger red - on both
    // themes.
    for theme in ThemeId::ALL {
        let (f, _ctx) = finestra(Session::new(options()), theme);
        let t = Token::di(theme, Tinta::Cool);
        assert_eq!(f.status_color(StatusState::Ok), t.ok, "{theme:?} ok");
        assert_eq!(
            f.status_color(StatusState::Stale),
            t.warn,
            "{theme:?} stale"
        );
        assert_eq!(
            f.status_color(StatusState::Failed),
            t.danger,
            "{theme:?} failed"
        );
    }
}

#[test]
fn the_columns_and_the_status_follow_the_language() {
    // One door: `set_language` speaks for the window (columns) and
    // for the navigation bar together, so they can never diverge.
    // UX05: the four columns live in the Single screen list; the
    // resting line is the engine line of the wizard's bar.
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    f.set_language(Lang::It);
    f.scegli_layout(Layout::SingleScreen);
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let texts = solo_testi(&out);
    for header in ["Documento", "Stato", "Tempo", "Motivi di fallback"] {
        assert!(
            texts.iter().any(|t| t.contains(header)),
            "the {header} column speaks Italian: {texts:?}"
        );
    }
    assert!(
        texts.iter().any(|t| t.contains("Pronto · motore")),
        "the engine line of the bar speaks Italian: {texts:?}"
    );
}

#[test]
fn the_persisted_preferences_wear_the_window() {
    // UX02 (§1 persistence table): what `settings.txt` remembers, the
    // window wears at startup - the theme and the language as before,
    // the collision policy, the output mode and the chosen
    // destination folder. The same-folder destination keeps the
    // current anchoring (the first input's parent) until RB-1 lands.
    let d = Scratch::new("preferenze");
    let alpha = d.docx("alpha.docx");

    // Merged mode + a chosen folder: the merged PDF lands there.
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&alpha))
        .expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    f.imposta_preferenze(&Settings {
        lang: Lang::It,
        theme: Some(ThemeId::Light),
        tint: Tinta::Cool,
        layout: Layout::SingleScreen,
        output: ModoUscita::Merged,
        destination: Destinazione::Cartella(Path::new(r"C:\Out").to_path_buf()),
        overwrite_existing: false,
        clear_destination_first: false,
        subfolders: true,
        seen_view_switch_toast: true,
    });
    assert_eq!(f.tema(), ThemeId::Light, "the theme was worn");
    assert!(
        f.session().status_text().contains("In coda"),
        "the language was worn: {}",
        f.session().status_text()
    );
    match f.session().output() {
        Some(OutputChoice::Merge { file }) => {
            assert_eq!(
                file,
                Path::new(r"C:\Out\merged.pdf"),
                "the merged PDF lands in the chosen folder"
            );
        }
        other => panic!("the merge preference reached the session: {other:?}"),
    }

    // Per-document mode + a chosen folder + overwrite off: one PDF in
    // the folder, and the collision policy speaks Skip.
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&alpha))
        .expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    f.imposta_preferenze(&Settings {
        output: ModoUscita::PerDocument,
        destination: Destinazione::Cartella(Path::new(r"C:\Out").to_path_buf()),
        overwrite_existing: false,
        ..Settings::DEFAULT
    });
    match f.session().output() {
        Some(OutputChoice::Separate { dir, existing }) => {
            assert_eq!(
                dir,
                Path::new(r"C:\Out"),
                "the separate PDFs land in the chosen folder"
            );
            assert_eq!(*existing, ExistingFiles::Skip, "overwrite off speaks Skip");
        }
        other => panic!("the per-document preference reached the session: {other:?}"),
    }

    // The same-folder destination keeps the current anchoring (the
    // first input's parent) - RB-1 owns the real per-document path.
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&alpha))
        .expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    f.imposta_preferenze(&Settings {
        destination: Destinazione::StessaCartella,
        ..Settings::DEFAULT
    });
    match f.session().output() {
        Some(OutputChoice::Separate { dir, .. }) => {
            assert_eq!(
                *dir, d.root,
                "same-folder keeps the first input's parent for now"
            );
        }
        other => panic!("the default anchoring stands: {other:?}"),
    }
}
