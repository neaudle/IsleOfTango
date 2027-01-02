// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Loose things: boxes with weight that lie where they were left. Each one
//! rests on the ground, on the rover or on another box through its corners,
//! with friction that holds until it is overcome. Whatever sits on the rover
//! presses on the rover, so a load is felt in the springs and on the slope.
//!
//! Nothing here knows what an item is for.

use crate::people::undercarriage;
use crate::rover::parts::Slot;
use crate::rover::{GRAVITY, Rover};
use crate::world::{World, river};
use glam::{Quat, Vec3};
use smallvec::SmallVec;

mod grip;
mod round;
mod throw;
pub use throw::Throw;

use grip::{Grip, Meeting, Other};

/// Where things are kept that are nowhere on the island just now: the fish in
/// the sea, and the boards of a sound wall. Under all of it.
pub const ADRIFT: Vec3 = Vec3::new(20.0, -60.0, 20.0);

/// Rail around the rover's lid rack: height and thickness, m.
pub const RAIL_H: f32 = 0.06;
pub const RAIL_T: f32 = 0.016;
/// The rack starts this far behind the nose, leaving room for the arm.
pub const RACK_FRONT: f32 = 0.13;

/// What one kind of loose thing is: its size and weight. Every file in
/// `cargo/kinds/` is one kind and is found by the build; there is no list to
/// add it to. `net_float.rs` is `ItemKind::NetFloat`. How a kind looks is the
/// file of the same name in `tango_game/src/parts/things/`; until that is
/// written it is drawn as a plain box of the right size.
pub struct Kind {
    /// In playtest reports, in capitals.
    pub name: &'static str,
    /// Half size (x across, y up, z along), m.
    pub half: Vec3,
    pub kg: f32,
}

