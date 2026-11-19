// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! T15d (decision D1): ogni stringa visibile all'utente della GUI
//! vive qui, in italiano. Il guscio e il core non annidano letterali:
//! una traduzione futura sostituisce questo modulo e non tocca
//! layout né logica (le lingue si agganciano ai controlli attraverso
//! i tooltip, decisione del revisore 19 nov 2026).

// --- finestra e riga delle azioni ---

/// Il titolo della finestra: il nome del prodotto (T14c).
pub const TITLE: &str = "MantoConvertPdf";

/// Il titolo della finestra col nome del prodotto e la versione
/// (T15h): la versione è sorgente-unica, quella del pacchetto del
/// workspace — la stessa che il Producer scrive nei PDF.
pub fn window_title() -> String {
    concat!("MantoConvertPdf ", env!("CARGO_PKG_VERSION")).to_owned()
}

// --- tooltip (D2: i pulsanti icona-solo parlano solo qui) ---

pub const ADD_FILES_TIP: &str = "Aggiungi documenti Word (.docx).";
pub const ADD_FOLDER_TIP: &str = "Aggiungi una cartella: i .docx dentro entrano in elenco.";
pub const REFRESH_TIP: &str = "Aggiorna l'elenco delle cartelle con il filtro attuale.";
pub const CONVERT_TIP: &str = "Converte i documenti in PDF.";
pub const CHOOSE_OUTPUT_TIP: &str = "Scegli dove salvare i PDF.";
pub const OPEN_OUTPUT_TIP: &str = "Apri la cartella dei risultati.";

// --- riga del filtro ---

pub const FILTER_LABEL: &str = "Filtro nomi:";
pub const RECURSIVE: &str = "Anche nelle sottocartelle";

// --- blocco destinazione ---

pub const SEPARATE: &str = "Un PDF per documento";
pub const MERGE: &str = "Un unico PDF unito";
pub const SKIP_EXISTING: &str = "Non sovrascrivere i PDF esistenti";

/// La destinazione quando ancora non c'è (ancorata al primo add).
pub const OUTPUT_NONE: &str = "Destinazione: (aggiungi documenti per ancorarla)";

// --- colonne dell'elenco ---

pub const COLUMN_DOCUMENT: &str = "Documento";
pub const COLUMN_STATUS: &str = "Stato";
pub const COLUMN_TIME: &str = "Tempo";
pub const COLUMN_REASONS: &str = "Motivi di fallback";

// --- stato delle righe ---

pub const ROW_PENDING: &str = "In coda";
pub const ROW_WORKING: &str = "In conversione...";
pub const ROW_DONE: &str = "Completato";
pub const ROW_FAILED: &str = "Errore";
pub const ROW_SKIPPED: &str = "Saltato";

// --- la riga di stato, sempre accesa (il core la decide) ---

/// La linea a riposo, senza documenti.
pub const STATUS_READY: &str = "Pronto: trascina o scegli i documenti .docx";

/// La fase di unione, prima dell'evento `Merged`.
pub const STATUS_FUSING: &str = "Unione dei documenti in corso";

/// L'appendede che chiede il refresh quando il filtro è stantio (D3).
pub const STATUS_STALE_SUFFIX: &str = " (filtro modificato: premi Aggiorna)";

/// La coda a riposo: "In coda: 3 documenti".
pub fn status_queued(count: usize) -> String {
    format!("In coda: {}", plural(count, "documento", "documenti"))
}

/// La conversione in corso di una voce.
pub fn status_converting(done: usize, total: usize, name: &str) -> String {
    format!("Conversione {done}/{total} - {name}")
}

/// Una voce convertita.
pub fn status_converted(done: usize, total: usize, name: &str, pages: usize, ms: u128) -> String {
    format!(
        "Completato {done}/{total} - {name} - {} - {ms} ms",
        plural(pages, "pagina", "pagine")
    )
}

/// Una voce fallita.
pub fn status_failed(done: usize, total: usize, name: &str, error: &str) -> String {
    format!("Errore {done}/{total} - {name} - {error}")
}

/// Una voce saltata.
pub fn status_skipped(done: usize, total: usize, name: &str) -> String {
    format!("Saltato {done}/{total} - {name}")
}

/// Il riepilogo a fine corsa.
pub fn status_done(converted: usize, failed: usize, skipped: usize) -> String {
    format!("Completato: {converted} convertiti - {failed} con errore - {skipped} saltati")
}

/// Le pagine totali del riepilogo.
pub fn status_pages(pages: usize) -> String {
    plural(pages, "pagina", "pagine")
}

