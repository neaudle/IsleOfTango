// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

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

impl JetGauge {
    pub(super) fn visible(play: &Play) -> bool {
        let r = &play.game.rover;
        (r.heat() > 0. || r.alight() > 0.)
            && play.at_the_wheel() && !play.menu.no_hints && !play.hurry.asked()
    }

    pub(super) fn draw(&self) -> Sheet {
        let mut s = Sheet::new(self.width() + 10, TALL);
        self.paint(&mut s, 7);
        s
    }

    pub(super) fn reading(play: &Play) -> Self {
        use tango_core::rover::parts::Slot::*;
        let r = &play.game.rover;
        let label = if r.spec.twin_jets() {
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
        let label_width = if r.spec.twin_jets() { label.len().max(15) } else { label.len() };
        Self { label, pipes, label_width }
    }

    fn width(&self) -> usize {
        6 * self.label_width + 6 + 60 * self.pipes.len()
    }

    fn paint(&self, s: &mut Sheet, mut x: usize) {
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

#[test]
fn jet_gauge_shows_the_working_side_and_goes_away_when_cold() {
    use tango_core::{game::Game, rover::Controls, world::{Surface, World}};
    let mut game = Game::in_world(World::bench(Surface::Grass, 0., 0.).into(), Vec2::splat(1000.), 0.);
    game.outfit(&[ItemKind::PulseJet; 2]);
    let mut play = Play::new(game, true);
    assert!(!JetGauge::visible(&play));
    play.controls = Controls { jets: true, steer: 1., handbrake: true, ..Controls::IDLE };
    for _ in 0..30 { play.game.tick(&play.controls, 1./60.); }
    assert!(wanted(&play, false).is_empty() && JetGauge::visible(&play));
    let panel = JetGauge::reading(&play);
    let [left, right] = &panel.pipes[..] else { panic!() };
    assert!(left.power > right.power && left.heat > right.heat);
    let sheet = panel.draw();
    assert!(sheet.dots.contains(&AMBER) && sheet.dots.contains(&[120, 239, 203, 255]));
    play.controls = Controls::IDLE;
    for _ in 0..180 { play.game.tick(&play.controls, 1./60.); }
    assert!(!JetGauge::visible(&play));
}