macro_rules! kinds {
    ($($name:ident $Kind:ident $file:literal,)*) => {
        $(
            #[path = $file]
            mod $name;
        )*

        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[derive(serde::Serialize, serde::Deserialize)]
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

    /// Whether it is a ball: everything else is a box.
    fn is_round(self) -> bool {
        matches!(self, ItemKind::Ball | ItemKind::GlassFloat | ItemKind::Umbrella)
    }
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Item {
    pub kind: ItemKind,
    /// This one thing's own name, whatever else joins the island. Empty for
    /// something made up on the spot.
    pub tag: std::borrow::Cow<'static, str>,
    pub half: Vec3,
    pub mass: f32,
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang: Vec3,
    /// Lying still with nothing near: not worth simulating.
    pub asleep: bool,
    /// Seconds spent under water.
    pub sunk: f32,
    /// In somebody's hands, or set down where they want it: not loose.
    pub carried: bool,
    /// Where it is on the rover as a part of it (`rover/parts.rs`), and `carried` with it.
    pub fitted: Option<Slot>,
    /// Seconds for which whoever picks it up has the rover to thank (`people/thanks.rs`).
    pub favour: f32,
    /// It came on the rover, and has been in somebody's hands since: until it is taken in.
    #[serde(default)]
    pub brought: bool,
    /// This particular spare has passed through the player's hands or workshop.
    #[serde(default)]
    pub acquired: bool,
    /// How far each corner's footing has been dragged from where it gripped.
    stick: [Vec3; 8],
    /// What else it lies on, and how it holds on to that.
    #[serde(default)]
    grips: Vec<Grip>,
    quiet: f32,
    force: Vec3,
    torque: Vec3,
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
            tag: "".into(),
            half,
            mass,
            pos,
            rot,
            vel: Vec3::ZERO,
            ang: Vec3::ZERO,
            asleep: false,
            sunk: 0.0,
            carried: false,
            fitted: None,
            favour: 0.0,
            brought: false,
            acquired: false,
            stick: [Vec3::ZERO; 8],
            grips: Vec::new(),
            quiet: 0.0,
            force: Vec3::ZERO,
            torque: Vec3::ZERO,
        }
    }

    /// The same thing, with a name of its own.
    pub fn tagged(mut self, tag: &'static str) -> Item {
        self.tag = tag.into();
        self
    }

    /// How big a ball it is, if it is one.
    pub fn round(&self) -> Option<f32> {
        (self.kind.is_round() && !crate::canopy::furled(self)).then_some(self.half.y)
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
    /// Moving so little that it may as well not be.
    fn dawdles(&self) -> bool {
        self.vel.length() < 0.03 && self.ang.length() < 0.08
    }
    /// How wide it is between a claw's fingers, measured along a unit vector
    /// in its own frame.
    pub fn width(&self, across: Vec3) -> f32 {
        // By the shaft, or a fold of the cloth.
        if self.kind == ItemKind::Basket { return 0.05; }
        if self.kind == ItemKind::Umbrella {
            return 0.04;
        }
        // By the scruff of the neck.
        if self.kind == ItemKind::Lamb {
            return 0.05;
        }
        // By a rail, a rung, a spoke or the lip of the pot.
        if self.kind.is_wheel() || matches!(self.kind, ItemKind::LadderFrame | ItemKind::RearDeck | ItemKind::OpenPlatform | ItemKind::Flatbed | ItemKind::Cookpot) {
            return 0.04;
        }
        if self.spans_rack() {
            // The fingers go across it somewhere, and never as far as its ends.
            let through = across.abs().max(Vec3::splat(1e-3));
            return 2.0 * (self.half / through).min_element() + 0.05 * across.z.abs();
        }
        2.0 * self.round().unwrap_or((across.abs() * self.half).element_sum())
    }
    /// How heavy it is to swing about in a claw, kg. A board takes far more
    /// turning end for end than its weight alone would say.
    pub fn unwieldy(&self) -> f32 {
        self.mass + if self.spans_rack() { 50.0 * self.inertia().max_element() } else { 0.0 }
    }
    /// Long enough to lie right across the rack from rail to rail, or on
    /// another like it.
    pub fn spans_rack(&self) -> bool {
        self.half.z > LONG
    }
    /// How well it holds on to what it lies on, if that is better than most.
    fn bites(&self) -> Option<f32> {
        matches!(self.kind, ItemKind::Plank | ItemKind::Timber).then_some(SAWN)
    }
    /// Moment of inertia about each of its own axes.
    pub fn inertia(&self) -> Vec3 {
        let h = self.half;
        let k = self.mass / 3.0;
        Vec3::new(k * (h.y * h.y + h.z * h.z), k * (h.x * h.x + h.z * h.z), k * (h.x * h.x + h.y * h.y))
    }
    /// Set down somewhere, at rest.
    pub fn stand(&mut self, pos: Vec3, rot: Quat) {
        (self.pos, self.rot) = (pos, rot);
        self.vel = Vec3::ZERO;
        self.ang = Vec3::ZERO;
        self.sunk = 0.0;
        self.stick = [Vec3::ZERO; 8];
        self.grips.clear();
        self.wake();
    }

}

/// Anything with more than this to either side of its middle is a long thing:
/// taken hold of across, and carried across somebody's arms, m.
pub const LONG: f32 = 0.3;

/// A solid box, somewhere in the world.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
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

/// Half the centre spacing of the two beams in ladder-frame.glb.
const STRINGER: f32 = 0.1815;

/// The parts of the rover a loose thing can rest on or bump into: the
/// frame with all that is in it, the arm's pedestal and the rails of the rack.
pub fn rover_solids(rover: &Rover) -> SmallVec<[Solid; 12]> {
    let (h, o) = (rover.spec.body_half, rover.spec.body_offset);
    let solid = |c: Vec3, half: Vec3, rail| Solid { centre: rover.pos + rover.rot * c, rot: rover.rot, half, rail };
    let top = o.y + h.y;
    // The rails are rooted in the lid, so a corner resting on the lid
    // cannot slip under them.
    let root = 0.03;
    let high = rover.spec.rails;
    let y = top + (high - root) * 0.5;
    let (t, rh) = (RAIL_T * 0.5, (high + root) * 0.5);
    // Nothing stands on the nose of one that is bed all the way.
    let arm = if rover.spec.bed_front > 0.0 { Vec3::new(0.05, 0.03, 0.05) } else { Vec3::ZERO };
    let (front, back) = rover.spec.rack();
    let mid = (front + back) * 0.5;
    let len = (back - front) * 0.5;
    let mut out = SmallVec::new();
    let split = rover.spec.links > 0 && rover.spec.rear_bed != Some(ItemKind::RearDeck);
    let trim = if split { crate::rover::parts::LINK * 0.5 } else { 0.0 };
    out.push(solid(o - Vec3::Z * trim, h - Vec3::Z * trim, None));
    out.push(solid(crate::arm::foot(rover) + Vec3::Y * 0.03, arm, None));
    if split {
        let z = rover.spec.tail() - trim;
        // Two stringers, with air between them. The platform rests on top.
        for x in [-STRINGER, STRINGER] {
            out.push(solid(Vec3::new(x, 0.023, z), Vec3::new(0.013, 0.049, trim), None));
        }
        // Front and rear crossmembers and the recessed centre housing.
        out.push(solid(Vec3::new(0., 0.026, z - 0.202), Vec3::new(0.169, 0.021, 0.014), None));
        out.push(solid(Vec3::new(0., 0.018, z + 0.220), Vec3::new(0.169, 0.048, 0.010), None));
        out.push(solid(Vec3::new(0., -0.070, z), Vec3::new(0.130, 0.040, 0.183), None));
        if rover.spec.rear_bed == Some(ItemKind::OpenPlatform) {
            let half = ItemKind::OpenPlatform.facts().half;
            out.push(solid(Vec3::new(0.0, crate::rover::OPEN_TOP - half.y, z), half, None));
        }
    }
    if high > 0.0 {
        out.extend([
            solid(Vec3::new(o.x - h.x + t, y, mid), Vec3::new(t, rh, len), Some(0)),
            solid(Vec3::new(o.x + h.x - t, y, mid), Vec3::new(t, rh, len), Some(0)),
            solid(Vec3::new(o.x, y, front + t), Vec3::new(h.x, rh, t), Some(2)),
            solid(Vec3::new(o.x, y, back - t), Vec3::new(h.x, rh, t), Some(2)),
        ]);
    }
    out
}

/// Where to set a load down on the lid, in the world: the middle of the
/// rack floor.
pub fn rack_centre(rover: &Rover) -> Vec3 {
    let spec = &rover.spec;
    let (front, back) = spec.rack();
    let y = spec.decks().next().map_or(spec.body_half.y, |d| d.floor);
    rover.pos + rover.rot * Vec3::new(spec.body_offset.x, y, (front + back) * 0.5)
}

/// Where the middle of a load of this half size goes when it is set down
/// there: on the lid, or over the rails if it is longer than the rack.
pub fn on_rack(rover: &Rover, half: Vec3) -> Vec3 {
    let (front, back) = rover.spec.rack();
    let over = if half.z > (back - front) * 0.5 - RAIL_T { rover.spec.rails } else { 0.0 };
    rack_centre(rover) + rover.up() * (half.y + over + 0.01)
}

/// What part of a rover one of its points is (`rover_points`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Point {
    Body,
    Rail,
    /// One of the seven along a cross rail, which between them are as stiff as three.
    CrossRail,
    Wheel(usize),
}

