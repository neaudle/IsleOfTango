// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wagon and the hitch that tows it. The wagon is a loose thing
//! (`ItemKind::Wagon`) with boards round its bed and wheels under it: the
//! back pair fixed, the front pair casters that swing round to go wherever
//! it is taken. Its drawbar is stiff. It pulls, it pushes, and it holds the
//! wagon's nose at its own length behind the tail, so a wagon cannot run up
//! under the rover, and backing one up is a thing to learn.
//!
//! Hitching is done by driving: back up to it and the bar drops on the hook.
//! With the bar up the brakes are on, so a wagon stays where it was left.

use crate::cargo::{Item, ItemKind, Solid, footing};
use crate::rover::{Rover, STEP};
use crate::touch::Tread;
use crate::world::World;
use glam::{Vec2, Vec2Swizzles, Vec3};
use std::f32::consts::{PI, TAU};

/// How far the bed's side boards stand above its floor, and how thick they are, m.
pub const BOARD_H: f32 = 0.11;
pub const BOARD_T: f32 = 0.016;
/// The casters under the nose are small enough to turn right round there.
pub const RADII: [f32; 4] = [0.055, 0.055, 0.10, 0.10];
/// Half the width of a back tyre, m.
pub const TYRE: f32 = 0.041;
/// Where the wheels hang with no weight on them, in the wagon's own frame:
/// the casters at the nose, then the fixed pair.
pub const HUBS: [Vec3; 4] = [
    Vec3::new(-0.14, -0.09, -0.27),
    Vec3::new(0.14, -0.09, -0.27),
    Vec3::new(-0.272, -0.045, 0.21),
    Vec3::new(0.272, -0.045, 0.21),
];
/// How far a spring gives before it is solid, m, how stiff it is, N/m, and
/// how much it takes out of a bounce, N s/m.
const TRAVEL: f32 = 0.05;
const SPRING: f32 = 3600.0;
const DAMPER: f32 = 110.0;
/// What a wheel holds with against sliding, N/m.
const HOLDS: f32 = 8000.0;

/// Length of the drawbar, from its hinge on the wagon to the hook, m.
pub const BAR: f32 = 0.36;
/// How much farther off than its own length the hook may be when the bar
/// drops on it, m, and how far to either side. Any nearer will do: the bar
/// pushes the two apart as it comes down.
const FARTHER: f32 = 0.05;
const ASIDE: f32 = 0.17;
/// How hard the hitch corrects itself, rad/s, whatever weighs on it.
const QUICK: f32 = 55.0;
/// The most the hitch passes on, N, and how far off its place the ring is
/// when it jumps the hook, m.
const MOST: f32 = 2500.0;
const JUMPS: f32 = 0.14;
/// The bar meets the side of the hook at this angle and turns no further.
const LOCK: f32 = 1.2;

/// Can this kind of thing be towed?
pub fn towable(kind: ItemKind) -> bool {
    kind == ItemKind::Wagon
}

/// One standing on level wheels here, its nose this way: clockwise from north.
pub fn standing(world: &World, at: Vec2, heading: f32) -> Item {
    let mut it = Item::on_ground(ItemKind::Wagon, world, at.x, at.y, heading);
    // Near enough: the springs see to the rest.
    it.pos += it.rot * Vec3::Y * (RADII[2] - HUBS[2].y - it.half.y - 0.009);
    it.home = (it.pos, it.rot);
    it
}

/// Is this resting in the bed of that wagon and going where it goes?
pub fn rides(it: &Item, wagon: &Item) -> bool {
    let local = wagon.rot.inverse() * (it.pos - wagon.pos);
    let over = local.x.abs() < wagon.half.x + 0.04 && local.z.abs() < wagon.half.z + 0.04 && local.y > 0.0 && local.y < wagon.half.y + 0.5;
    over && !it.carried && !towable(it.kind) && it.vel.distance(wagon.vel) < 1.0
}

