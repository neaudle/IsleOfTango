// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the sea brings in, and what becomes of it.
//!
//! Every high tide leaves something along the shores of the two islands,
//! more of it the harder it blows. Edda walks the tideline at Wrack Sands
//! (`island/households/tide_house.rs`) and builds whatever she finds there
//! into a whale. She does not get to the other beaches. What lands on those
//! lies until somebody carries it to her, or until the sea thinks better of
//! it and tries another beach, so the whale gets finished in the end and
//! gets finished a good deal sooner with help.
//!
//! Each piece is an ordinary loose thing (`cargo`) with a place of its own
//! on the whale. One that has been built in holds up against a nudge and
//! not against a ram, and a loose one that ends up in the water goes back
//! out with it.

use crate::cargo::{Item, ItemKind};
use crate::game::events::DriftEvent::{Beached, Dislodged, Placed, Taken, Whole};
use crate::game::{Event, Game};
use crate::inspect::{Card, cap, who};
use crate::noise::rand01;
use crate::people::{Chore, Put};
use crate::tide;
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const EDDA: &str = "Edda";
pub const SANDS: &str = "Wrack Sands";
/// Where a thing is while the sea has it.
pub const AWAY: Vec3 = Vec3::new(60.0, -40.0, 60.0);

/// How long before high water a thing comes into sight, island seconds, and
/// how far out, m.
const COMING: f64 = 45.0 * 60.0;
const OUT: f32 = 34.0;
/// The height above high water that the last wave leaves things at, m.
const LINE: f32 = 0.22;
/// No more than this many things lie about the shores at once.
const PLENTY: usize = 5;
/// Tides a thing lies on a far beach before the sea has it back, and how far
/// off the rover has to be, m.
const LEFT: i64 = 6;
const UNSEEN: f32 = 120.0;
/// A wind that takes a finished whale apart, m/s.
const GALE: f32 = 8.0;
/// How hard a built-in piece can be leant on before it goes, N per kg.
const HOLDS: f32 = 90.0;

/// A beach that things come in on: a spot up on its sand, the way down to
/// the water, and how far to either side they land, m.
struct Strand {
    from: Vec2,
    sea: Vec2,
    wide: f32,
}

/// Edda's own is the first. The others are the village sands, Cinder Strand,
/// Lantern Point and the landing on the Low Island.
const STRANDS: [Strand; 5] = [
    Strand { from: Vec2::new(2912.0, 2562.0), sea: Vec2::new(0.0, 1.0), wide: 11.0 },
    Strand { from: Vec2::new(2690.0, 2512.0), sea: Vec2::new(0.2, 0.98), wide: 7.0 },
    Strand { from: Vec2::new(2622.0, 601.0), sea: Vec2::new(0.0, -1.0), wide: 9.0 },
    Strand { from: Vec2::new(1258.0, 2700.0), sea: Vec2::new(-1.0, 0.0), wide: 8.0 },
    Strand { from: Vec2::new(5156.0, 2450.0), sea: Vec2::new(-1.0, 0.0), wide: 9.0 },
];

/// Where a piece goes on the whale: how far back from the nose, m, and
/// which side (-1 or 1).
#[derive(Clone, Copy, Debug)]
pub enum Part {
    Rib(f32, f32),
    Eye(f32),
    /// Hung from the backbone.
    Hung(f32),
}

pub struct Piece {
    /// What saves call it. For good.
    pub tag: &'static str,
    pub kind: ItemKind,
    pub part: Part,
    strand: usize,
    /// How it begins: already in the whale, already on its beach, or out at sea.
    first: Fate,
    /// What there is to notice about it.
    pub note: &'static str,
}

const fn piece(tag: &'static str, kind: ItemKind, part: Part, strand: usize, first: Fate, note: &'static str) -> Piece {
    Piece { tag, kind, part, strand, first, note }
}

