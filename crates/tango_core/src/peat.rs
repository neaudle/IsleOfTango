// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Peat. There is no wood to be had on the other island, and a houseful of
//! it under the moss at Hagg End (`island::moor`). Whoever is running low goes out
//! with a spade, cuts a load, carries it over to dry with the rest, and
//! takes home one that has been out there long enough.
//!
//! Fresh out of the ground a load is two thirds water and will not burn. The water is
//! in its weight and nowhere else (`wet`), so a wet one is heavy to whoever lifts it,
//! Chompy included. Lying out in the air it dries in a day and a half, anywhere, and
//! rain puts some of it back. A wet week and the hearths go out.
//!
//! Dry, it is fuel like driftwood: on any pile (`woodpiles.rs`), by any door,
//! on either island. There are only so many loads to go round. A burnt one goes
//! back under the moss.

use crate::cargo::{Item, ItemKind};
use crate::errand::{Errand, Errands};
use crate::flotsam::ADRIFT;
use crate::game::{Game, TIME_RATE};
use crate::island::moor::{BANK, FACE};
use crate::people::{Act, Doing, Put, Spot, heading_to};
use crate::world::World;
use glam::{Quat, Vec2, Vec3Swizzles};

/// What a load weighs with all the water in it, kg. Dry, it is what its kind says.
pub const SODDEN: f32 = 13.0;
/// Wetter than this it only smokes.
const BURNS: f32 = 0.2;
/// Island seconds for a load to dry right out, and for steady rain to soak it again.
const DRIES: f32 = 34.0 * 3600.0;
const SOAKS: f32 = 60.0 * 3600.0;
/// Seconds between one look at the weather and the next.
const LOOK: f32 = 2.0;
/// How many may stand out by the bank at once, and how many are out when the island begins.
pub const ROOM: usize = 10;
pub(crate) const OUT: usize = 9;
/// How many people there is room for along the face.
pub const PLACES: usize = 3;
/// Seconds of cutting to a load, and before anybody who cannot get there gives up.
const CUTS: f32 = 22.0;
/// Spadefuls to a load, and seconds to each.
pub const SODS: usize = 7;
pub const STROKE: f32 = CUTS / SODS as f32;
const LOST: f32 = 300.0;
/// A house sends nobody out again for this long, island seconds.
const AGAIN: f64 = 4.0 * 3600.0;
/// How far off the bank a load still counts as standing by it, m.
const BY: f32 = 9.0;
/// How far anybody goes for some, m.
pub(crate) const AFIELD: f32 = 260.0;
/// By now they are on the way home, minutes of the day.
const LATE: f32 = 1140.0;

/// Somebody out on the moss.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Outing {
    pub who: usize,
    /// The yard whose pile it is for.
    pub yard: usize,
    walked: f32,
    /// Seconds of cutting so far.
    pub cut: f32,
    /// The load they have cut, once they are done, until it is out to dry.
    pub load: Option<usize>,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Peats {
    pub out: Vec<Outing>,
    /// Loads on their way from the face to where they dry.
    pub(crate) errands: Errands,
    /// Which door somebody went from, and when.
    went: Vec<(Vec2, f64)>,
    look: f32,
}

impl Peats {
    pub fn busy(&self, who: usize) -> bool {
        self.out.iter().any(|o| o.who == who)
    }
}

/// How much water is in a load, 0 dry .. 1 as it was cut.
pub fn wet(it: &Item) -> f32 {
    let dry = ItemKind::Peat.build().1;
    ((it.mass - dry) / (SODDEN - dry)).clamp(0.0, 1.0)
}

/// Whether this would keep a stove in.
pub fn burns(it: &Item) -> bool {
    match it.kind {
        ItemKind::Driftwood => true,
        ItemKind::Peat => wet(it) < BURNS,
        _ => false,
    }
}

/// Still in the ground.
pub fn uncut(it: &Item) -> bool {
    it.kind == ItemKind::Peat && it.carried && it.pos == ADRIFT
}

pub fn weighs(wet: f32) -> f32 {
    let dry = ItemKind::Peat.build().1;
    dry + (SODDEN - dry) * wet
}

