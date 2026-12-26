//! Stir hot broth up from the bottom. The spoon drives a current which
//! keeps carrying heat away for a moment after the hand stops.
use super::{BAD, GOOD, WARN, ease};
use bevy_egui::egui::{self, Color32 as Ink, Pos2, Rect, Stroke, Vec2, vec2};
use std::f32::consts::TAU;

// Positions are fractions of the cooktop width. Every fourth piece is
// substantial enough to sink and catch. Herbs and crumbs ride the flow.
#[derive(Clone, Copy)]
struct Morsel {
    pos: Vec2,
    velocity: Vec2,
    facing: f32,
    heat: f32,
    scorch: f32,
    lifted: f32,
}

const COUNT: usize = 28;
const HEAVY: usize = COUNT / 4;

#[derive(Clone)]
pub(super) struct Simmer {
    spoon: Option<Vec2>,
    spin: f32,
    angle: f32,
    heat: f32,
    band: f32,
    inertia: f32,
    settled: f32,
    food: [Morsel; COUNT],
}

impl Simmer {
    pub fn new(skill: u32, large: bool, phase: f32) -> Self {
        Self {
            spoon: None, spin: 0., angle: phase * TAU, heat: 0.52,
            band: 0.19 + 0.065 * ease(skill),
            inertia: if large { 0.76 } else { 1. },
            settled: 0.,
            food: std::array::from_fn(|j| {
                let facing = j as f32 * 2.4 + phase * TAU;
                Morsel {
                    pos: Vec2::angled(facing) * (0.048 * (j as f32 + 1.).sqrt()),
                    velocity: Vec2::ZERO, facing, heat: 0.52, scorch: 0., lifted: 0.,
                }
            }),
        }
    }

    pub fn advance(&mut self, dt: f32, contact: Option<Vec2>) {
        if dt <= 0. { return; }
        let spoon = contact.map(|v| v * (0.262 / v.length().max(0.262)));
        // Sweep the bowl along the stroke even at low frame rates.
        let start = spoon.map(|v| self.spoon.unwrap_or(v));
        let stroke = spoon.unwrap_or_default() - start.unwrap_or_default();
        let steps = (dt * 90.).max(stroke.length() / 0.035).ceil() as usize;
        for i in 1..=steps {
            let tip = start.map(|v| v + stroke * (i as f32 / steps as f32));
            self.step(dt / steps as f32, tip, stroke / dt);
        }
        self.spoon = spoon;
    }

