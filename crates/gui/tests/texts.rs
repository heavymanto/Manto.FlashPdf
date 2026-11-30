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

//! L1 tests of the text catalog (T15k): every visible string in
//! English and Italian, in code, English by default (reviser
//! ratification, 19 nov 2026). The catalog is pure data - the shell
//! and the session speak through it.

use gui::lang::Lang;
use gui::texts::Catalog;

#[test]
fn the_default_catalog_is_english() {
    let tr = Catalog::default();
    assert_eq!(tr.lang(), Lang::En);
    assert_eq!(tr.status_ready(), "Ready: drag or pick .docx documents");
}

#[test]
fn the_catalog_speaks_italian_on_demand() {
    let tr = Catalog::new(Lang::It);
    assert_eq!(tr.lang(), Lang::It);
    assert_eq!(
        tr.status_ready(),
        "Pronto: trascina o scegli i documenti .docx"
    );
}

#[test]
fn the_action_row_is_bilingual() {
    let en = Catalog::default();
    assert_eq!(en.filter_label(), "Name filter:");
    assert_eq!(en.recursive(), "Include subfolders");
    assert_eq!(en.separate(), "One PDF per document");
    assert_eq!(en.merge(), "One merged PDF");
    assert_eq!(en.skip_existing(), "Do not overwrite existing PDFs");
    assert_eq!(
        en.output_none(),
        "Destination: (add documents to anchor it)"
    );

    let it = Catalog::new(Lang::It);
    assert_eq!(it.filter_label(), "Filtro nomi:");
    assert_eq!(it.recursive(), "Anche nelle sottocartelle");
    assert_eq!(it.separate(), "Un PDF per documento");
    assert_eq!(it.merge(), "Un unico PDF unito");
    assert_eq!(it.skip_existing(), "Non sovrascrivere i PDF esistenti");
    assert_eq!(
        it.output_none(),
        "Destinazione: (aggiungi documenti per ancorarla)"
    );
}

#[test]
fn the_columns_and_row_states_are_bilingual() {
    let en = Catalog::default();
    assert_eq!(en.column_document(), "Document");
    assert_eq!(en.column_status(), "Status");
    assert_eq!(en.column_time(), "Time");
    assert_eq!(en.column_reasons(), "Fallback reasons");
    assert_eq!(en.row_pending(), "Queued");
    assert_eq!(en.row_working(), "Converting...");
    assert_eq!(en.row_done(), "Done");
    assert_eq!(en.row_failed(), "Failed");
    assert_eq!(en.row_skipped(), "Skipped");

    let it = Catalog::new(Lang::It);
    assert_eq!(it.column_document(), "Documento");
    assert_eq!(it.column_status(), "Stato");
    assert_eq!(it.column_time(), "Tempo");
    assert_eq!(it.column_reasons(), "Motivi di fallback");
    assert_eq!(it.row_pending(), "In coda");
    assert_eq!(it.row_working(), "In conversione...");
    assert_eq!(it.row_done(), "Completato");
    assert_eq!(it.row_failed(), "Errore");
    assert_eq!(it.row_skipped(), "Saltato");
}

#[test]
fn the_tooltips_are_bilingual() {
    let en = Catalog::default();
    assert_eq!(en.add_files_tip(), "Add Word documents (.docx).");
    assert_eq!(en.convert_tip(), "Convert the documents to PDF.");
    let it = Catalog::new(Lang::It);
    assert_eq!(it.add_files_tip(), "Aggiungi documenti Word (.docx).");
    assert_eq!(it.convert_tip(), "Converte i documenti in PDF.");
}