/// The boards round the bed. They are rails like the rack's, rooted in the
/// floor so nothing slips under them.
pub fn boards(it: &Item) -> Option<[Solid; 4]> {
    if !towable(it.kind) {
        return None;
    }
    let h = it.half;
    let (t, root) = (BOARD_T * 0.5, 0.02);
    let (y, rh) = (h.y + (BOARD_H - root) * 0.5, (BOARD_H + root) * 0.5);
    let solid = |c: Vec3, half: Vec3, axis| Solid { centre: it.pos + it.rot * c, rot: it.rot, half, rail: Some(axis) };
    Some([
        solid(Vec3::new(-h.x + t, y, 0.0), Vec3::new(t, rh, h.z), 0),
        solid(Vec3::new(h.x - t, y, 0.0), Vec3::new(t, rh, h.z), 0),
        solid(Vec3::new(0.0, y, -h.z + t), Vec3::new(h.x, rh, t), 2),
        solid(Vec3::new(0.0, y, h.z - t), Vec3::new(h.x, rh, t), 2),
    ])
}

/// All of it as one box, from its axles to the top of its boards: what a
/// rover runs into.
pub(crate) fn hull(it: &Item) -> Solid {
    let (low, high) = (HUBS[0].y, it.half.y + BOARD_H);
    Solid {
        centre: it.pos + it.rot * Vec3::Y * (low + high) * 0.5,
        rot: it.rot,
        half: Vec3::new(it.half.x, (high - low) * 0.5, it.half.z),
        rail: None,
    }
}

/// How far a wheel is pushed up its spring by the ground under it, m.
fn squeeze(it: &Item, world: &World, wheel: usize) -> f32 {
    let hub = it.pos + it.rot * HUBS[wheel];
    world.footing(hub.x, hub.z).0 + RADII[wheel] - hub.y
}

/// What the ground and everything standing on it do to the wheels: `add`
/// takes a place and a force, `grip` is what each wheel has hold of.
pub(crate) fn roll(it: &Item, grip: &mut [Vec3; 4], world: &World, dt: f32, mut add: impl FnMut(Vec3, Vec3)) {
    if (it.rot * Vec3::Y).y < 0.4 {
        *grip = [Vec3::ZERO; 4];
        return;
    }
    let side = it.rot * Vec3::X;
    for (i, held) in grip.iter_mut().enumerate() {
        let hub = it.pos + it.rot * HUBS[i];
        let tread = Tread { radius: RADII[i], half: TYRE.min(RADII[i] * 0.4), axle: side };
        for ob in world.obstacles_near(hub.x, hub.z) {
            let (gap, n) = tread.gap(ob, hub);
            if gap < 0.0 {
                let load = (-gap * 9000.0 - it.point_vel(hub).dot(n) * 130.0).clamp(0.0, 900.0);
                add(hub, n * load);
            }
        }
        let give = squeeze(it, world, i);
        if give <= 0.0 {
            *held = Vec3::ZERO;
            continue;
        }
        let n = world.normal(hub.x, hub.z);
        let p = hub - Vec3::Y * (RADII[i] - give);
        let v = it.point_vel(p);
        let vn = v.dot(n);
        let load = (SPRING * give + 30_000.0 * (give - TRAVEL).max(0.0) - DAMPER * vn).clamp(0.0, 1500.0);
        let ground = world.ground(p.x, p.z);
        let along = v - n * vn;
        // Braked, a wheel holds every way. Free, a fixed one holds across
        // itself and a caster not at all.
        let bites = |x: Vec3| if it.braked { x - n * x.dot(n) } else if i < 2 { Vec3::ZERO } else { side * x.dot(side) };
        let slip = bites(along);
        *held = bites(*held + slip * dt);
        let mut f = n * load + footing(held, slip, HOLDS, ground.surface.grip() * load);
        if !it.braked {
            // A little wheel makes heavier going of the same ground.
            f -= along * (if i < 2 { 1.4 } else { 1.0 } * ground.surface.rolling() * ground.footing().1 * load / along.length().max(0.2));
        }
        add(p, f);
    }
}

/// The hook under the rover's tail, in its own frame. A winch on the back
/// bumper carries it out behind itself.
pub fn hook_local(rover: &Rover) -> Vec3 {
    use crate::kit::End;
    let (h, o) = (rover.spec.body_half, rover.spec.body_offset);
    let out = if rover.spec.bumper_winch() == Some(End::Tail) { 0.19 } else { 0.05 };
    o + Vec3::new(0.0, -h.y + 0.025, rover.spec.end(End::Tail) + out)
}

pub fn hook(rover: &Rover) -> Vec3 {
    rover.pos + rover.rot * hook_local(rover)
}

/// The drawbar's hinge, in the wagon's own frame.
pub fn hinge_local(it: &Item) -> Vec3 {
    Vec3::new(0.0, -0.02, -it.half.z - 0.02)
}