    fn step(&mut self, dt: f32, tip: Option<Vec2>, hand: Vec2) {
        let hand = hand * (2. / hand.length().max(2.));
        let drive = tip.map_or(0., |v| -v.rot90().dot(hand) / (0.20 * v.length().max(0.07)));
        self.spin += (drive - self.spin) * (1. - (-5. * dt * self.inertia).exp());
        self.angle += self.spin * dt;

        let mut sum = 0.;
        let mut cooking = 0;
        for (j, piece) in self.food.iter_mut().enumerate() {
            let heavy = j % 4 == 0;
            let distance = tip.map_or(1., |v| (piece.pos - v).length());
            let wake = (1. - distance / 0.14).max(0.);
            let turn = self.spin * (0.82 - piece.pos.length());
            // Supply the inward acceleration for a curved streamline;
            // otherwise even a gentle current throws everything to the rim.
            let drag = if heavy { 9. } else { 15. };
            let flow = -piece.pos.rot90() * turn - piece.pos * (turn * turn / drag);
            let stuck = ((piece.heat - 0.76) * 5.).clamp(0., 1.);
            let current = flow * (1. - stuck) + hand * (wake * 0.42);
            piece.velocity += (current - piece.velocity) * (dt * drag);
            piece.pos += piece.velocity * dt;
            piece.facing += dt * (self.spin * 0.64 + hand.length() * wake * 7.);
            if let Some(v) = tip {
                let gap = if heavy { 0.075 } else { 0.055 };
                let offset = piece.pos - v;
                if offset.length() < gap {
                    piece.pos = v + offset.normalized() * gap;
                }
            }
            if !heavy { continue; }
            // A rolling current mixes the pot. A direct pass also lifts
            // food off the hot bottom, even on a straight scraping stroke.
            let lift = wake * hand.length();
            let mixing = (self.heat - piece.heat) * (0.25 + self.spin.abs() * 0.32);
            let burner = 0.277 - 0.30 * piece.pos.length() + (0.5 - piece.heat) * 0.27;
            let cooling = self.spin.abs() * 0.053 * (1. - stuck * 0.45)
                + lift * (0.20 + stuck * 1.65);
            piece.heat = (piece.heat + dt * self.inertia * (burner + mixing - cooling)).clamp(0., 1.);
            // The leading edge frees a sticking piece into cooler broth.
            // A resting spoon or a fresh click cannot lift it.
            piece.lifted = (piece.lifted - dt).max(0.);
            if distance < 0.075 && hand.length() > 0.18 && piece.heat > 0.5 + self.band && piece.scorch < 2. {
                piece.heat = 0.54;
                piece.lifted = 0.45;
            }
            if piece.heat > 0.9 { piece.scorch += dt; }
            sum += piece.heat;
            cooking += usize::from((piece.heat - 0.5).abs() <= self.band);
        }
        self.heat = sum / HEAVY as f32;
        self.settled += dt * cooking as f32 / HEAVY as f32;
        // Separate the food so light garnishes cannot pile up under the spoon.
        let radius = |i: usize| if i % 4 == 0 { 0.041 } else { 0.025 };
        for i in 0..COUNT {
            for j in i+1..COUNT {
                let gap = radius(i) + radius(j);
                let delta = self.food[i].pos - self.food[j].pos;
                if delta.length_sq() < gap * gap {
                    let push = (delta.normalized() * gap - delta) * 0.5;
                    self.food[i].pos += push;
                    self.food[j].pos -= push;
                }
            }
        }
        for piece in &mut self.food {
            let r = piece.pos.length();
            if r > 0.25 {
                let normal = piece.pos / r;
                piece.pos = normal * 0.25;
                piece.velocity -= normal * piece.velocity.dot(normal).max(0.);
            }
        }
    }

    fn burnt(&self) -> usize {
        self.food.iter().filter(|p| p.scorch >= 2.).count()
    }

    pub fn mark(&self) -> u8 {
        let burnt = self.burnt();
        if burnt >= 2 { 0 }
        else if burnt == 0 && self.settled >= 9.6 { 3 }
        else if self.settled >= 6. { 2 }
        else { 1 }
    }

