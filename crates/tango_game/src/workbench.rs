// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Working on the rover by hand while the spanners are out: point at a part
//! on it or lying near it, pick it up, and put it down in any place it
//! fits, or on the ground. The list beside it does the same with keys.
//! What may go where is the game's business (`tango_core::game::bench`).

use crate::{CamMode, Play};
use bevy::prelude::*;
use tango_core::kit::{Fitting, Spot};
use tango_core::rover::RoverSpec;
use tango_core::setup::Dial;

/// The chase camera's lens, which the bench is always seen through.
const FOV: f32 = 1.05;

#[derive(Default)]
pub struct Hand {
    /// The pointer, in screen heights from the centre, down positive.
    pub cursor: Vec2,
    /// The pointer was the last thing used, not the list.
    pub pointing: bool,
    /// The part that has been picked up.
    pub part: Option<usize>,
}

/// A part where it is, or a place the part in hand could go.
#[derive(Clone, Copy)]
pub struct Mark {
    pub item: usize,
    pub spot: Spot,
    pub centre: Vec3,
    pub rot: Quat,
    pub half: Vec3,
}

impl Mark {
    pub fn corners(&self) -> [Vec3; 8] {
        std::array::from_fn(|i| {
            let s = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
            self.centre + self.rot * (self.half * Vec3::new(s(1), s(2), s(4)))
        })
    }
}

/// Where a point in the world is on the screen, in screen heights from its
/// centre, and how far off it is.
pub fn project((eye, forward): (Vec3, Vec3), p: Vec3) -> Option<(Vec2, f32)> {
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(forward);
    let d = p - eye;
    let depth = d.dot(forward);
    (depth > 0.05).then(|| (Vec2::new(d.dot(right), -d.dot(up)) / (depth * 2.0 * (FOV * 0.5).tan()), depth))
}

impl Play {
    /// The settings, then the parts within reach.
    pub fn bench_rows(&self) -> usize {
        Dial::ALL.len() + self.game.bench_parts().len()
    }

    /// The part the list is on, if it is on one.
    pub fn bench_part(&self) -> Option<usize> {
        self.game.bench_parts().get(self.bench?.checked_sub(Dial::ALL.len())?).copied()
    }

    /// Move down the list, or up it.
    pub fn bench_step(&mut self, by: i32) {
        if let Some(row) = self.bench {
            self.bench = Some((row as i32 + by).rem_euclid(self.bench_rows() as i32) as usize);
            (self.hand.pointing, self.hand.part) = (false, None);
        }
    }

    /// Take the spanners off the post, or hang them back.
    pub fn toggle_bench(&mut self) {
        if self.bench.is_some() {
            self.hang_up();
        } else if self.game.at_post() {
            self.assist = None;
            self.mouse_arm = false;
            self.reach = None;
            self.driver = None;
            self.held = Default::default();
            // Stand off to one side, where both ends of the machine show.
            if self.cam == CamMode::Mount {
                self.cam = CamMode::Chase;
            }
            self.chase.stand_back();
            self.hand = Hand::default();
            self.bench = Some(0);
        } else {
            self.say("NO SPANNERS HERE  park beside a charging post");
        }
    }

    pub fn hang_up(&mut self) {
        if self.bench.take().is_some() {
            self.hand = Hand::default();
            self.chase.back_to_driving();
        }
    }

    /// Turn the setting the list is on by a hole, or move its part along to
    /// the next place it goes. Says whether anything moved.
    pub fn bench_turn(&mut self, by: i8) -> bool {
        self.hand.pointing = false;
        let Some(row) = self.bench else { return false };
        if let Some(dial) = Dial::ALL.get(row) {
            return self.game.turn_dial(*dial, by);
        }
        let Some(i) = self.bench_part() else { return false };
        self.hand.part = None;
        let spots = spots(&self.game, i);
        let at = spots.iter().position(|s| *s == self.game.spot_of(i)).unwrap_or(0) as i32;
        let to = (at + by as i32).clamp(0, spots.len() as i32 - 1);
        to != at && self.bench_put(i, spots[to as usize])
    }

    /// On to the next place its part goes, and round to the ground again.
    pub fn bench_cycle(&mut self) {
        self.hand.pointing = false;
        if let Some(i) = self.bench_part() {
            let spots = spots(&self.game, i);
            let at = spots.iter().position(|s| *s == self.game.spot_of(i)).unwrap_or(0);
            self.bench_put(i, spots[(at + 1) % spots.len()]);
        }
    }

    /// Put a part somewhere, or say what is in the way.
    pub fn bench_put(&mut self, i: usize, spot: Spot) -> bool {
        self.hand.part = None;
        match self.game.bench_put(i, spot) {
            Ok(()) => true,
            Err(why) => {
                self.say(why);
                false
            }
        }
    }

    /// What there is to point at: every part where it is, or with one in
    /// hand, everywhere on the rover that one goes.
    pub fn bench_marks(&self) -> Vec<Mark> {
        let game = &self.game;
        let (at, rot) = game.shown_rover();
        let on_rover = |item: usize, fitting: Fitting, spot: Spot, spec: &RoverSpec| {
            let (centre, half) = fitting.room(spec);
            Mark { item, spot, centre: at + rot * centre, rot, half }
        };
        let fitting = |i: usize| Fitting::of(game.items[i].kind);
        if let Some(i) = self.hand.part {
            let Some(f) = fitting(i) else { return Vec::new() };
            return f
                .spots()
                .iter()
                .filter(|s| **s != Spot::Ground)
                .map(|&spot| {
                    let mut spec = game.rover.spec.clone();
                    spec.layout = spec.layout.with(f, spot);
                    spec.winch |= f == Fitting::Winch;
                    spec.axle |= f == Fitting::Axle;
                    let mut mark = on_rover(i, f, spot, &spec);
                    // Offer one target over each hub for the two rack settings.
                    if f == Fitting::Axle {
                        mark.half.x *= 0.5;
                        mark.centre += rot * Vec3::X * if spot == Spot::Steer { mark.half.x } else { -mark.half.x };
                    }
                    mark
                })
                .collect();
        }
        game.bench_parts()
            .into_iter()
            .filter_map(|i| {
                let it = &game.items[i];
                Some(match game.spot_of(i) {
                    Spot::Ground => Mark { item: i, spot: Spot::Ground, centre: it.pos, rot: it.rot, half: it.half },
                    spot => on_rover(i, fitting(i)?, spot, &game.rover.spec),
                })
            })
            .collect()
    }

