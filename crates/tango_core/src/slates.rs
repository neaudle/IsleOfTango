// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Slates by the front doors. A household that is running short comes out and
//! chalks up what it could do with, and hangs a yellow cloth over it to be seen
//! from the road. It says nothing about who should see to it: the household goes
//! on seeing to it itself, and whoever reads it can help or go by.
//! Once there is enough in, somebody comes out again and wipes it.
//!
//! When it was the rover that brought what was asked for, somebody comes out to
//! where it is parked and sticks that house's own sticker on it. There is one to a
//! house, and it stays.
//!
//! For something else to ask for, add a `Want`, when it is wanted in `needs`, what
//! answers it in `Want::met_by`, and its chalk drawing in `slate_view.rs`.

use crate::cargo::ItemKind;
use crate::game::Game;
use crate::homes;
use crate::people::{Act, Doing, Resident, Spot, balance, heading_to};
use crate::rover::Rover;
use crate::woodpiles::idle;
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Half as wide and half as tall as a slate is, m.
pub const SIZE: Vec2 = Vec2::new(0.21, 0.27);
/// The middle of it, along the front wall from the middle of the door and up
/// from the floor, m. It goes between the door frame and the window.
const HANGS: Vec2 = Vec2::new(-0.87, 1.42);
/// Less than this and it is chalked up: lengths on the pile, and days of
/// supper in the larder. Twice as much and it is wiped.
const WOOD: f32 = 0.5;
const FOOD: f32 = 0.25;
/// Minutes of the day for going out to it.
const AWAKE: std::ops::Range<f32> = 390.0..1330.0;
/// Seconds between one person thinking of it and the next, how long it
/// takes them, and when they give up on getting there.
const ASK: f32 = 2.0;
const CHALKS: f32 = 4.5;
const WIPES: f32 = 2.2;
const LOST: f32 = 40.0;
/// How near the door the rover has to be for somebody to come out to it, m,
/// how long it has to have stood there, and how long they take over it, s.
const BY: f32 = 16.0;
const STOOD: f32 = 0.8;
const STICKS: f32 = 2.4;

/// What a household could do with.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Want {
    Wood,
    Food,
}

impl Want {
    pub fn met_by(self, kind: ItemKind) -> bool {
        match self {
            Want::Wood => matches!(kind, ItemKind::Driftwood | ItemKind::Peat),
            Want::Food => matches!(kind, ItemKind::Fish | ItemKind::Basket),
        }
    }
}

/// Where one hangs.
#[derive(Clone, Copy, Debug)]
pub struct Slate {
    pub house: usize,
    /// The middle of its face, and the way that looks.
    pub at: Vec3,
    pub out: Vec3,
    door: Vec2,
    /// Where to stand to write on it.
    spot: Spot,
}

impl Slate {
    /// One by every door with somebody living behind it.
    pub fn all(world: &World, people: &[Resident]) -> Vec<Slate> {
        let houses: std::collections::BTreeSet<usize> = people.iter().filter_map(|p| p.house).collect();
        let one = |house: usize| {
            let ob = &world.obstacles[house];
            let at = homes::out(ob, Vec2::new(HANGS.x, ob.half.z + 0.06), HANGS.y);
            // Out on the landing, a little to the door's side of it.
            let stand = homes::out(ob, Vec2::new(-0.5, ob.half.z + 0.72), 0.0).xz();
            Slate { house, at, out: ob.dir_to_world(Vec3::Z), door: homes::doorstep(ob), spot: Spot { at: stand, face: heading_to(at.xz() - stand), act: Act::Chalk } }
        };
        houses.into_iter().map(one).collect()
    }

    /// Where whoever is writing on it stands.
    pub fn stand(&self) -> Vec2 {
        self.spot.at
    }
}

/// A place on the rover for a sticker, in the frame of its body.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub at: Vec3,
    pub out: Vec3,
    /// Turned this far about that, radians, and half as big as this, m.
    pub turn: f32,
    pub half: f32,
}

