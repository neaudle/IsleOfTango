// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Dirt on walls. Every house has weathered: a little on most, years of it
//! on some. What the weather put there comes out of where the house stands,
//! so nothing is kept for a wall nobody has touched. Water takes it off
//! exactly where it lands (`game/washer.rs`), and what has been washed is
//! kept cell by cell until the weather has had its way again.
//!
//! The old bunker on Windy Saddle has the most of all, and something painted
//! on the wall under it.

use crate::game::DAY;
use crate::noise::{noise, rand01, smoothstep};
use crate::people::{rooms, taproom};
use crate::world::{Look, Obstacle, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One square of a wall that is dirty or clean, m across.
pub const CELL: f32 = 0.1;
/// How long a washed wall takes to be as bad as it was, island days.
const RETURNS: f64 = 60.0;
/// A wall this dirty all over is one its owner would be glad to see washed.
const SHAMEFUL: f32 = 0.6;
/// It is done once this little of its dirt is left.
const DONE: f32 = 0.25;
/// The old sign is on the bunker's front, at the end that is out of the hill,
/// under the slit: its middle, from the middle of the wall and down from the
/// top of it, and half its size, m.
const SIGN: (Vec2, Vec2) = (Vec2::new(-2.02, 1.13), Vec2::new(0.9, 0.36));
const SIGN_SIDE: u8 = 0;
/// It can be read once this little of what covers it is left.
const LEGIBLE: f32 = 0.4;
/// Where the sign says to go.
pub const SIGN_TO: &str = "The Kettle";

/// One side of a building: which of the world's obstacles, and out of the
/// front, the right, the back or the left of it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Wall {
    pub ob: usize,
    pub side: u8,
}

impl Wall {
    /// Out of the wall, in the building's own frame.
    pub fn out(self) -> Vec3 {
        [Vec3::Z, Vec3::X, Vec3::NEG_Z, Vec3::NEG_X][self.side as usize & 3]
    }

    /// A spot on the wall, in the building's own frame: how far along it
    /// from the middle (along x or z, whichever it runs), and how far down
    /// from the top.
    pub fn local(self, ob: &Obstacle, at: Vec2) -> Vec3 {
        let out = self.out();
        let y = ob.half.y - at.y;
        if out.x == 0.0 { Vec3::new(at.x, y, out.z * ob.half.z) } else { Vec3::new(out.x * ob.half.x, y, at.x) }
    }

    /// Half how long the wall is, and how far down it there is to wash.
    pub fn size(self, ob: &Obstacle) -> Vec2 {
        let wide = if self.out().x == 0.0 { ob.half.x } else { ob.half.z };
        // A house's skirting is its own colour, and stays out of it. A
        // bunker goes down into the ground.
        Vec2::new(wide, if ob.look == Look::House { rooms::TALL + 0.1 } else { (ob.half.y * 2.0 - 0.6).max(0.0) })
    }
}

/// Whether it has walls that show the dirt.
pub fn washable(ob: &Obstacle) -> bool {
    ob.look == Look::House || ob.look == Look::Bunker && ob.tint == 0
}

/// How a wall has weathered, before anybody washes it.
#[derive(Clone)]
pub struct Coat {
    pub size: Vec2,
    neglect: f32,
    /// Out of the sun, where it is green and never dries.
    damp: f32,
    seed: u32,
    /// What never holds any: the middle of each window or door, and half its size.
    bare: Vec<(Vec2, Vec2)>,
    /// The same for what stands right up against it.
    hidden: Vec<(Vec2, Vec2)>,
    sign: bool,
}

