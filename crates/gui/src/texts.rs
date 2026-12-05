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

//! The text catalog of the shell (T15d origin, T15k bilingual): every
//! string the user can see, in English and Italian, **in code** - the
//! reviser's decision (19 nov 2026), recycled in technique from
//! Manto.RustPad (`mrp-core\src\lang.rs`: one language per module, key
//! degradation) shrunk to what this shell needs. English is the
//! default (ratified), nothing sniffs the system language. The shell
//! and the session speak through a [`Catalog`]; a translation adds a
//! language to [`Lang`] and fills the `pick` pairs, nothing else
//! moves.

use crate::lang::Lang;

// --- window and action row ---

/// The window title: the product name (T14c) - the one key of
/// §3.1 (app_name).
pub const TITLE: &str = "MantoFlashPdf";

/// The product name (§3.1 of the agent instructions): ONE key, read
/// by the title bar, the About popover and the window title - never
/// written by hand elsewhere. The repository, the crates and the
/// binary keep their current names (the full rename is a separate,
/// post-merge operation of the user).
pub fn app_name() -> &'static str {
    "MantoFlashPdf"
}

/// The window title with the product name and its version (T15h):
/// the version is single-sourced - the workspace package version,
/// the same one the Producer writes into the PDFs.
pub fn window_title() -> String {
    format!("{} {}", app_name(), env!("CARGO_PKG_VERSION"))
}

// --- status line colors (D5) ---

/// All good: green.
pub const COLOR_OK: [u8; 3] = [0, 128, 0];
/// A run with failures: red.
pub const COLOR_FAILED: [u8; 3] = [200, 0, 0];
/// A stale filter: orange.
pub const COLOR_STALE: [u8; 3] = [210, 110, 0];

// --- typography (D2/D5) ---

/// The system icon font: the icon-only buttons show its glyphs (zero
/// binary assets, the code is the icon).
pub const ICON_FONT_FAMILY: &str = "Segoe MDL2 Assets";

/// The glyph of the "add documents" button (Segoe MDL2, Document).
pub const GLYPH_ADD_FILES: &str = "\u{E8A5}";
/// The glyph of the "add folder" button (Segoe MDL2, NewFolder).
pub const GLYPH_ADD_FOLDER: &str = "\u{E8F4}";
/// The glyph of the "refresh" button (Segoe MDL2, Refresh).
pub const GLYPH_REFRESH: &str = "\u{E72C}";
/// The glyph of the "choose output" button (Segoe MDL2, Folder).
pub const GLYPH_CHOOSE_OUTPUT: &str = "\u{E8B7}";
/// The glyph of the "open folder" button (Segoe MDL2, FolderOpen).
pub const GLYPH_OPEN_OUTPUT: &str = "\u{E838}";
/// The glyph of the "settings" button (Segoe MDL2, Setting).
pub const GLYPH_SETTINGS: &str = "\u{E713}";

/// The plural of a counted noun: "1 {one}" / "{count} {many}". The
/// shape is the same in English and Italian - only the words differ,
/// and the caller picks them per language.
pub fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// The thousands format of the census («1,248»): Rust integers
/// speak raw, the mockups group every three digits.
pub fn migliaia(n: usize) -> String {
    let grezzo = n.to_string();
    let mut gruppo = String::new();
    for (i, carattere) in grezzo.chars().enumerate() {
        if i > 0 && (grezzo.len() - i).is_multiple_of(3) {
            gruppo.push(',');
        }
        gruppo.push(carattere);
    }
    gruppo
}

// --- the catalog ---

/// The active language with every visible string (T15k). Cloned
/// cheaply (it is a `Lang` in disguise); the shell and each session
/// carry one and re-speak on change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Catalog {
    lang: Lang,
}

impl Default for Catalog {
    /// The reviser's ratified default: English.
    fn default() -> Catalog {
        Catalog::new(Lang::DEFAULT)
    }
}

impl Catalog {
    /// The catalog of a language.
    pub fn new(lang: Lang) -> Catalog {
        Catalog { lang }
    }