/// In the order the sea gives them up.
pub const PIECES: [Piece; 17] = {
    use Fate::{Ashore, Built, Sea};
    use ItemKind::{Bottle, Buoy, Driftwood};
    use Part::{Eye, Hung, Rib};
    [
        piece("drift-log-a", Driftwood, Rib(0.7, -1.0), 0, Built, "Silver all the way through, and as light as it looks."),
        piece("drift-log-b", Driftwood, Rib(0.7, 1.0), 0, Built, "There is a rusted staple in one end. It was a fence once."),
        piece("drift-log-c", Driftwood, Rib(1.45, -1.0), 0, Built, "Shipworm has been through it from end to end, very neatly."),
        piece("drift-log-d", Driftwood, Rib(1.45, 1.0), 1, Ashore, "It has a bend in it just like a rib."),
        piece("drift-bottle-a", Bottle, Hung(1.1), 1, Ashore, "\"hello? testing. if this floats, write back.   saltlick\""),
        piece("drift-buoy-a", Buoy, Eye(-1.0), 0, Ashore, "The name of a boat has nearly worn off it. Something something Rose."),
        piece("drift-log-e", Driftwood, Rib(2.2, -1.0), 2, Ashore, "No tree on either island grows this straight. It has come a long way."),
        piece("drift-log-f", Driftwood, Rib(2.2, 1.0), 0, Sea, "One side is charred. Somebody sat round this."),
        piece("drift-bottle-b", Bottle, Hung(1.85), 3, Sea, "\"it floats! found yours in the kelp. i had a whole day of nothing and then this.   moth\""),
        piece("drift-log-g", Driftwood, Rib(2.95, -1.0), 4, Sea, "Goose barnacles have been living on it, and have moved out."),
        piece("drift-log-h", Driftwood, Rib(2.95, 1.0), 1, Sea, "Half of somebody's initials are cut in it. The sea has the other half."),
        piece("drift-bottle-c", Bottle, Hung(2.6), 0, Sea, "\"moth!! what can you see from your side? i can see one light and i have decided it is yours.   saltlick\""),
        piece("drift-buoy-b", Buoy, Eye(1.0), 2, Sea, "It is a different make from the other one, which gives a whale a certain look."),
        piece("drift-log-i", Driftwood, Rib(3.7, -1.0), 3, Sea, "It smells faintly of oranges, and nobody could tell you why."),
        piece("drift-bottle-d", Bottle, Hung(3.35), 4, Sea, "\"that is the lamp on the landing. mine is the small one left of it. i will blink it twice on sunday.   moth\""),
        piece("drift-log-j", Driftwood, Rib(3.7, 1.0), 1, Sea, "Polished like a banister. Somebody would miss this, if it were anybody's."),
        piece("drift-bottle-e", Bottle, Hung(0.35), 0, Sea, "\"saw it. blinked back. do not tell me your real name yet.   saltlick\""),
    ]
};

/// Where the whale stands.
#[derive(Clone, Copy, Debug)]
pub struct Yard {
    /// The tip of its nose, on the ground, and the way its backbone runs.
    pub nose: Vec2,
    pub back: Vec2,
}

/// How far apart the feet of its jaw stand, either side of the middle, m.
pub const JAW: f32 = 0.74;
/// Its length from the nose to the root of its tail, m.
pub const LONG: f32 = 5.2;

/// How high the backbone runs, so far back from the nose, m.
pub fn ridge(s: f32) -> f32 {
    1.15 - 0.02 * s * s
}

/// How far out the ribs stand there, m.
fn girth(s: f32) -> f32 {
    0.64 - 0.012 * s * s
}

impl Yard {
    /// Where it is, if this is the island that has one.
    pub fn find(world: &World) -> Option<Yard> {
        world.place_named(SANDS)?;
        Some(Yard { nose: Vec2::new(2908.0, 2556.5), back: Vec2::X })
    }

    /// A spot under the backbone.
    pub fn along(&self, s: f32) -> Vec2 {
        self.nose + self.back * s
    }

    /// The middle of its ribs.
    pub fn middle(&self, world: &World) -> Vec3 {
        let at = self.along(2.0);
        Vec3::new(at.x, world.height(at.x, at.y) + 0.6, at.y)
    }

    /// A spot outside the ribs, so far clear of them.
    pub fn beside(&self, s: f32, clear: f32) -> Vec2 {
        self.along(s) + self.back.perp() * (girth(s) + clear)
    }

    /// Where Edda stops to look the tideline over.
    pub fn beat(&self) -> [Vec2; 3] {
        [-8.0, 2.0, 13.0].map(|s| self.along(s) + Vec2::Y * 8.0)
    }

