// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Loose things: boxes with weight that lie where they were left. Each one
//! rests on the ground, on the rover or on another box through its corners,
//! with friction that holds until it is overcome. Whatever sits on the rover
//! presses on the rover, so a load is felt in the springs and on the slope.
//!
//! Nothing here knows what an item is for. A battery powers a charger
//! because of where it lies, which is the game's business, not this file's.

use crate::rover::{GRAVITY, Rover};
use crate::world::World;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

mod round;

/// Rail around the rover's lid rack: height and thickness, m.
pub const RAIL_H: f32 = 0.06;
pub const RAIL_T: f32 = 0.016;
/// The stock rack starts this far behind the nose, leaving room for the arm.
pub const RACK_FRONT: f32 = 0.13;
/// Friction of a load on ribbed matting; on the bare lid it is 0.6.
const MATTED: f32 = 1.0;

/// What one kind of loose thing is: its size and weight, and what people
/// call it. Every file in `cargo/kinds/` is one kind and is found by the
/// build; there is no list to add it to. `net_float.rs` is
/// `ItemKind::NetFloat`, and a save knows the kind by that name, so a file
/// here is never renamed and a retired name never used again. How a kind
/// looks is the file of the same name in `tango_game/src/parts/things/`;
/// until that is written it is drawn as a plain box of the right size.
pub struct Kind {
    /// On the instrument panel and in playtest reports, in capitals.
    pub name: &'static str,
    /// Half size (x across, y up, z along), m.
    pub half: Vec3,
    pub kg: f32,
    /// In a sentence in the logbook: "the fish tote".
    pub called: &'static str,
    /// At the head of its card: "Fish tote".
    pub title: &'static str,
    /// What it is made of, beside its weight on the card.
    pub sort: &'static str,
}

