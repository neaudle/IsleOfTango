// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Nose up, like the fitting diagram. The arrow follows the wind across
//! the ground. Rising air and actual climb are different with a heavy load.
use super::*;
use tango_core::rover::wings::airflow;

#[derive(PartialEq)]
pub(super) struct Flight {
    direction: i32,
    wind: i32,
    lift: i32,
    climb: i32,
}

impl Flight {
    pub(super) fn visible(play: &Play) -> bool {
        play.game.rover.spread >= 0.5 && play.at_the_wheel() && !play.menu.no_hints && !play.hurry.asked()
    }

    pub(super) fn reading(play: &Play) -> Self {
        let game = &play.game;
        let r = &game.rover;
        let air = airflow(&game.world, r.pos, game.sky.wind);
        let angle = air.x.atan2(-air.z) - r.heading();
        Self {
            direction: ((angle / std::f32::consts::TAU * 32.).round() as i32).rem_euclid(32),
            wind: air.xz().length().round() as i32,
            lift: (air.y * 10.).round() as i32,
            climb: (r.vel.y * 10.).round() as i32,
        }
    }

    pub(super) fn draw(&self) -> Sheet {
        let mut s = Sheet::new(209, TALL);
        s.write(&format!("WIND {:2}", self.wind), 7, 7, 1, PAPER);
        if self.wind > 0 {
            let (x, y) = (self.direction as f32 * std::f32::consts::TAU / 32.).sin_cos();
            let d = Vec2::new(x, -y);
            let mut dot = |p: Vec2| {
                let at = (Vec2::new(59., 10.) + p).round().as_uvec2();
                let (x, y) = (at.x as usize, at.y as usize);
                s.fill(x..x + 2, y..y + 2, AMBER);
            };
            for i in -6..=6 { dot(d * i as f32); }
            for i in 1..=3 {
                let p = d * (6 - i) as f32;
                dot(p + d.perp() * i as f32);
                dot(p - d.perp() * i as f32);
            }
        }
        for (x, label, rate) in [(74, "LIFT", self.lift), (139, "CLIMB", self.climb)] {
            let ink = if rate > 0 { [120, 239, 203, 255] } else { PAPER };
            s.write(&format!("{label} {:5.1}", rate as f32 / 10.), x, 7, 1, ink);
        }
        s
    }
}
