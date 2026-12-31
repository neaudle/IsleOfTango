// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What there is to eat. Every house has a larder, and whoever lives there
//! empties it. When it is getting low one of them takes a rod down to the
//! water (`fishing.rs`), and goes on until there is enough or it is late. What
//! was caught lies on the bank until somebody carries it home.
//!
//! A fish is a fish. One that turns up by a door, on the rack of a rover or
//! straight out of a claw, is taken in there, whoever caught it. With nothing
//! in, a household goes round of an evening to a neighbour
//! with a fire in and a pot on it, and what they eat there comes out of that larder.
//! They come home to bed, or as soon as there is something in.
//!
//! [`Kitchen`] is where a house is, worked out from the island. What is in
//! each is `Supper::larders`.

use crate::cargo::{ADRIFT, ItemKind};
use crate::errand::{Errand, Errands, idle};
use crate::fishing::{Mark, PATIENCE, Rod};
use crate::game::drays::DRIVEN;
use crate::game::{DAY, Game, TIME_RATE};
use crate::homes;
use crate::people::{Act, Doing, Put, Resident, Spot};
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;

/// What somebody eats in a day, kg. They are big people. Children eat less, not much less.
const EATS: f32 = 1.5;
const EATS_YOUNG: f32 = 1.0;
/// How many days' worth a house has room for, and is content to stop fishing with.
const ROOM: f32 = 3.5;
const PLENTY: f32 = 1.3;
/// Minutes of the day for going out, and when everybody likes to be in again.
const LIGHT: std::ops::Range<f32> = 290.0..1290.0;
const LATE: f32 = 1370.0;
/// And for sitting with the neighbours.
const EVENING: std::ops::Range<f32> = 1000.0..1335.0;
/// How far off a neighbour still is one, m, and how many a room is full with.
const ROUND: f32 = 130.0;
const FULL: usize = 4;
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

/// A house with somebody in it who eats.
#[derive(Clone, Debug)]
pub struct Kitchen {
    pub house: usize,
    pub door: Vec2,
    /// In over the step.
    pub into: Put,
    /// What they get through in a day, kg.
    pub eats: f32,
    /// With less than this in, somebody goes for more, kg.
    low: f32,
    /// Some fish before breakfast and some as the sun goes down: minutes of
    /// the day. With nothing in at all it does not wait.
    ready: f32,
}

impl Kitchen {
    pub fn all(world: &World, people: &[Resident]) -> Vec<Kitchen> {
        let houses: std::collections::BTreeSet<usize> = people.iter().filter_map(|p| p.house).collect();
        let one = |house: usize| {
            let ob = &world.obstacles[house];
            let door = homes::doorstep(ob);
            let eats = people.iter().filter(|p| p.house == Some(house)).map(|p| if p.young { EATS_YOUNG } else { EATS }).sum::<f32>();
            let luck = |salt| world.scatter(ob.centre.x as i32, ob.centre.z as i32, salt);
            let sill = door.lerp(ob.centre.xz(), 0.6 / door.distance(ob.centre.xz()).max(0.6));
            let half = ItemKind::Fish.build().0;
            Kitchen {
                house,
                door,
                into: Put { at: sill.extend(world.height(door.x, door.y) + half.y).xzy(), stand: door, lie: Quat::IDENTITY, fix: 0.0 },
                eats,
                low: eats * (0.15 + 0.75 * luck(1501)),
                ready: LIGHT.start + (LIGHT.end - LIGHT.start) * luck(1502),
            }
        };
        houses.into_iter().map(one).collect()
    }
}

