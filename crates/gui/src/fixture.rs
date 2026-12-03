// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program.
// If not, see <https://www.gnu.org/licenses/>.

//! The fixture of the mockup-fidelity loop (the skill, section 5):
//! with the `mockup` feature the binary paints a screen with the
//! SAME sample data as the mockups - the same names, the same
//! folders, the same byte sizes - so the app screenshot and the
//! mockup PNG are directly comparable. Everything here lives behind
//! the feature; a shipped binary carries none of it.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use batch::{BatchEvent, ExistingFiles};

use crate::core::{Session, SessionOptions};
use crate::finestra::{CorpoDelWorker, Finestra, ToUi};
use crate::settings::Layout;
use crate::tema::ThemeId;

/// The census of the mockup tables: (name, folder under the root,
/// byte size).
const CENSIMENTO: &[(&str, &str, u64)] = &[
    (
        "Contratto_fornitura_2026_041.docx",
        r"Archivio\Contratti\2026",
        184 * 1024,
    ),
    (
        "Verbale_assemblea_ottobre.docx",
        r"Archivio\Verbali",
        96 * 1024,
    ),
    (
        "Relazione_tecnica_impianto_B.docx",
        r"Archivio\Progetti\Impianto B",
        2_400_000,
    ),
    (
        "Offerta_cliente_Rossi_v3.docx",
        r"Archivio\Offerte",
        212 * 1024,
    ),
    (
        "Manuale_operativo_rev7.docx",
        "Archivio\\Qualit\u{00E0}",
        1_100_000,
    ),
    ("Preventivo_2026_118.docx", r"Archivio\Offerte", 88 * 1024),
    ("Preventivo_2026_119.docx", r"Archivio\Offerte", 91 * 1024),
    (
        "Lettera_incarico_Bianchi.docx",
        r"Archivio\Incarichi",
        64 * 1024,
    ),
    (
        "Lettera_incarico_Verdi.docx",
        r"Archivio\Incarichi",
        61 * 1024,
    ),
];

/// The destination the mockups speak.
pub const DESTINAZIONE: &str = r"D:\Archivio\PDF\2026";

/// The screens the fixture speaks.
pub const SCHEMI: &[&str] = &[
    "wizard-1",
    "wizard-1b",
    "wizard-1b-confirm",
    "wizard-2",
    "wizard-3",
    "single",
    "converting",
    "summary",
    "review",
    "confirm",
    "about",
    "single-converting",
    "confirm-list",
    "moving",
    "single-done",
];

/// A fixture command parsed from the command line:
/// `--fixture <screen> --theme <light|dark> --shot <out.png>`.
pub struct Comando {
    pub schema: String,
    pub tema: crate::tema::ThemeId,
    pub percorso: std::path::PathBuf,
}

