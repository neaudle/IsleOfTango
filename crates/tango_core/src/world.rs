// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ground everybody shares. One `World` answers, for any point, how high
//! the ground is, what it is made of and what stands on it. The renderer, the
//! map and the rover physics all ask the same questions here, so what the
//! player sees and what the wheels feel cannot drift apart.

use crate::marks::{DUG, Marks};
use crate::net::Net;
use near::Lines;
use crate::noise::{fbm, mix, noise, rand01, smoothstep};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::cell::OnceCell;
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use serde::{Deserialize, Serialize};

pub mod cover;
pub mod halls;
mod landform;
mod near;
pub mod paving;
pub mod plots;
pub mod spans;
pub mod spring;
mod survey;
mod tint;

pub use landform::{Bump, Cliff, Spine, Trough};

/// World extent in metres. X runs east, Z runs south, Y is up.
pub const WORLD_W: f32 = 8192.0;
pub const WORLD_D: f32 = 4096.0;
const CELL: f32 = 8.0;
const GW: usize = (WORLD_W / CELL) as usize + 1;
const GD: usize = (WORLD_D / CELL) as usize + 1;
const HASH_CELL: f32 = 32.0;
const HW: usize = (WORLD_W / HASH_CELL) as usize;
const HD: usize = (WORLD_D / HASH_CELL) as usize;
/// Height of a ferry slip's end, and of the deck that lies against it.
pub const SLIP_HEIGHT: f32 = 1.3;
/// The road over the sands to the holm, and how high its crown lies: under
/// the sea from half tide up.
pub const STRAND: &str = "Holm Strand";
pub const STRAND_CROWN: f32 = -0.85;
/// How far beyond its edge a road still shapes the ground (cut and fill).
const SHOULDER: f32 = 5.0;
/// The widest a cut or fill bank may spread from the road's edge.
const BANK: f32 = 32.0;
/// Anything with more than this to each side of its middle is a yard, m.
const YARD: f32 = 3.0;
/// Beside a road, stretches of it this much further off than the nearest no
/// longer count for how high the ground is, m.
const LEGS: f32 = 5.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Surface {
    Asphalt,
    Gravel,
    Dirt,
    Grass,
    Mud,
    Sand,
    Rock,
    Snow,
    /// Bed of the sea or a lake.
    Water,
    /// Chequered steel plate: the ferry's deck.
    Deck,
}

impl Surface {
    /// Peak friction coefficient between a rubber tyre and this ground.
    pub fn grip(self) -> f32 {
        match self {
            Surface::Asphalt => 0.95,
            Surface::Gravel => 0.68,
            Surface::Dirt => 0.62,
            Surface::Grass => 0.55,
            Surface::Mud => 0.32,
            Surface::Sand => 0.48,
            Surface::Rock => 0.80,
            Surface::Snow => 0.24,
            Surface::Water => 0.35,
            Surface::Deck => 0.82,
        }
    }
    /// Rolling resistance coefficient.
    pub fn rolling(self) -> f32 {
        match self {
            Surface::Asphalt => 0.015,
            Surface::Gravel => 0.04,
            Surface::Dirt => 0.05,
            Surface::Grass => 0.08,
            Surface::Mud => 0.14,
            Surface::Sand => 0.16,
            Surface::Rock => 0.03,
            Surface::Snow => 0.12,
            Surface::Water => 0.2,
            Surface::Deck => 0.02,
        }
    }
    /// What a soaking does to it: the share of its grip that goes, and how
    /// much heavier it gets to roll through. Wet sand packs down firm.
    pub fn wet(self) -> (f32, f32) {
        match self {
            Surface::Asphalt => (0.24, 0.0),
            Surface::Gravel => (0.1, 0.1),
            Surface::Dirt => (0.34, 0.6),
            Surface::Grass => (0.3, 0.2),
            Surface::Mud => (0.28, 0.45),
            Surface::Sand => (-0.12, -0.3),
            Surface::Rock => (0.3, 0.0),
            Surface::Deck => (0.32, 0.0),
            Surface::Snow | Surface::Water => (0.0, 0.0),
        }
    }
    /// How far a wheel sinks before it finds something firm, metres.
    pub fn sink(self) -> f32 {
        match self {
            Surface::Mud => 0.07,
            Surface::Sand => 0.035,
            Surface::Snow => 0.06,
            Surface::Grass => 0.012,
            Surface::Water => 0.03,
            _ => 0.0,
        }
    }
    /// How much lower the ground lies once it is trodden flat, and how much
    /// deeper again where wheels have dug it out, metres. Flattening only
    /// takes out the soft top: a wheel had sunk through that anyway.
    pub fn gives(self) -> (f32, f32) {
        match self {
            Surface::Mud => (0.055, 0.018),
            Surface::Sand => (0.028, 0.03),
            Surface::Snow => (0.05, 0.035),
            Surface::Grass => (0.012, 0.03),
            Surface::Dirt => (0.0, 0.03),
            Surface::Gravel => (0.0, 0.012),
            _ => (0.0, 0.0),
        }
    }
    /// What `worn` (0..1) ground does to a tyre: how much of its grip and
    /// of its rolling resistance it has next to the same ground untouched.
    /// Snow packs into a road, and so does sand while it is wet. Turf worn
    /// to the earth rolls easily when dry and turns to grease in the rain.
    /// Bog only gets worse.
    pub fn worn(self, worn: f32, wet: f32) -> (f32, f32) {
        let (grip, rolling) = match self {
            Surface::Snow => (0.3, -0.5),
            Surface::Sand => (0.12 * wet, mix(0.08, -0.35, wet)),
            Surface::Grass => (mix(0.1, -0.32, wet), mix(-0.4, 0.9, wet)),
            Surface::Dirt => (-0.2 * wet, 0.5 * wet),
            // Only a little: the claw or a neighbour still has to get it out.
            Surface::Mud => (-0.04, 0.15),
            _ => (0.0, 0.0),
        };
        (1.0 + grip * worn, 1.0 + rolling * worn)
    }
    pub fn name(self) -> &'static str {
        match self {
            Surface::Asphalt => "ASPHALT",
            Surface::Gravel => "GRAVEL",
            Surface::Dirt => "DIRT",
            Surface::Grass => "TUNDRA",
            Surface::Mud => "MUD",
            Surface::Sand => "SAND",
            Surface::Rock => "ROCK",
            Surface::Snow => "SNOW",
            Surface::Water => "WATER",
            Surface::Deck => "DECK",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ground {
    /// Top of the ground: what you see.
    pub height: f32,
    /// Where a wheel finds firm support (below the top on soft ground).
    pub hard: f32,
    pub surface: Surface,
    /// Water surface height here, if this point is under water.
    pub water: Option<f32>,
    /// What the ground would be without a road, and how much of the road
    /// shows through here (0 at the ragged edge, 1 on the carriageway).
    pub beside: Surface,
    pub paved: f32,
    /// Which way the water here is going and how fast, m/s. Still water
    /// and dry ground have none.
    pub flow: Vec2,
    /// How hard it has been pressed by whatever has gone over it, 0..1.
    pub worn: f32,
    /// How much bare rock comes through here, 0..1. It is `Rock` from a half.
    pub stone: f32,
    /// How a road's own stones lie: 1 rolled firm .. -1 loose. 0 elsewhere.
    pub tread: f32,
}

impl Ground {
    /// What the lie of a road's stones does to a tyre: how much of its grip
    /// and of its rolling resistance it has next to ordinary gravel.
    pub fn footing(&self) -> (f32, f32) {
        (1.0 + 0.1 * self.tread, 1.0 - 0.38 * self.tread)
    }
}

/// The ferry's deck: a level steel floor that is somewhere along a straight
/// line between two slips. It is ground like any other, so wheels, feet and
/// loose things all stand on it; it is the one piece of ground that moves.
pub struct Deck {
    /// The seaward end of the west slip and of the east slip.
    pub west: Vec2,
    pub east: Vec2,
    /// Half the beam and half the length of the floor, m.
    pub half: Vec2,
    /// Height of the floor above the sea.
    pub height: f32,
    /// Metres the deck's middle has come from its west berth.
    along: AtomicU32,
    /// How far each end's ramp is raised, 0 flat .. 1 up: west end, east end.
    gates: [AtomicU32; 2],
}

/// How high the bulwarks and the raised ramps stand above the floor, m.
pub const BULWARK: f32 = 0.5;
/// How far in from the edge they slope back down to the floor.
const BULWARK_FOOT: f32 = 0.45;

impl Deck {
    pub fn new(west: Vec2, east: Vec2, height: f32) -> Deck {
        Deck { west, east, half: Vec2::new(2.7, 6.5), height, along: AtomicU32::new(0), gates: [AtomicU32::new(0), AtomicU32::new(0)] }
    }
    /// Unit vector from the west slip to the east slip.
    pub fn axis(&self) -> Vec2 {
        (self.east - self.west).normalize()
    }
    /// How far the deck's middle travels between berths.
    pub fn run(&self) -> f32 {
        self.west.distance(self.east) - 2.0 * self.half.y
    }
    pub fn along(&self) -> f32 {
        f32::from_bits(self.along.load(Ordering::Relaxed))
    }
    pub fn gate(&self, east: bool) -> f32 {
        f32::from_bits(self.gates[east as usize].load(Ordering::Relaxed))
    }
    /// Move the deck. Whoever calls this carries along what stands on it.
    pub fn set(&self, along: f32, gate_west: f32, gate_east: f32) {
        self.along.store(along.clamp(0.0, self.run()).to_bits(), Ordering::Relaxed);
        self.gates[0].store(gate_west.to_bits(), Ordering::Relaxed);
        self.gates[1].store(gate_east.to_bits(), Ordering::Relaxed);
    }
    /// The middle of the floor.
    pub fn centre(&self) -> Vec2 {
        self.west + self.axis() * (self.half.y + self.along())
    }
    /// A point in the deck's own frame: x to starboard of the eastward
    /// course, y towards the east end.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let a = self.axis();
        let d = p - self.centre();
        Vec2::new(d.x * -a.y + d.y * a.x, d.dot(a))
    }
    pub fn to_world(&self, local: Vec2) -> Vec2 {
        let a = self.axis();
        self.centre() + Vec2::new(-a.y, a.x) * local.x + a * local.y
    }
    pub fn covers(&self, p: Vec2) -> bool {
        let l = self.local(p).abs();
        l.x <= self.half.x && l.y <= self.half.y
    }
    /// Height of the steel under a point, if the deck is there: the floor,
    /// the foot of a bulwark, or a raised ramp.
    pub fn floor(&self, p: Vec2) -> Option<f32> {
        let l = self.local(p);
        if l.x.abs() > self.half.x || l.y.abs() > self.half.y {
            return None;
        }
        let side = smoothstep(self.half.x - BULWARK_FOOT, self.half.x - 0.08, l.x.abs());
        let end = self.gate(l.y > 0.0) * smoothstep(self.half.y - BULWARK_FOOT, self.half.y - 0.08, l.y.abs());
        Some(self.height + BULWARK * side.max(end))
    }
}

#[derive(Clone)]
pub struct Road {
    pub name: &'static str,
    pub kind: Surface,
    pub half_width: f32,
    /// Centreline, about 4 m apart: x, road height, z.
    pub pts: Vec<Vec3>,
    /// How far gone it is at each of those points: 0 looked after .. 1.
    pub worn: Vec<f32>,
    /// Holes and patches, by the stretch between two points they lie in.
    pub flaws: Vec<Vec<paving::Flaw>>,
    /// Which way each of `pts` faces, square to where it is measured from.
    across: Vec<Vec2>,
}

impl Road {
    /// How high the road stands beside a point whose nearest stretch is
    /// `seg`. Each stretch is measured between the lines that halve its two
    /// corners, so a climbing road turns smoothly: square to the stretch,
    /// the inside of every steep bend would have a stair across it.
    fn height_beside(&self, seg: usize, p: Vec2) -> f32 {
        let (a, b) = (self.pts[seg], self.pts[seg + 1]);
        let from = (p - a.xz()).dot(self.across[seg]).max(0.0);
        let left = (b.xz() - p).dot(self.across[seg + 1]).max(0.0);
        mix(a.y, b.y, if from + left > 1e-4 { from / (from + left) } else { 0.5 })
    }

