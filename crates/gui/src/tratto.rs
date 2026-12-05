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

//! The stroke icons of the mockups (the mockup-fidelity skill, §4.11):
//! every glyph is a path painted with the painter - stroke 1.8-2.2,
//! the shapes of the mockup SVGs - never an emoji, never an icon-font
//! glyph that renders differently. The coordinates speak the 24×24
//! viewBox of the SVGs; [`Tratto`] maps them onto the square at hand.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

/// One icon brush: the 24×24 viewBox of the mockups mapped onto a
/// square rect.
pub struct Tratto<'a> {
    pittore: &'a Painter,
    origine: Pos2,
    scala: f32,
    colore: Color32,
    spessore: f32,
}

impl<'a> Tratto<'a> {
    /// The brush over `rett` (the icon square), speaking `colore`.
    pub fn nuovo(pittore: &'a Painter, rett: Rect, colore: Color32, spessore: f32) -> Self {
        let lato = rett.width().min(rett.height());
        Tratto {
            pittore,
            origine: rett.center() - (Vec2::splat(lato) / 2.0),
            scala: lato / 24.0,
            colore,
            spessore: spessore * (lato / 24.0).max(0.55),
        }
    }

    /// A viewBox point onto the square.
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.origine + Vec2::new(x * self.scala, y * self.scala)
    }

    /// A polyline through viewBox points.
    fn linea(&self, punti: &[(f32, f32)]) {
        let vertici: Vec<Pos2> = punti.iter().map(|(x, y)| self.p(*x, *y)).collect();
        self.pittore.add(Shape::line(
            vertici,
            Stroke::new(self.spessore, self.colore),
        ));
    }

    /// A stroked circle.
    fn cerchio(&self, cx: f32, cy: f32, r: f32) {
        self.pittore.circle_stroke(
            self.p(cx, cy),
            r * self.scala,
            Stroke::new(self.spessore, self.colore),
        );
    }

    /// A stroked rectangle (viewBox coordinates).
    fn riquadro(&self, x: f32, y: f32, lato: f32) {
        self.pittore.rect_stroke(
            Rect::from_min_size(self.p(x, y), Vec2::splat(lato * self.scala)),
            0.0,
            Stroke::new(self.spessore, self.colore),
            egui_stroke_kind(),
        );
    }

    /// An arc sampled as a polyline (`inizio` and `fine` in radians,
    /// walked counterclockwise in screen coordinates).
    fn arco(&self, cx: f32, cy: f32, r: f32, inizio: f32, fine: f32) {
        let mut punti = Vec::new();
        let passi = 24;
        for i in 0..=passi {
            let angolo = inizio + (fine - inizio) * i as f32 / passi as f32;
            punti.push((cx + r * angolo.cos(), cy + r * angolo.sin()));
        }
        self.linea(&punti);
    }

    /// A filled dot.
    fn punto(&self, cx: f32, cy: f32, r: f32) {
        self.pittore
            .circle_filled(self.p(cx, cy), r * self.scala, self.colore);
    }
}

/// The stroke kind of the running epaint (the 0.32 API wants it
/// explicit; it is `Inside` for icon boxes).
fn egui_stroke_kind() -> eframe::egui::StrokeKind {
    eframe::egui::StrokeKind::Inside
}

/// The bolt of the Convert door and the logo (mockup: `M13 2 4 14h7l-1
/// 8 9-12h-7z`, stroke 2.2-2.6).
pub fn fulmine(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.4);
    t.linea(&[
        (13.0, 2.0),
        (4.0, 14.0),
        (11.0, 14.0),
        (10.0, 22.0),
        (19.0, 10.0),
        (12.0, 10.0),
        (13.0, 2.0),
    ]);
}

/// The chevron pointing left (Back).
pub fn chevron_sinistra(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.0);
    t.linea(&[(15.0, 18.0), (9.0, 12.0), (15.0, 6.0)]);
}

/// The chevron pointing right (the Convert arrow).
pub fn chevron_destra(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.0);
    t.linea(&[(9.0, 18.0), (15.0, 12.0), (9.0, 6.0)]);
}

/// The chevron pointing down (the language menu).
pub fn chevron_giu(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.2);
    t.linea(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]);
}

