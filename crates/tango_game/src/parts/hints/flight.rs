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
pub(super) struct JetGauge {
    label: String,
    pipes: Vec<Pipe>,
    label_width: usize,
}

#[derive(PartialEq)]
struct Pipe {
    side: &'static str,
    heat: usize,
    choked: bool,
    power: usize,
}

#[derive(PartialEq)]
pub(super) enum Instrument {
    Spring { charge: usize, speed: i32, bounce: bool },
    Air(Flight),
    Jets(JetGauge),
}

impl Instrument {
    pub(super) fn visible(play: &Play) -> bool {
        let r = &play.game.rover;
        (r.spread >= 0.5 || r.coiled() > 0. || r.heat() > 0. || r.alight() > 0.)
            && play.at_the_wheel() && !play.menu.no_hints && !play.hurry.asked()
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
        let flying = r.spread >= 0.5;
        let jets = || JetGauge::read(play, flying);
        if !flying {
            return Self::Jets(jets());
        }
        let air = airflow(&game.world, r.pos, game.sky.wind);
        let angle = air.x.atan2(-air.z) - r.heading();
        Self::Air(Flight {
            speed: (r.vel - air).dot(r.forward()).max(0.).round() as i32,
            jet: (r.paired_wings() && r.spec.bolts().any(|(_, k)| k == ItemKind::PulseJet)).then(jets),
            direction: ((angle / std::f32::consts::TAU * 32.).round() as i32).rem_euclid(32),
            wind: air.xz().length().round() as i32,
            lift: (air.y * 10.).round() as i32,
            climb: (r.vel.y * 10.).round() as i32,
        })
    }

    pub(super) fn draw(&self) -> Sheet {
        match self {
            Self::Air(f) => f.draw(),
            Self::Jets(g) => {
                let mut s = Sheet::new(g.width() + 10, TALL);
                g.draw(&mut s, 7);
                s
            }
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

impl JetGauge {
    fn read(play: &Play, flying: bool) -> Self {
        use tango_core::rover::parts::Slot::*;
        let r = &play.game.rover;
        let label = if flying {
            format!("{} JET", play.key(Act::Ahead))
        } else if r.spec.twin_jets() {
            if r.alight() == 0. {
                format!("{} JETS", play.key(Act::Jets))
            } else if play.controls.handbrake {
                "CENTER TO CATCH".into()
            } else {
                format!("{} + STEER", play.key(Act::Handbrake))
            }
        } else {
            "JET".into()
        };
        let mut pipes = Vec::new();
        for (slot, side) in [(Left, "L"), (HighLeft, "HL"), (Tail, "T"), (HighRight, "HR"), (Right, "R")] {
            if r.spec.bolts().any(|(s, k)| s == slot && k == ItemKind::PulseJet) {
                let jet = r.jet(slot);
                pipes.push(Pipe {
                    side,
                    heat: (jet.heat * 20.).round() as usize,
                    power: (jet.roars() * 20.).round() as usize,
                    choked: jet.choked,
                });
            }
        }
        let label_width = if !flying && r.spec.twin_jets() { label.len().max(15) } else { label.len() };
        Self { label, pipes, label_width }
    }

    fn width(&self) -> usize {
        6 * self.label_width + 6 + 60 * self.pipes.len()
    }

    fn draw(&self, s: &mut Sheet, mut x: usize) {
        let hot = [255, 126, 92, 255];
        s.write(&self.label, x, 7, 1, PAPER);
        x += 6 * self.label_width + 6;
        for pipe in &self.pipes {
            s.write(pipe.side, x, 7, 1, if pipe.choked { hot } else { PAPER });
            let start = x + 14;
            if pipe.choked {
                s.write("HOT", start, 4, 1, hot);
            } else if pipe.power > 0 {
                s.fill(start..start + 2 * pipe.power, 5..9, [120, 239, 203, 255]);
            }
            for i in 0..20 {
                let color = if i >= pipe.heat { crate::overlay::DIM } else if i >= 16 { hot } else { AMBER };
                let at = start + 2 * i;
                s.fill(at..at + 1, 12..16, color);
            }
            x += 60;
        }
    }
}

impl Flight {
    fn draw(&self) -> Sheet {
        let mut s = Sheet::new(258 + self.jet.as_ref().map_or(0, JetGauge::width), TALL);
        s.write(&format!("AIR {:2}", self.speed), 212, 7, 1, PAPER);
        if let Some(g) = &self.jet {
            g.draw(&mut s, 258);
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

#[test]
fn jet_gauge_shows_the_working_side_and_goes_away_when_cold() {
    use tango_core::{game::Game, rover::Controls, world::{Surface, World}};
    let mut game = Game::in_world(World::bench(Surface::Grass, 0., 0.).into(), Vec2::splat(1000.), 0.);
    game.outfit(&[ItemKind::PulseJet; 2]);
    let mut play = Play::new(game, true);
    assert!(!Instrument::visible(&play));
    play.controls = Controls { jets: true, steer: 1., handbrake: true, ..Controls::IDLE };
    for _ in 0..30 { play.game.tick(&play.controls, 1./60.); }
    assert!(wanted(&play, false).is_empty() && Instrument::visible(&play));
    let panel = Instrument::reading(&play);
    let Instrument::Jets(g) = &panel else { panic!() };
    let [left, right] = &g.pipes[..] else { panic!() };
    assert!(left.power > right.power && left.heat > right.heat);
    let sheet = panel.draw();
    assert!(sheet.dots.contains(&AMBER) && sheet.dots.contains(&[120, 239, 203, 255]));
    play.controls = Controls::IDLE;
    for _ in 0..180 { play.game.tick(&play.controls, 1./60.); }
    assert!(!Instrument::visible(&play));
}