    pub fn broth(&self, p: &egui::Painter, c: Pos2, size: f32, time: f32, dish: &str) {
        let rgb = Ink::from_rgb;
        let at = |v: Vec2| c + v * size;
        let dot = |v, r, color| p.circle_filled(at(v), size * r, color);
        let line = |a, b, w, color| p.line_segment([at(a), at(b)], Stroke::new(size * w, color));
        let cream = rgb(255, 239, 201);
        let dark = rgb(48, 30, 26);
        let berry = dish.contains("berr") || dish.contains("kissel") || dish.contains("compote");
        let milk = dish.contains("chowder") || dish.contains("congee") || dish.contains("porridge");
        let shell = dish.contains("mussel") || dish.contains("shellfish");
        let base = dish.contains("base stew");
        let soup = if berry { rgb(149, 59, 88) } else if milk { rgb(224, 186, 119) }
            else if base { rgb(184, 71, 36) } else { rgb(149, 98, 45) };
        dot(Vec2::ZERO, 0.312, soup.gamma_multiply(0.76));
        dot(Vec2::ZERO, 0.299, soup);
        // Slicks of oil stretch along the current.
        for j in 0..16 {
            let k = j as f32;
            let radius = 0.064 + 0.214 * (k * 0.38).fract();
            let angle = k * 2.4 + self.angle * (0.8 - radius);
            let points = (0..12).map(|n| {
                at(Vec2::angled(angle + n as f32 * (0.025 + self.spin.abs() * 0.005)) * radius)
            }).collect();
            p.add(egui::Shape::line(points, Stroke::new(size * 0.012, cream.gamma_multiply(0.19))));
            dot(Vec2::angled(angle - 0.12) * radius, 0.006, cream.gamma_multiply(0.42));
        }
        for (j, piece) in self.food.iter().enumerate() {
            let axis = Vec2::angled(piece.facing);
            let cross = axis.rot90();
            let v = piece.pos;
            if piece.scorch >= 2. {
                dot(v, 0.046, dark);
                dot(v - axis * 0.014, 0.018, rgb(92, 53, 32));
                continue;
            }
            if piece.lifted > 0. {
                let fade = piece.lifted / 0.45;
                p.circle_stroke(at(v), size * (0.075 - fade * 0.035),
                    Stroke::new(size * 0.009, GOOD.gamma_multiply(fade)));
            }
            if piece.heat > 0.5 + self.band {
                let pulse = (time * 2. + j as f32 * 0.13).fract();
                let color = if piece.heat > 0.82 { BAD } else { WARN };
                dot(v, 0.039, dark.gamma_multiply(0.66));
                p.circle_stroke(at(v), size * (0.041 + pulse * 0.016),
                    Stroke::new(size * 0.004, color.gamma_multiply(1. - pulse)));
                for n in 0..4 {
                    let centre = v + Vec2::angled(n as f32 * TAU / 4. + piece.facing) * 0.041;
                    dot(centre, 0.006 + pulse * 0.005, color);
                    dot(centre - Vec2::splat(0.002), 0.003, cream);
                }
            }
            let a = v - cross * 0.022;
            let b = v + cross * 0.022;
            match j % 4 {
                0 if shell => {
                    line(a, b, 0.062, dark);
                    dot(a, 0.031, rgb(48, 48, 76));
                    dot(b, 0.029, rgb(41, 38, 59));
                    line(a, b, 0.024, rgb(250, 159, 68));
                }
                0 if berry => {
                    dot(v, 0.032, rgb(72, 42, 85));
                    dot(v - Vec2::splat(0.009), 0.007, cream);
                }
                0 => {
                    let color = if base { rgb(249, 151, 133) } else { cream };
                    let corners = [a, b, b + axis * 0.04, a + axis * 0.04].map(at);
                    p.add(egui::Shape::convex_polygon(corners.to_vec(), color, Stroke::new(size * 0.004, rgb(160, 80, 46))));
                }
                1 if !berry => {
                    line(a, v + axis * 0.014, 0.017, rgb(44, 85, 47));
                    line(v + axis * 0.014, b, 0.016, rgb(69, 112, 46));
                }
                2 if base => {
                    let points = (0..26).map(|n| {
                        let t = n as f32;
                        at(v + cross * (t - 13.) * 0.004 + axis * (t * 0.54).sin() * 0.009)
                    }).collect();
                    p.add(egui::Shape::line(points, Stroke::new(size * 0.009, cream)));
                }
                _ => { dot(v, 0.014, cream.gamma_multiply(0.75)); }
            };
        }
        for j in 0..(self.heat * 42.) as usize {
            let k = j as f32;
            let age = (time * 1.6 + k * 0.37).fract();
            let v = Vec2::angled(k * 2.4 + self.angle * 0.33) * (0.105 + 0.17 * (k * 0.71).fract());
            p.circle_stroke(at(v), size * age * 0.032, Stroke::new(size * 0.005, cream.gamma_multiply(1. - age)));
        }
        for j in 0..8 {
            let k = j as f32;
            let age = (time * 0.75 + k * 0.38).fract();
            let start = Vec2::angled(k * 2.4) * 0.195;
            let offset = vec2(0.024 * (age * 7. + k).sin(), -0.24 * age);
            let opacity = self.heat * (age * TAU * 0.5).sin() * 0.31;
            dot(start + offset, 0.019 + age * 0.063, cream.gamma_multiply(opacity));
        }
    }

