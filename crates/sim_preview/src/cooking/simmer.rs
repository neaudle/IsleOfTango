//! Stir hot broth up from the bottom. The spoon drives a current which
//! keeps carrying heat away for a moment after the hand stops.
use super::{BAD, GOOD, WARN, ease};
use bevy_egui::egui::{self, Color32 as Ink, Pos2, Rect, Stroke, Vec2, vec2};
use std::f32::consts::TAU;

#[derive(Clone)]
pub(super) struct Simmer {
    spoon: Option<Vec2>,
    spin: f32,
    angle: f32,
    heat: f32,
    band: f32,
    inertia: f32,
    settled: f32,
    caught: f32,
}

impl Simmer {
    pub fn new(skill: u32, large: bool, phase: f32) -> Self {
        Self {
            spoon: None, spin: 0., angle: phase * TAU, heat: 0.52,
            band: 0.19 + 0.065 * ease(skill),
            inertia: if large { 0.76 } else { 1. },
            settled: 0., caught: 0.,
        }
    }

    pub fn advance(&mut self, dt: f32, contact: Option<Vec2>) {
        if dt <= 0. { return; }
        let spoon = contact.map(|v| v * (0.262 / v.length().max(0.262)));
        // Tangential speed at the bowl of the spoon. Limit sudden jumps
        // across the surface and forget the old point on release.
        let drive = match (self.spoon, spoon) {
            (Some(a), Some(b)) => (a.rot90().dot(a - b) / (0.20 * a.length().max(0.07) * dt)).clamp(-10., 10.),
            _ => 0.,
        };
        self.spoon = spoon;
        self.spin += (drive - self.spin) * (1. - (-5. * dt * self.inertia).exp());
        self.angle += self.spin * dt;
        self.heat = (self.heat + dt * self.inertia * (0.23 - self.spin.abs() * 0.063)).clamp(0., 1.);
        if self.in_band() { self.settled += dt; }
        if self.heat > 0.90 { self.caught += dt; }
    }

    fn in_band(&self) -> bool { (self.heat - 0.5).abs() <= self.band }

    pub fn mark(&self) -> u8 {
        if self.caught >= 2. { 0 }
        else if self.settled >= 9.6 { 3 }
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
        // Rings of ingredients shear past one another. Draw each morsel
        // in its own moving frame so it turns with the broth.
        for j in 0..28 {
            let k = j as f32;
            let axis = Vec2::angled(k * 2.4 + self.angle * (0.78 - 0.11 * (j % 3) as f32));
            let cross = axis.rot90();
            let v = axis * (0.048 * (k + 1.).sqrt());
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
        if self.caught >= 2. { return ("Caught on the bottom", BAD); }
        if self.in_band() {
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
                    assert!(pot.mark() >= 2);
                }
            }
        }
    }
}
