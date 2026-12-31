// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fish, from the water to a door. When they are biting somebody takes a rod
//! down (`fishing.rs`), and goes on until they have a few or have had enough.
//! What was caught lies on the bank until somebody from that house carries it home.
//!
//! A fish is a fish. One that turns up by a door, on the rack of a rover or
//! straight out of a claw, is taken in there, whoever caught it. Nobody counts
//! what a house has, and nobody goes short.

use crate::cargo::{ADRIFT, ItemKind};
use crate::errand::{Errand, Errands, idle};
use crate::fishing::{Mark, PATIENCE, Rod, biting};
use crate::game::Game;
use crate::homes;
use crate::people::{Act, Doing, Put, Resident};
use crate::world::World;
use glam::{Quat, Vec2, Vec3Swizzles};
use std::sync::Arc;

/// Biting less well than this it is not worth getting the rod out for.
const WORTH: f32 = 1.0;
/// How many are out at once, and how long before the same house goes again, island seconds.
const OUT: usize = 8;
const AGAIN: f64 = 20.0 * 3600.0;
/// Minutes of the day for going out, and when everybody likes to be in again.
const LIGHT: std::ops::Range<f32> = 290.0..1290.0;
const LATE: f32 = 1370.0;
/// Island minutes that a metre as the gull flies takes on foot, on these paths.
const METRE: f32 = 0.42;
/// A fish this near a door has been brought to it, m.
const HERE: f32 = 8.0;
/// How far anybody goes to fish, m from their house as the gull flies.
const AFIELD: f32 = 320.0;
/// Seconds between one person thinking of going and the next.
const ASK: f32 = 4.0;
/// Seconds before anybody who cannot get to a place gives up on it.
const ASTRAY: f32 = 420.0;
/// Left lying this long the gulls have it, island seconds.
const GULLS: f64 = 14.0 * 3600.0;
/// Near enough to somebody else fishing to pass the time of day, m.
const COMPANY: f32 = 3.1;
/// Nobody lands more than this many on one outing.
const HANDS: usize = 3;

/// A house with somebody in it, to take things in at.
#[derive(Clone, Debug)]
pub struct Kitchen {
    pub house: usize,
    pub door: Vec2,
    /// In over the step.
    pub into: Put,
}

impl Kitchen {
    pub fn all(world: &World, people: &[Resident]) -> Vec<Kitchen> {
        let houses: std::collections::BTreeSet<usize> = people.iter().filter_map(|p| p.house).collect();
        let half = ItemKind::Fish.build().0;
        let one = |house: usize| {
            let ob = &world.obstacles[house];
            let door = homes::doorstep(ob);
            let sill = door.lerp(ob.centre.xz(), 0.6 / door.distance(ob.centre.xz()).max(0.6));
            Kitchen { house, door, into: Put { at: sill.extend(world.height(door.x, door.y) + half.y).xzy(), stand: door, lie: Quat::IDENTITY, fix: 0.0 } }
        };
        houses.into_iter().map(one).collect()
    }
}

/// Somebody out with a rod.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Outing {
    pub who: usize,
    /// Where they live.
    pub house: usize,
    /// Where they are stood, or mean to be.
    at: Vec2,
    /// Seconds on the way, and when they got there.
    walked: f32,
    since: Option<f64>,
}

/// A fish out of the water that nobody has got home yet.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Catch {
    item: usize,
    /// Whose it is.
    house: Option<usize>,
    when: f64,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Supper {
    pub out: Vec<Outing>,
    caught: Vec<Catch>,
    pub(crate) errands: Errands,
    ask: f32,
    /// Which house went when.
    pub went: Vec<(usize, f64)>,
    /// Places somebody tried to get to and could not.
    shunned: Vec<Vec2>,
    #[serde(skip)]
    pub kitchens: Arc<Vec<Kitchen>>,
    /// Everywhere there is to fish from.
    #[serde(skip)]
    pub marks: Arc<Vec<Mark>>,
}

impl Supper {
    pub fn new(world: &World, people: &[Resident]) -> Supper {
        let mut supper = Supper::default();
        supper.see(world, people);
        supper
    }

    /// Everything about it that follows from the island.
    pub(crate) fn see(&mut self, world: &World, people: &[Resident]) {
        let kitchens = Kitchen::all(world, people);
        let doors: Vec<Vec2> = kitchens.iter().map(|k| k.door).collect();
        self.marks = Mark::all(world, people, &doors, AFIELD).into();
        self.kitchens = kitchens.into();
    }

