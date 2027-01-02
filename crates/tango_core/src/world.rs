// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ground everybody shares. One `World` answers, for any point, how high
//! the ground is, what it is made of and what stands on it. The renderer and
//! the rover physics all ask the same questions here, so what the
//! player sees and what the wheels feel cannot drift apart.

use crate::marks::{DUG, Marks};
use crate::net::Net;
use near::Lines;
use crate::noise::{fbm, mix, noise, rand01, smoothstep};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::cell::OnceCell;
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicU32, Ordering};
use serde::{Deserialize, Serialize};

pub mod cover;
pub mod dunes;
pub mod dyke;
pub mod halls;
pub mod heap;
mod landform;
mod lava;
mod near;
pub mod paving;
pub mod plots;
pub mod river;
mod slab;
pub mod slump;
mod tint;

pub use landform::{Bump, Cleft, Crater, Hillside, Lake, Vale};
pub use lava::{Cinders, Flow};
pub use slab::Slab;

/// World extent in metres. X runs east, Z runs south, Y is up.
pub const WORLD_W: f32 = 4096.0;
pub const WORLD_D: f32 = 5632.0;
const CELL: f32 = 8.0;
const GW: usize = (WORLD_W / CELL) as usize + 1;
const GD: usize = (WORLD_D / CELL) as usize + 1;
pub(crate) const WORKBENCH_NOTICE: f32 = 10.0;
const HASH_CELL: f32 = 32.0;
const HW: usize = (WORLD_W / HASH_CELL) as usize;
const HD: usize = (WORLD_D / HASH_CELL) as usize;
/// How far beyond its edge a road still shapes the ground (cut and fill).
const SHOULDER: f32 = 5.0;
/// The widest a cut or fill bank may spread from the road's edge.
const BANK: f32 = 32.0;
/// How many roads can shape one spot. Where more than this come within reach of
/// each other the ground creases along the line between them, so it has to be
/// as many as meet anywhere in a village.
const MEETING: usize = 6;
/// How high a road of sand lies, m: bare for nearly half of every tide.
pub(crate) const STRAND: f32 = -0.95;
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
    /// Bed of the sea.
    Water,
    /// Boards: a landing at somebody's front door.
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
            Surface::Mud => 0.15,
            Surface::Sand => 0.16,
            Surface::Rock => 0.03,
            Surface::Snow => 0.12,
            Surface::Water => 0.14,
            Surface::Deck => 0.02,
        }
    }
    /// What a soaking does to it: the share of its grip that goes, and how
    /// much heavier it gets to roll through. Wet sand packs down firm.
    pub fn wet(self) -> (f32, f32) {
        match self {
            Surface::Asphalt => (0.24, 0.0),
            Surface::Gravel => (0.1, 0.1),
            // Slower and looser, but the rover as it comes still has to get up
            // a gentle bank in the rain.
            Surface::Dirt => (0.22, 0.3),
            Surface::Grass => (0.18, 0.05),
            Surface::Mud => (0.28, 0.45),
            Surface::Sand => (-0.12, -0.3),
            Surface::Rock => (0.3, 0.0),
            Surface::Deck => (0.32, 0.0),
            Surface::Snow | Surface::Water => (0.0, 0.0),
        }
    }
    /// Where the tread has to push through loose material. Thin turf
    /// and the submerged bed have firm support just underneath.
    pub(crate) fn packs(self) -> bool {
        matches!(self, Surface::Sand | Surface::Mud | Surface::Snow)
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
    /// takes out the soft top, digging also lowers the firm bed.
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
    /// Wide enough for more than feet. The steps between the houses are not.
    pub fn takes_wheels(&self) -> bool {
        self.half_width > 1.0
    }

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
    /// The river, near enough that water here would be its.
    river: Option<river::Beside>,
    /// How much bare rock shows, once anybody has worked it out (`stone`).
    stone: OnceCell<f32>,
}

