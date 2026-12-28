// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The switch box bolted on beside the instrument: a painted plate with
//! the drive selector, the tyre valve and the lamp switch on it.
//!
//! A control shows two things and keeps them apart. The knob or lever is
//! where the driver's hand put it, and goes there at once. The needle and
//! the jewel lamp beside it are what the machine has actually done about
//! it: the pressure creeping up while the pump lamp burns, the drive
//! warming after a spell in Boost, the lamps staying dark on a flat pack.

use super::{EMBOSS, Play, TAPE, mono};
use bevy_egui::egui::{self, Align2, Color32, Pos2, Rect, Stroke, Vec2 as V2};
use tango_core::game::Game;
use tango_core::rover::{Drive, DriveMode};

const PLATE: Color32 = Color32::from_rgb(78, 84, 68);
const PLATE_LIGHT: Color32 = Color32::from_rgb(112, 118, 98);
const PLATE_DARK: Color32 = Color32::from_rgb(40, 44, 36);
/// Lettering for a stop the control is not resting at: faded, still legible.
const IDLE: Color32 = Color32::from_rgb(150, 150, 128);
const BARE: Color32 = Color32::from_rgb(150, 150, 138);
const BAKELITE: Color32 = Color32::from_rgb(22, 22, 20);
const DIAL: Color32 = Color32::from_rgb(226, 220, 198);
const INK: Color32 = Color32::from_rgb(34, 32, 28);
const AMBER: Color32 = Color32::from_rgb(255, 170, 40);
const RED: Color32 = Color32::from_rgb(255, 70, 50);
const GREEN: Color32 = Color32::from_rgb(140, 255, 110);

const SCALE: f32 = 1.22;

/// How long the box stays up on the Quiet dashboard after a switch is thrown.
const LINGER: f32 = 4.0;

/// Something sprung that is thrown from one stop to another: it gets there
/// in about a tenth of a second and bounces once against the stop.
#[derive(Default, Clone, Copy)]
struct Lever {
    at: f32,
    vel: f32,
}

impl Lever {
    fn step(&mut self, to: f32, dt: f32) {
        let mut left = dt.min(0.1);
        while left > 0.0 {
            let h = left.min(1.0 / 240.0);
            self.vel += ((to - self.at) * 900.0 - self.vel * 34.0) * h;
            self.at += self.vel * h;
            left -= h;
        }
    }
}

/// What the machine is doing about its switches, read off the rover.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Reading {
    /// -1 Crawl, 0 Normal, 1 Boost.
    pub knob: f32,
    /// 1 for road pressure, -1 for soft.
    pub valve: f32,
    /// 1 with the lamps asked for, -1 without.
    pub lamps: f32,
    pub kpa: f32,
    pub celsius: f32,
    pub pumping: bool,
    /// Asked for road pressure with nothing to run the compressor.
    pub starved: bool,
    pub limited: bool,
    pub lit: bool,
}

impl Reading {
    pub fn of(game: &Game) -> Reading {
        let rover = &game.rover;
        let live = !rover.flooded && rover.battery_wh > 0.0;
        let low = !rover.tyres.soft && rover.tyres.pressure() < rover.tyres.target();
        let asked = game.lights_asked();
        Reading {
            knob: match rover.drive.mode {
                DriveMode::Crawl => -1.0,
                DriveMode::Normal => 0.0,
                DriveMode::Boost => 1.0,
            },
            valve: if rover.tyres.soft { -1.0 } else { 1.0 },
            lamps: if asked { 1.0 } else { -1.0 },
            kpa: rover.tyres.pressure(),
            celsius: rover.drive.temperature(),
            pumping: low && live,
            starved: low && !live,
            limited: rover.drive.limited(),
            lit: rover.lamps(game.light()).0,
        }
    }
}

#[derive(Default)]
pub struct Switches {
    primed: bool,
    last: Option<Reading>,
    knob: Lever,
    valve: Lever,
    lamps: Lever,
    kpa: f32,
    celsius: f32,
    pump_glow: f32,
    limit_glow: f32,
    lamp_glow: f32,
    /// The plate jumps a hair when something on it is thrown.
    kick: f32,
    awake: f32,
    time: f32,
}