    /// Every house that anything here goes by, for the save to keep the address of.
    pub(crate) fn homes(&self) -> impl Iterator<Item = usize> {
        self.out.iter().map(|o| o.house).chain(self.went.iter().map(|w| w.0)).chain(self.caught.iter().filter_map(|c| c.house))
    }

    /// Houses have other numbers than when this was saved.
    pub(crate) fn rehouse(&mut self, house: impl Fn(usize) -> Result<usize, &'static str>) -> Result<(), String> {
        let out = self.out.iter_mut().map(|o| &mut o.house);
        let went = self.went.iter_mut().map(|w| &mut w.0);
        for h in out.chain(went).chain(self.caught.iter_mut().filter_map(|c| c.house.as_mut())) {
            *h = house(*h)?;
        }
        Ok(())
    }

    pub(crate) fn of(&self, house: usize) -> Option<usize> {
        self.kitchens.iter().position(|k| k.house == house)
    }

    pub fn busy(&self, who: usize) -> bool {
        self.out.iter().any(|o| o.who == who) || self.errands.busy(who)
    }

    /// Landed, and lying there.
    pub(crate) fn ashore(&mut self, item: usize, house: Option<usize>, when: f64) {
        self.caught.retain(|c| c.item != item);
        self.caught.push(Catch { item, house, when });
    }

    /// How many of this household's are lying there.
    pub(crate) fn lying(&self, house: Option<usize>) -> usize {
        self.caught.iter().filter(|c| c.house == house).count()
    }
}

impl Game {
    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_supper(&mut self, minute: f32, dt: f32) {
        let kitchens = self.supper.kitchens.clone();
        self.take_in(&kitchens);
        self.see_to_outings(minute, dt);
        self.fetch_fish(&kitchens, minute, dt);
        self.supper.ask -= dt;
        if self.supper.ask <= 0.0 {
            self.supper.ask = ASK;
            self.send_fishing(&kitchens, minute);
        }
        self.chores.extend(self.supper.errands.all.iter().map(Errand::chore));
    }

    /// Whoever has got as far as the door with one is in with it.
    fn take_in(&mut self, kitchens: &[Kitchen]) {
        let home = |e: &Errand| {
            let k = kitchens.iter().position(|k| k.into == e.to)?;
            let p = &self.people[e.who];
            (p.carrying == Some(e.item) && p.at().distance(kitchens[k].door) < 0.45).then_some((k, e.who, e.item))
        };
        let Some((k, who, item)) = self.supper.errands.all.iter().find_map(home) else { return };
        self.supper.errands.all.retain(|e| e.item != item);
        self.people[who].hand_over();
        self.taken_in(item, kitchens[k].house, crate::pasts::Hand::Person(who));
        self.eaten(item);
    }

    /// There are always more where that came from.
    pub(crate) fn eaten(&mut self, item: usize) {
        self.items[item].stand(ADRIFT, Quat::IDENTITY);
        self.items[item].carried = true;
        self.items[item].favour = 0.0;
        self.supper.caught.retain(|c| c.item != item);
    }

    /// How everybody who is out is getting on.
    fn see_to_outings(&mut self, minute: f32, dt: f32) {
        let mut out = std::mem::take(&mut self.supper.out);
        out.retain_mut(|o| {
            let p = &self.people[o.who];
            // Nobody walks off from a fish that is on.
            if p.doing == Doing::Hooked {
                return true;
            }
            let still = p.drawn.is_some_and(|d| d.act == Act::Fish);
            if p.doing == Doing::At(Act::Fish) && still {
                o.since.get_or_insert(self.clock);
            } else if p.doing == Doing::Walking {
                o.walked += dt;
            }
            let lost = o.since.is_none() && o.walked > ASTRAY;
            if lost {
                self.supper.shunned.push(o.at);
            }
            // The last cast is always one more than they meant.
            let bored = o.since.is_some_and(|t| self.clock - t > PATIENCE) && p.rod.is_none_or(|r| r.casts > 0);
            let enough = self.supper.lying(Some(o.house)) >= HANDS;
            let late = minute + METRE * o.at.distance(p.door) > LATE;
            let on = still && !lost && !bored && !enough && !p.sheltering && !late;
            if !on && still {
                self.people[o.who].drawn = None;
            }
            on
        });
        self.supper.out = out;
    }

