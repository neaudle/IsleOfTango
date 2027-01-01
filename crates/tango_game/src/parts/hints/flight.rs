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
    speed: i32,
    jet: Option<JetGauge>,
}

#[derive(PartialEq)]
struct JetGauge {
    key: String,
    heat: usize,
    choked: bool,
    lit: bool,
}

#[derive(PartialEq)]
pub(super) enum Instrument {
    Spring { charge: usize, speed: i32, bounce: bool },
    Air(Flight),
}

impl Instrument {
    pub(super) fn visible(play: &Play) -> bool {
        (play.game.rover.spread >= 0.5 || play.game.rover.coiled() > 0.) && play.at_the_wheel() && !play.menu.no_hints && !play.hurry.asked()
    }

    pub(super) fn reading(play: &Play) -> Self {
        let game = &play.game;
        let r = &game.rover;
        if r.coiled() > 0. {
            return Self::Spring {
                charge: (r.coiled() * 24.) as usize,
                speed: r.speed().abs().round() as i32,
                bounce: r.bounce_in_reach(&game.world),
            };
        }
        let air = airflow(&game.world, r.pos, game.sky.wind);
        let angle = air.x.atan2(-air.z) - r.heading();
        Self::Air(Flight {
            speed: (r.vel - air).dot(r.forward()).max(0.).round() as i32,
            jet: (r.paired_wings() && r.spec.bolts().any(|(_, k)| k == ItemKind::PulseJet)).then(|| {
                let key = play.key(Act::Ahead);
                JetGauge { key, heat: (r.heat() * 20.).round() as usize, choked: r.choked(), lit: r.alight() > 0. }
            }),
            direction: ((angle / std::f32::consts::TAU * 32.).round() as i32).rem_euclid(32),
            wind: air.xz().length().round() as i32,
            lift: (air.y * 10.).round() as i32,
            climb: (r.vel.y * 10.).round() as i32,
        })
    }

    pub(super) fn draw(&self) -> Sheet {
        match self {
            Self::Air(f) => f.draw(),
            Self::Spring { charge, speed, bounce } => {
                let mut s = Sheet::new(193, TALL);
                let ink = if *charge == 24 { [120, 239, 203, 255] } else { AMBER };
                if *bounce {
                    s.fill(4..45, 4..18, [120, 239, 203, 255]);
                    s.write("BOUNCE", 7, 7, 1, [18, 35, 39, 255]);
                } else {
                    s.write("SPRING", 7, 7, 1, PAPER);
                }
                for i in 0..24 {
                    let x = 49 + i * 3;
                    if i < *charge {
                        s.fill(x..x+2, 11-i/4..15, ink);
                    } else {
                        s.fill(x..x+2, 13..15, crate::overlay::DIM);
                    }
                }
                s.write(&format!("{speed:2} M/S"), 134, 7, 1, PAPER);
                s
            }
        }
    }
}

impl Flight {
    fn draw(&self) -> Sheet {
        let mut s = Sheet::new(255 + self.jet.as_ref().map_or(0, |g| 78 + g.key.len() * 6), TALL);
        s.write(&format!("AIR {:2}", self.speed), 212, 7, 1, PAPER);
        if let Some(JetGauge { key, heat, choked, lit }) = &self.jet {
            let hot = [255, 126, 92, 255];
            let ink = if *choked { hot } else if *lit { AMBER } else { PAPER };
            let label = if *choked { "HOT".to_owned() } else { format!("{key} JET") };
            s.write(&label, 258, 7, 1, ink);
            let x = s.wide - 47;
            for i in 0..20 {
                let color = if i >= *heat { crate::overlay::DIM } else if i >= 16 { hot } else { AMBER };
                let top = if i >= *heat { 12 } else { 7 };
                s.fill(x + 2 * i..x + 2 * i + 1, top..14, color);
            }
        }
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
