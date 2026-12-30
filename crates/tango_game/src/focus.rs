// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the camera is, where it is about to be, and what grows round it.
//!
//! The ground, the plants and the tracks are only made close to the camera.
//! On the move they keep ahead of it. A cut is different: everything has to
//! be there at once. So the camera asks `Focus::show` before it goes far.
//! Until the new place is ready it keeps the picture it has, while whatever
//! draws the surroundings works at `coming()` and calls `owe` for as long as
//! something is missing. A new part of the scenery needs only to do the same.

use bevy::math::Vec3Swizzles;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use tango_core::world::World;

/// Further than this in one frame is a cut, m.
const LEAP: f32 = 20.0;
/// A cut goes ahead after this long whatever is missing, s.
const PATIENCE: f32 = 1.5;

/// A place to look from.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Spot {
    pub eye: Vec3,
    /// Where the ground should be finest.
    pub at: Vec2,
    /// How far the eye is above the ground, m.
    pub high: f32,
    /// How much of the world the lens takes in, top to bottom, radians.
    pub fov: f32,
}

impl Spot {
    /// The ground matters most just under the lens. From higher up it is the
    /// ground looked at that counts, as nothing underfoot can be made out.
    pub fn of(world: &World, eye: Vec3, look: Vec3, fov: f32) -> Spot {
        let high = (eye.y - world.height(eye.x, eye.z).max(world.water_level(eye.x, eye.z))).max(0.0);
        Spot { eye, at: eye.xz() + (look - eye).xz().clamp_length_max(high * 1.3), high, fov }
    }
}

#[derive(Resource, Default)]
pub struct Focus {
    now: Spot,
    next: Option<Spot>,
    owed: bool,
    waited: f32,
    started: bool,
}

impl Focus {
    /// What is on screen.
    pub fn now(&self) -> Spot {
        self.now
    }

    /// What is to be on screen next: the same, unless a cut is waiting.
    pub fn coming(&self) -> Spot {
        self.next.unwrap_or(self.now)
    }

    /// The camera is holding its picture until the next place is ready.
    pub fn waiting(&self) -> bool {
        self.next.is_some()
    }

    /// What the view stands on has moved, and taken it along. However far
    /// that is it is not a cut: most of the picture has come too.
    pub fn carry(&mut self, moved: Vec3) {
        for spot in std::iter::once(&mut self.now).chain(&mut self.next) {
            spot.eye += moved;
            spot.at += moved.xz();
        }
    }

    /// Something at `coming()` is not there yet. Say so every frame.
    pub fn owe(&mut self) {
        self.owed = true;
    }

    /// Everything round the camera is there.
    pub fn settled(&self) -> bool {
        !self.owed && self.next.is_none()
    }

    /// The camera wants to be at `to`. True if it may, false to stay put.
    /// Once a frame, before anything draws the surroundings.
    pub fn show(&mut self, to: Spot, dt: f32) -> bool {
        let owed = std::mem::take(&mut self.owed);
        let near = |a: Spot| a.at.distance(to.at) < LEAP;
        let prepared = self.next.is_some_and(near) && !owed;
        if !self.started || near(self.now) || prepared || self.waited > PATIENCE {
            *self = Focus { now: to, started: true, ..default() };
            return true;
        }
        self.waited += dt;
        self.next = Some(to);
        false
    }
}

/// Which square, counted in squares from the corner of the world.
pub type At = (i32, i32);

enum Square {
    Growing(Task<Option<Mesh>>),
    /// `None` where nothing grows.
    Grown(Option<Entity>),
}

/// Something that stands in squares of ground round the camera. Squares are
/// made off the main thread, nearest first, and let go of behind.
pub struct Squares {
    /// Along one, m.
    side: f32,
    /// How far off the last of it can be seen, m.
    reach: f32,
    all: HashMap<At, Square>,
}

impl Squares {
    pub fn new(side: f32, reach: f32) -> Squares {
        Squares { side, reach, all: HashMap::default() }
    }

    fn away(&self, at: At, from: Spot) -> f32 {
        let middle = (Vec2::new(at.0 as f32, at.1 as f32) + 0.5) * self.side;
        ((from.eye.xz() - middle).abs() - self.side * 0.5).max(Vec2::ZERO).length()
    }

    /// From this high up none of it can be made out.
    fn over(&self, from: Spot) -> bool {
        from.high > self.reach * 1.5
    }

    /// Squares worth having from here, nearest first. They are asked for
    /// before they come within reach, so that nothing is seen to arrive.
    fn wanted(&self, from: Spot) -> Vec<(f32, At)> {
        if self.over(from) {
            return Vec::new();
        }
        let ahead = self.reach * 1.2;
        let square = |p: Vec2| (p / self.side).floor().as_ivec2();
        let (lo, hi) = (square(from.eye.xz() - ahead), square(from.eye.xz() + ahead));
        let mut all: Vec<(f32, At)> = (lo.y..=hi.y)
            .flat_map(|z| (lo.x..=hi.x).map(move |x| (x, z)))
            .map(|at| (self.away(at, from), at))
            .filter(|(away, _)| *away < ahead)
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all
    }