/// The chevron pointing up (the ascending arrow of the sorted
/// column, Sprint B).
pub fn chevron_su(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.2);
    t.linea(&[(6.0, 15.0), (12.0, 9.0), (18.0, 15.0)]);
}

/// The plus (Add more).
pub fn piu(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.0);
    t.linea(&[(12.0, 5.0), (12.0, 19.0)]);
    t.linea(&[(5.0, 12.0), (19.0, 12.0)]);
}

/// The lens (Filter by name).
pub fn lente(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.8);
    t.cerchio(11.0, 11.0, 7.0);
    t.linea(&[(16.5, 16.5), (20.0, 20.0)]);
}

/// The funnel (the Filters toggle, CLAUDE's voice 21): the wide
/// mouth, the slopes, the stem.
pub fn imbuto(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.8);
    t.linea(&[(4.0, 5.0), (20.0, 5.0)]);
    t.linea(&[(4.0, 5.0), (10.0, 12.0), (10.0, 18.0)]);
    t.linea(&[(20.0, 5.0), (14.0, 12.0), (14.0, 18.0)]);
}

/// The refresh arrows (Refresh list).
pub fn refresh(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.8);
    // The mockup arc `M20 11a8 8 0 1 0-2.3 5.7`: a circle walked
    // around minus a mouth, then the arrow.
    t.arco(12.0, 12.0, 8.0, -0.28, 5.99);
    t.linea(&[(20.0, 4.0), (20.0, 11.0), (13.0, 11.0)]);
}

/// The folder (Destination).
pub fn cartella(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.8);
    t.linea(&[
        (3.0, 18.0),
        (3.0, 7.0),
        (9.0, 7.0),
        (11.0, 9.0),
        (21.0, 9.0),
        (21.0, 18.0),
        (3.0, 18.0),
    ]);
}

/// The × (close, remove from list).
pub fn x(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.0);
    t.linea(&[(6.0, 6.0), (18.0, 18.0)]);
    t.linea(&[(18.0, 6.0), (6.0, 18.0)]);
}

/// The list-with-x of the Clear-list modal (census 09: three lines,
/// the first longer, the X at the bottom right).
pub fn elenco_x(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.8);
    t.linea(&[(4.0, 6.0), (16.0, 6.0)]);
    t.linea(&[(4.0, 12.0), (12.0, 12.0)]);
    t.linea(&[(4.0, 18.0), (12.0, 18.0)]);
    t.linea(&[(15.0, 15.0), (20.0, 20.0)]);
    t.linea(&[(20.0, 15.0), (15.0, 20.0)]);
}

/// The minimize dash.
pub fn minimizza(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.6);
    t.linea(&[(6.0, 12.0), (18.0, 12.0)]);
}

/// The maximize square.
pub fn massimizza(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.6);
    t.riquadro(5.5, 5.5, 13.0);
}

/// The check (Conversion complete).
pub fn spunta(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.2);
    t.linea(&[(20.0, 6.0), (9.0, 17.0), (4.0, 12.0)]);
}

/// The restore icon of a maximized window (two overlapping squares).
pub fn ripristina(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.0);
    t.linea(&[
        (5.0, 9.0),
        (15.0, 9.0),
        (15.0, 19.0),
        (5.0, 19.0),
        (5.0, 9.0),
    ]);
    t.linea(&[
        (9.0, 5.0),
        (19.0, 5.0),
        (19.0, 15.0),
        (15.0, 15.0),
        (15.0, 9.0),
        (9.0, 9.0),
        (9.0, 5.0),
    ]);
}

/// The check inside a circle (the Conversion complete word).
pub fn spunta_cerchio(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.2);
    t.cerchio(12.0, 12.0, 9.0);
    t.linea(&[(8.0, 12.0), (11.0, 15.0), (16.0, 6.0)]);
}

/// The two columns (the view-switch toast).
pub fn colonne(pittore: &Painter, rett: Rect, colore: Color32) {
    let scala = rett.size() / 24.0;
    let origine = rett.min;
    let r = |x: f32, y: f32, l: f32, a: f32| {
        Rect::from_min_size(
            origine + Vec2::new(x * scala.x, y * scala.y),
            Vec2::new(l * scala.x, a * scala.y),
        )
    };
    let tratto = Stroke::new(1.8_f32, colore);
    pittore.rect_stroke(
        r(3.0, 4.0, 7.0, 16.0),
        2.0,
        tratto,
        eframe::egui::StrokeKind::Middle,
    );
    pittore.rect_stroke(
        r(14.0, 4.0, 7.0, 16.0),
        2.0,
        tratto,
        eframe::egui::StrokeKind::Middle,
    );
}

