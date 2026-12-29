// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's console: a cluster of salvaged dials with a little tube
//! among them, and the switch box bolted on at its side.
//!
//! The metal is printed (`assets/console/console.py` models and lights it)
//! and what moves or has to stay sharp is painted over the print here:
//! needles, scales, the two screens and the lamps. Both files measure in
//! the same points from the same corner.

use crate::switchbox::{BOX_OFFSET, SPEED_CENTER, SPEED_RADIUS};
use super::{Dash, GLOW, Play, TAPE, dash, icon, mono, traction};
use bevy::input::keyboard::KeyCode;
use bevy_egui::egui::{self, Align2, Color32, Pos2, Rect, Shape, Stroke, TextureHandle, Vec2 as V2};
use image::RgbaImage;
use std::sync::{Arc, OnceLock};
use tango_core::kit::Fitting;
use tango_core::rover::Drive;

const CREAM: Color32 = Color32::from_rgb(232, 224, 200);
const FADED: Color32 = Color32::from_rgb(150, 146, 128);
const INK: Color32 = Color32::from_rgb(34, 30, 24);
const NEEDLE: Color32 = Color32::from_rgb(255, 104, 44);
const AMBER: Color32 = Color32::from_rgb(255, 170, 40);
const RED: Color32 = Color32::from_rgb(255, 70, 50);
const GREEN: Color32 = Color32::from_rgb(140, 255, 110);
/// Phosphor that is not lit.
const DARK: Color32 = Color32::from_rgb(62, 92, 40);

/// The prints, and how many sprites lie side by side on each.
const SHEETS: [(&[u8], u32); 4] = [
    (include_bytes!("../../../assets/console/cluster.png"), 1),
    (include_bytes!("../../../assets/console/switchbox.png"), 1),
    (include_bytes!("../../../assets/console/knob.png"), 15),
    (include_bytes!("../../../assets/console/bat.png"), 11),
];
const CLUSTER: usize = 0;
const BOX: usize = 1;
const KNOB: usize = 2;
const BAT: usize = 3;
/// Printed pixels to a point.
const PX: f32 = 3.0;

/// The prints cut to the size they are shown at. Shrinking them once and
/// well beats leaving the graphics card to skip two pixels in three.
#[derive(Clone)]
struct Prints {
    scale: f32,
    sheets: Arc<[TextureHandle; 4]>,
}

fn prints(ctx: &egui::Context, scale: f32) -> Prints {
    static MASTERS: OnceLock<[RgbaImage; 4]> = OnceLock::new();
    let id = egui::Id::new("console-prints");
    if let Some(cut) = ctx.data(|d| d.get_temp::<Prints>(id)).filter(|c| c.scale == scale) {
        return cut;
    }
    let masters = MASTERS.get_or_init(|| {
        SHEETS.map(|(png, _)| {
            let mut sheet = image::load_from_memory(png).expect("a console print is a PNG").into_rgba8();
            for p in sheet.pixels_mut() {
                let a = p.0[3] as u32;
                for c in &mut p.0[..3] {
                    *c = (*c as u32 * a / 255) as u8;
                }
            }
            sheet
        })
    });
    let sheets = std::array::from_fn(|k| {
        let (from, count) = (&masters[k], SHEETS[k].1);
        // Whole pixels to a sprite, so the next one never shows at its edge.
        let wide = ((from.width() / count) as f32 * scale / PX).round().max(1.0) as u32 * count;
        let high = (from.height() as f32 * scale / PX).round().max(1.0) as u32;
        let cut = image::imageops::resize(from, wide, high, image::imageops::FilterType::Triangle);
        let cut = egui::ColorImage::from_rgba_premultiplied([wide as usize, high as usize], &cut);
        ctx.load_texture(format!("console-{k}"), cut, egui::TextureOptions::LINEAR)
    });
    let cut = Prints { scale, sheets: Arc::new(sheets) };
    ctx.data_mut(|d| d.insert_temp(id, cut.clone()));
    cut
}

/// Where the two pieces stand, and how many points of the view one of
/// theirs takes. A bigger window gets a bigger console.
pub(super) struct Stand {
    pub cluster: Pos2,
    pub switches: Pos2,
    pub scale: f32,
}

pub(crate) fn console_scale(width: f32, height: f32) -> f32 {
    (height / 900.0).min(width / 1440.0).clamp(0.8, 1.6)
}