#[test]
fn the_title_bar_speaks_both_languages() {
    // UX03: the chrome of the window (§3, §9) - layout names, theme
    // tips, About rows, the view-switch toast.
    let en = Catalog::default();
    assert_eq!(en.layout_step_by_step(), "Step by step");
    assert_eq!(en.layout_single_screen(), "Single screen");
    assert_eq!(en.theme_to_dark(), "Switch to dark theme");
    assert_eq!(en.theme_to_light(), "Switch to light theme");
    assert_eq!(en.about_license(), "License");
    assert_eq!(en.about_source(), "Source code");
    assert_eq!(en.about_third_party(), "Third-party licenses");
    assert_eq!(
        en.toast_view_switch(),
        "Same documents, different view. Switch back anytime."
    );
    assert_eq!(en.toast_dismiss(), "Dismiss");

    let it = Catalog::new(Lang::It);
    assert_eq!(it.layout_step_by_step(), "Passo per passo");
    assert_eq!(it.layout_single_screen(), "Schermata unica");
    assert_eq!(it.theme_to_dark(), "Passa al tema scuro");
    assert_eq!(it.theme_to_light(), "Passa al tema chiaro");
    assert_eq!(it.about_license(), "Licenza");
    assert_eq!(it.about_source(), "Codice sorgente");
    assert_eq!(it.about_third_party(), "Licenze di terze parti");
    assert_eq!(
        it.toast_view_switch(),
        "Stessi documenti, vista diversa. Puoi tornare quando vuoi."
    );
    assert_eq!(it.toast_dismiss(), "Chiudi");
}

#[test]
fn the_about_description_and_version_speak_both_languages() {
    let en = Catalog::default();
    assert_eq!(
        en.about_description(),
        "Converts Word documents to PDF locally, with a Rust engine built for large batches."
    );
    assert_eq!(en.about_version("1.2.3"), "Version 1.2.3");
    let it = Catalog::new(Lang::It);
    assert_eq!(
        it.about_description(),
        "Converte documenti Word in PDF in locale, con un motore Rust pensato per grandi lotti."
    );
    assert_eq!(it.about_version("1.2.3"), "Versione 1.2.3");
}

#[test]
fn the_dialog_messages_are_bilingual() {
    let en = Catalog::default();
    assert_eq!(en.msg_no_documents(), "Add some .docx documents first.");
    assert_eq!(
        en.msg_empty_plan(),
        "The list is empty: nothing to convert."
    );
    assert_eq!(
        en.msg_worker_gone(),
        "The conversion process is not responding: restart the application."
    );
    let it = Catalog::new(Lang::It);
    assert_eq!(
        it.msg_no_documents(),
        "Aggiungi prima qualche documento .docx."
    );
    assert_eq!(
        it.msg_empty_plan(),
        "L'elenco è vuoto: niente da convertire."
    );
}

#[test]
fn the_status_lines_count_in_both_languages() {
    let en = Catalog::default();
    assert_eq!(en.status_queued(1), "Queued: 1 document");
    assert_eq!(en.status_queued(3), "Queued: 3 documents");
    assert_eq!(
        en.status_done(2, 1, 0),
        "Done: 2 converted - 1 failed - 0 skipped"
    );
    assert_eq!(en.status_pages(1), "1 page");
    assert_eq!(en.status_pages(4), "4 pages");
    assert_eq!(en.status_merged(2, 6), "Merged PDF: 2 documents - 6 pages");

    let it = Catalog::new(Lang::It);
    assert_eq!(it.status_queued(1), "In coda: 1 documento");
    assert_eq!(it.status_queued(3), "In coda: 3 documenti");
    assert_eq!(
        it.status_done(2, 1, 0),
        "Completato: 2 convertiti - 1 con errore - 0 saltati"
    );
    assert_eq!(it.status_pages(1), "1 pagina");
    assert_eq!(it.status_pages(4), "4 pagine");
    assert_eq!(it.status_merged(2, 6), "PDF unito: 2 documenti - 6 pagine");
}

#[test]
fn the_run_events_speak_both_languages() {
    let en = Catalog::default();
    assert_eq!(
        en.status_converting(1, 2, "a.docx"),
        "Converting 1/2 - a.docx"
    );
    assert_eq!(
        en.status_converted(1, 2, "a.docx", 3, 120),
        "Done 1/2 - a.docx - 3 pages - 120 ms"
    );
    assert_eq!(
        en.status_failed(1, 2, "a.docx", "boom"),
        "Failed 1/2 - a.docx - boom"
    );
    assert_eq!(en.status_skipped(1, 2, "a.docx"), "Skipped 1/2 - a.docx");

    let it = Catalog::new(Lang::It);
    assert_eq!(
        it.status_converted(1, 2, "a.docx", 3, 120),
        "Completato 1/2 - a.docx - 3 pagine - 120 ms"
    );
    assert_eq!(
        it.status_failed(1, 2, "a.docx", "boom"),
        "Errore 1/2 - a.docx - boom"
    );
}