    /// The mark under the pointer: the one it is most nearly in the middle of.
    pub fn bench_over(&self) -> Option<Mark> {
        self.bench_marks()
            .into_iter()
            .filter_map(|m| {
                let (p, depth) = project(self.view, m.centre)?;
                let size = (m.half.length() * 0.75 / (depth * 2.0 * (FOV * 0.5).tan())).max(0.02) + 0.012;
                Some((p.distance(self.hand.cursor) / size, m))
            })
            .filter(|(off, _)| *off < 1.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, m)| m)
    }

    /// Pick up the part under the pointer, or put down the one in hand: in
    /// the place pointed at, or on the ground.
    pub fn bench_click(&mut self) {
        self.hand.pointing = true;
        let over = self.bench_over();
        if let Some(i) = self.hand.part.take() {
            self.bench_put(i, over.map_or(Spot::Ground, |m| m.spot));
        } else if let Some(m) = over {
            self.hand.part = Some(m.item);
            self.bench = self.game.bench_parts().iter().position(|i| *i == m.item).map(|k| Dial::ALL.len() + k).or(self.bench);
        }
    }
}

fn spots(game: &tango_core::game::Game, i: usize) -> &'static [Spot] {
    Fitting::of(game.items[i].kind).map_or(&[], Fitting::spots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::kit::End;
    use tango_core::rover::Controls;

    /// Spanners out in the depot yard, seen from above and to one side.
    fn bench() -> Play {
        let mut play = Play::fresh(42);
        for _ in 0..90 {
            play.game.tick(&Controls::default(), 1.0 / 60.0);
        }
        play.toggle_bench();
        assert!(play.bench.is_some());
        let r = &play.game.rover;
        let eye = r.pos + r.rot * Vec3::new(1.6, 1.4, 0.0);
        play.view = (eye, (r.pos - eye).normalize());
        play
    }

    fn point_at(play: &mut Play, tag: &str, spot: Spot) {
        let mark = play.bench_marks().into_iter().find(|m| play.game.items[m.item].tag == tag && m.spot == spot).expect("it is there to point at");
        play.hand.cursor = project(play.view, mark.centre).unwrap().0;
    }

    #[test]
    fn a_part_is_picked_up_and_put_down_with_the_pointer() {
        let mut play = bench();
        point_at(&mut play, "kit-crane", Spot::Nose);
        play.bench_click();
        assert!(play.hand.part.is_some());
        point_at(&mut play, "kit-crane", Spot::Tail);
        play.bench_click();
        assert_eq!((play.game.kit.layout.crane, play.hand.part), (Some(End::Tail), None));
        // Picked up again and put down on nothing: it goes on the ground.
        point_at(&mut play, "kit-crane", Spot::Tail);
        play.bench_click();
        play.hand.cursor = Vec2::new(0.7, 0.45);
        play.bench_click();
        assert_eq!(play.game.kit.layout.crane, None);
    }

    #[test]
    fn the_axle_can_be_unlocked_by_hand_and_pinned_from_the_list() {
        let mut play = bench();
        play.game.fit(Fitting::Axle);
        point_at(&mut play, "kit-axle", Spot::On);
        play.bench_click();
        let axle = play.hand.part.unwrap();
        point_at(&mut play, "kit-axle", Spot::Steer);
        play.bench_click();
        assert_eq!(play.game.spot_of(axle), Spot::Steer);
        assert!(play.bench_turn(-1));
        assert_eq!(play.game.spot_of(axle), Spot::On);
        play.bench_cycle();
        play.toggle_bench();
        let input = Controls { throttle: -0.3, steer: -1.0, ..Default::default() };
        for _ in 0..45 {
            play.game.tick(&input, 1.0 / 60.0);
        }
        let wheels = &play.game.rover.wheels;
        assert!(wheels[0].steer < -0.3 && wheels[2].steer == 0.0 && wheels[4].steer > 0.2);
    }

    #[test]
    fn the_list_moves_parts_as_well_as_settings() {
        let mut play = bench();
        assert!(play.bench_turn(1) && play.game.setup.ride == 1);
        for _ in 0..Dial::ALL.len() {
            play.bench_step(1);
        }
        let crane = play.bench_part().unwrap();
        assert_eq!(play.game.items[crane].tag, "kit-crane");
        assert!(!play.bench_turn(1), "it stops at the last place");
        assert!(play.bench_turn(-1) && play.game.spot_of(crane) == Spot::Tail);
        assert!(play.bench_turn(1) && play.game.spot_of(crane) == Spot::Nose);
        play.bench_cycle();
        assert_eq!(play.game.spot_of(crane), Spot::Ground);
        // Up from the top is the bottom of the list.
        play.bench = Some(0);
        play.bench_step(-1);
        assert_eq!(play.bench, Some(play.bench_rows() - 1));
    }
}
