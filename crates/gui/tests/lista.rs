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

//! T15u RED: the document list of the egui shell (the reviser's
//! report on the real window: the list did not scroll, it was cut by
//! the panel, and the drawing of the retired nwg ListView should
//! come back). The laws under test, all visible behavior of the
//! painted pass (no internals):
//!
//! * the list SCROLLS: when the rows exceed the panel, a wheel over
//!   the list brings the bottom rows into view;
//! * the header row is FIXED - it never scrolls away with the rows
//!   (the detailed ListView of the nwg shell kept its header);
//! * the four columns keep the nwg slots (280/110/90/400): a long
//!   name is cut at its column edge, it cannot push the Status
//!   column out of its slot.
//!
//! RED: the current list is a bare `Grid` in the `CentralPanel` - no
//! scroll container (the wheel does nothing) and grid columns sized
//! by the longest content (a long name pushes the Status column).

use std::fs;
use std::path::PathBuf;

use batch::ExistingFiles;
use eframe::egui::{
    Color32, Context, Event, FullOutput, Modifiers, MouseWheelUnit, Pos2, RawInput, Rect, Shape,
    Vec2,
};

use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
use gui::settings::Layout;
use gui::tema::ThemeId;

/// The session the shell would build (the T15 shell's own options).
fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

/// A scratch directory of this test only (Sacra 2: isolation), with
/// placeholder `.docx` seeds - the session never parses them.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let root = std::env::temp_dir().join(format!("gui-lista-{tag}-{}", std::process::id()));
        fs::create_dir_all(&root).expect("the scratch directory builds");
        Scratch { root }
    }

    fn docx(&self, name: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, b"placeholder").expect("the seed writes");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// One pass of the window, headless (the `tests\finestra.rs` pattern).
