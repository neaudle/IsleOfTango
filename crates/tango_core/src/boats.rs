// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Boats that belong to somebody. Each has a place on the shore (`island/slip.rs`)
//! and goes nowhere without whoever's it is.
//!
//! One that has been out of the water too long lies upside down with boards gone
//! from its bottom. Its owner paints it when it is dry, and nails on any board that
//! comes to hand: one lying by it, or on a rover parked there. When it is sound
//! they turn it over, shove it down the beach and row out in it. After that
//! it goes out whenever they are biting, and comes home with what was caught.
//! With an engine hung on the stern it goes over the sound as well (`crossing.rs`).
//!
//! It goes by strokes, floats on the tide there is and slides on the beach there
//! is. A boat ashore is solid (`Look::Hull`), and one afloat shoulders a paddling
//! rover aside.

use crate::cargo::{Item, ItemKind};
use crate::errand::{Errand, Errands, idle};
use crate::fishing::{PATIENCE, Rod, Stage, biting};
use crate::game::Game;
use crate::island::slip::{self, BERTHS, Berth};
use crate::pasts::{Event, Hand};
use crate::people::news::{self, Deed};
use crate::people::{Act, Doing, Put, Seat, Spot, Thwart, heading_to};
use crate::rover::STEP;
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::{PI, TAU};
use std::ops::Range;

/// Half as long and half as wide as it is, m. The bow is towards -z, and 0 is the
/// bottom of it, amidships.
pub const LONG: f32 = 2.1;
pub const BEAM: f32 = 0.82;
/// How high its sides are, the seat and the floor in it, and how deep it floats, m.
pub const SIDES: f32 = 0.58;
pub const SEAT: f32 = 0.42;
pub const SOLE: f32 = 0.22;
pub const DRAFT: f32 = 0.14;
/// How far over its sides the oars turn.
pub const PINS: f32 = 0.2;
/// How high it is propped up while it is upside down, and how high that puts the bottom of it, m.
pub const BEARERS: f32 = 0.24;
pub const TOP: f32 = BEARERS + SIDES;
/// Where a board is gone: the middle of each.
pub const HOLES: [Vec2; 3] = [Vec2::new(0.25, -0.42), Vec2::new(0.25, 0.92), Vec2::new(-0.25, 0.92)];
/// How the bottom slopes from the middle out.
pub const RISE: f32 = 0.1;
/// It is painted in as many goes as this: one side from bow to stern, and then the other.
pub const COATS: usize = 6;

/// Seconds of painting altogether.
const PAINTS: f32 = 260.0;
/// Where somebody stands to work on it, from the middle, m.
const BESIDE: f32 = 1.42;
/// And to have hold of the stem, m from the middle.
const AHEAD: f32 = LONG + 0.5;
/// Whoever goes along walks beside the bow of it, m from the middle.
const ALONGSIDE: Vec3 = Vec3::new(BEAM + 0.44, 0.0, -0.9);
/// What an engine hangs by, how far along itself that is, and how far it is tipped up out of
/// the way ashore, radians.
pub const CLAMP: Vec3 = Vec3::new(0.0, SIDES + 0.14, LONG + 0.09);
pub const ENGINE_PIVOT: Vec3 = Vec3::new(0.0, 0.0, -0.2);
/// Hinge on the cowl and distance from it to the middle of the rubber grip.
pub const TILLER_PIVOT: Vec3 = Vec3::new(0.043, 0.09, -0.301);
const GRIP: f32 = 0.36;
const TIPS: f32 = 1.3;
/// How long it takes to nail one on, s.
const NAILS: f32 = 5.0;
/// A board or an engine that a rover has brought this near is for it, m.
pub(crate) const HERE: f32 = 13.0;
/// Minutes of the day when anybody works on it, and between which they set out in it. Then home.
pub(crate) const DAYTIME: Range<f32> = 400.0..1230.0;
const SAILS: Range<f32> = 300.0..1140.0;
const LATE: f32 = 1260.0;
pub(crate) const DRY: f32 = 0.1;
/// Wind that nobody rows out in, m/s.
pub(crate) const BLOWS: f32 = 9.0;
/// Island seconds at one go with the brush, and before the next.
const SHIFT: f64 = 2.5 * 3600.0;
const REST: f64 = 1.2 * 3600.0;
/// And from coming in with it to going out again.
const AGAIN: f64 = 10.0 * 3600.0;
/// Biting less well than this it is not worth it.
const WORTH: f32 = 1.0;
/// Seconds before anybody who cannot get to it gives up.
const ASTRAY: f32 = 300.0;
const ASK: f32 = 1.5;
/// Seconds to turn it over, and to get in or out.
const TURNS: f32 = 3.4;
const HOPS: f32 = 1.5;
/// How fast it goes down the beach and up it, m/s.
const SHOVES: f32 = 0.65;
const HAULS: f32 = 0.5;
/// Seconds to a stroke, how hard one pulls, m/s², and what the water takes off.
const STROKE: f32 = 2.5;
const PULLS: f32 = 2.5;
const DRAGS: f32 = 0.42;
/// The share of a stroke that the blades are in the water for.
const DRIVE: f32 = 0.42;
/// How fast it goes with an engine, m/s, how soon it gets there, 1/s, and how hard it turns, rad/s.
const CRUISE: f32 = 5.4;
const GATHERS: f32 = 0.45;
const HELM: f32 = 0.5;
/// Seconds they wait at the water for somebody who is coming along.
const HOLDS_ON: f32 = 150.0;

#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Leg {
    /// On their way to it.
    Coming,
    /// Right side up with it: seconds so far.
    Turning(f32),
    Shoving,
    Boarding(f32),
    Out,
    /// Since when, on the island clock.
    Fishing(f64),
    /// Over the sound, making for this one of the turns on the way (`crossing.rs`).
    Crossing(usize),
    /// On the far side, since when. The boat waits on the beach.
    Visiting(f64),
    /// Whether they have lined up with the beach.
    Back(bool),
    Landing(f32),
    Hauling,
}

/// Whoever has it, and what they are doing with it.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Crew {
    pub who: usize,
    pub leg: Leg,
    walked: f32,
    /// How they stood as they began on this part of it.
    stood: [Vec3; 7],
}

/// Somebody going over in it who is not rowing.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Mate {
    pub who: usize,
    /// Seconds the boat has been waiting for them.
    waited: f32,
    stood: [Vec3; 7],
}