pub(super) fn stand(ctx: &egui::Context) -> Stand {
    let view = ctx.content_rect();
    let scale = console_scale(view.width(), view.height());
    let whole = |p: Pos2| (p * ctx.pixels_per_point()).round() / ctx.pixels_per_point();
    let foot = view.bottom() - 6.0;
    Stand {
        cluster: whole(Pos2::new(view.left() + 10.0, foot - 172.0 * scale)),
        switches: whole(Pos2::new(view.left() + 10.0 + BOX_OFFSET.x * scale, foot - (172.0 - BOX_OFFSET.y) * scale)),
        scale,
    }
}

/// A piece of the console being painted, in its own points.
pub(super) struct Board<'a> {
    pub p: &'a egui::Painter,
    o: Pos2,
    s: f32,
    sheets: &'a [TextureHandle; 4],
    /// How much daylight falls on it, 0..1.
    day: f32,
    /// How brightly the lamps behind the dials burn after dark, 0..1.
    lit: f32,
}

impl Board<'_> {
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.o + V2::new(x, y) * self.s
    }

    pub fn line(&self, from: (f32, f32), to: (f32, f32), wide: f32, colour: Color32) {
        self.p.line_segment([self.at(from.0, from.1), self.at(to.0, to.1)], Stroke::new(wide * self.s, colour));
    }

    pub fn path(&self, points: &[(f32, f32)], wide: f32, colour: Color32) {
        self.p.add(Shape::line(points.iter().map(|p| self.at(p.0, p.1)).collect(), Stroke::new(wide * self.s, colour)));
    }

    /// A filled convex outline.
    pub fn fill(&self, points: &[(f32, f32)], colour: Color32) {
        self.p.add(Shape::convex_polygon(points.iter().map(|p| self.at(p.0, p.1)).collect(), colour, Stroke::NONE));
    }

    pub fn dot(&self, c: (f32, f32), r: f32, colour: Color32) {
        self.p.circle_filled(self.at(c.0, c.1), r * self.s, colour);
    }

    pub fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(self.at(x0, y0), self.at(x1, y1))
    }

    pub fn word(&self, at: (f32, f32), align: Align2, text: &str, size: f32, colour: Color32) {
        self.p.text(self.at(at.0, at.1), align, text, mono(size * self.s), colour);
    }

    /// Part of an arc about `c`, degrees clockwise from straight up.
    fn arc(&self, c: (f32, f32), r: f32, from: f32, to: f32, wide: f32, colour: Color32) {
        let points: Vec<_> = (0..=24).map(|k| spoke(c, r, from + (to - from) * k as f32 / 24.0)).collect();
        self.path(&points, wide, colour);
    }

    /// One sprite of a sheet, its corner at `x`, `y`. Metal goes dim after dark.
    fn print(&self, sheet: usize, cell: usize, x: f32, y: f32) {
        let texture = &self.sheets[sheet];
        let count = SHEETS[sheet].1 as f32;
        let size = texture.size_vec2() / self.p.ctx().pixels_per_point();
        let rect = Rect::from_min_size(self.at(x, y), V2::new(size.x / count, size.y));
        let uv = Rect::from_min_max(Pos2::new(cell as f32 / count, 0.0), Pos2::new((cell + 1) as f32 / count, 1.0));
        let tint = |night: f32| ((night + (1.0 - night) * self.day) * 255.0) as u8;
        // Moonlight is bluer than the day.
        self.p.image(texture.id(), rect, uv, Color32::from_rgb(tint(0.40), tint(0.43), tint(0.52)));
    }

    /// Lamplight on a sunk face, which adds to whatever is under it.
    fn lamplight(&self, c: (f32, f32), r: f32) {
        let k = self.lit * (1.0 - self.day);
        if k > 0.02 {
            for (part, share) in [(1.0, 0.45), (0.8, 0.3), (0.55, 0.25)] {
                let v = |full: f32| (full * k * share) as u8;
                self.dot(c, r * part, Color32::from_rgba_premultiplied(v(150.0), v(100.0), v(40.0), 0));
            }
        }
    }

    /// Paint on a dark face: cream by day, warmed by the lamp behind it at night.
    fn figure(&self) -> Color32 {
        CREAM.lerp_to_gamma(Color32::from_rgb(255, 206, 128), 1.0 - self.day)
    }

    /// A needle standing off its face, so its shadow falls to one side.
    fn needle(&self, c: (f32, f32), long: f32, degrees: f32, wide: f32, colour: Color32) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        for (off, shade) in [((wide * 0.6, wide * 1.1), Color32::from_black_alpha(90)), ((0.0, 0.0), colour)] {
            let turn = |a: f32, b: f32| (c.0 + off.0 + a * cos - b * sin, c.1 + off.1 + a * sin + b * cos);
            let w = wide * 0.5;
            self.fill(&[turn(-w, long * 0.2), turn(-w * 0.35, -long), turn(w * 0.35, -long), turn(w, long * 0.2)], shade);
        }
        self.dot((c.0 + 0.6, c.1 + 1.0), wide * 1.7, Color32::from_black_alpha(110));
        self.dot(c, wide * 1.6, Color32::from_rgb(38, 37, 34));
        self.dot((c.0 - wide * 0.4, c.1 - wide * 0.5), wide * 0.5, Color32::from_rgb(120, 118, 108));
    }

    /// The glass over a round face: the sky caught along its upper edge.
    fn glass(&self, c: (f32, f32), r: f32) {
        let shine: Vec<_> = (0..=14).map(|k| spoke(c, r - 1.5, -82.0 + k as f32 * 6.2)).collect();
        self.fill(&shine, Color32::WHITE.gamma_multiply(0.03 + 0.05 * self.day));
    }

    /// A jewel lamp set in its socket.
    fn jewel(&self, c: (f32, f32), colour: Color32, glow: f32) {
        let glow = glow.clamp(0.0, 1.0);
        for (r, a) in [(15.0, 0.10), (11.0, 0.14), (8.0, 0.18)] {
            if glow > 0.02 {
                self.dot(c, r, colour.gamma_multiply(a * glow));
            }
        }
        let dark = Color32::from_rgb(colour.r() / 4, colour.g() / 4, colour.b() / 4);
        self.dot(c, 5.2, dark.lerp_to_gamma(colour, glow));
        self.dot(c, 2.6, dark.lerp_to_gamma(colour.lerp_to_gamma(Color32::WHITE, 0.6), glow));
        self.dot((c.0 - 1.6, c.1 - 1.7), 1.3, Color32::WHITE.gamma_multiply(0.3 + 0.4 * glow));
    }
}