/// Reads the fixture command from the arguments; `None` when the
/// binary was started without them.
pub fn leggi_args() -> Option<Comando> {
    let args: Vec<String> = std::env::args().collect();
    let valore = |chiave: &str| -> Option<String> {
        args.iter()
            .position(|a| a == chiave)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let schema = valore("--fixture")?;
    if !riconosci(&schema) {
        eprintln!("unknown fixture {schema:?} - the screens are {SCHEMI:?}");
        return None;
    }
    let tema = match valore("--theme").as_deref() {
        Some("light") => crate::tema::ThemeId::Light,
        _ => crate::tema::ThemeId::Dark,
    };
    let percorso = std::path::PathBuf::from(valore("--shot")?);
    Some(Comando {
        schema,
        tema,
        percorso,
    })
}

/// Whether `nome` is a fixture screen.
pub fn riconosci(nome: &str) -> bool {
    SCHEMI.contains(&nome)
}

thread_local! {
    /// The screen being built: it names the fixture folders, so the
    /// painted paths are the same on every run (no process id) and
    /// two screens built in parallel never share (and delete) a folder.
    static SCHEMA: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// The fixture-folder suffix of the screen being built.
fn schema_corrente() -> String {
    SCHEMA.with(|s| {
        let s = s.borrow();
        if s.is_empty() {
            "base".to_owned()
        } else {
            s.clone()
        }
    })
}

/// The scratch root of the fixture: the census tree, with the exact
/// byte sizes of the mockups.
fn pianta() -> PathBuf {
    let radice = std::env::temp_dir().join(format!("manto-fixture-{}", schema_corrente()));
    let _ = std::fs::remove_dir_all(&radice);
    std::fs::create_dir_all(&radice).expect("the fixture root builds");
    for (nome, cartella, byte) in CENSIMENTO {
        let dir = radice.join(cartella);
        std::fs::create_dir_all(&dir).expect("the fixture folder builds");
        let percorso = dir.join(nome);
        let file = std::fs::File::create(&percorso).expect("the seed opens");
        file.set_len(*byte).expect("the seed takes its mockup size");
    }
    radice
}

/// The window over the fixture of one screen, wearing a theme. The
/// screens that speak a run start it here (the bodies are scripted;
/// the run resolves over the warm-up frames).
pub fn finestra(schema: &str, tema: ThemeId, ctx: &eframe::egui::Context) -> Finestra {
    SCHEMA.with(|s| *s.borrow_mut() = schema.to_owned());
    let mut sessione = Session::new(SessionOptions {
        pattern: None,
        recursive: true,
        existing: ExistingFiles::Overwrite,
    });
    match schema {
        // Step 1: the empty drop zone.
        "wizard-1" => {}
        // The census dataset of screen 04: 1,248 documents in an
        // EXPLICIT row order (the Just-converted list reads
        // rows().rev() - the four census names ride at the end).
        "converting" => {
            sessione
                .add_paths(&pianta_converting())
                .expect("the census joins");
        }
        // The census dataset of screen 05: the same 1,248 documents,
        // the three slowest names the summary card reads at the end
        // of the row order.
        "summary" => {
            sessione
                .add_paths(&pianta_summary())
                .expect("the census joins");
        }
        // The census dataset of screen 02: 1,248 documents across 3
        // folder inputs, the nine census names as the FIRST rows.
        "review" => {
            sessione
                .add_paths(&pianta_review())
                .expect("the census joins");
        }
        // The census dataset of screen 03: the review state of 02
        // with the clear-destination modal open (the destination
        // carries 312 old PDFs).
        "confirm" => {
            sessione
                .add_paths(&pianta_review())
                .expect("the census joins");
        }
        // The census dataset of screen 08: the review state of 02
        // with the About popover open.
        "about" => {
            sessione
                .add_paths(&pianta_review())
                .expect("the census joins");
        }
        // The census dataset of screen 06: the single screen mid-run
        // (812 of 1,248, two documents converting).
        "single-converting" => {
            sessione
                .add_paths(&pianta_review())
                .expect("the census joins");
        }
        // The census dataset of screen 09: the review under the
        // Clear-all ask (the unconverted list).
        "confirm-list" => {
            sessione
                .add_paths(&pianta_review())
                .expect("the census joins");
        }
        // The census dataset of screen 10: the review under the
        // moving modal (the same 312 PDFs of 03).
        "moving" => {
            sessione
                .add_paths(&pianta_review())
                .expect("the census joins");
        }
        // The census dataset of screen 11: the single screen with the
        // run resolved (1,248 of 1,248, the fourteen fallback rows).
        "single-done" => {
            sessione
                .add_paths(&pianta_single_completata())
                .expect("the census joins");
        }
        // The review (and its confirm modal), the single screen, the
        // converting card and the summary all live over the census.
        _ => {
            let radice = pianta();
            sessione
                .add_paths(std::slice::from_ref(&radice))
                .expect("the census joins");
        }
    }
    let mut f = match schema {
        "wizard-2" => Finestra::con_corpo(sessione, tema, corpo_in_sospeso()),
        "wizard-3" => Finestra::con_corpo(sessione, tema, corpo_risolto()),
        "converting" => Finestra::con_corpo(sessione, tema, corpo_converting_censimento()),
        "summary" => Finestra::con_corpo(sessione, tema, corpo_summary_censimento()),
        "single-converting" => Finestra::con_corpo(sessione, tema, corpo_single_censimento()),
        "single-done" => Finestra::con_corpo(sessione, tema, corpo_single_completato()),
        _ => Finestra::nuova(sessione, tema),
    };
    // The destination of the mockups, except on step 1.
    if schema != "wizard-1" {
        f.uscita_scelta(std::path::Path::new(DESTINAZIONE));
    }
    match schema {
        "wizard-1" => {
            // The census of screen 01 speaks the mockup placeholder
            // version «engine 0.1.0», not the crate one.
            f.fissa_versione("0.1.0");
        }
        "single" => {
            f.scegli_layout(Layout::SingleScreen);
            f.converti(ctx);
        }
        "wizard-2" => {
            f.imposta_soglia_passo_2(0);
            f.converti(ctx);
        }
        "converting" => {
            f.imposta_soglia_passo_2(0);
            f.converti(ctx);
        }
        "wizard-3" => {
            f.converti(ctx);
        }
        "summary" => {
            f.converti(ctx);
        }
        "wizard-1b-confirm" => {
            // The 8.2 modal: the destination carries two PDFs and
            // the flag asks before the run.
            let due = std::env::temp_dir().join(format!("manto-fixture-pdf-{}", schema_corrente()));
            let _ = std::fs::remove_dir_all(&due);
            std::fs::create_dir_all(&due).expect("the pdf fixture builds");
            std::fs::write(due.join("uno.pdf"), b"old pdf").expect("the pdf writes");
            std::fs::write(due.join("due.pdf"), b"old pdf").expect("the pdf writes");
            f.uscita_scelta(&due);
            f.imposta_svuota_destinazione(true);
            f.apri_conferma_svuotamento();
        }
        "confirm" => {
            // The census modal of screen 03: the destination carries
            // the 312 old PDFs the body counts - AT THE CENSUS PATH
            // itself (CLAUDE's A3, 01/12/2026: «con il percorso del
            // census il box torna»). The path is mockup-invented:
            // the fixture owns it - a MARKER file says so (the first
            // run builds it, the later runs rebuild it; a real
            // D:\Archivio without the marker is never touched and
            // the temp fallback speaks).
            let census = std::path::Path::new(DESTINAZIONE);
            let marcatore = census.join(".manto-fixture");
            let nostro = !std::path::Path::new(r"D:\Archivio").exists() || marcatore.exists();
            if nostro {
                let _ = std::fs::remove_dir_all(census);
                std::fs::create_dir_all(census).expect("the census destination builds");
                for i in 0..312 {
                    std::fs::write(census.join(format!("vecchio_{i:03}.pdf")), b"old pdf")
                        .expect("the pdf writes");
                }
                std::fs::write(&marcatore, b"fixture").expect("the marker writes");
                f.uscita_scelta(census);
            } else {
                // A real archive lives there: the temp fallback (the
                // old fixture artifact - the status box runs past
                // the census).
                let trefettoria = std::env::temp_dir()
                    .join(format!("manto-fixture-pdf-312-{}", schema_corrente()));
                let _ = std::fs::remove_dir_all(&trefettoria);
                std::fs::create_dir_all(&trefettoria).expect("the pdf fixture builds");
                for i in 0..312 {
                    std::fs::write(trefettoria.join(format!("vecchio_{i:03}.pdf")), b"old pdf")
                        .expect("the pdf writes");
                }
                f.uscita_scelta(&trefettoria);
            }
            f.imposta_svuota_destinazione(true);
            f.apri_conferma_svuotamento();
        }
        "about" => {
            // The census popover of screen 08: the About card over
            // the review of 02.
            f.apri_about();
        }
        "confirm-list" => {
            // The census modal of screen 09: the Clear-all ask over
            // the unconverted review.
            f.svuota_lista();
        }
        "moving" => {
            // The census modal of screen 10: the §8.2 word spoken,
            // the move held at 128 of 312 (the flag stays checked
            // under the veil).
            f.imposta_svuota_destinazione(true);
            f.fissa_spostamento(128, 312);
        }
        "single-converting" => {
            // The census run of screen 06: the single screen mid-run.
            f.scegli_layout(Layout::SingleScreen);
            f.imposta_soglia_passo_2(0);
            f.converti(ctx);
        }
        "single-done" => {
            // The census run of screen 11: the single screen with the
            // run resolved.
            f.scegli_layout(Layout::SingleScreen);
            f.converti(ctx);
        }
        _ => {}
    }
    // The toast (if a view switch raised it) never expires in a
    // fixture: the golden frame must not depend on the machine load.
    f.fissa_toast();
    f
}

/// The census plant of screen 11 (C5): the 14 fallback documents of
/// the completed run, plus 1,234 clean fillers below the filter (the
/// pills speak All 1,248 / Done 1,234 / Fallback 14).
fn pianta_single_completata() -> Vec<std::path::PathBuf> {
    let radice = std::env::temp_dir().join(format!("manto-single-done-{}", schema_corrente()));
    let _ = std::fs::remove_dir_all(&radice);
    std::fs::create_dir_all(&radice).expect("the single-done fixture builds");
    // (name, folder): the fourteen census fallback rows.
    let quattordici: &[(&str, &str)] = &[
        (
            "Relazione_tecnica_impianto_B.docx",
            r"Archivio\Progetti\Impianto B",
        ),
        ("Capitolato_lavori_2026.docx", r"Archivio\Progetti"),
        ("Manuale_operativo_rev7.docx", "Archivio\\Qualit\u{00E0}"),
        ("Offerta_cliente_Neri_v2.docx", r"Archivio\Offerte"),
        ("Verbale_cda_settembre.docx", r"Archivio\Verbali"),
        ("Scheda_prodotto_X200.docx", r"Archivio\Prodotti"),
        ("Report_qualit\u{00E0}_Q3.docx", "Archivio\\Qualit\u{00E0}"),
        ("Procedura_acquisti_rev3.docx", r"Archivio\Procedure"),
        (
            "Contratto_manutenzione_2026.docx",
            r"Archivio\Contratti\2026",
        ),
        ("Circolare_interna_11.docx", r"Archivio\Comunicazioni"),
        ("Planimetria_sede_note.docx", r"Archivio\Progetti\Sede"),
        ("Listino_prezzi_2026.docx", r"Archivio\Offerte"),
        ("Verbale_collaudo_linea_3.docx", r"Archivio\Verbali"),
        ("Nota_spese_ottobre.docx", r"Archivio\Amministrazione"),
    ];
    let mut percorsi = Vec::with_capacity(1248);
    for (nome, cartella) in quattordici {
        let dir = radice.join(cartella);
        std::fs::create_dir_all(&dir).expect("the fixture folder builds");
        let percorso = dir.join(nome);
        std::fs::write(&percorso, b"seed").expect("the seed writes");
        percorsi.push(percorso);
    }
    // The clean fillers (filtered out of the Fallback view).
    let dir = radice.join("Completati");
    std::fs::create_dir_all(&dir).expect("the filler folder builds");
    for i in 0..1234 {
        let percorso = dir.join(format!("Documento_{i:04}.docx"));
        std::fs::write(&percorso, b"seed").expect("the seed writes");
        percorsi.push(percorso);
    }
    percorsi
}

/// The census run of screen 11: every document resolves - the
/// fourteen named rows carry the census times (integer-ms honesty,
/// RB-7: 18.6 becomes 19), the fillers run at 4.
fn corpo_single_completato() -> CorpoDelWorker {
    Arc::new(|rx, a_casa: std::sync::mpsc::Sender<ToUi>, ctx| {
        std::thread::spawn(move || {
            for piano in rx {
                for (i, _) in piano.entries.iter().enumerate() {
                    let ms: u128 = if i < 14 {
                        [19_u128, 16, 9, 8, 6, 6, 5, 5, 4, 4, 4, 4, 3, 3][i]
                    } else {
                        4
                    };
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: i,
                        pages: 2,
                        ms,
                    }));
                }
                let righe = piano
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, voce)| batch::FileReport {
                        input: voce.input.clone(),
                        status: batch::FileStatus::Converted {
                            pages: 2,
                            ms: if i < 14 {
                                [19_u128, 16, 9, 8, 6, 6, 5, 5, 4, 4, 4, 4, 3, 3][i]
                            } else {
                                4
                            },
                        },
                        decision: engine::FallbackDecision::Convert,
                    })
                    .collect();
                let _ = a_casa.send(ToUi::Report(batch::BatchReport {
                    rows: righe,
                    merged: None,
                }));
                ctx.request_repaint();
            }
        });
    })
}

