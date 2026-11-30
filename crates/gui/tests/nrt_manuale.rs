//! THE MANUAL NRT (PIANO-NRT.md, fase 1): the measured census
//! `manuale/dati/<screen>.json` versus the painted geometry.
//!
//! Every component registers its final rect with the manual ID
//! (`registro::registra`). This test paints the screen headless at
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

#[test]
fn nrt_01_wizard_1_documents() {
    // The mockup light-01: the EMPTY drop zone at 1280x800.
    let session = Session::new(options());
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = contesto();
    registro::svuota();
    giro_mockup(&mut f, &ctx);
    registro::svuota();
    giro_mockup(&mut f, &ctx);
    let reg = registro::copia();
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
    let censo = carica("01-wizard-1-documents");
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
    eprintln!("NRT-01: {cablati}/{} elementi cablati", censo.len());
    assert!(
        differenze.is_empty(),
        "nrt_01: {} differenze:\n{}",
        differenze.len(),
        differenze.join("\n")
    );
}
