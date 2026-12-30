// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The way to the flag on the map. The driver puts one flag down and the
//! roads from here to there are looked up once. Chompy keeps an eye on the
//! road a little way ahead (`chomp.rs`), the map draws the rest of it, and the
//! readout under the rover says how much is left. A rover that leaves the way
//! for a while is given a new one from wherever it has got to.

use bevy::math::{Vec2, Vec3Swizzles};
use tango_core::game::Game;
use tango_core::island::{EAST_SLIP, WEST_SLIP};
use tango_core::world::{WORLD_W, World};

/// How far apart the heights along the way are taken, m.
pub const STRIDE: f32 = 10.0;
/// This close to a flag in the open is there, m. A named place has its own reach.
const THERE: f32 = 12.0;
/// Further off the way than this, for this long, and it is the wrong way: m, s.
const ASTRAY: f32 = 30.0;
const PATIENCE: f32 = 2.5;

#[derive(Clone, Debug)]
pub struct Way {
    pub flag: Vec2,
    /// From where the rover was to the flag. The first and last legs are
    /// across country, and with only two points all of it is.
    pub road: Vec<Vec2>,
    /// How high the ground is every `STRIDE` along it.
    pub heights: Vec<f32>,
    pub climb: f32,
    /// The steepest stretch either way, rise over run.
    pub steep: f32,
    /// The flag is over the Narrows, and this goes as far as the boat.
    pub ferry: bool,
    there: f32,
    /// Which leg the rover is on, and how far along it.
    leg: usize,
    along: f32,
    astray: f32,
}

fn west(p: Vec2) -> bool {
    p.x < WORLD_W * 0.5
}

fn length(road: &[Vec2]) -> f32 {
    road.windows(2).map(|w| w[0].distance(w[1])).sum()
}

impl Way {
    pub fn to(world: &World, from: Vec2, flag: Vec2) -> Way {
        // Nobody drives across the Narrows.
        let slip = if west(from) { WEST_SLIP } else { EAST_SLIP };
        let boat = world.place_named(slip).filter(|_| west(from) != west(flag)).map(|i| world.places[i].pos);
        let to = boat.unwrap_or(flag);
        let mut road = world.route(from, to);
        road.insert(0, from);
        // The nearest bit of road may be a step back, or a step too far.
        while road.len() > 3 && from.distance(road[2]) < road[1].distance(road[2]) {
            road.remove(1);
        }
        while road.len() > 3 && to.distance(road[road.len() - 3]) < road[road.len() - 2].distance(road[road.len() - 3]) {
            road.remove(road.len() - 2);
        }
        // No use going to look for a road that is no nearer than the flag.
        if road.len() < 4 || from.distance(to) < 40.0 || from.distance(to) < from.distance(road[1]) + to.distance(road[road.len() - 2]) {
            road = vec![from, to];
        }
        let (mut heights, mut next) = (Vec::new(), 0.0);
        for w in road.windows(2) {
            let len = w[0].distance(w[1]);
            while next < len {
                let p = w[0].lerp(w[1], next / len);
                heights.push(world.survey(p.x, p.y).height);
                next += STRIDE;
            }
            next -= len;
        }
        let there = world.places.iter().find(|p| p.pos.distance(flag) < 1.0).map_or(THERE, |p| p.radius.clamp(THERE, 30.0));
        Way {
            flag,
            climb: heights.windows(2).map(|w| (w[1] - w[0]).max(0.0)).sum(),
            steep: heights.windows(3).map(|w| (w[2] - w[0]).abs() / (2.0 * STRIDE)).fold(0.0, f32::max),
            ferry: boat.is_some(),
            road,
            heights,
            there,
            leg: 0,
            along: 0.0,
            astray: 0.0,
        }
    }