/// How far the bumper loops hang below the rails, m. The nose lifts when it
/// pulls away, and a parcel would go under it otherwise.
pub const LOOP: f32 = 0.015;
/// How far down the front loop gets hold of what it pushes, m.
const HOOP: f32 = 0.04;
/// The points of the rover that can knock into a loose thing: body corners,
/// the middle of each bumper, the wheels, and the tops of the rails.
pub(crate) fn rover_points(rover: &Rover) -> SmallVec<[(Point, Vec3); 64]> {
    let (h, o) = (rover.spec.body_half, rover.spec.body_offset);
    let mut out = SmallVec::new();
    for i in 0..8 {
        let s = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
        let mut p = o + h * Vec3::new(s(1), s(2), s(4)) - Vec3::Y * if i & 2 == 0 { LOOP } else { 0.0 };
        if i & 6 == 6 && rover.spec.links > 0 {
            match rover.spec.rear_bed {
                Some(ItemKind::OpenPlatform) => p.y = crate::rover::OPEN_TOP,
                None => { p.x = s(1) * STRINGER; p.y = 0.072; }
                _ => {}
            }
        }
        out.push((Point::Body, p));
    }
    for end in [-1.0, 1.0] {
        out.push((Point::Body, o + Vec3::new(0.0, -h.y - LOOP, h.z * end)));
    }
    for i in 0..rover.wheels.len() {
        out.push((Point::Wheel(i), rover.hub_local(i)));
    }
    if rover.spec.rails <= 0.0 {
        return out;
    }
    // The top edge of the rack's rails: what a box leans on when it slides.
    let top = o.y + h.y + rover.spec.rails;
    let (front, back) = rover.spec.rack();
    // One more for every so much that a bed is longer than the trailer's.
    let along = 5 + ((back - front - 0.72).max(0.0) / 0.15).ceil() as usize;
    for side in [-1.0, 1.0] {
        for k in 0..along {
            let z = front + (back - front) * (k as f32 + 0.5) / along as f32;
            out.push((Point::Rail, Vec3::new(o.x + side * (h.x - RAIL_T), top, z)));
        }
    }
    // Close enough together that a long load laid along the rover lies flat
    // on both cross rails, not balanced on the middle of each.
    for z in [front + RAIL_T, back - RAIL_T] {
        for k in 0..7 {
            out.push((Point::CrossRail, Vec3::new(o.x + h.x * (k as f32 - 3.0) * 0.21, top, z)));
        }
    }
    out
}

