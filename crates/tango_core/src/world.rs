// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ground everybody shares. One `World` answers, for any point, how high
//! the ground is, what it is made of and what stands on it. The renderer, the
//! map and the rover physics all ask the same questions here, so what the
//! player sees and what the wheels feel cannot drift apart.

use crate::marks::{DUG, Marks};
use crate::net::Net;
use crate::noise::{fbm, mix, noise, rand01, ridged, smoothstep};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use serde::{Deserialize, Serialize};

pub mod paving;
pub mod plots;
pub mod trials;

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
    /// logbook says about it.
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
/// The farthest from its middle a burn still shapes the ground.
const BURN_REACH: f32 = 18.0;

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
struct Core {
    h: f32,
    /// How strongly a road shapes this point, 0..1.
    blend: f32,
    /// The road under it, if any.
    road: Option<On>,
    /// How far in from the edge of the nearest carriageway, m; below 0 off it.
    rim: f32,
    burn: Option<BurnHit>,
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
    /// What the logbook says once the rover has been there.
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
    /// A boulder or a rib of bedrock standing out of the turf.
    Rock,
    /// A wind-shaped willow thicket, too dense to push through.
    Willow,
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
    /// The solid part of a landing or its steps at a front door (`plots`).
    Porch,
    /// A lean-to built onto the side of a house.
    Leanto,
    /// A heating-oil tank on a timber cradle.
    Tank,
    /// Crab pots stacked for the season.
    Pots,
    Woodpile,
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
    /// The post at the foot of something to try, `tint` being which.
    TrialPost,
    /// The slate that says who has been over what in the try-out yard.
    TrialSlate,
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

/// One rounded landform added to the island: a lowland lobe, a peak, a bay.
#[derive(Clone, Copy)]
pub struct Bump {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub h: f32,
    /// 0 = broad dome, 1 = cone with concave flanks.
    pub cone: f32,
}

pub struct Layout {
    pub bumps: Vec<Bump>,
    pub lakes: Vec<Lake>,
    pub roads: Vec<RoadPlan>,
    pub burns: Vec<BurnPlan>,
    pub places: Vec<Place>,
    /// Flat pads to level under settlements: centre, radius.
    pub pads: Vec<(Vec2, f32)>,
    /// Where the try-out yard is laid, if there is one.
    pub yard: Option<trials::Yard>,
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
    pub roads: Vec<Road>,
    /// How they join, once anybody has asked the way.
    net: OnceLock<Arc<Net>>,
    road_hash: Vec<Vec<(u16, u16)>>,
    pub burns: Vec<Burn>,
    burn_hash: Vec<Vec<(u16, u16)>>,
    pub places: Vec<Place>,
    pub obstacles: Vec<Obstacle>,
    obstacle_hash: Vec<Vec<u16>>,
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
    /// What has been put up in the try-out yard.
    pub trials: Arc<trials::Trials>,
    /// The ground dug out for the houses, their steps and their paths.
    pub plots: Arc<plots::Plots>,
}

fn bump_height(b: &Bump, x: f32, z: f32) -> f32 {
    let d = ((x - b.x).powi(2) + (z - b.z).powi(2)).sqrt() / b.r;
    if d >= 1.0 {
        return 0.0;
    }
    let dome = (1.0 - d * d).powi(2);
    let cone = (1.0 - d).powf(1.7);
    b.h * mix(dome, cone, b.cone)
}

fn raw_height(layout: &Layout, seed: u32, x: f32, z: f32) -> f32 {
    // Warp the plan so coasts and ridges wander instead of following circles.
    let wx = x + 110.0 * fbm(x / 520.0, z / 520.0, 3, seed ^ 11);
    let wz = z + 110.0 * fbm(x / 520.0 + 40.0, z / 520.0 - 17.0, 3, seed ^ 12);
    let wx = wx + 34.0 * fbm(x / 170.0, z / 170.0, 3, seed ^ 13);
    let wz = wz + 34.0 * fbm(x / 170.0 - 9.0, z / 170.0 + 31.0, 3, seed ^ 14);
    let mut e = -38.0;
    for b in &layout.bumps {
        e += bump_height(b, wx, wz);
    }
    let land = smoothstep(-4.0, 22.0, e);
    let high = e.max(0.0);
    e += (ridged(x / 420.0, z / 420.0, 5, seed ^ 21) - 0.5) * (14.0 + 0.42 * high) * land;
    e += fbm(x / 150.0, z / 150.0, 4, seed ^ 22) * 7.0 * land;
    // A gentle shelf at the shore: beaches you can drive onto, shallows beyond.
    if e < 9.0 {
        let t = smoothstep(-14.0, 9.0, e);
        e *= mix(0.55, 1.0, t * t);
    }
    e
}

impl World {
    pub fn new(seed: u32) -> World {
        Self::build(seed, crate::island::layout())
    }