/// L'esito dell'unione nel riepilogo.
pub fn status_merged(files: usize, pages: usize) -> String {
    format!(
        "PDF unito: {} - {}",
        plural(files, "documento", "documenti"),
        plural(pages, "pagina", "pagine")
    )
}

/// Il tempo di elaborazione di una corsa (T15e D10): secondi, un
/// decimale, virgola italiana — "1,4 s".
pub fn elapsed_seconds(ms: u64) -> String {
    format!("{:.1} s", ms as f64 / 1000.0).replace('.', ",")
}

/// La riga di destinazione sotto l'elenco.
pub fn output_separate(dir: &std::path::Path, policy: &str) -> String {
    format!(
        "Destinazione: {} (un PDF per documento, {policy})",
        dir.display()
    )
}

/// La riga di destinazione in modalità unione.
pub fn output_merge(file: &std::path::Path) -> String {
    format!("Destinazione: {} (un unico PDF unito)", file.display())
}

/// La politica di collisione in italiano, per la riga di destinazione.
pub fn existing_policy(existing: batch::ExistingFiles) -> &'static str {
    match existing {
        batch::ExistingFiles::Overwrite => "sovrascrivi",
        batch::ExistingFiles::Skip => "salta gli esistenti",
        batch::ExistingFiles::Error => "errore se esistenti",
    }
}

// --- dialoghi ---

/// I filtri del dialogo di apertura dei documenti.
pub const OPEN_DOCX_FILTERS: &str = "Documenti Word (*.docx)|Tutti i file (*.*)";

/// I filtri del dialogo di salvataggio del PDF.
pub const SAVE_PDF_FILTERS: &str = "Documenti PDF (*.pdf)|Tutti i file (*.*)";

pub const MSG_NO_DOCUMENTS: &str = "Aggiungi prima qualche documento .docx.";
pub const MSG_EMPTY_PLAN: &str = "L'elenco è vuoto: niente da convertire.";

/// Un percorso che non può essere aggiunto.
pub fn msg_invalid_root(path: &std::path::Path) -> String {
    format!(
        "Questo percorso non può essere aggiunto:\n{}",
        path.display()
    )
}

/// Un pattern non valido.
pub fn msg_invalid_pattern(message: &str) -> String {
    format!("Il filtro nomi non è valido:\n{message}")
}

/// Il motore non è partito.
pub fn msg_engine_failed(message: &str) -> String {
    format!("Il motore di conversione non è partito:\n{message}")
}

/// La corsa è fallita su una scrittura.
pub fn msg_run_failed(message: &str) -> String {
    format!("La conversione è fallita:\n{message}")
}

/// Il thread worker è morto.
pub const MSG_WORKER_GONE: &str =
    "Il processo di conversione non risponde: riavvia l'applicazione.";

// --- colori della riga di stato (D5) ---

/// Tutto bene: verde.
pub const COLOR_OK: [u8; 3] = [0, 128, 0];
/// Una corsa con errori: rosso.
pub const COLOR_FAILED: [u8; 3] = [200, 0, 0];
/// Filtro stantio: arancione.
pub const COLOR_STALE: [u8; 3] = [210, 110, 0];

// --- tipografia (D2/D5) ---

/// Il font di icone di sistema: i pulsanti icona-solo ne mostrano i
/// glifi (zero asset binari, il codice è l'icona).
pub const ICON_FONT_FAMILY: &str = "Segoe MDL2 Assets";

/// Il glifo del pulsante "aggiungi documenti" (Segoe MDL2, Document).
pub const GLYPH_ADD_FILES: &str = "\u{E8A5}";
/// Il glifo del pulsante "aggiungi cartella" (Segoe MDL2, NewFolder).
pub const GLYPH_ADD_FOLDER: &str = "\u{E8F4}";
/// Il glifo del pulsante "aggiorna" (Segoe MDL2, Refresh).
pub const GLYPH_REFRESH: &str = "\u{E72C}";
/// Il glifo del pulsante "scegli destinazione" (Segoe MDL2, Folder).
pub const GLYPH_CHOOSE_OUTPUT: &str = "\u{E8B7}";
/// Il glifo del pulsante "apri cartella" (Segoe MDL2, FolderOpen).
pub const GLYPH_OPEN_OUTPUT: &str = "\u{E838}";
/// Il glifo del pulsante Converti (Segoe MDL2, Play; T15e D8: anche
/// l'azione principale è icona-solo, il tooltip la nomina).
pub const GLYPH_CONVERT: &str = "\u{E768}";

/// Il plurale italiano: "1 documento" / "3 documenti".
pub fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}
