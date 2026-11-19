// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! T15d: the Italian surface of the GUI. Every user-facing string
//! lives in one module (`gui::texts`, decision D1) so a future
//! translation swaps the module and nothing else; the color law of
//! the status line (D5) is pinned here too, on the pure session.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use batch::{BatchEvent, ExistingFiles};
use engine::EngineError;

use gui::core::{Session, SessionOptions};
use gui::texts;

static SCRATCH: AtomicUsize = AtomicUsize::new(0);

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

/// A scratch folder with one `.docx` inside (Sacra 2: every test
/// builds its own data).
fn scratch(tag: &str) -> PathBuf {
    let n = SCRATCH.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("gui-texts-{tag}-{n}"));
    fs::create_dir_all(&dir).expect("the scratch directory builds");
    fs::write(dir.join("a1.docx"), b"not a real docx").expect("the document writes");
    dir
}

#[test]
fn the_static_surface_is_italian() {
    // The option row.
    assert_eq!(texts::FILTER_LABEL, "Filtro nomi:");
    assert_eq!(texts::RECURSIVE, "Anche nelle sottocartelle");
    assert_eq!(texts::SKIP_EXISTING, "Non sovrascrivere i PDF esistenti");
    // The output block.
    assert_eq!(texts::SEPARATE, "Un PDF per documento");
    assert_eq!(texts::MERGE, "Un unico PDF unito");
    // The action row (T15e D8: every button is icon-only).
    assert_eq!(texts::GLYPH_CONVERT, "\u{E768}");
    // The list columns.
    assert_eq!(texts::COLUMN_DOCUMENT, "Documento");
    assert_eq!(texts::COLUMN_STATUS, "Stato");
    assert_eq!(texts::COLUMN_TIME, "Tempo");
    assert_eq!(texts::COLUMN_REASONS, "Motivi di fallback");
    // The row statuses.
    assert_eq!(texts::ROW_PENDING, "In coda");
    assert_eq!(texts::ROW_WORKING, "In conversione...");
    assert_eq!(texts::ROW_DONE, "Completato");
    assert_eq!(texts::ROW_FAILED, "Errore");
    assert_eq!(texts::ROW_SKIPPED, "Saltato");
}

#[test]
fn every_tooltip_explains_its_button() {
    // D2: the icon-only buttons speak through their tooltips, so a
    // translation only touches this module.
    for tip in [
        texts::ADD_FILES_TIP,
        texts::ADD_FOLDER_TIP,
        texts::REFRESH_TIP,
        texts::CONVERT_TIP,
        texts::CHOOSE_OUTPUT_TIP,
        texts::OPEN_OUTPUT_TIP,
    ] {
        assert!(!tip.is_empty(), "an icon button without a tooltip");
        assert!(
            tip.ends_with('.') || tip.ends_with(')') || tip.ends_with('?'),
            "the tooltip is a sentence: {tip}"
        );
    }
}

#[test]
fn italian_plurals() {
    assert_eq!(texts::plural(1, "documento", "documenti"), "1 documento");
    assert_eq!(texts::plural(2, "documento", "documenti"), "2 documenti");
    assert_eq!(texts::plural(5, "pagina", "pagine"), "5 pagine");
}

#[test]
fn elapsed_seconds_speak_italian() {
    // D10: one decimal, Italian comma, always seconds.
    assert_eq!(texts::elapsed_seconds(500), "0,5 s");
    assert_eq!(texts::elapsed_seconds(1400), "1,4 s");
    assert_eq!(texts::elapsed_seconds(60_000), "60,0 s");
}

#[test]
fn the_window_title_carries_the_version() {
    // T15h: the window title names the product and its version,
    // single-sourced from the workspace package version.
    let title = texts::window_title();
    assert!(
        title.starts_with("MantoConvertPdf "),
        "the title names the product: {title}"
    );
    assert!(
        title.ends_with(env!("CARGO_PKG_VERSION")),
        "the title carries the workspace version: {title}"
    );
}

#[test]
fn the_status_line_color_law() {
    let dir = scratch("colors");
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&dir))
        .expect("the folder adds");
    assert_eq!(
        session.status_color(),
        texts::COLOR_OK,
        "a caught-up session paints the line green"
    );
    session.set_options(SessionOptions {
        pattern: Some("zzz*".to_owned()),
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    assert_eq!(
        session.status_color(),
        texts::COLOR_STALE,
        "a stale filter paints the line orange"
    );
    session.set_options(options());
    assert_eq!(
        session.status_color(),
        texts::COLOR_OK,
        "the green comes back with the options"
    );
    session.apply(BatchEvent::Started {
        index: 0,
        total: 1,
        input: dir.join("a1.docx"),
    });
    session.apply(BatchEvent::Failed {
        index: 0,
        error: EngineError::Io("the disk is full".to_owned()),
    });
    assert_eq!(
        session.status_color(),
        texts::COLOR_FAILED,
        "a failed row paints the line red"
    );
    session.set_options(SessionOptions {
        pattern: Some("zzz*".to_owned()),
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    assert_eq!(
        session.status_color(),
        texts::COLOR_FAILED,
        "a failure outranks a stale filter"
    );
    let _ = fs::remove_dir_all(&dir);
}