    /// Which way each point of a line faces: along the line that halves its corner.
    fn facing(pts: &[Vec3]) -> Vec<Vec2> {
        let way = |i: usize| (pts[i + 1].xz() - pts[i].xz()).normalize_or_zero();
        let last = pts.len() - 2;
        (0..pts.len()).map(|i| (way(i.saturating_sub(1).min(last)) + way(i.min(last))).normalize_or(way(i.min(last)))).collect()
    }
}

/// How far out the bank goes from a road this much above or below the land, m.
fn bank(by: f32) -> f32 {
    (by * 1.8).clamp(SHOULDER, BANK)
}

/// How a road is described before it is laid on the ground.
pub struct RoadPlan {
    pub name: &'static str,
    pub kind: Surface,
    pub half_width: f32,
    /// Steepest allowed grade along the road (rise over run).
    pub max_grade: f32,
    pub through: Vec<(f32, f32)>,
}

/// A stream's course before it is cut into the ground, source first.
pub struct BurnPlan {
    pub name: &'static str,
    pub through: Vec<(f32, f32)>,
    /// What the place where a road goes through it is called, and what the
    /// map says about it.
    pub ford: Option<(&'static str, &'static str)>,
}

/// How deep a burn runs at its mouth in a dry spell, and how much a
/// cloudburst adds, m.
pub const BURN_LOW: f32 = 0.06;
pub const BURN_RISE: f32 = 0.30;
/// How far above its bed a burn's banks stand: more than it ever rises.
const BURN_RIM: f32 = 0.5;
const FORD_RIM: f32 = 0.40;
/// How tall a ford's depth staff stands above the bed, m.
pub const GAUGE: f32 = 0.8;
/// The farthest from its middle a burn still shapes the ground: a road's
/// long ramps down to a ford.
const BURN_REACH: f32 = 42.0;
/// The farthest its own wild banks go.
const BURN_BANKS: f32 = 18.0;

/// How steeply a road climbs away from its ford: a loaded cooler with two
/// driven wheels gets up it.
const FORD_GRADE: f32 = 0.17;

/// Running water: a stony channel cut downhill to the sea. It is ground
/// like the rest, with water in it that rises after rain and pushes on
/// whatever stands in it.
#[derive(Clone)]
pub struct Burn {
    pub name: &'static str,
    /// Down the middle of the bed, about 3 m apart: x, bed height, z.
    pub pts: Vec<Vec3>,
    /// How much of a road crossing each point is, 0..1: a ford is wide,
    /// shallow-banked and kept clear of stones.
    ford: Vec<f32>,
    /// The middle of each ford, and the road that goes through it.
    pub fords: Vec<(Vec2, usize)>,
    /// How high the bed lies at each ford.
    ford_beds: Vec<f32>,
    /// How full it is running, 0 a dry spell .. 1 a cloudburst.
    spate: Arc<AtomicU32>,
}

impl Burn {
    pub fn spate(&self) -> f32 {
        f32::from_bits(self.spate.load(Ordering::Relaxed))
    }
    /// Whoever keeps the weather says how full the burn is.
    pub fn set_spate(&self, spate: f32) {
        self.spate.store(spate.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }
    /// Where its water comes from: the rain that matters falls here.
    pub fn source(&self) -> Vec2 {
        Vec2::new(self.pts[0].x, self.pts[0].z)
    }
    /// Depth of water over the middle of the bed, `along` 0 at the source
    /// .. 1 at the mouth. A burn gathers as it goes: half as deep at the top.
    pub fn depth(&self, along: f32) -> f32 {
        (BURN_LOW + BURN_RISE * self.spate()) * mix(0.5, 1.0, along)
    }
    /// How far the rain has it above its dry-spell level at its mouth, m.
    pub fn risen(&self) -> f32 {
        BURN_RISE * self.spate()
    }
    /// Depth of water in the middle of a ford.
    pub fn ford_depth(&self, ford: usize) -> f32 {
        let at = self.fords[ford].0;
        let i = (0..self.pts.len()).min_by(|&a, &b| at.distance_squared(self.pts[a].xz()).total_cmp(&at.distance_squared(self.pts[b].xz()))).unwrap();
        self.depth(i as f32 / (self.pts.len() - 1) as f32)
    }
}

/// The nearest stretch of a burn to a point.
#[derive(Clone, Copy)]
struct BurnHit {
    burn: usize,
    /// Distance from the middle of the bed.
    d: f32,
    bed: f32,
    ford: f32,
    /// 0 at the source .. 1 at the mouth.
    along: f32,
    /// Unit vector downstream.
    dir: Vec2,
}

impl BurnHit {
    /// Half the width of the flat of the bed, and how far its banks run out.
    fn shape(&self) -> (f32, f32) {
        (mix(0.7, 2.2, self.ford), mix(1.4, 3.6, self.ford))
    }
    /// How much of the bed this is: 1 in the stones, 0 at the top of the bank.
    fn stony(&self) -> f32 {
        let (flat, bank) = self.shape();
        1.0 - smoothstep(flat, flat + bank * 0.8, self.d)
    }
}

/// What the ground is before fine detail.
#[derive(Clone)]
struct Core {
    h: f32,
    /// How strongly a road shapes this point, 0..1.
    blend: f32,
    /// The road under it, if any.
    road: Option<On>,
    /// How far in from the edge of the nearest carriageway, m; below 0 off it.
    rim: f32,
    burn: Option<BurnHit>,
    /// How much of it is stone a hot spring has laid down, 0..1.
    sinter: f32,
    /// How much bare rock shows, once anybody has worked it out (`stone`).
    stone: OnceCell<f32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlaceKind {
    Depot,
    Village,
    Lookout,
    Shore,
    Ruin,
    /// A hut kept for whoever needs it.
    Shelter,
    Summit,
    Water,
}

#[derive(Clone)]
pub struct Place {
    pub name: &'static str,
    pub kind: PlaceKind,
    pub pos: Vec2,
    /// Coming this close logs the place.
    pub radius: f32,
    /// What the map says once the rover has been there.
    pub note: &'static str,
    /// Batteries charge here.
    pub charger: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    House,
    Shed,
    Depot,
    Mast,
    Crate,
    Pier,
    Bunker,
    Cairn,
    Charger,
    JettyCharger,
    /// A skiff hauled out on trestles.
    Skiff,
    /// A radio relay mast.
    Relay,
    /// The dish Tango TV comes in by, and the village's set (`telly`).
    Dish,
    Telly,
    /// A boulder or a rib of bedrock standing out of the turf.
    Rock,
    /// A wind-shaped willow thicket, too dense to push through.
    Willow,
    /// The trunk of a Sitka spruce or of an alder. Its boughs are overhead.
    Spruce,
    Alder,
    /// A post with a finger board for each way on from a junction.
    Signpost,
    /// A marker pole on the verge of a gravel road.
    Post,
    /// A rescue hut.
    Hut,
    Bench,
    /// The back wall of a three-sided shelter by a slip. Its roof comes
    /// forward over a bench, and there is nothing under that to run into.
    Shelter,
    /// A board with the ferry's times on it.
    Timetable,
    /// One run of post-and-rail fence.
    Fence,
    /// A small stationary engine with a flywheel.
    Engine,
    /// A log along two trestles with a two-handed saw across it.
    Sawhorse,
    /// Logs stacked between stakes.
    Logs,
    /// The solid part of a landing or its steps at a front door (`plots`).
    Porch,
    /// A lean-to built onto the side of a house.
    Leanto,
    /// A heating-oil tank on a timber cradle.
    Tank,
    /// Crab pots stacked for the season.
    Pots,
    Woodpile,
    /// What the wood for one is split on.
    Block,
    /// A rack of split fish drying in the wind.
    DryRack,
    /// A washing line between two posts.
    Line,
    /// A dinghy turned over on the grass.
    Dinghy,
    /// A rain barrel under the eave.
    Barrel,
    /// A lamp on a pole by the road.
    StreetLamp,
    /// A mooring post on the jetty.
    Bollard,
    /// A timber pile at the water's edge.
    Pile,
    /// A boat lying to a mooring off the jetty.
    Boat,
    /// A board with a card pinned up for every load that wants carrying.
    JobBoard,
    /// A board beside a bridge that is wanted, `tint` being which.
    Works,
    /// The whale on Wrack Sands: a foot of its jaw, or with `tint` 1 the
    /// root of its tail.
    Whale,
    /// One post of a goal on a village green, `tint` being which end's.
    GoalPost,
    /// A table of vegetables under a bit of roof, `tint` being which side.
    Stall,
    /// What a regular load fills, `tint` being which run: a drying rack, a
    /// wool bin, a trough.
    Store,
    /// Half an oil drum that a settlement's evening fire is lit in.
    Brazier,
    /// A staff standing in a burn just below a ford, banded every ten
    /// centimetres from the bed up, to read the depth off.
    Gauge,
    /// The lighthouse on Tern Holm.
    Light,
    /// A clock with one hand that goes round once a tide.
    TideClock,
    /// A length of wall of a building that can be driven into (`halls`).
    Wall,
    /// A piece of the roof over one. There is a way under it, which
    /// nothing else that stands on the island has.
    Vault,
    /// A bench along the wall of one: with `tint` 0 for working at, with 1 a
    /// low one that parts are stood on.
    Workbench,
    /// A step of the rack in one that a driver's own parts are kept on, `tint`
    /// being which: 0 the low one in front.
    Shelf,
}

/// One board on a signpost.
#[derive(Clone, Copy, Debug)]
pub struct Finger {
    pub place: usize,
    /// Which way the board points, radians clockwise from north.
    pub heading: f32,
    /// How far it is by road.
    pub metres: f32,
    /// The road the way starts on.
    pub kind: Surface,
}

/// A signpost at a junction. Coming up to one tells the rover where the
/// roads go.
#[derive(Clone, Debug)]
pub struct Sign {
    pub pos: Vec2,
    pub fingers: Vec<Finger>,
}

/// Something low growing on the ground. It gives under a wheel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Growth {
    Tussock,
    Heath,
    Lupine,
    Fern,
    /// Cow parsnip: putchki, to everybody here.
    Putchki,
}

#[derive(Clone, Copy, Debug)]
pub struct Tuft {
    pub kind: Growth,
    pub pos: Vec3,
    pub size: f32,
}

/// A solid box standing on the ground: a house, a shed, a crate.
#[derive(Clone, Copy, Debug)]
pub struct Obstacle {
    pub look: Look,
    pub centre: Vec3,
    pub half: Vec3,
    pub yaw: f32,
    /// Which paint, out of the village's handful.
    pub tint: u8,
}

impl Obstacle {
    /// The whole of a building that can be driven into: its walls are what
    /// is solid.
    pub fn hollow(&self) -> bool {
        self.look == Look::Depot && matches!(self.tint, 0 | 2)
    }
    pub fn to_local(&self, p: Vec3) -> Vec3 {
        let d = p - self.centre;
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(c * d.x - s * d.z, d.y, s * d.x + c * d.z)
    }
    pub fn dir_to_world(&self, v: Vec3) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(c * v.x + s * v.z, v.y, -s * v.x + c * v.z)
    }
}

#[derive(Clone)]
pub struct Lake {
    pub centre: Vec2,
    pub radius: f32,
    pub level: f32,
}

/// The plan of the islands. `landform.rs` makes the ground from the first four.
pub struct Layout {
    pub bumps: Vec<Bump>,
    pub spines: Vec<Spine>,
    pub troughs: Vec<Trough>,
    pub cliffs: Vec<Cliff>,
    pub lakes: Vec<Lake>,
    pub roads: Vec<RoadPlan>,
    pub burns: Vec<BurnPlan>,
    pub places: Vec<Place>,
    /// Flat pads to level under settlements: centre, radius.
    pub pads: Vec<(Vec2, f32)>,
    /// Kept and drained like those, but left on the slope it is on.
    pub kept: Vec<(Vec2, f32)>,
    /// Where the hot spring comes out, if there is one.
    pub spring: Option<spring::Plan>,
    /// Bridges there could be, from one road's end to another's.
    pub spans: Vec<spans::SpanPlan>,
}

/// Where on a road a point is.
#[derive(Clone, Copy)]
struct On {
    road: usize,
    lateral: f32,
    /// The stretch it is beside and how far along that, 0..1.
    seg: usize,
    t: f32,
}

struct RoadHit {
    seg: usize,
    t: f32,
    /// Distance from the centreline.
    d: f32,
    /// Signed offset to the right of the road's direction.
    lateral: f32,
    h: f32,
    road: usize,
}

/// Copying one is cheap: the copies share the shape of the land and
/// everything that moves on it.
#[derive(Clone)]
pub struct World {
    pub seed: u32,
    base: Arc<Vec<f32>>,
    slope: Arc<Vec<f32>>,
    /// Where water gathers and the wind is kept off (see `habitat`).
    cover: Arc<cover::Cover>,
    pub roads: Vec<Road>,
    /// How they join, once anybody has asked the way.
    net: OnceLock<Arc<Net>>,
    road_hash: Arc<Lines>,
    pub burns: Vec<Burn>,
    burn_hash: Arc<Lines>,
    pub places: Vec<Place>,
    pub obstacles: Vec<Obstacle>,
    obstacle_hash: Vec<Vec<u32>>,
    pub signs: Vec<Sign>,
    pub lakes: Vec<Lake>,
    /// Settled ground that is kept drained: centre, radius.
    dry: Vec<(Vec2, f32)>,
    /// A test bench: one endless tilted plane of one surface.
    bench: Option<(Surface, f32, f32)>,
    /// The ferry's deck, wherever it is just now.
    pub deck: Option<Arc<Deck>>,
    /// The skiff has gone from its trestles on the green: it is in the
    /// water, and whoever keeps the boat says where (see `skiff`).
    skiff_away: Arc<AtomicBool>,
    /// How high the sea stands (see `tide`): never above 0.
    tide: Arc<AtomicU32>,
    /// Where wheels and feet have pressed the ground.
    pub marks: Arc<Marks>,
    /// The ground dug out for the houses, their steps and their paths.
    pub plots: Arc<plots::Plots>,
    pub spring: Option<Arc<spring::Spring>>,
    /// Bridges, as far as they have been built (`works`).
    pub spans: Vec<Arc<spans::Span>>,
}

impl World {
    pub fn new(seed: u32) -> World {
        Self::build(seed, crate::island::layout())
    }