impl Mate {
    pub(crate) fn new(who: usize) -> Mate {
        Mate { who, waited: 0.0, stood: [Vec3::ZERO; 7] }
    }
}

/// Somebody at work on it with a brush.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Shift {
    pub who: usize,
    since: f64,
    walked: f32,
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Boat {
    pub berth: usize,
    /// It is the right way up.
    pub upright: bool,
    /// What has gone in each of the holes.
    pub boards: [Option<usize>; HOLES.len()],
    /// The rover brought one of them.
    pub helped: bool,
    /// How much of the bottom is painted, 0..1.
    pub paint: f32,
    /// How many times it has been out.
    pub trips: u32,
    pub pos: Vec3,
    /// Radians clockwise from north, bow up and over to one side.
    pub heading: f32,
    pub pitch: f32,
    pub roll: f32,
    /// How far down the beach it is, m, and how fast it goes, m/s and rad/s.
    down: f32,
    pub pace: f32,
    yaw: f32,
    /// How far through a stroke, and how far the oars are out, 0..1.
    pub stroke: f32,
    pub oars: f32,
    pub crew: Option<Crew>,
    pub shift: Option<Shift>,
    /// The fish in the bottom of it.
    pub catch: Option<usize>,
    /// The engine on the back of it, and how far down in the water that is, 0..1.
    #[serde(default)]
    pub engine: Option<usize>,
    #[serde(default)]
    pub dipped: f32,
    /// This trip is over the sound, and it is on the beach there, or was last.
    #[serde(default)]
    pub over: bool,
    #[serde(default)]
    pub abroad: bool,
    /// When it last came back from there, and who came along.
    #[serde(default)]
    pub(crate) crossed: f64,
    #[serde(default)]
    pub mate: Option<Mate>,
    /// When anybody will next do anything about it.
    pub(crate) rests: f64,
    errands: Errands,
    ask: f32,
    #[serde(skip)]
    pub house: Option<usize>,
}

fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The shortest way round to this heading.
fn off(to: f32, from: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Each oar, handle and blade, in the boat's own frame, its left one first. `stroke` is how
/// far through one they are, and `out` how far from lying in the boat to being rowed with.
pub fn oars(stroke: f32, out: f32) -> [(Vec3, Vec3); 2] {
    let pulled = if stroke < DRIVE { ease(stroke / DRIVE) } else { 1.0 - ease((stroke - DRIVE) / (1.0 - DRIVE)) };
    let sweep = 0.6 - 1.05 * pulled;
    let wet = ease((stroke + 0.04) / 0.08) * (1.0 - ease((stroke - DRIVE + 0.03) / 0.08)) + ease((stroke - 0.96) / 0.08) * 0.5;
    let tip = 0.3 - 0.3 * wet;
    [-1.0, 1.0].map(|side| {
        let pin = Vec3::new(side * (BEAM + 0.02), SIDES + PINS, 0.2);
        let way = Vec3::new(side * sweep.cos(), (tip - pin.y) / 1.75, -sweep.sin());
        let (handle, blade) = (pin - way * 0.74, pin + way * 1.75);
        let (stowed, end) = (Vec3::new(side * 0.42, SEAT + 0.05, 1.15), Vec3::new(side * 0.3, SEAT + 0.07, -1.35));
        (stowed.lerp(handle, out), end.lerp(blade, out))
    })
}

impl Boat {
    fn new(berth: usize, world: &World, items: &[Item]) -> Boat {
        let mut boat = Boat {
            berth,
            upright: false,
            boards: std::array::from_fn(|k| crate::island::tagged(items, BERTHS[berth].boards.get(k)?)),
            helped: false,
            paint: BERTHS[berth].paint,
            trips: 0,
            pos: Vec3::ZERO,
            heading: 0.0,
            pitch: 0.0,
            roll: 0.0,
            down: 0.0,
            pace: 0.0,
            yaw: 0.0,
            stroke: 0.0,
            oars: 0.0,
            crew: None,
            shift: None,
            catch: None,
            engine: None,
            dipped: 0.0,
            over: false,
            abroad: false,
            crossed: f64::MIN,
            mate: None,
            rests: 0.0,
            errands: Errands::default(),
            ask: 0.0,
            house: slip::house(world, &BERTHS[berth]),
        };
        boat.stand(world);
        boat
    }

    pub(crate) fn at_berth(&self) -> &'static Berth {
        &BERTHS[self.berth]
    }

    /// Where it stands on the shore it is at, and the way down to the water from there.
    pub fn strand(&self) -> (Vec2, Vec2) {
        let b = self.at_berth();
        b.over.as_ref().filter(|_| self.abroad).map_or((b.pad, b.out), |o| (o.pad, o.out))
    }

    pub fn rot(&self) -> Quat {
        Quat::from_rotation_y(-self.heading) * Quat::from_rotation_x(self.pitch) * Quat::from_rotation_z(self.roll)
    }

    /// Where this part of it is.
    pub fn at(&self, local: Vec3) -> Vec3 {
        self.pos + self.rot() * local
    }

    fn ahead(&self) -> Vec2 {
        Vec2::new(self.heading.sin(), -self.heading.cos())
    }

    pub fn vel(&self) -> Vec3 {
        (self.ahead() * self.pace).extend(0.0).xzy()
    }

    /// Fit to go in the water.
    pub fn sound(&self) -> bool {
        self.upright || self.paint >= 1.0 && self.boards.iter().all(Option::is_some)
    }

    /// Off its place on the shore.
    pub fn away(&self) -> bool {
        self.abroad || self.crew.is_some_and(|c| !matches!(c.leg, Leg::Coming | Leg::Turning(_)))
    }

    /// On the water, with somebody in it.
    pub fn afloat(&self) -> bool {
        self.crew.is_some_and(|c| matches!(c.leg, Leg::Out | Leg::Fishing(_) | Leg::Crossing(_) | Leg::Back(_)))
    }

    /// Up on the beach on the far side.
    pub fn beached_abroad(&self) -> bool {
        self.abroad && self.crew.is_none_or(|c| matches!(c.leg, Leg::Coming | Leg::Visiting(_)))
    }

    /// On its place on the shore, whichever way up it is.
    pub(crate) fn stand(&mut self, world: &World) {
        self.dipped = 0.0;
        (self.down, self.pace, self.yaw, self.oars, self.stroke) = (0.0, 0.0, 0.0, 0.0, 0.0);
        if self.upright {
            self.roll = 0.0;
            self.slide(world);
        } else {
            let pad = self.at_berth().pad;
            self.heading = heading_to(-self.at_berth().out);
            (self.pitch, self.roll) = (0.0, PI);
            self.pos = pad.extend(world.height(pad.x, pad.y) + TOP).xzy();
        }
    }

    /// Lying on the beach, or on the water wherever that is higher.
    fn slide(&mut self, world: &World) {
        const ENDS: f32 = 1.4;
        let (pad, out) = self.strand();
        let on = |z: f32| {
            let p = pad + out * (self.down + z);
            world.height(p.x, p.y).max(world.tide() - DRAFT)
        };
        let (bow, middle, stern) = (on(-ENDS), on(0.0), on(ENDS));
        let at = pad + out * self.down;
        self.pitch = ((bow - stern) / (2.0 * ENDS)).atan();
        self.pos = at.extend(((bow + stern) * 0.5).max(middle)).xzy();
        self.heading = heading_to(-out);
    }

    /// How far down the beach it floats, m.
    fn floats(&self, world: &World) -> f32 {
        let (pad, out) = self.strand();
        let wet = |d: &f32| {
            let p = pad + out * (d - 1.3);
            world.tide() - world.height(p.x, p.y) > DRAFT + 0.06
        };
        (0..160).map(|k| k as f32 * 0.25).find(wet).unwrap_or(40.0)
    }

    fn bob(&mut self, world: &World, t: f32) {
        self.pos.y = world.tide() - DRAFT + 0.018 * (t * 1.5).sin();
        // Its bow comes up with speed, and it slaps along over what waves there are.
        let slap = self.dipped * (self.pace / CRUISE).clamp(0.0, 1.0);
        self.pos.y += 0.03 * slap * (1.0 + (t * 5.3).sin() * (t * 1.7).sin());
        self.pitch = 0.012 * (t * 1.13).sin() + 0.008 * self.pace + 0.05 * slap + 0.018 * slap * (t * 5.3 + 0.9).sin() * (t * 1.7).sin();
        self.roll = 0.022 * (t * 0.9 + 1.0).sin() + 0.25 * self.yaw * slap;
    }

    /// One step of rowing towards there. True once it is that near.
    fn row(&mut self, to: Vec2, near: f32, dt: f32) -> bool {
        let gap = to - self.pos.xz();
        let round = off(heading_to(gap), self.heading);
        // Hard round to begin with, and easy when nearly there.
        let effort = round.cos().max(0.0) * (gap.length() / 9.0).clamp(0.25, 1.0);
        self.yaw += ((round * 0.8).clamp(-0.42, 0.42) - self.yaw) * (1.0 - (-1.6 * dt).exp());
        self.oars = (self.oars + dt * 0.9).min(1.0);
        let mut drive = 0.0;
        if self.oars >= 1.0 {
            self.stroke = (self.stroke + dt / STROKE).fract();
            drive = if self.stroke < DRIVE { (self.stroke / DRIVE * PI).sin() } else { 0.0 };
        }
        self.pace += (PULLS * drive * effort - DRAGS * self.pace) * dt;
        self.drift(dt);
        gap.length() < near
    }

    /// The same with the engine, which does not stop for breath.
    fn motor(&mut self, to: Vec2, near: f32, dt: f32) -> bool {
        let gap = to - self.pos.xz();
        let round = off(heading_to(gap), self.heading);
        self.oars = (self.oars - dt * 0.8).max(0.0);
        self.dipped = (self.dipped + dt * 0.8).min(1.0);
        // Round first and then away. It carries a good deal of way on it, so ease off in time.
        let want = if self.dipped < 1.0 { 0.0 } else { (0.7 + gap.length() * 0.2).min(CRUISE) * round.cos().max(0.12) };
        self.pace += (want - self.pace) * (1.0 - (-GATHERS * dt).exp());
        let turns = HELM * (0.35 + self.pace.abs() / CRUISE).min(1.0);
        self.yaw += ((round * 0.9).clamp(-turns, turns) - self.yaw) * (1.0 - (-1.8 * dt).exp());
        self.drift(dt);
        gap.length() < near
    }

    fn drift(&mut self, dt: f32) {
        self.heading += self.yaw * dt;
        self.pos += self.vel() * dt;
    }

    fn rest(&mut self, dt: f32) {
        self.oars = (self.oars - dt * 0.8).max(0.0);
        self.pace *= (-0.7 * dt).exp();
        self.yaw *= (-0.9 * dt).exp();
        self.drift(dt);
    }

    fn thwart(&self) -> Thwart {
        let seat = if self.over { Seat::Helm } else { Seat::Oars };
        let grip = if self.over {
            let (mount, rotation) = self.engine_pose();
            mount + rotation * TILLER_PIVOT - Vec3::Z * GRIP
        } else {
            Vec3::ZERO
        };
        Thwart { grip, pos: self.pos, rot: self.rot(), vel: self.vel(), stroke: self.stroke, out: self.oars, seat }
    }

    /// The same for whoever is only along for the ride.
    fn spare_thwart(&self) -> Thwart {
        Thwart { out: 0.0, seat: Seat::Guest, ..self.thwart() }
    }

    /// Angle above the running position, in radians.
    pub fn engine_tilt(&self) -> f32 {
        TIPS * (1.0 - ease(self.dipped))
    }

    /// Motor in hull coordinates. The tiller stays level as its hinge moves.
    fn engine_pose(&self) -> (Vec3, Quat) {
        let tip = Quat::from_rotation_x(-self.engine_tilt());
        // Lying about it has its cowl to one end and its tiller up. Here that is up, and forward.
        let rot = tip * Quat::from_rotation_y(PI) * Quat::from_rotation_x(PI * 0.5);
        (CLAMP - rot * ENGINE_PIVOT, rot)
    }

    /// Where the engine is: hung from the stern with its screw in the water, or tipped up clear of the ground.
    pub fn hangs(&self) -> (Vec3, Quat) {
        let (mount, rot) = self.engine_pose();
        (self.at(mount), self.rot() * rot)
    }

    /// Where one goes on, for whoever is to lift it there.
    pub(crate) fn mounting(&self) -> Put {
        let (at, lie) = self.hangs();
        Put { at, stand: self.at(Vec3::new(0.62, 0.0, LONG + 0.55)).xz(), lie, fix: NAILS }
    }

    /// Where to be for going along in it.
    fn gangway(&self) -> Spot {
        let (_, out) = self.strand();
        Spot { at: self.at(ALONGSIDE).xz(), face: heading_to(out), act: Act::Crew }
    }

    /// Where a board goes on, from outside.
    pub fn put(&self, hole: usize) -> Put {
        let (h, side) = (HOLES[hole], HOLES[hole].x.signum());
        let half = ItemKind::Plank.build().0.y;
        let local = Vec3::new(h.x, h.x.abs() * RISE - half - 0.004, h.y);
        let stand = self.at(Vec3::new(side * (BESIDE - 0.16), 0.0, h.y));
        Put { at: self.at(local), stand: stand.xz(), lie: self.rot() * Quat::from_rotation_z(side * RISE), fix: NAILS }
    }

    /// Where to stand with a brush for what there is still to do.
    fn easel(&self) -> Spot {
        let k = ((self.paint * COATS as f32) as usize).min(COATS - 1);
        let side = if k < COATS / 2 { 1.0 } else { -1.0 };
        let along = (k % (COATS / 2)) as f32 * 1.25 - 1.15;
        let at = self.at(Vec3::new(side * BESIDE, 0.0, along)).xz();
        let to = self.at(Vec3::new(0.0, 0.0, along)).xz();
        Spot { at, face: heading_to(to - at), act: Act::Paint }
    }

    /// Where whoever is going to take it out has to get to first.
    fn helm(&self) -> Spot {
        let (pad, out) = self.strand();
        if self.upright {
            return Spot { at: pad - out * AHEAD, face: heading_to(out), act: Act::Crew };
        }
        let side = self.at(Vec3::new(BESIDE, 0.0, 0.0)).xz();
        Spot { at: side, face: heading_to(pad - side), act: Act::Crew }
    }

    /// Where they stand to have it by the stem.
    fn foot(&self, world: &World) -> Vec3 {
        let (pad, out) = self.strand();
        let at = pad + out * (self.down - AHEAD);
        at.extend(world.height(at.x, at.y)).xzy()
    }
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Boats {
    pub all: Vec<Boat>,
    /// Who has been over the sound, and when they last got out of a boat.
    #[serde(default)]
    been: Vec<(usize, f64)>,
}

impl Boats {
    pub(crate) fn new(world: &World, items: &[Item]) -> Boats {
        let kept = (0..BERTHS.len()).filter(|&k| slip::house(world, &BERTHS[k]).is_some());
        Boats { all: kept.map(|k| Boat::new(k, world, items)).collect(), been: Vec::new() }
    }

    /// What follows from the island.
    pub(crate) fn bind(&mut self, world: &World) {
        for b in &mut self.all {
            b.house = BERTHS.get(b.berth).and_then(|s| slip::house(world, s));
        }
    }

    /// What lasts of how they were before the game changed. All of them are ashore.
    pub(crate) fn follow(&mut self, was: Boats, world: &World, to: &crate::game::save::since::Moves) {
        self.been = was.been.into_iter().filter_map(|(who, when)| Some((to.person(who)?, when))).collect();
        for old in was.all {
            let Some(b) = self.all.iter_mut().find(|b| b.berth == old.berth) else { continue };
            b.boards = old.boards.map(|i| i.and_then(|i| to.item(i)));
            (b.helped, b.paint, b.trips, b.rests) = (old.helped, old.paint, old.trips, old.rests);
            b.upright = old.upright && b.boards.iter().all(Option::is_some);
            (b.engine, b.crossed) = (old.engine.and_then(|i| to.item(i)), old.crossed);
            b.stand(world);
        }
    }

    pub fn busy(&self, who: usize) -> bool {
        // On the far side they are as free as anybody there.
        let sails = |c: Crew| c.who == who && !matches!(c.leg, Leg::Visiting(_));
        self.all.iter().any(|b| b.crew.is_some_and(sails) || b.mate.is_some_and(|m| m.who == who) || b.shift.is_some_and(|s| s.who == who) || b.errands.busy(who))
    }

    /// Whether this is part of one, or in the bottom of one.
    pub fn has(&self, item: usize) -> bool {
        self.all.iter().any(|b| b.boards.contains(&Some(item)) || b.catch == Some(item) || b.engine == Some(item))
    }

    /// The one they are in, or have hold of.
    pub fn of(&self, who: usize) -> Option<&Boat> {
        let sails = |c: Crew| c.who == who && !matches!(c.leg, Leg::Visiting(_));
        self.all.iter().find(|b| b.crew.is_some_and(sails) || b.mate.is_some_and(|m| m.who == who))
    }

    /// Somebody is out of one on the other side from where they got in.
    pub(crate) fn note(&mut self, who: usize, clock: f64) {
        self.been.retain(|b| b.0 != who);
        self.been.push((who, clock));
    }

    pub(crate) fn lately(&self, who: usize, since: f64) -> bool {
        self.been.iter().any(|b| b.0 == who && b.1 > since)
    }

    /// How fast a thing goes that is part of one or in it.
    pub fn takes_along(&self, item: usize) -> Option<Vec3> {
        self.all.iter().find(|b| b.boards.contains(&Some(item)) || b.catch == Some(item) || b.engine == Some(item)).map(Boat::vel)
    }
}

impl Game {
    /// Every step: whatever is moving.
    pub(crate) fn step_boats(&mut self) {
        for k in 0..self.boats.all.len() {
            if self.boats.all[k].crew.is_some() {
                let mut b = self.boats.all[k].clone();
                self.sail(&mut b, STEP);
                self.pin(&b);
                self.boats.all[k] = b;
            }
        }
        self.see_what_is_afloat();
    }

    /// What is on it goes where it goes.
    pub(crate) fn pin(&mut self, b: &Boat) {
        for (hole, &board) in b.boards.iter().enumerate() {
            let (Some(i), put) = (board, b.put(hole)) else { continue };
            self.items[i].stand(put.at, put.lie);
            self.items[i].carried = true;
        }
        if let Some(i) = b.engine {
            let (at, lie) = b.hangs();
            self.items[i].stand(at, lie);
            self.items[i].carried = true;
        }
        if let Some(i) = b.catch {
            let half = self.items[i].half;
            let at = b.at(Vec3::new(0.16, SOLE + half.y.min(half.x), 1.45));
            self.items[i].stand(at, b.rot() * Quat::from_rotation_y(-0.2));
            self.items[i].carried = true;
        }
    }

    /// Tell the ground which of them are not there to walk into.
    pub(crate) fn see_what_is_afloat(&self) {
        // Each has a bit for its place here, and one for its place on the far side.
        let gone = |b: &Boat| (b.away() as u32) << b.berth | (!b.beached_abroad() as u32) << (slip::ABROAD as usize + b.berth);
        self.world.set_afloat(self.boats.all.iter().fold(0, |all, b| all | gone(b)));
    }

    /// All of them ashore: the clock has been put to some other time, and everybody is home.
    pub(crate) fn beach_boats(&mut self) {
        for k in 0..self.boats.all.len() {
            let mut b = self.boats.all[k].clone();
            for who in [b.crew.map(|c| c.who), b.shift.map(|s| s.who), b.mate.map(|m| m.who)].into_iter().flatten() {
                self.people[who].disembark();
            }
            if let Some(c) = b.crew.filter(|_| b.abroad) {
                self.people[c.who].go_back();
            }
            (b.crew, b.shift, b.mate, b.over, b.abroad) = (None, None, None, false, false);
            if let Some(i) = b.catch.take() {
                self.eaten(i);
            }
            b.stand(&self.world);
            self.pin(&b);
            self.boats.all[k] = b;
        }
        self.see_what_is_afloat();
    }

    /// Whether a machine is where it is about to go: `way` is 1 for down the beach and -1 for up it.
    fn in_the_way(&self, b: &Boat, way: f32) -> bool {
        let long = LONG + if way < 0.0 { 2.3 } else { 1.3 };
        let towed = self.trailer.as_ref().map(|t| t.body.pos);
        [Some(self.rover.pos), towed].into_iter().flatten().any(|p| {
            let q = b.rot().inverse() * (p - b.pos);
            q.x.abs() < BEAM + 0.45 && (0.0..long).contains(&(q.z * way)) && q.y.abs() < 1.5
        })
    }

    /// A rover in the water with it gets shouldered aside.
    fn jostle(&mut self, b: &mut Boat) {
        let q = b.rot().inverse() * (self.rover.pos - b.pos);
        let gap = Vec2::new(BEAM + 0.42 - q.x.abs(), LONG + 0.42 - q.z.abs());
        if gap.min_element() < 0.0 || q.y.abs() > 1.0 {
            return;
        }
        let local = if gap.x < gap.y { Vec3::X * q.x.signum() } else { Vec3::Z * q.z.signum() };
        let out = (b.rot() * local).with_y(0.0).normalize_or(Vec3::X);
        let closing = (b.vel() - self.rover.vel).dot(out).max(0.0);
        let force = self.rover.spec.mass * (closing * 12.0 + gap.min_element() * 30.0);
        self.rover.shove(self.rover.pos, out * force);
        self.rover.stir();
        // It weighs a good deal more, with somebody in it.
        b.pos -= out * gap.min_element() * 0.4 * STEP;
        b.pace *= (-0.8 * STEP).exp();
    }

    fn sail(&mut self, b: &mut Boat, dt: f32) {
        let Some(mut c) = b.crew else { return };
        if matches!(c.leg, Leg::Visiting(_)) {
            return;
        }
        // They do not go without whoever is coming along.
        if c.leg == Leg::Coming && self.people[c.who].act() == Some(Act::Crew) && !self.all_there(b, dt) {
            return;
        }
        let berth = b.at_berth();
        let (pad, out) = b.strand();
        let t = (self.clock / crate::game::TIME_RATE % 7200.0) as f32;
        let seaward = heading_to(out);
        let down_to = |b: &Boat| (b.pos.xz() - pad).dot(out);
        let home = self.people[c.who].sheltering || self.minute_of_day() > LATE;
        let world = self.world.clone();
        let p = &mut self.people[c.who];
        match c.leg {
            Leg::Coming => {
                if p.act() == Some(Act::Crew) {
                    p.embark();
                    c.stood[0] = p.pos;
                    c.leg = if b.upright { Leg::Shoving } else { Leg::Turning(0.0) };
                } else {
                    c.walked += if p.doing == Doing::Walking { dt } else { 0.0 };
                    let called = p.drawn.is_none_or(|d| d.act != Act::Crew);
                    if called || home || c.walked > ASTRAY {
                        if !called {
                            p.drawn = None;
                        }
                        self.leave_behind(b);
                        if b.abroad {
                            // Another day.
                            b.crew = Some(Crew { leg: Leg::Visiting(self.clock), ..c });
                            return;
                        }
                        b.over = false;
                        (b.crew, b.rests) = (None, self.clock + REST);
                        return;
                    }
                }
            }
            Leg::Turning(s) => {
                let e = ease(s / TURNS);
                b.roll = PI * (1.0 - e);
                let ground = world.height(berth.pad.x, berth.pad.y);
                // It is on whatever part of it is lowest.
                let across = [(BEAM, SIDES), (-BEAM, SIDES), (0.62, 0.07), (-0.62, 0.07), (0.0, 0.0)];
                let low = across.map(|(x, y)| x * b.roll.sin() + y * b.roll.cos()).into_iter().fold(f32::MAX, f32::min);
                b.pos.y = ground + BEARERS * (1.0 - e) - low;
                // The side nearest them comes up, and goes over.
                let edge = Some(b.at(Vec3::new(BEAM, SIDES, 0.0))).filter(|_| e < 0.72);
                p.hauls(c.stood[0], heading_to(berth.pad - c.stood[0].xz()), 0.0, edge, dt);
                p.gaze = Some(b.pos);
                c.leg = Leg::Turning(s + dt);
                if s >= TURNS {
                    b.upright = true;
                    b.stand(&world);
                    p.step_round(b.helm());
                    (c.leg, c.walked) = (Leg::Coming, 0.0);
                }
            }
            Leg::Shoving | Leg::Hauling => {
                let down = c.leg == Leg::Shoving;
                let way = if down { 1.0 } else { -1.0 };
                let held = self.in_the_way(b, way);
                let want = if held { 0.0 } else if down { SHOVES } else { HAULS };
                // It goes down to the water stern first.
                let pace = -b.pace * way;
                let pace = pace + (want - pace) * (1.0 - (-2.5 * dt).exp());
                b.down = (b.down + way * pace * dt).max(0.0);
                b.pace = -way * pace;
                b.slide(&world);
                let hands = b.at(Vec3::new(0.0, SIDES + 0.12, -LONG + 0.02));
                let p = &mut self.people[c.who];
                p.hauls(b.foot(&world), seaward, way * pace, Some(hands), dt);
                p.gaze = Some(if held { self.rover.pos } else { hands });
                if down && b.down >= b.floats(&world) {
                    c.stood = p.stands(&world);
                    c.leg = Leg::Boarding(0.0);
                } else if !down && b.down <= 0.0 {
                    self.home_with(b, c.who);
                    return;
                }
            }
            Leg::Boarding(s) => {
                b.pace += (-0.5 - b.pace) * (1.0 - (-2.0 * dt).exp());
                b.drift(dt);
                b.bob(&world, t);
                p.sits(&b.thwart(), Some((c.stood, (s / HOPS).min(1.0))), t);
                c.leg = Leg::Boarding(s + dt);
                if s >= HOPS {
                    c.leg = if b.over { Leg::Crossing(0) } else { Leg::Out };
                    if b.trips == 0 {
                        // After three summers.
                        if b.helped {
                            p.grateful();
                        }
                        p.wave = 3.0;
                        let at = p.pos;
                        news::told(&mut self.people, &world, c.who, Deed::Launched, at, self.clock);
                    }
                }
            }
            Leg::Out => {
                let there = b.row(berth.ground, 5.0, dt);
                b.bob(&world, t);
                p.sits(&b.thwart(), None, t);
                p.gaze = None;
                if home {
                    c.leg = Leg::Back(false);
                } else if there {
                    c.leg = Leg::Fishing(self.clock);
                }
            }
            Leg::Fishing(since) => {
                b.rest(dt);
                b.bob(&world, t);
                p.sits(&b.thwart(), None, t);
                if p.rod.is_none() && b.oars <= 0.0 && b.pace.abs() < 0.12 {
                    p.rod = Some(Rod::to(p.at() - b.ahead() * 10.0));
                }
                let busy = p.rod.is_some_and(|r| matches!(r.stage, Stage::Playing | Stage::Landing | Stage::Casting));
                p.gaze = p.rod.filter(|r| r.stage != Stage::Slung).map(|r| r.end);
                if !busy && (home || self.clock - since > PATIENCE || b.catch.is_some()) {
                    (p.rod, p.gaze) = (None, None);
                    c.leg = Leg::Back(false);
                }
            }
            Leg::Crossing(turn) => {
                let there = b.motor(b.heads_for(turn), 16.0, dt);
                b.bob(&world, t);
                p.sits(&b.thwart(), None, t);
                p.gaze = None;
                if there {
                    c.leg = Leg::Crossing(turn + 1);
                    if turn + 1 >= b.turns() {
                        b.abroad = !b.abroad;
                        c.leg = Leg::Back(false);
                    }
                }
            }
            Leg::Visiting(_) => {}
            Leg::Back(lined) => {
                let floats = b.floats(&world);
                let beach = pad + out * if lined { floats - 2.0 } else { floats + 11.0 };
                let there = if b.over { b.motor(beach, 2.5, dt) } else { b.row(beach, 2.5, dt) };
                b.bob(&world, t);
                p.sits(&b.thwart(), None, t);
                if !lined {
                    c.leg = Leg::Back(there);
                } else if down_to(b) <= floats + 0.1 {
                    c.leg = Leg::Landing(0.0);
                }
            }
            Leg::Landing(s) => {
                // Up on to the sand by the bow, and straight.
                let (at, heading) = (b.pos, b.heading);
                b.down = down_to(b);
                b.slide(&world);
                let k = 1.0 - (-3.0 * dt).exp();
                (b.pos, b.heading) = (at.lerp(b.pos, k), heading + off(b.heading, heading) * k);
                (b.roll, b.pace, b.yaw, b.oars) = (b.roll * (1.0 - k), 0.0, 0.0, (b.oars - dt).max(0.0));
                b.dipped = (b.dipped - dt * 0.9).max(0.0);
                p.hauls(b.foot(&world), seaward, 0.0, None, 0.0);
                let stood = p.stands(&world);
                p.sits(&b.thwart(), Some((stood, 1.0 - (s / HOPS).min(1.0))), t);
                c.leg = Leg::Landing(s + dt);
                if s >= HOPS {
                    c.leg = Leg::Hauling;
                }
            }
        }
        self.take_along(b, c.leg, seaward, t, dt);
        b.crew = Some(c);
        if b.afloat() {
            self.jostle(b);
        }
    }

    /// Whether everybody who is going is by the boat, or is not coming after all.
    fn all_there(&mut self, b: &mut Boat, dt: f32) -> bool {
        let Some(m) = &mut b.mate else { return true };
        let q = &mut self.people[m.who];
        m.waited += dt;
        let comes = q.drawn.is_some_and(|d| d.act == Act::Crew);
        if q.act() == Some(Act::Crew) {
            q.embark();
            return true;
        }
        if comes && m.waited < HOLDS_ON {
            return false;
        }
        self.leave_behind(b);
        true
    }

    /// It goes without them, or not at all.
    fn leave_behind(&mut self, b: &mut Boat) {
        let Some(m) = b.mate.take() else { return };
        let q = &mut self.people[m.who];
        q.drawn = q.drawn.filter(|d| d.act != Act::Crew);
    }

    /// Whoever is going along: a hand on the side of it over the beach, and then the seat in the middle.
    fn take_along(&mut self, b: &mut Boat, leg: Leg, seaward: f32, t: f32, dt: f32) {
        let Some(mut m) = b.mate else { return };
        let world = self.world.clone();
        let q = &mut self.people[m.who];
        if q.doing != Doing::Boating {
            return;
        }
        let beside = {
            let at = b.at(ALONGSIDE);
            at.with_y(world.height(at.x, at.z))
        };
        let hand = b.at(Vec3::new(BEAM - 0.04, SIDES + 0.04, ALONGSIDE.z - 0.1));
        match leg {
            Leg::Shoving | Leg::Hauling => q.hauls(beside, seaward, -b.pace, Some(hand), dt),
            Leg::Boarding(s) => {
                if s == 0.0 {
                    m.stood = q.stands(&world);
                }
                q.sits(&b.spare_thwart(), Some((m.stood, (s / HOPS).min(1.0))), t);
            }
            Leg::Landing(s) => {
                q.hauls(beside, seaward, 0.0, None, 0.0);
                let stood = q.stands(&world);
                q.sits(&b.spare_thwart(), Some((stood, 1.0 - (s / HOPS).min(1.0))), t);
            }
            Leg::Crossing(_) | Leg::Back(_) => q.sits(&b.spare_thwart(), None, t),
            _ => {}
        }
        b.mate = Some(m);
    }

    /// Up on its place again, and what they caught out on the ground beside it, to be taken home.
    fn home_with(&mut self, b: &mut Boat, who: usize) {
        b.stand(&self.world);
        if b.over {
            self.ashore_with(b, who);
            if b.abroad {
                return;
            }
        } else {
            self.people[who].disembark();
        }
        (b.crew, b.rests) = (None, self.clock + AGAIN);
        b.trips += 1;
        let out = b.at_berth().out;
        if let Some(i) = b.catch.take() {
            let at = b.at_berth().pad - out * (AHEAD + 0.1) + out.perp() * 0.7;
            let lies = Item::on_ground(ItemKind::Fish, &self.world, at.x, at.y, 0.3);
            let up = lies.rot * Vec3::Y * (self.items[i].half.y - lies.half.y);
            self.items[i].stand(lies.pos + up, lies.rot);
            self.items[i].carried = false;
            if let Some(house) = b.house {
                self.supper.carry_home(who, house, i);
            }
        }
    }

    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_boatyard(&mut self, minute: f32, dt: f32) {
        for k in 0..self.boats.all.len() {
            let Some(house) = self.boats.all[k].house else { continue };
            if !self.boats.all[k].upright {
                self.nail_boards(k, house, minute, dt);
            } else if self.boats.all[k].engine.is_none() && self.boats.all[k].at_berth().over.is_some() {
                self.hang_engine(k, house, minute, dt);
            }
            self.see_to_shift(k, minute, dt);
            let b = &mut self.boats.all[k];
            b.ask -= dt;
            if b.ask <= 0.0 {
                b.ask = ASK;
                if self.boats.all[k].abroad {
                    self.think_of_home(k, minute);
                } else {
                    self.think_of_the_boat(k, house, minute);
                }
            }
            self.chores.extend(self.boats.all[k].errands.all.iter().map(Errand::chore));
        }
    }

    /// Hang on it whatever engine has turned up, once it has been out and could do with one.
    fn hang_engine(&mut self, k: usize, house: usize, minute: f32, dt: f32) {
        let mut b = self.boats.all[k].clone();
        if b.away() || b.crew.is_some() {
            return;
        }
        let put = b.mounting();
        let on = |it: &Item| it.kind == ItemKind::Engine && it.carried && it.pos.distance(put.at) < 0.01;
        if let Some(i) = (0..self.items.len()).find(|&i| on(&self.items[i]) && !self.people.iter().any(|p| p.carrying == Some(i))) {
            let by = b.errands.all.iter().find(|e| e.item == i).map(|e| e.who);
            b.engine = Some(i);
            b.errands.all.clear();
            // Nobody sleeps on a thing like that.
            b.rests = self.clock;
            if std::mem::take(&mut self.items[i].brought)
                && let Some(who) = by
            {
                self.people[who].grateful();
            }
            self.at_house(house, by.map_or(Hand::Nobody, Hand::Person), Event::Engine);
            self.boats.all[k] = b;
            return;
        }
        let still = self.rover.vel.length() < 0.35;
        b.errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item) && !(still && self.items[e.item].pos.distance(e.to.at) < HERE));
        let pad = b.at_berth().pad;
        if b.errands.all.is_empty() && DAYTIME.contains(&minute) && self.sky_at(pad).rain <= DRY {
            let gap = |i: usize| self.items[i].pos.xz().distance(pad);
            let lies = |&i: &usize| {
                let it = &self.items[i];
                it.kind == ItemKind::Engine && !it.carried && it.vel.length() < 0.35 && gap(i) < HERE && (!self.aboard(i) || still) && !b.errands.spoken(i)
            };
            if let Some(item) = (0..self.items.len()).find(lies)
                && let Some(who) = self.spare_hands(&b.errands, house, |p| !p.sheltering)
            {
                b.errands.all.push(Errand::new(who, item, put));
            }
        }
        self.boats.all[k] = b;
    }

    /// Boats that have been out, with nothing on the back of them and nothing near to put there.
    pub(crate) fn boats_want_engines(&self) -> Vec<(usize, Vec3)> {
        let near = |at: Vec3| self.items.iter().enumerate().any(|(i, it)| it.kind == ItemKind::Engine && !it.carried && it.pos.distance(at) < HERE && !self.aboard(i));
        let short = self.boats.all.iter().filter(|b| b.upright && b.trips > 0 && b.engine.is_none() && b.crew.is_none() && b.errands.all.is_empty() && b.at_berth().over.is_some());
        short.filter_map(|b| Some((b.house?, b.pos))).filter(|(_, at)| !near(*at)).collect()
    }

    /// Boats with a hole that nothing has been brought for, and whose they are.
    pub(crate) fn boats_want_boards(&self) -> Vec<(usize, Vec3)> {
        let near = |at: Vec3| self.items.iter().enumerate().any(|(i, it)| it.kind == ItemKind::Plank && !it.carried && it.pos.distance(at) < HERE && self.brought(i) && !self.aboard(i));
        let short = self.boats.all.iter().filter(|b| !b.upright && b.boards.iter().any(Option::is_none) && b.errands.all.is_empty());
        short.filter_map(|b| Some((b.house?, b.pos))).filter(|(_, at)| !near(*at)).collect()
    }

    fn nail_boards(&mut self, k: usize, house: usize, minute: f32, dt: f32) {
        let mut b = self.boats.all[k].clone();
        for hole in 0..HOLES.len() {
            if b.boards[hole].is_some() {
                continue;
            }
            let put = b.put(hole);
            let on = |i: &usize| {
                let it = &self.items[*i];
                it.kind == ItemKind::Plank && it.carried && it.pos.distance(put.at) < 0.01 && !self.people.iter().any(|p| p.carrying == Some(*i))
            };
            let Some(i) = (0..self.items.len()).find(on) else { continue };
            b.boards[hole] = Some(i);
            b.helped |= std::mem::take(&mut self.items[i].brought);
            let by = b.errands.all.iter().find(|e| e.item == i).map_or(Hand::Nobody, |e| Hand::Person(e.who));
            b.errands.all.retain(|e| e.item != i);
            self.at_house(house, by, Event::Planked);
        }
        let still = self.rover.vel.length() < 0.35;
        b.errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item) && !(still && self.items[e.item].pos.distance(e.to.at) < HERE));
        let pad = b.at_berth().pad;
        let open = (0..HOLES.len()).find(|&h| b.boards[h].is_none());
        if let Some(hole) = open.filter(|_| b.errands.all.is_empty() && DAYTIME.contains(&minute) && self.sky_at(pad).rain <= DRY) {
            let gap = |i: &usize| self.items[*i].pos.xz().distance(pad);
            let lies = |i: &usize| {
                let it = &self.items[*i];
                let spoken = || b.errands.spoken(*i) || self.siding.errands.spoken(*i);
                it.kind == ItemKind::Plank && !it.carried && it.vel.length() < 0.35 && gap(i) < HERE && self.brought(*i) && (still || !self.aboard(*i)) && !spoken()
            };
            let hands = |i: &usize| {
                let p = &self.people[*i];
                let ours = b.shift.is_some_and(|s| s.who == *i) || !self.engaged(*i);
                let free = p.carrying.is_none() && p.chase.is_none() && p.body.is_none() && matches!(p.doing, Doing::Indoors | Doing::Walking | Doing::At(_));
                p.house == Some(house) && !p.young && ours && free
            };
            if let Some(item) = (0..self.items.len()).filter(lies).min_by(|a, b| gap(a).total_cmp(&gap(b)))
                && let Some(who) = (0..self.people.len()).find(hands)
            {
                b.errands.all.push(Errand::new(who, item, b.put(hole)));
            }
        }
        self.boats.all[k] = b;
    }

    /// How whoever has the brush is getting on.
    fn see_to_shift(&mut self, k: usize, minute: f32, dt: f32) {
        let Some(mut s) = self.boats.all[k].shift else { return };
        let (clock, b) = (self.clock, &mut self.boats.all[k]);
        let p = &mut self.people[s.who];
        let still = p.drawn.is_some_and(|d| d.act == Act::Paint);
        if p.act() == Some(Act::Paint) && still {
            // Stopped for a word, the work waits.
            if p.talk.is_none_or(|t| t.passing()) {
                b.paint = (b.paint + dt / PAINTS).min(1.0);
            }
            s.walked = 0.0;
            p.drawn = Some(b.easel());
        } else if p.doing == Doing::Walking {
            s.walked += dt;
        }
        let done = b.paint >= 1.0 || clock - s.since > SHIFT || s.walked > ASTRAY || !DAYTIME.contains(&minute) || p.sheltering;
        if still && !done {
            b.shift = Some(s);
            return;
        }
        if still {
            p.drawn = None;
        }
        (b.shift, b.rests) = (None, if b.paint >= 1.0 { clock } else { clock + REST });
    }

    /// Is there anything to be done about it just now, and anybody to do it?
    fn think_of_the_boat(&mut self, k: usize, house: usize, minute: f32) {
        let b = &self.boats.all[k];
        if b.crew.is_some() || b.shift.is_some() || !b.errands.all.is_empty() || self.clock < b.rests || self.sky_at(b.at_berth().pad).rain > DRY {
            return;
        }
        // The first time, nobody waits for the fish.
        let calm = self.sky.wind.length() < BLOWS && !self.weather.threatens(self.clock, 4.0) && (b.trips == 0 || biting(self.clock) > WORTH);
        let goes = b.sound() && calm && SAILS.contains(&minute);
        let paints = !b.sound() && b.paint < 1.0 && DAYTIME.contains(&minute);
        let crosses = self.would_cross(k, minute);
        if !goes && !paints && !crosses {
            return;
        }
        let free = |&i: &usize| {
            let p = &self.people[i];
            // It is not for a guest to take out.
            p.house == Some(house) && p.guest.is_none() && !p.young && idle(p) && p.rain <= DRY && matches!(p.doing, Doing::Indoors | Doing::Walking) && !self.engaged(i)
        };
        let Some(who) = (0..self.people.len()).find(free) else { return };
        if crosses {
            self.go_over(k, who, None);
        } else if goes {
            self.take_boat(k, who);
        } else {
            let b = &mut self.boats.all[k];
            b.shift = Some(Shift { who, since: self.clock, walked: 0.0 });
            self.people[who].drawn = Some(b.easel());
        }
    }

    /// Off they go with it.
    pub fn take_boat(&mut self, k: usize, who: usize) {
        let b = &mut self.boats.all[k];
        self.people[who].drawn = Some(b.helm());
        b.crew = Some(Crew { who, leg: Leg::Coming, walked: 0.0, stood: [Vec3::ZERO; 7] });
    }

    /// And somebody along with them.
    pub(crate) fn take_mate(&mut self, k: usize, who: usize) {
        let b = &mut self.boats.all[k];
        self.people[who].drawn = Some(b.gangway());
        b.mate = Some(Mate::new(who));
    }

    /// Whoever's boat this is.
    pub fn skipper(&self, k: usize) -> Option<usize> {
        let house = self.boats.all.get(k)?.house?;
        self.people.iter().position(|p| p.lives_at() == Some(house) && !p.young)
    }

    /// So many boards on it and this much paint (tools and tests, not play).
    pub fn mend_the_boat(&mut self, k: usize, boards: usize, paint: f32) {
        let Some(mut b) = self.boats.all.get(k).cloned() else { return };
        for hole in 0..boards.min(HOLES.len()) {
            if b.boards[hole].is_none() {
                let loose = |i: &usize| self.items[*i].kind == ItemKind::Plank && !self.items[*i].carried;
                b.boards[hole] = (0..self.items.len()).rev().find(loose);
                self.pin(&b);
            }
        }
        b.paint = b.paint.max(paint);
        self.boats.all[k] = b;
    }

    /// Sound, with the first trip behind it and maybe its engine on (tools and tests, not play).
    pub fn engine_the_boat(&mut self, k: usize, on: bool) {
        self.mend_the_boat(k, HOLES.len(), 1.0);
        let world = self.world.clone();
        let engine = self.items.iter().position(|it| it.kind == ItemKind::Engine).filter(|_| on);
        let Some(mut b) = self.boats.all.get(k).cloned().filter(|b| b.crew.is_none()) else { return };
        (b.upright, b.trips, b.rests, b.engine) = (true, b.trips.max(1), 0.0, engine);
        // Nobody is still bringing a board for it, or painting it.
        b.errands.all.clear();
        if let Some(s) = b.shift.take() {
            self.people[s.who].drawn = None;
        }
        b.stand(&world);
        self.pin(&b);
        self.boats.all[k] = b;
    }

    /// What somebody has out of the water is over the side and in the boat with them, if they are in one.
    pub(crate) fn boat_takes(&mut self, who: usize, item: usize) -> bool {
        let Some(b) = self.boats.all.iter_mut().find(|b| b.crew.is_some_and(|c| c.who == who) && b.catch.is_none()) else { return false };
        b.catch = Some(item);
        true
    }
}