/// The point `r` out from `c`, `degrees` clockwise from straight up.
fn spoke(c: (f32, f32), r: f32, degrees: f32) -> (f32, f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (c.0 + sin * r, c.1 - cos * r)
}

fn board<R>(ctx: &egui::Context, play: &Play, name: &str, o: Pos2, scale: f32, paint: impl FnOnce(&Board) -> R) {
    let cut = prints(ctx, scale * ctx.pixels_per_point());
    // Painted under the notices and panels, and never in the way of a click.
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new(name.to_owned())));
    let day = ((play.game.light() + 0.02) / 0.3).clamp(0.0, 1.0);
    let live = play.game.rover.battery_wh > 0.0 && !play.game.rover.flooded;
    paint(&Board { p: &p, o, s: scale, sheets: &cut.sheets, day, lit: if live { 1.0 } else { 0.35 } });
}

/// Degrees round the speedometer. The low end is spread out, where a crawl
/// up to a parcel is told from a crawl past it.
fn speed_angle(kmh: f32) -> f32 {
    (-135.0 + 270.0 * (kmh.max(0.0) / 40.0).powf(0.8)).min(142.0)
}

mod remote;

pub(super) fn remote_origin(ctx: &egui::Context, play: &Play, scale: f32) -> Option<Pos2> {
    (play.dash == Dash::Remote && play.dashboard.is_none())
        .then(|| ctx.content_rect().left_bottom() + V2::new(12., -12. - 104. * scale))
}

pub(super) fn cluster(ctx: &egui::Context, play: &Play, view: bevy::prelude::Vec3) {
    let place = stand(ctx);
    if let Some(origin) = remote_origin(ctx, play, place.scale) {
        return board(ctx, play, "remote", origin, place.scale, |b| remote::draw(b, play, view));
    }
    board(ctx, play, "cluster", place.cluster, place.scale, |b| {
        b.print(CLUSTER, 0, 0.0, 0.0);
        speedometer(b, play);
        charge(b, play);
        tube(b, play);
        warnings(b, play);
        porthole(b, play);
        if let Some(hand) = &play.dashboard {
            let point = hand.at + BOX_OFFSET;
            let at = b.at(point.x, point.y);
            b.p.circle_stroke(at, 6.0 * b.s, Stroke::new(4.0 * b.s, INK));
            b.p.circle_stroke(at, 6.0 * b.s, Stroke::new(2.0 * b.s, AMBER));
        }
    });
}