impl Switches {
    /// Once a displayed frame. Levers follow the hand, needles follow the machine.
    pub fn step(&mut self, game: &Game, dt: f32) {
        let now = Reading::of(game);
        if !self.primed {
            // The box opens as the rover stands: nothing was thrown.
            self.primed = true;
            self.knob.at = now.knob;
            self.valve.at = now.valve;
            self.lamps.at = now.lamps;
            self.kpa = now.kpa;
            self.celsius = now.celsius;
            self.lamp_glow = now.lit as u8 as f32;
        } else if self.last.is_some_and(|was| (was.knob, was.valve, was.lamps) != (now.knob, now.valve, now.lamps)) {
            self.kick = 1.0;
            self.awake = LINGER;
        }
        self.last = Some(now);
        self.time += dt;
        self.knob.step(now.knob, dt);
        self.valve.step(now.valve, dt);
        self.lamps.step(now.lamps, dt);
        let ease = |shown: &mut f32, to: f32, tau: f32| *shown += (to - *shown) * (dt / tau).min(1.0);
        ease(&mut self.kpa, now.kpa, 0.12);
        ease(&mut self.celsius, now.celsius, 0.25);
        // A filament warms quicker than it cools.
        let glow = |shown: &mut f32, on: bool| ease(shown, on as u8 as f32, if on { 0.06 } else { 0.22 });
        glow(&mut self.pump_glow, now.pumping);
        glow(&mut self.limit_glow, now.limited);
        glow(&mut self.lamp_glow, now.lit);
        self.kick = (self.kick - dt * 9.0).max(0.0);
        self.awake = (self.awake - dt).max(0.0);
    }

    /// Whether there is anything on the box worth a glance on the Quiet
    /// dashboard: a switch just thrown, air on the move or a hot drive.
    pub fn busy(&self) -> bool {
        self.last.is_none_or(|r| self.awake > 0.0 || r.kpa != if r.valve > 0.0 { 90.0 } else { 30.0 } || r.celsius >= 65.0)
    }

    /// Where the three controls and three lamps stand, for a playtest report.
    pub fn report(&self) -> [f32; 6] {
        [self.knob.at, self.valve.at, self.lamps.at, self.pump_glow, self.limit_glow, self.lamp_glow]
    }
}

pub(super) fn switches(ctx: &egui::Context, play: &Play) {
    let s = &play.switches;
    let Some(now) = s.last else { return };
    // With a controller there is no key to name: the strip of the switch the
    // D-pad has hold of is printed the other way round.
    let key = |letter: &'static str, switch: crate::pad::Switch| match play.pad.active {
        false => Cap::Key(letter),
        true if play.pad.switch == switch => Cap::InHand,
        true => Cap::Bare,
    };
    let area = egui::Area::new(egui::Id::new("switches")).anchor(Align2::LEFT_BOTTOM, [366.0, -18.0]).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(V2::new(302.0, 98.0), egui::Sense::hover());
        let p = ui.painter();
        let corner = rect.left_bottom();
        let rect = rect.translate(V2::new(0.0, s.kick * 1.6));
        plate(p, rect);
        let o = rect.min;

        // Drive selector: three detents and a pointer.
        let c = o + V2::new(60.0, 44.0);
        for (k, word, align) in [(-1.0, "CRAWL", Align2::RIGHT_CENTER), (0.0, "NORM", Align2::CENTER_BOTTOM), (1.0, "BOOST", Align2::LEFT_CENTER)] {
            let dir = spoke(k * 58.0);
            let chosen = now.knob == k;
            p.line_segment([c + dir * 21.0, c + dir * 25.0], Stroke::new(2.0_f32, if chosen { DIAL } else { PLATE_DARK }));
            let at = c + dir * 28.0 + V2::new(0.0, if k == 0.0 { 0.0 } else { -3.0 });
            p.text(at, align, word, mono(9.5), if chosen { DIAL } else { IDLE });
        }
        // Paint rubbed through to the metal where fingers go round the knob.
        p.add(egui::Shape::line(arc(c, 20.0, -75.0, 75.0), Stroke::new(1.0_f32, BARE.gamma_multiply(0.35))));
        p.circle_filled(c + V2::new(1.0, 2.0), 17.5, PLATE_DARK);
        p.circle_filled(c, 17.0, BAKELITE);
        p.circle_stroke(c, 16.0, Stroke::new(1.0_f32, Color32::from_rgb(58, 58, 54)));
        let dir = spoke(s.knob.at * 58.0);
        p.line_segment([c + dir * 4.0, c + dir * 15.5], Stroke::new(3.0_f32, DIAL));
        p.circle_filled(c, 3.0, Color32::from_rgb(58, 58, 54));
        label(p, o + V2::new(60.0, 82.0), key("Y", crate::pad::Switch::Drive), "DRIVE");

        // What Boost costs: the drive's temperature, and the cutback lamp.
        let c = o + V2::new(131.0, 42.0);
        gauge(p, c, 17.0, 20.0, 100.0, s.celsius, &[(65.0, Drive::TRIP, AMBER), (Drive::TRIP, 100.0, RED)], &[20.0, 60.0, 100.0], "°C");
        jewel(p, o + V2::new(131.0, 82.0), RED, s.limit_glow);

        seam(p, o + V2::new(155.0, 10.0), 78.0);

        // Tyre valve: lever up for the road, down for soft ground.
        toggle(p, o + V2::new(178.0, 38.0), s.valve.at, "ROAD", "SOFT");
        label(p, o + V2::new(192.0, 82.0), key("B", crate::pad::Switch::Tyres), "TYRES");
        let tremble = if now.pumping { (s.time * 46.0).sin() * 0.7 } else { 0.0 };
        let c = o + V2::new(220.0, 40.0);
        gauge(p, c, 19.0, 10.0, 110.0, s.kpa + tremble, &[(25.0, 35.0, GREEN), (85.0, 95.0, DIAL)], &[30.0, 60.0, 90.0], "kPa");
        // The pump lamp burns while the compressor runs, and blinks when
        // road pressure was asked for and there is nothing to run it on.
        let starved = now.starved && s.time.fract() < 0.5;
        jewel(p, o + V2::new(232.0, 82.0), AMBER, if starved { 0.55 } else { s.pump_glow });

        seam(p, o + V2::new(250.0, 10.0), 78.0);

        // Headlamps: the lever is what was asked, the lamp is what is lit.
        toggle(p, o + V2::new(274.0, 38.0), s.lamps.at, "ON", "OFF");
        jewel(p, o + V2::new(290.0, 26.0), GREEN, s.lamp_glow);
        label(p, o + V2::new(274.0, 82.0), key("H", crate::pad::Switch::Lamps), "LAMPS");
        corner
    });
    // Drawn at bench size and stood a little larger, about its bottom corner.
    let pivot = area.inner.to_vec2();
    ctx.set_transform_layer(area.response.layer_id, egui::emath::TSTransform::new(pivot * (1.0 - SCALE), SCALE));
}