    pub fn build(seed: u32, layout: Layout) -> World {
        let mut base = vec![0.0f32; GW * GD];
        for iz in 0..GD {
            for ix in 0..GW {
                base[iz * GW + ix] = raw_height(&layout, seed, ix as f32 * CELL, iz as f32 * CELL);
            }
        }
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
        let mut slope = vec![0.0f32; GW * GD];
        for iz in 1..GD - 1 {
            for ix in 1..GW - 1 {
                let dx = base[iz * GW + ix + 1] - base[iz * GW + ix - 1];
                let dz = base[(iz + 1) * GW + ix] - base[(iz - 1) * GW + ix];
                slope[iz * GW + ix] = (dx * dx + dz * dz).sqrt() / (2.0 * CELL);
            }
        }
        let mut world = World {
            seed,
            slope: Arc::new(slope),
            base: Arc::new(base),
            roads: Vec::new(),
            net: OnceLock::new(),
            road_hash: vec![Vec::new(); HW * HD],
            burns: Vec::new(),
            burn_hash: vec![Vec::new(); HW * HD],
            places: layout.places,
            obstacles: Vec::new(),
            obstacle_hash: vec![Vec::new(); HW * HD],
            signs: Vec::new(),
            lakes,
            dry: layout.pads.clone(),
            bench: None,
            deck: None,
            skiff_away: Arc::default(),
            tide: Arc::default(),
            marks: Arc::default(),
            trials: Arc::default(),
            plots: Arc::default(),
        };
        // Roads are laid one at a time so a later road meets an earlier one
        // at the height it was actually built.
        for plan in layout.roads {
            world.lay_road(plan);
        }
        // Water finds its way down after the roads are in, and goes
        // straight through any that lie across it.
        for plan in layout.burns {
            world.lay_burn(plan);
        }
        world.wear_roads();
        if let Some(yard) = layout.yard {
            world.trials = Arc::new(trials::Trials::lay(yard, &world.roads));
        }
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
        world.plots = Arc::new(plots::Plots::new(lots.plots(&world)));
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
            roads: Vec::new(),
            net: OnceLock::new(),
            road_hash: vec![Vec::new(); HW * HD],
            burns: Vec::new(),
            burn_hash: vec![Vec::new(); HW * HD],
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
            trials: Arc::default(),
            plots: Arc::default(),
        }
    }

    /// The same island with nobody's marks on it, and a sea of its own.
    pub fn trackless(&self) -> World {
        World { marks: Arc::default(), tide: Arc::default(), ..self.clone() }
    }

    fn base_at(&self, x: f32, z: f32) -> f32 {
        sample_grid(&self.base, x, z)
    }

    /// The broad shape of the land, before roads and fine detail.
    pub fn landform(&self, x: f32, z: f32) -> f32 {
        if self.bench.is_some() { self.ground(x, z).height } else { self.base_at(x, z) }
    }