/// The first go on the boards of the bed, from the front of it back: the rail across
/// the tail hides what is close to it from the driver. Then they go round the cream band
/// outside, and after that over the edges of the ones there are.
pub fn place(half: Vec3, bed_front: f32, n: usize) -> Place {
    const ACROSS: usize = 4;
    const ROWS: usize = 6;
    const FLANK: usize = 8;
    // Never quite straight, and never twice the same.
    let off = |salt: f32| ((n as f32 * 12.9898 + salt).sin() * 43_758.547).rem_euclid(1.0) * 2.0 - 1.0;
    let (front, back) = (bed_front - half.z, half.z);
    let pitch = Vec2::new((half.x * 2.0 - 0.05) / ACROSS as f32, (back - front - 0.05) / ROWS as f32);
    let bed = |k: usize, by: Vec2| {
        // Every other row from the other side.
        let (row, col) = (k / ACROSS, [1, 3, 0, 2][k % ACROSS]);
        let col = if row % 2 == 0 { col } else { ACROSS - 1 - col };
        let at = Vec2::new((col as f32 + 0.5 - ACROSS as f32 * 0.5) * pitch.x, front + 0.025 + (row as f32 + 0.5) * pitch.y) + by;
        Place { at: Vec3::new(at.x + off(1.0) * 0.005, half.y, at.y + off(2.0) * 0.006), out: Vec3::Y, turn: off(3.0) * 0.35, half: 0.042 }
    };
    let k = n.checked_sub(ACROSS * ROWS);
    match k {
        None => bed(n, Vec2::ZERO),
        Some(k) if k < FLANK * 2 => {
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let z = half.z - 0.05 - (k / 2) as f32 * (half.z * 2.0 - 0.1) / (FLANK - 1) as f32;
            Place { at: Vec3::new(side * half.x, half.y * 0.72, z), out: Vec3::X * side, turn: off(3.0) * 0.3, half: 0.024 }
        }
        Some(k) => {
            let k = (k - FLANK * 2) % (ACROSS * (ROWS - 1));
            bed(k, pitch * Vec2::new(if k % 2 == 0 { 0.4 } else { -0.4 }, 0.5))
        }
    }
}

/// One that is on the rover, in the order they went on.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Sticker {
    /// Whose it is.
    pub house: usize,
    /// Island seconds.
    pub when: f64,
}

/// Somebody who has come out to a slate, or to the rover.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Job {
    who: usize,
    house: usize,
    /// It is the rover they are out for.
    sticks: bool,
    /// Seconds since they set out, and at it.
    out: f32,
    on: f32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Slates {
    /// What is chalked up, by house.
    pub asks: BTreeMap<usize, Want>,
    pub stuck: Vec<Sticker>,
    /// Houses that owe the rover one.
    owed: Vec<usize>,
    jobs: Vec<Job>,
    ask: f32,
    /// Seconds the rover has been standing.
    stood: f32,
    #[serde(skip)]
    pub all: Arc<Vec<Slate>>,
}

impl Slates {
    pub fn busy(&self, who: usize) -> bool {
        self.jobs.iter().any(|j| j.who == who)
    }

    pub fn of(&self, house: usize) -> Option<&Slate> {
        self.all.iter().find(|s| s.house == house)
    }

    /// How much of it is chalked so far, or wiped, 0..1, if somebody is at it now.
    pub fn under_way(&self, house: usize) -> Option<f32> {
        let j = self.jobs.iter().find(|j| j.house == house && !j.sticks && j.on > 0.0)?;
        Some((j.on / if self.asks.contains_key(&house) { WIPES } else { CHALKS }).min(1.0))
    }

    /// The house whose sticker is under somebody's thumb this moment, on the rover but not yet stuck.
    pub fn pressing(&self) -> Option<usize> {
        self.jobs.iter().find(|j| j.sticks && j.on > STICKS * 0.35).map(|j| j.house)
    }