/// Where the ring at the end of the bar is with the bar down.
pub fn ring(it: &Item) -> Vec3 {
    it.pos + it.rot * (hinge_local(it) - Vec3::Z * BAR)
}

/// What has just happened to the hitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Hitched(usize),
    /// The ring was wrenched off the hook.
    Jumped(usize),
}

/// How a wagon's running gear stands, for drawing and for its tracks.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gear {
    pub item: usize,
    /// How far each spring is squeezed, m, and each wheel turned, rad.
    pub give: [f32; 4],
    pub turned: [f32; 4],
    /// Which way each caster rolls, clockwise from the wagon's nose, rad.
    pub caster: [f32; 2],
    /// How far down the bar is: 0 upright, 1 on the hook.
    pub bar: f32,
}

/// The hook, and what is on it.
#[derive(Clone, Debug, Default)]
pub struct Hitch {
    /// What a save calls the thing on the hook.
    pub(crate) tag: Option<String>,
    item: Option<usize>,
    /// It was just let go and has not come clear of the bar yet.
    pub(crate) spent: bool,
    /// How hard the bar is pulling (or, below nothing, pushing) right now, N.
    pub pull: f32,
    /// How far off true the ring was caught: along the bar and across it, m.
    /// It draws itself straight.
    off: Vec2,
    pub gear: Vec<Gear>,
}

impl Hitch {
    /// Look the saved thing up before anybody can ask about it.
    pub(crate) fn restore(&mut self, items: &[Item]) {
        self.item = self.tag.as_ref().and_then(|tag| items.iter().position(|it| it.tag == tag.as_str() && towable(it.kind)));
        if self.item.is_none() {
            self.tag = None;
        }
    }

    pub fn item(&self) -> Option<usize> {
        self.item
    }

    /// Take the ring off the hook. Returns what was on it.
    pub(crate) fn let_go(&mut self) -> Option<usize> {
        self.tag = None;
        self.pull = 0.0;
        self.spent = true;
        self.item.take()
    }

    /// Where the hook is from a wagon's hinge: across its nose, up, ahead.
    fn from_hinge(rover: &Rover, it: &Item) -> Vec3 {
        let d = it.rot.inverse() * (hook(rover) - it.pos) - hinge_local(it);
        Vec3::new(d.x, d.y, -d.z)
    }

    /// Which way the bar pulls and how far off the hook is along it. Too
    /// close to tell, it goes by the wagon's nose.
    fn reach(d: Vec3, nose: Vec3) -> (Vec3, f32) {
        let len = d.length();
        if len > 0.2 && d.dot(nose) > 0.0 { (d / len, len) } else { (nose, d.dot(nose)) }
    }

    /// The wagon whose bar would drop on the hook where the two now stand.
    pub fn in_reach(rover: &Rover, items: &[Item]) -> Option<usize> {
        if rover.up().y < 0.7 {
            return None;
        }
        items.iter().position(|it| {
            if !towable(it.kind) || it.carried || (it.rot * Vec3::Y).y < 0.7 {
                return false;
            }
            let d = Self::from_hinge(rover, it);
            let faces = rover.forward().dot(it.rot * Vec3::NEG_Z) > 0.3;
            faces && d.x.hypot(d.z) < BAR + FARTHER && d.z > -0.12 && d.x.abs() < ASIDE && d.y.abs() < 0.16
        })
    }

    pub(crate) fn take(&mut self, rover: &Rover, items: &[Item], i: usize) {
        let d = Self::from_hinge(rover, &items[i]);
        self.off = Vec2::new(Self::reach(d, Vec3::Z).1 - BAR, d.x);
        self.tag = Some(items[i].tag.to_string());
        self.item = Some(i);
        self.spent = false;
    }

    /// One step of the hitch, before anything moves.
    pub(crate) fn step(&mut self, rover: &mut Rover, items: &mut [Item]) -> Option<Change> {
        self.pull = 0.0;
        let mut change = None;
        match self.item {
            None if self.spent => {
                let at = hook(rover);
                self.spent = items.iter().any(|it| towable(it.kind) && ring(it).distance(at) < 0.25);
            }
            None => {
                if let Some(i) = Self::in_reach(rover, items) {
                    let passing = (rover.point_vel(hook(rover)) - items[i].vel).length();
                    // Backed up to, not driven past.
                    if rover.speed() < 0.3 && passing < 2.5 {
                        self.take(rover, items, i);
                        change = Some(Change::Hitched(i));
                    }
                }
            }
            Some(i) => {
                if items[i].carried || !self.haul(rover, &mut items[i]) {
                    self.let_go();
                    change = Some(Change::Jumped(i));
                }
            }
        }
        for (i, it) in items.iter_mut().enumerate().filter(|(_, it)| towable(it.kind)) {
            it.braked = self.item != Some(i);
        }
        change
    }