fn speedometer(b: &Board, play: &Play) {
    let (c, r) = ((SPEED_CENTER.x, SPEED_CENTER.y), SPEED_RADIUS);
    let paint = b.figure();
    b.lamplight(c, r);
    if let Some(hand) = &play.dashboard {
        let tint = if hand.on_speedometer() { AMBER } else { AMBER.gamma_multiply(0.45) };
        b.arc(c, r + 3.0, -135.0, 135.0, 2.0, tint);
    }
    for kmh in 0..=40 {
        let long = if kmh % 10 == 0 || kmh == 5 { 9.0 } else if kmh % 5 == 0 { 7.0 } else if kmh < 20 || kmh % 2 == 0 { 3.5 } else { continue };
        let a = speed_angle(kmh as f32);
        b.line(spoke(c, r - 3.0 - long, a), spoke(c, r - 3.0, a), if long > 5.0 { 2.2 } else { 1.0 }, paint);
    }
    for kmh in [0, 5, 10, 20, 30, 40] {
        b.word(spoke(c, r - 22.0, speed_angle(kmh as f32)), Align2::CENTER_CENTER, &kmh.to_string(), 14.0, paint);
    }
    // Match the lit set point to the clip. Keep the exact tenths in crawl,
    // where several clicks would fit under the tip of the needle.
    if let Some(cruise) = &play.cruise {
        let y = c.1 + 21.0;
        b.p.rect_filled(b.rect(c.0 - 19.0, y - 9.0, c.0 + 19.0, y + 9.0), 2.0 * b.s, Color32::from_rgb(5, 20, 10));
        for side in [-1.0, 1.0] {
            let x = c.0 + side * 18.0;
            b.fill(&[(x, y - 4.0), (x - side * 4.0, y), (x, y + 4.0)], GREEN);
        }
        b.word((c.0, y), Align2::CENTER_CENTER, &cruise.display(), 15.0, GREEN);
    } else {
        b.word((c.0, c.1 + 23.0), Align2::CENTER_CENTER, "km/h", 9.0, FADED);
    }
    // The island clock turns over on drums behind a slot in the face.
    let minute = play.game.minute_of_day();
    b.p.rect_filled(b.rect(c.0 - 21.0, c.1 + 32.0, c.0 + 21.0, c.1 + 47.0), 1.5 * b.s, Color32::from_rgb(4, 4, 4));
    let (hour, min) = ((minute / 60.0) as u32 % 24, minute as u32 % 60);
    for (k, digit) in [hour / 10, hour % 10, min / 10, min % 10].into_iter().enumerate() {
        let x = c.0 - 15.5 + k as f32 * 9.2 + if k > 1 { 3.4 } else { 0.0 };
        b.p.rect_filled(b.rect(x - 4.1, c.1 + 33.5, x + 4.1, c.1 + 45.5), 1.0, Color32::from_rgb(34, 34, 32));
        b.word((x, c.1 + 39.5), Align2::CENTER_CENTER, &digit.to_string(), 11.5, paint);
    }
    // A bright clip on the rim where the speed is being held.
    if let Some(cruise) = &play.cruise {
        let a = speed_angle(cruise.kmh());
        let actual = speed_angle(play.switches.speed());
        if (actual - a).abs() > 2.0 {
            b.arc(c, r - 1.0, actual, a, 3.5, GREEN);
        }
        b.fill(&[spoke(c, r - 11.0, a), spoke(c, r + 1.0, a - 5.5), spoke(c, r + 1.0, a + 5.5)], GREEN);
    }
    b.needle(c, r - 8.0, speed_angle(play.switches.speed()), 5.0, NEEDLE);
    b.glass(c, r);
}