/// A worker body that resolves the whole census at once (the summary
/// fixture): every document converts, the middle ones carry
/// fallbacks, the times spread.
fn corpo_risolto() -> CorpoDelWorker {
    Arc::new(|rx, a_casa: std::sync::mpsc::Sender<ToUi>, ctx| {
        std::thread::spawn(move || {
            for piano in rx {
                for (i, _) in piano.entries.iter().enumerate() {
                    let ms = [100_u128, 500, 900, 40, 700, 60, 80, 30, 50][i % 9];
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: i,
                        pages: 2,
                        ms,
                    }));
                }
                let righe = piano
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, voce)| {
                        let decisione = match i {
                            1 | 4 => {
                                engine::FallbackDecision::Fallback(vec![engine::FallbackReason {
                                    feature: docx_model::Feature::Table,
                                    location: "body[0]".to_owned(),
                                }])
                            }
                            2 => engine::FallbackDecision::Fallback(vec![engine::FallbackReason {
                                feature: docx_model::Feature::Field,
                                location: "p[3]".to_owned(),
                            }]),
                            _ => engine::FallbackDecision::Convert,
                        };
                        batch::FileReport {
                            input: voce.input.clone(),
                            status: batch::FileStatus::Converted {
                                pages: 2,
                                ms: [100_u128, 500, 900, 40, 700, 60, 80, 30, 50][i % 9],
                            },
                            decision: decisione,
                        }
                    })
                    .collect();
                let _ = a_casa.send(ToUi::Report(batch::BatchReport {
                    rows: righe,
                    merged: None,
                }));
                ctx.request_repaint();
            }
        });
    })
}