    pub fn paint(&self, p: &egui::Painter, c: Pos2, size: f32, time: f32, dish: &str) {
        self.broth(p, c, size, time, dish);
        let rgb = Ink::from_rgb;
        let at = |v: Vec2| c + v * size;
        let dot = |v, r, color| p.circle_filled(at(v), size * r, color);
        let line = |a, b, w, color| p.line_segment([at(a), at(b)], Stroke::new(size * w, color));
        let cream = rgb(255, 239, 201);
        let dark = rgb(48, 30, 26);
        // Keep the handle clear of the thermometer.
        let v = self.spoon.unwrap_or(vec2(0.13, 0.12));
        let end = vec2(0.402, 0.26);
        for (off, color, radius) in [(0.008, dark, 0.049), (0., rgb(206, 139, 74), 0.046)] {
            let shift = vec2(0., off);
            line(v + shift, end + shift, radius * 0.75, color);
            dot(v + shift, radius, color);
            dot(end + shift, radius * 0.38, color);
        }
        dot(v, 0.033, rgb(145, 76, 40));
        line(v + (end - v) * 0.18 - vec2(0., 0.006), end - vec2(0., 0.006), 0.006, rgb(246, 185, 106));
        dot(end, 0.009, dark);
        let level = |t| vec2(-0.413, 0.28 - 0.56 * t);
        let bar = |lo, hi, color| p.rect_filled(Rect::from_two_pos(at(level(lo) - vec2(0.017, 0.)), at(level(hi) + vec2(0.017, 0.))), 2., color);
        bar(0., 1., rgb(107, 161, 187));
        bar(0.5 + self.band, 1., BAD);
        bar(0.5 - self.band, 0.5 + self.band, GOOD);
        let mid = level(self.heat);
        for (w, ink) in [(0.027, dark), (0.014, cream)] {
            line(mid - vec2(0.034, 0.), mid + vec2(0.034, 0.), w, ink);
        }
    }

    pub fn cue(&self) -> (&'static str, Ink) {
        if self.burnt() >= 2 { return ("Caught on the bottom", BAD); }
        if self.food.iter().any(|p| p.scorch < 2. && p.heat > 0.5 + self.band) {
            return ("Scrape the bubbling pieces!", WARN);
        }
        if (self.heat - 0.5).abs() <= self.band {
            if self.heat > 0.60 { ("Stir faster", WARN) }
            else if self.heat < 0.40 { ("Ease off", WARN) }
            else { ("Simmering", GOOD) }
        } else if self.heat > 0.5 { ("Stir fast!", BAD) }
        else { ("Let it warm", WARN) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scraping_the_bottom_frees_only_the_piece_in_the_spoons_path() {
        let mut pot = Simmer::new(15, false, 0.);
        for _ in 0..100 {
            pot.advance(1. / 60., None);
        }
        assert!(pot.food[0].heat > 0.8);
        let start = pot.food[0].pos;
        pot.advance(1. / 60., Some(start + vec2(0.10, 0.)));
        assert_eq!(pot.food[0].lifted, 0.);
        for i in 1..=6 {
            pot.advance(1. / 60., Some(start + vec2(0.10 - i as f32 * 0.016, 0.)));
        }
        assert!(pot.food[0].lifted > 0.);
        assert!(pot.food[0].heat < 0.6);
        assert!(pot.food[0].pos.x < start.x);
        assert!(pot.food[4].heat > 0.7);
    }

    #[test]
    fn a_still_spoon_catches_and_a_cook_can_recover_from_both_extremes() {
        for hz in [15, 60, 120] {
            for large in [false, true] {
                let dt = 1. / hz as f32;
                for speed in [0., 9., -9.] {
                    let mut pot = Simmer::new(15, large, 0.);
                    let mut angle = 0.;
                    for _ in 0..12 * hz {
                        angle += speed * dt;
                        pot.advance(dt, Some(Vec2::angled(angle) * 0.2));
                    }
                    assert_eq!(pot.mark(), if speed == 0. { 0 } else { 1 });
                    let mut pot = Simmer::new(15, large, 0.);
                    let mut stir = speed;
                    for tick in 0..12 * hz {
                        if tick >= hz * 2 && tick % (hz / 5) == 0 {
                            if pot.heat > 0.6 { stir = 7.; }
                            if pot.heat < 0.4 { stir = 0.; }
                        }
                        angle += stir * dt;
                        pot.advance(dt, Some(Vec2::angled(angle) * 0.2));
                    }
                    assert!(pot.mark() >= 2, "{speed} {hz} {large} {} {}",pot.settled,pot.burnt());
                }
            }
        }
    }
}