impl Coat {
    pub fn of(world: &World, wall: Wall) -> Option<Coat> {
        let ob = world.obstacles.get(wall.ob).filter(|ob| washable(ob))?;
        let size = wall.size(ob);
        let (x, z) = (ob.centre.x as i32, ob.centre.z as i32);
        let r = rand01(x, z, world.seed ^ 0x6d1e);
        let bunker = ob.look == Look::Bunker;
        let neglect = if bunker {
            1.15
        } else if taproom::is(ob) {
            0.12
        } else if r < 0.3 {
            // Somebody has been meaning to get round to it.
            0.95 + r * 0.6
        } else {
            0.05 + 0.3 * rand01(x, z, world.seed ^ 0x6d1f)
        };
        let north = -ob.dir_to_world(wall.out()).z;
        let mut bare = Vec::new();
        if !bunker {
            let margin = Vec2::splat(0.1);
            bare.extend(rooms::panes(ob).iter().filter(|p| p.out == wall.out()).map(|p| (Vec2::new(p.along, rooms::TALL - p.y), p.size * 0.5 + margin)));
            if wall.side == 0 {
                bare.push((Vec2::new(0.0, rooms::TALL - 1.06), Vec2::new(0.52, 1.12)));
            }
        } else if wall.side == 0 {
            bare.push((Vec2::new(0.0, 0.6), Vec2::new(ob.half.x * 0.65, 0.14)));
        }
        let hidden = against(world, wall, ob, size);
        let seed = world.seed ^ (x as u32).wrapping_mul(31) ^ (z as u32).wrapping_mul(17) ^ wall.side as u32;
        Some(Coat { size, neglect, damp: north.max(0.0), seed, bare, hidden, sign: bunker && wall.side == SIGN_SIDE })
    }

    /// How dirty it is here when nobody has been at it, 0 to 1. `at` is as
    /// in [`Wall::local`].
    pub fn at(&self, at: Vec2) -> f32 {
        if at.x.abs() > self.size.x || at.y < 0.0 || at.y > self.size.y || self.bare.iter().any(|(c, h)| (at - *c).abs().cmplt(*h).all()) {
            return 0.0;
        }
        if self.sign && on_sign(at) {
            return 1.0;
        }
        // Runs down from the eaves, patches where it stays wet, and mud
        // thrown up off the ground by the rain.
        let runs = noise(at.x / 0.13, at.y / 2.3, self.seed);
        let patch = noise(at.x / 0.8, at.y / 0.6, self.seed ^ 5);
        let splash = smoothstep(self.size.y - 0.9, self.size.y, at.y + 0.25 * patch);
        let eaves = smoothstep(0.7, 0.0, at.y + 0.3 * runs);
        let n = self.neglect;
        (n * (0.62 + 0.38 * splash + 0.2 * eaves + 0.22 * self.damp) + (0.12 + 0.3 * n) * (0.6 * runs + 0.7 * patch)).clamp(0.0, 1.0)
    }

    /// The same, but only where water can get at it: nobody is held to the
    /// dirt behind a tank.
    fn due(&self, at: Vec2) -> f32 {
        if self.hidden.iter().any(|(c, h)| (at - *c).abs().cmplt(*h).all()) { 0.0 } else { self.at(at) }
    }

    /// Whether anybody would remark on it.
    pub fn shameful(&self) -> bool {
        self.neglect > SHAMEFUL
    }

    pub fn has_sign(&self) -> bool {
        self.sign
    }
}

/// The parts of a wall that something stands right up against: a lean-to, a
/// tank, a pile of wood. Nobody sees the dirt behind it, or can get at it.
fn against(world: &World, wall: Wall, ob: &Obstacle, size: Vec2) -> Vec<(Vec2, Vec2)> {
    let out = wall.out();
    let mut hidden = Vec::new();
    for k in -2..=2 {
        let p = ob.centre + ob.dir_to_world(wall.local(ob, Vec2::new(k as f32 * 0.5 * size.x, 0.0)) + out * 0.4);
        for o in world.solids_near(p.x, p.z).filter(|o| !std::ptr::eq(*o, ob) && o.look != Look::Vault) {
            // The box it fills in this building's own frame.
            let (down, half) = filled(o);
            let c = ob.to_local(o.centre) - Vec3::Y * down;
            let (s, k) = (o.yaw - ob.yaw).sin_cos();
            let (s, k) = (s.abs(), k.abs());
            let h = Vec3::new(k * half.x + s * half.z, half.y, s * half.x + k * half.z);
            let (gap, deep) = ((c.dot(out) - ob.half.dot(out.abs())), h.dot(out.abs()));
            let along = |v: Vec3| if out.x == 0.0 { v.x } else { v.z };
            let spot = (Vec2::new(along(c), ob.half.y - c.y), Vec2::new(along(h), h.y));
            if gap - deep < 0.5 && gap + deep > 0.0 && spot.0.x.abs() - spot.1.x < size.x && !hidden.contains(&spot) {
                hidden.push(spot);
            }
        }
    }
    hidden
}