/// The waste bin (the Recycle Bin).
pub fn cestino(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.8);
    t.linea(&[(4.0, 7.0), (20.0, 7.0)]);
    t.linea(&[(9.0, 7.0), (9.0, 4.0), (15.0, 4.0), (15.0, 7.0)]);
    t.linea(&[(6.0, 7.0), (7.0, 20.0), (17.0, 20.0), (18.0, 7.0)]);
    t.linea(&[(10.5, 11.0), (11.0, 16.0)]);
    t.linea(&[(13.5, 11.0), (13.0, 16.0)]);
}

/// The crescent moon (switch to dark).
pub fn luna(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.8);
    // The mockup crescent `M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5
    // 10.5z`: an arc from (20,14.5) to (9.5,4) on one circle, back
    // on a wider one.
    t.arco(12.0, 12.0, 8.2, -0.15, 1.55);
    t.arco(10.2, 8.2, 10.4, 1.5, 0.62);
}

/// The sun (switch to light).
pub fn sole(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.8);
    t.cerchio(12.0, 12.0, 4.0);
    for angolo in 0..8 {
        let a = angolo as f32 * std::f32::consts::TAU / 8.0;
        let r1 = 6.5;
        let r2 = 9.0;
        t.linea(&[
            (12.0 + r1 * a.cos(), 12.0 + r1 * a.sin()),
            (12.0 + r2 * a.cos(), 12.0 + r2 * a.sin()),
        ]);
    }
}

/// The document with the down arrow (the drop zone icon).
pub fn documento(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.8);
    t.linea(&[
        (14.0, 3.0),
        (6.0, 3.0),
        (6.0, 21.0),
        (18.0, 21.0),
        (18.0, 7.0),
        (14.0, 7.0),
        (14.0, 3.0),
    ]);
    t.linea(&[(14.0, 3.0), (18.0, 7.0)]);
    t.linea(&[(12.0, 10.0), (12.0, 16.0)]);
    t.linea(&[(9.5, 13.5), (12.0, 16.0), (14.5, 13.5)]);
}

/// The document with a plus (Add documents).
pub fn documento_piu(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.0);
    t.linea(&[
        (14.0, 3.0),
        (7.0, 3.0),
        (5.0, 3.0),
        (5.0, 21.0),
        (19.0, 21.0),
        (19.0, 8.0),
        (14.0, 8.0),
        (14.0, 3.0),
    ]);
    t.linea(&[(14.0, 3.0), (19.0, 8.0)]);
    t.linea(&[(12.0, 11.0), (12.0, 17.0)]);
    t.linea(&[(9.0, 14.0), (15.0, 14.0)]);
}

/// The folder with a plus (Add folder).
pub fn cartella_piu(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 2.0);
    t.linea(&[
        (3.0, 19.0),
        (3.0, 7.0),
        (9.0, 7.0),
        (11.0, 9.0),
        (21.0, 9.0),
        (21.0, 19.0),
        (3.0, 19.0),
    ]);
    t.linea(&[(12.0, 11.0), (12.0, 16.0)]);
    t.linea(&[(9.5, 13.5), (14.5, 13.5)]);
}

/// The small dot of a status line (pills, Just converted).
pub fn pallino(pittore: &Painter, centro: Pos2, raggio: f32, colore: Color32) {
    pittore.circle_filled(centro, raggio, colore);
}

/// The radio circle of the mode cards (empty or checked).
pub fn radio(pittore: &Painter, rett: Rect, colore: Color32, spuntato: bool) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.8);
    t.cerchio(12.0, 12.0, 9.0);
    if spuntato {
        t.punto(12.0, 12.0, 4.5);
    }
}

/// The info circle of the disabled note (§8.1).
pub fn info(pittore: &Painter, rett: Rect, colore: Color32) {
    let t = Tratto::nuovo(pittore, rett, colore, 1.8);
    t.cerchio(12.0, 12.0, 9.0);
    t.punto(12.0, 8.0, 1.2);
    t.linea(&[(12.0, 11.0), (12.0, 16.0)]);
}