/// Unit vector for a pointer `degrees` clockwise from straight up.
fn spoke(degrees: f32) -> V2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    V2::new(sin, -cos)
}

fn arc(c: Pos2, r: f32, from: f32, to: f32) -> Vec<Pos2> {
    (0..=16).map(|k| c + spoke(from + (to - from) * k as f32 / 16.0) * r).collect()
}

/// A pressed steel plate in thin service paint, a screw in each corner.
fn plate(p: &egui::Painter, rect: Rect) {
    p.rect_filled(rect.translate(V2::new(1.5, 2.5)), 4.0, Color32::from_black_alpha(110));
    p.rect_filled(rect, 4.0, PLATE);
    p.hline(rect.x_range().shrink(4.0), rect.top() + 1.0, Stroke::new(1.5_f32, PLATE_LIGHT));
    p.hline(rect.x_range().shrink(4.0), rect.bottom() - 1.0, Stroke::new(1.5_f32, PLATE_DARK));
    // Chips along the edge a sleeve catches, and one old scratch.
    for (x, w) in [(18.0, 9.0), (31.0, 3.0), (213.0, 6.0)] {
        p.hline(rect.left() + x..=rect.left() + x + w, rect.top() + 1.0, Stroke::new(1.5_f32, BARE));
    }
    let a = rect.min + V2::new(88.0, 66.0);
    p.line_segment([a, a + V2::new(21.0, 6.0)], Stroke::new(1.0_f32, BARE.gamma_multiply(0.5)));
    for (k, corner) in [rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()].into_iter().enumerate() {
        let c = corner + V2::new(if k % 2 == 0 { 8.0 } else { -8.0 }, if k < 2 { 8.0 } else { -8.0 });
        p.circle_filled(c, 3.4, PLATE_DARK);
        p.circle_filled(c, 2.6, Color32::from_rgb(128, 130, 120));
        // No two screws were left at the same angle.
        let slot = spoke([20.0, 105.0, 62.0, 151.0][k]) * 2.4;
        p.line_segment([c - slot, c + slot], Stroke::new(1.0_f32, PLATE_DARK));
    }
}