/// What is left in the pack, and under it how fast it is going.
fn charge(b: &Board, play: &Play) {
    let (c, r) = ((200.0, 72.0), 36.0);
    b.lamplight(c, r);
    let angle = |full: f32| -112.0 + 224.0 * full;
    b.arc(c, r - 5.0, angle(0.0), angle(0.2), 5.0, Color32::from_rgb(196, 44, 28));
    b.arc(c, r - 5.0, angle(0.2), angle(1.0), 1.4, INK);
    for k in 0..=4 {
        let a = angle(k as f32 / 4.0);
        b.line(spoke(c, r - 11.0, a), spoke(c, r - 3.0, a), if k % 2 == 0 { 2.2 } else { 1.2 }, INK);
    }
    icon::battery(b, (c.0, c.1 + 21.0), 9.0, INK);
    b.needle(c, r - 7.0, angle(play.switches.charge()), 4.0, INK);
    b.glass(c, r);

    let (c, r) = ((200.0, 139.0), 19.0);
    b.lamplight(c, r);
    let angle = |share: f32| -105.0 + 210.0 * share;
    for k in 0..=4 {
        let a = angle(k as f32 / 4.0);
        b.line(spoke(c, r - 6.0, a), spoke(c, r - 2.0, a), 1.2, INK);
    }
    // Past the red the motors go weak. A thumb-set hand, not paint: it comes
    // down as the pack empties, and a second pack sends it off the scale.
    if let Some(budget) = play.switches.now().map(|now| now.budget).filter(|b| *b < 1.0) {
        b.arc(c, r - 2.5, angle(budget), angle(1.0), 2.5, Color32::from_rgb(196, 44, 28));
        b.line(spoke(c, r - 8.0, angle(budget)), spoke(c, r - 1.0, angle(budget)), 1.8, Color32::from_rgb(196, 44, 28));
    }
    icon::bolt(b, (c.0, c.1 + 10.5), 5.0, INK);
    b.needle(c, r - 4.0, angle(play.switches.draw()), 2.6, INK);
    b.glass(c, r);
}

/// Same scale as the draw needle. The dotted ceiling tracks the pack
/// fitted at the time of each sample, even after a swap at the post.
fn power_scope(b: &Board, play: &Play) {
    let samples = &play.switches.scope.samples;
    let y = |share: f32| 91.0 - share * 29.0;
    for k in 0..=8 {
        let x = 268.0 + k as f32 * 8.0;
        b.line((x, 62.0), (x, 92.0), 1.0, DARK);
    }
    b.line((268.0, 92.0), (332.0, 92.0), 1.0, DARK);
    for (i, &(watts, budget)) in samples.iter().rev().enumerate() {
        let x = 331.0 - i as f32 * 2.0;
        let load = super::switches::on_dial(watts);
        let ink = if load > budget { AMBER } else { GREEN };
        b.line((x, 91.0), (x, y(load)), 1.8, ink);
        if budget < 1.0 && i % 2 == 0 {
            b.dot((x, y(budget)), 1.1, AMBER);
        }
    }
    let rover = &play.game.rover;
    let watts = samples.back().map_or(rover.power_w, |s| s.0);
    b.word((300.0, 52.0), Align2::CENTER_CENTER, &format!("{watts:.0} W"), 14.0, GREEN);
    let ink = if rover.volts < tango_core::power::WEAK { AMBER } else { GREEN };
    b.word((300.0, 100.0), Align2::CENTER_CENTER, &format!("{:.1} V", rover.volts), 12.0, ink);
}

/// The tube shows traction, attitude or electrical load.
fn tube(b: &Board, play: &Play) {
    let rover = &play.game.rover;
    let screen = b.rect(262.5, 42.5, 337.5, 109.5);
    b.p.rect_filled(screen, 5.0 * b.s, Color32::from_rgb(9, 19, 11));
    let lens = Board { p: &b.p.with_clip_rect(screen.shrink(1.0)), ..*b };
    if play.dash == Dash::Trail {
        dash::trail(&lens, rover.rot, rover.heading());
    } else if play.dash == Dash::Power {
        power_scope(&lens, play);
    } else {
        play.traction.draw(&lens, (300.0, 70.0), rover);
        let sky = play.game.sky;
        let soaked = sky.wet > 0.35 && rover.wheels.iter().any(|w| w.grounded && w.surface.wet().0 != 0.0);
        if soaked {
            icon::drop(&lens, (328.0, 52.0), 6.0, super::AMBER);
        }
        // Rolling back is worth knowing before the mirror would show it.
        if rover.throttle < -0.05 && rover.speed() < 0.3 {
            lens.path(&[(267.0, 64.0), (272.0, 71.0), (277.0, 64.0)], 2.4, super::AMBER);
            lens.path(&[(267.0, 71.0), (272.0, 78.0), (277.0, 71.0)], 2.4, super::AMBER);
        }
        lens.word((300.0, 103.0), Align2::CENTER_CENTER, &traction::footing(rover), 9.5, GLOW);
    }
    // Scan lines, and the window it faces.
    let mut y = screen.top();
    while y < screen.bottom() {
        lens.p.hline(screen.x_range(), y, Stroke::new(1.0_f32, Color32::from_black_alpha(46)));
        y += 3.0;
    }
    lens.fill(&[(263.0, 43.0), (296.0, 43.0), (274.0, 109.0), (263.0, 109.0)], Color32::WHITE.gamma_multiply(0.02 + 0.025 * b.day));
}