    pub fn build(seed: u32, layout: Layout) -> World {
        let mut base = landform::raise(&layout, seed);
        // Level a pad under each settlement so buildings have somewhere to stand.
        for &(c, r) in &layout.pads {
            let centre_h = sample_grid(&base, c.x, c.y).max(2.5);
            let (x0, x1) = (((c.x - r) / CELL) as usize, ((c.x + r) / CELL) as usize + 1);
            let (z0, z1) = (((c.y - r) / CELL) as usize, ((c.y + r) / CELL) as usize + 1);
            for iz in z0..=z1.min(GD - 1) {
                for ix in x0..=x1.min(GW - 1) {
                    let d = Vec2::new(ix as f32 * CELL, iz as f32 * CELL).distance(c);
                    let t = 1.0 - smoothstep(r * 0.45, r, d);
                    let h = &mut base[iz * GW + ix];
                    // Keep a little fall across the pad so it still drains.
                    *h = mix(*h, centre_h + (*h - centre_h) * 0.18, t);
                }
            }
        }
        // Each lake digs its own bowl: the water stands just under the lowest
        // point of the rim, and `level` arrives as the depth at the middle.
        let mut lakes = layout.lakes;
        for lake in &mut lakes {
            let (c, r) = (lake.centre, lake.radius);
            let mut rim = f32::MAX;
            for k in 0..96 {
                let a = k as f32 / 96.0 * std::f32::consts::TAU;
                rim = rim.min(sample_grid(&base, c.x + a.cos() * r, c.y + a.sin() * r));
            }
            let (level, depth) = (rim - 0.6, lake.level);
            let (x0, x1) = (((c.x - r) / CELL) as usize, ((c.x + r) / CELL) as usize + 1);
            let (z0, z1) = (((c.y - r) / CELL) as usize, ((c.y + r) / CELL) as usize + 1);
            for iz in z0..=z1.min(GD - 1) {
                for ix in x0..=x1.min(GW - 1) {
                    let d = Vec2::new(ix as f32 * CELL, iz as f32 * CELL).distance(c) / r;
                    if d >= 1.0 {
                        continue;
                    }
                    let floor = level - depth * (1.0 - d * d);
                    let h = &mut base[iz * GW + ix];
                    *h = mix(floor, *h, smoothstep(0.45, 1.0, d));
                }
            }
            lake.level = level;
        }
        let mut world = World {
            seed,
            slope: Arc::default(),
            base: Arc::new(base),
            cover: Arc::default(),
            roads: Vec::new(),
            net: OnceLock::new(),
            road_hash: Arc::default(),
            burns: Vec::new(),
            burn_hash: Arc::default(),
            places: layout.places,
            obstacles: Vec::new(),
            obstacle_hash: vec![Vec::new(); HW * HD],
            signs: Vec::new(),
            lakes,
            dry: layout.pads.iter().chain(&layout.kept).copied().collect(),
            bench: None,
            deck: None,
            skiff_away: Arc::default(),
            tide: Arc::default(),
            marks: Arc::default(),
            plots: Arc::default(),
            spring: None,
            spans: Vec::new(),
        };
        // Roads are laid one at a time so a later road meets an earlier one
        // at the height it was actually built.
        for plan in layout.roads {
            world.lay_road(plan);
        }
        let mut slope = vec![0.0f32; GW * GD];
        for iz in 1..GD - 1 {
            for ix in 1..GW - 1 {
                let dx = world.base[iz * GW + ix + 1] - world.base[iz * GW + ix - 1];
                let dz = world.base[(iz + 1) * GW + ix] - world.base[(iz - 1) * GW + ix];
                slope[iz * GW + ix] = (dx * dx + dz * dz).sqrt() / (2.0 * CELL);
            }
        }
        world.slope = Arc::new(slope);
        // Water finds its way down after the roads are in, and goes
        // straight through any that lie across it.
        for plan in layout.burns {
            world.lay_burn(plan);
        }
        world.cover = Arc::new(cover::Cover::survey(&world.base, &world.slope, &world.lakes, &world.burns));
        world.wear_roads();
        world.spring = layout.spring.map(|plan| Arc::new(spring::Spring::dig(plan, |p| world.core(p.x, p.y).h)));
        // A bridge is as high at each end as the road it goes on from.
        let top = |p: Vec2| Vec3::new(p.x, world.core(p.x, p.y).h + 0.03, p.y);
        world.spans = layout.spans.iter().map(|s| Arc::new(spans::Span::new(s.name, top(s.from), top(s.to), |p| world.core(p.x, p.y).h))).collect();
        // A depth staff in the water at the downstream edge of each ford.
        let staffs: Vec<Obstacle> = world
            .burns
            .iter()
            .enumerate()
            .flat_map(|(b, burn)| (0..burn.fords.len()).map(move |k| (b, k)))
            .map(|(b, k)| {
                let (at, road) = world.burns[b].fords[k];
                let down = world.land(at.x, at.y).flow.normalize_or_zero();
                // Square off the road, not down the burn: a road that
                // crosses on the slant would otherwise have it in the ruts.
                let pts = &world.roads[road].pts;
                let near = (0..pts.len()).min_by(|&i, &j| pts[i].xz().distance_squared(at).total_cmp(&pts[j].xz().distance_squared(at))).unwrap_or(0);
                let along = (pts[(near + 1).min(pts.len() - 1)] - pts[near.saturating_sub(1)]).xz().normalize_or_zero();
                let off = Vec2::new(-along.y, along.x);
                let off = if off.dot(down) < 0.0 { -off } else { off };
                let p = at + off * (world.roads[road].half_width + 1.3);
                let bed = world.burns[b].ford_beds[k];
                Obstacle { look: Look::Gauge, centre: Vec3::new(p.x, bed + GAUGE * 0.5, p.y), half: Vec3::new(0.035, GAUGE * 0.5, 0.035), yaw: down.x.atan2(-down.y), tint: b as u8 }
            })
            .collect();
        for o in staffs {
            world.add_obstacle(o);
        }
        // The ferry runs between the ends of the two slips, if both were built.
        let slip_end = |name: &str| world.roads.iter().find(|r| r.name == name).and_then(|r| r.pts.last()).map(|p| Vec2::new(p.x, p.z));
        if let (Some(west), Some(east)) = (slip_end("Narrows Slip"), slip_end("Ramsfold Slip")) {
            world.deck = Some(Arc::new(Deck::new(west, east, SLIP_HEIGHT + 0.04)));
        }
        let lots = crate::island::lots(&world);
        world.plots = Arc::new(plots::Plots::new(lots.plots(&world), crate::island::halls(&world)));
        for o in crate::island::furnish(&world, lots) {
            world.add_obstacle(o);
        }
        let (signs, posts) = crate::island::signs(&world);
        for o in posts {
            world.add_obstacle(o);
        }
        world.signs = signs;
        // Paths are worn round whatever is in the way by now.
        world.plots = Arc::new(plots::Plots::tread(&world));
        // Last, what nobody put there: it grows and lies around whatever
        // has been built.
        for o in crate::island::wild(&world) {
            world.add_obstacle(o);
        }
        world
    }