/// Where two sections of the plate were folded.
fn seam(p: &egui::Painter, top: Pos2, height: f32) {
    p.vline(top.x, top.y..=top.y + height, Stroke::new(1.0_f32, PLATE_DARK));
    p.vline(top.x + 1.0, top.y..=top.y + height, Stroke::new(1.0_f32, PLATE_LIGHT.gamma_multiply(0.6)));
}

/// What a label says about working its switch.
enum Cap {
    Key(&'static str),
    InHand,
    Bare,
}

/// A strip of embossing tape: the key on its own square, then the name.
fn label(p: &egui::Painter, centre: Pos2, cap: Cap, name: &str) {
    let width = 20.0 + name.len() as f32 * 6.3;
    let strip = Rect::from_center_size(centre, V2::new(width, 13.0));
    let Cap::Key(key) = cap else {
        let (paper, ink) = if matches!(cap, Cap::InHand) { (EMBOSS, TAPE) } else { (TAPE, EMBOSS) };
        p.rect_filled(strip, 1.0, paper);
        p.text(centre, Align2::CENTER_CENTER, name, mono(10.0), ink);
        return;
    };
    p.rect_filled(strip, 1.0, TAPE);
    let cap = Rect::from_min_size(strip.min, V2::new(13.0, 13.0));
    p.rect_filled(cap.shrink(1.5), 1.5, EMBOSS);
    p.text(cap.center(), Align2::CENTER_CENTER, key, mono(10.0), TAPE);
    p.text(Pos2::new(cap.right() + 3.0, centre.y), Align2::LEFT_CENTER, name, mono(10.0), EMBOSS);
}

/// A bat-handle toggle seen from in front: the tip swings from the upper
/// stop to the lower, and looks biggest as it passes straight out.
fn toggle(p: &egui::Painter, c: Pos2, at: f32, up: &str, down: &str) {
    let on = at > 0.0;
    p.text(c + V2::new(0.0, -21.0), Align2::CENTER_BOTTOM, up, mono(9.5), if on { DIAL } else { IDLE });
    p.text(c + V2::new(0.0, 21.0), Align2::CENTER_TOP, down, mono(9.5), if on { IDLE } else { DIAL });
    // Hex nut and collar.
    let nut: Vec<Pos2> = (0..6).map(|k| c + spoke(k as f32 * 60.0 + 30.0) * 9.0).collect();
    p.add(egui::Shape::convex_polygon(nut, Color32::from_rgb(120, 122, 112), Stroke::new(1.0_f32, PLATE_DARK)));
    p.circle_filled(c, 5.0, PLATE_DARK);
    let swing = at.clamp(-1.25, 1.25);
    let tip = c + V2::new(0.0, -15.0 * swing);
    let out = 1.0 - swing.abs().min(1.0);
    p.line_segment([c + V2::new(1.0, 2.0), tip + V2::new(1.0, 2.0)], Stroke::new(5.0_f32, Color32::from_black_alpha(90)));
    p.line_segment([c, tip], Stroke::new(4.5_f32, Color32::from_rgb(168, 170, 160)));
    p.circle_filled(tip, 5.0 + out * 1.5, Color32::from_rgb(200, 202, 192));
    p.circle_filled(tip + V2::new(-1.2, -1.4), 1.6, Color32::WHITE.gamma_multiply(0.7));
}

/// A small round gauge: a cream face, a needle on a fixed scale and
/// painted bands for the places the needle is meant to rest or avoid.
fn gauge(p: &egui::Painter, c: Pos2, r: f32, min: f32, max: f32, value: f32, bands: &[(f32, f32, Color32)], ticks: &[f32], unit: &str) {
    let angle = |v: f32| -120.0 + 240.0 * ((v - min) / (max - min)).clamp(-0.03, 1.03);
    p.circle_filled(c + V2::new(1.0, 2.0), r + 2.5, Color32::from_black_alpha(90));
    p.circle_filled(c, r + 2.5, BAKELITE);
    p.circle_filled(c, r, Color32::from_rgb(30, 34, 28));
    for &(from, to, colour) in bands {
        p.add(egui::Shape::line(arc(c, r - 2.5, angle(from), angle(to)), Stroke::new(3.0_f32, colour.gamma_multiply(0.75))));
    }
    for &t in ticks {
        let dir = spoke(angle(t));
        p.line_segment([c + dir * (r - 5.0), c + dir * (r - 0.5)], Stroke::new(1.0_f32, DIAL));
    }
    p.text(c + V2::new(0.0, r - 3.0), Align2::CENTER_BOTTOM, unit, mono(8.5), DIAL.gamma_multiply(0.8));
    let dir = spoke(angle(value));
    p.line_segment([c - dir * 3.0, c + dir * (r - 3.0)], Stroke::new(1.6_f32, Color32::from_rgb(255, 120, 60)));
    p.circle_filled(c, 2.2, INK);
    // The glass.
    p.add(egui::Shape::line(arc(c, r - 1.0, -70.0, -25.0), Stroke::new(1.0_f32, Color32::WHITE.gamma_multiply(0.18))));
}

/// A jewel lamp in a bezel. Dark glass when off, and it throws a little
/// light on the plate when on.
fn jewel(p: &egui::Painter, c: Pos2, colour: Color32, glow: f32) {
    let glow = glow.clamp(0.0, 1.0);
    if glow > 0.02 {
        p.circle_filled(c, 10.0, colour.gamma_multiply(0.16 * glow));
        p.circle_filled(c, 7.5, colour.gamma_multiply(0.22 * glow));
    }
    p.circle_filled(c, 5.5, BAKELITE);
    let dark = Color32::from_rgb(colour.r() / 5, colour.g() / 5, colour.b() / 5);
    p.circle_filled(c, 4.0, dark.lerp_to_gamma(colour, glow));
    p.circle_filled(c + V2::new(-1.2, -1.2), 1.1, Color32::WHITE.gamma_multiply(0.25 + 0.5 * glow));
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::rover::Controls;

    fn frames(s: &mut Switches, game: &mut Game, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            game.tick(&Controls::default(), 1.0 / 60.0);
            s.step(game, 1.0 / 60.0);
        }
    }

