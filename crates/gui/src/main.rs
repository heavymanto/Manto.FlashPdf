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

//! `MantoFlashPdf-GUI.exe` (I-13): the desktop window. The CLI stays
//! `MantoFlashPdf-CLI.exe` - the two executables are side by side,
//! self-describing, and independent (family naming, reviser decision
//! 19 nov 2026; no no-args dispatch, pre-T14 decision unchanged).
//!
//! T15q: the entry point moved from the nwg shell to eframe (the
//! series plan of T15p-T15t, ADR-0013); the old shell and its painter
//! are gone, `main` is a thin composition: settings, session, window.

// The console stays in debug builds (early crashes are readable),
// the release window is console-less.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use batch::ExistingFiles;

use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
use gui::settings::Settings;

fn main() {
    std::process::exit(run());
}

fn run() -> i32 {
    // The memory wall (the 6 dic 2026 incident: a conversion may
    // fail, never the machine): the GUI runs the engine in its own
    // process, so the wall guards the window too. The environment
    // variable speaks (MANTOFLASHPDF_MAX_MEMORY, MB), the 4 GB
    // default stands; no flag - the window is not a shell.
    let limite =
        batch::memoria::limite_dall_ambiente().unwrap_or(batch::memoria::LIMITE_PREDEFINITO_MB);
    if let Err(errore) = batch::memoria::avvia_limite(limite) {
        eprintln!("MantoFlashPdf-GUI: the memory limit does not apply: {errore}");
        return 1;
    }
    // The WSLg law (F4 of the Linux port, the collaudo verdict of 7
    // dic 2026): the GTK dialogs die silently when gtk rides the
    // same Wayland socket winit owns - the Add doors measured dead
    // under WSLg until GDK spoke X11 (WSLg carries both servers, the
    // window itself stays Wayland). Only under WSL: a real Linux
    // desktop keeps its own backend choice. Set before anything
    // spawns, and never over an explicit user choice.
    #[cfg(target_os = "linux")]
    {
        let wsl = std::fs::read_to_string("/proc/version")
            .is_ok_and(|v| v.to_ascii_lowercase().contains("microsoft"));
        if wsl && std::env::var_os("GDK_BACKEND").is_none() {
            // SAFETY: the very first statement of the process - no
            // other thread exists yet, no reader can race it.
            unsafe { std::env::set_var("GDK_BACKEND", "x11") };
        }
    }
    // The mockup-fidelity loop (the skill, section 5): with the
    // feature on, --fixture/--theme/--shot paint a screen with the
    // mockup census and save the screenshot, then close.
    #[cfg(feature = "mockup")]
    if let Some(comando) = gui::fixture::leggi_args() {
        return mockup_run(comando);
    }
    // The user's language and theme, if they ever chose them: a
    // missing or broken file is the factory default (English, follow
    // the system theme).
    let settings = Settings::load(&Settings::path());
    // The session the window presents (the options the nwg shell
    // built: no filter, no recursion, overwrite on collision).
    let session = Session::new(SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    // A chosen theme is worn as is; a fresh install (no choice yet)
    // follows the Windows theme when the context already speaks it,
    // with Dark as the honest fallback (the live follow is UX03, the
    // title bar owns it).
    let mut finestra = Finestra::nuova(session, settings.theme.unwrap_or(gui::tema::ThemeId::Dark));
    // The persisted preferences of the redesign (UX02): language,
    // collision policy, output mode, destination folder - the theme
    // is worn above, the tint and the layout speak when their views
    // arrive.
    finestra.imposta_preferenze(&settings);
    // The project icon in the title bar and the taskbar. UX03: the
    // window drops the system decorations - the chrome is ours
    // (§3), the resize handles and the drag zone live in the shell.
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_inner_size([1280.0, 800.0])
        // The floor of the window (voce 13): see
        // finestra::MINIMO_FINESTRA for the law (the tiles are the
        // binding constraint) - the builder asks the OS, and
        // prepara enforces it every pass.
        .with_min_inner_size(gui::finestra::MINIMO_FINESTRA)
        .with_title(gui::texts::window_title());
    if let Some(icona) = gui::icona::icona_finestra() {
        viewport = viewport.with_icon(std::sync::Arc::new(icona));
    }
    let opzioni = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    match eframe::run_native(
        "MantoFlashPdf",
        opzioni,
        Box::new(move |cc| {
            // The fonts are registered BEFORE the first pass (UX01:
            // Inter, JetBrains Mono and the icon family):
            // `set_fonts` becomes active at the start of the NEXT
            // pass, so a fresh install can never hit an unbound
            // family.
            cc.egui_ctx.set_fonts(gui::fonti::definizioni());
            // The system theme, if the context already speaks it and
            // the user never picked one.
            if settings.theme.is_none()
                && let Some(sistema) = cc.egui_ctx.input(|i| i.raw.system_theme)
            {
                let tema = match sistema {
                    eframe::egui::Theme::Light => gui::tema::ThemeId::Light,
                    eframe::egui::Theme::Dark => gui::tema::ThemeId::Dark,
                };
                finestra.set_theme(tema);
            }
            Ok(Box::new(finestra))
        }),
    ) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("the window could not start: {e}");
            1
        }
    }
}