/// A worker body that converts 812 of 1248... no - of the census two
/// thirds, holds the run open (the converting fixture).
fn corpo_in_sospeso() -> CorpoDelWorker {
    Arc::new(|rx, a_casa: std::sync::mpsc::Sender<ToUi>, ctx| {
        std::thread::spawn(move || {
            for piano in rx {
                let terzo = piano.entries.len() / 3;
                for (i, _voce) in piano.entries.iter().enumerate().take(terzo * 2) {
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: i,
                        pages: 2,
                        ms: 40,
                    }));
                    ctx.request_repaint();
                }
                if let Some(voce) = piano.entries.get(terzo * 2) {
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Started {
                        index: terzo * 2,
                        total: piano.entries.len(),
                        input: voce.input.clone(),
                    }));
                }
                ctx.request_repaint();
                // The hold: the shot happens, the app closes, the
                // flag never lifts.
                let fermo = AtomicBool::new(false);
                while !fermo.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        });
    })
}

/// The census dataset of screen 04 (1,248 documents): the four names
/// the census shows in Just converted ride as the LAST four rows
/// (the list reads `rows().rev()`), everything before them is a
/// numbered filler. The paths come back in the EXPLICIT row order.
fn pianta_converting() -> Vec<std::path::PathBuf> {
    let radice = std::env::temp_dir().join(format!("manto-converting-{}", schema_corrente()));
    let _ = std::fs::remove_dir_all(&radice);
    std::fs::create_dir_all(&radice).expect("the converting fixture builds");
    let mut percorsi = Vec::with_capacity(1248);
    for i in 0..1244 {
        let percorso = radice.join(format!("Documento_{i:04}.docx"));
        std::fs::File::create(&percorso).expect("the seed opens");
        percorsi.push(percorso);
    }
    // The census order: Contratto, Verbale, Manuale (the Font
    // substitution fallback), Offerta - reversed by the list.
    for nome in [
        "Contratto_fornitura_2026_041.docx",
        "Verbale_assemblea_ottobre.docx",
        "Manuale_operativo_rev7.docx",
        "Offerta_cliente_Rossi_v3.docx",
    ] {
        let percorso = radice.join(nome);
        std::fs::File::create(&percorso).expect("the seed opens");
        percorsi.push(percorso);
    }
    percorsi
}