/// Five little windows, dark until there is something to do about it.
fn warnings(b: &Board, play: &Play) {
    let rover = &play.game.rover;
    let blink = |on: bool| if on && play.switches.beat() { 1.0 } else { 0.25 };
    let steady = |on: bool| on as u8 as f32;
    let flat = rover.battery_wh <= 0.0;
    let temp = rover.drive.temperature();
    let wet = rover.damp > 0.0 && (rover.flooded || rover.drying());
    let lamps: [(fn(&Board, (f32, f32), f32, Color32), Color32, f32); 5] = [
        (icon::battery, if flat { RED } else { AMBER }, if flat || play.switches.sagging() { blink(true) } else { steady(rover.charge() < 0.2) }),
        (icon::heat, if rover.drive.limited() { RED } else { AMBER }, if temp >= Drive::TRIP { blink(true) } else { steady(temp >= 65.0 || rover.drive.limited()) }),
        (icon::drop, if rover.flooded { RED } else { AMBER }, if rover.flooded { blink(true) } else { steady(wet) }),
        (icon::claw, AMBER, steady(play.game.arm.strain > 0.9)),
        (icon::bolt, GREEN, steady(play.game.charging)),
    ];
    for (k, (draw, colour, glow)) in lamps.into_iter().enumerate() {
        let x = 249.5 + k as f32 * 20.4;
        let window = b.rect(x, 143.5, x + 19.0, 160.5);
        if glow > 0.0 {
            b.p.rect_filled(window.expand(3.0 * b.s), 4.0 * b.s, colour.gamma_multiply(0.14 * glow));
            b.p.rect_filled(window, 1.5 * b.s, colour.gamma_multiply(0.85 * glow));
        }
        let ink = if glow > 0.5 { Color32::from_rgb(20, 14, 6) } else { Color32::from_rgb(74, 72, 64) };
        draw(b, (x + 9.5, 152.0), 6.0, ink);
    }
}

/// What the screen on the nose is showing, since the driver sits behind
/// it, with the dial's detents under it.
fn porthole(b: &Board, play: &Play) {
    use tango_core::face::{DIAL, GRID, Sign};
    let (c, r) = ((396.0, 80.0), 33.0);
    // No screen on the nose, nothing to repeat.
    if play.game.kit.has(Fitting::Screen) {
        let face = &play.game.face;
        // A sign glows full once it has been up long enough to be read.
        let read = face.sign == Sign::Eyes || face.showing().is_some();
        let colour = if read { GLOW } else { DARK };
        let pitch = 4.7;
        let middle = (GRID as f32 - 1.0) * 0.5;
        for (y, row) in play.game.face_glyph().iter().enumerate() {
            for x in 0..GRID {
                let off = ((x as f32 - middle) * pitch, (y as f32 - middle) * pitch);
                if off.0.hypot(off.1) > r - 3.5 {
                    continue;
                }
                let at = (c.0 + off.0, c.1 + off.1);
                if row >> (GRID - 1 - x) & 1 == 1 {
                    b.dot(at, 3.6, colour.gamma_multiply(0.16));
                    b.dot(at, 2.2, colour);
                } else {
                    b.dot(at, 0.9, Color32::from_rgb(34, 44, 34));
                }
            }
        }
        let at = DIAL.iter().position(|s| *s == face.sign).unwrap_or(0);
        for k in 0..DIAL.len() {
            let x = c.0 + (k as f32 - (DIAL.len() as f32 - 1.0) * 0.5) * 13.0;
            b.p.rect_filled(b.rect(x - 4.8, 130.5, x + 4.8, 136.5), 1.0, Color32::from_rgb(12, 12, 11));
            b.p.rect_filled(b.rect(x - 4.0, 131.2, x + 4.0, 135.8), 1.0, if k == at { GLOW } else { Color32::from_rgb(44, 52, 40) });
        }
        // The switch row says so when there is a pad.
        if !play.pad.active && (face.sign != Sign::Eyes || play.age < 20.0) {
            for (control, side) in [(KeyCode::KeyG, -1.0), (KeyCode::KeyE, 1.0)] {
                let name = play.settings.keys.cap(control);
                cap(b, (c.0 + side * (6.0 + cap_half(name)), 149.0), name);
            }
        }
    }
    b.glass(c, r);
}