    /// Where a piece goes: its middle, how it lies, and where somebody
    /// stands to put it there.
    pub fn slot(&self, world: &World, part: Part, half: Vec3) -> (Vec3, Quat, Vec2) {
        let out = |side: f32| self.back.perp() * side;
        let on = |at: Vec2, up: f32| Vec3::new(at.x, world.height(at.x, at.y) + up, at.y);
        let spine = |s: f32| {
            let mid = self.along(s);
            Vec3::new(mid.x, world.height(mid.x, mid.y) + ridge(s), mid.y)
        };
        match part {
            Part::Rib(s, side) => {
                // Dug in at the foot and leant on the backbone, each just
                // clear of its opposite number.
                let foot = on(self.along(s) + out(side) * girth(s), -0.1);
                let rest = spine(s) + Vec3::new(self.back.x, 0.0, self.back.y) * side * (half.x + 0.01);
                let up = (rest - foot).normalize();
                let at = foot + up * half.z;
                (at, Quat::from_rotation_arc(Vec3::Z, up), self.along(s) + out(side) * (girth(s) + 0.7))
            }
            Part::Eye(side) => {
                // On a peg on the outside of the jaw.
                let foot = on(self.along(0.0) + out(side) * JAW, 0.0);
                let at = foot.lerp(spine(0.0), 0.48) + Vec3::new(out(side).x, 0.0, out(side).y) * (half.x + 0.05);
                (at, Quat::from_rotation_y(-self.back.y.atan2(self.back.x)), self.along(-0.15) + out(side) * (JAW + 0.65))
            }
            Part::Hung(s) => {
                let at = spine(s) - Vec3::Y * (half.y + 0.07);
                (at, Quat::from_rotation_y(s * 2.4), self.along(s) + out(-1.0) * (girth(s) + 0.45))
            }
        }
    }
}

/// What has become of one piece.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Fate {
    #[default]
    Sea,
    /// On its way in, in sight of the beach.
    Adrift,
    /// Out in the world like anything else.
    Ashore,
    /// Part of the whale.
    Built,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Bit {
    pub fate: Fate,
    strand: usize,
    /// The high water it comes in on, or came in on.
    tide: i64,
    /// Where that leaves it.
    to: [f32; 2],
    /// The rover has had it aboard since.
    #[serde(default)]
    rode: bool,
    /// The rover had it out of the whale: bringing it back is no present.
    #[serde(default)]
    pulled: bool,
}

pub struct Drift {
    pub yard: Option<Yard>,
    /// One for each of `PIECES`, with its place in the game's list of things.
    pub bits: Vec<Bit>,
    items: Vec<Option<usize>>,
    /// Edda, by her place in the game's list of people.
    pub who: Option<usize>,
    /// The next high water to bring anything.
    next: i64,
    /// It has all its ribs and both its eyes.
    pub whole: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Saved {
    #[serde(default)]
    pieces: BTreeMap<String, Bit>,
    #[serde(default)]
    next: i64,
    #[serde(default)]
    whole: bool,
}

/// Where on a beach the water would leave something this time.
fn landing(world: &World, strand: &Strand, across: f32) -> Option<Vec2> {
    let from = strand.from + strand.sea.perp() * across;
    let mut last = world.land_height(from.x, from.y);
    for k in 1..160 {
        let p = from + strand.sea * (k as f32 * 0.25);
        let h = world.land_height(p.x, p.y);
        if last > LINE && h <= LINE {
            return Some(p);
        }
        last = h;
    }
    None
}

/// How a thing lies where the last wave let go of it: along the beach.
fn lie(world: &World, piece: &Piece, strand: &Strand, at: Vec2, turn: f32) -> Item {
    let mut it = Item::on_ground(piece.kind, world, at.x, at.y, strand.sea.y.atan2(strand.sea.x) + turn);
    if piece.kind == ItemKind::Bottle {
        // On its side.
        it.pos += it.rot * Vec3::Y * (it.half.x - it.half.y);
        it.rot *= Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    }
    it
}

/// Not everything comes in quite square to the waves.
fn skew(k: usize, tide: i64) -> f32 {
    (rand01(k as i32, tide as i32, 0x71de) - 0.5) * 0.9
}

impl Drift {
    pub fn new(world: &World, clock: f64) -> Drift {
        let yard = Yard::find(world);
        let next = tide::next_high(clock + COMING);
        let mut drift = Drift { yard, bits: Vec::new(), items: vec![None; PIECES.len()], who: None, next, whole: false };
        if yard.is_some() {
            for (k, p) in PIECES.iter().enumerate() {
                let mut bit = Bit { fate: p.first, strand: p.strand, tide: next - 1, ..Bit::default() };
                if p.first == Fate::Ashore {
                    match drift.berth(world, k, p.strand, bit.tide, &[]) {
                        Some(to) => bit.to = to.to_array(),
                        None => bit.fate = Fate::Sea,
                    }
                }
                drift.bits.push(bit);
            }
        }
        drift
    }