/// The census run of screen 04: 812 of 1,248 converted (65%), the
/// visible four at the end of the row order, the run held open. The
/// ms sum lands the census average: 646x4 + 162x3 + 3+2+9+3 = 3087,
/// 3087/812 = 3.8.
fn corpo_converting_censimento() -> CorpoDelWorker {
    Arc::new(|rx, a_casa: std::sync::mpsc::Sender<ToUi>, ctx| {
        std::thread::spawn(move || {
            for piano in rx {
                for i in 0..808 {
                    let ms: u128 = if i < 646 { 4 } else { 3 };
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: i,
                        pages: 2,
                        ms,
                    }));
                    ctx.request_repaint();
                }
                let visibili: [(usize, u128); 4] = [(1244, 3), (1245, 2), (1246, 9), (1247, 3)];
                for (indice, ms) in visibili {
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: indice,
                        pages: 2,
                        ms,
                    }));
                    ctx.request_repaint();
                }
                // The next entry speaks: the run stays open.
                if let Some(voce) = piano.entries.get(808) {
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Started {
                        index: 808,
                        total: piano.entries.len(),
                        input: voce.input.clone(),
                    }));
                }
                ctx.request_repaint();
                // The hold (the same law of corpo_in_sospeso).
                let fermo = AtomicBool::new(false);
                while !fermo.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        });
    })
}