pub(super) fn switches(ctx: &egui::Context, play: &Play) {
    let s = &play.switches;
    let Some(now) = s.now().filter(|_| s.raised() > 0.01) else { return };
    let mut place = stand(ctx);
    place.switches.y += (s.kick() * 2.0 + (1.0 - s.raised()) * 134.0) * place.scale;
    board(ctx, play, "switches", place.switches, place.scale, |b| {
        use crate::pad::Switch;
        b.print(BOX, 0, 0.0, 0.0);
        let idle = Color32::from_rgb(78, 84, 68).lerp_to_gamma(Color32::from_rgb(34, 40, 26), b.day);
        let mark = |on: bool| if on { CREAM } else { idle };

        // Drive selector: a tortoise, a hare, and the ordinary road between.
        let c = (58.0, 56.0);
        icon::tortoise(b, (20.0, 34.0), 9.5, mark(now.knob == -1.0));
        icon::hare(b, (92.0, 31.0), 9.5, mark(now.knob == 1.0));
        b.line((58.0, 18.0), (58.0, 27.0), 3.0, mark(now.knob == 0.0));
        let cell = ((s.levers()[0] * 58.0 / 10.0).round() + 7.0).clamp(0.0, 14.0) as usize;
        b.print(KNOB, cell, c.0 - 30.0, c.1 - 30.0);
        // The pointer is luminous paint.
        let a = (cell as f32 - 7.0) * 10.0;
        b.line(spoke((c.0, c.1 - 0.8), 2.0, a), spoke((c.0, c.1 - 0.8), 17.0, a), 3.0, CREAM.gamma_multiply(1.0 - b.day));
        key(b, play, (58.0, 104.0), KeyCode::KeyY, Switch::Drive);

        // What Boost costs: the drive's temperature, and the cutback lamp.
        let (c, r) = ((136.0, 50.0), 27.0);
        let angle = |v: f32| -115.0 + 230.0 * ((v - 20.0) / 80.0).clamp(-0.02, 1.03);
        b.lamplight(c, r);
        b.arc(c, r - 4.5, angle(65.0), angle(Drive::TRIP), 5.0, AMBER);
        b.arc(c, r - 4.5, angle(Drive::TRIP), angle(100.0), 5.0, RED);
        for v in [20.0, 40.0, 60.0, 80.0, 100.0] {
            b.line(spoke(c, r - 8.0, angle(v)), spoke(c, r - 2.0, angle(v)), 1.6, b.figure());
        }
        icon::heat(b, (c.0, c.1 + 15.5), 7.0, b.figure());
        b.needle(c, r - 5.0, angle(s.celsius()), 3.4, NEEDLE);
        b.glass(c, r);
        b.jewel((136.0, 103.0), RED, s.glows()[1]);

        // Tyre valve: lever up for the road, down for soft ground.
        icon::tyre(b, (196.0, 18.0), 7.0, 1.0, mark(now.valve > 0.0));
        icon::tyre(b, (196.0, 91.0), 7.0, 0.72, mark(now.valve < 0.0));
        bat(b, (196.0, 54.0), s.levers()[1]);
        key(b, play, (196.0, 109.0), KeyCode::KeyB, Switch::Tyres);
        let (c, r) = ((244.0, 50.0), 27.0);
        let angle = |v: f32| -115.0 + 230.0 * ((v - 10.0) / 100.0).clamp(-0.03, 1.03);
        b.lamplight(c, r);
        b.arc(c, r - 4.0, angle(25.0), angle(35.0), 5.0, Color32::from_rgb(70, 130, 52));
        b.arc(c, r - 4.0, angle(85.0), angle(95.0), 5.0, Color32::from_rgb(66, 92, 128));
        for v in [10.0, 30.0, 50.0, 70.0, 90.0, 110.0] {
            b.line(spoke(c, r - 8.0, angle(v)), spoke(c, r - 2.0, angle(v)), 1.4, INK);
        }
        icon::tyre(b, (c.0, c.1 + 15.5), 5.5, 1.0, INK);
        b.needle(c, r - 5.0, angle(s.kpa()), 3.4, INK);
        b.glass(c, r);
        // The pump lamp burns while the compressor runs, and blinks when
        // road pressure was asked for and there is nothing to run it on.
        b.jewel((244.0, 103.0), AMBER, if now.starved && s.beat() { 0.55 } else { s.glows()[0] });

        // Headlamps: the lever is what was asked, the lamp is what is lit.
        icon::lamp(b, (302.0, 18.0), 7.0, true, mark(now.lamps > 0.0));
        icon::lamp(b, (302.0, 91.0), 7.0, false, mark(now.lamps < 0.0));
        bat(b, (302.0, 54.0), s.levers()[2]);
        b.jewel((323.0, 32.0), GREEN, s.glows()[2]);
        key(b, play, (302.0, 109.0), KeyCode::KeyH, Switch::Lamps);
        if let Some(hand) = &play.dashboard && !hand.on_speedometer() {
            use crate::switchbox::Control;
            let hint = match hand.over() {
                Some(Control::Drive) => "CRAWL   ·   ROAD   ·   BOOST",
                Some(Control::Tyres) => "TYRES   ↑ ROAD   ↓ SOFT",
                Some(Control::Lamps) if !play.game.rover.spec.headlamps => "LAMPS   NOT FITTED",
                Some(Control::Lamps) => "LAMPS   ↑ ON   ↓ OFF",
                None => "← SPEED    ·    CLICK OR DRAG",
            };
            b.p.rect_filled(b.rect(42.0, -25.0, 294.0, -3.0), 3.0, INK);
            b.word((168.0, -14.0), Align2::CENTER_CENTER, hint, 13.0, CREAM);
        }
    });
}

