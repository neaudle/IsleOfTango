// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a load is wanted. Every place somebody is waiting for one has a mat
//! to set it down on and a cane beside it with a flag: up while the load is
//! still to come, down as soon as it is there. Whoever it is for need not be
//! in. What is on the mat has been delivered, and they find it.
//!
//! Regular loads (`runs.rs`), errands and bridge timber all answer here, so
//! the map, the flags and Chompy agree on where a thing is going.

use crate::board::{Job, bare};
use crate::game::Game;
use crate::icon::Icon;
use crate::inspect::{Card, cap, who};
use crate::people::Stage;
use crate::world::{Look, Obstacle, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// This near the middle of its mat a load is on it, m, and this much above
/// or below.
pub const MAT: f32 = 0.9;
const LEVEL: f32 = 0.5;
/// How high the flag flies over the foot of its cane, m.
pub const TALL: f32 = 1.9;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    /// Nobody is waiting for anything here just now.
    Nothing,
    /// It is still to come.
    Out,
    /// The rover has it.
    Coming,
    /// It is on the mat.
    There,
}

/// One place a load goes.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub job: Job,
    pub item: usize,
    pub who: usize,
    /// The middle of the mat, on whatever that lies on.
    pub at: Vec3,
    pub stand: Vec2,
    /// Half of how much room the load takes on it.
    pub half: Vec3,
    pub icon: Icon,
    pub what: &'static str,
    pub place: &'static str,
}

impl Drop {
    /// The crate it is set down on, if it does not go on the ground.
    pub fn table<'a>(&self, world: &'a World) -> Option<&'a Obstacle> {
        world.obstacles_near(self.at.x, self.at.z).find(|o| {
            let q = o.to_local(self.at).abs();
            o.look == Look::Crate && q.x < o.half.x && q.z < o.half.z
        })
    }

    /// Where the cane is stuck in the ground: to one side, clear of whatever
    /// stands about, of the mats next to it and of whoever comes for the load.
    pub fn cane(&self, game: &Game) -> Vec3 {
        let world = &game.world;
        let mid = self.at.xz();
        let aside = (mid - self.stand).normalize_or(Vec2::X).perp();
        let mats: Vec<_> = game.drops().iter().filter(|d| d.job != self.job).map(|d| (d.at.xz(), d.half.x.max(d.half.z) + 0.3)).collect();
        let clear = |p: &Vec2| crate::island::clear_of_things(world, *p, 0.07) && p.distance(self.stand) > 0.45 && mats.iter().all(|(m, r)| p.distance(*m) > *r);
        let ways = [0.0, std::f32::consts::PI, 0.7, -0.7, 2.4, -2.4].map(|a| Vec2::from_angle(a).rotate(aside));
        let far = self.half.x.max(self.half.z) + 0.25;
        let p = (0..5).flat_map(|k| ways.map(|w| mid + w * (far + k as f32 * 0.15))).find(clear).unwrap_or(mid + aside * far);
        Vec3::new(p.x, world.height(p.x, p.y), p.y)
    }

    fn on_mat(&self, p: Vec3) -> bool {
        p.xz().distance(self.at.xz()) < MAT && (p.y - self.half.y - self.at.y).abs() < LEVEL
    }
}

impl Game {
    /// Every place on the islands with a mat of its own, wanted now or not.
    /// Always the same ones in the same order.
    pub fn drops(&self) -> Vec<Drop> {
        let runs = self.runs.all.iter().enumerate().map(|(k, r)| {
            let half = self.items[r.item].half;
            Drop { job: Job::Run(k), item: r.item, who: r.route.to, at: r.route.into.at - Vec3::Y * half.y, stand: r.route.into.stand, half, icon: r.route.icons[1], what: r.route.load, place: r.route.drop }
        });
        let errands = self.errands.iter().enumerate().filter(|(_, e)| !e.find).map(|(k, e)| {
            let half = self.items[e.item].half;
            Drop { job: Job::Errand(k), item: e.item, who: e.who, at: e.bench - Vec3::Y * half.y, stand: e.stand, half, icon: Icon::Parcel, what: bare(e.what), place: e.place }
        });
        runs.chain(errands).collect()
    }

    /// How things stand at one of them.
    pub fn want(&self, d: &Drop) -> Want {
        let wanted = match d.job {
            Job::Run(k) => self.runs.all[k].packed,
            Job::Errand(k) => {
                let e = &self.errands[k];
                e.stage == Stage::Waiting && e.delivered.is_none() && (e.known || e.sign.is_some())
            }
            Job::Timber(..) => false,
        };
        let it = &self.items[d.item];
        // Whoever it is for has it in their hands: it got here.
        let taken = self.people.get(d.who).is_some_and(|p| p.carrying == Some(d.item));
        match () {
            _ if !wanted || taken => Want::Nothing,
            _ if self.aboard(d.item) => Want::Coming,
            _ if d.on_mat(it.pos) && !it.carried => Want::There,
            _ => Want::Out,
        }
    }

    /// Where a thing is wanted right now, who by, and the middle of the spot.
    /// Everything that has to say where a load goes asks here.
    pub fn wanted_at(&self, item: usize) -> Option<(usize, &'static str, Vec3)> {
        if let Some((w, _)) = self.works.wants(self.items[item].tag) {
            let pile = self.works.all[w].site().pile;
            return Some((self.road_mender()?, "bridge timber", Vec3::new(pile.x, self.world.height(pile.x, pile.y), pile.y)));
        }
        self.drops().into_iter().find(|d| d.item == item && self.want(d) != Want::Nothing).map(|d| (d.who, d.what, d.at))
    }
}

/// What there is to say about a flag.
pub(crate) fn card(game: &Game, job: Job, card: &mut Card) {
    let Some(d) = game.drops().into_iter().find(|d| d.job == job) else { return };
    card.title = format!("A flag for {}", d.what);
    card.kind = format!("For {}, {}", game.people[d.who].name, d.place);
    card.now.push(match game.want(&d) {
        Want::Out => "Up. It is still to come.".into(),
        Want::Coming => "Up, and you have it aboard.".into(),
        Want::There => format!("Down. It is on the mat for {}.", who(game, d.who)),
        Want::Nothing => "Down. Nothing is wanted here just now.".into(),
    });
    card.about.push(format!("{} goes on the mat. Set it there and drive on if nobody is about: they will find it. If they are, they will come and take it off your rack.", cap(d.what)));
}