/// The census dataset of screen 05 (the summary of the same 1,248
/// documents): the three slowest names the card reads ride as the
/// LAST three rows, everything before them is the numbered filler.
fn pianta_summary() -> Vec<std::path::PathBuf> {
    let radice = std::env::temp_dir().join(format!("manto-summary-{}", schema_corrente()));
    let _ = std::fs::remove_dir_all(&radice);
    std::fs::create_dir_all(&radice).expect("the summary fixture builds");
    let mut percorsi = Vec::with_capacity(1248);
    for i in 0..1245 {
        let percorso = radice.join(format!("Documento_{i:04}.docx"));
        std::fs::File::create(&percorso).expect("the seed opens");
        percorsi.push(percorso);
    }
    // The census order of the slowest card: Relazione, Capitolato
    // (the census name the 04 fixture did not carry), Manuale.
    for nome in [
        "Relazione_tecnica_impianto_B.docx",
        "Capitolato_lavori_2026.docx",
        "Manuale_operativo_rev7.docx",
    ] {
        let percorso = radice.join(nome);
        std::fs::File::create(&percorso).expect("the seed opens");
        percorsi.push(percorso);
    }
    percorsi
}

/// The census run of screen 05: all 1,248 documents convert, the run
/// RESOLVES (the summary speaks only after the Report lands). The ms
/// sum calibrates the census average: 1088x4 + 157x3 + 19+16+9 =
/// 4867, 4867/1248 = 3.9; the three slowest (the integer-ms honesty:
/// the mockup reads 18.6/16.2/9.4, the batch speaks whole
/// milliseconds - RB-7) ride the last rows. The fallback reasons
/// arrive through `fissa_reason` in the test (RB-4: the fixture
/// cannot name the census features - `Feature::Other` would wrap
/// them).
fn corpo_summary_censimento() -> CorpoDelWorker {
    Arc::new(|rx, a_casa: std::sync::mpsc::Sender<ToUi>, ctx| {
        std::thread::spawn(move || {
            for piano in rx {
                for (i, _) in piano.entries.iter().enumerate() {
                    let ms: u128 = match i {
                        1245 => 19,
                        1246 => 16,
                        1247 => 9,
                        _ if i < 1088 => 4,
                        _ => 3,
                    };
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: i,
                        pages: 2,
                        ms,
                    }));
                }
                let righe = piano
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, voce)| {
                        let ms: u128 = match i {
                            1245 => 19,
                            1246 => 16,
                            1247 => 9,
                            _ if i < 1088 => 4,
                            _ => 3,
                        };
                        batch::FileReport {
                            input: voce.input.clone(),
                            status: batch::FileStatus::Converted { pages: 2, ms },
                            decision: engine::FallbackDecision::Convert,
                        }
                    })
                    .collect();
                let _ = a_casa.send(ToUi::Report(batch::BatchReport {
                    rows: righe,
                    merged: None,
                }));
                ctx.request_repaint();
            }
        });
    })
}