/// Whether a spot on that side of the bunker is on the sign.
fn on_sign(at: Vec2) -> bool {
    (at - SIGN.0).abs().cmple(SIGN.1).all()
}

/// The middle of the sign and half its size, as in [`Wall::local`].
pub fn sign() -> (Vec2, Vec2) {
    SIGN
}

/// The part of a wall that has been washed.
#[derive(Clone, Debug)]
pub struct Washed {
    /// How clean each cell is, row by row from the top.
    clean: Vec<u8>,
    across: usize,
    /// Somebody has thanked the rover for this one, or read what was on it.
    pub settled: bool,
    /// Where the building is, for a save to know it by.
    spot: [i32; 2],
    /// Goes up whenever it is to be drawn again.
    pub rev: u32,
}

impl Washed {
    fn new(size: Vec2, spot: [i32; 2]) -> Washed {
        let (across, down) = ((size.x * 2.0 / CELL).ceil() as usize, (size.y / CELL).ceil() as usize);
        Washed { clean: vec![0; across * down], across, settled: false, spot, rev: 0 }
    }

    /// The middle of a cell, as in [`Wall::local`].
    fn middle(&self, k: usize, size: Vec2) -> Vec2 {
        Vec2::new(((k % self.across) as f32 + 0.5) * CELL - size.x, ((k / self.across) as f32 + 0.5) * CELL)
    }

    /// How clean it is at a spot, 0 to 1, evened out between cells.
    pub fn at(&self, at: Vec2, size: Vec2) -> f32 {
        let down = self.clean.len() / self.across;
        let (x, y) = ((at.x + size.x) / CELL - 0.5, at.y / CELL - 0.5);
        let cell = |i: f32, j: f32| self.clean[(j.clamp(0.0, down as f32 - 1.0) as usize) * self.across + i.clamp(0.0, self.across as f32 - 1.0) as usize] as f32 / 255.0;
        let (i, j) = (x.floor(), y.floor());
        let (u, v) = (x - i, y - j);
        (cell(i, j) * (1.0 - u) + cell(i + 1.0, j) * u) * (1.0 - v) + (cell(i, j + 1.0) * (1.0 - u) + cell(i + 1.0, j + 1.0) * u) * v
    }
}

/// What water did to a wall.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rinsed {
    /// Dirt that came off, square metres of it.
    pub came_off: f32,
    /// That was the last of it, on a wall somebody will be glad about.
    pub done: bool,
    /// The old sign can be read.
    pub uncovered: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Grime {
    walls: BTreeMap<Wall, Washed>,
    aged: f64,
}

/// One washed wall in a save, by where it stands.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WallSave {
    at: [i32; 2],
    side: u8,
    /// Sixteen shades of clean, `a` to `p`, each followed by how many cells
    /// running have it if that is more than one.
    clean: String,
    settled: bool,
}

/// Where a building is, near enough to tell it from the next.
fn spot(ob: &Obstacle) -> [i32; 2] {
    [(ob.centre.x * 10.0).round() as i32, (ob.centre.z * 10.0).round() as i32]
}

impl Grime {
    pub fn new(clock: f64) -> Grime {
        Grime { walls: BTreeMap::new(), aged: clock }
    }

    pub fn washed(&self, wall: Wall) -> Option<&Washed> {
        self.walls.get(&wall)
    }

    /// Every wall that has had water on it.
    pub fn walls(&self) -> impl Iterator<Item = (Wall, &Washed)> {
        self.walls.iter().map(|(w, l)| (*w, l))
    }

    /// How dirty a wall is at a spot now, 0 to 1.
    pub fn left(&self, coat: &Coat, wall: Wall, at: Vec2) -> f32 {
        coat.at(at) * (1.0 - self.walls.get(&wall).map_or(0.0, |w| w.at(at, coat.size)))
    }

