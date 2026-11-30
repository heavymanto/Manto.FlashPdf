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

fn giro_mockup(f: &mut Finestra, ctx: &eframe::egui::Context) {
    let raw = eframe::egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        ..Default::default()
    };
    let _full = ctx.run(raw, |ctx| f.giro(ctx));
}

fn giro_collage(f: &mut Finestra, ctx: &eframe::egui::Context) {
    let raw = eframe::egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        ..Default::default()
    };
    let _full = ctx.run(raw, |ctx| f.giro_collage_dettagli(ctx));
}

fn contesto() -> eframe::egui::Context {
    let ctx = eframe::egui::Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    ctx
}

/// One element of the measured census (the fields the test reads).
struct Atteso {
    id: String,
    nome: String,
    x: f64,
    y: f64,
    lar: f64,
    alt: f64,
}

fn carica(schermata: &str) -> Vec<Atteso> {
    let percorso = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join("DOC")
        .join("UX-NEW")
        .join("manuale")
        .join("dati")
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
            x: e["rect"]["x"].as_f64().unwrap_or(0.0),
            y: e["rect"]["y"].as_f64().unwrap_or(0.0),
            lar: e["rect"]["w"].as_f64().unwrap_or(0.0),
            alt: e["rect"]["h"].as_f64().unwrap_or(0.0),
        })
        .collect()
}

/// The comparison: ±1 pt on position and size for the boxes the
/// registry carries. Content-sized widths (buttons with text) get
/// ±2 pt.
fn confronta(
    atteso: &Atteso,
    registro: &std::collections::HashMap<String, Rect>,
) -> Option<String> {
    let Some(preso) = registro.get(&atteso.id) else {
        return None; // not wired yet: the census speaks, the test waits
    };
    let mut errori = Vec::new();
    let toll_x = 1.0_f64;
    let toll_y = 1.0_f64;
    let toll_lar = if atteso.lar.fract() != 0.0 { 2.0 } else { 1.0 };
    let toll_alt = 1.0_f64;
    if (preso.left() as f64 - atteso.x).abs() > toll_x {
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

/// The shared verdict: two stable passes of `passo`, then the census
/// comparison. Prints the wired count and every difference.
fn verifica(
    f: &mut Finestra,
    ctx: &eframe::egui::Context,
    passo: fn(&mut Finestra, &eframe::egui::Context),
    schermata: &str,
    etichetta: &str,
) {
    registro::svuota();
    passo(f, ctx);
    registro::svuota();
    passo(f, ctx);
    let reg = registro::copia();
    let censo = carica(schermata);
    let mut differenze = Vec::new();
    let mut cablati = 0;
    for atteso in &censo {
        if reg.contains_key(&atteso.id) {
            cablati += 1;
            if let Some(err) = confronta(atteso, &reg) {
                differenze.push(err);
            }
        }
    }
    eprintln!("{etichetta}: {cablati}/{} elementi cablati", censo.len());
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
    let ctx = contesto();
    verifica(&mut f, &ctx, giro_mockup, "01-wizard-1-documents", "NRT-01");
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
