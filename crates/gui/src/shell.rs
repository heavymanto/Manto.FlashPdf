// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Strato 2 di I-13: il guscio nwg, sottile per contratto. Non
//! contiene logica di business: compone la richiesta dell'utente
//! nella [`Session`] (strato 1), presta il piano a un thread worker
//! che possiede l'`Engine` e gira `batch::run`, e riscolpisce quello
//! che il core decide. Il marshalling è timer-only a 30 ms (sonda T15
//! stadio 0: un risveglio per burst, zero perdite); la X è inerte
//! durante la corsa attiva (decisione del revisore); la status bar è
//! sempre accesa e racconta la corsa tramite [`Session::status_text`].

use std::cell::RefCell;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use native_windows_gui as nwg;

use batch::{BatchEvent, BatchPlan, BatchReport, ExistingFiles, Progress};
use engine::{Engine, EngineOptions};

#[cfg(all(test, feature = "smoke"))]
use crate::core::RowStatus;
use crate::core::{OutputChoice, RunState, Session, SessionOptions};
use crate::texts;

/// How often the UI thread wakes up to drain the worker channel
/// (sonda T15 stadio 0: 30 ms balances tail latency and wake-ups).
const TICK: Duration = Duration::from_millis(30);

/// What the worker thread sends to the UI thread.
enum ToUi {
    /// One batch event, in plan order (the coordinator of T14b
    /// already re-emits them ordered).
    Event(BatchEvent),
    /// The final report: it carries the fallback decisions the
    /// events do not, and it closes the run.
    Report(BatchReport),
    /// The worker could not build the engine (typed, shown once).
    EngineFailed(String),
    /// The run itself failed on a write (the rows keep their state).
    RunFailed(String),
}

/// The shell: every nwg control plus the session it presents. It
/// lives on the UI thread only; the worker never touches it.
pub struct Shell {
    // --- controls (nwg owns the windows; this owns the wrappers)
    window: nwg::Window,
    add_files: nwg::Button,
    add_folder: nwg::Button,
    refresh: nwg::Button,
    convert: nwg::Button,
    choose_output: nwg::Button,
    open_output: nwg::Button,
    /// The framed group that keeps the name filter and its options
    /// together in the action row (T15f D11).
    filter_group: nwg::Frame,
    filter_label: nwg::Label,
    pattern: nwg::TextInput,
    recursive: nwg::CheckBox,
    skip_existing: nwg::CheckBox,
    separate: nwg::RadioButton,
    merge: nwg::RadioButton,
    /// The framed group that keeps the destination and its options
    /// together (T15e D9).
    group: nwg::Frame,
    out_label: nwg::Label,
    list: nwg::ListView,
    bar: nwg::ProgressBar,
    status: nwg::RichLabel,
    tip: nwg::Tooltip,
    icon_font: nwg::Font,
    /// The family icon of the window (T15i, recycled from
    /// Manto.RustPad).
    family_icon: nwg::Icon,
    /// The green play triangle of Converti (T15i, built in memory).
    play_icon: nwg::Icon,
    timer: nwg::AnimationTimer,
    file_dialog: nwg::FileDialog,
    folder_dialog: nwg::FileDialog,
    save_dialog: nwg::FileDialog,

    // --- state
    /// The headless session (I-13 layer 1): every decision is here.
    session: Session,
    /// Plans handed to the worker.
    worker_tx: Sender<BatchPlan>,
    /// The worker channel the timer drains.
    ui_rx: Receiver<ToUi>,
    /// True from the convert click until the run resolves (the
    /// session flips to `Running` only on the first event).
    running: bool,
    /// When the current run started: the elapsed time of the summary
    /// line is measured here (T15e D10).
    run_started: Option<std::time::Instant>,
    /// The engine died at startup: converting is impossible.
    engine_dead: bool,
    /// The output to reveal with the explorer button.
    reveal: Option<PathBuf>,
    /// The language the surface speaks (T15k): English by default,
    /// swapped by the settings combo (T15m).
    tr: crate::texts::Catalog,
    /// The live theme (T15l): Light by default - today's look, no
    /// painter attached. Dark attaches the confined Win32 painter of
    /// `paint.rs`.
    theme: crate::theme::ThemeId,
    /// The dark painter, attached only while the theme is Dark.
    painter: Option<crate::paint::Painter>,
    /// The gear that opens the settings popup (T15m).
    settings_button: nwg::Button,
    /// The settings popup (T15m): a window of its own, built once,
    /// shown by the gear. Its children report to it, not to the main
    /// window (T15e law: the immediate parent hears the events).
    settings_window: nwg::Window,
    settings_lang_label: nwg::Label,
    lang_combo: nwg::ComboBox<String>,
    settings_theme_label: nwg::Label,
    theme_combo: nwg::ComboBox<String>,
    settings_ok: nwg::Button,
    settings_cancel: nwg::Button,
    /// Where the settings persist: next to the exe in production, a
    /// scratch path in the smoke lane (Sacra 2 isolation).
    settings_path: PathBuf,
}

impl Shell {
    /// Builds the window and spawns the worker (which builds the
    /// engine in the background: the font scan does not block the
    /// first paint). The settings persist next to the exe.
    fn build(session: Session) -> Result<Shell, nwg::NwgError> {
        Shell::build_with_settings(session, &crate::settings::Settings::path())
    }

