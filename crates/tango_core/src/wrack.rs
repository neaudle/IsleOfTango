// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A gale, as far as anybody down on the ground is concerned: how it leans on the
//! rover, and what the sea has left on the beaches when it is over.
//!
//! When there is one is in `weather.rs`. While it blows it pushes on whatever side
//! of the rover it finds, hardest in the gusts, and a house or a bank upwind keeps
//! most of it off. When it has gone down there are boards and glass floats along
//! the tideline ([`Game::wash_up`]), on shores that lay open to it.
//!
//! People hang a float up by the door, one to a house. One left near a door is
//! hung up there, whoever brought it, and in the first dry light after a gale
//! whoever lives by the shore goes down to look. What nobody has picked up by the
//! next gale goes out with it, and may come in somewhere else.

use crate::cargo::{ADRIFT, Item, ItemKind};
use crate::errand::{Errand, Errands};
use crate::game::Game;
use crate::hearing::hidden;
use crate::homes;
use crate::island::clear_of_things;
use crate::pasts::Hand;
use crate::people::Put;
use crate::rover::STEP;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::ops::Range;

/// What one m/s of wind comes to on the side of a rover, N, going up as its square.
const SAIL: f32 = 0.13;
/// How far over its middle that is, m.
const OVER: f32 = 0.09;
/// How much of the wind there always is, and how much more in a gust.
const STEADY: f32 = 0.5;
const GUSTS: f32 = 0.8;
/// How far upwind something keeps it off, m, and how much gets round.
const LEE: f32 = 9.0;
const ROUND: f32 = 0.2;
/// How quickly it is on the rover from out of a lee, 1/s.
const COMES: f32 = 5.0;

/// How many come in with each gale.
const FLOATS: usize = 6;
const BOARDS: usize = 4;
/// How far over high water it lies, m, how steep it can be there, and how far
/// out from it there has to be open sea on the side the wind came from, m.
const TIDELINE: Range<f32> = 0.15..0.9;
const FLAT: f32 = 0.16;
const OFFING: f32 = 45.0;
/// Not in a heap, m.
const APART: f32 = 14.0;
/// Every other one is this near the village, m. The rest are anywhere.
const NEAR: f32 = 1000.0;
/// The sea does not take a thing back from under the driver's nose, m.
const WATCHED: f32 = 60.0;
/// Lower than this over high water it can, m.
const REACHES: f32 = 1.6;

/// One this near a door has been brought to it, m.
const HERE: f32 = 8.0;
/// How far anybody goes along the shore for one, m, for how long after a gale,
/// island seconds, and how many of them do.
const STROLL: f32 = 230.0;
const FRESH: f64 = 20.0 * 3600.0;
const COMBERS: u32 = 2;
/// Minutes of the day when they do, and the rain they do it in.
const DAYTIME: Range<f32> = 330.0..1260.0;
const DRY: f32 = 0.12;

/// Where the hook is: along the front wall from the middle of the door, and over the floor, m.
const HOOK: Vec2 = Vec2::new(-0.78, 1.72);

const TAGS: [&str; 24] = [
    "float-0", "float-1", "float-2", "float-3", "float-4", "float-5", "float-6", "float-7", "float-8", "float-9", "float-10", "float-11",
    "float-12", "float-13", "float-14", "float-15", "float-16", "float-17", "float-18", "float-19", "float-20", "float-21", "float-22", "float-23",
];
const DRIFT: [&str; 8] = ["drift-0", "drift-1", "drift-2", "drift-3", "drift-4", "drift-5", "drift-6", "drift-7"];

/// Everything that has yet to come in, for the island's stock.
pub(crate) fn at_sea() -> impl Iterator<Item = Item> {
    let floats = TAGS.into_iter().map(|tag| (ItemKind::GlassFloat, tag));
    floats.chain(DRIFT.into_iter().map(|tag| (ItemKind::Plank, tag))).map(|(kind, tag)| {
        let mut it = Item::at(kind, ADRIFT, Quat::IDENTITY).tagged(tag);
        (it.carried, it.asleep) = (true, true);
        it
    })
}