/// The runner of the mockup-fidelity loop: paints the fixture for a
/// few warm-up frames (the scripted runs resolve meanwhile), asks
/// the viewport for a screenshot, saves it and closes.
#[cfg(feature = "mockup")]
fn mockup_run(comando: gui::fixture::Comando) -> i32 {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_inner_size([1280.0, 800.0])
        .with_title(gui::texts::window_title());
    if let Some(icona) = gui::icona::icona_finestra() {
        viewport = viewport.with_icon(std::sync::Arc::new(icona));
    }
    let opzioni = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    struct Runner {
        finestra: gui::finestra::Finestra,
        percorso: std::path::PathBuf,
        passi: u32,
        chiesto: bool,
    }
    impl eframe::App for Runner {
        fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
            self.finestra.giro(ctx);
            self.passi += 1;
            ctx.request_repaint();
            if !self.chiesto && self.passi >= 30 {
                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Screenshot(
                    eframe::egui::UserData::default(),
                ));
                self.chiesto = true;
            }
            if self.chiesto {
                let immagine = ctx.input(|i| {
                    i.raw.events.iter().find_map(|evento| match evento {
                        eframe::egui::Event::Screenshot { image, .. } => Some(image.clone()),
                        _ => None,
                    })
                });
                if let Some(immagine) = immagine {
                    salva_png(&immagine, &self.percorso);
                    println!("mockup shot: {}", self.percorso.display());
                    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
                }
            }
        }
    }
    match eframe::run_native(
        "MantoFlashPdf",
        opzioni,
        Box::new(move |cc| {
            cc.egui_ctx.set_fonts(gui::fonti::definizioni());
            // NO zoom: the PerMonitorV2 manifest made the old 2x
            // HALVE the logical space (640x400) and the shots
            // drifted from the mockups - the tiles fell under the
            // fold and the bar overlapped. The shots now speak the
            // mockup scale, 1:1.
            let finestra = gui::fixture::finestra(&comando.schema, comando.tema, &cc.egui_ctx);
            Ok(Box::new(Runner {
                finestra,
                percorso: comando.percorso,
                passi: 0,
                chiesto: false,
            }))
        }),
    ) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("the mockup window could not start: {e}");
            1
        }
    }
}

/// The PNG writer of the mockup shots (the png crate already sits in
/// the graph).
#[cfg(feature = "mockup")]
fn salva_png(immagine: &eframe::egui::ColorImage, percorso: &std::path::Path) {
    let file = std::fs::File::create(percorso).expect("the shot opens");
    let mut enc = png::Encoder::new(
        std::io::BufWriter::new(file),
        immagine.width() as u32,
        immagine.height() as u32,
    );
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().expect("the header writes");
    let bytes: Vec<u8> = immagine.pixels.iter().flat_map(|p| p.to_array()).collect();
    writer.write_image_data(&bytes).expect("the shot writes");
}
