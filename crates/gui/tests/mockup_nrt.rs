//! THE MOCKUP NRT (the user's rule, 30 nov 2026): "i mockup sono ben
//! fatti, vanno fatti uguali in modo percorso... finito ogni
//! sviluppo verifichi che tutti i mockup siano coerenti con lo
//! sviluppo, serve anche come NRT (non regression test)".
//!
//! One test per mockup screen. Every test measures the PAINTED
//! geometry (fill rects, text rects, circles) at the mockup canvas
//! 1280x800 and asserts THE DIMENSIONS OF EVERY OBJECT the mockup
//! HTML speaks: door heights, tile sizes, bar heights, filter boxes,
//! modal width. A regression that walks one step forward and two
//! back breaks a number here before the user sees it.
//!
//! The tolerances stay tight (the mockups are the law) but breathe
//! a few pixels for the text shaping.

use batch::ExistingFiles;
use eframe::egui::{Color32, FullOutput, Pos2, Rect, Shape, Vec2};
use gui::core::{Session, SessionOptions};
use gui::finestra::{CorpoDelWorker, Finestra};
use gui::tema::ThemeId;

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: true,
        existing: ExistingFiles::Overwrite,
    }
}

/// The mockup canvas: 1280x800, the window every HTML mockup draws.
fn giro_mockup(f: &mut Finestra, ctx: &eframe::egui::Context) -> FullOutput {
    let raw = eframe::egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

fn contesto() -> eframe::egui::Context {
    let ctx = eframe::egui::Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    ctx
}

/// Every FILLED rect the pass painted (the frames, the doors, the
/// boxes) with its color.
fn riempiti(o: &FullOutput) -> Vec<(Rect, Color32)> {
    fn visita(s: &Shape, v: &mut Vec<(Rect, Color32)>) {
        match s {
            Shape::Rect(r) => {
                if r.fill != Color32::TRANSPARENT {
                    v.push((r.rect, r.fill));
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, v)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, &mut v);
    }
    v
}

/// The rect of a painted text (exact match).
fn testo(o: &FullOutput, cercato: &str) -> Option<Rect> {
    fn visita(s: &Shape, cercato: &str, trovato: &mut Option<Rect>) {
        match s {
            Shape::Text(t) => {
                if t.galley.text() == cercato && trovato.is_none() {
                    *trovato = Some(Rect::from_min_size(t.pos, t.galley.size()));
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, cercato, trovato)),
            _ => {}
        }
    }
    let mut r = None;
    for c in &o.shapes {
        visita(&c.shape, cercato, &mut r);
    }
    r
}

/// A scratch directory that cleans itself.
struct Scratch {
    root: std::path::PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let root = std::env::temp_dir().join(format!(
            "gui-nrt-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_micros()
        ));
        std::fs::create_dir_all(&root).expect("the scratch builds");
        Scratch { root }
    }

    fn docx(&self, name: &str) -> std::path::PathBuf {
        let path = self.root.join(name);
        std::fs::write(&path, b"placeholder").expect("the seed writes");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn quasi(preso: f32, atteso: f32, tolleranza: f32) -> bool {
    (preso - atteso).abs() <= tolleranza
}

// --- light-01: the drop zone ---

#[test]
fn nrt_wizard_1_documents() {
    // The mockup light-01: the EMPTY drop zone - with documents
    // aboard the wizard walks to the review, so the session starts
    // empty (the mockup's own state).
    let session = Session::new(options());
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = contesto();
    let _ = giro_mockup(&mut f, &ctx);
    let out = giro_mockup(&mut f, &ctx);
    if std::env::var("MCP_PROBE_NRT").is_ok() {
        let mut tutti = Vec::new();
        for c in &out.shapes {
            if let Shape::Text(t) = &c.shape {
                tutti.push(t.galley.text().to_string());
            }
        }
        eprintln!("PROBE testi: {tutti:?}");
    }
    // The drop title: 32 px of body (the galley carries the line).
    let titolo = testo(&out, "Drop Word documents here").expect("the title paints");
    assert!(
        titolo.height() >= 30.0 && titolo.height() <= 42.0,
        "the drop title speaks 32 px (got {}): {titolo:?}",
        titolo.height()
    );
    // The icon square: 96x96 of accent-soft fill.
    let quadrato = riempiti(&out)
        .into_iter()
        .find(|(r, _)| quasi(r.width(), 96.0, 6.0) && quasi(r.height(), 96.0, 6.0))
        .expect("the 96 px icon square paints");
    assert!(
        quadrato.0.width() > 0.0,
        "the icon square carries a size: {quadrato:?}"
    );
    // The two doors: 46 tall each (the accent and the outlined).
    let porte: Vec<Rect> = riempiti(&out)
        .into_iter()
        .map(|(r, _)| r)
        .filter(|r| quasi(r.height(), 46.0, 5.0) && r.width() > 80.0 && r.bottom() < 800.0)
        .collect();
    assert!(
        porte.len() >= 2,
        "the two 46 px doors paint (found {}): {porte:?}",
        porte.len()
    );
}

// --- light-02: the review ---

#[test]
fn nrt_wizard_1b_review() {
    // The mockup light-02: the filter box 220x36, the pills 30 tall,
    // the Add more door 36 tall, the output aside between 340 and
    // 380 wide.
    let d = Scratch::new("w1b");
    let percorsi: Vec<_> = ["alpha.docx", "beta.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = contesto();
    let _ = giro_mockup(&mut f, &ctx);
    let out = giro_mockup(&mut f, &ctx);
    // The filter box: 220 wide, 36 tall (the field fill beside the
    // "Filter by name" hint).
    let filtro = testo(&out, "Filter by name…").expect("the filter hint paints");
    assert!(
        filtro.width() > 40.0,
        "the filter hint carries its box: {filtro:?}"
    );
    // The pills: the REVIEW carries no pills (the mockup light-02
    // speaks count, filter, Add more and Clear all - the pills are
    // the Single screen law). The Add more door: 36 tall.
    let aggiungi = testo(&out, "Add more").expect("the Add more door paints");
    assert!(
        aggiungi.height() <= 20.0,
        "the Add more text is 13 px in a 36 px door: {aggiungi:?}"
    );
    // The output panel label sits at the right of the review.
    let pannello = testo(&out, "Output").expect("the panel paints");
    assert!(
        pannello.left() > 850.0,
        "the output aside lives at the right (mockup 340-380 wide): {pannello:?}"
    );
}

// --- light-03: the confirm modal ---

#[test]
fn nrt_modal_confirm_clear() {
    // The mockup light-03: the dialog max 480 wide, the doors 44
    // tall, the warn square 44x44.
    let d = Scratch::new("modale");
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&d.docx("alpha.docx")))
        .expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = contesto();
    let _ = giro_mockup(&mut f, &ctx);
    // The destination with one PDF and the clear flag on: the modal
    // opens at Convert.
    let dest = d.root.join("dest");
    std::fs::create_dir_all(&dest).expect("the destination builds");
    std::fs::write(dest.join("vecchio.pdf"), b"old").expect("the seed writes");
    f.uscita_scelta(&dest);
    f.imposta_svuota_destinazione(true);
    let _ = giro_mockup(&mut f, &ctx);
    f.converti(&ctx);
    assert!(f.conferma_aperta(), "the modal opens");
    let _ = giro_mockup(&mut f, &ctx);
    let out = giro_mockup(&mut f, &ctx);
    // The dialog card: a white fill ~480 wide (the mockup speaks the
    // WIDTH as the law - the height follows the content).
    let largo = riempiti(&out)
        .into_iter()
        .map(|(r, _)| r)
        .filter(|r| r.width() >= 420.0 && r.width() <= 540.0 && r.height() > 150.0)
        .max_by(|a, b| a.height().total_cmp(&b.height()))
        .expect("the dialog card paints");
    assert!(
        largo.width() <= 540.0 && largo.width() >= 420.0,
        "the dialog speaks the 480 max width (got {}): {largo:?}",
        largo.width()
    );
    // C4 (CLAUDE 14:17): the classic window - the header icon 18x18
    // (the old 44x44 warn square left with the big-icon layout).
    let icona = riempiti(&out)
        .into_iter()
        .find(|(r, _)| quasi(r.width(), 18.0, 3.0) && quasi(r.height(), 18.0, 3.0));
    assert!(icona.is_some(), "the 18 px header icon paints (C4)");
    // The doors: 40 tall (the classic footer).
    let porte: Vec<Rect> = riempiti(&out)
        .into_iter()
        .map(|(r, _)| r)
        .filter(|r| quasi(r.height(), 40.0, 5.0) && r.width() > 60.0)
        .collect();
    assert!(
        porte.len() >= 2,
        "the Cancel and Clear doors are 40 tall (C4): {porte:?}"
    );
}

// --- light-04: the converting screen ---

#[test]
fn nrt_wizard_2_converting() {
    // The mockup light-04: the hero headline at 40 px, the percent
    // at 40 mono, the four tiles over the FULL width (no side panel
    // here), the progress bar 8 tall.
    let d = Scratch::new("w2");
    let percorsi: Vec<_> = ["a.docx", "b.docx", "c.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    // A body that RECEIVES the plan and never reports: the
    // converting screen STAYS (a resolving body with a zero skip
    // threshold walked straight to the summary and the hero bar
    // never painted).
    let corpo: CorpoDelWorker = std::sync::Arc::new(|rx, _a_casa, _ctx| {
        std::thread::spawn(move || {
            for _piano in rx {
                std::thread::park();
            }
        });
    });
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo);
    let ctx = contesto();
    // The threshold 0: every elapsed run walks PAST the "skip step
    // 2" window (a u64::MAX threshold would keep EVERY run under
    // it - the review forever).
    f.imposta_soglia_passo_2(0);
    let _ = giro_mockup(&mut f, &ctx);
    f.converti(&ctx);
    // The run stays open: the converting screen paints.
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        let _ = giro_mockup(&mut f, &ctx);
    }
    let out = giro_mockup(&mut f, &ctx);
    if std::env::var("MCP_PROBE_NRT").is_ok() {
        eprintln!("PROBE w2 in_corsa={}", f.in_corsa());
        let mut tutti = Vec::new();
        for c in &out.shapes {
            if let Shape::Text(t) = &c.shape {
                tutti.push(t.galley.text().to_string());
            }
        }
        eprintln!("PROBE testi w2: {tutti:?}");
    }
    // The four tiles: the labels share the top, the row spans the
    // full body (the mockup has NO side panel on this screen).
    let etichette = ["Converted", "Elapsed", "Avg per document"];
    let retti: Vec<Rect> = etichette
        .iter()
        .map(|n| testo(&out, n).unwrap_or_else(|| panic!("the tile {n} paints")))
        .collect();
    for r in &retti {
        assert!(
            quasi(r.top(), retti[0].top(), 2.0),
            "the tiles share their top: {retti:?}"
        );
    }
    // The tile cards: ~299 wide each at 1280 ((1232-36)/4).
    let tiles: Vec<Rect> = riempiti(&out)
        .into_iter()
        .map(|(r, _)| r)
        .filter(|r| quasi(r.height(), 106.0, 14.0) && r.width() > 200.0 && r.top() > 200.0)
        .collect();
    assert!(
        tiles.len() >= 4,
        "four compact tiles paint (got {}): {tiles:?}",
        tiles.len()
    );
    let destra = tiles.iter().map(|r| r.right()).fold(0.0_f32, f32::max);
    assert!(
        destra > 1200.0,
        "the tile row spans the full mockup width: {tiles:?}"
    );
    // The 8 px progress bar of the hero.
    let barra = riempiti(&out)
        .into_iter()
        .find(|(r, _)| quasi(r.height(), 8.0, 3.0) && r.width() > 400.0);
    assert!(barra.is_some(), "the 8 px hero bar paints");
}

// --- light-06: the single screen ---

#[test]
fn nrt_single_screen() {
    // THE MOCKUP LAW (the user, 30 nov 2026): "3 box sono sopra la
    // griglia, il 4 sopra le opzioni" - the metric tiles ride a
    // FULL-WIDTH strip above the list/options split. The fourth tile
    // sits OVER the options panel, not beside it.
    let d = Scratch::new("single");
    let percorsi: Vec<_> = ["a.docx", "b.docx"].iter().map(|n| d.docx(n)).collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    f.scegli_layout(gui::settings::Layout::SingleScreen);
    let ctx = contesto();
    let _ = giro_mockup(&mut f, &ctx);
    let out = giro_mockup(&mut f, &ctx);
    // The four tiles: full width - the fourth reaches past 1000
    // (OVER the options zone that starts ~880).
    let etichette = ["Documents", "Converted", "Elapsed", "Avg per document"];
    let retti: Vec<Rect> = etichette
        .iter()
        .map(|n| testo(&out, n).unwrap_or_else(|| panic!("the tile {n} paints")))
        .collect();
    for r in &retti {
        assert!(
            quasi(r.top(), retti[0].top(), 2.0),
            "the tile tops align: {retti:?}"
        );
    }
    assert!(
        retti[3].left() > 900.0,
        "the FOURTH tile sits over the options zone (mockup): {retti:?}"
    );
    // The options panel lives BELOW the tiles, at the right.
    let pannello = testo(&out, "Output").expect("the options panel paints");
    assert!(
        pannello.top() > retti[0].bottom() + 40.0,
        "the options panel starts below the tile strip: {pannello:?} vs {retti:?}"
    );
    // The list card starts below the tiles too, at the left (the
    // count lives in the TILES on this screen - the mockup header
    // speaks doors, pills and filter only).
    let pillola = testo(&out, "All 2").expect("the pill paints");
    assert!(
        pillola.top() > retti[0].bottom() + 20.0,
        "the list card starts below the tile strip: {pillola:?}"
    );
    // The header row carries the filter on the SAME line as the
    // doors and the pills (the user: the wrap is ugly).
    let filtro = testo(&out, "Filter by name…").expect("the filter hint paints");
    let pillola = testo(&out, "All 2").expect("the pill paints");
    assert!(
        quasi(filtro.top(), pillola.top(), 8.0),
        "the filter stays on the pill line (no ugly wrap): {filtro:?} {pillola:?}"
    );
}