#[derive(Clone)]
pub struct Place {
    pub name: &'static str,
    pub pos: Vec2,
    /// Being this close is being there.
    pub radius: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Equipment {
    Jack, Ramp, Timbers, Sledge, Cans, TestRig, Cradle, LifeRing, Springs, Winch,
}

impl Equipment {
    /// Full dimensions of each model above ground, in metres.
    pub fn size(self) -> Vec3 {
        match self {
            Self::Jack => Vec3::new(0.68, 0.83, 0.54),
            Self::Ramp => Vec3::new(1.35, 0.95, 2.7),
            Self::Timbers => Vec3::new(1.53, 0.75, 0.76),
            Self::Sledge => Vec3::new(1.14, 0.54, 2.4),
            Self::Cans => Vec3::new(0.82, 0.62, 0.36),
            Self::TestRig => Vec3::new(1.25, 1.26, 1.85),
            Self::Cradle => Vec3::new(1.39, 0.78, 1.8),
            Self::LifeRing => Vec3::new(0.98, 1.1, 0.57),
            Self::Springs => Vec3::new(1.19, 0.75, 0.68),
            Self::Winch => Vec3::new(1.5, 1.02, 0.9),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Equipment(Equipment),
    House,
    Depot,
    /// A boulder or a rib of bedrock standing out of the turf.
    Rock,
    /// A wind-shaped willow thicket, too dense to push through.
    Willow,
    /// A bush of a salmonberry thicket (`berries`). `tint` is which thicket's.
    Salmonberry,
    /// The trunk of a Sitka spruce or of an alder. Its boughs are overhead.
    Spruce,
    Alder,
    /// A post with a finger board for each way on from a junction.
    Signpost,
    /// A marker pole on the verge of a gravel road.
    Post,
    /// A sheltered bench for fitting rover parts.
    FieldBench,
    Bench,
    /// The solid part of a landing or its steps at a front door (`plots`).
    Porch,
    /// A lean-to built onto the side of a house.
    Leanto,
    /// A heating-oil tank on a timber cradle.
    Tank,
    /// Firewood by a wall, or a stack of peat.
    Woodpile,
    /// A lamp on a pole by the road.
    StreetLamp,
    /// A lighthouse. `tint` 0 is the box that is drawn (`island::lamp`).
    Lighthouse,
    /// A tall post that says where the way is when the sea is over it.
    Withy,
    /// A mooring post on the jetty.
    Bollard,
    /// The stones round the mouth of a pipe that takes a stream under a road (`River::pipes`).
    Culvert,
    /// A timber pile at the water's edge.
    Pile,
    /// The mast that the storm lantern goes up (`island::MAST`).
    Mast,
    /// A stone of the ring round a hot bath, and a piece of the wooden channel
    /// on legs that fills it (`island::simmer`).
    Kerb,
    Flume,
    /// The lower end of a spar that a swing hangs from (`island::swing`).
    Swing,
    /// The post with the lever on it, where things are thrown from (`island::fling`).
    Fling,
    /// A length of dry stone wall, round a sheepfold (`island::woolgather`).
    Drystone,
    /// One post of a goal on a village green, `tint` being which end's.
    GoalPost,
    /// A length of wall of a building that can be driven into (`halls`).
    Wall,
    /// A piece of the roof over one. There is a way under it, which
    /// nothing else that stands on the island has.
    Vault,
    /// A bench for working at, along the wall of one.
    Workbench,
    /// A piece of furniture inside a house that can be gone into (`homes::layout`).
    Furniture,
    /// One plank of a bridge, with nothing under it. `tint` above 0 is a
    /// place for one that is only there once somebody has laid it (`World::laid`).
    Span,
    /// What holds a bridge up, and its rails.
    Trestle,
    /// A boat ashore, `tint` being which. It is not there while it is out (`World::afloat`).
    Hull,
    /// Part of something somebody is making (`makings`). `tint` above 0 is a piece that is only
    /// there once it has been nailed on (`World::made`).
    Making,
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

/// A signpost at a junction.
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

/// A solid box standing on the ground: a house, a shed, a bench.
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
        self.look == Look::Depot || self.look == Look::House && self.tint >> 4 != 0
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

/// The plan of the island. `landform.rs` makes the ground from the bumps.
pub struct Layout {
    pub bumps: Vec<Bump>,
    pub roads: Vec<RoadPlan>,
    pub places: Vec<Place>,
    /// Hills shaped for a town to go up.
    pub hills: Vec<Hillside>,
    pub craters: Vec<Crater>,
    pub slabs: Vec<Slab>,
    pub vales: Vec<Vale>,
    pub clefts: Vec<Cleft>,
    pub slumps: Vec<slump::Slump>,
    pub lakes: Vec<Lake>,
    /// What came down over all that since.
    pub flows: Vec<Flow>,
    pub cinders: Vec<Cinders>,
    /// And what the wind has heaped up since that.
    pub dunes: Vec<dunes::Dunes>,
    /// Walls of rock that stand on the finished land.
    pub dykes: Vec<dyke::Dyke>,
    /// Every stream, from its top to its bottom. One that goes under a road is two.
    pub river: Vec<Vec<river::Bend>>,
    /// Kept and drained ground round a settlement: centre, radius.
    pub kept: Vec<(Vec2, f32)>,
    pub heaps: Vec<heap::Heap>,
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

/// The landscape shared by games on the same island. Editing a layout
/// detaches it from the other games, including its spatial indexes.
#[derive(Clone, Default)]
pub struct Landscape {
    pub seed: u32,
    base: Arc<Vec<f32>>,
    slope: Arc<Vec<f32>>,
    /// What the youngest ground is made of (`lava::cover`).
    crust: Arc<Vec<f32>>,
    /// How much of it is sand the wind has heaped up (`dunes::blow`).
    drift: Arc<Vec<f32>>,
    /// Where water gathers and the wind is kept off (see `habitat`).
    cover: Arc<cover::Cover>,
    pub roads: Vec<Road>,
    road_hash: Arc<Lines>,
    pub places: Vec<Place>,
    pub obstacles: Vec<Obstacle>,
    obstacle_hash: Vec<Vec<u32>>,
    pub signs: Vec<Sign>,
    /// Settled ground that is kept drained: centre, radius.
    dry: Vec<(Vec2, f32)>,
    /// A test bench: one endless tilted plane of one surface.
    bench: Option<(Surface, f32, f32)>,
    /// Fresh water, which no tide moves.
    pub lakes: Vec<Lake>,
    /// Earth tipped on top of all that.
    pub heaps: Vec<heap::Heap>,
    pub river: Arc<river::River>,
    /// The ground dug out for the houses, their steps and their paths.
    pub plots: Arc<plots::Plots>,
}

/// Clones see the same live changes. Use apart() for an independent game.
#[derive(Clone)]
pub struct World {
    land: Arc<Landscape>,
    /// How they join, once anybody has asked the way.
    net: OnceLock<Arc<Net>>,
    /// The benches worth being taken to, once anybody has thought of it.
    views: OnceLock<Arc<Vec<crate::outings::View>>>,
    /// How far the river is above its ordinary level (`river::spate`), m.
    risen: Arc<AtomicU32>,
    /// Which of a bridge's missing planks have been put back, a bit to each
    /// in the order of their `tint` (see `works`).
    laid: Arc<AtomicU32>,
    /// Which boats are off their places on the shore, a bit to each (see `boats`).
    afloat: Arc<AtomicU32>,
    /// Which pieces are on of what people are making, a bit to each (see `makings`).
    made: Arc<AtomicU32>,
    /// How high the sea stands (see `tide`): never above 0.
    tide: Arc<AtomicU32>,
    /// Where wheels and feet have pressed the ground.
    pub marks: Arc<Marks>,
}

impl std::ops::Deref for World {
    type Target = Landscape;

    fn deref(&self) -> &Landscape {
        &self.land
    }
}

impl std::ops::DerefMut for World {
    fn deref_mut(&mut self) -> &mut Landscape {
        Arc::make_mut(&mut self.land)
    }
}

impl World {
    pub fn new(seed: u32) -> World {
        Self::build(seed, crate::island::layout())
    }

    pub fn build(seed: u32, layout: Layout) -> World {
        let mut base = landform::raise(&layout, seed);
        let crust = lava::cover(&mut base, &layout.flows, &layout.cinders, seed);
        let drift = dunes::blow(&mut base, &layout.dunes, seed);
        for hill in &layout.hills {
            let (from, to) = ((hill.centre - hill.foot).max(Vec2::ZERO) / CELL, (hill.centre + hill.foot) / CELL);
            for iz in from.y as usize..=(to.y as usize + 1).min(GD - 1) {
                for ix in from.x as usize..=(to.x as usize + 1).min(GW - 1) {
                    let h = &mut base[iz * GW + ix];
                    *h = hill.shape(Vec2::new(ix as f32, iz as f32) * CELL, *h);
                }
            }
        }
        let river = river::River::new(&layout.river);
        river.settle(&mut base, &layout.lakes);
        let mut world = Self::on(Arc::new(Landscape {
            seed,
            base: Arc::new(base),
            crust: Arc::new(crust),
            drift: Arc::new(drift),
            places: layout.places,
            dry: layout.kept,
            lakes: layout.lakes,
            heaps: layout.heaps,
            river: Arc::new(river),
            obstacle_hash: vec![Vec::new(); HW * HD],
            ..Default::default()
        }));
        // Roads are laid one at a time so a later road meets an earlier one
        // at the height it was actually built.
        for plan in layout.roads {
            world.lay_road(plan);
        }
        // A hill that came up or down to meet a road may have taken the river's banks with it.
        let land = &mut *world;
        land.river.settle(Arc::make_mut(&mut land.base).as_mut_slice(), &land.lakes);
        // After the roads, which would have laid them back, and before anything asks how steep it is.
        dyke::stand(&mut Arc::make_mut(&mut land.base)[..], &mut Arc::make_mut(&mut land.crust)[..], &layout.dykes, seed);
        let mut slope = vec![0.0f32; GW * GD];
        for iz in 1..GD - 1 {
            for ix in 1..GW - 1 {
                let dx = world.base[iz * GW + ix + 1] - world.base[iz * GW + ix - 1];
                let dz = world.base[(iz + 1) * GW + ix] - world.base[(iz - 1) * GW + ix];
                slope[iz * GW + ix] = (dx * dx + dz * dz).sqrt() / (2.0 * CELL);
            }
        }
        world.slope = Arc::new(slope);
        world.cover = Arc::new(cover::Cover::survey(&world.base, &world.slope));
        world.wear_roads();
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
        for o in crate::island::brambles(&world) {
            world.add_obstacle(o);
        }
        // Last, what nobody put there: it grows and lies around whatever
        // has been built.
        for o in crate::island::spill::boulders(&world).into_iter().chain(crate::island::wild(&world)) {
            world.add_obstacle(o);
        }
        world
    }

    /// A featureless plane of one surface, rising `grade_x` per metre east
    /// and `grade_z` per metre south, for trying one thing at a time.
    pub fn bench(surface: Surface, grade_x: f32, grade_z: f32) -> World {
        Self::on(Arc::new(Landscape {
            bench: Some((surface, grade_x, grade_z)),
            obstacle_hash: vec![Vec::new(); HW * HD],
            ..Default::default()
        }))
    }

    /// Start with fresh water, tracks and construction state. Routes and
    /// viewpoints are derived lazily from this game's surroundings.
    fn on(land: Arc<Landscape>) -> Self {
        Self {
            land,
            net: OnceLock::new(),
            views: OnceLock::new(),
            risen: Arc::default(),
            tide: Arc::default(),
            laid: Arc::default(),
            afloat: Arc::default(),
            made: Arc::default(),
            marks: Arc::default(),
        }
    }

    pub(crate) fn copy_conditions(&self, source: &World) {
        for (to, from) in [
            (&self.risen, &source.risen), (&self.tide, &source.tide),
            (&self.laid, &source.laid), (&self.afloat, &source.afloat), (&self.made, &source.made),
        ] {
            to.store(from.load(Ordering::Relaxed), Ordering::Relaxed);
        }
        self.marks.copy_from(&source.marks);
    }

    pub fn apart(&self) -> World {
        Self::on(self.land.clone())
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
        // Close enough together that the narrowest track cannot run between two of them.
        let round = if margin > 2.5 { 16 } else { 8 };
        (0..round).all(|k| {
            let a = k as f32 * std::f32::consts::TAU / round as f32;
            self.core(x + a.cos() * margin, z + a.sin() * margin).road.is_none()
        }) && self.core(x, z).road.is_none()
    }

    /// Kept, drained ground around a settlement.
    pub fn settled(&self, p: Vec2) -> bool {
        self.dry.iter().any(|(c, r)| c.distance(p) < *r)
    }

    /// How much young lava there is here, 0..1, or below nothing how much is cinders.
    pub fn crust(&self, x: f32, z: f32) -> f32 {
        Self::between(&self.crust, x, z)
    }

    /// How much of the ground here is blown sand, 0..1.
    pub fn drift(&self, x: f32, z: f32) -> f32 {
        Self::between(&self.drift, x, z)
    }

    /// Whether it is sand that shows, or turf that has got a hold on it.
    fn dune(&self, x: f32, z: f32) -> bool {
        let drift = self.drift(x, z);
        if drift < 0.15 {
            return false;
        }
        let turf = 0.5 * smoothstep(0.12, 0.4, fbm(x / 46.0, z / 46.0, 2, self.seed ^ 91));
        drift + 0.35 * fbm(x / 12.0, z / 12.0, 3, self.seed ^ 90) - turf > 0.42
    }

    /// What a grid of cells has at a point.
    fn between(grid: &[f32], x: f32, z: f32) -> f32 {
        if grid.is_empty() {
            return 0.0;
        }
        let (gx, gz) = ((x / CELL).clamp(0.0, GW as f32 - 1.001), (z / CELL).clamp(0.0, GD as f32 - 1.001));
        let k = gz as usize * GW + gx as usize;
        let (a, b, c, d) = (grid[k], grid[k + 1], grid[k + GW], grid[k + GW + 1]);
        mix(mix(a, b, gx.fract()), mix(c, d, gx.fract()), gz.fract())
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
        // Follow the ground, never below the tide, then ease the grades. Only a
        // bar of sand lies where the sea goes over it.
        let least = if plan.kind == Surface::Sand { STRAND } else { 1.2 };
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
        let pts: Vec<Vec3> = flat.iter().zip(&h).map(|(p, h)| Vec3::new(p.x, *h, p.y)).collect();
        let land = &mut **self;
        landform::meet(&mut Arc::make_mut(&mut land.base)[..], &pts, &land.lakes);
        let road = self.roads.len() as u16;
        Arc::make_mut(&mut self.road_hash).lay(road, &pts, plan.half_width + BANK, LEGS);
        self.net = OnceLock::new();
        self.views = OnceLock::new();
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
        let land = Arc::make_mut(&mut self.land);
        let id = land.obstacles.len() as u32;
        // A workshop can be noticed across a cell boundary.
        let r = o.half.x.hypot(o.half.z) + if o.look == Look::FieldBench { WORKBENCH_NOTICE } else { 1.0 };
        for cz in ((o.centre.z - r) / HASH_CELL) as usize..=((o.centre.z + r) / HASH_CELL) as usize {
            for cx in ((o.centre.x - r) / HASH_CELL) as usize..=((o.centre.x + r) / HASH_CELL) as usize {
                if cx < HW && cz < HD {
                    land.obstacle_hash[cz * HW + cx].push(id);
                }
            }
        }
        land.obstacles.push(o);
    }

    /// What stands on the ground and might touch a point near `(x, z)`.
    pub fn obstacles_near(&self, x: f32, z: f32) -> impl Iterator<Item = &Obstacle> {
        self.solids_near(x, z).filter(|o| !matches!(o.look, Look::Vault | Look::Span | Look::Trestle))
    }

    /// The same with any roof overhead, for whatever goes by height as well.
    pub fn solids_near(&self, x: f32, z: f32) -> impl Iterator<Item = &Obstacle> {
        let cx = ((x / HASH_CELL) as usize).min(HW - 1);
        let cz = ((z / HASH_CELL) as usize).min(HD - 1);
        self.obstacle_hash[cz * HW + cx].iter().map(|&i| &self.obstacles[i as usize]).filter(|o| !o.hollow() && self.there(o))
    }

    /// Whether it is there at all: a missing plank is not until it is laid, nor a boat that is out.
    fn there(&self, o: &Obstacle) -> bool {
        if o.look == Look::Hull {
            return self.afloat.load(Ordering::Relaxed) >> o.tint & 1 == 0;
        }
        if o.look == Look::Making {
            return o.tint == 0 || self.made.load(Ordering::Relaxed) >> (o.tint - 1) & 1 == 1;
        }
        o.look != Look::Span || o.tint == 0 || self.laid.load(Ordering::Relaxed) >> (o.tint - 1) & 1 == 1
    }

    /// Whoever keeps the boards says which places have one.
    pub(crate) fn set_laid(&self, places: u32) {
        self.laid.store(places, Ordering::Relaxed);
    }

    pub(crate) fn set_afloat(&self, boats: u32) {
        self.afloat.store(boats, Ordering::Relaxed);
    }

    pub(crate) fn set_made(&self, pieces: u32) {
        self.made.store(pieces, Ordering::Relaxed);
    }

    /// How many of the missing planks there are by now.
    pub(crate) fn laid(&self) -> usize {
        self.laid.load(Ordering::Relaxed).count_ones() as usize
    }

    /// Is this spot under a house, or within `margin` of its
    /// walls? Nothing grows wild up through one.
    pub fn under_house(&self, x: f32, z: f32, margin: f32) -> bool {
        let p = Vec2::new(x, z);
        let cx = ((x / HASH_CELL) as usize).min(HW - 1);
        let cz = ((z / HASH_CELL) as usize).min(HD - 1);
        let houses = self.obstacle_hash[cz * HW + cx].iter().map(|&i| &self.obstacles[i as usize]);
        self.plots.slab(p).is_some() || houses.filter(|o| o.look == Look::House).any(|o| {
            let at = o.to_local(Vec3::new(x, o.centre.y, z));
            at.x.abs() < o.half.x + margin && at.z.abs() < o.half.z + margin
        })
    }

    fn road_hits(&self, x: f32, z: f32, land: f32, out: &mut [Option<RoadHit>; MEETING]) {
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
            // One best hit per road, and only the nearest roads, whatever
            // order they come in.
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

    /// The ground before fine detail: its height and the road over it.
    fn core(&self, x: f32, z: f32) -> Core {
        let b = self.base_at(x, z);
        let mut hits = [const { None }; MEETING];
        self.road_hits(x, z, b, &mut hits);
        let (mut wsum, mut hsum, mut blend) = (0.0, 0.0, 0.0f32);
        let mut on: Option<On> = None;
        let mut rim = f32::MIN;
        for hit in hits.iter().flatten() {
            let hw = self.roads[hit.road].half_width;
            // Deep cuts and high fills get long banks, never walls. A level
            // yard beside a climbing road eases into it at a grade that
            // wheels can manage.
            let step = if hw > YARD { hits.iter().flatten().map(|o| (o.h - hit.h).abs() * (1.0 - smoothstep(BANK * 0.4, BANK, o.d - self.roads[o.road].half_width))).fold(0.0, f32::max) } else { 0.0 };
            let shoulder = bank((b - hit.h).abs()).max((step * 12.0).min(BANK));
            let mut t = 1.0 - smoothstep(hw, hw + shoulder, hit.d);
            if !self.roads[hit.road].takes_wheels() {
                // Steps start at the side of a road, and are not cut into it.
                let wide = hits.iter().flatten().map(|o| (o.d, &self.roads[o.road])).filter(|(_, r)| r.takes_wheels());
                let past = wide.map(|(d, r)| d - r.half_width).fold(f32::MAX, f32::min);
                t *= (past / SHOULDER).clamp(0.0, 1.0).sqrt();
            }
            let w = t * t + 1e-4;
            wsum += w;
            hsum += hit.h * w;
            blend = blend.max(t);
            rim = rim.max(hw - hit.d);
            // The better-surfaced road wins where two overlap.
            if hit.d <= hw && on.is_none_or(|o| self.roads[hit.road].kind.grip() > self.roads[o.road].kind.grip()) {
                on = Some(On { road: hit.road, lateral: hit.lateral, seg: hit.seg, t: hit.t });
            }
        }
        let mut h = if wsum == 0.0 { b } else { mix(b, hsum / wsum, blend) };
        // The river goes through whatever is in its way, a track included.
        let river = self.river.beside(Vec2::new(x, z));
        if let Some(r) = &river {
            // It has no banks to hold it in where it leaves a lake.
            let under = self.lake_at(x, z).map_or(0.0, |l| smoothstep(0.1, 0.6, l.level - h));
            let cut = r.shape(h);
            h = mix(cut, cut.min(h), under);
        }
        // The grid is too coarse to hold the shape of a small pool, and a
        // track into one digs. Its bed is where it says it is.
        if let Some(l) = self.lake_at(x, z).filter(|l| l.r < CELL * 2.0) {
            let past = (Vec2::new(x, z).distance(l.centre) - l.r * 1.2).max(0.0);
            h = h.max(l.level - l.deep - past * 0.5);
        }
        // Nobody digs up the road to put a house beside it.
        if on.is_none() {
            h = self.plots.dug(Vec2::new(x, z), h, -rim) + self.heaped(x, z);
        }
        Core { h, blend: if wsum == 0.0 { 0.0 } else { blend }, road: on, rim, river: river.filter(river::Beside::wets), stone: OnceCell::new() }
    }

    /// How much earth has been tipped here, m.
    pub fn heaped(&self, x: f32, z: f32) -> f32 {
        self.heaps.iter().map(|m| m.rise(Vec2::new(x, z))).fold(0.0, f32::max)
    }

    /// Whether nothing has grown yet on what was tipped here.
    fn bare_earth(&self, x: f32, z: f32) -> bool {
        let h = self.heaped(x, z);
        h > 0.0 && h + 0.3 * noise(x / 0.8, z / 0.8, self.seed ^ 74) + 0.15 * noise(x / 0.3, z / 0.3, self.seed ^ 75) > 0.36
    }

    pub fn tide(&self) -> f32 {
        f32::from_bits(self.tide.load(Ordering::Relaxed))
    }

    /// Whoever keeps the clock says how high the sea stands.
    pub fn set_tide(&self, level: f32) {
        self.tide.store(level.min(0.0).to_bits(), Ordering::Relaxed);
    }

    /// The lake that a spot is in or on the shore of.
    pub fn lake_at(&self, x: f32, z: f32) -> Option<&Lake> {
        self.lakes.iter().find(|l| l.holds(Vec2::new(x, z)))
    }

    pub fn risen(&self) -> f32 {
        f32::from_bits(self.risen.load(Ordering::Relaxed))
    }

    /// Whoever keeps the weather says how far the river is up.
    pub fn set_risen(&self, by: f32) {
        self.risen.store(by.clamp(0.0, river::SPATE).to_bits(), Ordering::Relaxed);
    }

    /// The river beside a spot, if water there would be its.
    pub fn river_at(&self, x: f32, z: f32) -> Option<river::Beside> {
        self.river.beside(Vec2::new(x, z)).filter(river::Beside::wets)
    }

    /// How high fresh water stands by a lake, or by the river in dry weather.
    pub fn fresh(&self, x: f32, z: f32) -> Option<f32> {
        self.lake_at(x, z).map(|l| l.level).or_else(|| self.river_at(x, z).map(|r| r.level))
    }

    fn level_by(&self, x: f32, z: f32, river: Option<&river::Beside>) -> f32 {
        // Down at its mouth the river is whichever of the two is higher.
        self.lake_at(x, z).map_or_else(|| river.map_or(f32::MIN, |r| r.level + self.risen()).max(self.tide()), |l| l.level)
    }

    /// How high water would stand here, if the ground were lower than that:
    /// fresh water's own level near any, and the sea's everywhere else.
    pub fn water_level(&self, x: f32, z: f32) -> f32 {
        self.level_by(x, z, self.river_at(x, z).as_ref())
    }

    /// Which way the water is going at a spot, m/s. Only the river goes anywhere.
    pub fn current(&self, x: f32, z: f32) -> Vec3 {
        self.river_at(x, z).filter(|r| r.level > self.tide()).map_or(Vec3::ZERO, |r| {
            let along = r.current() * (1.0 + 0.4 * self.risen() / river::SPATE);
            Vec3::new(along.x, 0.0, along.y)
        })
    }

    /// Ground that no water ever reaches. People keep to it: what
    /// the tide has only lent is no place to be caught on.
    pub fn dry(&self, x: f32, z: f32) -> bool {
        let g = self.ground(x, z);
        g.water.is_none() && (self.bench.is_some() || g.height >= 0.0)
    }

    /// How much of the ground below high water is ledges of bare rock.
    fn skerry(&self, x: f32, z: f32, h: f32) -> f32 {
        smoothstep(-0.05, 0.05, fbm(x / 26.0, z / 26.0, 3, self.seed ^ 35) - 0.12 - 0.5 * smoothstep(-0.7, 0.4, h))
    }

    fn classify(&self, x: f32, z: f32, core: &Core, on_road: bool) -> Surface {
        let (h, blend) = (core.h, core.blend);
        if let (true, Some(on)) = (on_road, core.road) {
            return self.roads[on.road].kind;
        }
        let lake = self.lake_at(x, z);
        let fresh = lake.map(|l| l.level).or(core.river.map(|r| r.level));
        if h < fresh.unwrap_or(f32::MIN).max(self.tide()) - 0.12 {
            return Surface::Water;
        }
        let n = noise(x / 23.0, z / 23.0, self.seed ^ 31);
        // A strip of black grit round a lake, wider here and narrower there.
        if lake.is_some_and(|l| h < l.level + 0.7 + n * 0.5) {
            return Surface::Sand;
        }
        // By a stream there are bars of it, on one side and then the other, as wide as it is.
        if core.river.is_some_and(|r| h < r.level + (0.1 + 0.25 * noise(x / 6.0, z / 6.0, self.seed ^ 36)) * (r.half / 2.4).min(1.0)) {
            return Surface::Sand;
        }
        if let Some((surface, _)) = crate::island::wheel_marks(x, z) {
            return surface;
        }
        // Turf has crept up the foot of what was tipped, and no further.
        if self.bare_earth(x, z) || crate::island::scorch(x, z) > 0.0 {
            return Surface::Dirt;
        }
        let slope = self.slope_at(x, z);
        let crust = self.crust(x, z);
        if crust > 0.4 && self.stone(x, z, core) > 0.5 {
            return Surface::Rock;
        }
        if crust < -0.5 && h > 2.0 {
            return Surface::Gravel;
        }
        if h < 2.3 + n * 0.9 {
            return if h < 0.5 && blend < 0.4 && self.skerry(x, z, h) > 0.5 { Surface::Rock } else { Surface::Sand };
        }
        if self.dune(x, z) {
            return Surface::Sand;
        }
        if self.stone(x, z, core) > 0.5 {
            return Surface::Rock;
        }
        if h > 395.0 + n * 30.0 - slope * 40.0 {
            return Surface::Snow;
        }
        // Road shoulders are drained; the bogs start beyond them.
        if blend == 0.0 && crust == 0.0 && slope < 0.14 && h > 2.4 && h < 185.0 && !self.settled(Vec2::new(x, z)) && self.bog_of(x, z, h, slope) > 0.5 {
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
        let crust = self.crust(x, z);
        if crust > 0.0 {
            // Bare but for pockets that dust and seed have blown into.
            let pocket = 0.55 * smoothstep(0.24, 0.5, fbm(x / 15.0, z / 15.0, 3, self.seed ^ 37));
            let lava = smoothstep(0.3, 0.6, crust + 0.25 * n) * (1.0 - pocket) * (1.0 - smoothstep(0.6, 0.95, core.blend));
            if lava > 0.0 {
                return lava;
            }
        }
        if crust < -0.5 || self.drift(x, z) > 0.15 {
            return 0.0;
        }
        // Wind scours a broken rib of stone on the snowy approach to the Lid.
        if (x - 2155.0).abs() < 28.0 && (z - 1220.0).abs() < 18.0 {
            let cross = z - 1220.0 + 0.28 * (x - 2155.0) - 3.0 * n;
            let edge = cross.abs() + (x - 2155.0).abs() * 0.23;
            return smoothstep(5.0, 2.0, edge + 1.8 * noise(x / 4.0, z / 4.0, self.seed ^ 37));
        }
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
        if blend < 1.0 {
            let slope = self.slope_at(x, z);
            // Running water has worn its bed smooth, however steep the rock on either side.
            let left = core.river.as_ref().map_or(1.0, |r| smoothstep(r.half, r.half + river::SPILLS, r.off));
            let rough = 0.035 + 0.13 * smoothstep(0.45, 1.0, slope) * left;
            let wild = noise(x / 1.4, z / 1.4, s ^ 41) * rough + noise(x / 4.7, z / 4.7, s ^ 42) * rough * 1.8;
            d += wild * (1.0 - blend);
            // Rock stands a little out of the turf, in ledges.
            let stone = self.stone(x, z, core) * left;
            if stone > 0.0 {
                d += stone * (0.07 + 0.05 * smoothstep(-0.1, 0.1, noise(x / 2.3, z / 1.6, s ^ 49)));
                // Lava set in lumps and ropes, a wheel high at the worst.
                let crust = self.crust(x, z);
                if crust > 0.0 {
                    d += stone * crust * (1.0 - blend).powi(2) * (0.15 * noise(x / 2.9, z / 2.9, s ^ 50) + 0.05 * noise(x / 0.9, z / 1.5, s ^ 60));
                }
            }
        }
        if road.is_none() && let Some((_, depth)) = crate::island::wheel_marks(x, z) {
            d -= depth;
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

    /// Whether a way on foot is too near a rail here.
    pub fn railing(&self, p: Vec2, room: f32) -> bool {
        self.plots.railing(p, room)
    }

    /// Whether one stride from here to there would go over a rail.
    pub fn rail_between(&self, a: Vec2, b: Vec2) -> bool {
        self.plots.rail_between(a, b)
    }

    /// Everything about the ground at a point.
    pub fn ground(&self, x: f32, z: f32) -> Ground {
        if let Some((surface, gx, gz)) = self.bench {
            let height = 50.0 + gx * (x - 1000.0) + gz * (z - 1000.0);
            let (flat, dug, worn) = self.pressed(x, z, || surface);
            return Ground { height: height - flat - dug, hard: height - surface.sink() - dug, surface, water: None, beside: surface, paved: 1.0, worn, stone: 0.0, tread: 0.0 };
        }
        let (core, detail) = self.relief(x, z);
        if let Some(height) = self.doorstep(x, z).filter(|&top| top > core.h) {
            // Boards at a front door, concrete in a hall.
            let surface = if self.plots.slab(Vec2::new(x, z)).is_some() { Surface::Asphalt } else { Surface::Deck };
            return Ground { height, hard: height, surface, water: None, beside: Surface::Dirt, paved: 1.0, worn: 0.0, stone: 0.0, tread: 0.0 };
        }
        let surface = self.classify(x, z, &core, true);
        let (flat, dug, worn) = self.pressed(x, z, || surface);
        let firm = core.h + detail - dug;
        let height = firm - flat;
        let level = self.level_by(x, z, core.river.as_ref());
        let (beside, paved) = match core.road {
            Some(_) => {
                // The edge frays: grass and grit creep in over the last half metre.
                let fray = 0.2 * noise(x / 0.9, z / 0.9, self.seed ^ 61);
                (self.classify(x, z, &core, false), smoothstep(-fray, 0.55 - fray, core.rim))
            }
            None if surface == Surface::Dirt && !self.bare_earth(x, z) => (self.classify(x, z, &core, false), self.plots.bare(Vec2::new(x, z))),
            None => (surface, 1.0),
        };
        let stone = match beside {
            // The same rock whether or not the sea is over it just now.
            _ if core.h < 0.5 && self.crust(x, z) <= 0.0 => self.skerry(x, z, core.h) * (1.0 - smoothstep(0.3, 0.4, core.blend)),
            Surface::Rock | Surface::Grass => self.stone(x, z, &core),
            _ => 0.0,
        };
        let tread = core.road.filter(|on| !self.roads[on.road].worn.is_empty()).map_or(0.0, |on| self.tread(x, z, on));
        let water = (height < level).then_some(level);
        Ground { height, hard: firm - surface.sink(), surface, water, beside, paved, worn, stone, tread }
    }

    /// What a wheel feels for on its way down: where the ground is firm, what
    /// it is and how worn. The same as `ground` says, for less work.
    pub fn footing(&self, x: f32, z: f32) -> (f32, Surface, f32) {
        self.support(x, z, 0.0)
    }

    /// Fraction of the loose layer left under a tyre at this pressure.
    /// Submerged ground carries only on the bed.
    pub(crate) fn support(&self, x: f32, z: f32, fraction: f32) -> (f32, Surface, f32) {
        if self.bench.is_none() && self.doorstep(x, z).is_none() {
            let (core, detail) = self.relief(x, z);
            let surface = self.classify(x, z, &core, true);
            let (flat, dug, worn) = self.pressed(x, z, || surface);
            let hard = core.h + detail - dug - surface.sink();
            if fraction > 0.0 && surface.packs() {
                let height = core.h + detail - dug - flat;
                if height >= self.level_by(x, z, core.river.as_ref()) {
                    return (hard + fraction * (height - hard), surface, worn);
                }
            }
            return (hard, surface, worn);
        }
        let g = self.ground(x, z);
        let lift = if g.surface.packs() && g.water.is_none() { fraction * (g.height - g.hard) } else { 0.0 };
        (g.hard + lift, g.surface, g.worn)
    }

    /// Upward normal at a point of what a wheel or a foot stands on. The
    /// edge of a mark in the soft top holds nothing up, so it tips nothing.
    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        let e = 0.07;
        let firm = |x: f32, z: f32| {
            if let Some((surface, gx, gz)) = self.bench {
                return 50.0 + gx * (x - 1000.0) + gz * (z - 1000.0) - self.pressed(x, z, || surface).1;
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

    /// How high the ground stands, a landing or a floor included.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        if self.bench.is_some() {
            return self.ground(x, z).height;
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

    pub fn place_named(&self, name: &str) -> Option<usize> {
        let want = name.trim().to_lowercase();
        self.places.iter().position(|p| p.name.to_lowercase() == want)
    }

    /// A route along the roads from the road point nearest `from` to the one
    /// nearest `to`, as a list of points to drive through.
    pub fn route(&self, from: Vec2, to: Vec2) -> Vec<Vec2> {
        let net = self.net.get_or_init(|| {
            let bridge = crate::island::nab::Bridge::of(self);
            Net::of(&self.roads, bridge.map(|b| [0.0, b.long].map(|s| b.at(s, 0.0, 0.0).xz()))).into()
        });
        net.route(from, to)
    }

    /// Every bench worth being taken to (`outings.rs`).
    pub fn views(&self) -> &[crate::outings::View] {
        self.views.get_or_init(|| crate::outings::survey(self).into())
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