    /// Hold the ring to the hook. False if it has been wrenched off.
    fn haul(&mut self, rover: &mut Rover, it: &mut Item) -> bool {
        let at = hook(rover);
        let d = at - (it.pos + it.rot * hinge_local(it));
        let (along, len) = Self::reach(d, it.rot * Vec3::NEG_Z);
        let (side, up) = (it.rot * Vec3::X, it.rot * Vec3::Y);
        self.off *= 1.0 - 5.0 * STEP;
        let (long, wide) = (len - BAR - self.off.x, d.dot(side) - self.off.y);
        // Stood on end, the ring lifts off.
        if !len.is_finite() || long.abs() > JUMPS || wide.abs() > JUMPS || d.dot(up).abs() > 0.85 * d.length().max(0.2) {
            return false;
        }
        let v = rover.point_vel(at) - it.point_vel(at);
        let mut hold = |n: Vec3, out: f32| {
            let arm = (at - rover.centre_of_mass()).cross(n);
            let lever = it.rot.inverse() * (at - it.pos).cross(n);
            let yields = 1.0 / rover.spec.mass + arm.dot(rover.turned_by(arm)) + 1.0 / it.mass + (lever * lever / it.inertia()).element_sum();
            let f = ((QUICK * QUICK * out + 1.4 * QUICK * v.dot(n)) / yields).clamp(-MOST, MOST);
            it.shove(at, n * f);
            rover.shove(at, n * -f);
            f
        };
        self.pull = hold(along, long);
        hold(side, wide);
        // The ring binds on the hook before the two can fold together.
        let (a, b) = (rover.forward(), it.rot * Vec3::NEG_Z);
        let bend = a.cross(b).y.atan2(a.dot(b));
        let over = bend.abs() - LOCK;
        if over > 0.0 {
            let way = bend.signum();
            let turning = (it.ang - rover.ang).y * way;
            let twist = Vec3::Y * way * (it.inertia().y * (900.0 * over + 40.0 * turning)).clamp(0.0, 90.0);
            it.twist(-twist);
            rover.twist += twist;
        }
        true
    }

    /// Follow the running gear round, once everything has moved.
    pub(crate) fn trundle(&mut self, items: &[Item], world: &World) {
        let wagons = || items.iter().enumerate().filter(|(_, it)| towable(it.kind)).map(|(i, _)| i);
        if !self.gear.iter().map(|g| g.item).eq(wagons()) {
            self.gear = wagons().map(|item| Gear { item, bar: (self.item == Some(item)) as u8 as f32, ..Default::default() }).collect();
        }
        for g in &mut self.gear {
            let it = &items[g.item];
            let down = (self.item == Some(g.item)) as u8 as f32;
            g.bar += (down - g.bar).clamp(-1.2 * STEP, 4.0 * STEP);
            if it.asleep && g.give[0] > 0.0 {
                continue;
            }
            for i in 0..4 {
                g.give[i] = squeeze(it, world, i).clamp(0.0, TRAVEL);
                if it.braked {
                    continue;
                }
                let v = it.rot.inverse() * it.point_vel(it.pos + it.rot * HUBS[i]);
                let mut way = Vec2::Y;
                if let Some(c) = g.caster.get_mut(i) {
                    let pace = v.x.hypot(v.z);
                    if pace > 0.03 {
                        // The wheel is dragged round behind its pin, and
                        // swings right over when it is pushed back.
                        let turn = (v.x.atan2(-v.z) - *c + PI).rem_euclid(TAU) - PI;
                        *c += turn * (pace / 0.07 * STEP).min(0.3);
                    }
                    way = Vec2::from_angle(*c).yx();
                }
                g.turned[i] = (g.turned[i] + (v.x * way.x - v.z * way.y) / RADII[i] * STEP) % TAU;
            }
        }
    }
}