    /// A featureless plane of one surface, rising `grade_x` per metre east
    /// and `grade_z` per metre south, for trying one thing at a time.
    pub fn bench(surface: Surface, grade_x: f32, grade_z: f32) -> World {
        World {
            seed: 0,
            base: Arc::default(),
            slope: Arc::default(),
            cover: Arc::default(),
            roads: Vec::new(),
            net: OnceLock::new(),
            road_hash: Arc::default(),
            burns: Vec::new(),
            burn_hash: Arc::default(),
            places: Vec::new(),
            obstacles: Vec::new(),
            obstacle_hash: vec![Vec::new(); HW * HD],
            signs: Vec::new(),
            lakes: Vec::new(),
            dry: Vec::new(),
            bench: Some((surface, grade_x, grade_z)),
            deck: None,
            skiff_away: Arc::default(),
            tide: Arc::default(),
            marks: Arc::default(),
            plots: Arc::default(),
            spring: None,
            spans: Vec::new(),
        }
    }

    /// The same land as an island apart: nobody's marks on it, and a sea, a
    /// ferry and burns of its own. Nothing that happens on one is seen from
    /// the other, so any number of games can share the making of it.
    pub fn apart(&self) -> World {
        World {
            marks: Arc::default(),
            tide: Arc::default(),
            skiff_away: Arc::default(),
            deck: self.deck.as_ref().map(|d| Arc::new(Deck::new(d.west, d.east, d.height))),
            burns: self.burns.iter().map(|b| Burn { spate: Arc::default(), ..b.clone() }).collect(),
            spring: self.spring.as_ref().map(|s| Arc::new(s.apart())),
            spans: self.spans.iter().map(|s| Arc::new(s.apart())).collect(),
            ..self.clone()
        }
    }

    fn base_at(&self, x: f32, z: f32) -> f32 {
        sample_grid(&self.base, x, z)
    }

    /// The broad shape of the land, before roads and fine detail.
    pub fn landform(&self, x: f32, z: f32) -> f32 {
        if self.bench.is_some() { self.ground(x, z).height } else { self.base_at(x, z) }
    }

    /// How strongly a road, its shoulder or its banks shape this spot (0..1).
    pub fn road_shaped(&self, x: f32, z: f32) -> f32 {
        if self.bench.is_some() { 0.0 } else { self.core(x, z).blend }
    }

    /// Whether a spot and everything within `margin` of it is clear of every carriageway.
    pub fn off_road(&self, x: f32, z: f32, margin: f32) -> bool {
        (0..8).all(|k| {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            self.core(x + a.cos() * margin, z + a.sin() * margin).road.is_none()
        }) && self.core(x, z).road.is_none()
    }

    /// Kept, drained ground around a settlement.
    pub fn settled(&self, p: Vec2) -> bool {
        self.dry.iter().any(|(c, r)| c.distance(p) < *r)
    }

    pub fn slope_at(&self, x: f32, z: f32) -> f32 {
        let gx = (x / CELL).clamp(0.0, (GW - 2) as f32);
        let gz = (z / CELL).clamp(0.0, (GD - 2) as f32);
        let (ix, iz) = (gx as usize, gz as usize);
        let (fx, fz) = (gx - ix as f32, gz - iz as f32);
        let s = |i: usize, j: usize| self.slope[j * GW + i];
        mix(
            mix(s(ix, iz), s(ix + 1, iz), fx),
            mix(s(ix, iz + 1), s(ix + 1, iz + 1), fx),
            fz,
        )
    }

