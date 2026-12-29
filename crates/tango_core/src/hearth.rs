// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Firewood, and the fires it keeps in.
//!
//! A lived-in house has a fire in the stove of a morning and an evening, and
//! all day in the rain, for as long as somebody is home to feed it. Where
//! there is a woodpile by the wall that is what it burns, and the pile goes
//! down. The rest burn oil. A few rounds come off the valley's trees to each
//! house every so often, and somebody who lives there splits them.
//!
//! In a wet week the pile can run out first. Then there is no smoke from that
//! chimney and nobody stays in on a dry evening: they go down to the village
//! fire. Any bundle of split wood that turns up at a pile that is low goes on
//! it, whoever brought it. Failing that a neighbour with plenty sends some
//! round after a cold night or two.

use crate::cargo::ItemKind;
use crate::game::events::HearthEvent::{Lent, RanOut, Warmed};
use crate::game::{DAY, Event, Game, TIME_RATE};
use crate::island::{self, Town};
use crate::people::{Act, Chore, Doing, Put, Resident, Spot, heading_to, rooms};
use crate::world::{Look, Obstacle, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// All a pile holds, in evenings.
pub const FULL: f32 = 6.0;
/// Under this they start to talk about it.
pub const LOW: f32 = 1.0;
/// What a bundle adds, and what a neighbour can spare, in evenings.
pub const BUNDLE: f32 = 2.0;
const LOAN: f32 = 1.5;
/// How long a fire has to burn to get through an evening's worth, hours. Wet
/// weather makes it hungrier.
const EVENING: f32 = 9.0;
const WET: f32 = 1.3;
/// Rounds that come at a time, in evenings, and how often, days.
const ROUNDS: f32 = 5.0;
const EVERY: f64 = 5.0;
/// How long an evening's worth takes to split, hours.
const SPLITTING: f32 = 0.6;
/// How long a house does without before somebody sends some round.
const COLD: f64 = 1.3 * DAY;
/// When fires are lit, minutes of the day.
const MORNING: std::ops::Range<f32> = 330.0..510.0;
const DUSK: std::ops::Range<f32> = 960.0..1410.0;
/// When people with no fire of their own go down to the village's.
const OUT: std::ops::Range<f32> = 1050.0..1260.0;
/// Things are put straight overnight, out of the rover's sight, m.
const NIGHT: std::ops::Range<f32> = 120.0..300.0;
const UNSEEN: f32 = 70.0;
/// A bundle this near a pile that wants it is on their mind, m.
const NOTICE: f32 = 26.0;
/// Nobody is called back from further off than this to split wood, m.
const HANDY: f32 = 60.0;
/// A rover nearer than this has come to see them, m.
const COMPANY: f32 = 9.0;
/// From the middle of the chopping block to whoever is at it, m.
pub const REACH: f32 = 0.95;

/// The bundles there are for the taking, by tag.
pub const BUNDLES: [&str; 5] = ["wood-depot-a", "wood-depot-b", "wood-stavewick-a", "wood-stavewick-b", "wood-stavewick-c"];

/// The wood by one house.
#[derive(Clone, Debug)]
pub struct Pile {
    /// Which of the world's obstacles is the pile, which is the house, and
    /// where the pile stands.
    pub ob: usize,
    pub house: usize,
    pub at: Vec2,
    /// The block beside it, and where to stand to use it.
    pub block: Option<(usize, Spot)>,
    /// Split and stacked, and still to split, in evenings.
    pub wood: f32,
    pub rounds: f32,
    /// When more rounds are due.
    next: f64,
    /// Since when there has been none.
    pub bare: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct Hearths {
    pub piles: Vec<Pile>,
    /// Houses with a fire in.
    pub lit: BTreeSet<usize>,
    /// Bundles that have been on the rover since they were last at home.
    rode: BTreeSet<&'static str>,
    /// Where there is to stand or sit at each settlement's fire.
    fires: Vec<(Town, Vec<Spot>)>,
    clock: f64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct HearthSave {
    #[serde(default)]
    piles: Vec<PileSave>,
    #[serde(default)]
    rode: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
struct PileSave {
    /// A pile is the one standing on the same spot.
    at: [f32; 2],
    wood: f32,
    rounds: f32,
    next: f64,
    #[serde(default)]
    bare: Option<f64>,
}

/// Out from the house wall, at the pile.
fn outward(house: &Obstacle, pile: &Obstacle) -> Vec2 {
    let across = pile.dir_to_world(Vec3::X).xz();
    if (pile.centre - house.centre).xz().dot(across) < 0.0 { -across } else { across }
}

fn chopping(world: &World, house: &Obstacle, pile: &Obstacle) -> Option<(usize, Spot)> {
    let near = |o: &Obstacle| o.look == Look::Block && o.centre.xz().distance(pile.centre.xz()) < 2.6;
    let k = world.obstacles.iter().position(near)?;
    let (middle, out) = (world.obstacles[k].centre.xz(), outward(house, pile));
    let at = middle + out * REACH;
    let level = (world.height(at.x, at.y) - world.height(middle.x, middle.y)).abs() < 0.3;
    (level && world.dry(at.x, at.y) && island::clear_of_things(world, at, 0.42)).then(|| (k, Spot { at, face: heading_to(-out), act: Act::Split }))
}

impl Hearths {
    pub fn new(world: &World, clock: f64) -> Hearths {
        if world.places.is_empty() {
            return Hearths::default();
        }
        let mut piles = Vec::new();
        for (ob, pile) in world.obstacles.iter().enumerate().filter(|(_, o)| o.look == Look::Woodpile) {
            let at = pile.centre.xz();
            let from = |o: &Obstacle| o.centre.xz().distance(at);
            let houses = world.obstacles.iter().enumerate().filter(|(_, o)| o.look == Look::House && from(o) < 8.5);
            let Some((house, home)) = houses.min_by(|a, b| from(a.1).total_cmp(&from(b.1))) else { continue };
            let draw = |salt: u32| world.scatter(at.x as i32, at.y as i32, 910 + salt);
            piles.push(Pile {
                ob,
                house,
                at,
                block: chopping(world, home, pile),
                wood: 0.6 + (FULL - 0.6) * draw(0),
                rounds: if draw(1) < 0.6 { ROUNDS * draw(2) } else { 0.0 },
                next: clock + EVERY * DAY * draw(3) as f64,
                bare: None,
            });
        }
        let fires = Town::ALL.into_iter().map(|t| (t, island::by_fire(world, t))).collect();
        Hearths { piles, fires, clock, ..Default::default() }
    }

    pub fn save(&self) -> HearthSave {
        let piles = self.piles.iter().map(|p| PileSave { at: p.at.to_array(), wood: p.wood, rounds: p.rounds, next: p.next, bare: p.bare }).collect();
        HearthSave { piles, rode: self.rode.iter().map(|t| t.to_string()).collect() }
    }

    pub fn restore(&mut self, saved: &HearthSave) {
        let amount = |v: f32| if v.is_finite() { v.clamp(0.0, FULL) } else { 0.0 };
        for s in &saved.piles {
            if let Some(p) = self.piles.iter_mut().find(|p| p.at.distance(s.at.into()) < 0.5) {
                (p.wood, p.rounds, p.next, p.bare) = (amount(s.wood), amount(s.rounds), s.next, s.bare);
            }
        }
        self.rode = BUNDLES.into_iter().filter(|t| saved.rode.iter().any(|s| s == t)).collect();
    }

    /// The pile a house burns, if it burns wood.
    pub fn of(&self, house: usize) -> Option<usize> {
        self.piles.iter().position(|p| p.house == house)
    }

    fn bare(&self, house: usize) -> bool {
        self.of(house).is_some_and(|k| self.piles[k].wood <= 0.0)
    }
}

/// Where a bundle is set down on a pile: on top of what is there.
fn top(world: &World, p: &Pile) -> Vec3 {
    let ob = &world.obstacles[p.ob];
    let floor = world.height(p.at.x, p.at.y);
    let tall = (ob.centre.y + ob.half.y - floor) * (p.wood / FULL).min(1.0);
    Vec3::new(p.at.x, floor + tall + ItemKind::Firewood.build().0.y + 0.02, p.at.y)
}

/// How long one log takes, s, and when in it the axe lands.
pub const STROKE: f32 = 3.2;
pub const LANDS: f32 = 1.5;

/// How far into a stroke somebody with an axe is, s: the same for the arms,
/// the axe and what is on the block.
pub fn stroke(clock: f64, block: Vec2) -> f32 {
    (clock / TIME_RATE + block.x as f64 * 1.7).rem_euclid(STROKE as f64) as f32
}

/// How far down the axe is: 0 over their head, 1 in the block.
pub fn swing(t: f32) -> f32 {
    let ease = |k: f32| k * k * (3.0 - 2.0 * k);
    if t < 0.95 { 1.0 - ease(t / 0.95) } else { ((t - LANDS + 0.22) / 0.22).clamp(0.0, 1.0).powi(2) }
}

/// The top of a house's flue, where the smoke comes out.
pub fn flue(world: &World, house: usize) -> Vec3 {
    let ob = &world.obstacles[house];
    let at = rooms::Layout::of(ob).stove;
    let over = crate::homes::Home::of(world, ob).over(Vec2::new(ob.half.x, ob.half.z), at);
    ob.centre + ob.dir_to_world(Vec3::new(at.x, ob.half.y + over + 1.2, at.y))
}

impl Game {
    /// Grown-ups with a key to that house.
    fn grown(&self, house: usize) -> impl Iterator<Item = (usize, &Resident)> {
        self.people.iter().enumerate().filter(move |(_, p)| p.house == Some(house) && !p.young)
    }

    /// Whichever of them is nearest to a spot and suits.
    fn nearest_grown(&self, house: usize, to: Vec2, suits: impl Fn(usize, &Resident) -> bool) -> Option<usize> {
        self.grown(house).filter(|(i, p)| suits(*i, p)).min_by(|a, b| a.1.at().distance(to).total_cmp(&b.1.at().distance(to))).map(|(i, _)| i)
    }

    /// Whose a pile is, if anybody lives there.
    pub fn keeps_fire(&self, pile: usize) -> Option<usize> {
        self.grown(self.hearths.piles.get(pile)?.house).map(|(i, _)| i).next()
    }

    /// Lived in, and nearly out.
    pub fn short_of_wood(&self, pile: usize) -> bool {
        self.hearths.piles[pile].wood < LOW && self.keeps_fire(pile).is_some()
    }

    /// Which pile a bundle lying there would be for.
    fn wants_wood(&self, at: Vec2) -> Option<usize> {
        let piles = &self.hearths.piles;
        let off = |k: usize| piles[k].at.distance(at);
        (0..piles.len()).filter(|&k| off(k) < NOTICE && piles[k].wood <= FULL - BUNDLE && self.keeps_fire(k).is_some()).min_by(|&a, &b| off(a).total_cmp(&off(b)))
    }

    /// Who would put which bundle on which pile, who has wood to split, and
    /// who has nothing to stay in for.
    pub(crate) fn plan_hearths(&mut self) {
        if self.hearths.piles.is_empty() {
            return;
        }
        let world = self.world.clone();
        for i in BUNDLES.into_iter().filter_map(|t| island::tagged(&self.items, t)).collect::<Vec<_>>() {
            let it = &self.items[i];
            // Whoever has started on it sees it through.
            let on_it = self.people.iter().position(|p| p.after(&self.errands) == Some(i));
            let pile = match on_it.and_then(|k| self.people[k].house) {
                Some(house) => self.hearths.of(house),
                None if it.carried || it.pos.distance(it.home.0) < 1.5 => None,
                None => self.wants_wood(it.pos.xz()),
            };
            let Some(p) = pile.map(|k| &self.hearths.piles[k]) else { continue };
            let Some(who) = on_it.or_else(|| self.nearest_grown(p.house, it.pos.xz(), |_, q| q.carrying.is_none())) else { continue };
            let ob = &world.obstacles[p.ob];
            let stand = p.at + outward(&world.obstacles[p.house], ob) * (ob.half.x + 0.5);
            // Wood at the door is worth getting up from the table for.
            let up = (MORNING.start..DUSK.end).contains(&self.minute_of_day());
            if up
                && self.people[who].doing == Doing::Indoors
                && it.vel.length() < 0.35
                && let Some(task) = self.tasks.get_mut(who).filter(|t| t.is_none())
            {
                let door = self.people[who].door;
                *task = Some((Spot { at: door, face: heading_to(it.pos.xz() - door), act: Act::Stand }, true));
            }
            self.chores.push(Chore { who, item: i, to: Put::Shelf { at: top(&world, p), stand, lie: Quat::from_rotation_y(ob.yaw) }, shelved: false });
        }

        let (minute, rover) = (self.minute_of_day(), self.rover.pos.xz());
        let mut seats: Vec<Vec2> = Vec::new();
        for k in 0..self.hearths.piles.len() {
            let p = &self.hearths.piles[k];
            // A hole in the wall comes before firewood, and so does the stall.
            let free = |i: usize, q: &Resident| self.tasks.get(i).is_some_and(|t| t.is_none()) && self.sore.get(i).is_none_or(|s| s.is_none()) && q.spare() && !q.sheltering && !q.shopping_now(minute);
            if let Some((_, spot)) = p.block
                && p.rounds > 0.0
                && p.wood < FULL - 0.1
            {
                let begun = |q: &Resident| q.bound_for().is_some_and(|(at, act)| act == Some(Act::Split) && at.distance(spot.at) < 0.1);
                let on_it = self.nearest_grown(p.house, spot.at, |i, q| begun(q) && free(i, q));
                // Each house has its own time for it, a couple of hours long.
                // Down to the last of it, any daylight will do and so will a
                // walk home, and they do not stop at the first armful.
                let from = 480.0 + 420.0 * world.scatter(p.at.x as i32, p.at.y as i32, 917);
                let short = p.wood < if on_it.is_some() { LOW + BUNDLE } else { LOW };
                let (hours, handy) = if short { (450.0..1140.0, HANDY * 5.0) } else { (from..from + 130.0, HANDY) };
                // Nobody walks off to it from a rover that has come up to them.
                let alone = |q: &Resident| q.at().distance(rover) > COMPANY || !q.outdoors();
                let who = on_it.or_else(|| self.nearest_grown(p.house, spot.at, |i, q| free(i, q) && alone(q) && q.at().distance(spot.at) < handy));
                if let Some(who) = who.filter(|_| hours.contains(&minute)) {
                    self.tasks[who] = Some((spot, true));
                }
            }
            if p.wood > 0.0 || !OUT.contains(&minute) {
                continue;
            }
            let (house, town) = (p.house, Town::at(p.at));
            for i in 0..self.people.len() {
                let q = &self.people[i];
                if q.house != Some(house) || !(self.tasks.get(i).is_some_and(|t| t.is_none()) && q.spare() && !q.sheltering && q.rain < 0.02) {
                    continue;
                }
                let taken = |at: Vec2| {
                    let theirs = |o: &Resident| o.outdoors() && (o.at().distance(at) < 0.6 || o.bound_for().is_some_and(|(b, _)| b.distance(at) < 0.5));
                    seats.iter().any(|s| s.distance(at) < 0.5) || self.people.iter().enumerate().any(|(j, o)| j != i && theirs(o))
                };
                let places = self.hearths.fires.iter().filter(|f| f.0 == town).flat_map(|f| &f.1);
                if let Some(spot) = places.copied().find(|s| !taken(s.at)) {
                    seats.push(spot.at);
                    self.tasks[i] = Some((spot, true));
                }
            }
        }
    }

    fn wet_at(&self, house: usize) -> bool {
        self.sky_at(self.world.obstacles[house].centre.xz()).rain > crate::weather::SHELTER
    }

    /// See which houses have a fire in: somebody home, at an hour or in
    /// weather that wants one, and something to burn.
    pub(crate) fn see_fires(&mut self) {
        let minute = self.minute_of_day();
        let hour = MORNING.contains(&minute) || DUSK.contains(&minute);
        let homes: BTreeSet<usize> = self.people.iter().filter(|p| p.doing == Doing::Indoors).filter_map(|p| p.under()).collect();
        let day = (MORNING.start..DUSK.end).contains(&minute);
        self.hearths.lit = homes.into_iter().filter(|&h| (hour || day && self.wet_at(h)) && !self.hearths.bare(h)).collect();
    }

    /// Once a second: fires burn, piles go down, wood arrives and gets split.
    pub(crate) fn mind_hearths(&mut self) {
        if self.world.places.is_empty() {
            return;
        }
        let (clock, minute) = (self.clock, self.minute_of_day());
        // A clock that has been put on, rather than run on, burns nothing.
        let gone = Some(clock - self.hearths.clock).filter(|d| (0.0..1800.0).contains(d)).map_or(0.0, |d| (d / 3600.0) as f32);
        self.hearths.clock = clock;
        let rover = self.rover.pos.xz();

        self.see_fires();
        for k in 0..self.hearths.piles.len() {
            let house = self.hearths.piles[k].house;
            if self.hearths.lit.contains(&house) {
                let burned = gone / EVENING * if self.wet_at(house) { WET } else { 1.0 };
                let p = &mut self.hearths.piles[k];
                p.wood = (p.wood - burned).max(0.0);
            }
            let p = &mut self.hearths.piles[k];
            if p.wood > 0.0 {
                p.bare = None;
            } else if p.bare.is_none() {
                p.bare = Some(clock);
                if let Some(who) = self.keeps_fire(k) {
                    self.events.push(Event::Hearth(RanOut(who, house)));
                }
            }
        }
        for p in &mut self.people {
            p.cold_stove = p.house.is_some_and(|h| p.under() == Some(h) && self.hearths.bare(h));
        }

        for k in 0..self.hearths.piles.len() {
            if let Some((_, spot)) = self.hearths.piles[k].block {
                let at_it = self.people.iter().any(|q| q.doing == Doing::At(Act::Split) && q.at().distance(spot.at) < 0.8 && q.talk.is_none_or(|t| t.passing));
                let p = &mut self.hearths.piles[k];
                let split = if at_it { (gone / SPLITTING).min(p.rounds).min(FULL - p.wood) } else { 0.0 };
                p.rounds -= split;
                p.wood += split;
            }
            let p = &mut self.hearths.piles[k];
            if NIGHT.contains(&minute) && p.at.distance(rover) > UNSEEN {
                if clock >= p.next && p.rounds < 1.0 {
                    // The mill's own neighbours never have long to wait.
                    p.next = clock + DAY * if Town::at(p.at) == Town::Stavewick { EVERY * 0.5 } else { EVERY };
                    if p.block.is_some() {
                        p.rounds = ROUNDS;
                    } else {
                        // With nothing to split them on they come split.
                        p.wood = (p.wood + ROUNDS).min(FULL);
                    }
                }
                if p.bare.is_some_and(|t| clock - t > COLD) {
                    self.lend(k);
                }
            }
        }
        self.mind_bundles();
    }

    /// A neighbour with plenty sends some round.
    fn lend(&mut self, to: usize) {
        let Some(them) = self.keeps_fire(to) else { return };
        let piles = &self.hearths.piles;
        let here = piles[to].at;
        let spare = |k: &usize| *k != to && Town::at(piles[*k].at) == Town::at(here) && piles[*k].wood > LOAN * 2.0;
        let lenders = (0..piles.len()).filter(spare).filter_map(|k| Some((k, self.keeps_fire(k)?)));
        let Some((from, who)) = lenders.min_by(|a, b| piles[a.0].at.distance(here).total_cmp(&piles[b.0].at.distance(here))) else { return };
        self.hearths.piles[from].wood -= LOAN;
        let p = &mut self.hearths.piles[to];
        p.wood += LOAN;
        p.bare = None;
        self.events.push(Event::Hearth(Lent(who, them, p.house)));
    }

    /// Bundles that have got to a pile, and those that have been left about.
    fn mind_bundles(&mut self) {
        let world = self.world.clone();
        let night = NIGHT.contains(&self.minute_of_day());
        let rover = self.rover.pos.xz();
        for tag in BUNDLES {
            let Some(i) = island::tagged(&self.items, tag) else { continue };
            let held = self.people.iter().any(|p| p.carrying == Some(i));
            let aboard = self.aboard(i);
            if aboard {
                self.hearths.rode.insert(tag);
            }
            let it = &mut self.items[i];
            let (at, home) = (it.pos, it.home.0);
            if held || aboard {
                continue;
            }
            if !it.carried {
                if at.distance(home) < 1.0 {
                    self.hearths.rode.remove(tag);
                } else if night && at.xz().distance(rover) > UNSEEN && home.xz().distance(rover) > UNSEEN {
                    it.send_home();
                }
                continue;
            }
            it.carried = false;
            // The pile may have been split onto or burned from since they let go.
            let Some(p) = self.hearths.piles.iter_mut().find(|p| p.at.distance(at.xz()) < 0.15 && (top(&world, p).y - at.y).abs() < 0.3) else {
                // Left in mid-air by somebody called away.
                it.wake();
                continue;
            };
            // On the pile it is just wood, and there is another where it came from.
            it.send_home();
            let (was, house) = (p.wood, p.house);
            p.wood = (was + BUNDLE).min(FULL);
            p.bare = None;
            if self.hearths.rode.remove(tag)
                && let Some(who) = self.nearest_grown(house, at.xz(), |_, _| true)
            {
                self.people[who].wave = 1.8;
                self.events.push(Event::Hearth(Warmed(who, house)));
                // Worth more to somebody with none, and for bringing it over the pass.
                self.put_in_book(who, 1 + (was < LOW) as u32 + if home.distance(at) > 400.0 { 2 } else { 0 });
            }
        }
    }

    /// Who in a settlement is nearly out, as a line on its board.
    pub fn wood_line(&self, town: Town) -> Option<String> {
        let short = (0..self.hearths.piles.len()).filter(|&k| Town::at(self.hearths.piles[k].at) == town && self.short_of_wood(k));
        let names: Vec<&str> = short.filter_map(|k| Some(self.people[self.keeps_fire(k)?].name)).collect();
        (!names.is_empty()).then(|| format!("Short of firewood: {}.", names.join(", ")))
    }

    /// How a pile stands, for whoever is looking at it.
    pub fn pile_lines(&self, k: usize) -> Vec<String> {
        let p = &self.hearths.piles[k];
        let mut lines = vec![match p.wood {
            w if w <= 0.0 => "None left, so no fire in the house.".to_string(),
            w if w < LOW => "Down to the last few sticks.".into(),
            w if w < 2.0 => "Enough for tonight.".into(),
            w => format!("Enough for {} evenings.", ["two", "three", "four", "five", "six"][(w as usize).min(6) - 2]),
        }];
        if p.rounds > 0.3 {
            lines.push("There is more by the block, still to split.".into());
        }
        lines
    }

    /// Whether there is a fire in a house, in words.
    pub fn stove_line(&self, house: usize) -> &'static str {
        if self.hearths.lit.contains(&house) {
            "There is a fire in the stove."
        } else if self.hearths.bare(house) {
            "The stove is out, and there is nothing to put in it."
        } else {
            "The stove is out."
        }
    }
}

/// What firewood has somebody doing, if that is what they are about.
pub fn line(game: &Game, who: usize) -> Option<String> {
    let (spot, _) = game.tasks.get(who).copied().flatten()?;
    let p = &game.people[who];
    let there = matches!(p.doing, Doing::At(_)) && p.at().distance(spot.at) < 1.5;
    if !there && p.doing != Doing::Walking {
        return None;
    }
    if spot.act == Act::Split {
        return Some(if there { "splitting firewood" } else { "going to split some firewood" }.into());
    }
    let cold = p.house.is_some_and(|h| game.hearths.bare(h)) && matches!(spot.act, Act::Warm | Act::Sit);
    cold.then(|| if there { "keeping warm at the village fire, with no wood for one at home" } else { "going down to the village fire, with no wood for one at home" }.into())
}
