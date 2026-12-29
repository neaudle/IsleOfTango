// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The picture from the mounted camera when the electrics are short of power
//! (`tango_core/src/power.rs`): it goes dull, and lines of it drop out. The
//! road stays in sight through it, and nothing flashes the whole screen.

use super::*;
use tango_core::game::Game;
use tango_core::noise::rand01;
use tango_core::power::WEAK;

/// How many times a second the torn lines move.
const RATE: f32 = 9.0;

/// Whether the batteries are being asked for more than they have.
#[derive(Default)]
pub struct Supply {
    time: f32,
    /// How long the voltage has been too low, or has been back up, s.
    sag: f32,
    sagging: bool,
}

impl Supply {
    /// Once a displayed frame.
    pub fn step(&mut self, game: &Game, dt: f32) {
        let (volts, charge) = (game.rover.volts, game.rover.charge());
        self.time += dt;
        // A dip as the motors take up is nothing to mention.
        let turning = if self.sagging { volts > WEAK + 0.4 || charge <= 0.0 } else { charge > 0.0 && volts < WEAK - 0.2 };
        self.sag = if turning { self.sag + dt } else { 0.0 };
        if self.sag > if self.sagging { 0.25 } else { 0.5 } {
            (self.sagging, self.sag) = (!self.sagging, 0.0);
        }
    }

    pub(super) fn sagging(&self) -> bool {
        self.sagging
    }

    pub(super) fn time(&self) -> f32 {
        self.time
    }
}

/// Motors on the camera's own supply: pale bars roll up through the picture,
/// closer and faster the harder they work. Short of power it tears instead.
pub(super) fn noise(ctx: &egui::Context, hum: f32, time: f32) {
    if hum < 0.03 {
        return;
    }
    let rect = ctx.content_rect();
    let paint = ctx.layer_painter(egui::LayerId::background());
    let row = rect.height() / 240.0;
    let apart = 52.0 - 26.0 * hum;
    for k in 0..240 {
        let along = (k as f32 / apart + time * (0.7 + 0.5 * hum)).fract();
        let bar = (1.0 - (along - 0.5).abs() * 5.0).max(0.0);
        // Grain along the edges of each bar, new every frame of the camera.
        let grain = rand01((time * RATE * 2.0) as i32, k, 7);
        let alpha = bar * hum.sqrt() * (70.0 + 80.0 * grain);
        if alpha >= 1.0 {
            let y = rect.top() + k as f32 * row;
            let ink = if grain < 0.3 { Color32::from_black_alpha(alpha as u8) } else { Color32::from_white_alpha(alpha as u8) };
            paint.rect_filled(Rect::from_min_size(Pos2::new(rect.left(), y), V2::new(rect.width(), row)), 0.0, ink);
        }
    }
}

pub(super) fn signal(ctx: &egui::Context, rail: f32, time: f32) {
    let short = ((0.97 - rail) / 0.6).clamp(0.0, 1.0);
    if short <= 0.0 {
        return;
    }
    let rect = ctx.content_rect();
    let paint = ctx.layer_painter(egui::LayerId::background());
    paint.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(30, 38, 34, (70.0 * short) as u8));
    let frame = (time * RATE) as i32;
    let row = rect.height() / 240.0;
    for k in 0..(10.0 + 60.0 * short) as i32 {
        let r = |salt| rand01(frame, k, salt);
        let y = rect.top() + (r(1) * 240.0).floor() * row;
        let wide = rect.width() * (0.05 + 0.45 * r(2) * r(2));
        let x = rect.left() + (rect.width() + wide) * r(3) - wide;
        let ink = if r(4) < 0.5 { [214, 226, 214] } else { [16, 20, 18] };
        let alpha = (30.0 + 90.0 * short * r(5)) as u8;
        paint.rect_filled(Rect::from_min_size(Pos2::new(x, y), V2::new(wide, row * 1.2)), 0.0, Color32::from_rgba_unmultiplied(ink[0], ink[1], ink[2], alpha));
    }
    // A band of poor sync climbs slowly up the picture.
    let y = rect.bottom() - (time * 0.13).fract() * rect.height() * 1.2;
    for k in 0..12 {
        let fade = 1.0 - (k as f32 - 5.5).abs() / 6.0;
        let line = Rect::from_min_size(Pos2::new(rect.left(), y + k as f32 * row * 2.0), V2::new(rect.width(), row));
        paint.rect_filled(line, 0.0, Color32::from_white_alpha((26.0 * short * fade) as u8));
    }
}