    /// Builds with an explicit settings path: the production `build`
    /// passes the file next to the exe, the smoke lane a scratch file
    /// (a test must not read what another test wrote).
    fn build_with_settings(
        session: Session,
        settings_path: &std::path::Path,
    ) -> Result<Shell, nwg::NwgError> {
        // D28: the shell starts as the user left it. The settings
        // load BEFORE any control exists, so every string (the popup
        // title included - nwg has no window title setter) is born in
        // the saved language. A missing or broken file is the factory
        // default: the start never fails on it.
        let settings = crate::settings::Settings::load(settings_path);
        let (worker_tx, ui_rx) = spawn_worker();

        let mut shell = Shell {
            window: Default::default(),
            add_files: Default::default(),
            add_folder: Default::default(),
            refresh: Default::default(),
            convert: Default::default(),
            choose_output: Default::default(),
            open_output: Default::default(),
            filter_group: Default::default(),
            filter_label: Default::default(),
            pattern: Default::default(),
            recursive: Default::default(),
            skip_existing: Default::default(),
            separate: Default::default(),
            merge: Default::default(),
            group: Default::default(),
            out_label: Default::default(),
            list: Default::default(),
            bar: Default::default(),
            status: Default::default(),
            tip: Default::default(),
            icon_font: Default::default(),
            family_icon: Default::default(),
            play_icon: Default::default(),
            timer: Default::default(),
            file_dialog: Default::default(),
            folder_dialog: Default::default(),
            save_dialog: Default::default(),
            session,
            worker_tx,
            tr: crate::texts::Catalog::new(settings.lang),
            theme: crate::theme::ThemeId::DEFAULT,
            painter: None,
            settings_button: Default::default(),
            settings_window: Default::default(),
            settings_lang_label: Default::default(),
            lang_combo: Default::default(),
            settings_theme_label: Default::default(),
            theme_combo: Default::default(),
            settings_ok: Default::default(),
            settings_cancel: Default::default(),
            settings_path: settings_path.to_path_buf(),
            ui_rx,
            running: false,
            engine_dead: false,
            reveal: None,
            run_started: None,
        };

        // The typography of the restyling (D2/D5): the icon buttons
        // speak Segoe MDL2 Assets (the glyph is the text, zero
        // binary assets). Converti speaks with its green triangle
        // (T15i): the icon is code, not a font.
        nwg::Font::builder()
            .family(texts::ICON_FONT_FAMILY)
            .size(17)
            .build(&mut shell.icon_font)?;
        shell.family_icon = crate::icons::family_icon()?;
        shell.play_icon = crate::icons::play_icon()?;
        // The active language (T15k): English by default, one catalog
        // speaks for the whole surface.
        let tr = shell.tr;
        nwg::Window::builder()
            .flags(
                nwg::WindowFlags::WINDOW
                    | nwg::WindowFlags::MINIMIZE_BOX
                    | nwg::WindowFlags::MAXIMIZE_BOX
                    | nwg::WindowFlags::VISIBLE,
            )
            .size((920, 580))
            .position((110, 70))
            .title(&(texts::window_title()))
            .accept_files(true)
            .build(&mut shell.window)?;
        // The family icon (T15i): title bar and taskbar.
        shell.window.set_icon(Some(&shell.family_icon));

        nwg::Button::builder()
            // T15n (reviser): the triangle speaks alone. The nwg
            // ButtonBuilder defaults its text to "Button" and Win32
            // draws caption + icon together without BS_ICON - the
            // icon-only style and an empty caption keep the button
            // to the green triangle.
            .flags(
                nwg::ButtonFlags::VISIBLE
                    | nwg::ButtonFlags::TAB_STOP
                    | nwg::ButtonFlags::NOTIFY
                    | nwg::ButtonFlags::ICON,
            )
            .text("")
            .icon(Some(&shell.play_icon))
            .size((64, 40))
            .position((846, 5))
            .parent(&shell.window)
            .build(&mut shell.convert)?;

        // The gear (T15m): language and theme, one door. It sits
        // between the filter group and Converti, icon-only (MDL2
        // Setting glyph, the icon font is the icon).
        nwg::Button::builder()
            .text(texts::GLYPH_SETTINGS)
            .font(Some(&shell.icon_font))
            .size((36, 40))
            .position((802, 5))
            .parent(&shell.window)
            .build(&mut shell.settings_button)?;

        // The action group (T15f D11 + T15g D12): the open buttons and
        // the name filter live together in one framed block that owns
        // the row from the margin - inputs together, Converti and the
        // gear stay outside at the far right. The events of the
        // children reach the window handler (nwg subclasses every
        // descendant, T15e).
        nwg::Frame::builder()
            .flags(nwg::FrameFlags::VISIBLE | nwg::FrameFlags::BORDER)
            .size((788, 44))
            .position((10, 3))
            .parent(&shell.window)
            .build(&mut shell.filter_group)?;
        nwg::Button::builder()
            .text(texts::GLYPH_ADD_FILES)
            .font(Some(&shell.icon_font))
            .size((44, 32))
            .position((8, 7))
            .parent(&shell.filter_group)
            .build(&mut shell.add_files)?;
        nwg::Button::builder()
            .text(texts::GLYPH_ADD_FOLDER)
            .font(Some(&shell.icon_font))
            .size((44, 32))
            .position((56, 7))
            .parent(&shell.filter_group)
            .build(&mut shell.add_folder)?;
        nwg::Label::builder()
            .text(tr.filter_label())
            .size((80, 22))
            .position((112, 11))
            .parent(&shell.filter_group)
            .build(&mut shell.filter_label)?;
        nwg::TextInput::builder()
            .text("")
            .size((220, 24))
            .position((194, 9))
            .parent(&shell.filter_group)
            .build(&mut shell.pattern)?;
        nwg::Button::builder()
            .text(texts::GLYPH_REFRESH)
            .font(Some(&shell.icon_font))
            .size((36, 28))
            .position((420, 7))
            .parent(&shell.filter_group)
            .build(&mut shell.refresh)?;
        nwg::CheckBox::builder()
            .text(tr.recursive())
            .size((200, 26))
            .position((464, 9))
            .parent(&shell.filter_group)
            .build(&mut shell.recursive)?;

        nwg::ListView::builder()
            .list_style(nwg::ListViewStyle::Detailed)
            .size((900, 326))
            .position((10, 56))
            .parent(&shell.window)
            .build(&mut shell.list)?;
        // Latent defect found by the T15k RED: without an explicit
        // style the nwg ListView stays in Icon mode - the columns we
        // insert do not exist, the items show as icon labels. The
        // builder also force-adds LVS_NOCOLUMNHEADER: strip it so the
        // headers of the table are visible.
        shell.list.set_headers_enabled(true);
        shell
            .list
            .insert_column(column(0, tr.column_document(), COLUMN_WIDTHS[0]));
        shell
            .list
            .insert_column(column(1, tr.column_status(), COLUMN_WIDTHS[1]));
        shell
            .list
            .insert_column(column(2, tr.column_time(), COLUMN_WIDTHS[2]));
        shell
            .list
            .insert_column(column(3, tr.column_reasons(), COLUMN_WIDTHS[3]));

        // The output group (T15e D9): the destination and its options
        // live together in one framed block under the list. The
        // events of the children reach the window handler: nwg
        // subclasses every descendant (EnumChildWindows).
        nwg::Frame::builder()
            .flags(nwg::FrameFlags::VISIBLE | nwg::FrameFlags::BORDER)
            .size((900, 84))
            .position((10, 388))
            .parent(&shell.window)
            .build(&mut shell.group)?;
        nwg::Label::builder()
            .text(tr.output_none())
            .size((830, 22))
            .position((12, 12))
            .parent(&shell.group)
            .build(&mut shell.out_label)?;
        nwg::Button::builder()
            .text(texts::GLYPH_CHOOSE_OUTPUT)
            .font(Some(&shell.icon_font))
            .size((44, 30))
            .position((842, 8))
            .parent(&shell.group)
            .build(&mut shell.choose_output)?;
        nwg::RadioButton::builder()
            .text(tr.separate())
            .size((180, 26))
            .position((12, 46))
            .check_state(nwg::RadioButtonState::Checked)
            .parent(&shell.group)
            .build(&mut shell.separate)?;
        nwg::RadioButton::builder()
            .text(tr.merge())
            .size((180, 26))
            .position((196, 46))
            .parent(&shell.group)
            .build(&mut shell.merge)?;
        nwg::CheckBox::builder()
            .text(tr.skip_existing())
            .size((250, 26))
            .position((390, 46))
            .parent(&shell.group)
            .build(&mut shell.skip_existing)?;

        // The progress row and the always-on status line (D5/D6).
        nwg::ProgressBar::builder()
            .size((844, 22))
            .position((10, 490))
            .parent(&shell.window)
            .build(&mut shell.bar)?;
        nwg::Button::builder()
            .text(texts::GLYPH_OPEN_OUTPUT)
            .font(Some(&shell.icon_font))
            .size((44, 30))
            .position((866, 486))
            .parent(&shell.window)
            .build(&mut shell.open_output)?;
        shell.open_output.set_enabled(false);

        nwg::RichLabel::builder()
            .text("")
            .size((900, 30))
            .position((0, 540))
            .parent(&shell.window)
            .build(&mut shell.status)?;

        nwg::AnimationTimer::builder()
            .parent(&shell.window)
            .interval(TICK)
            .active(true)
            .build(&mut shell.timer)?;

        nwg::FileDialog::builder()
            .action(nwg::FileDialogAction::Open)
            .multiselect(true)
            .filters(tr.open_docx_filters())
            .build(&mut shell.file_dialog)?;
        nwg::FileDialog::builder()
            .action(nwg::FileDialogAction::OpenDirectory)
            .build(&mut shell.folder_dialog)?;
        nwg::FileDialog::builder()
            .action(nwg::FileDialogAction::Save)
            .filters(tr.save_pdf_filters())
            .build(&mut shell.save_dialog)?;

        // One tooltip control carries the explanation of every
        // icon-only button (D2): the languages hook here, not in the
        // layout.
        nwg::Tooltip::builder().build(&mut shell.tip)?;
        shell.tip.register(&shell.add_files, tr.add_files_tip());
        shell.tip.register(&shell.add_folder, tr.add_folder_tip());
        shell.tip.register(&shell.refresh, tr.refresh_tip());
        shell.tip.register(&shell.convert, tr.convert_tip());
        shell
            .tip
            .register(&shell.choose_output, tr.choose_output_tip());
        shell.tip.register(&shell.open_output, tr.open_output_tip());
        shell
            .tip
            .register(&shell.settings_button, tr.settings_tip());

        // The settings popup (T15m): born invisible, the gear shows
        // it. The combos draft; nothing applies until OK (the
        // RustPad law, verbale passo 0). Its own window: the children
        // report to it and its handler is bound beside the main one.
        nwg::Window::builder()
            .flags(nwg::WindowFlags::WINDOW)
            .size((320, 170))
            .position((360, 300))
            .title(tr.settings_title())
            .build(&mut shell.settings_window)?;
        nwg::Label::builder()
            .text(tr.settings_language())
            .size((80, 22))
            .position((12, 16))
            .parent(&shell.settings_window)
            .build(&mut shell.settings_lang_label)?;
        nwg::ComboBox::builder()
            .size((200, 200))
            .position((100, 12))
            .parent(&shell.settings_window)
            .build(&mut shell.lang_combo)?;
        nwg::Label::builder()
            .text(tr.settings_theme())
            .size((80, 22))
            .position((12, 60))
            .parent(&shell.settings_window)
            .build(&mut shell.settings_theme_label)?;
        nwg::ComboBox::builder()
            .size((200, 200))
            .position((100, 56))
            .parent(&shell.settings_window)
            .build(&mut shell.theme_combo)?;
        nwg::Button::builder()
            .text(tr.settings_ok())
            .size((90, 30))
            .position((110, 110))
            .parent(&shell.settings_window)
            .build(&mut shell.settings_ok)?;
        nwg::Button::builder()
            .text(tr.settings_cancel())
            .size((90, 30))
            .position((210, 110))
            .parent(&shell.settings_window)
            .build(&mut shell.settings_cancel)?;

        // The saved language reaches the session too (the status line
        // speaks it), then the theme (the painter can attach: the
        // popup window is already built - D29).
        shell.session.set_language(settings.lang);
        if settings.theme != crate::theme::ThemeId::DEFAULT {
            shell.set_theme(settings.theme)?;
        }

        Ok(shell)
    }