    fn lay_road(&mut self, plan: RoadPlan) {
        let flat = course(&plan.through, 4.0);
        // Follow the ground, never below the tide, then ease the grades.
        // Only the road to the holm was laid for low water.
        let least = if plan.name == STRAND { STRAND_CROWN } else { 1.2 };
        let ground: Vec<f32> = flat.iter().map(|p| self.core(p.x, p.y).h.max(least)).collect();
        // Where this road crosses or joins one already built, it takes that
        // road's height exactly, so the crossing is flush.
        let mut pinned: Vec<bool> = flat.iter().map(|p| self.core(p.x, p.y).road.is_some()).collect();
        let mut h = ground.clone();
        let n = h.len();
        pinned[0] = true;
        let window = if plan.kind == Surface::Dirt { 2 } else { 5 };
        for _ in 0..3 {
            let prev = h.clone();
            for i in 1..n - 1 {
                if pinned[i] {
                    continue;
                }
                let (a, b) = (i.saturating_sub(window), (i + window).min(n - 1));
                h[i] = prev[a..=b].iter().sum::<f32>() / (b - a + 1) as f32;
            }
        }
        for _ in 0..4 {
            for i in 1..n {
                if pinned[i] {
                    continue;
                }
                let ds = flat[i].distance(flat[i - 1]);
                h[i] = h[i].clamp(h[i - 1] - plan.max_grade * ds, h[i - 1] + plan.max_grade * ds);
            }
            for i in (0..n - 1).rev() {
                if pinned[i] {
                    continue;
                }
                let ds = flat[i].distance(flat[i + 1]);
                h[i] = h[i].clamp(h[i + 1] - plan.max_grade * ds, h[i + 1] + plan.max_grade * ds);
            }
        }
        // A level stone apron at the foot of the ramp gives the rover
        // room to brake and unload before the end of the jetty.
        if plan.name == "Jetty" {
            let start = flat.iter().position(|p| p.distance(flat[n - 1]) <= 24.0).unwrap();
            let deck = h[start];
            h[start..].fill(deck);
        }
        // A ferry slip ends level, at the height of the deck that meets it.
        if plan.name.ends_with("Slip") {
            let start = flat.iter().position(|p| p.distance(flat[n - 1]) <= 16.0).unwrap();
            h[start..].fill(SLIP_HEIGHT);
            for i in (0..start).rev() {
                let ds = flat[i].distance(flat[i + 1]);
                h[i] = h[i].clamp(h[i + 1] - plan.max_grade * ds, h[i + 1] + plan.max_grade * ds);
            }
        }
        let pts: Vec<Vec3> = flat.iter().zip(&h).map(|(p, h)| Vec3::new(p.x, *h, p.y)).collect();
        landform::meet(&mut Arc::make_mut(&mut self.base)[..], &pts);
        let road = self.roads.len() as u16;
        Arc::make_mut(&mut self.road_hash).lay(road, &pts, plan.half_width + BANK, LEGS);
        self.net = OnceLock::new();
        self.roads.push(Road {
            name: plan.name,
            kind: plan.kind,
            half_width: plan.half_width,
            across: Road::facing(&pts),
            pts,
            worn: Vec::new(),
            flaws: Vec::new(),
        });
    }

    pub fn add_obstacle(&mut self, o: Obstacle) {
        let id = self.obstacles.len() as u32;
        let r = o.half.x.hypot(o.half.z) + 1.0;
        for cz in ((o.centre.z - r) / HASH_CELL) as usize..=((o.centre.z + r) / HASH_CELL) as usize {
            for cx in ((o.centre.x - r) / HASH_CELL) as usize..=((o.centre.x + r) / HASH_CELL) as usize {
                if cx < HW && cz < HD {
                    self.obstacle_hash[cz * HW + cx].push(id);
                }
            }
        }
        self.obstacles.push(o);
    }

    /// What stands on the ground and might touch a point near `(x, z)`.
    pub fn obstacles_near(&self, x: f32, z: f32) -> impl Iterator<Item = &Obstacle> {
        self.solids_near(x, z).filter(|o| o.look != Look::Vault && !(o.look == Look::Works && o.tint == spans::UNDER))
    }

    /// The same with any roof overhead and what is under a bridge, for whatever goes by height as well.
    pub fn solids_near(&self, x: f32, z: f32) -> impl Iterator<Item = &Obstacle> {
        let cx = ((x / HASH_CELL) as usize).min(HW - 1);
        let cz = ((z / HASH_CELL) as usize).min(HD - 1);
        let away = self.skiff_away();
        self.obstacle_hash[cz * HW + cx].iter().map(|&i| &self.obstacles[i as usize]).filter(move |o| !(away && o.look == Look::Skiff) && !o.hollow()).chain(self.spans.iter().flat_map(move |s| s.solids(x, z)))
    }

    /// Is this spot under a house, or within `margin` of its walls? Nothing
    /// grows up through somebody's floor.
    pub fn under_house(&self, x: f32, z: f32, margin: f32) -> bool {
        let p = Vec2::new(x, z);
        self.plots.slab(p).is_some() || self.spans.iter().any(|s| s.crosses(p, margin)) || self.obstacles_near(x, z).filter(|o| o.look == Look::House).any(|o| {
            let at = o.to_local(Vec3::new(x, o.centre.y, z));
            at.x.abs() < o.half.x + margin && at.z.abs() < o.half.z + margin
        })
    }

    /// Has the skiff gone from the green? Then nothing stands there to run into.
    pub fn skiff_away(&self) -> bool {
        self.skiff_away.load(Ordering::Relaxed)
    }

    /// Whoever keeps the boat says whether it is still up on its trestles.
    pub fn set_skiff_away(&self, away: bool) {
        self.skiff_away.store(away, Ordering::Relaxed);
    }