fn giro(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// One pass with the wheel rolled DOWN over the middle of the list
/// (the pointer must hover the scroll area for egui to scroll it).
/// A negative Y moves the content up, revealing the bottom rows.
///
/// Fixture note: the events are POINT units of less than 8 each -
/// egui treats a Line wheel as `unprocessed_scroll_delta` and smears
/// it over frames with an exponential factor that needs a running
/// clock (a headless pass has none), while small Point deltas are
/// `smooth_scroll_delta` and apply in full on the very pass they
/// arrive. One hundred fifty of them is ~1050 points of scroll,
/// past the bottom of a sixty-row list (egui clamps the offset to
/// the content height - the exact amount does not matter, only that
/// it reaches the end).
fn giro_con_rotella(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let mut eventi = vec![Event::PointerMoved(Pos2::new(500.0, 520.0))];
    // The rows grew with the two-line cells of the mockup table:
    // sixty of them need ~2600 px of scroll to reach the last one.
    for _ in 0..600 {
        eventi.push(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: Vec2::new(0.0, -7.0),
            modifiers: Modifiers::NONE,
        });
    }
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        events: eventi,
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// The VISIBLE texts of a pass with their screen rects: a text shape
/// counts only when its rectangle actually intersects its clip rect
/// (the rows cut by the panel edge are painted-but-clipped, which is
/// exactly the "tranciata" the reviser reported).
fn testi_visibili(o: &FullOutput) -> Vec<(String, Rect)> {
    fn visita(s: &Shape, clip: Rect, v: &mut Vec<(String, Rect)>) {
        match s {
            Shape::Text(t) => {
                let rett = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                let inter = rett.intersect(clip);
                if inter.width() > 1.0 && inter.height() > 1.0 {
                    v.push((t.galley.text().to_string(), rett));
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, clip, v)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, c.clip_rect, &mut v);
    }
    v
}

#[test]
fn the_long_list_scrolls_under_a_fixed_header() {
    // Sixty rows overflow the panel (~18 px each against ~530 px of
    // list): the bottom row is below the fold, and the wheel must
    // bring it into view while the header stays where it was.
    let d = Scratch::new("scroll");
    let mut session = Session::new(options());
    let percorsi: Vec<_> = (0..60)
        .map(|i| d.docx(&format!("doc-{i:02}.docx")))
        .collect();
    session.add_paths(&percorsi).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    f.scegli_layout(Layout::SingleScreen);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = testi_visibili(&out);
    assert!(
        testi.iter().any(|(t, _)| t == "doc-00.docx"),
        "the first row is above the fold"
    );
    assert!(
        !testi.iter().any(|(t, _)| t == "doc-59.docx"),
        "the last row starts below the fold"
    );
    assert!(
        testi.iter().any(|(t, _)| t == "Document"),
        "the header is painted"
    );
    // The wheel over the list scrolls the rows, not the header.
    // egui consumes the wheel delta in `Prepared::end`, AFTER the
    // content of the pass is painted - the scrolled rows show up on
    // the NEXT pass. Pump it, then assert.
    giro_con_rotella(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi: Vec<String> = testi_visibili(&out).into_iter().map(|(t, _)| t).collect();
    assert!(
        testi.iter().any(|t| t == "doc-59.docx"),
        "the wheel brings the last row into view (the list scrolls)"
    );
    assert!(
        testi.iter().any(|t| t == "Document"),
        "the header stays fixed while the rows scroll"
    );
}

#[test]
fn the_columns_keep_the_nwg_slots() {
    // The retired nwg ListView drew four fixed columns
    // (280/110/90/400). A name longer than its slot is cut at the
    // column edge: it cannot push the Status column away.
    let d = Scratch::new("colonne");
    let mut session = Session::new(options());
    let corto = d.docx("breve.docx");
    let lungo = d.docx("documento-con-un-nome-veramente-lungo-che-trabocca-la-colonna.docx");
    session.add_paths(&[corto, lungo]).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    f.scegli_layout(Layout::SingleScreen);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = testi_visibili(&out);
    // Two planned rows carry the "Queued" status...
    let slot_stato: Vec<f32> = testi
        .iter()
        .filter(|(t, _)| t == "Queued")
        .map(|(_, r)| r.left())
        .collect();
    assert_eq!(slot_stato.len(), 2, "two planned rows carry the status");
    // ...in its slot: the mockup table carries the two-line document
    // cell (name + folder below), so the Status column starts after
    // the card padding and the wrapped header - the law is that a
    // long name cannot PUSH it.
    for x in &slot_stato {
        assert!(
            *x < 560.0,
            "the Status column stays in its slot even with the long name (x = {x})"
        );
    }
    assert!(
        (slot_stato[0] - slot_stato[1]).abs() < 0.5,
        "both rows share the same column slot"
    );
    // And the long name itself is cut at the Document column edge:
    // the Remove column (CLAUDE's census of the 4 dic) narrowed the
    // flexible Document slot by 38, so the name truncates earlier -
    // the law is unchanged: the truncated galley is narrower than
    // the whole name and sits inside its slot.
    let nome_lungo = testi
        .iter()
        .find(|(t, _)| t.starts_with("documento") && t.contains('\u{2026}'))
        .unwrap_or_else(|| {
            eprintln!("VISIBILI: {testi:?}");
            panic!("the long name is painted, truncated at the column edge")
        });
    assert!(
        nome_lungo.1.width() < 440.0,
        "the long name is cut at the column edge (width = {})",
        nome_lungo.1.width()
    );
    // The FULL path below the name (the user's review, 29 nov 2026):
    // the parent directory of the file, cut in the middle when the
    // slot is narrow - the head and the tail stay.
    let percorsi: Vec<&String> = testi
        .iter()
        .map(|(t, _)| t)
        .filter(|t| t.contains('\u{2026}') && (t.contains('\\') || t.contains('/')))
        .collect();
    assert_eq!(
        percorsi.len(),
        2,
        "both rows speak the full path under the name, middle-ellipsized: {percorsi:?}"
    );
}

/// The FILLED rects of a pass, with their color (the scroll handle
/// and its track are filled rectangles on the right edge of the
/// list).
fn rettangoli_pieni(o: &FullOutput) -> Vec<(Rect, Color32)> {
    fn visita(s: &Shape, v: &mut Vec<(Rect, Color32)>) {
        match s {
            Shape::Rect(r) => v.push((r.rect, r.fill)),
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

#[test]
fn the_list_wears_a_floating_bar_at_the_census_width() {
    // The census 06: the row cells span the FULL card width (913.64
    // inner over a 915.64 card - a solid scrollbar would eat 9.4 of
    // them), so the list's bar FLOATS: it allocates no width, the
    // columns keep their census measure - and the handle is VISIBLE
    // (the user's voce 12: «la barra non c'è e quindi a prima vista
    // sembra statica»). The reviser's T15w law (a visible handle
    // that speaks the zone text color) and the census measure agree
    // at last: the law is componenti::legge_barra_elenco.
    let d = Scratch::new("scrollbar");
    let percorsi: Vec<_> = (0..60)
        .map(|i| d.docx(&format!("doc-{i:02}.docx")))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    f.scegli_layout(Layout::SingleScreen);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    // The bar's appearance is animated (`animate_bool_responsive`):
    // a headless pass has no clock, so the passes carry one - three
    // of them, 100 ms apart, let the show animation complete (in the
    // real window the bar fades in within ~100 ms of the overflow).
    let mut orologio = 0.0_f64;
    let mut passo = |f: &mut Finestra, ctx: &Context| -> FullOutput {
        orologio += 0.1;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
            time: Some(orologio),
            ..Default::default()
        };
        ctx.run(raw, |ctx| f.giro(ctx))
    };
    let _ = passo(&mut f, &ctx);
    let _ = passo(&mut f, &ctx);
    let out = passo(&mut f, &ctx);
    // The handle stands on the right edge of the list: a narrow
    // filled rect, not the panel color, always visible at rest (the
    // floating law keeps 0.6 of opacity dormant).
    let pannello = gui::tema::Token::di(ThemeId::Dark, gui::tema::Tinta::Cool).bg;
    let attesa = gui::tema::Token::di(ThemeId::Dark, gui::tema::Tinta::Cool).faint;
    let bordo = rettangoli_pieni(&out)
        .into_iter()
        .filter(|(r, _)| r.left() > 560.0 && r.top() > 60.0 && r.top() < 640.0 && r.height() > 12.0)
        .collect::<Vec<_>>();
    let maniglia = bordo
        .iter()
        .filter(|(r, c)| r.width() >= 4.0 && r.width() <= 12.0 && c.a() > 0 && *c != pannello)
        .collect::<Vec<_>>();
    assert!(
        maniglia.iter().any(|(_, c)| *c == attesa),
        "the handle speaks the faint token at full opacity (visible on the card): {maniglia:?}"
    );
    // The scroll itself is NOT gone: the rows overflow the fold and
    // the wheel still brings the last one home.
    let testi = testi_visibili(&out);
    assert!(
        testi.iter().any(|(t, _)| t == "doc-00.docx"),
        "the first row is above the fold"
    );
    assert!(
        !testi.iter().any(|(t, _)| t == "doc-59.docx"),
        "the last row starts below the fold"
    );
    giro_con_rotella(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = testi_visibili(&out);
    assert!(
        testi.iter().any(|(t, _)| t == "doc-59.docx"),
        "the wheel brings the last row into view (the list scrolls)"
    );
}