    /// One frame's gardening. `grow` makes a square's mesh, on another
    /// thread. `show` puts it in the world.
    pub fn tend(
        &mut self,
        commands: &mut Commands,
        focus: &mut Focus,
        grow: impl Fn(At) -> Option<Mesh> + Clone + Send + 'static,
        mut show: impl FnMut(&mut Commands, At, Mesh) -> Entity,
    ) {
        // A few a frame: handing over a mesh costs the frame it is done in.
        let mut room = if focus.waiting() { 12 } else { 4 };
        let mut growing = 0;
        for (at, square) in &mut self.all {
            let Square::Growing(task) = square else { continue };
            match (room > 0).then(|| check_ready(task)).flatten() {
                Some(mesh) => {
                    room -= mesh.is_some() as usize;
                    *square = Square::Grown(mesh.map(|mesh| show(commands, *at, mesh)));
                }
                None => growing += 1,
            }
        }
        let (now, coming) = (focus.now(), focus.coming());
        let mut all = std::mem::take(&mut self.all);
        all.retain(|at, square| {
            let stays = [now, coming].iter().any(|spot| !self.over(*spot) && self.away(*at, *spot) < self.reach * 1.2 + self.side * 0.5);
            // Letting go of a task calls it off.
            if let (false, Square::Grown(Some(entity))) = (stays, &square) {
                commands.entity(*entity).despawn();
            }
            stays
        });
        self.all = all;
        let pool = AsyncComputeTaskPool::get();
        let hands = pool.thread_num().max(1) * 3;
        for (away, at) in self.wanted(coming) {
            if away < self.reach && !matches!(self.all.get(&at), Some(Square::Grown(_))) {
                focus.owe();
            }
            if growing < hands && !self.all.contains_key(&at) {
                let grow = grow.clone();
                self.all.insert(at, Square::Growing(pool.spawn(async move { grow(at) })));
                growing += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(x: f32) -> Spot {
        Spot { eye: Vec3::new(x, 1.0, 0.0), at: Vec2::new(x, 0.0), high: 1.0, fov: 1.05 }
    }

    #[test]
    fn a_cut_waits_for_its_scenery_and_a_drive_does_not() {
        let mut focus = Focus::default();
        assert!(focus.show(spot(500.0), 0.02), "the first picture has nothing to hold on to");
        focus.owe();
        assert!(focus.show(spot(501.0), 0.02) && !focus.waiting(), "never held up on the move");
        assert!(!focus.show(spot(900.0), 0.02));
        assert_eq!((focus.now(), focus.coming()), (spot(501.0), spot(900.0)));
        focus.owe();
        assert!(!focus.show(spot(900.5), 0.02), "still something missing");
        assert!(focus.show(spot(901.0), 0.02) && focus.settled());
        assert_eq!(focus.now(), spot(901.0));
    }

    #[test]
    fn a_change_of_mind_starts_again_but_nobody_waits_for_ever() {
        let mut focus = Focus::default();
        focus.show(spot(0.0), 0.02);
        assert!(!focus.show(spot(900.0), 0.02));
        assert!(!focus.show(spot(1800.0), 0.02), "what is ready is ready for somewhere else");
        focus.owe();
        let mut frames = 0;
        while !focus.show(spot(1800.0), 0.02) {
            focus.owe();
            frames += 1;
            assert!(frames < 100);
        }
        assert!(frames > 60);
    }

    #[test]
    fn squares_are_asked_for_before_they_come_into_reach() {
        let world = World::new(42);
        let squares = Squares::new(8.0, 27.0);
        let from = |x: f32| Spot { eye: Vec3::new(x, 1.0, 3.0), ..spot(x) };
        let asked = squares.wanted(from(0.0));
        assert!(asked.windows(2).all(|w| w[0].0 <= w[1].0));
        for (_, at) in squares.wanted(from(5.0)).into_iter().filter(|w| w.0 < squares.reach) {
            assert!(asked.iter().any(|a| a.1 == at), "{at:?} was asked for five metres back");
        }
        // From the air nobody needs the grass, and it is the town that matters.
        let ground = Vec3::new(2600.0, world.height(2600.0, 2400.0), 2400.0);
        let up = Spot::of(&world, ground + Vec3::new(0.0, 120.0, 140.0), ground, 1.05);
        assert!(squares.wanted(up).is_empty());
        assert!(up.at.distance(ground.xz()) < 1.0);
        let low = Spot::of(&world, Vec3::new(2600.0, world.height(2600.0, 2460.0) + 1.5, 2460.0), ground, 1.05);
        assert!(low.at.distance(low.eye.xz()) < 3.0, "from the roadside it is the verge");
    }
}