    /// Every house that anything here goes by, for the save to keep the address of.
    pub(crate) fn homes(&self) -> impl Iterator<Item = usize> {
        let stuck = self.stuck.iter().map(|s| s.house);
        self.asks.keys().copied().chain(stuck).chain(self.owed.iter().copied()).chain(self.jobs.iter().map(|j| j.house))
    }

    /// Houses have other numbers than when this was saved.
    pub(crate) fn rehouse(&mut self, house: impl Fn(usize) -> Result<usize, &'static str>) -> Result<(), String> {
        self.asks = std::mem::take(&mut self.asks).into_iter().map(|(h, w)| Ok((house(h)?, w))).collect::<Result<_, &str>>()?;
        let mut all: Vec<&mut usize> = self.owed.iter_mut().collect();
        all.extend(self.stuck.iter_mut().map(|s| &mut s.house));
        all.extend(self.jobs.iter_mut().map(|j| &mut j.house));
        for h in all {
            *h = house(*h)?;
        }
        Ok(())
    }
}

/// Where to stand to put a sticker there on a rover, coming from here: whichever side of it is nearer.
fn beside(p: &Resident, rover: &Rover, sticker: Vec3) -> Spot {
    let (middle, fwd, side, half) = balance::footprint(rover);
    let near = if (p.at() - middle).dot(side) < 0.0 { -1.0 } else { 1.0 };
    let along = (sticker.xz() - middle).dot(fwd).clamp(-half.y, half.y);
    let at = middle + side * near * (half.x + p.radius() + 0.1) + fwd * along;
    Spot { at, face: heading_to(sticker.xz() - at), act: Act::Stick }
}

impl Game {
    /// What a household could do with, given what its slate says already.
    pub fn needs(&self, house: usize) -> Option<Want> {
        let says = self.slates.asks.get(&house).copied();
        let short = |want: Want, left: f32, low: f32| (left < if says == Some(want) { low * 2.0 } else { low }).then_some(want);
        let wood = self.woodpiles.left(house).and_then(|left| short(Want::Wood, left, WOOD));
        let food = self.supper.of(house).and_then(|k| short(Want::Food, self.supper.larders[k] / self.supper.kitchens[k].eats, FOOD));
        // What is up stays up until there is some.
        [wood, food].into_iter().flatten().find(|w| Some(*w) == says).or(food).or(wood)
    }

    /// Everything about them that follows from the island.
    pub(crate) fn hang_slates(&mut self) {
        self.slates.all = Slate::all(&self.world, &self.people).into();
    }

    /// On an island just opened, whoever has been short a while has chalked it up already.
    pub(crate) fn chalk_up(&mut self) {
        let all = self.slates.all.clone();
        self.slates.asks = all.iter().filter_map(|s| Some((s.house, self.needs(s.house)?))).collect();
    }

    /// The rover has brought this, and it is in.
    pub(crate) fn answered(&mut self, kind: ItemKind, house: usize) {
        let s = &mut self.slates;
        let asked = s.asks.get(&house).is_some_and(|w| w.met_by(kind));
        if asked && !s.owed.contains(&house) && !s.stuck.iter().any(|k| k.house == house) {
            s.owed.push(house);
        }
    }

    /// Where the next sticker goes, on this rover as it stands.
    fn next_place(&self) -> Vec3 {
        let r = &self.rover;
        let to = place(r.spec.body_half, r.spec.bed_front, self.slates.stuck.len());
        r.pos + r.rot * (r.spec.body_offset + to.at)
    }

    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_slates(&mut self, minute: f32, dt: f32) {
        let r = &self.rover;
        let still = r.vel.length() < 0.15 && r.up().y > 0.8 && !r.swimming();
        self.slates.stood = if still { self.slates.stood + dt } else { 0.0 };
        let mut jobs = std::mem::take(&mut self.slates.jobs);
        jobs.retain_mut(|j| self.see_to_slate(j, dt));
        self.slates.jobs = jobs;
        self.slates.ask -= dt;
        if self.slates.ask > 0.0 {
            return;
        }
        self.slates.ask = ASK;
        self.bring_sticker(still);
        if AWAKE.contains(&minute) {
            self.send_to_slate();
        }
    }