/// A bat-handle toggle standing in its nut.
fn bat(b: &Board, c: (f32, f32), throw: f32) {
    let cell = ((throw * 4.0).round() + 5.0).clamp(0.0, 10.0) as usize;
    b.print(BAT, cell, c.0 - 20.0, c.1 - 30.0);
}

/// Half the width of a key with this on it. The longest names are printed
/// smaller, so that no key runs into the switch beside it.
fn cap_half(name: &str) -> f32 {
    (name.chars().count() as f32 * 3.3 + 3.0).clamp(7.0, 20.0)
}

/// One key off a keyboard, let into the plate.
fn cap(b: &Board, c: (f32, f32), name: &str) {
    let half = cap_half(name);
    let size = 11.0 * ((half - 3.0) / (name.chars().count() as f32 * 3.3)).min(1.0);
    let rect = |by: f32| b.rect(c.0 - half - by, c.1 - 6.5 - by, c.0 + half + by, c.1 + 6.5 + by);
    b.p.rect_filled(rect(1.5), 2.5 * b.s, Color32::from_black_alpha(150));
    b.p.rect_filled(rect(0.0), 2.0 * b.s, Color32::from_rgb(196, 190, 168));
    b.p.rect_filled(rect(-1.4).translate(V2::new(0.0, -0.6 * b.s)), 1.5 * b.s, Color32::from_rgb(228, 222, 200));
    b.word((c.0, c.1 - 0.4), Align2::CENTER_CENTER, name, size, TAPE);
}

/// How to work a switch: its key, or with a controller the name of the one
/// the D-pad has hold of.
fn key(b: &Board, play: &Play, c: (f32, f32), control: KeyCode, switch: crate::pad::Switch) {
    if !play.pad.active {
        cap(b, c, play.settings.keys.cap(control));
    } else if play.pad.switch == switch {
        let half = switch.name().len() as f32 * 3.4 + 4.0;
        b.p.rect_filled(b.rect(c.0 - half, c.1 - 6.5, c.0 + half, c.1 + 6.5), 1.5, AMBER);
        b.word(c, Align2::CENTER_CENTER, switch.name(), 10.5, TAPE);
    }
}