    /// The share of its dirt a wall still has, or that the sign on it has.
    pub fn share(&self, coat: &Coat, wall: Wall, sign: bool) -> f32 {
        let Some(washed) = self.walls.get(&wall) else { return 1.0 };
        let (mut was, mut is) = (0.0, 0.0);
        for (k, clean) in washed.clean.iter().enumerate() {
            let at = washed.middle(k, coat.size);
            if sign && !on_sign(at) {
                continue;
            }
            let dirt = coat.due(at);
            was += dirt;
            is += dirt * (1.0 - *clean as f32 / 255.0);
        }
        if was > 0.0 { is / was } else { 0.0 }
    }

    /// Water on a wall at a spot, reaching `radius` round it. `scour` is how
    /// much of the dirt right in the middle it shifts, 0 to 1.
    pub fn rinse(&mut self, world: &World, wall: Wall, at: Vec2, radius: f32, scour: f32) -> Rinsed {
        let Some(coat) = Coat::of(world, wall) else { return Rinsed::default() };
        let washed = self.walls.entry(wall).or_insert_with(|| Washed::new(coat.size, spot(&world.obstacles[wall.ob])));
        let down = washed.clean.len() / washed.across;
        let span = |c: f32, n: usize| {
            let cell = |v: f32| (v / CELL).floor().clamp(0.0, n as f32) as usize;
            cell(c - radius)..(cell(c + radius) + 1).min(n)
        };
        let mut came_off = 0.0;
        for j in span(at.y, down) {
            for i in span(at.x + coat.size.x, washed.across) {
                let k = j * washed.across + i;
                let cell = washed.middle(k, coat.size);
                // Even out to most of the way across, and nothing at the edge.
                let by = scour * smoothstep(1.0, 0.55, cell.distance(at) / radius);
                let (was, by) = (washed.clean[k], (by * 255.0).ceil() as u8);
                washed.clean[k] = was.saturating_add(by);
                came_off += (washed.clean[k] - was) as f32 / 255.0 * coat.at(cell) * CELL * CELL;
            }
        }
        if came_off == 0.0 {
            return Rinsed::default();
        }
        washed.rev += 1;
        let (settled, rev) = (washed.settled, washed.rev);
        let mut rinsed = Rinsed { came_off, ..Default::default() };
        // Adding it all up can wait for every few drops.
        if !settled && rev.is_multiple_of(6) {
            if coat.sign {
                rinsed.uncovered = self.share(&coat, wall, true) < LEGIBLE;
            } else if coat.shameful() {
                rinsed.done = self.share(&coat, wall, false) < DONE;
            }
            if rinsed.uncovered || rinsed.done {
                self.walls.get_mut(&wall).unwrap().settled = true;
            }
        }
        rinsed
    }

    /// The weather gets at what has been washed.
    pub fn age(&mut self, clock: f64) {
        let shade = RETURNS * DAY / 255.0;
        // A clock put back is not weather.
        if clock < self.aged {
            self.aged = clock;
        }
        let shades = ((clock - self.aged) / shade).floor();
        if shades < 1.0 {
            return;
        }
        self.aged += shades * shade;
        let by = shades.min(255.0) as u8;
        self.walls.retain(|_, w| {
            for c in &mut w.clean {
                *c = c.saturating_sub(by);
            }
            w.rev += 1;
            // Bad enough to be thanked for all over again.
            w.settled &= w.clean.iter().any(|c| *c > 64);
            w.clean.iter().any(|c| *c > 0)
        });
    }

    pub fn save(&self) -> Vec<WallSave> {
        self.walls.iter().map(|(wall, w)| WallSave { at: w.spot, side: wall.side, clean: pack(&w.clean), settled: w.settled }).collect()
    }

    pub fn restored(world: &World, clock: f64, saved: Vec<WallSave>) -> Grime {
        let mut grime = Grime::new(clock);
        for s in saved {
            let Some(ob) = world.obstacles.iter().position(|ob| washable(ob) && spot(ob) == s.at) else { continue };
            let wall = Wall { ob, side: s.side & 3 };
            let mut washed = Washed::new(wall.size(&world.obstacles[ob]), s.at);
            // A house that has been built to another size starts over.
            if let Some(clean) = unpack(&s.clean, washed.clean.len()) {
                (washed.clean, washed.settled) = (clean, s.settled);
                // Two saves of one wall are not to pass for each other.
                washed.rev = s.clean.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) >> 1;
                grime.walls.insert(wall, washed);
            }
        }
        grime
    }
}