    /// The language this catalog speaks.
    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// Picks between the English and the Italian wording.
    fn pick(&self, en: &'static str, it: &'static str) -> &'static str {
        match self.lang {
            Lang::En => en,
            Lang::It => it,
        }
    }

    // --- tooltips (D2: the icon-only buttons speak only here) ---

    pub fn add_files_tip(&self) -> &'static str {
        self.pick(
            "Add Word documents (.docx).",
            "Aggiungi documenti Word (.docx).",
        )
    }

    pub fn add_folder_tip(&self) -> &'static str {
        self.pick(
            "Add a folder: the .docx files inside join the list.",
            "Aggiungi una cartella: i .docx dentro entrano in elenco.",
        )
    }

    pub fn refresh_tip(&self) -> &'static str {
        self.pick(
            "Refresh the folder list with the current filter.",
            "Aggiorna l'elenco delle cartelle con il filtro attuale.",
        )
    }

    pub fn convert_tip(&self) -> &'static str {
        self.pick(
            "Convert the documents to PDF.",
            "Converte i documenti in PDF.",
        )
    }

    pub fn choose_output_tip(&self) -> &'static str {
        self.pick(
            "Choose where to save the PDFs.",
            "Scegli dove salvare i PDF.",
        )
    }

    pub fn open_output_tip(&self) -> &'static str {
        self.pick(
            "Open the results folder.",
            "Apri la cartella dei risultati.",
        )
    }

    // --- the chrome of the title bar (UX03, §3/§9) ---

    /// The name of the wizard layout.
    pub fn layout_step_by_step(&self) -> &'static str {
        self.pick("Step by step", "Passo per passo")
    }

    /// The name of the single-screen layout.
    pub fn layout_single_screen(&self) -> &'static str {
        self.pick("Single screen", "Schermata unica")
    }

    /// The first step of the wizard indicator (§3).
    pub fn step_documents(&self) -> &'static str {
        self.pick("Documents", "Documenti")
    }

    /// The second step of the wizard indicator.
    pub fn step_convert(&self) -> &'static str {
        self.pick("Convert", "Converti")
    }

    /// The third step of the wizard indicator.
    pub fn step_summary(&self) -> &'static str {
        self.pick("Summary", "Riepilogo")
    }

    // --- the Single screen (UX04, §6) ---

    /// The Documents tile.
    pub fn metric_documents(&self) -> &'static str {
        self.pick("Documents", "Documenti")
    }

    /// The Converted tile.
    pub fn metric_converted(&self) -> &'static str {
        self.pick("Converted", "Convertiti")
    }

    /// The Elapsed tile.
    pub fn metric_elapsed(&self) -> &'static str {
        self.pick("Elapsed", "Tempo trascorso")
    }

    /// The Avg per document tile.
    pub fn metric_avg(&self) -> &'static str {
        self.pick("Avg per document", "Media per documento")
    }

    /// The All pill of the status filter.
    pub fn pill_all(&self) -> &'static str {
        self.pick("All", "Tutti")
    }

    /// The Fallback pill of the status filter.
    pub fn pill_fallback(&self) -> &'static str {
        self.pick("Fallback", "Fallback")
    }

    /// The label of a status pill (Done, Queued and Failed speak the
    /// row statuses of the catalog).
    pub fn pill(&self, filtro: crate::stato::FiltroStato) -> &'static str {
        use crate::stato::FiltroStato;
        match filtro {
            FiltroStato::All => self.pill_all(),
            FiltroStato::Done => self.row_done(),
            FiltroStato::Fallback => self.pill_fallback(),
            FiltroStato::Queued => self.row_pending(),
            FiltroStato::Failed => self.row_failed(),
        }
    }

    /// The not-applicable value of a tile (the em dash).
    pub fn non_applicabile(&self) -> &'static str {
        "—"
    }

    // --- the Output panel and the bottom bar (UX04b, §5.2/§6.5) ---

    /// The title of the output panel (CLAUDE's voice 20: the Sources
    /// section moved beside Add folder, the panel speaks only the
    /// output again).
    pub fn output_title(&self) -> &'static str {
        self.pick("Output", "Uscita")
    }

    /// The subfolders label (the checkbox beside Add folder,
    /// CLAUDE's voice 20).
    pub fn sources_subfolders(&self) -> &'static str {
        self.pick("Include subfolders", "Includi le sottocartelle")
    }

    /// Its tooltip: the dropped folders follow the flag too.
    pub fn subfolders_tip(&self) -> &'static str {
        self.pick(
            "Also applies to folders dropped on the window",
            "Vale anche per le cartelle trascinate nella finestra",
        )
    }

    /// The Filters toggle of the Single toolbar (CLAUDE's voice 21).
    pub fn filters_toggle(&self) -> &'static str {
        self.pick("Filters", "Filtri")
    }

    /// The tooltips of the four post-run doors (the user, 5 dic:
    /// «di primo acchito non dicono molto, un bel tooltip ci
    /// starebbe bene»).
    pub fn tip_new_batch(&self) -> &'static str {
        self.pick(
            "Empty the list and start from scratch",
            "Svuota l'elenco e riparti da zero",
        )
    }

    /// Its tooltip.
    pub fn tip_convert_again(&self) -> &'static str {
        self.pick(
            "Convert the same documents again",
            "Riconverti gli stessi documenti",
        )
    }

    /// Its tooltip.
    pub fn tip_open_output(&self) -> &'static str {
        self.pick(
            "Open the folder that holds the PDFs",
            "Apri la cartella che contiene i PDF",
        )
    }

    /// Its tooltip.
    pub fn tip_export_report(&self) -> &'static str {
        self.pick(
            "Save the conversion report as a text file",
            "Salva il rapporto della conversione in un file di testo",
        )
    }

    /// Its tooltip.
    pub fn filters_toggle_tip(&self) -> &'static str {
        self.pick(
            "Show or hide the result filters",
            "Mostra o nascondi i filtri dei risultati",
        )
    }

    /// The Mode caption.
    pub fn output_mode(&self) -> &'static str {
        self.pick("Mode", "Modalità")
    }

    /// The per-document mode card.
    pub fn output_per_doc(&self) -> &'static str {
        self.pick("One PDF per document", "Un PDF per documento")
    }

    /// The per-document card description.
    pub fn output_per_doc_desc(&self) -> &'static str {
        self.pick("Keeps each file name", "Mantiene i nomi dei file")
    }

    /// The merged mode card.
    pub fn output_merged(&self) -> &'static str {
        self.pick("One merged PDF", "Un unico PDF unito")
    }

    /// The merged card description.
    pub fn output_merged_desc(&self) -> &'static str {
        self.pick(
            "All documents, in list order",
            "Tutti i documenti, in ordine di elenco",
        )
    }

    /// The Destination caption.
    pub fn output_destination(&self) -> &'static str {
        self.pick("Destination", "Destinazione")
    }

    /// The same-folder destination value.
    pub fn output_same_folder(&self) -> &'static str {
        self.pick(
            "Same folder as each document",
            "Stessa cartella di ogni documento",
        )
    }

    /// The Choose… door.
    pub fn action_choose(&self) -> &'static str {
        self.pick("Choose…", "Scegli…")
    }

    /// The Existing files caption.
    pub fn existing_title(&self) -> &'static str {
        self.pick("Existing files", "File esistenti")
    }

    /// The overwrite flag.
    pub fn existing_overwrite(&self) -> &'static str {
        self.pick("Overwrite existing PDFs", "Sovrascrivi i PDF esistenti")
    }

    /// The overwrite flag description.
    pub fn existing_overwrite_desc(&self) -> &'static str {
        self.pick(
            // The census text (screens 02/06/07): the long sentence.
            "If off, files with the same name are skipped",
            "Se disattivo, i file con lo stesso nome vengono saltati",
        )
    }

    /// The clear flag.
    pub fn existing_clear(&self) -> &'static str {
        self.pick(
            "Clear destination folder first",
            "Svuota prima la cartella di destinazione",
        )
    }

    /// The clear flag description.
    pub fn existing_clear_desc(&self) -> &'static str {
        self.pick(
            "Old PDFs go to the Recycle Bin",
            "I vecchi PDF vanno nel Cestino",
        )
    }

    /// The disabled note of the clear flag (§8.1).
    pub fn existing_clear_disabled(&self) -> &'static str {
        self.pick(
            // The census text (screen 07 JSON): the long note beside
            // the info circle.
            "Not available when PDFs are saved next to their documents. Choose a separate destination folder to use it.",
            "Non disponibile quando i PDF vengono salvati accanto ai documenti. Scegli una cartella di destinazione separata per usarlo.",
        )
    }

    /// The engine line of the empty bar (§6.5).
    pub fn status_ready_engine(&self, versione: &str) -> String {
        format!(
            "{} · {} {versione}",
            self.pick("Ready", "Pronto"),
            self.pick("engine", "motore")
        )
    }

    /// The list summary of the ready bar: "3 documents".
    pub fn bottom_documents(&self, n: usize) -> String {
        match n {
            1 => self.pick("1 document", "1 documento").to_owned(),
            n => format!("{} {}", migliaia(n), self.pick("documents", "documenti")),
        }
    }

    /// The Completed word of the done bar (§6.5).
    pub fn bottom_completed(&self) -> &'static str {
        self.pick("Completed", "Completato")
    }

    /// The done bar counts: "3 PDFs in 0.5 s".
    pub fn bottom_pdfs(&self, n: usize, secondi: &str) -> String {
        match n {
            1 => format!("1 {} {secondi}", self.pick("PDF in", "PDF in")),
            n => format!(
                "{} {} {secondi}",
                migliaia(n),
                self.pick("PDFs in", "PDF in")
            ),
        }
    }

    /// The Open output folder door.
    pub fn action_open_output(&self) -> &'static str {
        self.pick("Open output folder", "Apri cartella di output")
    }

    /// The New batch door.
    pub fn action_new_batch(&self) -> &'static str {
        self.pick("New batch", "Nuovo lotto")
    }

    /// The converting right door of the bar (§6.5): the non-clickable
    /// primary that speaks the percentage.
    pub fn bottom_converting(&self, percen: u32) -> String {
        format!("{} · {percen}%", self.pick("Converting", "Conversione"))
    }

    /// The Convert door of the bar (§6.5): "Convert 12 documents".
    pub fn action_convert_n(&self, n: usize) -> String {
        match n {
            1 => self
                .pick("Convert 1 document", "Converti 1 documento")
                .to_owned(),
            n => format!(
                "{} {} {}",
                self.pick("Convert", "Converti"),
                migliaia(n),
                self.pick("documents", "documenti")
            ),
        }
    }

    /// The tooltip of the sun (a light window offers the dark theme).
    pub fn theme_to_dark(&self) -> &'static str {
        self.pick("Switch to dark theme", "Passa al tema scuro")
    }

    /// The tooltip of the moon (a dark window offers the light one).
    pub fn theme_to_light(&self) -> &'static str {
        self.pick("Switch to light theme", "Passa al tema chiaro")
    }

    /// The version row of the About popover.
    pub fn about_version(&self, versione: &str) -> String {
        format!("{} {versione}", self.pick("Version", "Versione"))
    }

    /// The description of the About popover.
    pub fn about_description(&self) -> &'static str {
        self.pick(
            "Converts Word documents to PDF locally, with a Rust engine built for large batches.",
            "Converte documenti Word in PDF in locale, con un motore Rust pensato per grandi lotti.",
        )
    }

    /// The license row of the About popover.
    pub fn about_license(&self) -> &'static str {
        self.pick("License", "Licenza")
    }

    /// The source row of the About popover.
    pub fn about_source(&self) -> &'static str {
        self.pick("Source code", "Codice sorgente")
    }

    /// The third-party row of the About popover.
    pub fn about_third_party(&self) -> &'static str {
        self.pick("Third-party licenses", "Licenze di terze parti")
    }

    /// The view-switch toast (§7).
    pub fn toast_view_switch(&self) -> &'static str {
        self.pick(
            "Same documents, different view. Switch back anytime.",
            "Stessi documenti, vista diversa. Puoi tornare quando vuoi.",
        )
    }

    /// The dismiss button of the toast.
    pub fn toast_dismiss(&self) -> &'static str {
        self.pick("Dismiss", "Chiudi")
    }

    /// The confirm button of the message popup (the old settings OK,
    /// renamed: the settings popup is gone).
    pub fn ok(&self) -> &'static str {
        self.pick("OK", "OK")
    }

    /// The generic cancel label (the confirm dialogs of §8).
    pub fn cancel(&self) -> &'static str {
        self.pick("Cancel", "Annulla")
    }

    // --- action buttons (T15r: the composition surface) ---

    pub fn add_files(&self) -> &'static str {
        self.pick("Add documents", "Aggiungi documenti")
    }

    pub fn add_folder(&self) -> &'static str {
        self.pick("Add folder", "Aggiungi cartella")
    }

    pub fn refresh(&self) -> &'static str {
        self.pick("Refresh", "Aggiorna")
    }

    pub fn convert(&self) -> &'static str {
        self.pick("Convert", "Converti")
    }

    pub fn choose_output(&self) -> &'static str {
        self.pick("Choose...", "Scegli...")
    }

    pub fn open_output(&self) -> &'static str {
        self.pick("Open folder", "Apri cartella")
    }

    // --- filter row ---

    pub fn filter_label(&self) -> &'static str {
        self.pick("Name filter:", "Filtro nomi:")
    }

    pub fn recursive(&self) -> &'static str {
        self.pick("Include subfolders", "Anche nelle sottocartelle")
    }

    // --- destination block ---

    pub fn separate(&self) -> &'static str {
        self.pick("One PDF per document", "Un PDF per documento")
    }

    pub fn merge(&self) -> &'static str {
        self.pick("One merged PDF", "Un unico PDF unito")
    }

    pub fn skip_existing(&self) -> &'static str {
        self.pick(
            "Do not overwrite existing PDFs",
            "Non sovrascrivere i PDF esistenti",
        )
    }

    pub fn output_none(&self) -> &'static str {
        self.pick(
            "Destination: (add documents to anchor it)",
            "Destinazione: (aggiungi documenti per ancorarla)",
        )
    }

    // --- list columns ---

    pub fn column_document(&self) -> &'static str {
        self.pick("Document", "Documento")
    }

    pub fn column_status(&self) -> &'static str {
        self.pick("Status", "Stato")
    }

    pub fn column_time(&self) -> &'static str {
        self.pick("Time", "Tempo")
    }

    pub fn column_reasons(&self) -> &'static str {
        self.pick("Fallback reasons", "Motivi di fallback")
    }

    // --- row states ---

    pub fn row_pending(&self) -> &'static str {
        self.pick("Queued", "In coda")
    }

    pub fn row_working(&self) -> &'static str {
        self.pick("Converting...", "In conversione...")
    }

    pub fn row_done(&self) -> &'static str {
        self.pick("Done", "Completato")
    }

    pub fn row_failed(&self) -> &'static str {
        self.pick("Failed", "Errore")
    }

    pub fn row_skipped(&self) -> &'static str {
        self.pick("Skipped", "Saltato")
    }

    /// The row status as the list shows it, in the active language.
    pub fn row_status(&self, status: &crate::core::RowStatus) -> &'static str {
        match status {
            crate::core::RowStatus::Pending => self.row_pending(),
            crate::core::RowStatus::Working => self.row_working(),
            crate::core::RowStatus::Done => self.row_done(),
            crate::core::RowStatus::Failed(_) => self.row_failed(),
            crate::core::RowStatus::Skipped => self.row_skipped(),
        }
    }

    // --- the status line, always on (the core decides it) ---

    /// The line at rest, with no documents.
    pub fn status_ready(&self) -> &'static str {
        self.pick(
            "Ready: drag or pick .docx documents",
            "Pronto: trascina o scegli i documenti .docx",
        )
    }

    /// The merge phase, before the `Merged` event.
    pub fn status_fusing(&self) -> &'static str {
        self.pick("Merging the documents", "Unione dei documenti in corso")
    }

    /// The suffix asking for a refresh when the filter is stale (D3).
    pub fn status_stale_suffix(&self) -> &'static str {
        self.pick(
            " (filter changed: press Refresh)",
            " (filtro modificato: premi Aggiorna)",
        )
    }

    /// The queue at rest: "Queued: 3 documents".
    pub fn status_queued(&self, count: usize) -> String {
        format!(
            "{} {}",
            self.pick("Queued:", "In coda:"),
            match self.lang {
                Lang::En => plural(count, "document", "documents"),
                Lang::It => plural(count, "documento", "documenti"),
            }
        )
    }

    /// One entry being converted.
    pub fn status_converting(&self, done: usize, total: usize, name: &str) -> String {
        format!(
            "{} {done}/{total} - {name}",
            self.pick("Converting", "Conversione")
        )
    }

    /// One entry converted.
    pub fn status_converted(
        &self,
        done: usize,
        total: usize,
        name: &str,
        pages: usize,
        ms: u128,
    ) -> String {
        format!(
            "{} {done}/{total} - {name} - {} - {ms} ms",
            self.pick("Done", "Completato"),
            self.status_pages(pages)
        )
    }

    /// One entry failed.
    pub fn status_failed(&self, done: usize, total: usize, name: &str, error: &str) -> String {
        format!(
            "{} {done}/{total} - {name} - {error}",
            self.pick("Failed", "Errore")
        )
    }

    /// One entry skipped.
    pub fn status_skipped(&self, done: usize, total: usize, name: &str) -> String {
        format!(
            "{} {done}/{total} - {name}",
            self.pick("Skipped", "Saltato")
        )
    }

    /// The end-of-run summary.
    pub fn status_done(&self, converted: usize, failed: usize, skipped: usize) -> String {
        match self.lang {
            Lang::En => {
                format!("Done: {converted} converted - {failed} failed - {skipped} skipped")
            }
            Lang::It => format!(
                "Completato: {converted} convertiti - {failed} con errore - {skipped} saltati"
            ),
        }
    }

    /// The total pages of the summary.
    pub fn status_pages(&self, pages: usize) -> String {
        match self.lang {
            Lang::En => plural(pages, "page", "pages"),
            Lang::It => plural(pages, "pagina", "pagine"),
        }
    }

    /// The merge outcome of the summary.
    pub fn status_merged(&self, files: usize, pages: usize) -> String {
        format!(
            "{}: {} - {}",
            self.pick("Merged PDF", "PDF unito"),
            match self.lang {
                Lang::En => plural(files, "document", "documents"),
                Lang::It => plural(files, "documento", "documenti"),
            },
            self.status_pages(pages)
        )
    }

    /// The elapsed time of a run (T15e D10): seconds, one decimal -
    /// the decimal separator is a language fact (period in English,
    /// comma in Italian).
    pub fn elapsed_seconds(&self, ms: u64) -> String {
        match self.lang {
            // Two decimals: the census (screen 04) reads «0.41 s».
            Lang::En => format!("{:.2} s", ms as f64 / 1000.0),
            Lang::It => format!("{:.2} s", ms as f64 / 1000.0).replace('.', ","),
        }
    }

    /// The elapsed-time footer of the summary: "in 1.4 s" / "in 1,4 s".
    pub fn status_in_elapsed(&self, ms: u64) -> String {
        format!("{} {}", self.pick("in", "in"), self.elapsed_seconds(ms))
    }

    /// The processed counter of the fused status row (T15w): "Elaborati:
    /// 12/50 | 24%" - the resolved entries over the plan, with the
    /// integer percent.
    pub fn processed_count(&self, done: usize, total: usize) -> String {
        let percent = (done * 100).checked_div(total).unwrap_or(0);
        match self.lang {
            Lang::En => format!("Processed: {done}/{total} | {percent}%"),
            Lang::It => format!("Elaborati: {done}/{total} | {percent}%"),
        }
    }

    // --- the output row under the list ---

    /// The output row for the current choice: the anchored
    /// destination with its policy, the merged PDF, or the
    /// not-yet-anchored placeholder. The parenthetical speaks in
    /// lowercase (the radio labels are capitalized).
    pub fn output_row(&self, output: Option<&crate::core::OutputChoice>) -> String {
        match output {
            Some(crate::core::OutputChoice::Separate { dir, existing }) => format!(
                "{} {} ({}, {})",
                self.pick("Destination:", "Destinazione:"),
                dir.display(),
                self.pick("one PDF per document", "un PDF per documento"),
                self.existing_policy(*existing)
            ),
            Some(crate::core::OutputChoice::Merge { file }) => format!(
                "{} {} ({})",
                self.pick("Destination:", "Destinazione:"),
                file.display(),
                self.pick("one merged PDF", "un unico PDF unito")
            ),
            None => self.output_none().to_owned(),
        }
    }

    /// The collision policy for the output row.
    pub fn existing_policy(&self, existing: batch::ExistingFiles) -> &'static str {
        match existing {
            batch::ExistingFiles::Overwrite => self.pick("overwrite", "sovrascrivi"),
            batch::ExistingFiles::Skip => self.pick("skip existing", "salta gli esistenti"),
            batch::ExistingFiles::Error => self.pick("error if existing", "errore se esistenti"),
        }
    }

    // --- dialogs ---

    /// The filters of the document-open dialog.
    pub fn open_docx_filters(&self) -> &'static str {
        self.pick(
            "Word documents (*.docx)|All files (*.*)",
            "Documenti Word (*.docx)|Tutti i file (*.*)",
        )
    }

    /// The filters of the PDF-save dialog.
    pub fn save_pdf_filters(&self) -> &'static str {
        self.pick(
            "PDF documents (*.pdf)|All files (*.*)",
            "Documenti PDF (*.pdf)|Tutti i file (*.*)",
        )
    }

    pub fn msg_no_documents(&self) -> &'static str {
        self.pick(
            "Add some .docx documents first.",
            "Aggiungi prima qualche documento .docx.",
        )
    }

    /// The settings could not be written (they still apply for this
    /// session - the failure is on the disk side).
    pub fn msg_settings_save_failed(&self, errore: &std::io::Error) -> String {
        format!(
            "{}\n{errore}",
            self.pick(
                "The settings could not be saved:",
                "Impossibile salvare le impostazioni:"
            )
        )
    }

    pub fn msg_empty_plan(&self) -> &'static str {
        self.pick(
            "The list is empty: nothing to convert.",
            "L'elenco è vuoto: niente da convertire.",
        )
    }

    /// A path that cannot be added.
    pub fn msg_invalid_root(&self, path: &std::path::Path) -> String {
        format!(
            "{}\n{}",
            self.pick(
                "This path cannot be added:",
                "Questo percorso non può essere aggiunto:"
            ),
            path.display()
        )
    }

    /// An invalid pattern.
    pub fn msg_invalid_pattern(&self, message: &str) -> String {
        format!(
            "{}\n{message}",
            self.pick(
                "The name filter is not valid:",
                "Il filtro nomi non è valido:"
            )
        )
    }

    /// The engine did not start.
    pub fn msg_engine_failed(&self, message: &str) -> String {
        format!(
            "{}\n{message}",
            self.pick(
                "The conversion engine could not start:",
                "Il motore di conversione non è partito:"
            )
        )
    }

    /// The run failed on a write.
    pub fn msg_run_failed(&self, message: &str) -> String {
        format!(
            "{}\n{message}",
            self.pick("The conversion failed:", "La conversione è fallita:")
        )
    }

    /// The worker thread is gone.
    pub fn msg_worker_gone(&self) -> &'static str {
        self.pick(
            "The conversion process is not responding: restart the application.",
            "Il processo di conversione non risponde: riavvia l'applicazione.",
        )
    }

    // --- the wizard (UX05, section 5) ---

    /// The Back door of the navigation bar.
    pub fn nav_back(&self) -> &'static str {
        self.pick("Back", "Indietro")
    }

    /// The Next door of the navigation bar.
    pub fn nav_next(&self) -> &'static str {
        self.pick("Next", "Avanti")
    }

    /// The Back door of the summary: returns to the review.
    pub fn nav_back_to_list(&self) -> &'static str {
        self.pick("Back to list", "Torna all'elenco")
    }

    /// The title of the drop zone (section 5.1).
    pub fn drop_title(&self) -> &'static str {
        self.pick("Drop Word documents here", "Trascina qui i documenti Word")
    }

    /// The invitation under the title of the drop zone.
    pub fn drop_subtitle(&self) -> &'static str {
        self.pick(
            // The hyphen (not the em dash): the census text of
            // screen 01 speaks "engine - thousands" and the wider
            // dash would push the wrap past the census box.
            "Single files or whole folders. Everything is converted locally by the Rust engine - thousands of .docx in a few seconds.",
            "Singoli file o intere cartelle. Tutto viene convertito in locale dal motore Rust - migliaia di .docx in pochi secondi.",
        )
    }

    /// The note at the foot of the review list.
    pub fn drop_more(&self) -> &'static str {
        self.pick(
            "Drop more files or folders anywhere in this window to add them.",
            "Trascina altri file o cartelle in qualsiasi punto di questa finestra per aggiungerli.",
        )
    }

    /// The Add more door of the review header.
    pub fn add_more(&self) -> &'static str {
        self.pick("Add more", "Aggiungi altri")
    }

    /// The Clear all door of the review header.
    pub fn clear_all(&self) -> &'static str {
        self.pick("Clear all", "Svuota elenco")
    }

    /// The hover text of the remove door of a row.
    pub fn remove_tip(&self) -> &'static str {
        self.pick("Remove from list", "Rimuovi dall'elenco")
    }

    /// The subfolders checkbox of the drop zone (the full sentence of
    /// the spec, section 5.1).
    pub fn include_subfolders(&self) -> &'static str {
        self.pick(
            "Include subfolders when adding a folder",
            "Includi le sottocartelle quando aggiungi una cartella",
        )
    }

    /// The placeholder of the filter field of the review.
    pub fn filter_placeholder(&self) -> &'static str {
        self.pick("Filter by name\u{2026}", "Filtra per nome\u{2026}")
    }

    /// The Folder column of the review table.
    pub fn col_folder(&self) -> &'static str {
        self.pick("Folder", "Cartella")
    }

    /// The Size column of the review table.
    pub fn col_size(&self) -> &'static str {
        self.pick("Size", "Dimensione")
    }

    /// The subtitle of the review header: the folders and the total
    /// size. With no folder input only the size speaks.
    pub fn list_subtitle(&self, cartelle: usize, dimensione: &str) -> String {
        if cartelle == 0 {
            dimensione.to_owned()
        } else {
            format!(
                "{} \u{00B7} {dimensione}",
                plural(cartelle, "folder", "folders")
            )
        }
    }

    /// A byte size as the review speaks it (UX05: the Size column
    /// and the header subtitle).
    pub fn formato_dimensione(bytes: u64) -> String {
        const KB: f64 = 1024.0;
        const MB: f64 = 1024.0 * 1024.0;
        let valore = bytes as f64;
        if valore < KB {
            format!("{bytes} bytes")
        } else if valore < MB {
            let kb = valore / KB;
            if kb < 10.0 {
                format!("{kb:.1} KB")
            } else {
                format!("{kb:.0} KB")
            }
        } else {
            let mb = valore / MB;
            if mb < 10.0 {
                format!("{mb:.1} MB")
            } else {
                format!("{mb:.0} MB")
            }
        }
    }

    /// The hint of the navigation bar when there is nothing to do.
    pub fn add_to_continue(&self) -> &'static str {
        self.pick(
            "Add documents to continue",
            "Aggiungi documenti per continuare",
        )
    }

    /// The note beside the Cancel door of the converting step.
    pub fn stopping_note(&self) -> &'static str {
        self.pick(
            "Stopping keeps the PDFs already written",
            "Interrompere mantiene i PDF gi\u{00E0} scritti",
        )
    }

    /// The auto-advance note of the converting step.
    pub fn auto_next(&self) -> &'static str {
        // C3 (CLAUDE 14:17): the text changed with the tooltip law.
        self.pick(
            "Opens automatically when the conversion finishes",
            "Si apre automaticamente al termine della conversione",
        )
    }

    /// The Remaining metric of the converting card.
    pub fn metric_remaining(&self) -> &'static str {
        self.pick("Remaining", "Restante")
    }

    /// The With-fallback metric of the converting card.
    pub fn metric_with_fallback(&self) -> &'static str {
        self.pick("With fallback", "Con fallback")
    }

    /// The busy word of the single-screen status bar when the worker
    /// count is known (census 06: «Converting with 8 threads…»).
    pub fn status_converting_threads(&self, n: u8) -> String {
        format!(
            "{} {n} {}",
            self.pick("Converting with", "Conversione con"),
            self.pick("threads\u{2026}", "thread\u{2026}")
        )
    }

    /// The estimate mark of the Remaining metric.
    pub fn approx(&self, testo: &str) -> String {
        // The census 06 (01/12/2026): the tilde, not the almost-equal.
        format!("~ {testo}")
    }

    /// The title of the Just converted card.
    pub fn live_title(&self) -> &'static str {
        self.pick("Just converted", "Appena convertiti")
    }

    /// The completion line of the summary hero.
    pub fn summary_complete(&self) -> &'static str {
        self.pick("Conversion complete", "Conversione completata")
    }

    /// The headline of the summary hero: the PDFs and the time. The
    /// count speaks the thousands format of the census («1,248»).
    pub fn summary_pdfs(&self, n: usize) -> String {
        format!("{} {}", migliaia(n), self.pick("PDFs", "PDF"))
    }

    /// The "in" that joins the PDFs and the time of the headline.
    pub fn summary_in(&self) -> &'static str {
        self.pick("in", "in")
    }

    /// The saved-to line of the summary hero.
    pub fn summary_saved_to(&self, percorso: &str, modo: &str) -> String {
        format!(
            "{} {percorso} \u{00B7} {modo}",
            self.pick("Saved to", "Salvato in")
        )
    }

    /// The bare "documents" word of the converting headline (the
    /// mockup: "812 of 1,248 documents").
    /// The «of» of the progress headline ("812 of 1,248 documents").
    pub fn of_word(&self) -> &'static str {
        self.pick("of", "su")
    }

    pub fn documents_word(&self) -> &'static str {
        self.pick("documents", "documenti")
    }

    /// The lead of the converting "Saving to" line (the mockup
    /// paints the path mono in the text color).
    pub fn saving_to_lead(&self) -> &'static str {
        self.pick("Saving to ", "Salvataggio in ")
    }

    /// The lead word of the saved-to line (the mockup paints the
    /// path mono in the text color between two muted runs).
    pub fn summary_saved_to_lead(&self) -> &'static str {
        self.pick("Saved to ", "Salvato in ")
    }

    /// The tail (the dot and the mode) of the saved-to line.
    pub fn summary_saved_to_tail(&self, modo: &str) -> String {
        format!(" \u{00B7} {modo}")
    }

    /// The Convert again door of the summary bar.
    pub fn convert_again(&self) -> &'static str {
        self.pick("Convert again", "Riconverti")
    }

    /// The Export report door of the summary bar (RB-6: the export
    /// function waits for the backend - the door paints quiet).
    pub fn action_export_report(&self) -> &'static str {
        self.pick("Export report", "Esporta report")
    }

    // --- the existing-files law (UX06, section 8) ---

    /// The title of the clear-destination modal (§8.2).
    pub fn confirm_clear_title(&self) -> &'static str {
        self.pick(
            "Clear destination folder?",
            "Svuotare la cartella di destinazione?",
        )
    }

    /// The body of the clear-destination modal: the real count, what
    /// happens, what is never touched.
    pub fn confirm_clear_body(&self, n: usize) -> String {
        format!(
            "{} {}",
            self.confirm_clear_lead(n),
            self.confirm_clear_tail()
        )
    }

    /// The bold lead of the §8.2 body (the mockup paints the count
    /// in the text color, the rest muted).
    pub fn confirm_clear_lead(&self, n: usize) -> String {
        format!("{} {}", n, self.pick("PDF files", "file PDF"))
    }

    /// The muted tail of the §8.2 body.
    pub fn confirm_clear_tail(&self) -> &'static str {
        self.pick(
            " will be moved to the Recycle Bin before converting. Subfolders and other file types are not touched.",
            " verranno spostati nel Cestino prima di convertire. Le sottocartelle e gli altri tipi di file non vengono toccati.",
        )
    }

    /// The confirming door of the clear-destination modal.
    pub fn confirm_clear_ok(&self) -> &'static str {
        self.pick("Clear and convert", "Svuota e converti")
    }

    /// The bin line of the summary hero (§5.4): speaks only when the
    /// bin was used.
    pub fn summary_trashed(&self, n: usize) -> String {
        format!(
            "{} {}",
            n,
            self.pick(
                "old PDFs moved to the Recycle Bin before converting",
                "vecchi PDF spostati nel Cestino prima di convertire",
            )
        )
    }

    /// A failed move to the Recycle Bin.
    pub fn msg_bin_failed(&self, errore: &str) -> String {
        format!(
            "{}\n{errore}",
            self.pick(
                "The PDFs could not be moved to the Recycle Bin:",
                "Impossibile spostare i PDF nel Cestino:"
            )
        )
    }

    // --- the details of the summary (UX07, section 5.4) ---

    /// The title of the fallback reasons card.
    pub fn summary_fallback_reasons(&self) -> &'static str {
        self.pick("Fallback reasons", "Motivi di fallback")
    }

    /// The link of the fallback card: walks to the filtered list.
    pub fn summary_show_n(&self, n: usize) -> String {
        format!(
            "{} {}",
            self.pick("Show", "Mostra"),
            plural(n, "document", "documents")
        )
    }

    /// The title of the slowest documents card.
    pub fn summary_slowest(&self) -> &'static str {
        self.pick("Slowest documents", "Documenti più lenti")
    }

    // --- the converting screen (mockup wizard-2) ---

    /// The headline of the progress hero: "812 of 1,248 documents".
    pub fn converting_headline(&self, fatti: usize, totale: usize) -> String {
        format!(
            "{} {} {} {}",
            fatti,
            self.pick("of", "su"),
            totale,
            self.pick("documents", "documenti")
        )
    }

    /// The "Live" word of the Just converted header.
    pub fn live_word(&self) -> &'static str {
        self.pick("Live", "In diretta")
    }

    /// The title of the fallback card DURING the run.
    pub fn fallback_so_far(&self) -> &'static str {
        self.pick("Fallback so far", "Fallback finora")
    }

    /// The threads sub-line (RB-2: the count waits for the backend -
    /// the em dash speaks). The census reads «8 worker threads»:
    /// the count leads.
    pub fn worker_threads(&self, threads: &str) -> String {
        format!(
            "{threads} {}",
            self.pick("worker threads", "thread di lavoro")
        )
    }

    /// The slowest sub-line of the Avg tile on the summary
    /// (census 05: «Slowest 18.6 ms»).
    pub fn slowest_inline(&self, ms: u128) -> String {
        format!("{} {:.1} ms", self.pick("Slowest", "Più lento"), ms as f64)
    }

    /// The static detail of a fallback feature (census 05: the
    /// right-aligned note of each reason row). The engine cannot
    /// name the actual fonts yet (RB-7): the copy speaks the
    /// typical case, empty for unknown features.
    pub fn fallback_detail(&self, feature: &str) -> &'static str {
        match feature {
            "Font substitution" => self.pick(
                "Calibri \u{2192} Carlito, Cambria \u{2192} Caladea",
                "Calibri \u{2192} Carlito, Cambria \u{2192} Caladea",
            ),
            "Embedded object rasterized" => self.pick("OLE charts, Visio", "Grafici OLE, Visio"),
            "Unsupported field code" => self.pick(
                "Rendered as last cached value",
                "Renderizzato con l'ultimo valore in cache",
            ),
            _ => "",
        }
    }

    /// The reason word of a fallback row in the single list (census
    /// 06: the feature spoken the way the user reads it, the
    /// substituted fonts named for the substitution).
    pub fn list_fallback_reason(&self, feature: &str) -> String {
        match feature {
            "Font substitution" => self
                .pick(
                    "Font substitution: Calibri \u{2192} Carlito",
                    "Sostituzione font: Calibri \u{2192} Carlito",
                )
                .to_owned(),
            "Embedded object rasterized" => self
                .pick(
                    "Embedded OLE chart rasterized",
                    "Grafico OLE incorporato rasterizzato",
                )
                .to_owned(),
            altro => altro.to_owned(),
        }
    }

    /// The "0 failed" sub-line of the With-fallback tile.
    pub fn failed_zero(&self) -> &'static str {
        self.pick("0 failed", "0 falliti")
    }

    // --- the §8.3 Clear-list modal (census 09) ---

    /// The title of the Clear-list modal (census 09: «Remove 1,248
    /// documents from the list?»).
    pub fn confirm_remove_title(&self, n: usize) -> String {
        format!(
            "{} {} {}",
            self.pick("Remove", "Rimuovere"),
            migliaia(n),
            self.pick("documents from the list?", "documenti dall'elenco?")
        )
    }

    /// The lead of the Clear-list body: what happens to the list.
    pub fn confirm_remove_lead(&self) -> &'static str {
        self.pick(
            "The list is emptied and you go back to step 1. ",
            "L'elenco viene svuotato e torni al passo 1. ",
        )
    }

    /// The bold reassurance of the Clear-list body: the disk is safe.
    pub fn confirm_remove_bold(&self) -> &'static str {
        self.pick(
            "Files on disk are not touched",
            "I file su disco non vengono toccati",
        )
    }

    /// The tail of the Clear-list body.
    pub fn confirm_remove_tail(&self) -> &'static str {
        self.pick(
            ": nothing is deleted or moved.",
            ": niente viene cancellato o spostato.",
        )
    }

    /// The confirming door of the Clear-list modal (census 09).
    pub fn confirm_remove_go(&self) -> &'static str {
        self.pick("Remove from list", "Rimuovi dall'elenco")
    }

    // --- the moving modal (census 10) ---

    /// The primary of the moving modal (census 10: «Moving to Recycle
    /// Bin…» - the door is NOT clickable while the move runs).
    pub fn moving_title(&self) -> &'static str {
        self.pick(
            "Moving to Recycle Bin\u{2026}",
            "Sposto nel cestino\u{2026}",
        )
    }

    /// The tail of the moving progress line (census 10: «… moved ·
    /// Esc is disabled until it finishes»).
    pub fn moving_esc_note(&self) -> &'static str {
        self.pick(
            "Esc is disabled until it finishes",
            "Esc \u{E8} disattivato fino alla fine",
        )
    }

    // --- the merge notices and the report (the user's review, 1 dic 2026) ---

    /// The merge notice when some documents failed but the merged
    /// PDF was written with the converted ones.
    pub fn msg_merge_partial(&self, uniti: usize, falliti: usize) -> String {
        match self.lang {
            Lang::En => format!(
                "The merged PDF contains {} {}. {} did not convert and {} not in it.",
                migliaia(uniti),
                if uniti == 1 { "document" } else { "documents" },
                migliaia(falliti),
                if falliti == 1 { "is" } else { "are" }
            ),
            Lang::It if falliti == 1 => format!(
                "Il PDF unito contiene {} documenti. 1 non ha convertito e non \u{E8} incluso.",
                migliaia(uniti)
            ),
            Lang::It => format!(
                "Il PDF unito contiene {} documenti. {} non hanno convertito e non sono inclusi.",
                migliaia(uniti),
                migliaia(falliti)
            ),
        }
    }

    /// The merge notice when nothing converted: no merged PDF.
    pub fn msg_merge_none(&self, falliti: usize) -> String {
        match self.lang {
            Lang::En => format!(
                "None of the {} documents converted: the merged PDF was not written. See the reasons in the list.",
                migliaia(falliti)
            ),
            Lang::It => format!(
                "Nessuno dei {} documenti ha convertito: il PDF unito non \u{E8} stato creato. I motivi sono nell'elenco.",
                migliaia(falliti)
            ),
        }
    }

    /// The write failure of the saved report.
    pub fn msg_report_failed(&self, errore: &str) -> String {
        match self.lang {
            Lang::En => format!("The report was not saved: {errore}"),
            Lang::It => format!("Il report non \u{E8} stato salvato: {errore}"),
        }
    }

    /// The CSV header of the conversion report: the PIPE divides -
    /// the commas and the semicolons live inside the descriptions
    /// (the user's review, 01/12/2026).
    pub fn report_csv_header(&self) -> String {
        match self.lang {
            Lang::En => "n|file|status|ms|note".to_owned(),
            Lang::It => "n|file|stato|ms|nota".to_owned(),
        }
    }

    /// The totals row of the CSV report.
    pub fn report_csv_totals(&self, convertiti: usize, falliti: usize, fallback: usize) -> String {
        match self.lang {
            Lang::En => format!(
                "totals|{} converted|{} failed|{} with fallback",
                migliaia(convertiti),
                migliaia(falliti),
                migliaia(fallback)
            ),
            Lang::It => format!(
                "totali|{} convertiti|{} falliti|{} con fallback",
                migliaia(convertiti),
                migliaia(falliti),
                migliaia(fallback)
            ),
        }
    }

    /// The merge row of the CSV report.
    pub fn report_csv_merged(&self, file: &str, documenti: usize, pagine: usize) -> String {
        match self.lang {
            Lang::En => format!(
                "merge|{file}|{} documents|{} pages",
                migliaia(documenti),
                migliaia(pagine)
            ),
            Lang::It => format!(
                "unione|{file}|{} documenti|{} pagine",
                migliaia(documenti),
                migliaia(pagine)
            ),
        }
    }
}