    pub fn save(&self) -> Saved {
        let pieces = PIECES.iter().zip(&self.bits).map(|(p, b)| (p.tag.to_string(), *b)).collect();
        Saved { pieces, next: self.next, whole: self.whole }
    }

    /// A save from before there was any of this begins like a new game.
    pub fn restore(&mut self, saved: &Saved) {
        if saved.pieces.is_empty() {
            return;
        }
        for (p, b) in PIECES.iter().zip(&mut self.bits) {
            if let Some(s) = saved.pieces.get(p.tag) {
                *b = Bit { strand: s.strand % STRANDS.len(), ..*s };
            }
        }
        (self.next, self.whole) = (saved.next, saved.whole);
    }

    /// Which piece this thing is.
    pub fn of(&self, item: usize) -> Option<usize> {
        self.items.iter().position(|&i| i == Some(item))
    }

    fn built(&self, part: impl Fn(Part) -> bool) -> (usize, usize) {
        let all = PIECES.iter().zip(&self.bits).filter(|(p, _)| part(p.part));
        all.fold((0, 0), |(have, of), (_, b)| (have + (b.fate == Fate::Built) as usize, of + 1))
    }

    fn complete(&self) -> bool {
        let (have, of) = self.built(|p| !matches!(p, Part::Hung(_)));
        of > 0 && have == of
    }

    /// Somewhere on a beach with nothing on it yet.
    fn berth(&self, world: &World, k: usize, strand: usize, tide: i64, taken: &[Vec2]) -> Option<Vec2> {
        let s = &STRANDS[strand];
        (0..12)
            .filter_map(|n| landing(world, s, (rand01(k as i32 + n * 31, tide as i32, 0x5ea) * 2.0 - 1.0) * s.wide))
            .find(|at| {
                let others = self.bits.iter().filter(|b| matches!(b.fate, Fate::Adrift | Fate::Ashore)).map(|b| Vec2::from(b.to));
                others.chain(taken.iter().copied()).all(|p| p.distance(*at) > 1.6) && world.obstacles_near(at.x, at.y).all(|o| o.centre.xz().distance(*at) > o.half.xz().length() + 0.8)
            })
    }
}

impl Game {
    /// Keep up with everything the sea has had a hand in, for one step.
    pub(crate) fn step_drift(&mut self) {
        let Some(yard) = self.drift.yard else { return };
        let world = self.world.clone();
        for (k, p) in PIECES.iter().enumerate() {
            if self.drift.items[k].is_none_or(|i| self.items.get(i).is_none_or(|it| it.tag != p.tag)) {
                self.drift.items[k] = crate::island::tagged(&self.items, p.tag);
            }
        }
        if self.drift.who.is_none_or(|i| self.people.get(i).is_none_or(|p| p.name != EDDA)) {
            self.drift.who = self.people.iter().position(|p| p.name == EDDA);
        }
        while tide::high(self.drift.next) - COMING <= self.clock {
            self.turn_tide(&world, yard);
        }
        for (k, piece) in PIECES.iter().enumerate() {
            let Some(i) = self.drift.items[k] else { continue };
            match self.drift.bits[k].fate {
                Fate::Sea => {
                    let it = &mut self.items[i];
                    (it.pos, it.vel, it.ang, it.carried, it.planted) = (AWAY, Vec3::ZERO, Vec3::ZERO, true, false);
                }
                Fate::Adrift => self.float_in(&world, k, i),
                Fate::Ashore => self.mind_wrack(&world, yard, k, i),
                Fate::Built => {
                    let held = self.arm.held.is_some_and(|h| h.item == i);
                    let it = &mut self.items[i];
                    if held || it.planted && it.strain > HOLDS * it.mass {
                        it.planted = false;
                        it.wake();
                        self.drift.bits[k].fate = Fate::Ashore;
                        self.drift.bits[k].pulled = true;
                        self.drift.whole = false;
                        self.events.push(Event::Drift(Dislodged(i)));
                        // She saw that.
                        let at = it.pos;
                        let Some(w) = self.drift.who else { continue };
                        if let Some(p) = self.people.get_mut(w).filter(|p| p.outdoors() && p.pos.distance(at) < 25.0) {
                            p.saw_broken(w, at, self.clock, &mut self.events);
                        }
                    } else if !it.planted {
                        let (at, rot, _) = yard.slot(&world, piece.part, it.half);
                        (it.pos, it.rot, it.vel, it.ang) = (at, rot, Vec3::ZERO, Vec3::ZERO);
                        (it.carried, it.planted, it.asleep) = (false, true, true);
                    }
                }
            }
        }
    }

