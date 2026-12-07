// SPDX-License-Identifier: GPL-3.0-or-later
//! The profiles' mascots ([crate::profile::Mascot]), drawn from shapes so they stay sharp at any
//! size: the farmer (Rentner), the knight with a shield in the four Windows colours (Winlover),
//! and the knight with a green and blue "N" on his shield riding a penguin (Developer).
//! A new profile's mascot is one more arm in [paint].

use crate::profile::Mascot;
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Draws in a unit square fitted into a rectangle: (0, 0) top left, (1, 1) bottom right.
struct Pen<'a> {
    p: &'a Painter,
    o: Pos2,
    s: f32,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.o + Vec2::new(x, y) * self.s
    }
    fn circle(&self, x: f32, y: f32, r: f32, c: u32) {
        self.p.circle_filled(self.at(x, y), r * self.s, rgb(c));
    }
    fn ellipse(&self, x: f32, y: f32, rx: f32, ry: f32, c: u32) {
        self.p.add(Shape::ellipse_filled(self.at(x, y), Vec2::new(rx, ry) * self.s, rgb(c)));
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.p.rect_filled(Rect::from_min_size(self.at(x, y), Vec2::new(w, h) * self.s), 0.0, rgb(c));
    }
    fn round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) {
        self.p.rect_filled(Rect::from_min_size(self.at(x, y), Vec2::new(w, h) * self.s), r * self.s, rgb(c));
    }
    fn poly(&self, pts: &[(f32, f32)], c: u32) {
        self.p.add(Shape::convex_polygon(pts.iter().map(|&(x, y)| self.at(x, y)).collect(), rgb(c), Stroke::NONE));
    }
    fn line(&self, a: (f32, f32), b: (f32, f32), w: f32, c: u32) {
        self.p.line_segment([self.at(a.0, a.1), self.at(b.0, b.1)], Stroke::new(w * self.s, rgb(c)));
    }
}

/// Draw [m] fitted into [r].
pub fn paint(painter: &Painter, r: Rect, m: Mascot) {
    let s = r.width().min(r.height());
    let pen = Pen { p: painter, o: r.center() - Vec2::splat(s / 2.0), s };
    match m {
        Mascot::Farmer => farmer(&pen),
        Mascot::WindowsKnight => windows_knight(&pen),
        Mascot::PenguinKnight => penguin_knight(&pen),
    }
}

const SKIN: u32 = 0xf2c9a0;
const STEEL: u32 = 0xa7b1bb;
const STEEL_DARK: u32 = 0x6b7682;

fn farmer(p: &Pen) {
    p.ellipse(0.5, 0.95, 0.42, 0.05, 0x7cb342); // grass
    // Pitchfork beside him.
    p.line((0.84, 0.3), (0.84, 0.93), 0.025, 0x8d6e63);
    p.line((0.76, 0.3), (0.92, 0.3), 0.02, 0x90a4ae);
    for x in [0.76, 0.84, 0.92] {
        p.line((x, 0.3), (x, 0.17), 0.018, 0x90a4ae);
    }
    // Checked shirt, overalls and boots.
    p.round(0.28, 0.5, 0.44, 0.3, 0.06, 0xc62828);
    p.line((0.3, 0.6), (0.7, 0.6), 0.012, 0xffcdd2);
    p.line((0.3, 0.7), (0.7, 0.7), 0.012, 0xffcdd2);
    p.round(0.34, 0.6, 0.32, 0.3, 0.04, 0x1e5aa8);
    p.line((0.38, 0.5), (0.4, 0.62), 0.03, 0x1e5aa8);
    p.line((0.62, 0.5), (0.6, 0.62), 0.03, 0x1e5aa8);
    p.circle(0.4, 0.64, 0.015, 0xffc107);
    p.circle(0.6, 0.64, 0.015, 0xffc107);
    p.rect(0.49, 0.75, 0.02, 0.15, 0x153e75);
    p.round(0.32, 0.89, 0.16, 0.05, 0.02, 0x4e342e);
    p.round(0.52, 0.89, 0.16, 0.05, 0.02, 0x4e342e);
    // Arm holding the fork.
    p.line((0.7, 0.56), (0.84, 0.5), 0.07, 0xc62828);
    p.circle(0.84, 0.5, 0.035, SKIN);
    // Head: face, ears, moustache, smile.
    p.circle(0.5, 0.37, 0.14, SKIN);
    p.circle(0.36, 0.38, 0.03, SKIN);
    p.circle(0.64, 0.38, 0.03, SKIN);
    p.circle(0.45, 0.35, 0.015, 0x3e2723);
    p.circle(0.55, 0.35, 0.015, 0x3e2723);
    p.circle(0.5, 0.4, 0.022, 0xe8a87c);
    p.ellipse(0.5, 0.445, 0.07, 0.025, 0xeeeeee);
    // Straw hat.
    p.ellipse(0.5, 0.26, 0.25, 0.05, 0xf6d365);
    p.round(0.37, 0.12, 0.26, 0.14, 0.06, 0xf6d365);
    p.rect(0.37, 0.21, 0.26, 0.03, 0xc62828);
}