/// Whether the sea can have this back.
fn of_the_sea(it: &Item) -> bool {
    it.kind == ItemKind::GlassFloat || DRIFT.contains(&it.tag.as_ref())
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Wrack {
    /// The last gale that has left anything.
    served: i64,
    /// How many have been down to look since.
    combed: u32,
    /// Who is seeing to which.
    errands: Errands,
    /// How much of the wind gets to the rover, 0..1, and how much there is to get to it.
    open: f32,
    clear: f32,
    /// What hangs by which house.
    hung: Vec<(usize, usize)>,
}

impl Wrack {
    pub fn busy(&self, who: usize) -> bool {
        self.errands.busy(who)
    }

    /// Whether this hangs by a door.
    pub fn has(&self, item: usize) -> bool {
        self.hung.iter().any(|h| h.1 == item)
    }

    /// Each house with a float by the door, and which that is.
    pub fn hung(&self) -> &[(usize, usize)] {
        &self.hung
    }

    /// Since the game changed. What hangs where is seen again from where things are.
    pub(crate) fn follow(&mut self, was: Wrack) {
        (self.served, self.combed) = (was.served, was.combed);
    }
}

impl Game {
    /// Before the rover moves: what the wind has to say about it.
    pub(crate) fn lean_on_it(&mut self) {
        let gale = self.weather.gale(self.clock);
        if gale <= 0.0 {
            return;
        }
        let at = self.rover.pos;
        let to = self.wrack.clear;
        self.wrack.open += (to - self.wrack.open) * (1.0 - (-COMES * STEP).exp());
        // It comes on from nothing with the gale. On other days nobody notices it.
        let open = self.wrack.open * gale.sqrt();
        let blows = self.weather.wind(self.clock) * (STEADY + GUSTS * self.weather.gust(self.clock, at.xz()));
        let lean = |vel: Vec3| {
            let air = blows * open - vel.xz() * gale;
            (air * air.length() * SAIL).extend(0.0).xzy()
        };
        let push = lean(self.rover.vel);
        self.rover.shove(at + Vec3::Y * OVER, push);
        if let Some(t) = self.trailer.as_mut().filter(|t| t.hitched) {
            let (push, high) = (lean(t.body.vel), t.body.pos + Vec3::Y * OVER);
            t.body.shove(high, push);
        }
    }

    /// Whether anything stands between the rover and the wind.
    fn feel_for_a_lee(&mut self) {
        let at = self.rover.pos + Vec3::Y * 0.25;
        let from = self.weather.wind(self.clock).normalize_or(Vec2::X);
        let upwind = at - Vec3::new(from.x, -0.12, from.y) * LEE;
        self.wrack.clear = if self.world.hall_at(at.xz()).is_some() {
            0.0
        } else if hidden(&self.world, upwind, at) {
            ROUND
        } else {
            1.0
        };
    }

    /// Where a float goes at this house, and where to stand to hang it.
    fn hook(&self, house: usize) -> Put {
        let ob = &self.world.obstacles[house];
        let half = ItemKind::GlassFloat.build().0;
        let at = homes::out(ob, Vec2::new(HOOK.x, ob.half.z + half.z + 0.09), HOOK.y);
        Put { at, stand: homes::doorstep(ob), lie: Quat::from_rotation_y(ob.yaw), fix: 0.0 }
    }

    /// Whether this is a float where one hangs.
    pub(crate) fn hooks_up(&self, kind: ItemKind, at: Vec3) -> bool {
        kind == ItemKind::GlassFloat && self.supper.kitchens.iter().any(|k| self.hook(k.house).at.distance(at) < 0.01)
    }

    /// The nearest hook with nothing on it, no further from here than this.
    pub(crate) fn bare_hook(&self, near: Vec2, far: f32) -> Option<Vec3> {
        self.bare_house(near, far).map(|house| self.hook(house).at)
    }

    fn bare_house(&self, near: Vec2, far: f32) -> Option<usize> {
        let bare = |house: usize| {
            let hook = self.hook(house);
            !self.wrack.hung.iter().any(|h| h.0 == house) && !self.wrack.errands.all.iter().any(|e| e.to == hook)
        };
        let doors = self.supper.kitchens.iter().map(|k| (k.door.distance(near), k.house)).filter(|d| d.0 < far && bare(d.1));
        doors.min_by(|a, b| a.0.total_cmp(&b.0)).map(|d| d.1)
    }

    /// Ten times a second.
    pub(crate) fn step_wrack(&mut self, minute: f32, dt: f32) {
        if self.weather.gale(self.clock) > 0.0 {
            self.feel_for_a_lee();
        }
        let last = self.weather.gale_last(self.clock);
        if let Some(gale) = last.filter(|g| g.n > self.wrack.served) {
            (self.wrack.served, self.wrack.combed) = (gale.n, 0);
            let way = self.weather.wind((gale.from + gale.to) * 0.5).normalize_or(Vec2::X);
            self.wash_up(gale.n, way);
        }
        let since = last.map_or(f64::MAX, |g| self.clock - g.to);
        self.mind_floats(since < FRESH && DAYTIME.contains(&minute), dt);
        self.chores.extend(self.wrack.errands.all.iter().map(Errand::chore));
    }

    /// What is on a hook with nobody's hands on it any more is up. This comes before
    /// `step_works` picks out what was let go of half way.
    pub(crate) fn see_what_hangs(&mut self) {
        let up = |i: &usize| {
            let it = &self.items[*i];
            it.kind == ItemKind::GlassFloat && it.carried && it.pos != ADRIFT
        };
        let floats: Vec<usize> = (0..self.items.len()).filter(up).collect();
        self.wrack.hung.retain(|h| floats.contains(&h.1));
        for i in floats {
            if self.wrack.has(i) || self.people.iter().any(|p| p.carrying == Some(i)) {
                continue;
            }
            let at = self.items[i].pos;
            let house = self.supper.kitchens.iter().map(|k| k.house).find(|&h| self.hook(h).at.distance(at) < 0.01);
            let Some(house) = house else { continue };
            self.wrack.hung.push((house, i));
            // It is nobody's news when an old island is opened.
            if let Some(who) = self.wrack.errands.all.iter().find(|e| e.item == i).map(|e| e.who) {
                self.wrack.errands.all.retain(|e| e.item != i);
                self.taken_in(i, house, Hand::Person(who));
            }
        }
    }

    /// Whoever has had one brought to the door, and whoever is down on the shore for one.
    fn mind_floats(&mut self, combing: bool, dt: f32) {
        let mut errands = std::mem::take(&mut self.wrack.errands);
        let still = self.rover.vel.length() < 0.3;
        errands.keep(&self.people, &self.items, dt, |e| {
            self.aboard(e.item) && !(still && self.items[e.item].pos.xz().distance(e.to.stand) < HERE)
        });
        self.wrack.errands = errands;
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.kind != ItemKind::GlassFloat || it.carried || it.vel.length() > 0.35 || self.wrack.errands.spoken(i) {
                continue;
            }
            let (at, aboard) = (it.pos.xz(), self.aboard(i));
            if aboard && !still {
                continue;
            }
            let brought = self.bare_house(at, HERE);
            let strolls = combing && !aboard && self.wrack.combed < COMBERS && self.sky_at(at).rain <= DRY;
            let house = brought.or_else(|| self.bare_house(at, STROLL).filter(|_| strolls));
            let Some(house) = house else { continue };
            if let Some(who) = self.spare_hands(&self.wrack.errands, house, |p| !p.sheltering) {
                let put = self.hook(house);
                self.wrack.errands.all.push(Errand::new(who, i, put));
                self.wrack.combed += brought.is_none() as u32;
            }
        }
    }

    /// The sea has back what nobody wanted, and leaves something else. `way` is where the wind was going.
    pub fn wash_up(&mut self, n: i64, way: Vec2) {
        for i in 0..self.items.len() {
            let it = &self.items[i];
            let low = it.pos.y < REACHES && it.pos.distance(self.rover.pos) > WATCHED;
            if of_the_sea(it) && !it.carried && low && !self.aboard(i) && !self.on_trailer(i) && !self.wrack.errands.spoken(i) {
                self.items[i].stand(ADRIFT, Quat::IDENTITY);
                (self.items[i].carried, self.items[i].asleep, self.items[i].favour) = (true, true, 0.0);
            }
        }
        let out = |kind: ItemKind, most: usize| {
            let sea = |i: &usize| {
                let it = &self.items[*i];
                it.kind == kind && of_the_sea(it) && it.carried && it.pos == ADRIFT
            };
            (0..self.items.len()).filter(sea).take(most).collect::<Vec<_>>()
        };
        let mut left = out(ItemKind::GlassFloat, FLOATS);
        left.extend(out(ItemKind::Plank, BOARDS));
        let spots = self.shores(n, way, left.len());
        for (k, (i, at)) in left.into_iter().zip(spots).enumerate() {
            let lies = Item::on_ground(self.items[i].kind, &self.world, at.x, at.y, k as f32 * 1.9);
            self.items[i].stand(lies.pos, lies.rot);
            use crate::pasts::{Event, Hand, Past};
            self.pasts.origin(i, Past { by: Hand::Wind, event: Event::WashedUp, at, when: self.clock });
            self.items[i].carried = false;
        }
    }

    /// Places for things to have come in, every other one near the village.
    fn shores(&self, n: i64, way: Vec2, count: usize) -> Vec<Vec2> {
        let world = &self.world;
        let open = |at: Vec2| {
            let sea = at - way * OFFING;
            TIDELINE.contains(&world.height(at.x, at.y))
                && world.height(sea.x, sea.y) < -1.0
                && world.slope_at(at.x, at.y) < FLAT
                && world.fresh(at.x, at.y).is_none()
                && clear_of_things(world, at, 0.7)
        };
        let size = Vec2::new(crate::world::WORLD_W, crate::world::WORLD_D);
        let mut found: Vec<Vec2> = Vec::new();
        for k in 0..count {
            let anywhere = |t: i32| {
                let r = |salt: u32| world.scatter(n as i32 * 64 + k as i32, t, 1630 + salt);
                let r = Vec2::new(r(0), r(1));
                if k % 2 == 0 { crate::island::START + (r * 2.0 - 1.0) * NEAR } else { r * size }
            };
            let fits = |at: &Vec2| found.iter().all(|f| f.distance(*at) > APART) && open(*at);
            let fit = (0..6000).map(anywhere).find(fits);
            found.extend(fit);
        }
        found
    }
}