    /// What comes in on the next high water, and what the last one had away.
    fn turn_tide(&mut self, world: &World, yard: Yard) {
        let n = self.drift.next;
        self.drift.next += 1;
        let blow = self.weather.wind(tide::high(n)).length();
        let far = |at: Vec2| self.rover.pos.xz().distance(at) > UNSEEN;
        // A gale on top of a finished whale: a rib of it is anybody's.
        let mut lost: Vec<usize> = Vec::new();
        if self.drift.whole && blow > GALE && far(yard.nose) {
            let ribs: Vec<usize> = (0..PIECES.len()).filter(|&k| matches!(PIECES[k].part, Part::Rib(..))).collect();
            lost.push(ribs[(rand01(n as i32, 3, 0x9a1e) * ribs.len() as f32) as usize % ribs.len()]);
        }
        // What nobody has come for.
        for (k, b) in self.drift.bits.iter().enumerate() {
            let lies = self.drift.items[k].map(|i| &self.items[i]).filter(|it| !it.carried);
            if b.fate == Fate::Ashore && b.strand != 0 && !b.rode && n - b.tide >= LEFT && lies.is_some_and(|it| it.pos.xz().distance(b.to.into()) < 1.0 && far(it.pos.xz())) {
                lost.push(k);
            }
        }
        for &k in &lost {
            self.give_back(k);
        }
        let about = self.drift.bits.iter().filter(|b| matches!(b.fate, Fate::Ashore | Fate::Adrift) && !b.rode).count();
        let brings = 1 + (blow > 5.0) as usize + (blow > GALE) as usize;
        let taken: Vec<Vec2> = self.items.iter().filter(|it| !it.carried).map(|it| it.pos.xz()).collect();
        for _ in 0..brings.min(PLENTY.saturating_sub(about)) {
            let Some(k) = (0..self.drift.bits.len()).find(|k| self.drift.bits[*k].fate == Fate::Sea && !lost.contains(k)) else { break };
            let strand = self.drift.bits[k].strand;
            let Some(to) = self.drift.berth(world, k, strand, n, &taken) else { break };
            self.drift.bits[k] = Bit { fate: Fate::Adrift, strand, tide: n, to: to.to_array(), ..Bit::default() };
        }
    }

    /// Out it goes again, to come in on another beach.
    fn give_back(&mut self, k: usize) {
        let bit = &mut self.drift.bits[k];
        (bit.fate, bit.rode, bit.pulled, bit.strand) = (Fate::Sea, false, false, (bit.strand + 1) % STRANDS.len());
        self.drift.whole = self.drift.complete();
        if let Some(i) = self.drift.items[k] {
            self.events.push(Event::Drift(Taken(i)));
        }
    }

    /// The sea has a loose thing, if it is one of these.
    pub(crate) fn lost_at_sea(&mut self, item: usize) -> bool {
        let Some(k) = self.drift.of(item) else { return false };
        if self.arm.held.is_some_and(|h| h.item == item) {
            self.arm.open();
        }
        self.give_back(k);
        true
    }