/// Apply the reaction where the tread meets the load. Test the box faces
/// as well as the closest edge or corner, since the sidewall can clear
/// the box even when the wheel's full radius would overlap it.
pub(crate) fn rover_contact(rover: &Rover, at: Point, local: Vec3, solid: &Solid) -> Option<(Vec3, Vec3, f32)> {
    let hub = rover.pos + rover.rot * local;
    let Point::Wheel(wheel) = at else {
        let (n, depth) = solid.hit(hub, 0.0, rover.pos)?;
        // At speed the nose is well into a low parcel within a step or two,
        // and the short way out would be up and over it. It is a bumper: it
        // shoves.
        let nose = rover.forward();
        // The loop is a hoop and not an edge. It takes hold of a load down to
        // here, and does not trip it over its own feet and drive across it.
        let low = |p: Vec3| Vec3::new(p.x, p.y.min(solid.centre.y.max(p.y - HOOP)), p.z);
        if n.y > 0.7 && depth > 0.012 && local.z < 0.0 && rover.point_vel(hub).dot(nose) > 2.0 {
            let inv = solid.rot.inverse();
            let (q, from) = (inv * (hub - solid.centre), (inv * (rover.pos - solid.centre)) / solid.half);
            let axis = if from.x.abs() > from.z.abs() { 0 } else { 2 };
            let mut n = Vec3::ZERO;
            n[axis] = from[axis].signum();
            return Some((low(hub), solid.rot * n, (solid.half[axis] - n[axis] * q[axis]).min(0.05)));
        }
        let front = local.z < 0.0 && local.y < 0.0 && n.y.abs() < 0.3;
        return Some((if front { low(hub) } else { hub }, n, depth));
    };
    let tyre = rover.tread(rover.wheels.get(wheel).map(|_| wheel)?);
    let radius = tyre.radius;
    let q = solid.rot.inverse() * (hub - solid.centre);
    let nearest = q.clamp(-solid.half, solid.half);
    let delta = q - nearest;
    if delta.length_squared() >= radius * radius {
        return None;
    }
    let axle = solid.rot.inverse() * tyre.axle;
    let tyre = crate::touch::Tread { axle, ..tyre };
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

/// How much harder than a lean a knock from the side of the rover is met, by
/// how fast the two close along `n`. Anything softer and a parcel hit at full
/// speed has the nose well over it before it is moving as fast. One with a
/// wall behind it (`free` is false) has nowhere to go, and would be squeezed
/// up out of there; and what the nose only brushes is not a knock.
fn struck(rover: &Rover, free: bool, depth: f32, n: Vec3, rel: Vec3) -> f32 {
    if !free || n.dot(rover.up()).abs() > 0.7 {
        return 1.0;
    }
    1.0 + ((-rel.dot(n) - 2.0) / 3.0).clamp(0.0, 1.0) * ((depth - 0.01) / 0.02).clamp(0.0, 1.0)
}

/// Footing holds like a spring until friction lets go.
pub(crate) fn footing(anchor: &mut Vec3, slip: Vec3, kt: f32, limit: f32) -> Vec3 {
    let mut f = -(*anchor * kt + slip * (kt * 0.012));
    let len = f.length();
    if len > limit {
        f *= limit * 0.9 / len.max(1e-6);
        *anchor = -f / kt;
    }
    f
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

fn chassis_solids(rover: &Rover) -> impl Iterator<Item = Solid> + use<> {
    rover_solids(rover).into_iter().enumerate()
        .filter_map(|(i, solid)| (i != 1 && solid.rail.is_none()).then_some(solid))
        .chain([undercarriage(rover)])
}

/// Two machines that are not joined, shoving each other about.
pub(crate) fn bump(it: &mut Rover, other: &mut Rover) {
    let mut met: Vec<(Vec3, Vec3, f32)> = Vec::new();
    for solid in chassis_solids(it) {
        let points = rover_points(other).into_iter();
        met.extend(points.filter_map(|(at, p)| rover_contact(other, at, p, &solid)).map(|(p, n, depth)| (p, -n, depth)));
    }
    for solid in chassis_solids(other) {
        let points = rover_points(it).into_iter();
        met.extend(points.filter_map(|(at, p)| rover_contact(it, at, p, &solid)));
    }
    let share = 1.0 / (met.len().max(1) as f32).sqrt();
    // The lighter of them is what there is to throw about.
    let stout = (it.spec.mass.min(other.spec.mass) / 30.0).max(1.0);
    for (p, n, depth) in met {
        let rel = it.point_vel(p) - other.point_vel(p);
        let f = press(16_000.0 * share * stout, 130.0 * share * stout, 0.4, depth.min(0.05), n, rel, 2500.0 * stout, None);
        it.shove(p, f);
        other.shove(p, -f);
    }
}

/// This much of a chassis' own weight lies half as firmly on it as on the ground.
const FIRMLY: f32 = 0.4;
/// Pressed together this near to upright, one of two things lies on the other
/// and has a `Grip` on it. Otherwise they only rub.
const LIES: f32 = 0.7;
/// Friction on a machine, and of one loose thing on another.
const RUB: f32 = 0.7;
const RUBS: f32 = 0.6;
/// Rough-sawn wood bites into whatever it lies on, and a pile of it goes round
/// a bend that would have boxes sliding about.
const SAWN: f32 = 1.1;

/// Work out every force between the loose things, the ground, what stands
/// on it and every rover. Forces on a rover are handed to that rover.
pub fn forces(items: &mut [Item], world: &World, rovers: &mut [&mut Rover], dt: f32) {
    // One that has come to rest leaves what lies about it to drop off as well,
    // until something there stirs, is put down or is taken away.
    let about = |r: &Rover, it: &Item| !it.carried && it.pos.distance(r.pos) < r.spec.reach() + 0.35 + it.half.length();
    let mut quiet = SmallVec::<[bool; 2]>::new();
    quiet.resize(rovers.len(), false);
    for (rover, quiet) in rovers.iter_mut().zip(&mut quiet).filter(|(r, _)| r.at_rest()) {
        let (mut all, mut awake) = (0, 0);
        for it in items.iter().filter(|it| about(rover, it)) {
            all += 1;
            awake += !it.asleep as usize;
        }
        *quiet = rover.rest.bears.is_none_or(|n| n == all && awake == 0);
        if !*quiet {
            rover.stir();
        } else if all > 0 && awake == 0 {
            rover.bears_the_same(all);
        }
    }
    // On most steps everything lies asleep, with no rover on the move near any of it.
    let stirs = |it: &Item| !it.carried && (!it.asleep || rovers.iter().zip(&quiet).any(|(r, quiet)| !quiet && about(r, it)));
    if !items.iter().any(stirs) {
        return;
    }
    // A load can weigh a good deal more than what carries it. The more of it
    // there is, the softer each thing has to lie, or what is under it would be
    // thrown about between them faster than a step can follow.
    let softly = rovers.iter().map(|r| {
        let aboard = |it: &&Item| !it.carried && r.spec.over_lid(r.rot.inverse() * (it.pos - r.pos));
        let load: f32 = items.iter().filter(aboard).map(|it| it.mass).sum();
        1.0 / (1.0 + load / (r.spec.mass * FIRMLY))
    }).collect::<SmallVec<[_; 2]>>();
    let mut bodies: SmallVec<[_; 2]> = rovers.iter().map(|r| (rover_solids(r), rover_points(r), r.spec.reach() + 0.35, Bearing::default())).collect();
    for i in 0..items.len() {
        if items[i].carried {
            continue;
        }
        let near = |rover: &Rover, reach: f32| items[i].pos.distance(rover.pos) < reach + items[i].half.length();
        if rovers.iter().zip(&bodies).zip(&quiet).any(|((r, b), quiet)| !quiet && near(r, b.2)) {
            items[i].wake();
        }
        if items[i].asleep {
            continue;
        }
        if items[i].half.max_element() < river::PIPE
            && let Some((at, vel)) = world.river.through(items[i].pos)
        {
            (items[i].pos, items[i].vel) = (at, vel);
        }
        if let Some(radius) = items[i].round() {
            round::forces(&mut items[i], radius, world, rovers, dt);
            continue;
        }
        for body in &mut bodies { body.3 = Bearing::default(); }
        let mut wall = Vec3::ZERO;
        let it = items[i].clone();
        let (k, c) = (it.mass * 2000.0, it.mass * 34.0);
        let cap = it.mass * GRAVITY * 20.0;
        let mut force = Vec3::new(0.0, -it.mass * GRAVITY, 0.0);
        let mut torque = Vec3::ZERO;
        let mut stick = it.stick;
        let mut met: SmallVec<[Meeting; 2]> = rovers.iter().map(|_| Meeting::default()).collect();
        let volume = it.half.x * it.half.y * it.half.z * 8.0;
        let by_rover = rovers.iter().zip(&bodies).any(|(r, b)| it.pos.distance(r.pos) < b.2 + it.half.length());
        let free = by_rover &&!(0..8).any(|ci| {
            let p = it.corner(ci);
            world.solids_near(p.x, p.z).any(|ob| crate::touch::outside(ob, p).0 < 0.02)
        });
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
            if depth > 0.0 {
                let n = world.normal(p.x, p.z);
                let grip = ground.surface.grip().min(0.7);
                let kt = it.mass * 1500.0;
                add(press(k, c, grip, depth, n, v, cap, Some((anchor, kt, dt))));
                gripped = true;
            }
            if let Some(level) = ground.water {
                let under = ((level - p.y) / (it.half.y * 2.0)).clamp(0.0, 1.0);
                // Sealed boxes float a little.
                let float = 1.1_f32;
                add(Vec3::Y * (1000.0 * GRAVITY * volume * float / 8.0 * under).min(it.mass * GRAVITY * float.max(1.0) / 4.0) - (v - world.current(p.x, p.z)) * (it.mass * 1.2 * under));
            }
            // Houses, posts and crates.
            for ob in world.solids_near(p.x, p.z) {
                let (gap, n) = crate::touch::outside(ob, p);
                if gap < 0.0 {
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
            for (((rover, (solids, _, reach, bearing)), soft), met) in rovers.iter_mut().zip(&mut bodies).zip(&softly).zip(&mut met) {
                if !(it.pos.distance(rover.pos) < *reach + it.half.length()) {
                    continue;
                }
                for solid in solids.iter() {
                    if let Some((n, depth)) = solid.hit(p, 0.0, it.pos) {
                        let rel = v - rover.point_vel(p);
                        let lies = n.dot(rover.up()) > LIES;
                        let hard = struck(rover, free, depth, n, rel);
                        let f = press(k * 2.0 * soft.max(0.5), c * hard * soft, if lies { 0.0 } else { RUB }, depth, n, rel, cap * hard, None);
                        if lies {
                            met.press(it.pos, p, n, f.dot(n));
                        }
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
        for (r, (rover, (solids, points, reach, bearing))) in rovers.iter_mut().zip(&mut bodies).enumerate() {
            if !(it.pos.distance(rover.pos) < *reach + it.half.length()) {
                continue;
            }
            // Both ends of a long load can overhang the body. Support the
            // middle of its long edges even when all eight corners miss.
            if it.half.z > rover.spec.body_half.z || (rover.spec.rear_bed == Some(ItemKind::OpenPlatform)
                && it.half.z > ItemKind::OpenPlatform.facts().half.z) {
                for ci in 0..4 {
                    let p = (it.corner(ci) + it.corner(ci + 4)) * 0.5;
                    if let Some((n, depth)) = solids.iter().filter(|s| s.rail.is_none()).find_map(|s| s.hit(p, 0.0, it.pos)) {
                        let rel = it.point_vel(p) - rover.point_vel(p);
                        let lies = n.dot(rover.up()) > LIES;
                        let f = press(k * 2.0, c, if lies { 0.0 } else { RUB }, depth, n, rel, cap, None);
                        if lies {
                            met[r].press(it.pos, p, n, f.dot(n));
                        }
                        bearing.record(p - it.pos, -n, f.dot(n));
                        rover.shove(p, -f);
                        force += f;
                        torque += (p - it.pos).cross(f);
                    }
                }
            }
            let me = Solid { centre: it.pos, rot: it.rot, half: it.half, rail: None };
            for &(at, point) in points.iter() {
                let give = if at == Point::CrossRail { 3.0 / 7.0 } else { 1.0 };
                if let Some((p, n, depth)) = rover_contact(rover, at, point, &me) {
                    // `n` points out of the item: the rover is pushed that way.
                    let rel = rover.point_vel(p) - it.point_vel(p);
                    let hard = struck(rover, free, depth, n, rel);
                    let lies = -n.dot(rover.up()) > LIES;
                    let f = press(k * 2.0 * give, c * give * hard, if lies { 0.0 } else { RUBS }, depth, n, rel, cap * hard, None);
                    if lies {
                        met[r].press(it.pos, p, -n, f.dot(n));
                    }
                    bearing.record(p - it.pos, n, f.dot(n));
                    rover.shove(p, f);
                    force -= f;
                    torque -= (p - it.pos).cross(f);
                }
            }
            let mut grip = items[i].grip(Other::Machine(r));
            let mass = it.mass * rover.spec.mass / (it.mass + rover.spec.mass) * softly[r];
            let slip = |p| it.point_vel(p) - rover.point_vel(p);
            if let Some((p, f, turn)) = grip.hold(&met[r], it.pos, it.bites().unwrap_or(RUB), mass, slip, it.ang - rover.ang, rover.rot, dt) {
                force += f;
                torque += (p - it.pos).cross(f) + turn;
                rover.shove(p, -f);
                rover.twist -= turn;
            }
            items[i].keep(grip);
            bearing.brace(rover, it.pos, wall, dt);
        }
        let item = &mut items[i];
        item.stick = stick;
        item.force += force;
        item.torque += torque;
    }
    // Thing against thing: sample both boxes for contact. Most of them lie
    // asleep somewhere, and only one that is awake has anything to find out.
    let loose: Vec<usize> = (0..items.len()).filter(|&i| !items[i].carried).collect();
    let awake: Vec<usize> = loose.iter().copied().filter(|&i| !items[i].asleep).collect();
    if awake.is_empty() {
        return;
    }
    for &i in &awake {
        for &j in &loose {
            // Each two of them once, and always the same way round.
            if i == j || (j < i && awake.contains(&j)) {
                continue;
            }
            let (a, b) = (i.min(j), i.max(j));
            let (round_a, round_b) = (items[a].round(), items[b].round());
            if let Some(radius) = round_a.or(round_b) {
                let pair = if round_a.is_some() { [a, b] } else { [b, a] };
                let [ball, other] = items.get_disjoint_mut(pair).expect("two different things");
                round::against(ball, radius, other, dt);
                continue;
            }
            if items[a].pos.distance(items[b].pos) > items[a].half.length() + items[b].half.length() {
                continue;
            }
            let (ia, ib) = (items[a].clone(), items[b].clone());
            let m = ia.mass.min(ib.mass);
            let mut touching = faces(&ia, &ib);
            touching.extend(faces(&ib, &ia).into_iter().map(|(p, n, depth, share)| (p, -n, depth, share)));
            // Lying one on another in a rover at rest, neither keeps the other
            // from dropping off. If any is taken away, the rover wakes the rest.
            let lies = |it: &Item| it.dawdles() && rovers.iter().zip(&quiet).any(|(r, quiet)| *quiet && about(r, it));
            let settled = lies(&ia) && lies(&ib);
            let mut push = |p: Vec3, f: Vec3, turn: Vec3| {
                for (i, f, turn) in [(a, f, turn), (b, -f, -turn)] {
                    let it = &mut items[i];
                    it.force += f;
                    it.torque += (p - it.pos).cross(f) + turn;
                    if !settled {
                        it.wake();
                    }
                }
            };
            let mut met = Meeting::default();
            for (p, n, depth, share) in touching {
                let rel = ia.point_vel(p) - ib.point_vel(p);
                // Off to one side a box turns out of the way, and there is
                // less of it to stop. Damped as if it were all there, the
                // contact overshoots every step and the box chatters.
                let yields = |it: &Item| {
                    let arm = it.rot.inverse() * (p - it.pos).cross(n);
                    1.0 / it.mass + (arm * arm / it.inertia()).element_sum()
                };
                let bears = (2.0 / (yields(&ia) + yields(&ib))).min(m);
                let lies = n.y.abs() > LIES;
                let f = press(m * 2000.0 * share, bears * 34.0 * share, if lies { 0.0 } else { RUBS }, depth, n, rel, m * GRAVITY * 20.0, None);
                if lies {
                    met.press(ia.pos, p, n, f.dot(n));
                }
                push(p, f, Vec3::ZERO);
            }
            let mut grip = ia.clone().grip(Other::Thing(b));
            let mass = ia.mass * ib.mass / (ia.mass + ib.mass);
            let slip = |p| ia.point_vel(p) - ib.point_vel(p);
            if let Some((p, f, turn)) = grip.hold(&met, ia.pos, ia.bites().or(ib.bites()).unwrap_or(RUBS), mass, slip, ia.ang - ib.ang, ib.rot, dt) {
                push(p, f, turn);
            }
            items[a].keep(grip);
        }
    }
}

/// Where the corners and faces of one box are inside another: the place, the
/// way out of the other, how deep, and its share of one footing's worth of spring.
fn faces(it: &Item, other: &Item) -> Vec<(Vec3, Vec3, f32, f32)> {
    let other = Solid { centre: other.pos, rot: other.rot, half: other.half, rail: None };
    // Out by the side of the other they are least far into one another from, for
    // every place alike. Each by itself, a corner level with an edge of the box
    // under it would be shoved off sideways and not held up.
    let (inv, turned) = (other.rot.inverse(), other.rot.inverse() * it.rot);
    let off = inv * (it.pos - other.centre);
    let reach = (turned * Vec3::X * it.half.x).abs() + (turned * Vec3::Y * it.half.y).abs() + (turned * Vec3::Z * it.half.z).abs();
    let overlap = other.half + reach - off.abs();
    if overlap.min_element() <= 0.0 {
        return Vec::new();
    }
    let out = (0..3).min_by(|&a, &b| overlap[a].total_cmp(&overlap[b])).expect("three axes");
    let mut way = Vec3::ZERO;
    way[out] = off[out].signum();
    let mut touching = Vec::new();
    let mut contact = |p: Vec3| {
        let q = inv * (p - other.centre);
        if (other.half - q.abs()).min_element() > 0.0 {
            touching.push((p, other.rot * way, other.half[out] - q.dot(way), 1.0));
        }
    };
    for ci in 0..8 {
        contact(it.corner(ci));
    }
    // Aligned boxes can miss every corner, and a box set down
    // across another, or off its middle, overlaps it somewhere
    // no corner is. Sample each facing surface closely enough
    // that whatever part of it lies on the other box is held up
    // on every side of the load's centre.
    const ROW: [f32; 5] = [-0.96, -0.48, 0.0, 0.48, 0.96];
    let toward = it.rot.inverse() * (other.centre - it.pos);
    for axis in 0..3 {
        if toward[axis].abs() < it.half[axis] {
            continue;
        }
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for (x, y) in ROW.iter().flat_map(|&x| ROW.map(|y| (x, y))) {
            let mut point = Vec3::ZERO;
            point[axis] = toward[axis].signum();
            point[u] = x;
            point[v] = y;
            contact(it.pos + it.rot * (point * it.half));
        }
    }
    // A flat face on a flat face touches at many of these at once.
    // Share one footing's worth of spring between them: stacked
    // up, they are stiffer than a step can follow, and the load chatters.
    let share = (2.0 / touching.len() as f32).min(1.0);
    touching.iter_mut().for_each(|t| t.3 = share);
    touching
}

/// Move every loose thing on by one step under the forces gathered on it.
pub fn integrate(items: &mut [Item], dt: f32) {
    for it in items.iter_mut() {
        if it.asleep || it.carried {
            it.force = Vec3::ZERO;
            it.torque = Vec3::ZERO;
            continue;
        }
        // Something big and light has the air to push through as well.
        let air = it.round().map_or(0.02, |r| (0.88 * r * r).max(0.02));
        it.force -= it.vel * it.vel.length() * air;
        it.vel += it.force / it.mass * dt;
        let m = glam::Mat3::from_quat(it.rot);
        let inertia = m * glam::Mat3::from_diagonal(it.inertia()) * m.transpose();
        it.ang += inertia.inverse() * (it.torque - it.ang.cross(inertia * it.ang)) * dt;
        it.ang *= 1.0 - 0.6 * dt;
        // A ball hit hard goes round a good deal faster than a box should.
        it.ang = it.ang.clamp_length_max(if it.round().is_some() { 120.0 } else { 40.0 });
        it.pos += it.vel * dt;
        let spin = it.ang.length();
        if spin > 1e-6 {
            it.rot = (Quat::from_axis_angle(it.ang / spin, spin * dt) * it.rot).normalize();
        }
        it.force = Vec3::ZERO;
        it.torque = Vec3::ZERO;
        if it.dawdles() {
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