fn pack(clean: &[u8]) -> String {
    clean.chunk_by(|a, b| a / 17 == b / 17).fold(String::new(), |mut text, run| {
        text.push((b'a' + run[0] / 17) as char);
        if run.len() > 1 {
            text += &run.len().to_string();
        }
        text
    })
}

fn unpack(text: &str, len: usize) -> Option<Vec<u8>> {
    let mut clean = Vec::with_capacity(len);
    let mut rest = text;
    while let Some(shade) = rest.chars().next() {
        if !('a'..='p').contains(&shade) {
            return None;
        }
        rest = &rest[1..];
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let run: usize = if digits == 0 { 1 } else { rest[..digits].parse().ok()? };
        rest = &rest[digits..];
        if run > len - clean.len() {
            return None;
        }
        clean.resize(clean.len() + run, (shade as u8 - b'a') * 17);
    }
    (clean.len() == len).then_some(clean)
}

/// What a jet of water ends on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum On {
    /// A wall that can be washed, and where on it.
    Wall(Wall, Vec2),
    /// Anything else that stands there.
    Solid,
    Ground,
    Water,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hit {
    pub at: Vec3,
    /// Out of whatever it is.
    pub normal: Vec3,
    pub far: f32,
    pub on: On,
}

/// How far along a line it goes into a box standing in the world, and out of
/// which face, in the box's own frame.
fn enter(ob: &Obstacle, from: Vec3, dir: Vec3) -> Option<(f32, Vec3)> {
    let (down, half) = filled(ob);
    let p = ob.to_local(from) + Vec3::Y * down;
    slab(p, ob.to_local(from + dir) - ob.to_local(from), half)
}

/// How much of a thing's box stops water: how far its middle is below the
/// box's, and half its size. A log rack is open above the logs, and is
/// seldom much over a third full.
fn filled(ob: &Obstacle) -> (f32, Vec3) {
    const LOGS: f32 = 0.36;
    match ob.look {
        Look::Woodpile => (ob.half.y * (1.0 - LOGS), ob.half * Vec3::new(1.0, LOGS, 1.0)),
        _ => (0.0, ob.half),
    }
}

/// The same for a box about the origin.
pub(crate) fn slab(p: Vec3, d: Vec3, half: Vec3) -> Option<(f32, Vec3)> {
    let (mut near, mut far, mut face) = (f32::MIN, f32::MAX, Vec3::ZERO);
    for (axis, out) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
        if d[axis].abs() < 1e-6 {
            if p[axis].abs() > half[axis] {
                return None;
            }
            continue;
        }
        let (a, b) = ((-half[axis] - p[axis]) / d[axis], (half[axis] - p[axis]) / d[axis]);
        if a.min(b) > near {
            (near, face) = (a.min(b), out * -d[axis].signum());
        }
        far = far.min(a.max(b));
    }
    (near > 0.0 && near <= far).then_some((near, face))
}

/// What a straight jet from here runs into first within `range`, if anything.
pub fn cast(world: &World, from: Vec3, dir: Vec3, range: f32) -> Option<Hit> {
    let mut best: Option<(f32, Vec3, &Obstacle)> = None;
    for k in 0..=range.ceil() as usize {
        let p = from + dir * (k as f32).min(range);
        for ob in world.solids_near(p.x, p.z).filter(|ob| ob.look != Look::Vault) {
            if let Some((far, face)) = enter(ob, from, dir).filter(|(far, _)| *far < best.map_or(range, |b| b.0)) {
                best = Some((far, face, ob));
            }
        }
    }
    let reach = best.map_or(range, |b| b.0);
    const STRIDE: f32 = 0.12;
    let (mut t, mut over) = (0.0, f32::MAX);
    while t < reach {
        let p = from + dir * t;
        let land = world.height(p.x, p.z);
        let water = world.ground(p.x, p.z).water.filter(|w| *w > land);
        let gap = p.y - water.unwrap_or(land);
        if gap < 0.0 {
            // Back to where it went under.
            let far = if over < f32::MAX { t - STRIDE * gap / (gap - over) } else { t };
            return Some(Hit { at: from + dir * far, normal: Vec3::Y, far, on: if water.is_some() { On::Water } else { On::Ground } });
        }
        (over, t) = (gap, t + STRIDE);
    }
    let (far, face, ob) = best?;
    let at = from + dir * far;
    let side = [Vec3::Z, Vec3::X, Vec3::NEG_Z, Vec3::NEG_X].iter().position(|out| *out == face);
    let on = side.filter(|_| washable(ob)).and_then(|side| {
        let wall = Wall { ob: world.obstacles.iter().position(|o| std::ptr::eq(o, ob))?, side: side as u8 };
        let p = ob.to_local(at);
        Some(On::Wall(wall, Vec2::new(if side % 2 == 0 { p.x } else { p.z }, ob.half.y - p.y)))
    });
    Some(Hit { at, normal: ob.dir_to_world(face), far, on: on.unwrap_or(On::Solid) })
}