    /// Riding in on the top of the tide.
    fn float_in(&mut self, world: &World, k: usize, i: usize) {
        let bit = self.drift.bits[k];
        let (piece, strand) = (&PIECES[k], &STRANDS[bit.strand]);
        let to = Vec2::from(bit.to);
        let left = ((tide::high(bit.tide) - self.clock) / COMING) as f32;
        let ends = lie(world, piece, strand, to, skew(k, bit.tide));
        let it = &mut self.items[i];
        (it.vel, it.ang) = (Vec3::ZERO, Vec3::ZERO);
        if left <= 0.0 {
            (it.pos, it.rot, it.carried, it.asleep) = (ends.pos, ends.rot, false, true);
            self.drift.bits[k].fate = Fate::Ashore;
            self.events.push(Event::Drift(Beached(i)));
            return;
        }
        // Up on each wave and back a little, with the tide under it.
        let t = (self.clock / 30.0) as f32 + k as f32 * 2.1;
        let off = left.min(1.0) * OUT + 0.22 * (t * 1.1).sin() * left.min(0.1) * 10.0;
        let at = to + strand.sea * off + strand.sea.perp() * (0.5 * (t * 0.23).sin() * left);
        let afloat = world.water_level(at.x, at.y) + 0.02 + 0.045 * (t * 1.7).sin();
        let ashore = world.land_height(at.x, at.y) + it.half.x.min(it.half.y);
        let swing = Quat::from_rotation_y(0.5 * (t * 0.31).sin() * left.min(0.3) * 3.0) * Quat::from_rotation_x(0.06 * (t * 1.3).sin());
        (it.pos, it.rot, it.carried) = (Vec3::new(at.x, afloat.max(ashore), at.y), swing * ends.rot, true);
    }

    /// Loose on a beach, on a rack, in the water or in somebody's arms.
    fn mind_wrack(&mut self, world: &World, yard: Yard, k: usize, i: usize) {
        let (aboard, holder) = (self.aboard(i), self.people.iter().position(|p| p.carrying == Some(i)));
        let bit = &mut self.drift.bits[k];
        let it = &mut self.items[i];
        if it.pos.distance(AWAY) < 1.0 {
            // A new game, or a save that has it on the beach before it was drawn.
            let lies = lie(world, &PIECES[k], &STRANDS[bit.strand], bit.to.into(), skew(k, bit.tide));
            (it.pos, it.rot, it.carried, it.asleep) = (lies.pos, lies.rot, false, true);
        }
        bit.rode |= aboard;
        if holder.is_some() {
            return;
        }
        let (at, rot, _) = yard.slot(world, PIECES[k].part, it.half);
        if it.carried {
            if it.pos.distance(at) > 0.05 {
                // Let go of half way there.
                it.carried = false;
                it.wake();
                return;
            }
            // Set in its place.
            let rode = std::mem::take(&mut bit.rode) & !std::mem::take(&mut bit.pulled);
            bit.fate = Fate::Built;
            (it.pos, it.rot, it.carried, it.planted, it.asleep) = (at, rot, false, true, true);
            let Some(w) = self.drift.who else { return };
            self.events.push(Event::Drift(Placed(w, i, rode)));
            if rode {
                self.people[w].wave = 2.4;
                self.face.glad = self.face.glad.max(2.5);
            }
            if !self.drift.whole && self.drift.complete() {
                self.drift.whole = true;
                self.events.push(Event::Drift(Whole(w)));
            }
            return;
        }
        // Afloat with nobody by it, it goes the way it came.
        let deep = world.water_level(it.pos.x, it.pos.z) - world.land_height(it.pos.x, it.pos.z);
        if deep > 0.25 && it.pos.y < world.water_level(it.pos.x, it.pos.z) + 0.2 && !aboard && it.pos.distance(self.rover.pos) > 25.0 {
            self.give_back(k);
        }
    }