macro_rules! kinds {
    ($($name:ident $Kind:ident $file:literal,)*) => {
        $(
            #[path = $file]
            mod $name;
        )*

        #[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
        pub enum ItemKind { $($Kind,)* }

        impl ItemKind {
            pub const ALL: &[ItemKind] = &[$(ItemKind::$Kind,)*];

            pub fn facts(self) -> &'static Kind {
                match self { $(ItemKind::$Kind => &$name::KIND,)* }
            }
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/kinds.rs"));

impl ItemKind {
    pub fn name(self) -> &'static str {
        self.facts().name
    }
    /// Half size (x across, y up, z along) and mass in kg.
    pub fn build(self) -> (Vec3, f32) {
        (self.facts().half, self.facts().kg)
    }

    /// How big a ball it is, if it is one: everything else is a box.
    pub fn round(self) -> Option<f32> {
        matches!(self, ItemKind::Ball | ItemKind::Cabbage | ItemKind::Umbrella).then_some(self.facts().half.y)
    }

    /// The part of it a claw closes on. The axle is taken by the boards
    /// strapped between its wheels, whichever way round it lies.
    fn hold(self) -> Vec3 {
        if self == ItemKind::Axle { Vec3::new(0.145, 0.05, 0.10) } else { self.facts().half }
    }

    /// The kind a save wrote down, if the island still has such things.
    pub fn saved_as(name: &str) -> Option<ItemKind> {
        Self::ALL.iter().copied().find(|kind| format!("{kind:?}") == name)
    }
}

fn kind_if_known<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<ItemKind>, D::Error> {
    Ok(ItemKind::saved_as(&String::deserialize(from)?))
}

#[derive(Clone, Debug)]
pub struct Item {
    pub kind: ItemKind,
    /// What saves call this one thing, whatever else joins the island. Empty
    /// for something made up on the spot that no save needs to tell apart.
    pub tag: &'static str,
    pub half: Vec3,
    pub mass: f32,
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang: Vec3,
    /// Where it belongs when nobody has moved it: position and facing.
    pub home: (Vec3, Quat),
    /// Lying still with nothing near: not worth simulating.
    pub asleep: bool,
    /// Seconds spent under water.
    pub sunk: f32,
    /// In somebody's hands, or set down where they want it: not loose.
    pub carried: bool,
    /// Built into something that stands. It can be run into and does not
    /// move, and `strain` is how hard it is being pushed, N.
    pub planted: bool,
    pub strain: f32,
    /// How far each corner's footing has been dragged from where it gripped.
    stick: [Vec3; 8],
    quiet: f32,
    force: Vec3,
    torque: Vec3,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ItemSave {
    #[serde(default)]
    pub tag: String,
    /// `None` for a kind of thing this build no longer has.
    #[serde(deserialize_with = "kind_if_known")]
    pub kind: Option<ItemKind>,
    pub pos: [f32; 3],
    pub rot: [f32; 4],
    pub vel: [f32; 3],
    pub ang: [f32; 3],
    #[serde(default)]
    pub asleep: bool,
}

impl Item {
    /// Set down on the ground at `(x, z)`, turned `yaw` clockwise.
    pub fn on_ground(kind: ItemKind, world: &World, x: f32, z: f32, yaw: f32) -> Item {
        let (half, _) = kind.build();
        let n = world.normal(x, z);
        let rot = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(-yaw);
        let pos = Vec3::new(x, world.height(x, z), z) + n * (half.y + 0.002);
        Item::at(kind, pos, rot)
    }

    pub fn at(kind: ItemKind, pos: Vec3, rot: Quat) -> Item {
        let (half, mass) = kind.build();
        Item {
            kind,
            tag: "",
            half,
            mass,
            pos,
            rot,
            vel: Vec3::ZERO,
            ang: Vec3::ZERO,
            home: (pos, rot),
            asleep: false,
            sunk: 0.0,
            carried: false,
            planted: false,
            strain: 0.0,
            stick: [Vec3::ZERO; 8],
            quiet: 0.0,
            force: Vec3::ZERO,
            torque: Vec3::ZERO,
        }
    }

    /// The same thing, with the name saves know it by.
    pub fn tagged(mut self, tag: &'static str) -> Item {
        self.tag = tag;
        self
    }

    pub fn corner(&self, i: usize) -> Vec3 {
        let s = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
        self.pos + self.rot * (self.half * Vec3::new(s(1), s(2), s(4)))
    }
    pub fn point_vel(&self, p: Vec3) -> Vec3 {
        self.vel + self.ang.cross(p - self.pos)
    }
    /// Something pushes on the item at `p`.
    pub fn shove(&mut self, p: Vec3, force: Vec3) {
        self.force += force;
        self.torque += (p - self.pos).cross(force);
        self.wake();
    }
    pub fn twist(&mut self, torque: Vec3) {
        self.torque += torque;
    }
    pub fn wake(&mut self) {
        self.asleep = false;
        self.quiet = 0.0;
    }
    /// How wide it is between a claw's fingers, measured along a unit vector
    /// in its own frame.
    pub fn width(&self, across: Vec3) -> f32 {
        // By the shaft, or a fold of the cloth.
        if self.kind == ItemKind::Umbrella {
            return 0.04;
        }
        2.0 * self.kind.round().unwrap_or((across.abs() * self.kind.hold()).element_sum())
    }
    /// Moment of inertia about each of its own axes.
    pub fn inertia(&self) -> Vec3 {
        let h = self.half;
        let k = self.mass / 3.0;
        Vec3::new(k * (h.y * h.y + h.z * h.z), k * (h.x * h.x + h.z * h.z), k * (h.x * h.x + h.y * h.y))
    }
    pub fn send_home(&mut self) {
        (self.pos, self.rot) = self.home;
        self.vel = Vec3::ZERO;
        self.ang = Vec3::ZERO;
        self.sunk = 0.0;
        self.stick = [Vec3::ZERO; 8];
        self.wake();
    }

    pub fn save(&self) -> ItemSave {
        ItemSave {
            tag: self.tag.to_string(),
            kind: Some(self.kind),
            pos: self.pos.to_array(),
            rot: self.rot.to_array(),
            vel: self.vel.to_array(),
            ang: self.ang.to_array(),
            asleep: self.asleep,
        }
    }
    pub fn restore(&mut self, s: &ItemSave) {
        let pos = Vec3::from(s.pos);
        if !pos.is_finite() {
            return;
        }
        self.pos = pos;
        // Written back exactly as it was read, so a thing that has not
        // moved is the same thing in the next save.
        let rot = Quat::from_array(s.rot);
        self.rot = if rot.is_normalized() { rot } else { rot.normalize() };
        self.vel = Vec3::from(s.vel);
        self.ang = Vec3::from(s.ang);
        self.stick = [Vec3::ZERO; 8];
        self.wake();
        self.asleep = s.asleep;
    }
}

/// A solid box, somewhere in the world.
#[derive(Clone, Copy)]
pub struct Solid {
    pub centre: Vec3,
    pub rot: Quat,
    pub half: Vec3,
    /// A thin rail: which of its own axes is the thin one. A rail pushes
    /// things back to the side they came from, so nothing tunnels through.
    pub rail: Option<usize>,
}

// The top centimetre of a rail can support a box set down on it.
const RAIL_TOP: f32 = 0.01;

impl Solid {
    /// If `p` (a ball of `radius`) is inside: the way out and how deep.
    /// `from` is where the thing `p` belongs to has its centre.
    pub fn hit(&self, p: Vec3, radius: f32, from: Vec3) -> Option<(Vec3, f32)> {
        let inv = self.rot.inverse();
        let q = inv * (p - self.centre);
        let room = self.half + Vec3::splat(radius) - q.abs();
        if room.min_element() <= 0.0 {
            return None;
        }
        if let Some(axis) = self.rail {
            if room.y < RAIL_TOP && q.y > 0.0 {
                return Some((self.rot * Vec3::Y, room.y));
            }
            let side = (inv * (from - self.centre))[axis].signum();
            let mut n = Vec3::ZERO;
            n[axis] = side;
            return Some((self.rot * n, (self.half[axis] + radius - side * q[axis]).min(self.half[axis] * 2.0)));
        }
        let axis = if room.x < room.y && room.x < room.z {
            0
        } else if room.y < room.z {
            1
        } else {
            2
        };
        let mut n = Vec3::ZERO;
        n[axis] = q[axis].signum();
        Some((self.rot * n, room[axis]))
    }
}

/// How far a sled's side boards stand above its deck, and how thick they are, m.
pub const BOARD_H: f32 = 0.10;
pub const BOARD_T: f32 = 0.014;

/// The boards round a sled's deck: what keeps a load on it. They are rails
/// like the rack's, rooted in the deck so nothing slips under them.
pub fn deck_boards(it: &Item) -> Option<[Solid; 4]> {
    if it.kind != ItemKind::Sled {
        return None;
    }
    let h = it.half;
    let (t, root) = (BOARD_T * 0.5, 0.015);
    let (y, rh) = (h.y + (BOARD_H - root) * 0.5, (BOARD_H + root) * 0.5);
    let solid = |c: Vec3, half: Vec3, axis| Solid { centre: it.pos + it.rot * c, rot: it.rot, half, rail: Some(axis) };
    Some([
        solid(Vec3::new(-h.x + t, y, 0.0), Vec3::new(t, rh, h.z), 0),
        solid(Vec3::new(h.x - t, y, 0.0), Vec3::new(t, rh, h.z), 0),
        solid(Vec3::new(0.0, y, -h.z + t), Vec3::new(h.x, rh, t), 2),
        solid(Vec3::new(0.0, y, h.z - t), Vec3::new(h.x, rh, t), 2),
    ])
}

/// A low board can meet a box partway up its side. Follow each
/// upright edge to just below the lip, so a box leaning out bears
/// against the rim even when its bottom corner has cleared the wood.
fn board_contacts(item: &Item, board: Solid) -> impl Iterator<Item = (Vec3, Vec3, f32)> + '_ {
    let up = board.rot * Vec3::Y;
    let local = item.rot.inverse() * up;
    let axis = local.abs().max_position();
    let bit = 1 << axis;
    (0..8).filter(move |i| i & bit == 0).filter_map(move |i| {
        let (mut lo, mut hi) = (item.corner(i), item.corner(i | bit));
        if local[axis] < 0.0 { std::mem::swap(&mut lo, &mut hi); }
        let rise = (board.centre - lo).dot(up) + board.half.y - RAIL_TOP - 0.001;
        let edge = hi - lo;
        let lip = lo + edge * (rise / edge.dot(up)).clamp(0.0, 1.0);
        let hit = |p| board.hit(p, 0.0, item.pos).map(|(n, d)| (p, n, d));
        [hit(lo), hit(lip)].into_iter().flatten().max_by(|a, b| a.2.total_cmp(&b.2))
    })
}

/// The parts of the rover a loose thing can rest on or bump into: the
/// cooler itself, the arm's pedestal, the rails of the lid rack and the
/// equipment fitted to the lid.
pub fn rover_solids(rover: &Rover) -> [Solid; 10] {
    let (h, o) = (rover.spec.body_half, rover.spec.body_offset);
    let solid = |c: Vec3, half: Vec3, rail| Solid { centre: rover.pos + rover.rot * c, rot: rover.rot, half, rail };
    let fitting = |kind: ItemKind, fitted: bool| {
        match crate::kit::Fitting::of(kind).filter(|_| fitted).map(|f| f.room(&rover.spec)) {
            Some((at, half)) => solid(at, half, None),
            None => solid(o, Vec3::ZERO, None),
        }
    };
    let top = o.y + h.y;
    // The rails are rooted in the lid, so a corner resting on the lid
    // cannot slip under them.
    let root = 0.03;
    let y = top + (RAIL_H - root) * 0.5;
    // No rack, no rails: a bare lid (`kit.rs`).
    let (t, rh) = if rover.spec.rails { (RAIL_T * 0.5, (RAIL_H + root) * 0.5) } else { (0.0, 0.0) };
    let (front, back) = rover.spec.rack();
    let mid = (front + back) * 0.5;
    let len = (back - front) * 0.5;
    let pedestal = match rover.spec.layout.crane {
        Some(foot) => solid(foot.at(&rover.spec) + Vec3::Y * 0.03, Vec3::new(0.05, 0.03, 0.05), None),
        None => solid(o, Vec3::ZERO, None),
    };
    [
        solid(o, h, None),
        pedestal,
        solid(Vec3::new(o.x - h.x + t, y, mid), Vec3::new(t, rh, len), Some(0)),
        solid(Vec3::new(o.x + h.x - t, y, mid), Vec3::new(t, rh, len), Some(0)),
        solid(Vec3::new(o.x, y, front + t), Vec3::new(h.x, rh, t), Some(2)),
        solid(Vec3::new(o.x, y, back - t),Vec3::new(h.x, rh, t), Some(2)),
        fitting(ItemKind::Blower, rover.spec.blower),
        fitting(ItemKind::Winch, rover.spec.winch),
        // The deck over the trailing axle, level with the lid.
        if rover.spec.axle {
            let tail = rover.spec.end(crate::kit::End::Tail);
            solid(Vec3::new(o.x, top - DECK_THICK, (h.z + tail) * 0.5), Vec3::new(h.x, DECK_THICK, (tail - h.z) * 0.5), None)
        } else {
            solid(o, Vec3::ZERO, None)
        },
        fitting(ItemKind::SparePack, rover.spec.pack),
    ]
}

/// Half as thick as the trailing axle's deck stands to a load, m: the wheels
/// come up to just under it.
const DECK_THICK: f32 = 0.02;
/// The parts of `rover_solids` with a floor to stand a load on.
pub const FLOORS: [usize; 2] = [0, 8];

/// Where to set a load down on the lid, in the world: the middle of the
/// longest stretch of rack floor with no equipment standing on it.
pub fn rack_centre(rover: &Rover) -> Vec3 {
    let (h, o) = (rover.spec.body_half, rover.spec.body_offset);
    let (front, back) = rover.spec.floor();
    rover.pos + rover.rot * Vec3::new(o.x, o.y + h.y, (front + back) * 0.5)
}

/// Where the points along the two cross rails start in `rover_points`. There
/// are seven to a rail, and between them they are as stiff as three.
const CROSS_RAILS: usize = RAILS + 10;
/// Where the wheels start and stop in `rover_points`. A rover with fewer
/// leaves the last of them out.
pub(crate) const WHEELS: std::ops::Range<usize> = 10..16;
/// Where the tops of the rails start.
const RAILS: usize = WHEELS.end;

/// The points of the rover that can knock into a loose thing: body corners,
/// the middle of each bumper, the wheels, and the tops of the rails.
pub(crate) fn rover_points(rover: &Rover) -> [Vec3; 40] {
    let (h, o) = (rover.spec.body_half, rover.spec.body_offset);
    let mut out = [Vec3::ZERO; 40];
    // The top edge of the rack's rails: what a box leans on when it slides.
    let top = o.y + h.y + RAIL_H;
    let (front, back) = rover.spec.rack();
    for k in 0..5 {
        let z = front + (back - front) * (k as f32 + 0.5) / 5.0;
        out[RAILS + k] = Vec3::new(o.x - h.x + RAIL_T, top, z);
        out[RAILS + 5 + k] = Vec3::new(o.x + h.x - RAIL_T, top, z);
    }
    // Close enough together that a paddle laid along the rover lies flat
    // on both cross rails, not balanced on the middle of each.
    for k in 0..7 {
        let x = o.x + h.x * (k as f32 - 3.0) * 0.21;
        out[CROSS_RAILS + k] = Vec3::new(x, top, front + RAIL_T);
        out[CROSS_RAILS + 7 + k] = Vec3::new(x, top, back - RAIL_T);
    }
    for (i, slot) in out.iter_mut().take(8).enumerate() {
        let s = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
        *slot = o + h * Vec3::new(s(1), s(2), s(4));
    }
    // The top of the tail and the bumper go back with the trailing axle.
    let tail = rover.spec.end(crate::kit::End::Tail);
    for i in [6, 7] {
        out[i].z = o.z + tail;
    }
    out[8] = o + Vec3::new(0.0, -h.y, -h.z);
    out[9] = o + Vec3::new(0.0, -h.y, tail);
    for (i, (fit, wheel)) in rover.spec.wheels.iter().zip(&rover.wheels).enumerate() {
        out[WHEELS.start + i] = fit.attach - Vec3::Y * (rover.spec.strut - wheel.compression);
    }
    out
}

/// Apply the reaction where the tread meets the load. Test the box faces
/// as well as the closest edge or corner, since the sidewall can clear
/// the box even when the wheel's full radius would overlap it.
pub(crate) fn rover_contact(rover: &Rover, at: usize, local: Vec3, solid: &Solid) -> Option<(Vec3, Vec3, f32)> {
    let hub = rover.pos + rover.rot * local;
    if !WHEELS.contains(&at) {
        return solid.hit(hub, 0.0, rover.pos).map(|(n, depth)| (hub, n, depth));
    }
    let wheel = rover.wheels.get(at - WHEELS.start)?;
    let radius = rover.spec.wheel_radius;
    let q = solid.rot.inverse() * (hub - solid.centre);
    let nearest = q.clamp(-solid.half, solid.half);
    let delta = q - nearest;
    if delta.length_squared() >= radius * radius {
        return None;
    }
    let axle = solid.rot.inverse() * (rover.rot * (Quat::from_rotation_y(-wheel.steer) * Vec3::X));
    let tyre = crate::touch::Tread { radius, half: rover.spec.tyre_half(), axle };
    let mut depth = f32::INFINITY;
    let mut normal = Vec3::ZERO;
    for axis in Vec3::AXES {
        let d = tyre.reach(axis) + solid.half.dot(axis) - q.dot(axis).abs();
        if d <= 0.0 {
            return None;
        }
        if d < depth {
            depth = d;
            normal = axis * q.dot(axis).signum();
        }
    }
    // On a shoulder the normal tilts towards the axle. The gradient
    // of the tread ellipsoid weights each axis by its inverse squared radius.
    let side = delta.dot(axle) * ((radius / tyre.half).powi(2) - 1.0);
    if let Some(n) = (delta + axle * side).try_normalize() {
        let d = tyre.reach(n) + solid.half.dot(n.abs()) - q.dot(n);
        if d < depth {
            depth = d;
            normal = n;
        }
    }
    (depth > 0.0).then(|| (solid.centre + solid.rot * nearest, solid.rot * normal, depth))
}

/// One contact: push `load` along `n`, and rub against the sliding.
/// Returns the force on the thing at the point.
pub(crate) fn press(k: f32, c: f32, mu: f32, depth: f32, n: Vec3, rel: Vec3, cap: f32, stick: Option<(&mut Vec3, f32, f32)>) -> Vec3 {
    let vn = rel.dot(n);
    let load = (k * depth - c * vn).clamp(0.0, cap);
    let vt = rel - n * vn;
    let rub = match stick {
        Some((anchor, kt, dt)) => {
            *anchor += vt * dt;
            *anchor -= n * anchor.dot(n);
            footing(anchor, vt, kt, mu * load)
        }
        None => {
            // Keep the grip of a resting load or gentle shove. Above walking
            // speed, ease into sliding friction in proportion to the closing
            // speed so a tiny vertical slip cannot turn a ram into a launch.
            let slip_scale = (mu * (-vn - 2.0)).max(0.08);
            -vt * (mu * load / vt.length().max(slip_scale))
        }
    };
    n * load + rub
}

/// How hard a runner drags along its length, as a share of the ground's
/// grip. They are shod with strip steel, and worn smooth.
const GLIDE: f32 = 0.28;

/// Footing holds like a spring until friction lets go.
fn footing(anchor: &mut Vec3, slip: Vec3, kt: f32, limit: f32) -> Vec3 {
    let mut f = -(*anchor * kt + slip * (kt * 0.012));
    let len = f.length();
    if len > limit {
        f *= limit * 0.9 / len.max(1e-6);
        *anchor = -f / kt;
    }
    f
}

/// The upturned tips skid round a bend while the long flat heels
/// resist slewing. Sliding forward doesn't use up the edges' grip.
fn runner(anchor: &mut Vec3, v: Vec3, n: Vec3, side: Vec3, heel: bool, kt: f32, dt: f32, limit: f32) -> Vec3 {
    let along = n.cross(side);
    *anchor += v * dt;
    let mut glide = along * anchor.dot(along);
    let mut edge = side * anchor.dot(side);
    let drag = footing(&mut glide, along * v.dot(along), kt, limit * GLIDE);
    let bite = footing(&mut edge, side * v.dot(side), kt, limit * if heel { 1.3 } else { 0.4 });
    *anchor = glide + edge;
    drag + bite
}

/// A load squeezed between bumper and wall can transmit much more force
/// than it takes to accelerate the load alone. Resolve that extra reaction
/// once per rover at the centre of pressure, through to the fixed wall.
#[derive(Default)]
struct Bearing {
    load: Vec3,
    moment: Vec3,
    weight: f32,
}

impl Bearing {
    fn record(&mut self, offset: Vec3, normal: Vec3, pressure: f32) {
        self.load += normal * pressure;
        self.moment += offset * pressure;
        self.weight += pressure;
    }

    fn brace(&self, rover: &mut Rover, centre: Vec3, wall: Vec3, dt: f32) {
        if self.weight <= 0.0 { return; }
        let Some(n) = wall.try_normalize() else { return };
        let opposed = self.load.dot(n);
        if opposed <= self.weight * 0.8 { return; }
        let p = centre + self.moment / self.weight;
        let closing = -rover.point_vel(p).dot(n);
        if closing <= 0.0 { return; }
        let arm = (p - rover.centre_of_mass()).cross(n);
        let inverse_mass = rover.spec.mass.recip() + arm.dot(rover.turned_by(arm));
        let needed = closing / dt;
        // Count forces already applied, including any other pinned boxes.
        let torque = rover.twist - (rover.centre_of_mass() - rover.pos).cross(rover.push);
        let slowing = rover.push.dot(n) / rover.spec.mass + arm.dot(rover.turned_by(torque));
        rover.shove(p, n * ((needed - slowing).max(0.0) / inverse_mass));
    }
}

/// Work out every force between the loose things, the ground, what stands
/// on it and every rover. Forces on a rover are handed to that rover.
pub fn forces(items: &mut [Item], world: &World, rovers: &mut [&mut Rover], dt: f32) {
    let mut bodies: Vec<_> = rovers.iter().map(|r| (rover_solids(r), rover_points(r), r.spec.reach() + 0.35, Bearing::default())).collect();
    for i in 0..items.len() {
        if items[i].carried {
            continue;
        }
        let near = |rover: &Rover, reach: f32| items[i].pos.distance(rover.pos) < reach + items[i].half.length();
        if rovers.iter().zip(&bodies).any(|(r, b)| near(r, b.2)) {
            items[i].wake();
        }
        if items[i].asleep {
            continue;
        }
        if let Some(radius) = items[i].kind.round() {
            round::forces(&mut items[i], radius, world, rovers, dt);
            continue;
        }
        for body in &mut bodies { body.3 = Bearing::default(); }
        let mut wall = Vec3::ZERO;
        let it = items[i].clone();
        let (k, c) = (it.mass * 2000.0, it.mass * 34.0);
        let cap = it.mass * GRAVITY * 20.0;
        // Whatever a planted thing is built into bears its weight.
        let mut force = if it.planted { Vec3::ZERO } else { Vec3::new(0.0, -it.mass * GRAVITY, 0.0) };
        let mut torque = Vec3::ZERO;
        let mut stick = it.stick;
        let volume = it.half.x * it.half.y * it.half.z * 8.0;
        for (ci, anchor) in stick.iter_mut().enumerate() {
            let p = it.corner(ci);
            let v = it.point_vel(p);
            let mut gripped = false;
            let mut add = |f: Vec3| {
                force += f;
                torque += (p - it.pos).cross(f);
            };
            // The ground.
            let ground = world.ground(p.x, p.z);
            let depth = ground.height - p.y;
            if depth > 0.0 && !it.planted {
                let n = world.normal(p.x, p.z);
                let grip = ground.surface.grip().min(0.7);
                let kt = it.mass * 1500.0;
                if it.kind == ItemKind::Sled && ci & 2 == 0 && (it.rot * Vec3::Y).dot(n) > 0.5 {
                    let side = (it.rot * Vec3::Z).cross(n).normalize();
                    let load = (k * depth - c * v.dot(n)).clamp(0.0, cap);
                    add(n * load + runner(anchor, v, n, side, ci & 4 != 0, kt, dt, grip * load));
                } else {
                    add(press(k, c, grip, depth, n, v, cap, Some((anchor, kt, dt))));
                }
                gripped = true;
            }
            if let Some(level) = ground.water.filter(|_| !it.planted) {
                let under = ((level - p.y) / (it.half.y * 2.0)).clamp(0.0, 1.0);
                // Sealed boxes float a little; a battery does not.
                let float = if it.kind == ItemKind::Battery { 0.25 } else { 1.1 };
                add(Vec3::Y * (1000.0 * GRAVITY * volume * float / 8.0 * under).min(it.mass * GRAVITY * float.max(1.0) / 4.0) - v * (it.mass * 1.2 * under));
            }
            // Houses, posts and crates.
            for ob in world.obstacles_near(p.x, p.z) {
                let (gap, n) = crate::touch::outside(ob, p);
                if gap < 0.0 && !it.planted {
                    // A whole face can rub against the wall under pressure.
                    // Limit damping so small slips don't reverse violently.
                    let vn = v.dot(n);
                    let load = (-gap * k * 2.0 - c * 1.4 * vn).clamp(0.0, cap);
                    let slip = v - n * vn;
                    wall += n * load;
                    add(n * load - slip * (0.5 * load / slip.length().max(0.08)).min(c));
                }
            }
            // A rover: its lid, its sides, the rails of its rack.
            for (rover, (solids, _, reach, bearing)) in rovers.iter_mut().zip(&mut bodies) {
                if !(it.pos.distance(rover.pos) < *reach + it.half.length()) {
                    continue;
                }
                for (part, solid) in solids.iter().enumerate() {
                    if let Some((n, depth)) = solid.hit(p, 0.0, it.pos) {
                        // Ribbed matting on the lid holds a load better than paint.
                        let grip = if FLOORS.contains(&part) && rover.spec.matting { MATTED } else { 0.6 };
                        let rel = v - rover.point_vel(p);
                        let hold = if gripped || n.dot(rover.up()) < 0.7 { None } else { Some((&mut *anchor, it.mass * 1500.0, dt)) };
                        gripped |= hold.is_some();
                        let f = press(k * 2.0, c, grip, depth, n, rel, cap, hold);
                        add(f);
                        bearing.record(p - it.pos, -n, f.dot(n));
                        rover.shove(p, -f);
                    }
                }
            }
            if !gripped {
                *anchor = Vec3::ZERO;
            }
        }
        // A rover's corners and wheels against this thing.
        for (rover, (solids, points, reach, bearing)) in rovers.iter_mut().zip(&mut bodies) {
            if !(it.pos.distance(rover.pos) < *reach + it.half.length()) {
                continue;
            }
            // Both ends of a long load can overhang the body. Support the
            // middle of its long edges even when all eight corners miss.
            if it.half.z > rover.spec.body_half.z {
                for ci in 0..4 {
                    let p = (it.corner(ci) + it.corner(ci + 4)) * 0.5;
                    if let Some((n, depth)) = FLOORS.iter().find_map(|&k| solids[k].hit(p, 0.0, it.pos)) {
                        let rel = it.point_vel(p) - rover.point_vel(p);
                        let f = press(k * 2.0, c, 0.6, depth, n, rel, cap, None);
                        bearing.record(p - it.pos, -n, f.dot(n));
                        rover.shove(p, -f);
                        force += f;
                        torque += (p - it.pos).cross(f);
                    }
                }
            }
            let me = Solid { centre: it.pos, rot: it.rot, half: it.half, rail: None };
            // The deck of a sled is low enough to go in under the rover's
            // tail and wedge between the wheels. Its boards are not: they
            // meet the bumper.
            let boarded = if it.kind == ItemKind::Sled {
                let rise = BOARD_H * 0.5;
                Solid { centre: it.pos + it.rot * (Vec3::Y * rise), half: it.half + Vec3::Y * rise, ..me }
            } else {
                me
            };
            let count = if rover.spec.rails { points.len() } else { RAILS };
            for (at, &point) in points[..count].iter().enumerate() {
                let give = if at < CROSS_RAILS { 1.0 } else { 3.0 / 7.0 };
                let met = if at < 10 { &boarded } else { &me };
                if let Some((p, n, depth)) = rover_contact(rover, at, point, met) {
                    // `n` points out of the item: the rover is pushed that way.
                    let rel = rover.point_vel(p) - it.point_vel(p);
                    let f = press(k * 2.0 * give, c * give, 0.5, depth, n, rel, cap, None);
                    bearing.record(p - it.pos, n, f.dot(n));
                    rover.shove(p, f);
                    force -= f;
                    torque -= (p - it.pos).cross(f);
                }
            }
            bearing.brace(rover, it.pos, wall, dt);
        }
        let item = &mut items[i];
        item.stick = stick;
        item.force += force;
        item.torque += torque;
    }
    // Thing against thing: sample both boxes for contact.
    for a in 0..items.len() {
        for b in 0..items.len() {
            if a == b || (items[a].asleep && items[b].asleep) || items[a].carried || items[b].carried || (items[a].planted && items[b].planted) {
                continue;
            }
            // Round against square, once for the pair of them.
            let (round_a, round_b) = (items[a].kind.round(), items[b].kind.round());
            if round_a.is_some() || round_b.is_some() {
                if let Some(radius) = round_a.filter(|_| round_b.is_none() || a < b) {
                    let [ball, other] = items.get_disjoint_mut([a, b]).expect("two different things");
                    round::against(ball, radius, other, dt);
                }
                continue;
            }
            let mut extent = items[b].half;
            if items[b].kind == ItemKind::Sled {
                extent.y += BOARD_H;
            }
            if items[a].pos.distance(items[b].pos) > items[a].half.length() + extent.length() {
                continue;
            }
            let (ia, ib) = (items[a].clone(), items[b].clone());
            let other = Solid { centre: ib.pos, rot: ib.rot, half: ib.half, rail: None };
            let m = ia.mass.min(ib.mass);
            let mut touching: Vec<(Vec3, Vec3, f32)> = Vec::new();
            let mut contact = |p| {
                if let Some((n, depth)) = other.hit(p, 0.0, ia.pos) {
                    touching.push((p, n, depth));
                }
            };
            for ci in 0..8 {
                contact(ia.corner(ci));
            }
            // Aligned boxes can miss every corner, and a box set down
            // across another, or off its middle, overlaps it somewhere
            // no corner is. Sample each facing surface closely enough
            // that whatever part of it lies on the other box is held up
            // on every side of the load's centre.
            const ROW: [f32; 5] = [-0.96, -0.48, 0.0, 0.48, 0.96];
            let toward = ia.rot.inverse() * (ib.pos - ia.pos);
            for axis in 0..3 {
                if toward[axis].abs() < ia.half[axis] { continue; }
                let u = (axis + 1) % 3;
                let v = (axis + 2) % 3;
                for (x, y) in ROW.iter().flat_map(|&x| ROW.map(|y| (x, y))) {
                    let mut point = Vec3::ZERO;
                    point[axis] = toward[axis].signum();
                    point[u] = x;
                    point[v] = y;
                    contact(ia.pos + ia.rot * (point * ia.half));
                }
            }
            // A flat face on a flat face touches at many of these at once.
            // Share one footing's worth of spring between them: stacked
            // up, they are stiffer than a step can follow, and the load
            // chatters and walks off whatever it was set down on.
            let share = (2.0 / touching.len() as f32).min(1.0);
            for (p, n, depth) in touching {
                let rel = ia.point_vel(p) - ib.point_vel(p);
                // Off to one side a box turns out of the way, and there is
                // less of it to stop. Damped as if it were all there, the
                // contact overshoots every step and the box chatters.
                let yields = |it: &Item| {
                    let arm = it.rot.inverse() * (p - it.pos).cross(n);
                    1.0 / it.mass + (arm * arm / it.inertia()).element_sum()
                };
                let bears = (2.0 / (yields(&ia) + yields(&ib))).min(m);
                let f = press(m * 2000.0 * share, bears * 34.0 * share, 0.5, depth, n, rel, m * GRAVITY * 20.0, None);
                items[a].shove(p, f);
                items[b].shove(p, -f);
            }
            // Each board bears its own load. Deck samples mustn't dilute
            // the sideways reaction when a sliding box hits the rim.
            if let Some(boards) = deck_boards(&ib) {
                for board in boards {
                    for (p, n, depth) in board_contacts(&ia, board) {
                        let rel = ia.point_vel(p) - ib.point_vel(p);
                        let f = press(m * 4500.0, m * 60.0, 0.4, depth, n, rel, m * GRAVITY * 20.0, None);
                        items[a].shove(p, f);
                        items[b].shove(p, -f);
                    }
                }
            }
        }
    }
}

/// Move every loose thing on by one step under the forces gathered on it.
pub fn integrate(items: &mut [Item], dt: f32) {
    for it in items.iter_mut() {
        it.strain = if it.planted { it.force.length() } else { 0.0 };
        if it.planted {
            (it.vel, it.ang, it.asleep) = (Vec3::ZERO, Vec3::ZERO, true);
        }
        if it.asleep || it.carried {
            it.force = Vec3::ZERO;
            it.torque = Vec3::ZERO;
            continue;
        }
        it.force -= it.vel * it.vel.length() * 0.02;
        it.vel += it.force / it.mass * dt;
        let m = glam::Mat3::from_quat(it.rot);
        let inertia = m * glam::Mat3::from_diagonal(it.inertia()) * m.transpose();
        it.ang += inertia.inverse() * (it.torque - it.ang.cross(inertia * it.ang)) * dt;
        it.ang *= 1.0 - 0.6 * dt;
        // A ball hit hard goes round a good deal faster than a box should.
        it.ang = it.ang.clamp_length_max(if it.kind.round().is_some() { 120.0 } else { 40.0 });
        it.pos += it.vel * dt;
        let spin = it.ang.length();
        if spin > 1e-6 {
            it.rot = (Quat::from_axis_angle(it.ang / spin, spin * dt) * it.rot).normalize();
        }
        it.force = Vec3::ZERO;
        it.torque = Vec3::ZERO;
        if it.vel.length() < 0.03 && it.ang.length() < 0.08 {
            it.quiet += dt;
            if it.quiet > 1.5 {
                it.asleep = true;
                it.vel = Vec3::ZERO;
                it.ang = Vec3::ZERO;
            }
        } else {
            it.quiet = 0.0;
        }
    }
}