    /// Whoever of this household could step outside for a minute. Children are as good at it as anybody.
    fn at_hand(&self, house: usize) -> Option<usize> {
        let fit = |p: &Resident| p.house == Some(house) && p.guest.is_none() && p.after().is_none() && idle(p) && matches!(p.doing, Doing::Indoors | Doing::Walking) && p.at().distance(p.door) < 25.0;
        let some = (0..self.people.len()).filter(|&i| fit(&self.people[i]) && !self.engaged(i));
        // Children first.
        some.min_by_key(|&i| !self.people[i].young)
    }

    fn send_to_slate(&mut self) {
        let all = self.slates.all.clone();
        let stale = |s: &&Slate| self.needs(s.house) != self.slates.asks.get(&s.house).copied() && !self.slates.jobs.iter().any(|j| j.house == s.house);
        let Some((slate, who)) = all.iter().filter(stale).find_map(|s| Some((s, self.at_hand(s.house)?))) else { return };
        self.people[who].draw_to(slate.spot, slate.at);
        self.slates.jobs.push(Job { who, house: slate.house, sticks: false, out: 0.0, on: 0.0 });
    }

    /// Out to the rover with a sticker, if it has stopped for long enough.
    fn bring_sticker(&mut self, still: bool) {
        if !still || self.slates.stood < STOOD || self.slates.jobs.iter().any(|j| j.sticks) {
            return;
        }
        let at = self.rover.pos;
        let by = |h: &usize| self.slates.of(*h).is_some_and(|s| s.door.distance(at.xz()) < BY && (s.at.y - at.y).abs() < 4.0);
        let Some((house, who)) = self.slates.owed.iter().copied().filter(by).find_map(|h| Some((h, self.at_hand(h)?))) else { return };
        let to = self.next_place();
        let spot = beside(&self.people[who], &self.rover, to);
        if !self.people[who].can_stand(&self.world, spot.at) {
            return;
        }
        self.people[who].draw_to(spot, to);
        self.slates.jobs.push(Job { who, house, sticks: true, out: 0.0, on: 0.0 });
    }

    /// How somebody is getting on with it. Whether they go on.
    fn see_to_slate(&mut self, j: &mut Job, dt: f32) -> bool {
        let act = if j.sticks { Act::Stick } else { Act::Chalk };
        let p = &self.people[j.who];
        let Some(spot) = p.drawn.filter(|s| s.act == act) else { return false };
        // It has driven off, or been shoved.
        let gone = j.sticks && (self.slates.stood == 0.0 || self.next_place().distance(p.hands_go().unwrap_or(Vec3::ZERO)) > 0.12);
        j.out += dt;
        if gone || p.sheltering || j.out > LOST {
            self.people[j.who].drawn = None;
            return false;
        }
        if p.doing != Doing::At(act) || p.at().distance(spot.at) > 0.4 || p.talk.is_some_and(|t| !t.passing()) {
            return true;
        }
        j.on += dt;
        let says = self.slates.asks.get(&j.house).copied();
        if j.on < if j.sticks { STICKS } else if says.is_some() { WIPES } else { CHALKS } {
            return true;
        }
        if j.sticks {
            self.slates.stuck.push(Sticker { house: j.house, when: self.clock });
            self.slates.owed.retain(|h| *h != j.house);
            self.people[j.who].thank_rover();
        } else if says.is_some() {
            self.slates.asks.remove(&j.house);
            // Short of something else as well: it goes up in place of it.
            if self.needs(j.house).is_some() {
                j.on = f32::MIN_POSITIVE;
                return true;
            }
        } else if let Some(want) = self.needs(j.house) {
            self.slates.asks.insert(j.house, want);
        }
        self.people[j.who].drawn = None;
        false
    }
}