    /// Edda has a place for everything that turns up within her reach.
    pub(crate) fn plan_wrack(&mut self) {
        let (Some(yard), Some(who)) = (self.drift.yard, self.drift.who) else { return };
        let Some(edda) = self.people.get(who).filter(|p| p.outdoors()) else { return };
        for (k, bit) in self.drift.bits.iter().enumerate() {
            let Some(i) = self.drift.items[k].filter(|_| bit.fate == Fate::Ashore) else { continue };
            let it = &self.items[i];
            let hers = edda.carrying == Some(i);
            if !hers && (it.carried || it.pos.xz().distance(edda.at()) > 20.0 || it.pos.xz().distance(yard.nose) > 60.0) {
                continue;
            }
            let (at, lie, stand) = yard.slot(&self.world, PIECES[k].part, it.half);
            self.chores.push(Chore { who, item: i, to: Put::Shelf { at, stand, lie }, shelved: false });
        }
    }

    /// Put things as they would be for trying something out: every piece in
    /// its place but the last few.
    pub fn build_whale(&mut self, short: usize) {
        let n = self.drift.bits.len();
        for (k, bit) in self.drift.bits.iter_mut().enumerate() {
            bit.fate = if k + short < n { Fate::Built } else { Fate::Sea };
        }
        self.drift.whole = self.drift.complete();
        self.step_drift();
    }

    /// The next thing in, starting from out in the bay now. Returns where it will land.
    pub fn bring_in(&mut self) -> Option<Vec2> {
        let n = tide::next_high(self.clock);
        let k = self.drift.bits.iter().position(|b| b.fate == Fate::Sea)?;
        let to = self.drift.berth(&self.world, k, 0, n, &[])?;
        self.drift.bits[k] = Bit { fate: Fate::Adrift, strand: 0, tide: n, to: to.to_array(), ..Bit::default() };
        self.clock = self.clock.max(tide::high(n) - COMING);
        Some(to)
    }
}

/// A piece somebody might go out of their way for: lying on a beach that
/// nobody walks, with nobody's hands on it.
pub fn unclaimed(game: &Game) -> impl Iterator<Item = usize> + '_ {
    game.drift.bits.iter().enumerate().filter(|(_, b)| b.fate == Fate::Ashore && b.strand != 0 && !b.rode).filter_map(|(k, _)| game.drift.items[k]).filter(|&i| !game.aboard(i))
}

/// What there is to say about one of them.
pub fn about(game: &Game, item: usize, card: &mut Card) {
    let Some(k) = game.drift.of(item) else { return };
    let piece = &PIECES[k];
    card.about.push(if piece.kind == ItemKind::Bottle { format!("The note says {}", piece.note) } else { piece.note.into() });
    let Some(w) = game.drift.who.filter(|_| game.drift.bits[k].fate != Fate::Built) else { return };
    let seen = game.world.place_named(SANDS).is_some_and(|j| game.found[j].is_some());
    card.about.push(if seen {
        let part = match piece.part {
            Part::Rib(..) => "It would make a rib for the whale.",
            Part::Eye(_) => "It would make an eye for the whale.",
            Part::Hung(_) => "There is room for it in the whale.",
        };
        format!("{part} Leave it anywhere near {} on {SANDS}.", who(game, w))
    } else {
        format!("Somebody at {SANDS}, below the Bay Road on the far side of the bay, is collecting these.")
    });
}

/// The thing on Wrack Sands.
pub fn whale_card(game: &Game, card: &mut Card) {
    let (ribs, of) = game.drift.built(|p| matches!(p, Part::Rib(..)));
    let (eyes, _) = game.drift.built(|p| matches!(p, Part::Eye(_)));
    let (notes, _) = game.drift.built(|p| matches!(p, Part::Hung(_)));
    card.title = if game.drift.whole { "The whale".into() } else { "Most of a whale".into() };
    card.kind = "Whatever the tide left, leant together".into();
    let eyes = match eyes {
        0 => "no eyes",
        1 => "one eye",
        _ => "both eyes",
    };
    card.now.push(format!("{ribs} of {of} ribs and {eyes}."));
    match notes {
        0 => {}
        1 => card.now.push("There is a bottle hanging in its belly with a note in it.".into()),
        n => card.now.push(format!("There are {n} bottles hanging in its belly, each with a note in it.")),
    }
    if let Some(w) = game.drift.who {
        card.about.push(format!("{} builds it out of what comes in along here, and does not get to the other beaches.", cap(&who(game, w))));
    }
    card.about.push(if game.drift.whole { "There is a lamp in it after dark. A bad enough night will have a rib off it again.".into() } else { "She means to hang a lamp in it when it has all its bones.".into() });
}