    fn road_hits(&self, x: f32, z: f32, land: f32, out: &mut [Option<RoadHit>; 3]) {
        if !(0.0..WORLD_W).contains(&x) || !(0.0..WORLD_D).contains(&z) {
            return;
        }
        let p = Vec2::new(x, z);
        for &(r, s) in self.road_hash.at(p) {
            let road = &self.roads[r as usize];
            let (a, b) = (road.pts[s as usize], road.pts[s as usize + 1]);
            let (a2, b2) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
            let ab = b2 - a2;
            let t = ((p - a2).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            let near = a2 + ab * t;
            let d = p.distance(near);
            if d > road.half_width + BANK {
                continue;
            }
            let hit = RoadHit {
                seg: s as usize,
                t,
                d,
                lateral: ab.perp_dot(p - a2) / ab.length(),
                h: mix(a.y, b.y, t),
                road: r as usize,
            };
            // One best hit per road, up to three roads at a junction: the
            // three nearest, whatever order they come in.
            let past = |o: &RoadHit| o.d - self.roads[o.road].half_width;
            let slot = out
                .iter()
                .position(|o| o.as_ref().is_some_and(|o| o.road == hit.road))
                .or_else(|| out.iter().position(|o| o.is_none()));
            if let Some(slot) = slot {
                if out[slot].as_ref().is_none_or(|o| hit.d < o.d) {
                    out[slot] = Some(hit);
                }
            } else if let Some(far) = out.iter_mut().flatten().max_by(|a, b| past(a).total_cmp(&past(b)))
                && past(&hit) < past(far)
            {
                *far = hit;
            }
        }
        let yard = out.iter().flatten().any(|o| self.roads[o.road].half_width > YARD);
        for hit in out.iter_mut().flatten() {
            hit.h = self.roads[hit.road].height_beside(hit.seg, p);
            self.other_legs(p, (!yard).then_some(land), hit);
        }
    }

    /// Inside a bend the nearest stretch of road is suddenly another one,
    /// which may be metres higher. So beside the carriageway every stretch
    /// counts for the height of the bank, by how nearly it is the nearest.
    /// A stretch comes in at nothing, and none takes over all at once.
    /// With `land`, how high the land is here, roads that cannot matter are
    /// passed over. A yard goes by the height of every road near it.
    fn other_legs(&self, p: Vec2, land: Option<f32>, hit: &mut RoadHit) {
        let road = &self.roads[hit.road];
        // The carriageway itself keeps its own height.
        let clear = smoothstep(road.half_width, road.half_width + 1.5, hit.d);
        if clear <= 0.0 {
            return;
        }
        let near = || self.road_hash.at(p).iter().filter(|l| l.0 as usize == hit.road).map(|l| l.1 as usize);
        // Most of the land by a road is out past the foot of any bank it
        // could have here, whichever stretch it went by.
        if let Some(land) = land {
            let most = near().map(|s| (land - road.pts[s].y).abs().max((land - road.pts[s + 1].y).abs())).fold(0.0, f32::max);
            if hit.d - road.half_width >= bank(most) {
                return;
            }
        }
        let (mut sum, mut all) = (0.0, 0.0);
        let far = (hit.d + LEGS).powi(2);
        for s in near() {
            let (a, b) = (road.pts[s].xz(), road.pts[s + 1].xz());
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            let d = p.distance_squared(a + (b - a) * t);
            if d < far {
                let w = 1.0 - smoothstep(0.0, LEGS, d.sqrt() - hit.d);
                sum += road.height_beside(s, p) * w;
                all += w;
            }
        }
        if all > 0.0 {
            hit.h = mix(hit.h, sum / all, clear);
        }
    }

    /// The ground before fine detail: its height, the road over it and the
    /// burn through it.
    fn core(&self, x: f32, z: f32) -> Core {
        let b = self.base_at(x, z);
        let mut hits = [None, None, None];
        self.road_hits(x, z, b, &mut hits);
        let (mut wsum, mut hsum, mut blend) = (0.0, 0.0, 0.0f32);
        // How much of a carriageway or its verge this is.
        let mut kept = 0.0f32;
        let mut on: Option<On> = None;
        let mut rim = f32::MIN;
        for hit in hits.iter().flatten() {
            let hw = self.roads[hit.road].half_width;
            // Deep cuts and high fills get long banks, never walls. A level
            // yard beside a climbing road eases into it at a grade that
            // wheels can manage.
            let step = if hw > YARD { hits.iter().flatten().map(|o| (o.h - hit.h).abs() * (1.0 - smoothstep(BANK * 0.4, BANK, o.d - self.roads[o.road].half_width))).fold(0.0, f32::max) } else { 0.0 };
            let shoulder = bank((b - hit.h).abs()).max((step * 12.0).min(BANK));
            let t = 1.0 - smoothstep(hw, hw + shoulder, hit.d);
            let w = t * t + 1e-4;
            wsum += w;
            hsum += hit.h * w;
            blend = blend.max(t);
            kept = kept.max(1.0 - smoothstep(hw, hw + 4.0, hit.d));
            rim = rim.max(hw - hit.d);
            // The better-surfaced road wins where two overlap.
            if hit.d <= hw && on.is_none_or(|o| self.roads[hit.road].kind.grip() > self.roads[o.road].kind.grip()) {
                on = Some(On { road: hit.road, lateral: hit.lateral, seg: hit.seg, t: hit.t });
            }
        }
        let mut h = if wsum == 0.0 { b } else { mix(b, hsum / wsum, blend) };
        let mut burn = self.burn_hit(x, z);
        if let Some(hit) = &mut burn {
            // On a road by a ford, the ford is all there is: one level bed
            // right across the carriageway, whatever the burn is doing in
            // the rocks just above and below.
            let b = &self.burns[hit.burn];
            let here = Vec2::new(x, z);
            // (How much of this spot is road at a ford, and how high the
            // road comes through there.)
            let mut at_ford = (0.0, h);
            if let (true, Some(k)) = (kept > 0.0, (0..b.fords.len()).min_by(|&i, &j| b.fords[i].0.distance_squared(here).total_cmp(&b.fords[j].0.distance_squared(here)))) {
                let out = b.fords[k].0.distance(here);
                let near = kept * (1.0 - smoothstep(BURN_REACH - 9.0, BURN_REACH, out));
                let level = b.ford_beds[k];
                // The road comes down to the water and climbs away again
                // at one steady grade until it is back on its own line.
                let ramp = (out - 3.0).max(0.0);
                let ramp = FORD_GRADE * ramp * ramp / (ramp + 1.0);
                at_ford = (near, h.clamp(level - ramp, level + ramp));
                hit.bed = mix(hit.bed, level, near);
                hit.ford = mix(hit.ford, 1.0, near);
            }
            // The bed, a bank either side that always stands above the
            // water, and beyond it a slope out to the land as it was.
            let (flat, bank) = hit.shape();
            let rim = hit.bed + mix(BURN_RIM, FORD_RIM, hit.ford);
            let top = flat + bank;
            let cut = if hit.d <= top {
                mix(hit.bed, rim, smoothstep(flat, top, hit.d))
            } else {
                // A road is eased down to its ford; wild banks can be steep.
                let run = ((h - rim).abs() * mix(1.6, 5.0, hit.ford)).clamp(mix(1.0, 2.5, hit.ford), BURN_BANKS - top);
                mix(rim, h, smoothstep(top, top + run, hit.d))
            };
            // The water keeps its channel through the road: never higher
            // than the bed and its banks where the burn itself runs.
            let (near, ramp) = at_ford;
            let through = ramp.min(mix(hit.bed, rim, smoothstep(flat, top, hit.d)) + (hit.d - top).max(0.0) * 0.5);
            // Away from its ford a road keeps its own grade, however close
            // the water runs beside it.
            h = (1.0 - kept) * cut + near * through + (kept - near) * h;
        }
        // Nobody digs up the road to put a house beside it.
        if on.is_none() {
            h = self.plots.dug(Vec2::new(x, z), h, -rim);
        }
        let mut sinter = 0.0;
        if let Some(spring) = &self.spring {
            (h, sinter) = spring.dug(Vec2::new(x, z), h);
        }
        Core { h, blend: if wsum == 0.0 { 0.0 } else { blend }, road: on, rim, burn, sinter, stone: OnceCell::new() }
    }

    /// Where the water stands at one point down a burn's bed, and how far
    /// to either side its banks hold it: what there is to draw.
    pub fn burn_water(&self, burn: usize, i: usize) -> (f32, f32) {
        let p = self.burns[burn].pts[i];
        match self.core(p.x, p.z).burn {
            Some(hit) => {
                let (flat, bank) = hit.shape();
                (hit.bed + self.burns[hit.burn].depth(hit.along), flat + bank)
            }
            None => (p.y, 0.0),
        }
    }

    /// The nearest stretch of running water, if one shapes this point.
    fn burn_hit(&self, x: f32, z: f32) -> Option<BurnHit> {
        if self.burns.is_empty() || !(0.0..WORLD_W).contains(&x) || !(0.0..WORLD_D).contains(&z) {
            return None;
        }
        let p = Vec2::new(x, z);
        let mut best: Option<BurnHit> = None;
        for &(b, s) in self.burn_hash.at(p) {
            let burn = &self.burns[b as usize];
            let (a3, b3) = (burn.pts[s as usize], burn.pts[s as usize + 1]);
            let (a2, b2) = (a3.xz(), b3.xz());
            let ab = b2 - a2;
            let t = ((p - a2).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            let d = p.distance(a2 + ab * t);
            if d > BURN_REACH || best.is_some_and(|o| o.d <= d) {
                continue;
            }
            best = Some(BurnHit {
                burn: b as usize,
                d,
                bed: mix(a3.y, b3.y, t),
                ford: mix(burn.ford[s as usize], burn.ford[s as usize + 1], t),
                along: (s as f32 + t) / (burn.pts.len() - 1) as f32,
                dir: ab.normalize(),
            });
        }
        best
    }

    /// Cut a burn into the ground along its course. Its bed only ever
    /// falls, so where the land rises in its way it has worn a gully.
    fn lay_burn(&mut self, plan: BurnPlan) {
        let flat = course(&plan.through, 3.0);
        let n = flat.len();
        let cores: Vec<Core> = flat.iter().map(|p| self.core(p.x, p.y)).collect();
        // A road across it makes a ford, eased in over a few metres each way.
        let crossed: Vec<usize> = (0..n).filter(|&i| cores[i].road.is_some()).collect();
        let ford: Vec<f32> = (0..n)
            .map(|i| {
                let away = crossed.iter().map(|&j| flat[i].distance(flat[j])).fold(f32::MAX, f32::min);
                1.0 - smoothstep(4.0, 12.0, away)
            })
            .collect();
        // It lies below the lower of its two banks, so it is cut into a
        // side slope and never carried along one on a levee; and a road
        // comes down to its ford without a hump on the low side.
        let mut bed: Vec<f32> = (0..n)
            .map(|i| {
                let hit = BurnHit { burn: 0, d: 0.0, bed: 0.0, ford: ford[i], along: 0.0, dir: Vec2::X };
                let (half, bank) = hit.shape();
                let around = (0..8).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * (half + bank) + flat[i]);
                let low = around.map(|p| self.core(p.x, p.y).h).fold(cores[i].h, f32::min);
                low - mix(BURN_RIM, FORD_RIM, ford[i])
            })
            .collect();
        // It leaves a lake by a notch in the rim, just under the surface.
        if let Some(lake) = self.lakes.iter().find(|l| l.centre.distance(flat[0]) < l.radius + 6.0) {
            bed[0] = bed[0].min(lake.level - 0.1);
        }
        for i in 1..n {
            bed[i] = bed[i].min(bed[i - 1] - 0.004 * flat[i].distance(flat[i - 1]));
        }
        let mut fords = Vec::new();
        let mut ford_beds = Vec::new();
        let mut i = 0;
        while i < n {
            if let Some(On { road, .. }) = cores[i].road {
                let start = i;
                while i + 1 < n && cores[i + 1].road.is_some_and(|on| on.road == road) {
                    i += 1;
                }
                fords.push((flat[(start + i) / 2], road));
                ford_beds.push(bed[(start + i) / 2]);
            }
            i += 1;
        }
        for (at, _) in &fords {
            if let Some((name, note)) = plan.ford
                && !self.places.iter().any(|p| p.name == name)
            {
                self.places.push(Place { name, kind: PlaceKind::Water, pos: *at, radius: 7.0, note, charger: false });
            }
        }
        let pts: Vec<Vec3> = flat.iter().zip(&bed).map(|(p, h)| Vec3::new(p.x, *h, p.y)).collect();
        let burn = self.burns.len() as u16;
        Arc::make_mut(&mut self.burn_hash).lay(burn, &pts, BURN_REACH, 0.0);
        self.burns.push(Burn { name: plan.name, pts, ford, fords, ford_beds, spate: Arc::default() });
    }

    /// How high the lake here stands, if there is one.
    fn lake(&self, x: f32, z: f32) -> Option<f32> {
        let p = Vec2::new(x, z);
        let pool = || self.spring.as_ref().filter(|s| s.pooled(p)).map(|s| s.level);
        self.lakes.iter().find(|l| l.centre.distance(p) < l.radius).map(|l| l.level).or_else(pool)
    }

    /// How high the water here stands just now, lake or sea.
    pub fn water_level(&self, x: f32, z: f32) -> f32 {
        self.lake(x, z).unwrap_or_else(|| self.tide())
    }

    /// How high it ever stands: what everything by the shore is built to.
    pub fn high_water(&self, x: f32, z: f32) -> f32 {
        self.lake(x, z).unwrap_or(0.0)
    }

    pub fn tide(&self) -> f32 {
        f32::from_bits(self.tide.load(Ordering::Relaxed))
    }

    /// Whoever keeps the clock says how high the sea stands.
    pub fn set_tide(&self, level: f32) {
        self.tide.store(level.min(0.0).to_bits(), Ordering::Relaxed);
    }

    /// Ground that no water ever reaches. People and sheep keep to it: what
    /// the tide has only lent is no place to be caught on.
    pub fn dry(&self, x: f32, z: f32) -> bool {
        let g = self.ground(x, z);
        g.water.is_none() && (self.bench.is_some() || g.height >= self.high_water(x, z))
    }

    /// How much of the ground below high water is ledges of bare rock.
    fn skerry(&self, x: f32, z: f32, h: f32) -> f32 {
        smoothstep(-0.05, 0.05, fbm(x / 26.0, z / 26.0, 3, self.seed ^ 35) - 0.12 - 0.5 * smoothstep(-0.7, 0.4, h))
    }

    /// Whether a height here is one the sea comes up to.
    fn shore(&self, x: f32, z: f32, h: f32) -> bool {
        h < 0.5 && self.lake(x, z).is_none()
    }

    fn classify(&self, x: f32, z: f32, core: &Core, on_road: bool) -> Surface {
        let (h, blend) = (core.h, core.blend);
        if let (true, Some(on)) = (on_road, core.road) {
            return self.roads[on.road].kind;
        }
        // The stones of a burn's bed, and the bars beside it.
        if core.burn.is_some_and(|b| b.stony() > 0.3) && h > 0.3 {
            return Surface::Gravel;
        }
        let lake = self.lake(x, z);
        if h < lake.unwrap_or_else(|| self.tide()) - 0.12 {
            return Surface::Water;
        }
        if core.sinter > 0.5 {
            return Surface::Gravel;
        }
        let n = noise(x / 23.0, z / 23.0, self.seed ^ 31);
        let slope = self.slope_at(x, z);
        if lake.is_none() && h < 2.3 + n * 0.9 {
            return if h < 0.5 && blend < 0.4 && self.skerry(x, z, h) > 0.5 { Surface::Rock } else { Surface::Sand };
        }
        if self.stone(x, z, core) > 0.5 {
            return Surface::Rock;
        }
        if h > 395.0 + n * 30.0 - slope * 40.0 {
            return Surface::Snow;
        }
        // Road shoulders are drained; the bogs start beyond them.
        if blend == 0.0 && slope < 0.14 && h > 2.4 && h < 185.0 && !self.settled(Vec2::new(x, z)) && self.bog_of(x, z, h, slope) > 0.5 {
            return Surface::Mud;
        }
        if on_road && let Some(trodden) = self.path_here(x, z) {
            return trodden;
        }
        Surface::Grass
    }

    /// How much bare rock shows through the turf: all of it on a cliff, and
    /// ribs and slabs where a hillside is too steep or too high for the
    /// soil to stay on.
    fn stone(&self, x: f32, z: f32, core: &Core) -> f32 {
        *core.stone.get_or_init(|| self.stone_of(x, z, core))
    }

    fn stone_of(&self, x: f32, z: f32, core: &Core) -> f32 {
        let slope = self.slope_at(x, z);
        let n = noise(x / 23.0, z / 23.0, self.seed ^ 31);
        let cliff = smoothstep(-0.05, 0.05, slope - 0.78 - n * 0.14);
        if cliff >= 1.0 || slope < 0.16 && core.h < 110.0 || core.blend > 0.35 || core.h < 3.5 {
            return cliff;
        }
        let bare = 0.75 * smoothstep(0.16, 0.62, slope) + 0.25 * smoothstep(110.0, 300.0, core.h);
        // Big bare shoulders first, broken up by finer ribs.
        let rib = fbm(x / 13.0, z / 13.0, 3, self.seed ^ 33) + 0.35 * fbm(x / 85.0, z / 85.0, 2, self.seed ^ 34);
        // It thins out to nothing before any of the places that have none.
        let clear = (1.0 - smoothstep(0.1, 0.35, core.blend)) * smoothstep(3.5, 4.5, core.h) * smoothstep(0.16, 0.2, slope).max(smoothstep(110.0, 118.0, core.h));
        cliff.max(smoothstep(-0.05, 0.05, rib - mix(0.62, 0.1, bare)) * clear)
    }

    /// How the stones of a road lie at a point on it.
    fn tread(&self, x: f32, z: f32, on: On) -> f32 {
        let road = &self.roads[on.road];
        let age = mix(road.worn[on.seg], road.worn[on.seg + 1], on.t);
        let lie = match road.kind {
            Surface::Gravel if road.half_width < 3.0 => paving::packed(on.lateral, age),
            Surface::Gravel => 0.3,
            _ => 0.0,
        };
        // A hole is full of what has been kicked out of it.
        let hole = self.flaws_near(on.road, on.seg).filter(|f| f.depth > 0.0).map(|f| f.inside(Vec2::new(x, z))).fold(0.0, f32::max);
        mix(lie, -0.8, hole)
    }

    /// Small-scale relief: tussocks, stones, potholes and ruts.
    fn detail(&self, x: f32, z: f32, core: &Core) -> f32 {
        let s = self.seed;
        let (blend, road) = (core.blend, core.road);
        let mut d = 0.0;
        if let (Some(burn), None) = (&core.burn, road) {
            // Cobbles the size of a fist, and the odd one the size of a head.
            let big = smoothstep(0.35, 0.8, noise(x / 0.8, z / 0.8, s ^ 71)) * 0.07;
            d += burn.stony() * (noise(x / 0.3, z / 0.3, s ^ 72) * 0.025 + big);
        }
        if blend < 1.0 {
            let slope = self.slope_at(x, z);
            let rough = 0.035 + 0.13 * smoothstep(0.45, 1.0, slope);
            let wild = noise(x / 1.4, z / 1.4, s ^ 41) * rough + noise(x / 4.7, z / 4.7, s ^ 42) * rough * 1.8;
            d += wild * (1.0 - blend) * (1.0 - core.sinter);
            // Rock stands a little out of the turf, in ledges.
            let stone = self.stone(x, z, core) * (1.0 - core.sinter);
            if stone > 0.0 {
                d += stone * (0.07 + 0.05 * smoothstep(-0.1, 0.1, noise(x / 2.3, z / 1.6, s ^ 49)));
            }
        }
        // (While the roads are still being laid none of them has aged.)
        if let Some(On { road: r, lateral, seg, t }) = road.filter(|on| !self.roads[on.road].worn.is_empty()) {
            let road = &self.roads[r];
            let age = mix(road.worn[seg], road.worn[seg + 1], t);
            // Fade the road's own texture in from its edge.
            let edge = smoothstep(road.half_width, road.half_width - 0.5, lateral.abs());
            let wear = fbm(x / 17.0, z / 17.0, 2, s ^ 43);
            d += edge
                * match road.kind {
                    // Worn asphalt: mostly smooth, with the odd settled patch.
                    Surface::Asphalt => {
                        noise(x / 0.9, z / 0.9, s ^ 44) * (0.002 + 0.005 * age) - smoothstep(0.32, 0.5, wear) * age * 0.025 * (0.5 + 0.5 * noise(x / 1.1, z / 1.1, s ^ 45))
                    }
                    // Gravel: smooth in the wheel lines, heaped between them, and
                    // shaken into ripples across the lines where it is worst.
                    Surface::Gravel => {
                        let firm = if road.half_width < 3.0 { paving::packed(lateral, age) } else { 0.3 };
                        let along = (seg as f32 + t) * 4.0;
                        let ripple = (along * std::f32::consts::TAU / 0.6).sin() * 0.0045 * smoothstep(0.6, 0.9, age) * firm.max(0.0);
                        noise(x / 0.45, z / 0.45, s ^ 47) * (0.009 - 0.006 * firm) - 0.012 * firm + ripple
                    }
                    // A dirt track: two ruts and a crown between them.
                    _ => {
                        let rut = (1.0 - smoothstep(0.1, 0.34, (lateral.abs() - 0.62).abs())) * (0.045 + 0.045 * smoothstep(-0.2, 0.4, wear));
                        noise(x / 0.7, z / 0.7, s ^ 48) * 0.02 - rut
                    }
                };
            let here = Vec2::new(x, z);
            d -= self.flaws_near(r, seg).map(|f| f.depth * f.inside(here)).sum::<f32>();
        }
        d
    }

    fn relief(&self, x: f32, z: f32) -> (Core, f32) {
        let core = self.core(x, z);
        let detail = self.detail(x, z, &core);
        (core, detail)
    }

    /// The boards over a point, if there are any: the ferry's deck, wherever
    /// that is just now, or as much of a bridge as has been laid.
    fn boards(&self, x: f32, z: f32) -> Option<f32> {
        let p = Vec2::new(x, z);
        let led_up = |s: &Arc<spans::Span>| s.run_on(p).filter(|&top| top > self.land_height(x, z));
        self.deck.as_ref().and_then(|d| d.floor(p)).or_else(|| self.spans.iter().find_map(|s| s.floor(p).or_else(|| led_up(s))))
    }

    /// Whether a way on foot is too near a rail here, or the edge of a bridge.
    pub fn railing(&self, p: Vec2, room: f32) -> bool {
        self.plots.railing(p, room) || self.spans.iter().any(|s| s.edge(p, room))
    }

    /// Whether one stride from here to there would go over a rail, or on or
    /// off the side of a bridge.
    pub fn rail_between(&self, a: Vec2, b: Vec2) -> bool {
        self.plots.rail_between(a, b) || self.spans.iter().any(|s| s.drops_between(a, b, |p| self.land_height(p.x, p.y)))
    }

    /// Everything about the ground at a point: the land, or the boards if
    /// there are some over it just now.
    pub fn ground(&self, x: f32, z: f32) -> Ground {
        if let Some(height) = self.boards(x, z) {
            return Ground { height, hard: height, surface: Surface::Deck, water: None, beside: Surface::Deck, paved: 1.0, flow: Vec2::ZERO, worn: 0.0, stone: 0.0, tread: 0.0 };
        }
        self.land(x, z)
    }

    /// The land and sea bed alone, which never move.
    pub fn land(&self, x: f32, z: f32) -> Ground {
        if let Some((surface, gx, gz)) = self.bench {
            let height = 50.0 + gx * (x - 1000.0) + gz * (z - 1000.0);
            let (flat, dug, worn) = self.pressed(x, z, || surface);
            return Ground { height: height - flat - dug, hard: height - surface.sink() - dug, surface, water: None, beside: surface, paved: 1.0, flow: Vec2::ZERO, worn, stone: 0.0, tread: 0.0 };
        }
        let (core, detail) = self.relief(x, z);
        if let Some(height) = self.doorstep(x, z).filter(|&top| top > core.h) {
            // Boards at a front door, concrete in a hall.
            let surface = if self.plots.slab(Vec2::new(x, z)).is_some() { Surface::Asphalt } else { Surface::Deck };
            return Ground { height, hard: height, surface, water: None, beside: Surface::Dirt, paved: 1.0, flow: Vec2::ZERO, worn: 0.0, stone: 0.0, tread: 0.0 };
        }
        let surface = self.classify(x, z, &core, true);
        let (flat, dug, worn) = self.pressed(x, z, || surface);
        let firm = core.h + detail - dug;
        let height = firm - flat;
        let level = self.water_level(x, z);
        let (beside, paved) = match core.road {
            Some(_) => {
                // The edge frays: grass and grit creep in over the last half metre.
                let fray = 0.2 * noise(x / 0.9, z / 0.9, self.seed ^ 61);
                (self.classify(x, z, &core, false), smoothstep(-fray, 0.55 - fray, core.rim))
            }
            None if surface == Surface::Dirt => (self.classify(x, z, &core, false), self.plots.bare(Vec2::new(x, z))),
            None => (surface, 1.0),
        };
        let stone = match beside {
            // The same rock whether or not the sea is over it just now.
            _ if self.shore(x, z, core.h) => self.skerry(x, z, core.h) * (1.0 - smoothstep(0.3, 0.4, core.blend)),
            Surface::Rock | Surface::Grass => self.stone(x, z, &core) * (1.0 - core.sinter),
            _ => 0.0,
        };
        let tread = core.road.filter(|on| !self.roads[on.road].worn.is_empty()).map_or(0.0, |on| self.tread(x, z, on));
        let mut water = (height < level).then_some(level);
        let mut flow = Vec2::ZERO;
        if let Some(hit) = &core.burn {
            // Running water stands level across its bed and never over its banks.
            let (flat, bank) = hit.shape();
            let deep = self.burns[hit.burn].depth(hit.along);
            let top = hit.bed + deep;
            if hit.d < flat + bank && height < top && water.is_none_or(|still| top > still) {
                water = Some(top);
                // Quickest in the middle, and quicker the fuller it runs.
                flow = hit.dir * (0.4 + 6.5 * deep) * (1.0 - 0.6 * smoothstep(0.0, flat + bank, hit.d));
            }
        }
        if let Some((top, runs)) = self.spring.as_ref().and_then(|s| s.water(Vec2::new(x, z), height)) {
            (water, flow) = (Some(top), runs);
        }
        Ground { height, hard: firm - surface.sink(), surface, water, beside, paved, flow, worn, stone, tread }
    }

    /// What a wheel feels for on its way down: where the ground is firm, what
    /// it is and how worn. The same as `ground` says, for less work.
    pub fn footing(&self, x: f32, z: f32) -> (f32, Surface, f32) {
        if self.bench.is_none() && self.boards(x, z).is_none() && self.doorstep(x, z).is_none() {
            let (core, detail) = self.relief(x, z);
            let surface = self.classify(x, z, &core, true);
            let (_, dug, worn) = self.pressed(x, z, || surface);
            return (core.h + detail - dug - surface.sink(), surface, worn);
        }
        let g = self.ground(x, z);
        (g.hard, g.surface, g.worn)
    }

    /// Upward normal at a point of what a wheel or a foot stands on. The
    /// edge of a mark in the soft top holds nothing up, so it tips nothing.
    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        let e = 0.07;
        let firm = |x: f32, z: f32| {
            if let Some((surface, gx, gz)) = self.bench {
                return 50.0 + gx * (x - 1000.0) + gz * (z - 1000.0) - self.pressed(x, z, || surface).1;
            }
            if let Some(height) = self.boards(x, z) {
                return height;
            }
            let (core, detail) = self.relief(x, z);
            if let Some(top) = self.doorstep(x, z).filter(|&top| top > core.h) {
                return top;
            }
            core.h + detail - self.pressed(x, z, || self.classify(x, z, &core, true)).1
        };
        let h = firm(x, z);
        Vec3::new(h - firm(x + e, z), e, h - firm(x, z + e)).normalize()
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        if self.bench.is_some() {
            return self.ground(x, z).height;
        }
        if let Some(height) = self.boards(x, z) {
            return height;
        }
        self.land_height(x, z)
    }

