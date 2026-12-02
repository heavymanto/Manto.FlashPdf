//! THE MANUAL NRT (PIANO-NRT.md): the measured census
//! `manuale/dati/<screen>.json` versus the painted geometry.
//!
//! Every component registers its final rect with the manual ID
//! (`registro::registra`). Each test paints its screen headless at
//! 1280x800 (the mockup canvas), reads the registry, loads the JSON
//! census and compares element by element with the manual
//! tolerances (§7): ±1 pt for FISSA boxes, ±2 pt for content-sized
//! controls. The error speaks the ID and the name.
//!
//! Runs only with `--features mockup` (the registry is feature-gated).

#![cfg(feature = "mockup")]

use eframe::egui::{Pos2, Rect, Vec2};
use gui::core::{Session, SessionOptions};
use gui::finestra::{Finestra, registro};
use gui::tema::ThemeId;

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: true,
        existing: batch::ExistingFiles::Overwrite,
    }
}

fn giro_mockup(f: &mut Finestra, ctx: &eframe::egui::Context) -> eframe::egui::FullOutput {
    let raw = eframe::egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// One pass of the window on the WIDE mockup screen (1440x900 - the
/// B1 redistribution lane).
fn giro_mockup_1440(f: &mut Finestra, ctx: &eframe::egui::Context) -> eframe::egui::FullOutput {
    let raw = eframe::egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

fn giro_collage(f: &mut Finestra, ctx: &eframe::egui::Context) -> eframe::egui::FullOutput {
    let raw = eframe::egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro_collage_dettagli(ctx))
}

#[path = "comune/golden.rs"]
mod golden;

fn contesto() -> eframe::egui::Context {
    let ctx = eframe::egui::Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    ctx
}

/// One element of the measured census (the fields the test reads).
struct Atteso {
    id: String,
    padre: String,
    nome: String,
    testo: String,
    x: f64,
    y: f64,
    lar: f64,
    alt: f64,
}

/// The census loader: `dati` is the 1280x800 lane, `dati-1440x900`
/// the wide lane of the B1 redistribution (same ids).
fn carica_da(cartella: &str, schermata: &str) -> Vec<Atteso> {
    let percorso = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join("DOC")
        .join("UX-NEW")
        .join("manuale")
        .join(cartella)
        .join(format!("{schermata}.json"));
    let testo = std::fs::read_to_string(&percorso)
        .unwrap_or_else(|e| panic!("the census reads {}: {e}", percorso.display()));
    let json: serde_json::Value = serde_json::from_str(&testo).expect("the census parses");
    json["elements"]
        .as_array()
        .expect("the census carries elements")
        .iter()
        .map(|e| Atteso {
            id: e["id"].as_str().unwrap_or_default().to_owned(),
            nome: e["name"].as_str().unwrap_or_default().to_owned(),
            padre: e["parent"].as_str().unwrap_or_default().to_owned(),
            testo: e["text"].as_str().unwrap_or_default().to_owned(),
            x: e["rect"]["x"].as_f64().unwrap_or(0.0),
            y: e["rect"]["y"].as_f64().unwrap_or(0.0),
            lar: e["rect"]["w"].as_f64().unwrap_or(0.0),
            alt: e["rect"]["h"].as_f64().unwrap_or(0.0),
        })
        .collect()
}

/// The CENSUS-CONTRADICTION deviations: elements whose target the
/// census itself measures inconsistently (across pages or against
/// its own siblings) and that no honest paint can land. Each entry
/// carries the evidence; the colleague regenerates the census to
/// close them (see TEST-NRT.md, «Deviazioni da censimento»).
///
/// EMPTIED 01/12/2026: CLAUDE's regeneration explained every voice -
/// the A1/A3 laws (the active step label speaks Inter 600; the
/// widths of the step labels and of the nav status come from OUR
/// galley of the census text) and the A2 paint law (the mono boxes
/// speak characters x the census step) replaced the blanket
/// tolerance. The step family and the `3.2` labels ride their own
/// verifiers below; the mono boxes pass the standard rectangle law.
const TOLLERATI: &[(&str, &str)] = &[
    // Empty: the 03 census was regenerated at the loader height
    // (480x287, CLAUDE 02/12/2026) and the pills follow the weight
    // of their state (D1). Keep the list for future, reviewed
    // contradictions only.
];

/// The comparison: ±1 pt on position and size for the boxes the
/// registry carries. Content-sized widths (buttons with text) get
/// ±2 pt.
fn confronta(
    atteso: &Atteso,
    censo: &[Atteso],
    registro: &std::collections::HashMap<String, Rect>,
) -> Option<String> {
    let Some(preso) = registro.get(&atteso.id) else {
        return None; // not wired yet: the census speaks, the test waits
    };
    let mut errori = Vec::new();
    // R6 (CODE-REVIEW-GUI.md, approved 02/12/2026): ±2 everywhere; a
    // TEXT box is checked by its seat (x, y, height) - its width speaks
    // the sample data of the mockup (a real path, a longer name) and
    // the browser's font metrics, not a design rule.
    let testo = atteso.nome.starts_with("Testo «") || atteso.nome.starts_with("Titolo «");
    let toll_x = 2.0_f64;
    let toll_y = 2.0_f64;
    let toll_lar = if testo { f64::INFINITY } else { 2.0 };
    // A scrolled list table («Documents») shows the whole rows that fit
    // the window; the mockup draws its sample rows. Its height speaks
    // the viewport, so only its seat and width are checked (every row
    // keeps its own full check).
    let lista = atteso.nome == "Gruppo «Documents»";
    let toll_alt = if lista { f64::INFINITY } else { 2.0_f64 };
    // R5: a LABELLED control is sized by its label (our galley, not the
    // browser's): its width is not checked and it is anchored on ONE
    // side - the left or the right edge lands on the census. The parts
    // inside it (its icon) keep their seat relative to the control.
    let etichettato = |a: &Atteso| a.nome.starts_with("Pulsante «");
    let spostamento = censo
        .iter()
        .find(|p| p.id == atteso.padre && etichettato(p))
        .and_then(|p| registro.get(&p.id).map(|r| r.left() as f64 - p.x))
        .unwrap_or(0.0);
    let toll_lar = if etichettato(atteso) {
        f64::INFINITY
    } else {
        toll_lar
    };
    let x_ok = (preso.left() as f64 - atteso.x - spostamento).abs() <= toll_x
        || (etichettato(atteso)
            && (preso.right() as f64 - (atteso.x + atteso.lar)).abs() <= toll_x);
    if !x_ok {
        errori.push(format!("x {:.1} ≠ {:.1}", preso.left(), atteso.x));
    }
    if (preso.top() as f64 - atteso.y).abs() > toll_y {
        errori.push(format!("y {:.1} ≠ {:.1}", preso.top(), atteso.y));
    }
    if (preso.width() as f64 - atteso.lar).abs() > toll_lar {
        errori.push(format!(
            "larghezza {:.1} ≠ {:.1}",
            preso.width(),
            atteso.lar
        ));
    }
    if (preso.height() as f64 - atteso.alt).abs() > toll_alt {
        errori.push(format!("altezza {:.1} ≠ {:.1}", preso.height(), atteso.alt));
    }
    if errori.is_empty() {
        None
    } else {
        Some(format!(
            "  {} {}: {}",
            atteso.id,
            atteso.nome,
            errori.join(", ")
        ))
    }
}

/// Whether an id belongs to the wizard step group (the A1 family).
fn è_dei_passi(id: &str) -> bool {
    matches!(
        id,
        "1.2"
            | "1.2.1"
            | "1.2.3"
            | "1.2.5"
            | "1.2.1.1"
            | "1.2.3.1"
            | "1.2.5.1"
            | "1.2.1.1.1"
            | "1.2.3.1.1"
            | "1.2.5.1.1"
            | "1.2.2"
            | "1.2.4"
    )
}

/// The A1 law (CLAUDE, 01/12/2026): the step group. The browser Inter
/// and the egui one sit ~4% apart on some words, so the WIDTHS come
/// from our galley of the census word (Inter 600 for the ACTIVE
/// step, 400 for the others) while the anchors stay census-exact:
/// the group centers in the span the bar clusters leave
/// ((W + 10) / 2), the circle→word gap is 8, the connector law is
/// 10 + 32 + 10.
fn confronta_passi(
    atteso: &Atteso,
    censo: &[Atteso],
    registro: &std::collections::HashMap<String, Rect>,
    ctx: &eframe::egui::Context,
    larghezza: f32,
    schermata: &str,
) -> Option<String> {
    let mut errori = Vec::new();
    // The ACTIVE step per screen (CLAUDE's table): 04 converts, 05
    // summarizes, everything else reviews.
    let attivo: usize = match schermata {
        "04" => 1,
        "05" => 2,
        _ => 0,
    };
    let galley_parola = |i: usize| -> f32 {
        let parola = censo
            .iter()
            .find(|a| a.id == format!("1.2.{}", 2 * i + 1))
            .map(|a| a.testo.clone())
            .unwrap_or_default();
        let famiglia = if i == attivo {
            eframe::egui::FontFamily::Name("Inter-SemiBold".into())
        } else {
            eframe::egui::FontFamily::Proportional
        };
        ctx.fonts(|fonti| {
            fonti
                .layout_no_wrap(
                    parola,
                    eframe::egui::FontId::new(13.0, famiglia),
                    eframe::egui::Color32::WHITE,
                )
                .size()
                .x
        })
    };
    match atteso.id.as_str() {
        "1.2" => {
            let rett = registro["1.2"];
            let centro = rett.left() + rett.width() / 2.0;
            if (centro - (larghezza + 10.0) / 2.0).abs() > 1.0 {
                errori.push(format!(
                    "centro {centro:.1} ≠ {:.1}",
                    (larghezza + 10.0) / 2.0
                ));
            }
            if (rett.top() as f64 - atteso.y).abs() > 1.0 {
                errori.push(format!("y {:.1} ≠ {:.1}", rett.top(), atteso.y));
            }
            if (rett.height() as f64 - atteso.alt).abs() > 1.0 {
                errori.push(format!("altezza {:.1} ≠ {:.1}", rett.height(), atteso.alt));
            }
        }
        "1.2.1" | "1.2.3" | "1.2.5" => {
            let i = match atteso.id.as_str() {
                "1.2.1" => 0,
                "1.2.3" => 1,
                _ => 2,
            };
            let rett = registro[&atteso.id];
            let cerchio = registro[&format!("1.2.{}.1", 2 * i + 1)];
            let largo_parola = 30.0 + galley_parola(i);
            if (rett.width() - largo_parola).abs() > largo_parola * 0.015 {
                errori.push(format!(
                    "larghezza {:.1} ≠ {:.1} (galley)",
                    rett.width(),
                    largo_parola
                ));
            }
            // The census text box SPANS the circle: it starts at the
            // circle's left edge (the 8 of gap lives inside the
            // width law above).
            if (rett.left() - cerchio.left()).abs() > 0.75 {
                errori.push(format!(
                    "la casella non inizia al cerchio: {:.1} vs {:.1}",
                    rett.left(),
                    cerchio.left()
                ));
            }
            if (rett.top() as f64 - atteso.y).abs() > 1.0 {
                errori.push(format!("y {:.1} ≠ {:.1}", rett.top(), atteso.y));
            }
            if (rett.height() as f64 - atteso.alt).abs() > 1.0 {
                errori.push(format!("altezza {:.1} ≠ {:.1}", rett.height(), atteso.alt));
            }
        }
        "1.2.1.1" | "1.2.3.1" | "1.2.5.1" => {
            let rett = registro[&atteso.id];
            if (rett.width() - 22.0).abs() > 0.5 || (rett.height() - 22.0).abs() > 0.5 {
                errori.push(format!(
                    "cerchio {:.1}×{:.1} ≠ 22×22",
                    rett.width(),
                    rett.height()
                ));
            }
            if (rett.top() as f64 - atteso.y).abs() > 1.0 {
                errori.push(format!("y {:.1} ≠ {:.1}", rett.top(), atteso.y));
            }
        }
        "1.2.1.1.1" | "1.2.3.1.1" | "1.2.5.1.1" => {
            let rett = registro[&atteso.id];
            let cerchio = registro[atteso.id.strip_suffix(".1").unwrap_or(&atteso.id)];
            if (rett.width() - 12.0).abs() > 0.5 || (rett.height() - 12.0).abs() > 0.5 {
                errori.push(format!(
                    "spunta {:.1}×{:.1} ≠ 12×12",
                    rett.width(),
                    rett.height()
                ));
            }
            if (rett.center().x - cerchio.center().x).abs() > 0.75
                || (rett.center().y - cerchio.center().y).abs() > 0.75
            {
                errori.push("la spunta non sta al centro del cerchio".to_owned());
            }
        }
        "1.2.2" | "1.2.4" => {
            let i = if atteso.id == "1.2.2" { 0 } else { 1 };
            let rett = registro[&atteso.id];
            let parola = registro[&format!("1.2.{}", 2 * i + 1)];
            let prossimo = registro[&format!("1.2.{}.1", 2 * i + 3)];
            if (rett.width() - 32.0).abs() > 0.5 {
                errori.push(format!("connettore {:.1} ≠ 32", rett.width()));
            }
            if (rett.left() - parola.right() - 10.0).abs() > 0.75 {
                errori.push(format!(
                    "gap parola→connettore {:.1} ≠ 10",
                    rett.left() - parola.right()
                ));
            }
            if (prossimo.left() - rett.right() - 10.0).abs() > 0.75 {
                errori.push(format!(
                    "gap connettore→cerchio {:.1} ≠ 10",
                    prossimo.left() - rett.right()
                ));
            }
            if (rett.top() as f64 - atteso.y).abs() > 1.0 {
                errori.push(format!("y {:.1} ≠ {:.1}", rett.top(), atteso.y));
            }
        }
        _ => {}
    }
    if errori.is_empty() {
        None
    } else {
        Some(format!(
            "  {} {}: {}",
            atteso.id,
            atteso.nome,
            errori.join(", ")
        ))
    }
}

/// The A3 law (CLAUDE, 01/12/2026): the nav status label is ONE
/// plain galley run - its width is OUR galley of the census text
/// (the browser Inter and ours sit ~4% apart on the long
/// sentences), the attack edge stays census-exact. The wizard bar
/// speaks 12 px, the single bottom bar 13.
fn confronta_stato(
    atteso: &Atteso,
    rett: Rect,
    ctx: &eframe::egui::Context,
    corpo: f32,
) -> Option<String> {
    let galley = ctx.fonts(|fonti| {
        fonti
            .layout_no_wrap(
                atteso.testo.clone(),
                eframe::egui::FontId::new(corpo, eframe::egui::FontFamily::Proportional),
                eframe::egui::Color32::WHITE,
            )
            .size()
            .x
    });
    let mut errori = Vec::new();
    if (rett.left() as f64 - atteso.x).abs() > 1.0 {
        errori.push(format!("x {:.1} ≠ {:.1}", rett.left(), atteso.x));
    }
    if (rett.top() as f64 - atteso.y).abs() > 1.0 {
        errori.push(format!("y {:.1} ≠ {:.1}", rett.top(), atteso.y));
    }
    if (rett.height() as f64 - atteso.alt).abs() > 1.0 {
        errori.push(format!("altezza {:.1} ≠ {:.1}", rett.height(), atteso.alt));
    }
    if (rett.width() - galley).abs() > galley * 0.015 {
        errori.push(format!(
            "larghezza {:.1} ≠ galley {:.1}",
            rett.width(),
            galley
        ));
    }
    if errori.is_empty() {
        None
    } else {
        Some(format!(
            "  {} {}: {}",
            atteso.id,
            atteso.nome,
            errori.join(", ")
        ))
    }
}

/// The shared verdict: two stable passes of `passo`, then the census
/// comparison. Prints the wired count and every difference.
fn verifica(
    f: &mut Finestra,
    ctx: &eframe::egui::Context,
    passo: fn(&mut Finestra, &eframe::egui::Context) -> eframe::egui::FullOutput,
    schermata: &str,
    etichetta: &str,
) {
    verifica_su(f, ctx, passo, schermata, etichetta, "dati", 1280.0);
}

/// The shared verdict with its census lane: `dati` at 1280x800,
/// `dati-1440x900` at 1440x900 (the B1 redistribution).
fn verifica_su(
    f: &mut Finestra,
    ctx: &eframe::egui::Context,
    passo: fn(&mut Finestra, &eframe::egui::Context) -> eframe::egui::FullOutput,
    schermata: &str,
    etichetta: &str,
    cartella: &str,
    larghezza: f32,
) {
    registro::svuota();
    passo(f, ctx);
    registro::svuota();
    let uscita = passo(f, ctx);
    let reg = registro::copia();
    golden::verifica_impronta(ctx, uscita, etichetta);
    let _etichetta_breve = etichetta.trim_start_matches("NRT-");
    if std::env::var("MCP_PROBE_NRT").is_ok() {
        let mut chiavi: Vec<_> = reg.keys().cloned().collect();
        chiavi.sort();
        for chiave in &chiavi {
            let r = reg[chiave];
            eprintln!(
                "REG {chiave}: x {:.1} y {:.1} w {:.1} h {:.1}",
                r.left(),
                r.top(),
                r.width(),
                r.height()
            );
        }
    }
    let censo = carica_da(cartella, schermata);
    let mut differenze = Vec::new();
    let mut cablati = 0;
    let mut tollerati = 0;
    // The single screens (06, 11) number their own 1.2/3.2 (the
    // right cluster and the doors) and the 07 collage speaks the
    // Output panel under 1.2.x: the A1/A3 laws speak the WIZARD bar
    // only.
    let schermo = schermata.split('-').next().unwrap_or("");
    let passo_barra = !matches!(schermo, "06" | "07" | "11");
    for atteso in &censo {
        if reg.contains_key(&atteso.id) {
            cablati += 1;
            // The census-contradiction deviations speak in the
            // report but do not fail the screen.
            if TOLLERATI
                .iter()
                .any(|(s, id)| *s == schermo && *id == atteso.id)
            {
                tollerati += 1;
                if let Some(err) = confronta(atteso, &censo, &reg) {
                    eprintln!("TOLLERATO {err} (census contradiction, see TOLLERATI)");
                }
                continue;
            }
            // The A1 step family and the A3 status ride their own
            // laws (the widths come from our galleys). The ACTIVE
            // step reads the SCREEN number (the lane suffix never
            // enters: "04" of "04-wizard-…", "04-1440" never born).
            // The state label owns 3.2 everywhere but the step-1 bar
            // (C1: the Back door left, the state moved to 3.1).
            let id_stato = if schermo == "01" { "3.1" } else { "3.2" };
            if passo_barra && è_dei_passi(&atteso.id) {
                if let Some(err) = confronta_passi(atteso, &censo, &reg, ctx, larghezza, schermo) {
                    differenze.push(err);
                }
                continue;
            }
            if passo_barra && atteso.id == id_stato {
                if let Some(err) = confronta_stato(atteso, reg[&atteso.id], ctx, 12.0) {
                    differenze.push(err);
                }
                continue;
            }
            // The single screens (06, 11): the bottom-bar state 3.1
            // rides the same galley law at its own 13 px.
            if matches!(schermo, "06" | "11") && atteso.id == "3.1" {
                if let Some(err) = confronta_stato(atteso, reg[&atteso.id], ctx, 13.0) {
                    differenze.push(err);
                }
                continue;
            }
            if let Some(err) = confronta(atteso, &censo, &reg) {
                differenze.push(err);
            }
        }
    }
    eprintln!(
        "{etichetta}: {cablati}/{} elementi cablati, {tollerati} tollerati",
        censo.len()
    );
    assert!(
        differenze.is_empty(),
        "{etichetta}: {} differenze:\n{}",
        differenze.len(),
        differenze.join("\n")
    );
    // Every census element must be wired: the census is complete
    // when the registry answers all its IDs.
    assert!(
        cablati == censo.len(),
        "{etichetta}: {cablati}/{} wired - missing: {}",
        censo.len(),
        censo
            .iter()
            .filter(|a| !reg.contains_key(&a.id))
            .map(|a| a.id.clone())
            .collect::<Vec<_>>()
            .join(", ")
    );
}

#[test]
fn nrt_01_wizard_1_documents() {
    // The mockup light-01: the EMPTY drop zone at 1280x800.
    let session = Session::new(options());
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    // The census speaks the mockup placeholder version «engine
    // 0.1.0», not the crate one.
    f.fissa_versione("0.1.0");
    let ctx = contesto();
    verifica(&mut f, &ctx, giro_mockup, "01-wizard-1-documents", "NRT-01");
    // The wide lane (the B1 redistribution): the drop zone fills,
    // the content stays centered.
    verifica_su(
        &mut f,
        &ctx,
        giro_mockup_1440,
        "01-wizard-1-documents",
        "NRT-01-1440",
        "dati-1440x900",
        1440.0,
    );
}

#[test]
fn nrt_07_details_disabled_flag_toast_about() {
    // The doc collage of screen 07: the Output panel in its doc
    // variant, the view-switch toast, the About card. The census is
    // Light-only - the tokens of the Light theme paint it.
    let session = Session::new(options());
    let mut f = Finestra::nuova(session, ThemeId::Light);
    let ctx = contesto();
    verifica(
        &mut f,
        &ctx,
        giro_collage,
        "07-details-disabled-flag-toast-about",
        "NRT-07",
    );
}

#[test]
fn nrt_04_wizard_2_converting() {
    // The census run of screen 04: 812 of 1,248 documents converted
    // (65%), the scripted body holds the run open. The fixture
    // speaks the dataset (the four census names as the last rows).
    let ctx = contesto();
    let mut f = gui::fixture::finestra("converting", ThemeId::Light, &ctx);
    // The scripted body speaks its 812 events as the plan arrives: a
    // short wait, then a pass drains the whole channel.
    std::thread::sleep(std::time::Duration::from_millis(400));
    let _ = giro_mockup(&mut f, &ctx);
    // The census clock (elapsed 0.41 s) and the census fallbacks
    // (5 Font substitution, 3 Embedded object rasterized, 1
    // Unsupported field code - RB-4: the live reasons simulated).
    f.fissa_corsa_iniziata(410);
    for (indice, motivo) in [
        (10_usize, "Font substitution@p[1]"),
        (20, "Font substitution@p[2]"),
        (30, "Font substitution@p[3]"),
        (40, "Font substitution@p[4]"),
        (1246, "Font substitution@p[5]"),
        (50, "Embedded object rasterized@body[0]"),
        (60, "Embedded object rasterized@body[1]"),
        (70, "Embedded object rasterized@body[2]"),
        (80, "Unsupported field code@p[9]"),
    ] {
        f.fissa_reason(indice, motivo);
    }
    verifica(
        &mut f,
        &ctx,
        giro_mockup,
        "04-wizard-2-converting",
        "NRT-04",
    );
    verifica_su(
        &mut f,
        &ctx,
        giro_mockup_1440,
        "04-wizard-2-converting",
        "NRT-04-1440",
        "dati-1440x900",
        1440.0,
    );
}

#[test]
fn nrt_05_wizard_3_summary() {
    // The census run of screen 05: all 1,248 documents resolved, the
    // scripted body lands the Report at once (the summary speaks
    // after the drain).
    let ctx = contesto();
    let mut f = gui::fixture::finestra("summary", ThemeId::Light, &ctx);
    std::thread::sleep(std::time::Duration::from_millis(600));
    let _ = giro_mockup(&mut f, &ctx);
    // The census clock (elapsed 0.62 s), the census bin line (312
    // old PDFs) and the census threads (8 - RB-2).
    f.fissa_ultimo_tempo(620);
    f.fissa_cestinati(312);
    f.fissa_thread_lavoratori(8);
    // The census fallbacks (14 documents: 8 Font substitution, 4
    // Embedded object rasterized, 2 Unsupported field code - RB-4:
    // the fixture cannot name them through the engine's Feature
    // vocabulary).
    for (indice, motivo) in [
        (0_usize, "Font substitution@p[1]"),
        (1, "Font substitution@p[2]"),
        (2, "Font substitution@p[3]"),
        (3, "Font substitution@p[4]"),
        (4, "Font substitution@p[5]"),
        (5, "Font substitution@p[6]"),
        (6, "Font substitution@p[7]"),
        (7, "Font substitution@p[8]"),
        (8, "Embedded object rasterized@body[0]"),
        (9, "Embedded object rasterized@body[1]"),
        (10, "Embedded object rasterized@body[2]"),
        (11, "Embedded object rasterized@body[3]"),
        (12, "Unsupported field code@p[9]"),
        (13, "Unsupported field code@p[10]"),
    ] {
        f.fissa_reason(indice, motivo);
    }
    verifica(&mut f, &ctx, giro_mockup, "05-wizard-3-summary", "NRT-05");
    // The wide lane: the tiles 339, the sections full width.
    verifica_su(
        &mut f,
        &ctx,
        giro_mockup_1440,
        "05-wizard-3-summary",
        "NRT-05-1440",
        "dati-1440x900",
        1440.0,
    );
}

#[test]
fn nrt_02_wizard_1b_review_output() {
    // The census review: 1,248 documents across 3 folder inputs
    // (the nine census names as the first rows), the destination
    // pinned by the fixture.
    let ctx = contesto();
    let mut f = gui::fixture::finestra("review", ThemeId::Light, &ctx);
    // The folder scans of the fixture speak on the first pass; the
    // second paints the census state.
    let _ = giro_mockup(&mut f, &ctx);
    verifica(
        &mut f,
        &ctx,
        giro_mockup,
        "02-wizard-1b-review-output",
        "NRT-02",
    );
    verifica_su(
        &mut f,
        &ctx,
        giro_mockup_1440,
        "02-wizard-1b-review-output",
        "NRT-02-1440",
        "dati-1440x900",
        1440.0,
    );
}

#[test]
fn nrt_03_wizard_1b_confirm_clear() {
    // The census modal of screen 03: the review of 02 under the
    // veil, the clear-destination dialog over 312 old PDFs.
    let ctx = contesto();
    let mut f = gui::fixture::finestra("confirm", ThemeId::Light, &ctx);
    let _ = giro_mockup(&mut f, &ctx);
    verifica(
        &mut f,
        &ctx,
        giro_mockup,
        "03-wizard-1b-confirm-clear",
        "NRT-03",
    );
    verifica_su(
        &mut f,
        &ctx,
        giro_mockup_1440,
        "03-wizard-1b-confirm-clear",
        "NRT-03-1440",
        "dati-1440x900",
        1440.0,
    );
}

#[test]
fn nrt_08_wizard_1b_about_open() {
    // The census popover of screen 08: the About card over the
    // review of 02.
    let ctx = contesto();
    let mut f = gui::fixture::finestra("about", ThemeId::Light, &ctx);
    let _ = giro_mockup(&mut f, &ctx);
    verifica(
        &mut f,
        &ctx,
        giro_mockup,
        "08-wizard-1b-about-open",
        "NRT-08",
    );
    verifica_su(
        &mut f,
        &ctx,
        giro_mockup_1440,
        "08-wizard-1b-about-open",
        "NRT-08-1440",
        "dati-1440x900",
        1440.0,
    );
}

#[test]
fn nrt_09_wizard_1b_confirm_clear_list() {
    // The census modal of screen 09: the Clear-all ask over the
    // unconverted review (1,248 documents, nothing touched on disk).
    let ctx = contesto();
    let mut f = gui::fixture::finestra("confirm-list", ThemeId::Light, &ctx);
    verifica(
        &mut f,
        &ctx,
        giro_mockup,
        "09-wizard-1b-confirm-clear-list",
        "NRT-09",
    );
    verifica_su(
        &mut f,
        &ctx,
        giro_mockup_1440,
        "09-wizard-1b-confirm-clear-list",
        "NRT-09-1440",
        "dati-1440x900",
        1440.0,
    );
}

#[test]
fn nrt_10_wizard_1b_moving_to_recycle_bin() {
    // The census modal of screen 10: the §8.2 word spoken - the move
    // in flight at 128 of 312, Cancel disabled, Esc silent.
    let ctx = contesto();
    let mut f = gui::fixture::finestra("moving", ThemeId::Light, &ctx);
    verifica(
        &mut f,
        &ctx,
        giro_mockup,
        "10-wizard-1b-moving-to-recycle-bin",
        "NRT-10",
    );
    verifica_su(
        &mut f,
        &ctx,
        giro_mockup_1440,
        "10-wizard-1b-moving-to-recycle-bin",
        "NRT-10-1440",
        "dati-1440x900",
        1440.0,
    );
}

#[test]
fn nrt_11_single_screen_completed() {
    // The census run of screen 11 (C5, CLAUDE 14:46): the single
    // screen with the run resolved - 1,248 of 1,248, the filter on
    // the 14 fallbacks, the completed bottom bar.
    let ctx = contesto();
    let mut f = gui::fixture::finestra("single-done", ThemeId::Light, &ctx);
    std::thread::sleep(std::time::Duration::from_millis(600));
    let _ = giro_mockup(&mut f, &ctx);
    // The census clock (0.62 s), the census threads (8) and the
    // census mean (3.9 ms over 1,248).
    f.fissa_ultimo_tempo(620);
    f.fissa_thread_lavoratori(8);
    f.fissa_somma_ms(4867);
    // The census fallbacks (14 documents, the same set of 05).
    for (indice, motivo) in [
        (0_usize, "Font substitution@p[1]"),
        (1, "Font substitution@p[2]"),
        (2, "Font substitution@p[3]"),
        (3, "Font substitution@p[4]"),
        (4, "Font substitution@p[5]"),
        (5, "Font substitution@p[6]"),
        (6, "Font substitution@p[7]"),
        (7, "Font substitution@p[8]"),
        (8, "Embedded object rasterized@body[0]"),
        (9, "Embedded object rasterized@body[1]"),
        (10, "Embedded object rasterized@body[2]"),
        (11, "Embedded object rasterized@body[3]"),
        (12, "Unsupported field code@p[9]"),
        (13, "Unsupported field code@p[10]"),
    ] {
        f.fissa_reason(indice, motivo);
    }
    // §6.3: the filter passes to Fallback at the end of a run that
    // carried fallbacks - chiudi_corsa ran before the reasons were
    // pinned, so the test speaks the law itself.
    f.imposta_filtro_stato(gui::stato::FiltroStato::Fallback);
    verifica(
        &mut f,
        &ctx,
        giro_mockup,
        "11-single-screen-completed",
        "NRT-11",
    );
    // The wide lane: the split tiles and the fluid columns.
    verifica_su(
        &mut f,
        &ctx,
        giro_mockup_1440,
        "11-single-screen-completed",
        "NRT-11-1440",
        "dati-1440x900",
        1440.0,
    );
}

#[test]
fn nrt_06_single_screen() {
    // The census run of screen 06: the single screen mid-run (812 of
    // 1,248, two spinners, nine fallbacks).
    let ctx = contesto();
    let mut f = gui::fixture::finestra("single-converting", ThemeId::Light, &ctx);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let _ = giro_mockup(&mut f, &ctx);
    // The census clock (elapsed 0.41 s), the census threads (8 - the
    // galley law of the state box) and the census fallbacks (9: the
    // two visible reasons plus seven below the fold - RB-4).
    f.fissa_corsa_iniziata(410);
    f.fissa_thread_lavoratori(8);
    for (indice, motivo) in [
        (2_usize, "Embedded object rasterized@body[0]"),
        (4, "Font substitution@p[1]"),
        (10, "Font substitution@p[2]"),
        (20, "Font substitution@p[3]"),
        (30, "Embedded object rasterized@body[1]"),
        (40, "Embedded object rasterized@body[2]"),
        (50, "Unsupported field code@p[9]"),
        (60, "Unsupported field code@p[10]"),
        (70, "Font substitution@p[4]"),
    ] {
        f.fissa_reason(indice, motivo);
    }
    verifica(&mut f, &ctx, giro_mockup, "06-single-screen", "NRT-06");
    // The wide lane (the B1 redistribution): the split tile row, the
    // fluid columns, the panel a hair wider.
    verifica_su(
        &mut f,
        &ctx,
        giro_mockup_1440,
        "06-single-screen",
        "NRT-06-1440",
        "dati-1440x900",
        1440.0,
    );
}