/// Somebody out with a rod.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Outing {
    pub who: usize,
    /// Whose supper it is.
    pub kitchen: usize,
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
    /// How much there is in each kitchen, kg, in the same order.
    pub larders: Vec<f32>,
    pub out: Vec<Outing>,
    caught: Vec<Catch>,
    pub(crate) errands: Errands,
    ask: f32,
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
        supper.larders = supper.starting_food(world);
        supper
    }

    fn starting_food(&self, world: &World) -> Vec<f32> {
        // Some were out yesterday, and some meant to be.
        let had = |k: &Kitchen| {
            let at = world.obstacles[k.house].centre;
            (k.eats * (world.scatter(at.x as i32, at.z as i32, 1500) * 2.1 - 0.1)).max(0.0)
        };
        self.kitchens.iter().map(had).collect()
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
        self.kitchens.iter().map(|k| k.house).chain(self.caught.iter().filter_map(|c| c.house))
    }

    /// Houses have other numbers than when this was saved. `old` is which
    /// house each larder is in now.
    pub(crate) fn rehouse(&mut self, world: &World, old: &[usize], house: impl Fn(usize) -> Result<usize, &'static str>) -> Result<(), String> {
        let place = |k: usize| old.get(k).and_then(|&h| self.kitchens.iter().position(|q| q.house == h)).ok_or("larder has changed households");
        if old.len() != self.larders.len() {
            return Err("missing larder in island save".into());
        }
        // Only kitchens that have just come into use start with fresh supplies.
        let mut larders = self.starting_food(world);
        let mut seen = vec![false; larders.len()];
        for (k, food) in self.larders.iter().enumerate() {
            let index = place(k)?;
            if seen[index] {
                return Err("two saved larders at one house".into());
            }
            seen[index] = true;
            larders[index] = *food;
        }
        for o in &mut self.out {
            o.kitchen = place(o.kitchen)?;
        }
        for c in &mut self.caught {
            c.house = c.house.map(&house).transpose()?;
        }
        self.larders = larders;
        Ok(())
    }

    pub(crate) fn of(&self, house: usize) -> Option<usize> {
        self.kitchens.iter().position(|k| k.house == house)
    }

    /// Whether there is nothing in this house to eat.
    pub fn bare(&self, house: usize) -> bool {
        self.of(house).is_some_and(|k| self.larders[k] <= 0.0)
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

/// On the way to a neighbour's, or sat there.
fn visiting(p: &Resident) -> Option<Vec2> {
    p.drawn.filter(|s| s.act == Act::Visit).map(|s| s.at)
}

impl Game {
    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_supper(&mut self, minute: f32, dt: f32) {
        let kitchens = self.supper.kitchens.clone();
        self.eat(&kitchens, dt);
        self.take_in(&kitchens);
        self.see_to_outings(&kitchens, minute, dt);
        self.fetch_fish(&kitchens, minute, dt);
        self.supper.ask -= dt;
        let ask = self.supper.ask <= 0.0;
        if ask {
            self.supper.ask = ASK;
            self.send_fishing(&kitchens, minute);
        }
        self.sit_with_neighbours(minute, ask);
        self.chores.extend(self.supper.errands.all.iter().map(Errand::chore));
    }

    /// Everybody eats wherever they are under a roof, or at home if they are only out for a while.
    fn eat(&mut self, kitchens: &[Kitchen], dt: f32) {
        let days = dt * (TIME_RATE / DAY) as f32;
        for p in &self.people {
            let Some(k) = p.under().and_then(|h| kitchens.iter().position(|k| k.house == h)) else { continue };
            let bite = if p.young { EATS_YOUNG } else { EATS } * days;
            self.supper.larders[k] = (self.supper.larders[k] - bite).max(0.0);
        }
    }

    /// Whoever has got as far as the door with one is in with it.
    fn take_in(&mut self, kitchens: &[Kitchen]) {
        let home = |e: &Errand| {
            let k = kitchens.iter().position(|k| k.into == e.to)?;
            let p = &self.people[e.who];
            (p.carrying == Some(e.item) && p.at().distance(kitchens[k].door) < 0.45).then_some((k, e.who, e.item))
        };
        let Some((k, who, item)) = self.supper.errands.all.iter().find_map(home) else { return };
        self.supper.larders[k] += self.items[item].mass;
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

    /// What a household has, with what it has caught and not got home.
    pub(crate) fn in_hand(&self, kitchen: usize, house: usize) -> f32 {
        let lying = self.supper.caught.iter().filter(|c| c.house == Some(house)).map(|c| self.items[c.item].mass);
        self.supper.larders[kitchen] + lying.sum::<f32>()
    }

    /// How everybody who is out is getting on.
    fn see_to_outings(&mut self, kitchens: &[Kitchen], minute: f32, dt: f32) {
        let mut out = std::mem::take(&mut self.supper.out);
        out.retain_mut(|o| {
            let (kitchen, p) = (&kitchens[o.kitchen], &self.people[o.who]);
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
            let enough = self.in_hand(o.kitchen, kitchen.house) >= kitchen.eats * PLENTY || self.supper.lying(Some(kitchen.house)) >= HANDS;
            let late = minute + METRE * o.at.distance(kitchen.door) > LATE;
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
            let nearest = (0..kitchens.len()).filter(|&k| self.supper.larders[k] < kitchens[k].eats * ROOM).min_by(|&a, &b| kitchens[a].door.distance(at).total_cmp(&kitchens[b].door.distance(at)));
            let brought = nearest.filter(|&k| kitchens[k].door.distance(at) < HERE);
            let theirs = landed.and_then(|c| c.house).and_then(|h| self.supper.of(h)).filter(|_| !aboard);
            let Some(k) = brought.or(theirs) else { continue };
            // While they are still at it, it can lie there.
            if brought.is_none() && self.supper.out.iter().any(|o| o.kitchen == k) {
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

    /// The hungriest household that can think of somewhere to go.
    fn send_fishing(&mut self, kitchens: &[Kitchen], minute: f32) {
        if !LIGHT.contains(&minute) || self.sky.rain > 0.1 {
            return;
        }
        let supper = &self.supper;
        let hungry = |&k: &usize| {
            let had = self.in_hand(k, kitchens[k].house);
            had < kitchens[k].low && (minute > kitchens[k].ready || had <= 0.0) && !supper.out.iter().any(|o| o.kitchen == k)
        };
        let mut low: Vec<usize> = (0..kitchens.len()).filter(hungry).collect();
        low.sort_by(|&a, &b| (supper.larders[a] / kitchens[a].eats).total_cmp(&(supper.larders[b] / kitchens[b].eats)));
        for k in low {
            let door = kitchens[k].door;
            let free = |m: &&Mark| m.at.distance(door) < AFIELD && !supper.out.iter().any(|o| o.at == m.at) && !supper.shunned.contains(&m.at);
            // Next to a neighbour, if there is one there already and it is not far out of the way.
            let far = |m: &Mark| m.at.distance(door) - if supper.out.iter().any(|o| o.at.distance(m.at) < COMPANY) { 60.0 } else { 0.0 };
            let Some(mark) = supper.marks.iter().filter(free).min_by(|a, b| far(a).total_cmp(&far(b))).copied() else { continue };
            // There, an hour at it, and back.
            if minute + 60.0 + 2.0 * METRE * mark.at.distance(door) > LATE {
                continue;
            }
            let Some(who) = self.spare_hands(&supper.errands, kitchens[k].house, |p| !p.outdoors() && idle(p)) else { continue };
            self.go_fishing(who, k, &mark);
            return;
        }
    }

    /// Who goes round to a neighbour with a fire in, and when they go home.
    fn sit_with_neighbours(&mut self, minute: f32, ask: bool) {
        let evening = EVENING.contains(&minute);
        for p in &mut self.people {
            if let Some(there) = visiting(p) {
                let warm = self.lit.iter().any(|&h| homes::doorstep(&self.world.obstacles[h]).distance(there) < 0.1);
                if !evening || !warm || p.house.is_none_or(|h| !self.supper.bare(h)) {
                    p.drawn = None;
                }
            }
        }
        if !evening || !ask {
            return;
        }
        let hungry = |p: &&Resident| !p.outdoors() && p.guest.is_none() && idle(p) && p.after().is_none() && p.house.is_some_and(|h| self.supper.bare(h));
        // A fire, and something in the pot.
        let warm: Vec<(usize, Vec2)> = self.lit.iter().filter(|h| !self.supper.bare(**h)).map(|&h| (h, homes::doorstep(&self.world.obstacles[h]))).collect();
        let found = self.people.iter().enumerate().filter(|(_, p)| hungry(p)).find_map(|(i, p)| {
            let far = |at: Vec2| {
                // Wherever the rest of the household has gone, for choice.
                let family = self.people.iter().any(|q| q.house == p.house && visiting(q).is_some_and(|v| v.distance(at) < 0.1));
                p.door.distance(at) - if family { ROUND } else { 0.0 }
            };
            let room = |h: usize, at: Vec2| {
                let in_or_coming = |q: &Resident| visiting(q).map_or(q.house == Some(h), |v| v.distance(at) < 0.1);
                self.people.iter().filter(|q| in_or_coming(q)).count() < FULL
            };
            // With nobody lit up near by, there are wheels.
            let wheels = self.dray_to_hand(p.door);
            // Not where the tide would keep them for the night.
            let home = |at: Vec2| self.world.drive(p.door, at).iter().all(|q| self.world.height(q.x, q.y) > 0.2);
            let near = |at: Vec2| crate::island::moor::same_shore(p.door, at) && (p.door.distance(at) < ROUND || wheels && p.door.distance(at) < DRIVEN && home(at));
            warm.iter().filter(|(h, at)| room(*h, *at) && near(*at)).min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|&(h, at)| (i, h, at))
        });
        if let Some((i, h, at)) = found {
            let ob = &self.world.obstacles[h];
            self.people[i].drawn = Some(Spot { at, face: crate::people::heading_to(ob.dir_to_world(Vec3::NEG_Z).xz()), act: Act::Visit });
        }
    }

    /// Off they go with a rod.
    pub fn go_fishing(&mut self, who: usize, kitchen: usize, mark: &Mark) {
        self.people[who].drawn = Some(mark.spot());
        self.people[who].rod = Some(Rod::to(mark));
        self.supper.out.push(Outing { who, kitchen, at: mark.at, walked: 0.0, since: None });
    }
}