#[test]
fn elapsed_seconds_speak_english_by_default() {
    // T15e D10 kept its Italian comma - now the decimal separator is
    // a language fact: period in English, comma in Italian. Two
    // decimals: the census (screen 04) reads «0.41 s».
    let en = Catalog::default();
    assert_eq!(en.elapsed_seconds(500), "0.50 s");
    assert_eq!(en.elapsed_seconds(1400), "1.40 s");
    let it = Catalog::new(Lang::It);
    assert_eq!(it.elapsed_seconds(500), "0,50 s");
    assert_eq!(it.elapsed_seconds(60_000), "60,00 s");
}

#[test]
fn the_run_summary_carries_the_elapsed_time_in_language() {
    let en = Catalog::default();
    assert_eq!(en.status_in_elapsed(1400), "in 1.40 s");
    let it = Catalog::new(Lang::It);
    assert_eq!(it.status_in_elapsed(1400), "in 1,40 s");
}

#[test]
fn the_stale_hint_is_bilingual() {
    let en = Catalog::default();
    assert_eq!(en.status_stale_suffix(), " (filter changed: press Refresh)");
    let it = Catalog::new(Lang::It);
    assert_eq!(
        it.status_stale_suffix(),
        " (filtro modificato: premi Aggiorna)"
    );
}

#[test]
fn the_output_row_is_bilingual() {
    use gui::core::OutputChoice;
    use std::path::Path;

    let dir = Path::new(r"C:\out");
    let en = Catalog::default();
    let separate = OutputChoice::Separate {
        dir: dir.to_owned(),
        existing: batch::ExistingFiles::Overwrite,
    };
    assert_eq!(
        en.output_row(Some(&separate)),
        "Destination: C:\\out (one PDF per document, overwrite)"
    );
    let merge = OutputChoice::Merge {
        file: dir.join("merged.pdf"),
    };
    assert_eq!(
        en.output_row(Some(&merge)),
        "Destination: C:\\out\\merged.pdf (one merged PDF)"
    );
    assert_eq!(
        en.output_row(None),
        "Destination: (add documents to anchor it)"
    );

    let it = Catalog::new(Lang::It);
    assert_eq!(
        it.output_row(Some(&separate)),
        "Destinazione: C:\\out (un PDF per documento, sovrascrivi)"
    );
    assert_eq!(
        it.output_row(Some(&merge)),
        "Destinazione: C:\\out\\merged.pdf (un unico PDF unito)"
    );
}

#[test]
fn the_collision_policies_are_bilingual() {
    let en = Catalog::default();
    assert_eq!(
        en.existing_policy(batch::ExistingFiles::Overwrite),
        "overwrite"
    );
    assert_eq!(
        en.existing_policy(batch::ExistingFiles::Skip),
        "skip existing"
    );
    assert_eq!(
        en.existing_policy(batch::ExistingFiles::Error),
        "error if existing"
    );

    let it = Catalog::new(Lang::It);
    assert_eq!(
        it.existing_policy(batch::ExistingFiles::Overwrite),
        "sovrascrivi"
    );
    assert_eq!(
        it.existing_policy(batch::ExistingFiles::Skip),
        "salta gli esistenti"
    );
    assert_eq!(
        it.existing_policy(batch::ExistingFiles::Error),
        "errore se esistenti"
    );
}

#[test]
fn the_dialog_filters_are_bilingual() {
    let en = Catalog::default();
    assert_eq!(
        en.open_docx_filters(),
        "Word documents (*.docx)|All files (*.*)"
    );
    assert_eq!(
        en.save_pdf_filters(),
        "PDF documents (*.pdf)|All files (*.*)"
    );
    let it = Catalog::new(Lang::It);
    assert_eq!(
        it.open_docx_filters(),
        "Documenti Word (*.docx)|Tutti i file (*.*)"
    );
}

#[test]
fn the_window_title_is_language_independent() {
    // The product name and its version do not translate.
    assert_eq!(
        gui::texts::window_title(),
        format!("{} {}", gui::texts::app_name(), env!("CARGO_PKG_VERSION"))
    );
    // §3.1: the product name of the interface is MantoFlashPdf, ONE
    // key - the binary and the crates keep their names.
    assert_eq!(gui::texts::app_name(), "MantoFlashPdf");
}