    // --- composition (the shell decides WHAT to ask, never HOW)

    /// Adds explicit documents through the file dialog.
    fn on_add_files(&mut self) {
        if self.file_dialog.run(Some(&self.window)) {
            match self.file_dialog.get_selected_items() {
                Ok(items) => {
                    let paths: Vec<PathBuf> = items.into_iter().map(PathBuf::from).collect();
                    self.add(&paths);
                }
                Err(error) => modal_error(&format!("the selection failed: {error}")),
            }
        }
    }

    /// Adds a folder (discovered with the current options).
    fn on_add_folder(&mut self) {
        if self.folder_dialog.run(Some(&self.window)) {
            match self.folder_dialog.get_selected_item() {
                Ok(item) => self.add(&[PathBuf::from(item)]),
                Err(error) => modal_error(&format!("the selection failed: {error}")),
            }
        }
    }

    /// The shared add path of the dialog and the drag&drop.
    fn add(&mut self, paths: &[PathBuf]) {
        if let Err(error) = self.session.add_paths(paths) {
            modal_error(&match error {
                crate::core::GuiError::InvalidRoot(path) => self.tr.msg_invalid_root(&path),
                crate::core::GuiError::InvalidPattern(message) => {
                    self.tr.msg_invalid_pattern(&message)
                }
            });
        }
        self.repaint();
    }

    /// Re-scans the folder rows with the current filter (D3): the
    /// explicit refresh of the "filter as a view" law.
    fn on_refresh(&mut self) {
        if let Err(error) = self.session.refresh() {
            modal_error(&match error {
                crate::core::GuiError::InvalidRoot(path) => self.tr.msg_invalid_root(&path),
                crate::core::GuiError::InvalidPattern(message) => {
                    self.tr.msg_invalid_pattern(&message)
                }
            });
        }
        self.repaint();
    }

    /// Reads the option controls into the session (they shape future
    /// folder adds; the skip policy also re-anchors the separate
    /// output, a composition choice of the shell, not core logic).
    fn on_options(&mut self) {
        let pattern_text = self.pattern.text().trim().to_owned();
        self.session.set_options(SessionOptions {
            pattern: if pattern_text.is_empty() {
                None
            } else {
                Some(pattern_text)
            },
            recursive: self.recursive.check_state() == nwg::CheckBoxState::Checked,
            existing: self.policy_from_checks(),
        });
        // The skip policy must reach the current separate output too
        // (the core anchors it once): re-issue it with the same dir.
        if let Some(OutputChoice::Separate { dir, .. }) = self.session.output().cloned() {
            self.session.set_output(OutputChoice::Separate {
                dir,
                existing: self.policy_from_checks(),
            });
        }
        self.repaint();
    }

    /// The collision policy the checkboxes ask for.
    fn policy_from_checks(&self) -> ExistingFiles {
        match self.skip_existing.check_state() {
            nwg::CheckBoxState::Checked => ExistingFiles::Skip,
            _ => ExistingFiles::Overwrite,
        }
    }

    /// Switches the output mode. The merge path defaults to the
    /// current directory plus `merged.pdf`; "Choose output..." refines.
    fn on_mode(&mut self) {
        let merging = self.merge.check_state() == nwg::RadioButtonState::Checked;
        if merging {
            if !matches!(self.session.output(), Some(OutputChoice::Merge { .. })) {
                let dir = self.current_dir();
                let file = dir
                    .unwrap_or_else(|| PathBuf::from("merged.pdf"))
                    .join("merged.pdf");
                self.session.set_output(OutputChoice::Merge { file });
            }
        } else if !matches!(self.session.output(), Some(OutputChoice::Separate { .. })) {
            let dir = self.current_dir().unwrap_or_default();
            self.session.set_output(OutputChoice::Separate {
                dir,
                existing: self.policy_from_checks(),
            });
        }
        self.repaint();
    }

    /// Chooses the output explicitly: a directory for the separate
    /// mode, a PDF file for the merge.
    fn on_choose_output(&mut self) {
        let merging = self.merge.check_state() == nwg::RadioButtonState::Checked;
        if merging {
            if self.save_dialog.run(Some(&self.window)) {
                match self.save_dialog.get_selected_item() {
                    Ok(item) => {
                        let mut file = PathBuf::from(item);
                        if file.extension().is_none() {
                            file.set_extension("pdf");
                        }
                        self.session.set_output(OutputChoice::Merge { file });
                        self.repaint();
                    }
                    Err(error) => modal_error(&format!("the selection failed: {error}")),
                }
            }
        } else if self.folder_dialog.run(Some(&self.window)) {
            match self.folder_dialog.get_selected_item() {
                Ok(item) => {
                    self.session.set_output(OutputChoice::Separate {
                        dir: PathBuf::from(item),
                        existing: self.policy_from_checks(),
                    });
                    self.repaint();
                }
                Err(error) => modal_error(&format!("the selection failed: {error}")),
            }
        }
    }

    /// Starts the run: the plan goes to the worker, the events come
    /// back through the channel, the timer applies them.
    fn on_convert(&mut self) {
        if self.running || self.engine_dead {
            return;
        }
        let Some(plan) = self.session.plan() else {
            modal_info(texts::TITLE, self.tr.msg_no_documents());
            return;
        };
        if plan.entries.is_empty() {
            modal_info(texts::TITLE, self.tr.msg_empty_plan());
            return;
        }
        let plan = plan.clone();
        if self.worker_tx.send(plan).is_err() {
            modal_error(self.tr.msg_worker_gone());
            return;
        }
        self.running = true;
        self.session.start_run();
        self.reveal = None;
        self.run_started = Some(std::time::Instant::now());
        self.open_output.set_enabled(false);
        self.set_controls_running(true);
        self.repaint();
    }