    #[test]
    fn the_lever_goes_at_once_and_the_needle_follows_the_pump() {
        let mut game = Game::new(42);
        let mut s = Switches::default();
        frames(&mut s, &mut game, 0.5);
        assert!(!s.busy(), "nothing has been thrown on a rover standing at road pressure");
        assert_eq!((s.valve.at, s.kick), (1.0, 0.0));

        // Down for soft ground: the lever is home in a fifth of a second,
        // the air takes three.
        game.rover.tyres.toggle();
        frames(&mut s, &mut game, 0.2);
        assert!((s.valve.at + 1.0).abs() < 0.12, "lever at {}", s.valve.at);
        assert!(s.kpa > 80.0 && s.busy());
        frames(&mut s, &mut game, 3.5);
        assert!((s.kpa - 30.0).abs() < 1.0 && s.pump_glow < 0.05);

        // Back up: the pump lamp burns until the needle is back on its mark.
        game.rover.tyres.toggle();
        frames(&mut s, &mut game, 1.0);
        assert!(s.pump_glow > 0.9 && s.kpa < 50.0);
        frames(&mut s, &mut game, 6.0);
        assert!(s.pump_glow < 0.1 && (s.kpa - 90.0).abs() < 1.0);
        frames(&mut s, &mut game, LINGER);
        assert!(!s.busy());
    }

    #[test]
    fn dead_electrics_leave_the_lever_thrown_and_the_machine_unmoved() {
        let mut game = Game::new(42);
        let mut s = Switches::default();
        game.rover.tyres.toggle();
        frames(&mut s, &mut game, 4.0);
        // Water in the electrics: the depot's post cannot help with that.
        game.rover.flooded = true;
        game.rover.tyres.toggle();
        if !game.lights_asked() {
            game.toggle_lights();
        }
        frames(&mut s, &mut game, 2.0);
        let now = Reading::of(&game);
        assert!((s.valve.at - 1.0).abs() < 0.05 && (s.lamps.at - 1.0).abs() < 0.05, "both levers are where the hand put them");
        assert!(now.starved && !now.pumping && !now.lit);
        assert!(s.kpa < 31.0 && s.pump_glow < 0.05 && s.lamp_glow < 0.05, "and nothing came on");
        assert!(s.busy(), "which is worth showing until it is put right");
    }

    #[test]
    fn the_knob_clicks_round_its_three_detents() {
        let mut game = Game::new(42);
        let mut s = Switches::default();
        frames(&mut s, &mut game, 0.1);
        for stop in [-1.0, 1.0, 0.0] {
            game.rover.drive.cycle();
            s.step(&game, 1.0 / 60.0);
            assert_eq!(s.kick, 1.0 - 9.0 / 60.0, "the plate jumps on the frame it is thrown");
            frames(&mut s, &mut game, 0.3);
            assert!((s.knob.at - stop).abs() < 0.05);
        }
    }
}