/// The census dataset of screen 02 (the review): the NINE census
/// names ride as the first rows (added as individual files, in row
/// order), then three folder inputs carry the numbered filler to the
/// census 1,248 - the header reads «3 folders · 412 MB». The byte
/// sizes land every census text: 184 KB, 96 KB, 2.4 MB, 212 KB,
/// 1.1 MB, 88 KB, 91 KB, 64 KB, 61 KB (binary units, one decimal
/// under ten).
fn pianta_review() -> Vec<std::path::PathBuf> {
    let radice = std::env::temp_dir().join(format!("manto-review-{}", schema_corrente()));
    let _ = std::fs::remove_dir_all(&radice);
    std::fs::create_dir_all(&radice).expect("the review fixture builds");
    // (name, folder, bytes): the sizes speak the census Size column.
    let nove: &[(&str, &str, u64)] = &[
        (
            "Contratto_fornitura_2026_041.docx",
            r"Archivio\Contratti\2026",
            184 * 1024,
        ),
        (
            "Verbale_assemblea_ottobre.docx",
            r"Archivio\Verbali",
            96 * 1024,
        ),
        (
            "Relazione_tecnica_impianto_B.docx",
            r"Archivio\Progetti\Impianto B",
            2_500_000,
        ),
        (
            "Offerta_cliente_Rossi_v3.docx",
            r"Archivio\Offerte",
            212 * 1024,
        ),
        (
            "Manuale_operativo_rev7.docx",
            "Archivio\\Qualit\u{00E0}",
            1_150_000,
        ),
        ("Preventivo_2026_118.docx", r"Archivio\Offerte", 88 * 1024),
        ("Preventivo_2026_119.docx", r"Archivio\Offerte", 91 * 1024),
        (
            "Lettera_incarico_Bianchi.docx",
            r"Archivio\Incarichi",
            64 * 1024,
        ),
        (
            "Lettera_incarico_Verdi.docx",
            r"Archivio\Incarichi",
            61 * 1024,
        ),
    ];
    let mut percorsi = Vec::with_capacity(1248);
    for (nome, cartella, byte) in nove {
        let dir = radice.join(cartella);
        std::fs::create_dir_all(&dir).expect("the fixture folder builds");
        let percorso = dir.join(nome);
        let file = std::fs::File::create(&percorso).expect("the seed opens");
        file.set_len(*byte).expect("the seed takes its mockup size");
        percorsi.push(percorso);
    }
    // The three folder inputs: 1,239 numbered fillers whose sizes sum
    // the census total (412 MB binary, exactly 432,013,312 bytes).
    let riempitivi = 1248 - nove.len();
    let somma_nove: u64 = nove.iter().map(|(_, _, b)| *b).sum();
    let base: u64 = 344_064;
    let ultimo = 412 * 1024 * 1024 - somma_nove - base * (riempitivi as u64 - 1);
    let mut resta = riempitivi;
    for (numero, nome_cartella) in ["Lotto_A", "Lotto_B", "Lotto_C"].iter().enumerate() {
        let dir = radice.join(nome_cartella);
        std::fs::create_dir_all(&dir).expect("the fixture folder builds");
        // An even split: the last folder speaks the remainder.
        let qui = if numero == 2 { resta } else { riempitivi / 3 };
        resta -= qui;
        for i in 0..qui {
            let percorso = dir.join(format!("Documento_{:04}.docx", numero * 500 + i));
            let file = std::fs::File::create(&percorso).expect("the seed opens");
            let byte = if *nome_cartella == "Lotto_C" && i == qui - 1 {
                ultimo
            } else {
                base
            };
            file.set_len(byte).expect("the seed takes its mockup size");
        }
    }
    for nome_cartella in ["Lotto_A", "Lotto_B", "Lotto_C"] {
        percorsi.push(radice.join(nome_cartella));
    }
    percorsi
}

/// The census run of screen 06 (the single screen mid-run): 812 of
/// 1,248 resolved, the first five rows carrying the census times
/// (2.9/1.7/18.6/3.2/9.4 ms - the integer-ms honesty, RB-7), rows
/// five and six CONVERTING (the census paints two spinners), the run
/// held open. The ms sum calibrates the census average: the five
/// visible (3+2+19+3+9 = 36) plus 630x4 + 177x3 over the remaining
/// 807 = 3087, 3087/812 = 3.8.
fn corpo_single_censimento() -> CorpoDelWorker {
    Arc::new(|rx, a_casa: std::sync::mpsc::Sender<ToUi>, ctx| {
        std::thread::spawn(move || {
            for piano in rx {
                // The five visible census rows.
                let visibili: [(usize, u128); 5] = [(0, 3), (1, 2), (2, 19), (3, 3), (4, 9)];
                for (indice, ms) in visibili {
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: indice,
                        pages: 2,
                        ms,
                    }));
                    ctx.request_repaint();
                }
                // The rest of the 812: 807 rows below the fold - the
                // ninth visible row stays QUEUED in the census, so
                // the window skips the TWO visible queued names
                // (indices 7 and 8) and runs 9..816.
                for i in 9..816 {
                    let ms: u128 = if i < 639 { 4 } else { 3 };
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: i,
                        pages: 2,
                        ms,
                    }));
                }
                // Rows five and six speak: the census paints TWO
                // converting spinners (eight threads at work).
                for indice in [5_usize, 6] {
                    if let Some(voce) = piano.entries.get(indice) {
                        let _ = a_casa.send(ToUi::Event(BatchEvent::Started {
                            index: indice,
                            total: piano.entries.len(),
                            input: voce.input.clone(),
                        }));
                    }
                }
                ctx.request_repaint();
                // The hold (the same law of corpo_in_sospeso).
                let fermo = AtomicBool::new(false);
                while !fermo.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        });
    })
}