/// Where a load is stood to dry: two rows along the ground that has been cut.
pub fn slot(k: usize) -> Vec2 {
    let (at, along, out) = BANK;
    at + out * (FACE.x + 2.5 + 1.25 * (k % 2) as f32) + along * (1.75 * (k / 2) as f32 - 3.5 + 0.8 * (k % 2) as f32)
}

/// A load there, standing as it was put down.
pub(crate) fn stood(world: &World, k: usize) -> Item {
    let at = slot(k);
    Item::on_ground(ItemKind::Peat, world, at.x, at.y, 0.5 * (world.scatter(at.x as i32, at.y as i32, 1701) - 0.5))
}

/// Where the spadefuls from there are thrown: down by the left foot.
pub fn heap(k: usize) -> Vec2 {
    let (s, out) = (place(k), BANK.2);
    s.at - out * 0.12 + out.perp() * 0.8
}

/// Up against the face with room to swing a spade.
pub fn place(k: usize) -> Spot {
    let (at, along, out) = BANK;
    Spot { at: at + out * (FACE.x + 0.62) + along * (k as f32 - 1.0) * 2.6, face: heading_to(-out), act: Act::Cut }
}

impl Game {
    /// Off to the moss for some, if it is near and there is room there.
    pub(crate) fn go_cutting(&mut self, who: usize, yard: usize) -> bool {
        let door = self.people[who].door;
        self.peats.went.retain(|w| self.clock - w.1 < AGAIN);
        if door.distance(BANK.0) > AFIELD || !crate::island::moor::same_shore(door, BANK.0) || self.peats.went.iter().any(|w| w.0 == door) {
            return false;
        }
        let free = |s: &Spot| !self.people.iter().any(|p| p.drawn.is_some_and(|d| d == *s));
        let Some(spot) = (0..PLACES).map(place).find(free) else { return false };
        self.people[who].drawn = Some(spot);
        self.peats.went.push((door, self.clock));
        self.peats.out.push(Outing { who, yard, walked: 0.0, cut: 0.0, load: None });
        true
    }