    /// Follow the rover along. True once it is there.
    pub fn step(&mut self, game: &Game, dt: f32) -> bool {
        let at = game.rover.pos.xz();
        if at.distance(self.flag) < self.there {
            return true;
        }
        // Aboard the boat there is nowhere to turn off.
        if game.on_ferry() {
            return false;
        }
        // Only the legs close by: a road up a hill comes back past itself.
        let near = self.leg.saturating_sub(12)..(self.leg + 40).min(self.road.len() - 1);
        let on = near.map(|k| {
            let (a, b) = (self.road[k], self.road[k + 1]);
            let run = b - a;
            let along = ((at - a).dot(run) / run.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (k, along * run.length(), at.distance(a + run * along))
        });
        let Some((leg, along, off)) = on.min_by(|a, b| a.2.total_cmp(&b.2)) else { return false };
        (self.leg, self.along) = (leg, along);
        self.astray = if off > ASTRAY { self.astray + dt } else { 0.0 };
        let landed = self.ferry && west(at) == west(self.flag);
        if landed || self.astray > PATIENCE {
            *self = Way::to(&game.world, at, self.flag);
        }
        false
    }

    /// The point on it this much further on.
    pub fn ahead(&self, far: f32) -> Vec2 {
        let mut left = far + self.along;
        for w in self.road[self.leg..].windows(2) {
            let len = w[0].distance(w[1]);
            if left < len {
                return w[0].lerp(w[1], left / len);
            }
            left -= len;
        }
        // Over the water, or where the road gives out.
        self.flag
    }

    /// How much of it is still to come, m.
    pub fn left(&self) -> f32 {
        (length(&self.road[self.leg..]) - self.along).max(0.0)
    }

    /// The legs still to come: the ones by road, then the ones that are not.
    pub fn legs(&self) -> (&[Vec2], Vec<[Vec2; 2]>) {
        let n = self.road.len();
        if n < 4 {
            return (&[], vec![[self.road[0], self.road[n - 1]]]);
        }
        let mut rough = vec![[self.road[n - 2], self.road[n - 1]]];
        if self.leg == 0 {
            rough.push([self.road[0], self.road[1]]);
        }
        if self.ferry {
            rough.push([self.road[n - 1], self.flag]);
        }
        (&self.road[self.leg.clamp(1, n - 2)..n - 1], rough)
    }

    pub fn words(&self) -> String {
        let mut word = format!("{} to go, {:.0} m of climbing", self.distance(), (self.climb / 5.0).round() * 5.0);
        if self.steep > 0.05 {
            word += &format!(", 1 in {:.0} at worst", (1.0 / self.steep).max(1.0));
        }
        if self.ferry {
            word += ", then the ferry";
        }
        word
    }

    pub fn distance(&self) -> String {
        let left = self.left();
        if left < 950.0 { format!("{:.0} m", (left / 10.0).round() * 10.0) } else { format!("{:.1} km", left / 1000.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(game: &Game, name: &str) -> Vec2 {
        game.world.places[game.world.place_named(name).unwrap()].pos
    }

    #[test]
    fn the_road_up_to_the_saddle_is_followed_and_found_again() {
        let mut game = Game::new(42);
        let saddle = place(&game, "Windy Saddle");
        let mut way = Way::to(&game.world, game.rover.pos.xz(), saddle);
        let rise = game.world.survey(saddle.x, saddle.y).height - way.heights[0];
        assert!(way.climb >= rise - 5.0 && way.climb < rise * 2.0, "{} for a rise of {rise}", way.climb);
        assert!(way.left() > 800.0 && way.steep > 0.05 && !way.ferry);
        // Along the road: always a little further on, and less and less left.
        let (road, mut last) = (way.road.clone(), way.left());
        for p in road.iter().skip(4).step_by(9).take_while(|p| p.distance(saddle) > 40.0) {
            game.place_rover(*p, 0.0);
            assert!(!way.step(&game, 0.1));
            assert!(way.left() < last, "{} after {last}", way.left());
            last = way.left();
            assert!((3.0..30.0).contains(&way.ahead(18.0).distance(*p)), "{} from {p}", way.ahead(18.0));
        }
        // Set down somewhere else altogether, it is another way after a moment.
        game.place_rover(place(&game, "Lantern Point"), 0.0);
        for _ in 0..30 { assert!(!way.step(&game, 0.1)); }
        assert!(way.road[0].distance(game.rover.pos.xz()) < 1.0 && way.left() > last);
        game.place_rover(saddle, 0.0);
        assert!(way.step(&game, 0.1), "it is there");
    }

    #[test]
    fn across_the_narrows_it_goes_by_way_of_the_boat() {
        let mut game = Game::new(42);
        let fold = place(&game, "Ramsfold");
        let mut way = Way::to(&game.world, game.rover.pos.xz(), fold);
        assert!(way.ferry && way.road.last().unwrap().distance(place(&game, WEST_SLIP)) < 1.0);
        game.place_rover(place(&game, EAST_SLIP), 0.0);
        assert!(!way.step(&game, 0.1));
        assert!(!way.ferry && way.road.last().unwrap().distance(fold) < 1.0);
        // Round the corner there is no road worth looking for.
        let near = game.rover.pos.xz() + Vec2::new(15.0, 6.0);
        assert_eq!(Way::to(&game.world, game.rover.pos.xz(), near).road.len(), 2);
    }
}