/// A knight standing, his shield drawn by [shield] at its centre.
fn knight(p: &Pen, shield: impl Fn(&Pen, f32, f32)) {
    // Legs, body, arms.
    p.round(0.36, 0.72, 0.11, 0.2, 0.03, STEEL_DARK);
    p.round(0.53, 0.72, 0.11, 0.2, 0.03, STEEL_DARK);
    p.round(0.3, 0.45, 0.4, 0.32, 0.08, STEEL);
    p.rect(0.3, 0.68, 0.4, 0.04, 0x5d4037);
    // Sword raised on the right.
    p.line((0.72, 0.55), (0.82, 0.12), 0.03, 0xdfe6ec);
    p.line((0.66, 0.53), (0.78, 0.56), 0.03, 0xffb300);
    p.circle(0.72, 0.56, 0.04, STEEL_DARK);
    // Helmet with its slit and a plume.
    p.round(0.36, 0.17, 0.28, 0.3, 0.12, STEEL);
    p.rect(0.4, 0.29, 0.2, 0.035, 0x37474f);
    p.line((0.5, 0.2), (0.5, 0.45), 0.012, STEEL_DARK);
    p.ellipse(0.5, 0.13, 0.05, 0.06, 0xd32f2f);
    shield(p, 0.33, 0.6);
}

/// A heater shield's outline around ([x], [y]), filled with [c].
fn shield_shape(p: &Pen, x: f32, y: f32, c: u32) {
    p.poly(&[(x - 0.15, y - 0.17), (x + 0.15, y - 0.17), (x + 0.15, y + 0.03), (x, y + 0.2), (x - 0.15, y + 0.03)], c);
}

fn windows_knight(p: &Pen) {
    knight(p, |p, x, y| {
        shield_shape(p, x, y, 0xfafafa);
        let (w, g) = (0.11, 0.012);
        p.rect(x - w - g, y - 0.13, w, w, 0xf25022);
        p.rect(x + g, y - 0.13, w, w, 0x7fba00);
        p.rect(x - w - g, y - 0.13 + w + 2.0 * g, w, w, 0x00a4ef);
        p.rect(x + g, y - 0.13 + w + 2.0 * g, w, w, 0xffb900);
    });
}

fn penguin_knight(p: &Pen) {
    // The penguin, the knight's mount, below.
    p.ellipse(0.5, 0.97, 0.38, 0.03, 0xcfd8dc);
    p.ellipse(0.38, 0.95, 0.07, 0.03, 0xff9800);
    p.ellipse(0.62, 0.95, 0.07, 0.03, 0xff9800);
    p.ellipse(0.5, 0.76, 0.3, 0.2, 0x263238);
    p.ellipse(0.5, 0.8, 0.2, 0.15, 0xfafafa);
    p.circle(0.8, 0.6, 0.11, 0x263238);
    p.circle(0.83, 0.57, 0.03, 0xfafafa);
    p.circle(0.84, 0.57, 0.014, 0x000000);
    p.poly(&[(0.89, 0.6), (0.99, 0.64), (0.89, 0.66)], 0xff9800);
    // The knight riding it, smaller.
    p.round(0.36, 0.42, 0.28, 0.24, 0.07, STEEL);
    p.round(0.3, 0.58, 0.1, 0.12, 0.03, STEEL_DARK);
    p.round(0.6, 0.58, 0.1, 0.12, 0.03, STEEL_DARK);
    p.line((0.64, 0.48), (0.74, 0.14), 0.025, 0xdfe6ec);
    p.line((0.6, 0.47), (0.7, 0.49), 0.025, 0xffb300);
    p.round(0.39, 0.17, 0.22, 0.25, 0.1, STEEL);
    p.rect(0.42, 0.27, 0.16, 0.03, 0x37474f);
    p.ellipse(0.5, 0.13, 0.04, 0.05, 0x43a047);
    // Shield with the green and blue N.
    let (x, y) = (0.33, 0.5);
    shield_shape(p, x, y, 0x1b2a33);
    p.poly(&[(x - 0.1, y - 0.12), (x - 0.04, y - 0.15), (x - 0.04, y + 0.1), (x - 0.1, y + 0.07)], 0x57a143);
    p.poly(&[(x + 0.04, y - 0.15), (x + 0.1, y - 0.12), (x + 0.1, y + 0.07), (x + 0.04, y + 0.1)], 0x4a93c7);
    p.poly(&[(x - 0.1, y - 0.12), (x - 0.04, y - 0.15), (x + 0.1, y + 0.07), (x + 0.04, y + 0.1)], 0x6cb86a);
}