    /// Ten times a second, with the woodpiles.
    pub(crate) fn step_peats(&mut self, minute: f32, dt: f32) {
        self.peats.look += dt;
        if self.peats.look >= LOOK {
            let by = std::mem::take(&mut self.peats.look) * TIME_RATE as f32;
            self.air_the_peat(by);
        }
        let mut errands = std::mem::take(&mut self.peats.errands);
        errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item));
        self.peats.errands = errands;
        let mut out = std::mem::take(&mut self.peats.out);
        out.retain_mut(|o| self.cut_on(o, minute, dt));
        self.peats.out = out;
        self.chores.extend(self.peats.errands.all.iter().map(Errand::chore));
    }

    /// How long whoever is at this place along the face has been digging, if anybody
    /// is, s. It runs on between one look at them and the next.
    pub fn digging(&self, place: usize) -> Option<(usize, f32)> {
        let spot = self::place(place);
        self.peats.out.iter().find(|o| self.people[o.who].drawn == Some(spot)).and_then(|o| Some((o.who, self.dug(o.who)?)))
    }

    /// The same, of somebody.
    pub fn dug(&self, who: usize) -> Option<f32> {
        let p = &self.people[who];
        let o = self.peats.out.iter().find(|o| o.who == who && o.load.is_none())?;
        (p.doing == Doing::At(Act::Cut) && !p.talk.is_some_and(|t| !t.passing())).then_some(o.cut + crate::works::BEAT - self.works_timer.clamp(0.0, crate::works::BEAT))
    }

    /// The wind and the rain at everything that is lying about.
    fn air_the_peat(&mut self, by: f32) {
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.kind != ItemKind::Peat || it.carried {
                continue;
            }
            let at = it.pos.xz();
            let rain = if self.world.hall_at(at).is_some() { 0.0 } else { self.sky_at(at).rain };
            let now = if rain > 0.05 { wet(it) + by / SOAKS * (0.4 + rain) } else { wet(it) - by / DRIES };
            self.items[i].mass = weighs(now.clamp(0.0, 1.0));
        }
    }

    /// The loads standing by the bank that nobody has laid a hand on.
    fn standing(&self) -> Vec<usize> {
        let near = |it: &Item| it.kind == ItemKind::Peat && !it.carried && it.pos.xz().distance(BANK.0) < BY;
        (0..self.items.len()).filter(|&i| near(&self.items[i]) && !self.aboard(i)).collect()
    }

    /// How somebody out there is getting on. Whether they go on with it.
    fn cut_on(&mut self, o: &mut Outing, minute: f32, dt: f32) -> bool {
        if let Some(i) = o.load {
            return self.stand_it_out(o, i);
        }
        let p = &self.people[o.who];
        let at_it = p.drawn.is_some_and(|d| d.act == Act::Cut);
        if !at_it || p.sheltering || minute >= LATE || o.walked > LOST {
            if at_it {
                self.people[o.who].drawn = None;
            }
            return false;
        }
        if p.doing != Doing::At(Act::Cut) {
            if p.doing == Doing::Walking {
                o.walked += dt;
            }
            return true;
        }
        // Stopped for a word, the spade waits.
        if p.talk.is_some_and(|t| !t.passing()) {
            return true;
        }
        let standing = self.standing();
        let room = standing.len() < ROOM && self.items.iter().any(uncut);
        o.cut += dt;
        if room && o.cut < CUTS {
            return true;
        }
        let spot = self.people[o.who].drawn.take();
        if room {
            o.load = self.rope_up(o.who, spot);
        }
        o.load.is_some() || self.take_one_home(o)
    }

    /// Whether they are still on the way over to the others with what they cut.
    fn stand_it_out(&mut self, o: &Outing, i: usize) -> bool {
        if self.peats.errands.busy(o.who) {
            let Some(e) = self.peats.errands.all.iter().find(|e| e.who == o.who) else { return false };
            let it = &self.items[i];
            if self.people[o.who].carrying == Some(i) || it.pos.distance(e.to.at) > 0.05 {
                return true;
            }
            self.peats.errands.all.retain(|e| e.item != i);
        }
        if self.people[o.who].carrying != Some(i) && !uncut(&self.items[i]) {
            (self.items[i].carried, self.items[i].asleep) = (false, true);
        }
        self.take_one_home(o)
    }

    /// Always the last of it, so always false.
    fn take_one_home(&mut self, o: &Outing) -> bool {
        // The driest of those that will burn.
        let dry = self.standing().into_iter().filter(|&i| burns(&self.items[i]) && !self.woodpiles.errands.spoken(i));
        match dry.min_by(|&a, &b| wet(&self.items[a]).total_cmp(&wet(&self.items[b]))) {
            Some(item) => {
                let onto = self.woodpiles.yards[o.yard].onto;
                self.woodpiles.errands.all.push(Errand::new(o.who, item, onto, true));
            }
            // All that way, and it is all still wet.
            None => self.people[o.who].shrug = 1.9,
        }
        false
    }

    /// What they have cut is a load, and it is for the first gap in the rows.
    fn rope_up(&mut self, who: usize, spot: Option<Spot>) -> Option<usize> {
        let gap = |k: &usize| self.items.iter().all(|it| it.carried || it.pos.xz().distance(slot(*k)) > 0.7);
        let (Some(k), Some(i)) = ((0..ROOM).find(gap), self.items.iter().position(uncut)) else { return None };
        let lies = stood(&self.world, k);
        let cutting = (0..PLACES).find(|&n| Some(place(n)) == spot).unwrap_or(0);
        let at = heap(cutting);
        let cut = Item::on_ground(ItemKind::Peat, &self.world, at.x, at.y, 0.0);
        let it = &mut self.items[i];
        it.stand(cut.pos, cut.rot);
        (it.carried, it.asleep, it.mass, it.favour) = (false, true, weighs(1.0), 0.0);
        let to = Put { at: lies.pos, stand: slot(k) - BANK.2 * 0.62, lie: lies.rot, fix: 0.0 };
        self.peats.errands.all.push(Errand::new(who, i, to, false));
        Some(i)
    }

    /// Burnt, or gone to pieces in the sea.
    pub(crate) fn back_to_the_moss(&mut self, item: usize) {
        self.items[item].stand(ADRIFT, Quat::IDENTITY);
        (self.items[item].carried, self.items[item].favour) = (true, 0.0);
    }
}