    /// Reveals the first output (or the merged PDF) in the explorer.
    fn on_open_output(&mut self) {
        if let Some(path) = self.reveal.clone() {
            let _ = Command::new("explorer")
                .arg(format!("/select,{}", path.display()))
                .spawn();
        }
    }

    // --- marshalling

    /// Swaps the language of the whole surface (T15k): the session
    /// follows, and every control re-speaks without a rebuild -
    /// labels, options, list columns, tooltips, dialogs, the output
    /// row; the status line re-derives at the next repaint. The
    /// settings popup (T15m) flips this switch on OK; the build flips
    /// it when the saved language is not the default.
    fn set_language(&mut self, lang: crate::lang::Lang) {
        if self.tr.lang() == lang {
            return;
        }
        self.tr = crate::texts::Catalog::new(lang);
        self.session.set_language(lang);
        self.filter_label.set_text(self.tr.filter_label());
        self.recursive.set_text(self.tr.recursive());
        self.separate.set_text(self.tr.separate());
        self.merge.set_text(self.tr.merge());
        self.skip_existing.set_text(self.tr.skip_existing());
        for (index, width) in COLUMN_WIDTHS.into_iter().enumerate() {
            let text = match index {
                0 => self.tr.column_document(),
                1 => self.tr.column_status(),
                2 => self.tr.column_time(),
                _ => self.tr.column_reasons(),
            };
            self.list
                .update_column(index, column(index as i32, text, width));
        }
        self.tip
            .set_text(&self.add_files.handle, self.tr.add_files_tip());
        self.tip
            .set_text(&self.add_folder.handle, self.tr.add_folder_tip());
        self.tip
            .set_text(&self.refresh.handle, self.tr.refresh_tip());
        self.tip
            .set_text(&self.convert.handle, self.tr.convert_tip());
        self.tip
            .set_text(&self.choose_output.handle, self.tr.choose_output_tip());
        self.tip
            .set_text(&self.open_output.handle, self.tr.open_output_tip());
        self.tip
            .set_text(&self.settings_button.handle, self.tr.settings_tip());
        let _ = self.file_dialog.set_filters(self.tr.open_docx_filters());
        let _ = self.save_dialog.set_filters(self.tr.save_pdf_filters());
        self.repaint();
    }

    /// The live theme (T15l).
    pub fn theme(&self) -> crate::theme::ThemeId {
        self.theme
    }

    /// Swaps the theme of the whole surface (T15l): Light is today's
    /// look - no painter, not a pixel moves; Dark attaches the
    /// confined Win32 painter (the window, the statics and the input
    /// go semi-dark) while the list and the status line follow their
    /// palettes through the nwg setters. The settings popup (T15m)
    /// flips this switch on OK; the build flips it when the saved
    /// theme is not the default.
    pub fn set_theme(&mut self, theme: crate::theme::ThemeId) -> Result<(), nwg::NwgError> {
        if self.theme == theme {
            return Ok(());
        }
        let palette = theme.palette();
        match theme {
            crate::theme::ThemeId::Dark => {
                let mut painter = crate::paint::Painter::new(&palette);
                // D29: the painter follows the settings popup too -
                // its labels speak light on the dark surface. The
                // combos stay system-drawn (declared lacuna).
                painter.attach(
                    &[&self.window, &self.settings_window],
                    &[&self.filter_group, &self.group],
                    &palette,
                )?;
                self.painter = Some(painter);
            }
            crate::theme::ThemeId::Light => {
                // The Drop unbinds the hooks and frees the brush: the
                // statics and the window fall back to the system
                // colors on their own.
                self.painter = None;
            }
        }
        self.theme = theme;
        self.list
            .set_background_color(palette.surface[0], palette.surface[1], palette.surface[2]);
        self.list
            .set_text_color(palette.text[0], palette.text[1], palette.text[2]);
        self.status.set_background_color(palette.surface);
        crate::paint::refresh(&self.window);
        crate::paint::refresh(&self.settings_window);
        self.repaint();
        Ok(())
    }

    // --- the settings popup (T15m) ---

    /// Opens the settings popup: the combos draft the current
    /// language and theme in the language the surface speaks.
    /// Nothing applies until OK (the RustPad law, D26).
    fn on_settings(&mut self) {
        let languages: Vec<String> = crate::lang::Lang::ALL
            .iter()
            .map(|lang| lang.name().to_owned())
            .collect();
        let themes: Vec<String> = crate::theme::ThemeId::ALL
            .iter()
            .map(|theme| self.tr.settings_theme_name(*theme).to_owned())
            .collect();
        self.lang_combo.set_collection(languages);
        self.theme_combo.set_collection(themes);
        let lang = self.tr.lang();
        self.lang_combo
            .set_selection(crate::lang::Lang::ALL.iter().position(|l| *l == lang));
        self.theme_combo.set_selection(
            crate::theme::ThemeId::ALL
                .iter()
                .position(|t| *t == self.theme),
        );
        self.settings_window.set_visible(true);
    }

    /// OK: the draft applies - the language, then the theme - and
    /// persists next to the exe. A failed save is silent: the
    /// settings are a courtesy, not a contract (D27).
    fn confirm_settings(&mut self) {
        let lang = self
            .lang_combo
            .selection()
            .and_then(|index| crate::lang::Lang::ALL.get(index).copied())
            .unwrap_or(crate::lang::Lang::DEFAULT);
        let theme = self
            .theme_combo
            .selection()
            .and_then(|index| crate::theme::ThemeId::ALL.get(index).copied())
            .unwrap_or(crate::theme::ThemeId::DEFAULT);
        self.close_settings();
        self.set_language(lang);
        if let Err(error) = self.set_theme(theme) {
            modal_error(&format!("the theme could not switch: {error}"));
        }
        let settings = crate::settings::Settings { lang, theme };
        let _ = crate::settings::Settings::save(&self.settings_path, &settings);
    }

    /// Cancel or X: the draft dies, nothing applies.
    fn close_settings(&mut self) {
        self.settings_window.set_visible(false);
    }

    /// Drains the worker channel (one timer tick) and repaints if
    /// anything arrived.
    fn drain(&mut self) {
        let mut applied = false;
        loop {
            match self.ui_rx.try_recv() {
                Ok(ToUi::Event(event)) => {
                    self.session.apply(event);
                    applied = true;
                }
                Ok(ToUi::Report(report)) => {
                    self.session.apply_report(&report);
                    applied = true;
                    self.finish_run();
                }
                Ok(ToUi::EngineFailed(message)) => {
                    self.engine_dead = true;
                    self.running = false;
                    self.set_controls_running(false);
                    self.convert.set_enabled(false);
                    modal_error(&self.tr.msg_engine_failed(&message));
                    self.repaint();
                }
                Ok(ToUi::RunFailed(message)) => {
                    self.running = false;
                    self.set_controls_running(false);
                    modal_error(&self.tr.msg_run_failed(&message));
                    self.repaint();
                }
                Err(_) => break,
            }
        }
        if applied {
            self.repaint();
        }
    }

    /// The run resolved: re-enable the composition and point the
    /// explorer button at the first output.
    fn finish_run(&mut self) {
        self.running = false;
        self.set_controls_running(false);
        if let Some(started) = self.run_started.take() {
            self.session
                .set_run_elapsed(started.elapsed().as_millis() as u64);
        }
        self.reveal = match self.session.plan() {
            Some(plan) => match &plan.output {
                batch::OutputMode::Merge { file } => Some(file.clone()),
                batch::OutputMode::SeparateFiles { .. } => {
                    plan.entries.first().map(|entry| entry.output.clone())
                }
            },
            None => None,
        };
        self.open_output.set_enabled(self.reveal.is_some());
    }