    /// How far the land around stands above this spot, in metres: positive
    /// in a hollow or a gully out of the wind, negative on a crest.
    pub fn shelter(&self, x: f32, z: f32) -> f32 {
        if self.bench.is_some() {
            return 0.0;
        }
        let here = self.base_at(x, z);
        let mut around = 0.0;
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            around += self.base_at(x + a.cos() * 45.0, z + a.sin() * 45.0);
        }
        around / 8.0 - here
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
        let road = self.roads.len() as u16;
        let reach = plan.half_width + BANK;
        for (i, w) in pts.windows(2).enumerate() {
            let (x0, x1) = (w[0].x.min(w[1].x) - reach, w[0].x.max(w[1].x) + reach);
            let (z0, z1) = (w[0].z.min(w[1].z) - reach, w[0].z.max(w[1].z) + reach);
            for cz in (z0 / HASH_CELL) as usize..=((z1 / HASH_CELL) as usize).min(HD - 1) {
                for cx in (x0 / HASH_CELL) as usize..=((x1 / HASH_CELL) as usize).min(HW - 1) {
                    self.road_hash[cz * HW + cx].push((road, i as u16));
                }
            }
        }
        self.net = OnceLock::new();
        self.roads.push(Road {
            name: plan.name,
            kind: plan.kind,
            half_width: plan.half_width,
            pts,
            worn: Vec::new(),
            flaws: Vec::new(),
        });
    }

    pub fn add_obstacle(&mut self, o: Obstacle) {
        let id = self.obstacles.len() as u16;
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

    /// Obstacles that might touch a point near `(x, z)`.
    pub fn obstacles_near(&self, x: f32, z: f32) -> impl Iterator<Item = &Obstacle> {
        let cx = ((x / HASH_CELL) as usize).min(HW - 1);
        let cz = ((z / HASH_CELL) as usize).min(HD - 1);
        let away = self.skiff_away();
        self.obstacle_hash[cz * HW + cx].iter().map(|&i| &self.obstacles[i as usize]).filter(move |o| !(away && o.look == Look::Skiff))
    }

    /// Is this spot under a house, or within `margin` of its walls? Nothing
    /// grows up through somebody's floor.
    pub fn under_house(&self, x: f32, z: f32, margin: f32) -> bool {
        self.obstacles_near(x, z).filter(|o| o.look == Look::House).any(|o| {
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

    fn road_hits(&self, x: f32, z: f32, out: &mut [Option<RoadHit>; 3]) {
        if !(0.0..WORLD_W).contains(&x) || !(0.0..WORLD_D).contains(&z) {
            return;
        }
        let cell = &self.road_hash[(z / HASH_CELL) as usize * HW + (x / HASH_CELL) as usize];
        let p = Vec2::new(x, z);
        for &(r, s) in cell {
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
            // One best hit per road, up to three roads at a junction.
            let slot = out
                .iter()
                .position(|o| o.as_ref().is_some_and(|o| o.road == hit.road))
                .or_else(|| out.iter().position(|o| o.is_none()));
            if let Some(slot) = slot
                && out[slot].as_ref().is_none_or(|o| hit.d < o.d)
            {
                out[slot] = Some(hit);
            }
        }
    }

    /// The ground before fine detail: its height, the road over it and the
    /// burn through it.
    fn core(&self, x: f32, z: f32) -> Core {
        let b = self.base_at(x, z);
        let mut hits = [None, None, None];
        self.road_hits(x, z, &mut hits);
        let (mut wsum, mut hsum, mut blend) = (0.0, 0.0, 0.0f32);
        // How much of a carriageway or its verge this is.
        let mut kept = 0.0f32;
        let mut on: Option<On> = None;
        let mut rim = f32::MIN;
        for hit in hits.iter().flatten() {
            let hw = self.roads[hit.road].half_width;
            // Deep cuts and high fills get long banks, never walls.
            let shoulder = ((b - hit.h).abs() * 1.8).clamp(SHOULDER, BANK);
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
                let near = kept * (1.0 - smoothstep(18.0, 30.0, out));
                let level = b.ford_beds[k];
                // The road comes down to the water and climbs away again
                // at a grade a loaded cooler can manage.
                // (It is back on its own line before the burn's reach ends.)
                let run = ((h - level).abs() * 7.0).clamp(3.0, BURN_REACH - 4.0);
                at_ford = (near, mix(level, h, smoothstep(3.0, 3.0 + run, out)));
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
                let run = ((h - rim).abs() * mix(1.6, 5.0, hit.ford)).clamp(mix(1.0, 2.5, hit.ford), BURN_REACH - top);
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
            h = self.plots.dug(Vec2::new(x, z), h);
        }
        Core { h, blend: if wsum == 0.0 { 0.0 } else { blend }, road: on, rim, burn }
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
        let cell = &self.burn_hash[(z / HASH_CELL) as usize * HW + (x / HASH_CELL) as usize];
        let p = Vec2::new(x, z);
        let mut best: Option<BurnHit> = None;
        for &(b, s) in cell {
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
        for (i, w) in pts.windows(2).enumerate() {
            let (x0, x1) = ((w[0].x.min(w[1].x) - BURN_REACH).max(0.0), w[0].x.max(w[1].x) + BURN_REACH);
            let (z0, z1) = ((w[0].z.min(w[1].z) - BURN_REACH).max(0.0), w[0].z.max(w[1].z) + BURN_REACH);
            for cz in (z0 / HASH_CELL) as usize..=((z1 / HASH_CELL) as usize).min(HD - 1) {
                for cx in (x0 / HASH_CELL) as usize..=((x1 / HASH_CELL) as usize).min(HW - 1) {
                    self.burn_hash[cz * HW + cx].push((burn, i as u16));
                }
            }
        }
        self.burns.push(Burn { name: plan.name, pts, ford, fords, ford_beds, spate: Arc::default() });
    }

    /// How high the lake here stands, if there is one.
    fn lake(&self, x: f32, z: f32) -> Option<f32> {
        let p = Vec2::new(x, z);
        self.lakes.iter().find(|l| l.centre.distance(p) < l.radius).map(|l| l.level)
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
        if blend == 0.0 && slope < 0.12 && h > 2.5 && h < 170.0 && fbm(x / 70.0, z / 70.0, 3, self.seed ^ 32) > 0.34 && !self.dry.iter().any(|(c, r)| c.distance(Vec2::new(x, z)) < *r) {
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
        let slope = self.slope_at(x, z);
        let n = noise(x / 23.0, z / 23.0, self.seed ^ 31);
        let cliff = smoothstep(-0.05, 0.05, slope - 0.78 - n * 0.14);
        if cliff >= 1.0 || slope < 0.16 && core.h < 110.0 || core.blend > 0.35 || core.h < 3.5 {
            return cliff;
        }
        let bare = 0.75 * smoothstep(0.16, 0.62, slope) + 0.25 * smoothstep(110.0, 300.0, core.h);
        // Big bare shoulders first, broken up by finer ribs.
        let rib = fbm(x / 13.0, z / 13.0, 3, self.seed ^ 33) + 0.35 * fbm(x / 85.0, z / 85.0, 2, self.seed ^ 34);
        let clear = 1.0 - smoothstep(0.1, 0.35, core.blend);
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
            d += wild * (1.0 - blend);
            // Rock stands a little out of the turf, in ledges.
            let stone = self.stone(x, z, core);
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

    /// Everything about the ground at a point: the land, or the ferry's
    /// deck if that is over it just now.
    pub fn ground(&self, x: f32, z: f32) -> Ground {
        if let Some(height) = self.deck.as_ref().and_then(|d| d.floor(Vec2::new(x, z))) {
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
        let core = self.core(x, z);
        if let Some(up) = self.raised(x, z) {
            // Rammed earth and timber: it takes no marks and holds no water.
            let height = core.h + self.detail(x, z, &core) + up.rise;
            return Ground { height, hard: height, surface: up.surface, water: None, beside: up.surface, paved: 1.0, flow: Vec2::ZERO, worn: 0.0, stone: 0.0, tread: 0.0 };
        }
        if let Some(height) = self.doorstep(x, z).filter(|&top| top > core.h) {
            return Ground { height, hard: height, surface: Surface::Deck, water: None, beside: Surface::Dirt, paved: 1.0, flow: Vec2::ZERO, worn: 0.0, stone: 0.0, tread: 0.0 };
        }
        let surface = self.classify(x, z, &core, true);
        let (flat, dug, worn) = self.pressed(x, z, || surface);
        let firm = core.h + self.detail(x, z, &core) - dug;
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
            Surface::Rock | Surface::Grass => self.stone(x, z, &core),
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
        Ground { height, hard: firm - surface.sink(), surface, water, beside, paved, flow, worn, stone, tread }
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        if self.bench.is_some() {
            return self.ground(x, z).height;
        }
        if let Some(height) = self.deck.as_ref().and_then(|d| d.floor(Vec2::new(x, z))) {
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
        if let Some(up) = self.raised(x, z) {
            return core.h + self.detail(x, z, &core) + up.rise;
        }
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

    /// Upward normal at a point of what a wheel or a foot stands on. The
    /// edge of a mark in the soft top holds nothing up, so it tips nothing.
    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        let e = 0.07;
        let firm = |x: f32, z: f32| {
            if let Some((surface, gx, gz)) = self.bench {
                return 50.0 + gx * (x - 1000.0) + gz * (z - 1000.0) - self.pressed(x, z, || surface).1;
            }
            if let Some(height) = self.deck.as_ref().and_then(|d| d.floor(Vec2::new(x, z))) {
                return height;
            }
            let core = self.core(x, z);
            if let Some(top) = self.doorstep(x, z).filter(|&top| top > core.h) {
                return top;
            }
            core.h + self.detail(x, z, &core) - self.pressed(x, z, || self.classify(x, z, &core, true)).1
        };
        let h = firm(x, z);
        let up = self.raised(x, z).map_or(Vec2::ZERO, |up| up.slope) * e;
        Vec3::new(h - firm(x + e, z) - up.x, e, h - firm(x, z + e) - up.y).normalize()
    }

    /// Ground colour in sRGB, shared by the terrain mesh and the map.
    pub fn colour(&self, x: f32, z: f32, g: &Ground) -> [f32; 3] {
        let blend = |a: [f32; 3], b: [f32; 3], t: f32| [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
        let off = || match g.stone {
            0.0 => self.planted(x, z, g),
            stone => blend(self.planted(x, z, g), self.surface_colour(x, z, g, Surface::Rock), stone),
        };
        // Off the roads what is there and what is beside it are one thing.
        if g.paved >= 1.0 && g.surface == g.beside {
            return off();
        }
        let on = self.surface_colour(x, z, g, g.surface);
        if g.paved >= 1.0 { on } else { blend(off(), on, g.paved) }
    }

    /// How freely the wild mats of the tundra grow: less where people mow
    /// and tread, and not at all where there is no turf.
    pub fn mats(&self, x: f32, z: f32, g: &Ground) -> f32 {
        match g.beside {
            Surface::Rock if self.shore(x, z, g.height) => 0.0,
            Surface::Grass | Surface::Rock if self.settled(Vec2::new(x, z)) => 0.35,
            Surface::Grass | Surface::Rock => 1.0,
            _ => 0.0,
        }
    }

    /// The land with what grows on it. Nothing on a tundra is one plant for
    /// long: mats of dark crowberry, rusty bilberry on the drier rises and
    /// pale lichen between. `soil.wgsl` does the same sum at every pixel.
    fn planted(&self, x: f32, z: f32, g: &Ground) -> [f32; 3] {
        let mut c = self.under(x, z, g);
        let own = self.mats(x, z, g);
        if own == 0.0 {
            return c;
        }
        let mat = fbm(x / 9.0, z / 9.0, 3, self.seed ^ 62) + 0.3 * noise(x / 61.0, z / 61.0, self.seed ^ 53);
        let rust = fbm(x / 21.0, z / 21.0, 3, self.seed ^ 63) + 0.2 * smoothstep(40.0, 230.0, g.height);
        let shares = [smoothstep(0.16, 0.52, -mat) * 0.4, smoothstep(0.08, 0.46, rust) * 0.45, smoothstep(0.03, 0.36, mat) * 0.6];
        for (tone, share) in [[0.53, 0.52, 0.37], [0.44, 0.325, 0.185], [0.24, 0.25, 0.135]].iter().zip(shares) {
            c = std::array::from_fn(|i| mix(c[i], tone[i], share * own));
        }
        c
    }

    /// The colour of the land with its mats, its roads and its bare rock
    /// taken off: `soil.wgsl` lays those over it itself, sharp at any distance.
    pub fn under(&self, x: f32, z: f32, g: &Ground) -> [f32; 3] {
        let ground = match g.beside {
            Surface::Rock if self.shore(x, z, g.height) => Surface::Sand,
            Surface::Rock => Surface::Grass,
            other => other,
        };
        self.surface_colour(x, z, g, ground)
    }

    fn surface_colour(&self, x: f32, z: f32, g: &Ground, surface: Surface) -> [f32; 3] {
        let s = self.seed;
        let n1 = noise(x / 37.0, z / 37.0, s ^ 51);
        let n2 = noise(x / 5.3, z / 5.3, s ^ 52);
        // Fine grain you only see from the rover's height.
        let grain = noise(x / 0.55, z / 0.55, s ^ 54);
        let speck = noise(x / 0.23, z / 0.23, s ^ 55);
        let c = match surface {
            Surface::Asphalt => {
                let patch = smoothstep(0.1, 0.4, fbm(x / 17.0, z / 17.0, 2, s ^ 43));
                // Old tar seams wander across the worn patches.
                let seam = 1.0 - smoothstep(0.0, 0.035, noise(x / 3.1, z / 3.1, s ^ 56).abs());
                let v = 0.2 + 0.07 * patch + 0.02 * n2 + 0.018 * speck - 0.07 * seam * patch;
                [v, v, v + 0.012]
            }
            Surface::Gravel => {
                let v = 0.07 * speck + 0.04 * grain + 0.03 * n2;
                // Rolled stones are pale with dust, loose ones dark between.
                let v = v + 0.05 * g.tread;
                [0.5 + v, 0.47 + v, 0.42 + v * 0.8]
            }
            Surface::Dirt => {
                let v = 0.05 * grain + 0.03 * speck + 0.03 * n2;
                [0.37 + v, 0.29 + v * 0.8, 0.2 + v * 0.5]
            }
            Surface::Mud => {
                // Peaty bog: dark where water stands, sedge green at the tussocks.
                let pool = smoothstep(-0.1, 0.5, noise(x / 2.3, z / 2.3, s ^ 57));
                [mix(0.33, 0.2, pool) + 0.03 * grain, mix(0.36, 0.17, pool) + 0.03 * grain, mix(0.19, 0.12, pool)]
            }
            Surface::Sand => {
                let wet = 1.0 - smoothstep(0.2, 1.6, g.height);
                // (`soil.wgsl` lays on the foam, wherever the sea has got to.)
                let v = 0.23 - 0.07 * wet + 0.02 * n2 + 0.03 * speck;
                [v, v - 0.005, v + 0.01]
            }
            Surface::Rock => {
                let v = 0.28 + 0.05 * n1 + 0.04 * n2 + 0.04 * grain;
                [v + 0.025, v + 0.005, v - 0.02]
            }
            Surface::Snow => [0.93, 0.95, 0.97],
            // Sand still, as far down as the sea ever goes, and then the deep.
            Surface::Water if self.lake(x, z).is_none() => {
                let deep = smoothstep(-1.5, -6.0, g.height);
                let v = 0.16 + 0.02 * n2 + 0.03 * speck;
                [mix(v, 0.13, deep), mix(v - 0.005, 0.2, deep), mix(v + 0.01, 0.22, deep)]
            }
            Surface::Water => [0.13, 0.2, 0.22],
            Surface::Deck => [0.33, 0.36, 0.37],
            Surface::Grass => {
                // Lush near the shore, gold on the open slopes, scree up high.
                let gold = smoothstep(40.0, 230.0, g.height + n1 * 60.0);
                let scree = smoothstep(250.0, 390.0, g.height + n1 * 50.0);
                let heath = smoothstep(0.15, 0.5, noise(x / 61.0, z / 61.0, s ^ 53));
                let mut c = [mix(0.35, 0.56, gold), mix(0.395, 0.49, gold), mix(0.195, 0.26, gold)];
                // Dry, straw-coloured sweeps even down low, where the wind gets in.
                let straw = smoothstep(0.1, 0.55, fbm(x / 140.0, z / 140.0, 3, s ^ 59)) * (1.0 - gold);
                c = [mix(c[0], 0.56, straw * 0.7), mix(c[1], 0.53, straw * 0.7), mix(c[2], 0.27, straw * 0.7)];
                let dark = [0.22, 0.29, 0.17];
                let grey = [0.41, 0.38, 0.34];
                for i in 0..3 {
                    c[i] = mix(c[i], dark[i], heath * 0.55 * (1.0 - gold * 0.5));
                    c[i] = mix(c[i], grey[i], scree);
                    c[i] += 0.035 * n2 + 0.03 * grain + 0.02 * speck;
                }
                // Tussocks: darker clumps with a lighter, drier crown.
                let clump = smoothstep(0.25, 0.6, noise(x / 1.4, z / 1.4, s ^ 41));
                c[0] -= 0.05 * clump;
                c[1] -= 0.035 * clump;
                c[2] -= 0.04 * clump;
                c
            }
        };
        c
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
        self.net.get_or_init(|| Net::of(&self.roads).into()).route(from, to)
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