    /// Height of the land or sea bed alone.
    pub fn land_height(&self, x: f32, z: f32) -> f32 {
        if self.bench.is_some() {
            return self.land(x, z).height;
        }
        let core = self.core(x, z);
        if let Some(top) = self.doorstep(x, z).filter(|&top| top > core.h) {
            return top;
        }
        let (flat, dug, _) = self.pressed(x, z, || self.classify(x, z, &core, true));
        core.h + self.detail(x, z, &core) - flat - dug
    }

    /// Height of the land as it was before anything went over it or was put
    /// up on it.
    pub fn untrodden(&self, x: f32, z: f32) -> f32 {
        if let Some((_, gx, gz)) = self.bench {
            return 50.0 + gx * (x - 1000.0) + gz * (z - 1000.0);
        }
        let core = self.core(x, z);
        core.h + self.detail(x, z, &core)
    }

    /// What going over it has done to the ground at a point: how far the
    /// soft top is flattened, how much deeper it is dug, and how worn it is.
    fn pressed(&self, x: f32, z: f32, surface: impl Fn() -> Surface) -> (f32, f32, f32) {
        let press = self.marks.at(x, z);
        if press <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let (flat, dug) = surface().gives();
        (flat * (press / DUG).min(1.0), dug * smoothstep(DUG, 1.0, press), press)
    }