    // --- presentation

    /// Enables or disables every composition control around a run.
    fn set_controls_running(&mut self, running: bool) {
        let enabled = !running;
        self.add_files.set_enabled(enabled);
        self.add_folder.set_enabled(enabled);
        self.refresh.set_enabled(enabled);
        self.convert.set_enabled(enabled);
        self.choose_output.set_enabled(enabled);
        self.pattern.set_enabled(enabled);
        self.recursive.set_enabled(enabled);
        self.skip_existing.set_enabled(enabled);
        self.separate.set_enabled(enabled);
        self.merge.set_enabled(enabled);
    }

    /// Scolpisce la sessione nei controlli: righe, barra, linea di
    /// stato. Zero decisioni qui: tutto viene dal core.
    fn repaint(&mut self) {
        let rows = self.session.rows();
        while self.list.len() < rows.len() {
            let index = self.list.len() as i32;
            self.list.insert_item(nwg::InsertListViewItem {
                index: Some(index),
                column_index: 0,
                text: Some(String::new()),
            });
        }
        // A refresh can shrink the view (T15d D3: the filter as a
        // view): the extra rows go away, the survivors keep their
        // place.
        while self.list.len() > rows.len() {
            self.list.remove_item(self.list.len() - 1);
        }
        for (i, row) in rows.iter().enumerate() {
            let time = row.ms.map(|ms| format!("{ms} ms")).unwrap_or_default();
            let cells = [
                Some(row.name.clone()),
                Some(self.tr.row_status(&row.status).to_owned()),
                Some(time),
                row.reason.clone(),
            ];
            for (column, text) in cells.into_iter().enumerate() {
                self.list.update_item(
                    i,
                    nwg::InsertListViewItem {
                        index: Some(i as i32),
                        column_index: column as i32,
                        text,
                    },
                );
            }
        }

        let progress = self.session.progress();
        let waiting_merge = progress.state == RunState::Running && progress.done == progress.total;
        if waiting_merge {
            // Every entry resolved but the run is still open: the
            // merge (or the last paint) is in flight.
            self.bar.set_marquee(true, 30);
        } else {
            self.bar.set_marquee(false, 30);
            self.bar.set_range(0..progress.total.max(1) as u32);
            self.bar.set_pos(progress.done as u32);
        }

        self.status.set_text(&self.session.status_text());
        // The color of the line follows the same law the core
        // decides for the sentence (D5), spoken in the palette of the
        // live theme (T15l): the format is re-applied after every
        // text change, the rich edit resets it.
        let color = self
            .theme
            .palette()
            .status_color(self.session.status_state());
        self.status.set_char_format(
            0..self.status.len(),
            &nwg::CharFormat {
                text_color: Some(color),
                ..Default::default()
            },
        );
        self.out_label
            .set_text(&self.tr.output_row(self.session.output()));
    }

    /// Recomputes every control position from the client size
    /// (`Window::size` is the client rect in nwg).
    fn relayout(&mut self) {
        let (w, h) = self.window.size();
        let (w, h) = (w as i32, h as i32);
        const M: i32 = 10;

        // The action group (T15f D11 + T15g D12): one framed block
        // owns the row from the margin - open buttons, then the
        // filter - and the gear and Converti stay outside at the far
        // right. The children are positioned relative to the group.
        let fw = (w - 2 * M - 36 - 6 - 64 - 8).max(480);
        self.filter_group.set_position(M, 3);
        self.filter_group.set_size(fw as u32, 44);
        self.add_files.set_position(8, 7);
        self.add_files.set_size(44, 32);
        self.add_folder.set_position(56, 7);
        self.add_folder.set_size(44, 32);
        self.filter_label.set_position(112, 11);
        self.filter_label.set_size(80, 22);
        self.pattern.set_position(194, 9);
        self.pattern.set_size(220, 24);
        self.refresh.set_position(420, 7);
        self.refresh.set_size(36, 28);
        self.recursive.set_position(464, 9);
        self.recursive.set_size((fw - 464 - 8).max(60) as u32, 26);
        self.settings_button.set_position(w - M - 64 - 6 - 36, 5);
        self.settings_button.set_size(36, 40);
        self.convert.set_position(w - M - 64, 5);
        self.convert.set_size(64, 40);

        // The list, from the action row to the output group: it
        // gains the row the filter has left (T15f D11).
        let top = 56;
        let bottom = h - 200;
        self.list.set_position(M, top);
        self.list
            .set_size((w - 2 * M) as u32, (bottom - top).max(80) as u32);

        // The output group (T15e D9): one framed block, the children
        // positioned relative to it.
        self.group.set_position(M, h - 192);
        self.group.set_size((w - 2 * M) as u32, 84);
        let gw = w - 2 * M;
        self.out_label.set_position(12, 12);
        self.out_label.set_size((gw - 12 - 58) as u32, 22);
        self.choose_output.set_position(gw - 58, 8);
        self.choose_output.set_size(44, 30);
        self.separate.set_position(12, 46);
        self.separate.set_size(180, 26);
        self.merge.set_position(196, 46);
        self.merge.set_size(180, 26);
        self.skip_existing.set_position(390, 46);
        self.skip_existing.set_size(250, 26);

        // The progress row.
        self.bar.set_position(M, h - 92);
        self.bar.set_size((w - 2 * M - 52).max(200) as u32, 22);
        self.open_output.set_position(w - M - 44, h - 96);
        self.open_output.set_size(44, 30);

        // The status line docks at the very bottom, full width: it
        // is always on, colored (D5), and always tells the run (the
        // nwg StatusBar control is unusable here - its
        // `hook_parent_resize` fails on every nwg window, evidence
        // `TMP\t15\smoke\sbprobe`).
        self.status.set_position(0, h - 36);
        self.status.set_size(w as u32, 30);
    }

    /// The directory the current output is anchored at.
    fn current_dir(&self) -> Option<PathBuf> {
        match self.session.output() {
            Some(OutputChoice::Separate { dir, .. }) => Some(dir.clone()),
            Some(OutputChoice::Merge { file }) => file.parent().map(|p| p.to_owned()),
            None => None,
        }
    }
}