    /// Get what is on the bank home, and take in what has turned up at a door.
    fn fetch_fish(&mut self, kitchens: &[Kitchen], minute: f32, dt: f32) {
        let mut errands = std::mem::take(&mut self.supper.errands);
        // One that slid back in is anybody's again.
        self.supper.caught.retain(|c| !Self::uncaught(&self.items[c.item]));
        let still = self.rover.vel.length() < 0.3;
        let by_door = |at: Vec2| kitchens.iter().position(|k| k.door.distance(at) < HERE);
        errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item) && !(still && by_door(self.items[e.item].pos.xz()).is_some_and(|k| kitchens[k].into == e.to)));
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.kind != ItemKind::Fish || it.carried || errands.spoken(i) {
                continue;
            }
            let (at, aboard) = (it.pos.xz(), self.aboard(i));
            let landed = self.supper.caught.iter().find(|c| c.item == i).copied();
            if let Some(c) = landed.filter(|c| self.clock - c.when > GULLS)
                && self.rover.pos.xz().distance(at) > 30.0
            {
                self.eaten(c.item);
                continue;
            }
            if aboard && !still {
                continue;
            }
            // Whoever's door it is at, before whoever caught it.
            let nearest = (0..kitchens.len()).min_by(|&a, &b| kitchens[a].door.distance(at).total_cmp(&kitchens[b].door.distance(at)));
            let brought = nearest.filter(|&k| kitchens[k].door.distance(at) < HERE);
            let theirs = landed.and_then(|c| c.house).and_then(|h| self.supper.of(h)).filter(|_| !aboard);
            let Some(k) = brought.or(theirs) else { continue };
            // While they are still at it, it can lie there.
            if brought.is_none() && self.supper.out.iter().any(|o| o.house == kitchens[k].house) {
                continue;
            }
            // Left till last, it is left till morning.
            let door = kitchens[k].door;
            let time = |p: &Resident| LIGHT.start < minute && minute + METRE * (p.at().distance(at) + at.distance(door)) < LATE + 20.0;
            if let Some(who) = self.spare_hands(&errands, kitchens[k].house, |p| !p.sheltering && (brought.is_some() || time(p) || p.at().distance(at) < 3.0)) {
                errands.all.push(Errand::new(who, i, kitchens[k].into, true));
            }
        }
        self.supper.errands = errands;
    }

    /// Whoever has not been lately, while they are biting.
    fn send_fishing(&mut self, kitchens: &[Kitchen], minute: f32) {
        let now = self.clock;
        self.supper.went.retain(|w| now - w.1 < AGAIN);
        let supper = &self.supper;
        if !LIGHT.contains(&minute) || self.sky.rain > 0.1 || biting(now) < WORTH || supper.out.len() >= OUT {
            return;
        }
        // Not the same end of the village first every day.
        let luck = |k: &Kitchen| self.world.scatter(k.door.x as i32, k.door.y as i32, 1501 + self.day());
        let mut fresh: Vec<&Kitchen> = kitchens.iter().filter(|k| !supper.went.iter().any(|w| w.0 == k.house)).collect();
        fresh.sort_by(|a, b| luck(a).total_cmp(&luck(b)));
        for k in fresh {
            let door = k.door;
            let free = |m: &&Mark| m.at.distance(door) < AFIELD && !supper.out.iter().any(|o| o.at == m.at) && !supper.shunned.contains(&m.at);
            // Next to a neighbour, if there is one there already and it is not far out of the way.
            let far = |m: &Mark| m.at.distance(door) - if supper.out.iter().any(|o| o.at.distance(m.at) < COMPANY) { 60.0 } else { 0.0 };
            let Some(mark) = supper.marks.iter().filter(free).min_by(|a, b| far(a).total_cmp(&far(b))).copied() else { continue };
            // There, an hour at it, and back.
            if minute + 60.0 + 2.0 * METRE * mark.at.distance(door) > LATE {
                continue;
            }
            let Some(who) = self.spare_hands(&supper.errands, k.house, |p| !p.outdoors() && idle(p)) else { continue };
            self.go_fishing(who, &mark);
            return;
        }
    }

    /// Off they go with a rod.
    pub fn go_fishing(&mut self, who: usize, mark: &Mark) {
        let Some(house) = self.people[who].house else { return };
        self.people[who].drawn = Some(mark.spot());
        self.people[who].rod = Some(Rod::to(mark));
        self.supper.went.push((house, self.clock));
        self.supper.out.push(Outing { who, house, at: mark.at, walked: 0.0, since: None });
    }
}