    /// The first place within reach of a point, if any.
    pub fn place_at(&self, p: Vec2) -> Option<usize> {
        self.places.iter().position(|pl| pl.pos.distance(p) < pl.radius)
    }

    pub fn place_named(&self, name: &str) -> Option<usize> {
        let want = name.trim().to_lowercase();
        self.places.iter().position(|p| p.name.to_lowercase() == want)
    }

    /// A route along the roads from the road point nearest `from` to the one
    /// nearest `to`, as a list of points to drive through.
    pub fn route(&self, from: Vec2, to: Vec2) -> Vec<Vec2> {
        self.net.get_or_init(|| Net::of(&self.roads, &self.spans).into()).route(from, to, |span| self.spans[span].open())
    }

    /// A stable 0..1 number for a spot, for scattering things.
    pub fn scatter(&self, ix: i32, iz: i32, salt: u32) -> f32 {
        rand01(ix, iz, self.seed ^ salt)
    }
}

/// A smooth line through a plan's points, resampled at an even spacing.
fn course(c: &[(f32, f32)], every: f32) -> Vec<Vec2> {
    // Catmull-Rom through the points.
    let mut dense: Vec<Vec2> = Vec::new();
    for i in 0..c.len() - 1 {
        let p0 = Vec2::from(c[i.saturating_sub(1)]);
        let p1 = Vec2::from(c[i]);
        let p2 = Vec2::from(c[i + 1]);
        let p3 = Vec2::from(c[(i + 2).min(c.len() - 1)]);
        let steps = (p1.distance(p2) / 2.0).ceil().max(1.0) as usize;
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            let (t2, t3) = (t * t, t * t * t);
            dense.push(
                0.5 * ((2.0 * p1)
                    + (-p0 + p2) * t
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                    + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3),
            );
        }
    }
    dense.push(Vec2::from(c[c.len() - 1]));
    let mut flat = vec![dense[0]];
    let mut carry = 0.0;
    for w in dense.windows(2) {
        let len = w[0].distance(w[1]);
        let mut at = every - carry;
        while at <= len {
            flat.push(w[0].lerp(w[1], at / len));
            at += every;
        }
        carry = (carry + len) % every;
    }
    if flat.last().unwrap().distance(*dense.last().unwrap()) > 1.0 {
        flat.push(*dense.last().unwrap());
    }
    flat
}

/// Catmull-Rom sample of a height grid: smooth enough to drive on.
fn sample_grid(grid: &[f32], x: f32, z: f32) -> f32 {
    let gx = (x / CELL).clamp(1.0, (GW - 3) as f32);
    let gz = (z / CELL).clamp(1.0, (GD - 3) as f32);
    let (ix, iz) = (gx as usize, gz as usize);
    let (fx, fz) = (gx - ix as f32, gz - iz as f32);
    let cubic = |p0: f32, p1: f32, p2: f32, p3: f32, t: f32| {
        p1 + 0.5 * t * (p2 - p0 + t * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + t * (3.0 * (p1 - p2) + p3 - p0)))
    };
    let row = |j: usize| {
        let o = j * GW + ix;
        cubic(grid[o - 1], grid[o], grid[o + 1], grid[o + 2], fx)
    };
    cubic(row(iz - 1), row(iz), row(iz + 1), row(iz + 2), fz)
}