/// The window entry point: build, bind, dispatch until the user
/// closes the window (the X is inert while a run is active).
pub fn run() -> Result<(), String> {
    nwg::init().map_err(|e| format!("the window system could not start: {e}"))?;
    nwg::enable_visual_styles();

    let session = Session::new(SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    let shell = Shell::build(session).map_err(|e| format!("the window could not build: {e}"))?;
    let shell = Rc::new(RefCell::new(shell));
    let handlers = bind_shell(&shell);
    {
        let mut shell = shell.borrow_mut();
        shell.relayout();
        shell.repaint();
    }
    nwg::dispatch_thread_events();
    for handler in handlers {
        nwg::unbind_event_handler(&handler);
    }
    Ok(())
}

/// Binds the shell to its window events. `try_borrow_mut` on every
/// event: a modal dialog pumps messages and can re-enter the
/// handler, and a re-entrant tick is skippable, not a panic.
/// Returns every handler it bound: the main window's and the
/// settings popup's (a window of its own, T15m).
fn bind_shell(shell: &Rc<RefCell<Shell>>) -> Vec<nwg::EventHandler> {
    let shell_handle = shell.clone();
    let window = shell.borrow().window.handle;
    let add_files = shell.borrow().add_files.handle;
    let add_folder = shell.borrow().add_folder.handle;
    let refresh = shell.borrow().refresh.handle;
    let convert = shell.borrow().convert.handle;
    let choose_output = shell.borrow().choose_output.handle;
    let open_output = shell.borrow().open_output.handle;
    let settings_button = shell.borrow().settings_button.handle;
    let pattern = shell.borrow().pattern.handle;
    let recursive = shell.borrow().recursive.handle;
    let skip_existing = shell.borrow().skip_existing.handle;
    let separate = shell.borrow().separate.handle;
    let merge = shell.borrow().merge.handle;
    let timer = shell.borrow().timer.handle;

    let main_handler = nwg::full_bind_event_handler(&window, move |event, data, handle| {
        let Ok(mut shell) = shell_handle.try_borrow_mut() else {
            return;
        };
        match event {
            nwg::Event::OnButtonClick => {
                if handle == add_files {
                    shell.on_add_files();
                } else if handle == add_folder {
                    shell.on_add_folder();
                } else if handle == refresh {
                    shell.on_refresh();
                } else if handle == convert {
                    shell.on_convert();
                } else if handle == settings_button {
                    shell.on_settings();
                } else if handle == choose_output {
                    shell.on_choose_output();
                } else if handle == open_output {
                    shell.on_open_output();
                } else if handle == recursive || handle == skip_existing {
                    shell.on_options();
                } else if handle == separate || handle == merge {
                    shell.on_mode();
                }
            }
            nwg::Event::OnTextInput => {
                if handle == pattern {
                    shell.on_options();
                }
            }
            nwg::Event::OnTimerTick => {
                if handle == timer {
                    shell.drain();
                }
            }
            nwg::Event::OnWindowClose => {
                // The X is inert while a run is active (reviser
                // decision: no torn runs, no queue).
                if !shell.running && shell.session.progress().state != RunState::Running {
                    nwg::stop_thread_dispatch();
                }
            }
            nwg::Event::OnResize => {
                if handle == window {
                    shell.relayout();
                }
            }
            nwg::Event::OnFileDrop => {
                if let nwg::EventData::OnFileDrop(drop) = data {
                    let paths: Vec<PathBuf> = drop.files().into_iter().map(PathBuf::from).collect();
                    shell.add(&paths);
                }
            }
            _ => {}
        }
    });

    // The settings popup hears its own children (T15e law: the
    // immediate parent). OK applies, Cancel and the X throw the
    // draft away - and the X of the popup must NOT stop the whole
    // dispatch loop.
    let shell_handle = shell.clone();
    let settings_window = shell.borrow().settings_window.handle;
    let settings_ok = shell.borrow().settings_ok.handle;
    let settings_cancel = shell.borrow().settings_cancel.handle;
    let popup_handler = nwg::full_bind_event_handler(&settings_window, move |event, _, handle| {
        let Ok(mut shell) = shell_handle.try_borrow_mut() else {
            return;
        };
        match event {
            nwg::Event::OnButtonClick => {
                if handle == settings_ok {
                    shell.confirm_settings();
                } else if handle == settings_cancel {
                    shell.close_settings();
                }
            }
            nwg::Event::OnWindowClose => {
                shell.close_settings();
            }
            _ => {}
        }
    });

    vec![main_handler, popup_handler]
}

/// Spawns the worker that owns the engine (I-13: built once, lent to
/// every run, never cloned) and runs the plans the UI thread sends.
fn spawn_worker() -> (Sender<BatchPlan>, Receiver<ToUi>) {
    let (ui_tx, ui_rx) = channel::<ToUi>();
    let (worker_tx, worker_rx) = channel::<BatchPlan>();
    thread::spawn(move || {
        let engine = match Engine::new(&EngineOptions::default()) {
            Ok(engine) => engine,
            Err(error) => {
                let _ = ui_tx.send(ToUi::EngineFailed(error.to_string()));
                return;
            }
        };
        for plan in worker_rx {
            let progress = UiProgress {
                sender: ui_tx.clone(),
            };
            match batch::run(&engine, &plan, &progress) {
                Ok(report) => {
                    let _ = ui_tx.send(ToUi::Report(report));
                }
                Err(error) => {
                    let _ = ui_tx.send(ToUi::RunFailed(error.to_string()));
                }
            }
        }
    });
    (worker_tx, ui_rx)
}

/// The worker-side progress: every batch event becomes one channel
/// message, in plan order.
struct UiProgress {
    sender: Sender<ToUi>,
}

impl Progress for UiProgress {
    fn event(&self, event: BatchEvent) {
        let _ = self.sender.send(ToUi::Event(event));
    }
}

/// The list column widths (T15d): shared by the build and the
/// re-translation (T15k) so a language switch never moves a pixel.
const COLUMN_WIDTHS: [i32; 4] = [280, 110, 90, 400];

/// One list view column.
fn column(index: i32, text: &str, width: i32) -> nwg::InsertListViewColumn {
    nwg::InsertListViewColumn {
        index: Some(index),
        fmt: None,
        width: Some(width),
        text: Some(text.to_owned()),
    }
}

/// A modal error (the shell reports, it never decides). The message
/// box pumps messages: the handler re-enters through `try_borrow_mut`
/// and skips, it never panics.
fn modal_error(message: &str) {
    nwg::error_message(texts::TITLE, message);
}

/// A modal information.
fn modal_info(title: &str, message: &str) {
    nwg::simple_message(title, message);
}

#[cfg(all(test, feature = "smoke"))]
mod smoke_tests {
    //! Smoke test del guscio (gate 2 di T15, slow lane sul banco:
    //! serve un desktop). Tre percorsi: la finestra costruisce e
    //! pompa messaggi senza crash; il repaint segue una corsa
    //! sintetica; il worker vero riporta un errore tipizzato su un
    //! finto documento. Ogni test possiede la propria scratch
    //! directory (Sacra 2: isolamento totale).

    use super::*;
    use crate::texts;
    use std::fs;
    use std::sync::Mutex;

    /// The tests share one desktop: they run one at a time (a failed
    /// lock would be flakiness, Sacra 2.10). `nwg::init` is called
    /// per thread: it initializes COM for the thread that pumps
    /// (S_FALSE on an already-initialized thread is fine).
    static SERIAL: Mutex<()> = Mutex::new(());

    fn init_nwg() {
        nwg::init().expect("nwg init");
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gui-smoke-{}-{}", tag, std::process::id()));
        fs::create_dir_all(&dir).expect("the scratch directory builds");
        dir
    }

    fn placeholder_docx(dir: &std::path::Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, b"not a real docx").expect("the placeholder writes");
        path
    }

    fn empty_session() -> Session {
        Session::new(SessionOptions {
            pattern: None,
            recursive: false,
            existing: ExistingFiles::Overwrite,
        })
    }

    /// Drives the dispatch loop for a bounded time: a stopper timer
    /// stops itself after `ticks` and closes the loop (the handler
    /// binds to the window: the timers have no HWND of their own).
    fn pump(shell: &Rc<RefCell<Shell>>, ticks: u64) {
        let mut stopper = nwg::AnimationTimer::default();
        nwg::AnimationTimer::builder()
            .parent(&shell.borrow().window)
            .interval(Duration::from_millis(30))
            .max_tick(Some(ticks))
            .active(true)
            .build(&mut stopper)
            .expect("the stopper builds");
        let stopper_handle = stopper.handle;
        let window = shell.borrow().window.handle;
        let handler = nwg::full_bind_event_handler(&window, move |event, _, handle| {
            if event == nwg::Event::OnTimerStop && handle == stopper_handle {
                nwg::stop_thread_dispatch();
            }
        });
        nwg::dispatch_thread_events();
        nwg::unbind_event_handler(&handler);
    }

    #[test]
    fn window_builds_and_pumps() {
        let _guard = SERIAL.lock().unwrap();
        init_nwg();
        let shell = Shell::build(empty_session()).expect("the shell builds");
        let shell = Rc::new(RefCell::new(shell));
        let handlers = bind_shell(&shell);
        {
            let mut shell = shell.borrow_mut();
            shell.relayout();
            shell.repaint();
            // NOTE: no manual set_visible here - the production window
            // must show itself (this fixture used to mask the missing
            // VISIBLE flag, found by the reviser double-clicking the
            // release exe).
        }
        pump(&shell, 10);
        for handler in handlers {
            nwg::unbind_event_handler(&handler);
        }
        let shell = shell.borrow();
        assert!(
            shell.window.visible(),
            "the production window is visible right after the build"
        );
        assert!(shell.window.handle.hwnd().is_some());
        assert!(shell.list.handle.hwnd().is_some());
        assert!(shell.bar.handle.hwnd().is_some());
        assert!(shell.status.handle.hwnd().is_some());
        assert!(
            !shell.status.text().is_empty(),
            "the status line is always on: {}",
            shell.status.text()
        );
        // T15k: the surface speaks English by default (the reviser's
        // ratified default language).
        let tr = shell.tr;
        assert_eq!(shell.recursive.text(), tr.recursive());
        assert_eq!(shell.skip_existing.text(), tr.skip_existing());
        assert_eq!(shell.separate.text(), tr.separate());
        assert_eq!(shell.merge.text(), tr.merge());
        assert_eq!(shell.filter_label.text(), tr.filter_label());
        // T15e D8 + T15i: Converti is icon-only - now a green play
        // triangle built in memory, pinned by its image.
        let mut bitmap = None;
        let mut icon = None;
        shell.convert.image(&mut bitmap, &mut icon);
        assert!(
            icon.is_some(),
            "Converti carries the green play icon, not a text glyph"
        );
        // T15n (reviser, 19 nov): the triangle speaks alone - no
        // caption next to it. The nwg ButtonBuilder defaults its text
        // to "Button" and without BS_ICON Win32 draws caption + icon
        // together; the icon-only style plus the empty caption is the
        // law.
        assert!(
            shell.convert.text().is_empty(),
            "Converti carries no caption: {:?}",
            shell.convert.text()
        );
        // T15i: the window carries the family icon (recycled from
        // Manto.RustPad).
        assert!(
            shell.window.icon().is_some(),
            "the window carries the family icon"
        );
        // T15e D9: the destination and its options live in one group.
        assert!(
            shell.group.handle.hwnd().is_some(),
            "the output block is a framed group"
        );
        // T15f D11: the filter block lives in the action row, framed
        // like the output one, and owns its controls.
        assert!(
            shell.filter_group.handle.hwnd().is_some(),
            "the filter block is a framed group in the action row"
        );
        // T15g D12: the open buttons live inside the group - it owns
        // the whole row from the margin - and the positions are
        // parent-relative, so the icons report group coordinates.
        assert_eq!(
            shell.filter_group.position(),
            (10, 3),
            "the action group owns the row from the window margin"
        );
        assert_eq!(
            shell.add_files.position(),
            (8, 7),
            "the open-files icon is positioned inside the group"
        );
        assert_eq!(
            shell.add_folder.position(),
            (56, 7),
            "the open-folder icon is positioned inside the group"
        );
        assert!(
            shell.convert.position().0 > 700,
            "Converti stays outside the group, at the far right"
        );
        // T15h: the window title carries the version.
        assert_eq!(
            shell.window.text(),
            texts::window_title(),
            "the window title names the product and its version"
        );
        // The icon-only buttons carry their Segoe MDL2 glyph as text
        // (D2: zero binary assets, the code is the icon).
        assert_eq!(shell.add_files.text(), "\u{E8A5}");
        assert_eq!(shell.add_folder.text(), "\u{E8F4}");
        assert_eq!(shell.refresh.text(), "\u{E72C}");
        assert_eq!(shell.choose_output.text(), "\u{E8B7}");
        assert_eq!(shell.open_output.text(), "\u{E838}");
        // The tooltip explains every icon button (D2), in the active
        // language (T15k).
        assert_eq!(
            shell.tip.text(&shell.add_files.handle, None),
            tr.add_files_tip()
        );
        assert_eq!(
            shell.tip.text(&shell.refresh.handle, None),
            tr.refresh_tip()
        );
        assert_eq!(
            shell.tip.text(&shell.open_output.handle, None),
            tr.open_output_tip()
        );
        // The status line is colored (D5): caught-up and idle is green.
        let fmt = shell.status.char_format(0..shell.status.len());
        assert_eq!(
            fmt.text_color,
            Some(texts::COLOR_OK),
            "an idle caught-up line is green"
        );
    }

    #[test]
    fn repaint_tracks_a_synthetic_run() {
        let _guard = SERIAL.lock().unwrap();
        init_nwg();
        let dir = scratch("synthetic");
        let a = placeholder_docx(&dir, "a.docx");
        let b = placeholder_docx(&dir, "b.docx");
        let shell = Shell::build(empty_session()).expect("the shell builds");
        let shell = Rc::new(RefCell::new(shell));
        {
            let mut shell = shell.borrow_mut();
            shell.relayout();
            shell.repaint();
            shell.session.add_paths(&[a, b]).expect("the paths add");
            shell.repaint();
            shell.session.apply(BatchEvent::Started {
                index: 0,
                total: 2,
                input: dir.join("a.docx"),
            });
            shell.session.apply(BatchEvent::Converted {
                index: 0,
                pages: 3,
                ms: 145,
            });
            shell.repaint();
        }
        let shell = shell.borrow();
        assert_eq!(shell.list.len(), 2);
        let line = shell.status.text();
        assert!(
            line.contains("Done 1/2") && line.contains("3 pages"),
            "the status bar tells the run: {line}"
        );
        assert_eq!(shell.bar.pos(), 1);
        // A clean conversion paints the line green (D5).
        let fmt = shell.status.char_format(0..shell.status.len());
        assert_eq!(fmt.text_color, Some(texts::COLOR_OK));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_language_changes_at_runtime() {
        // T15k: the reviser's combo (T15m) will flip this switch - the
        // whole surface re-speaks without a rebuild: labels, options,
        // columns, tooltips, the status line.
        let _guard = SERIAL.lock().unwrap();
        init_nwg();
        let shell = Shell::build(empty_session()).expect("the shell builds");
        let mut shell = shell;
        // English by default (the ratified default).
        assert_eq!(shell.filter_label.text(), "Name filter:");
        assert_eq!(shell.list.column(0, 64).unwrap().text, "Document");
        shell.set_language(crate::lang::Lang::It);
        assert_eq!(shell.filter_label.text(), "Filtro nomi:");
        assert_eq!(shell.recursive.text(), "Anche nelle sottocartelle");
        assert_eq!(shell.separate.text(), "Un PDF per documento");
        assert_eq!(shell.list.column(0, 64).unwrap().text, "Documento");
        assert_eq!(shell.list.column(3, 64).unwrap().text, "Motivi di fallback");
        assert_eq!(
            shell.tip.text(&shell.add_files.handle, None),
            "Aggiungi documenti Word (.docx)."
        );
        // The session follows: the idle line is Italian again at the
        // next repaint read.
        assert!(
            shell.session.status_text().contains("Pronto"),
            "the session re-speaks: {}",
            shell.session.status_text()
        );
        // And back to English.
        shell.set_language(crate::lang::Lang::En);
        assert_eq!(shell.filter_label.text(), "Name filter:");
        assert_eq!(shell.list.column(0, 64).unwrap().text, "Document");
    }

    #[test]
    fn the_theme_changes_at_runtime() {
        // T15l: the reviser's combo (T15m) flips this switch - the
        // surface goes semi-dark (the confined Win32 painter) and
        // back, and the status line follows the palette of the live
        // theme. The light default must not move a pixel.
        let _guard = SERIAL.lock().unwrap();
        init_nwg();
        let dir = scratch("theme");
        let a = placeholder_docx(&dir, "a.docx");
        let mut session = empty_session();
        session.add_paths(&[a]).expect("the file adds");
        session.apply(BatchEvent::Started {
            index: 0,
            total: 1,
            input: dir.join("a.docx"),
        });
        session.apply(BatchEvent::Failed {
            index: 0,
            error: engine::EngineError::Io("the disk is full".to_owned()),
        });
        let shell = Shell::build(session).expect("the shell builds");
        let mut shell = shell;
        shell.relayout();
        shell.repaint();
        // Light by default (the ratified default): today's red.
        assert_eq!(shell.theme(), crate::theme::ThemeId::Light);
        let fmt = shell.status.char_format(0..shell.status.len());
        assert_eq!(fmt.text_color, Some(texts::COLOR_FAILED));
        // Dark: the failure red lifts onto the dark surface.
        shell
            .set_theme(crate::theme::ThemeId::Dark)
            .expect("the painter attaches");
        assert_eq!(shell.theme(), crate::theme::ThemeId::Dark);
        let fmt = shell.status.char_format(0..shell.status.len());
        assert_eq!(
            fmt.text_color,
            Some(crate::theme::Palette::DARK.status_failed)
        );
        // And back to light: not a pixel moves.
        shell
            .set_theme(crate::theme::ThemeId::Light)
            .expect("the painter detaches");
        assert_eq!(shell.theme(), crate::theme::ThemeId::Light);
        let fmt = shell.status.char_format(0..shell.status.len());
        assert_eq!(fmt.text_color, Some(texts::COLOR_FAILED));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_settings_popup_applies_on_ok_and_persists() {
        // T15m: the reviser's gear opens the settings popup. The
        // RustPad law: the combos are a draft, nothing changes until
        // OK; OK applies language and theme and writes settings.txt
        // next to the exe (a scratch path here, Sacra 2 isolation).
        let _guard = SERIAL.lock().unwrap();
        init_nwg();
        let dir = scratch("settings");
        let settings_path = dir.join("settings.txt");
        fs::write(&settings_path, b"lang=it\ntheme=dark\n").expect("the seed writes");

        let shell = Shell::build_with_settings(empty_session(), &settings_path)
            .expect("the shell builds with settings");
        let mut shell = shell;
        shell.relayout();
        // D28: the shell starts as the user left it (Italian, dark).
        let it = crate::texts::Catalog::new(crate::lang::Lang::It);
        assert_eq!(shell.filter_label.text(), it.filter_label());
        assert_eq!(shell.theme(), crate::theme::ThemeId::Dark);
        // The gear is on the action row and speaks its tooltip.
        assert!(shell.settings_button.visible());
        assert_eq!(
            shell.tip.text(&shell.settings_button.handle, None),
            it.settings_tip()
        );

        // D26: the popup drafts, the shell is untouched until OK.
        shell.on_settings();
        assert!(shell.settings_window.visible());
        shell.lang_combo.set_selection(Some(0)); // English
        shell.theme_combo.set_selection(Some(0)); // Light
        assert_eq!(
            shell.filter_label.text(),
            it.filter_label(),
            "nothing changes before OK"
        );
        assert_eq!(shell.theme(), crate::theme::ThemeId::Dark);
        // Cancel closes and drafts nothing.
        shell.close_settings();
        assert!(!shell.settings_window.visible());
        assert_eq!(shell.theme(), crate::theme::ThemeId::Dark);

        // OK applies and persists.
        shell.on_settings();
        shell.lang_combo.set_selection(Some(0));
        shell.theme_combo.set_selection(Some(0));
        shell.confirm_settings();
        assert!(!shell.settings_window.visible());
        let en = crate::texts::Catalog::default();
        assert_eq!(shell.filter_label.text(), en.filter_label());
        assert_eq!(shell.theme(), crate::theme::ThemeId::Light);
        let saved = fs::read_to_string(&settings_path).expect("the settings persist");
        assert!(saved.contains("lang=en"), "the language saves: {saved}");
        assert!(saved.contains("theme=light"), "the theme saves: {saved}");

        // A fresh shell over the same file speaks the saved way (D28).
        drop(shell);
        let shell = Shell::build_with_settings(empty_session(), &settings_path)
            .expect("the shell rebuilds");
        assert_eq!(shell.theme(), crate::theme::ThemeId::Light);
        assert_eq!(shell.filter_label.text(), en.filter_label());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn worker_reports_a_typed_failure_for_a_fake_document() {
        let _guard = SERIAL.lock().unwrap();
        init_nwg();
        let dir = scratch("worker");
        let a = placeholder_docx(&dir, "fake.docx");
        let shell = Shell::build(empty_session()).expect("the shell builds");
        let shell = Rc::new(RefCell::new(shell));
        let handlers = bind_shell(&shell);
        {
            let mut shell = shell.borrow_mut();
            shell.relayout();
            shell.repaint();
            shell.session.add_paths(&[a]).expect("the path adds");
            shell.repaint();
            shell.on_convert();
        }
        // The engine build (~200 ms) plus the run must fit in the
        // pump window: 100 ticks = 3 s.
        pump(&shell, 100);
        for handler in handlers {
            nwg::unbind_event_handler(&handler);
        }
        let shell = shell.borrow();
        assert!(!shell.running, "the run resolved within the window");
        assert!(
            matches!(shell.session.rows()[0].status, RowStatus::Failed(_)),
            "a fake document fails typed: {:?}",
            shell.session.rows()[0].status
        );
        // A failed run paints the line red (D5).
        let fmt = shell.status.char_format(0..shell.status.len());
        assert_eq!(fmt.text_color, Some(texts::COLOR_FAILED));
        // T15e D10: the finished line carries the elapsed seconds.
        let line = shell.status.text();
        let tail = line
            .split("in ")
            .nth(1)
            .unwrap_or_else(|| panic!("an elapsed segment in: {line}"));
        assert!(
            tail.contains('.') && tail.ends_with(" s"),
            "seconds with the English decimal point (the default language): {line}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_refresh_button_rescans_the_folder_rows() {
        let _guard = SERIAL.lock().unwrap();
        init_nwg();
        let dir = scratch("refresh");
        placeholder_docx(&dir, "a1.docx");
        placeholder_docx(&dir, "a2.docx");
        placeholder_docx(&dir, "c.docx");
        let shell = Shell::build(empty_session()).expect("the shell builds");
        let shell = Rc::new(RefCell::new(shell));
        {
            let mut shell = shell.borrow_mut();
            shell.relayout();
            shell.repaint();
            shell
                .session
                .add_paths(std::slice::from_ref(&dir))
                .expect("the folder adds");
            shell.repaint();
            assert_eq!(shell.list.len(), 3);
            // The user types a filter: the line turns stale, the list
            // does not move (the refresh is explicit, D3).
            shell.pattern.set_text("a*");
            shell.on_options();
            shell.repaint();
            let stale = shell.status.text();
            assert!(
                stale.contains("filter changed"),
                "the line asks for the refresh: {stale}"
            );
            let fmt = shell.status.char_format(0..shell.status.len());
            assert_eq!(fmt.text_color, Some(texts::COLOR_STALE));
            assert_eq!(shell.list.len(), 3, "no re-scan before the click");
            // The click catches up.
            shell.on_refresh();
        }
        let shell = shell.borrow();
        assert_eq!(shell.list.len(), 2, "the refresh follows the filter");
        let caught = shell.status.text();
        assert!(
            !caught.contains("filtro"),
            "the hint leaves with the refresh: {caught}"
        );
        let fmt = shell.status.char_format(0..shell.status.len());
        assert_eq!(fmt.text_color, Some(texts::COLOR_OK));
        let _ = fs::remove_dir_all(&dir);
    }
}