/// The side of the bunker the sign is on.
pub fn sign_wall(world: &World) -> Option<Wall> {
    let ob = world.obstacles.iter().position(|ob| ob.look == Look::Bunker && ob.tint == 0)?;
    Some(Wall { ob, side: SIGN_SIDE })
}

/// The best place for a rover to stop in front of a wall to wash it, and the
/// share of the wall's dirt a jet gets to from there.
pub fn stand(world: &World, wall: Wall) -> Option<(Vec2, f32)> {
    let ob = &world.obstacles[wall.ob];
    let coat = Coat::of(world, wall)?;
    let size = wall.size(ob);
    let mut spots = Vec::new();
    for j in 0..6 {
        for i in 0..9 {
            let at = Vec2::new((i as f32 - 4.0) / 4.5 * size.x, (j as f32 + 0.5) / 6.0 * size.y);
            let dirt = coat.due(at);
            // On the bunker it is the sign that matters.
            if dirt > 0.0 && (!coat.sign || on_sign(at)) {
                spots.push((ob.centre + ob.dir_to_world(wall.local(ob, at)), dirt));
            }
        }
    }
    let all: f32 = spots.iter().map(|s| s.1).sum();
    let from = |out: f32, along: f32| {
        let at = (ob.centre + ob.dir_to_world(wall.local(ob, Vec2::new(along * size.x, 0.0)) + wall.out() * out)).xz();
        let ground = world.height(at.x, at.y);
        let clear = world.solids_near(at.x, at.y).all(|o| {
            let p = o.to_local(Vec3::new(at.x, ground + 0.3, at.y)).abs() - o.half;
            p.max_element() > 0.7
        });
        if !clear || world.slope_at(at.x, at.y) > 0.22 || world.ground(at.x, at.y).water.is_some() {
            return None;
        }
        let nozzle = Vec3::new(at.x, ground + 0.95, at.y);
        let got: f32 = spots.iter().filter(|(p, _)| matches!(cast(world, nozzle, (*p - nozzle).normalize(), 5.0), Some(Hit { on: On::Wall(w, _), .. }) if w == wall)).map(|s| s.1).sum();
        Some((at, got / all.max(0.01)))
    };
    let middle = if coat.sign { SIGN.0.x / size.x } else { 0.0 };
    [2.4, 3.0, 3.6].into_iter().flat_map(|out| [0.0, -0.4, 0.4].map(|along| (out, middle + along))).filter_map(|(out, along)| from(out, along)).max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The nearest wall anybody would be ashamed of that a rover can get in front
/// of, and where to stop to wash it.
pub fn worst_near(world: &World, at: Vec2) -> Option<(Wall, Vec2)> {
    let mut houses: Vec<_> = world.obstacles.iter().enumerate().filter(|(_, ob)| ob.look == Look::House).map(|(k, ob)| (k, ob.centre.xz().distance(at))).collect();
    houses.sort_by(|a, b| a.1.total_cmp(&b.1));
    houses.into_iter().find_map(|(ob, _)| {
        let bad = (0..4).map(|side| Wall { ob, side }).filter(|wall| Coat::of(world, *wall).is_some_and(|c| c.shameful()));
        bad.filter_map(|wall| Some((wall, stand(world, wall)?))).filter(|(_, (_, gets))| *gets > 0.85).max_by(|a, b| a.1.1.total_cmp(&b.1.1)).map(|(wall, (at, _))| (wall, at))
    })
}
