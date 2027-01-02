// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keeping their feet, and losing them.
//!
//! Somebody upright is a tall weight over two small feet. Take the feet
//! away, or lend the weight some speed, and it starts to go over; they save
//! it by putting a foot down where the weight is heading. A rover hits low.
//! It sweeps the feet along while the body stays where it was, so a tap is
//! a step back, a knock is a stagger, and a real one sits them down on the
//! lid. Nothing here chooses which: it is worked out from where the feet
//! are, where the weight is and what is in the way.
//!
//! Down, they are a loose body with some fight in it: hands go out for the
//! ground, the back tries to come upright, and whatever they land on takes
//! the weight. Then they get up. Nobody is hurt by it for longer than it
//! takes to dust off.

use super::*;
use crate::cargo::{Solid, rover_solids};
use crate::rover::GRAVITY;

/// How fast something has to be coming at their feet to take them off balance, m/s.
pub const NUDGE: f32 = 0.9;
/// How high their weight is, as a share of their height.
const MIDDLE: f32 = 0.56;
/// Past this much lean, as a share of their height, no step will save it.
const GONE: f32 = 0.36;
/// The longest step anybody can throw out, as a share of their height.
const LUNGE: f32 = 0.5;

/// Seconds they sit on a moving machine before they get off it.
const SHAKEN: f32 = 2.2;

const PELVIS: usize = 0;
const CHEST: usize = 1;
const HEAD: usize = 2;
const HANDS: usize = 3;
const FEET: usize = 5;
/// Each part's share of the whole weight, and its size as a share of height.
const SHARE: [f32; 7] = [0.42, 0.32, 0.08, 0.04, 0.04, 0.05, 0.05];
const SIZE: [f32; 7] = [0.085, 0.08, 0.075, 0.02, 0.02, 0.015, 0.015];
/// Thigh, shin and hock to paw, as shares of height.
pub const THIGH: f32 = 0.22;
pub const SHIN: f32 = 0.21;
pub const META: f32 = 0.15;
/// Hips to chest, and chest to the middle of the head, as shares of height.
pub(super) const SPINE: f32 = 0.32;
pub(super) const NECK: f32 = 0.15;

/// What put them off their feet, for them to look at.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Culprit {
    Player,
    Thing(Vec3),
    Nobody,
    /// Somebody else, who was in too much of a hurry (see `room`).
    Neighbour(Vec3),
}

/// Where every part of somebody is while they are not in charge of it, out
/// in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Body {
    /// Hips, chest, head, left and right hand, left and right foot.
    at: [Vec3; 7],
    /// What is left of each when it is rounded to a place on the island: out
    /// there a coordinate moves a quarter of a millimetre at a time, which
    /// at this many steps a second is more than some muscles can manage.
    over: [Vec3; 7],
    vel: [Vec3; 7],
    /// The way the chest faces, square to the back.
    pub front: Vec3,
    /// Upright: where the weight is, and how fast it is going.
    weight: Vec2,
    drift: Vec2,
    /// The foot in the air: which, from where, and seconds since it left.
    swing: Option<(usize, Vec2, f32)>,
    /// That step is only to bring their feet back together.
    tidy: bool,
    steps: u32,
    /// How far their feet have been shoved since they last put one down, m.
    shoved: f32,
    /// Seconds since they were last thrown about.
    still: f32,
    by: Culprit,
    /// They are doing this on purpose.
    aside: Option<Aside>,
}

/// A step to one side: the near foot out, the weight across onto it, and the
/// other foot in after. Where the weight and the feet set out from, where
/// the weight is going, and seconds since.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Aside {
    from: Vec2,
    feet: [Vec2; 2],
    to: Vec2,
    t: f32,
}

impl Resident {
    /// Include the settling time after both feet land. A real hit changes
    /// the culprit to the player, even if they were already making room.
    pub fn stepping_aside(&self) -> bool {
        self.after.is_some() && self.body.as_ref().is_some_and(|b| matches!(b.by, Culprit::Thing(_)))
    }
}

impl Body {
    /// Put exactly here, and going this fast.
    pub(super) fn posed(at: [Vec3; 7], vel: Vec3, front: Vec3, by: Culprit) -> Body {
        Body {
            at,
            over: [Vec3::ZERO; 7],
            vel: [vel; 7],
            front,
            weight: at[PELVIS].xz(),
            drift: vel.xz(),
            swing: None,
            tidy: false,
            steps: 0,
            shoved: 0.0,
            still: 0.0,
            by,
            aside: None,
        }
    }
    pub(super) fn all(&self) -> [Vec3; 7] {
        self.at
    }
    pub fn pelvis(&self) -> Vec3 {
        self.at[PELVIS]
    }
    pub fn chest(&self) -> Vec3 {
        self.at[CHEST]
    }
    pub fn head(&self) -> Vec3 {
        self.at[HEAD]
    }
    pub fn hands(&self) -> [Vec3; 2] {
        [self.at[HANDS], self.at[HANDS + 1]]
    }
    pub fn feet(&self) -> [Vec3; 2] {
        [self.at[FEET], self.at[FEET + 1]]
    }
    /// How fast the middle of them is going.
    pub fn pace(&self) -> Vec3 {
        self.vel[PELVIS]
    }
    /// How many steps they have thrown out to save it.
    pub fn steps(&self) -> u32 {
        self.steps
    }
    /// It was the rover that did it.
    pub fn run_down(&self) -> bool {
        self.by == Culprit::Player
    }
    /// Something did this to them that ought to have known better. A
    /// neighbour in a hurry is only a neighbour.
    pub fn blames(&self) -> bool {
        matches!(self.by, Culprit::Player | Culprit::Thing(_))
    }
    pub fn is_finite(&self) -> bool {
        self.at.iter().chain(&self.vel).all(|v| v.is_finite()) && self.front.is_finite()
    }
}

/// What somebody of this build weighs, kg.
pub fn mass(b: &Build) -> f32 {
    26.0 * b.height * b.height * b.bulk
}

/// Off balance or on the ground: whatever they were doing has to wait.
pub fn loose(p: &Resident) -> bool {
    matches!(p.doing, Doing::Reeling(_) | Doing::Sprawled(_) | Doing::Rising(_))
}

/// Anybody on their own two feet, who could be knocked off them.
fn standing(p: &Resident) -> bool {
    !loose(p) && p.doing != Doing::Indoors
}

fn flat(v: Vec2) -> Vec3 {
    Vec3::new(v.x, 0.0, v.y)
}

/// Where every part of somebody is while they stand there.
pub(super) fn stood(p: &Resident, world: &World) -> [Vec3; 7] {
    let (h, k) = (p.build.height, p.build.bulk);
    let right = dir(p.heading).perp();
    let foot = |side: f32| {
        let at = p.at() + right * side * 0.085 * h * k;
        Vec3::new(at.x, world.height(at.x, at.y), at.y)
    };
    let hips = p.pos + Vec3::Y * (0.5 - 0.21 * p.crouch) * h;
    let chest = hips + Vec3::Y * SPINE * h;
    let hand = |side: f32| chest + flat(right) * side * 0.15 * h * k - Vec3::Y * 0.3 * h;
    [hips, chest, chest + Vec3::Y * NECK * h, hand(-1.0), hand(1.0), foot(-1.0), foot(1.0)]
}

/// Take somebody off balance. Their weight goes on at `drift`, starting
/// `over` from between their feet, and what happens next is up to their feet.
pub(super) fn unbalance(p: &mut Resident, world: &World, over: Vec2, drift: Vec2, by: Culprit) {
    p.body = Some(Body { weight: p.at() + over, ..Body::posed(stood(p, world), flat(drift), p.forward(), by) });
    p.doing = Doing::Reeling(0.0);
    p.speed = 0.0;
    p.reach = None;
    p.path.clear();
    p.target = None;
    p.wave = 0.0;
    p.nod = 0.0;
    p.shrug = 0.0;
}

/// Step off to one side, by as much as one stride allows, and go on with
/// whatever they were about. Caught by something on the way, they are off
/// balance like anybody else with a foot in the air.
pub(super) fn sidestep(p: &mut Resident, world: &World, by: Vec2, from: Vec3) {
    let (after, path, target) = (p.doing, std::mem::take(&mut p.path), p.target);
    unbalance(p, world, Vec2::ZERO, Vec2::ZERO, Culprit::Thing(from));
    (p.after, p.path, p.target) = (Some(after), path, target);
    if let Some(b) = &mut p.body {
        let feet = [b.at[FEET].xz(), b.at[FEET + 1].xz()];
        b.aside = Some(Aside { from: b.weight, feet, to: b.weight + by.clamp_length_max(LUNGE * p.build.height), t: 0.0 });
    }
}

/// The solid lumps of a rover worth falling over: the box, what stands on
/// it, and the wheels and frame under it.
fn hull(rover: &Rover) -> impl Iterator<Item = Solid> + use<> {
    let s = rover_solids(rover);
    std::iter::once(undercarriage(rover)).chain(s)
}

/// The wheels and the frame under it, as one lump.
pub(crate) fn undercarriage(rover: &Rover) -> Solid {
    let (o, h) = rover.spec.hull();
    let drop = Vec3::new(0.0, o.y - h.y - 0.05, o.z);
    Solid { centre: rover.pos + rover.rot * drop, rot: rover.rot, half: Vec3::new(h.x + 0.08, 0.12, h.z + 0.03), rail: None }
}

/// The patch of ground a rover covers, whichever way up it is: the middle
/// of it, its nose and its side as seen from above, and half its width and
/// length along them.
pub(crate) fn footprint(rover: &Rover) -> (Vec2, Vec2, Vec2, Vec2) {
    let fwd = rover.forward().xz().normalize_or(Vec2::NEG_Y);
    let side = fwd.perp();
    let (middle, half) = rover.spec.hull();
    let half = half + Vec3::new(0.08, 0.0, 0.03);
    let along = |way: Vec2| (rover.rot.inverse() * flat(way)).abs().dot(half);
    ((rover.pos + rover.rot * middle).xz(), fwd, side, Vec2::new(along(side), along(fwd)))
}

/// Which way out of a rover's footprint a foot is, and how far.
fn underfoot(rover: &Rover, foot: Vec3, room: f32) -> Option<(Vec2, f32)> {
    if rover.pos.y - foot.y > 0.9 || foot.y - rover.pos.y > 0.35 {
        return None;
    }
    let (middle, fwd, side, half) = footprint(rover);
    let off = foot.xz() - middle;
    let (x, z) = (off.dot(side), off.dot(fwd));
    let clear = Vec2::new(half.x + room - x.abs(), half.y + room - z.abs());
    if clear.min_element() <= 0.0 {
        None
    } else if clear.x < clear.y {
        Some((side * x.signum(), clear.x))
    } else {
        Some((fwd * z.signum(), clear.y))
    }
}

/// Something on wheels has run into their feet. True if it took them off balance.
pub(super) fn strike(p: &mut Resident, world: &World, rover: &Rover, by: Culprit) -> bool {
    if !standing(p) {
        return false;
    }
    let Some((out, _)) = underfoot(rover, p.pos, p.radius()) else {
        return false;
    };
    let closing = rover.vel.xz().dot(out);
    if closing < NUDGE {
        return false;
    }
    let going = dir(p.heading) * p.speed;
    unbalance(p, world, Vec2::ZERO, going, by);
    true
}

/// A swung crate, something dropped: anything loose and
/// quick enough to move a body this size.
pub(super) fn pelted(p: &mut Resident, world: &World, items: &mut [Item]) {
    if !standing(p) {
        return;
    }
    let h = p.build.height;
    for it in items.iter_mut().filter(|it| !it.carried && !it.asleep) {
        let off = p.at() - it.pos.xz();
        let near = p.radius() + it.half.xz().max_element();
        let up = it.pos.y - p.pos.y;
        if off.length() > near || up < -0.1 || up > h {
            continue;
        }
        let out = off.normalize_or(Vec2::X);
        let closing = it.vel.xz().dot(out);
        if closing < NUDGE {
            continue;
        }
        let mine = mass(&p.build);
        let shove = 1.3 * closing * it.mass / (it.mass + mine);
        // It stops, near enough, and they get what it had.
        it.vel -= flat(out) * shove * mine / it.mass;
        if shove > 0.08 {
            // Low, it takes the feet as well: the weight is left behind them.
            let low = (1.0 - up / (MIDDLE * h)).clamp(0.0, 1.0);
            unbalance(p, world, -out * low * shove * 0.6 * h, out * shove, Culprit::Thing(it.pos));
            return;
        }
    }
}

/// The blast of a pair of pulsejets has caught them, and would have them going this fast.
pub(crate) fn blown(p: &mut Resident, world: &World, drift: Vec2) {
    let held = p.ride.is_some() || matches!(p.doing, Doing::Swinging | Doing::Boating | Doing::Lifting(_));
    if standing(p) && !held {
        let going = dir(p.heading) * p.speed;
        unbalance(p, world, Vec2::ZERO, going * 0.5 + drift, Culprit::Player);
    }
}

/// One step of being off balance, on the ground or on the way up. `movers`
/// are the rovers about, the player's first.
pub(super) fn step(p: &mut Resident, world: &World, movers: &mut [&mut Rover], items: &mut [Item], dt: f32) {
    let Some(mut b) = p.body else {
        p.doing = Doing::Pause(0.0);
        return;
    };
    p.gaze = match b.by {
        Culprit::Player => movers.first().map(|r| r.pos),
        Culprit::Thing(at) | Culprit::Neighbour(at) => Some(at),
        Culprit::Nobody => None,
    };
    p.crouch = 0.0;
    p.doing = match p.doing {
        Doing::Reeling(t) => {
            // Stepping out of its way, and it got them all the same.
            if b.by != Culprit::Player && let Some(r) = movers.first() {
                let hit = |foot: &Vec3| underfoot(r, *foot, 0.05 * p.build.height).map(|(out, _)| r.vel.xz().dot(out));
                let closing = b.at[FEET..].iter().filter_map(hit).fold(0.0, f32::max);
                if closing > NUDGE {
                    b.by = Culprit::Player;
                }
            }
            if reel(p, &mut b, world, movers, t, dt) {
                // Down they go, and whatever was in their hands with them.
                if let Some(it) = p.carrying.take().and_then(|i| items.get_mut(i)) {
                    it.carried = false;
                    it.vel = b.vel[CHEST] * 1.2 + Vec3::Y * 0.6;
                    it.wake();
                }
                p.job = None;
                p.after = None;
                b.still = 0.0;
                Doing::Sprawled(0.0)
            } else if b.still > 0.35 {
                p.body = None;
                p.pos = Vec3::new(b.weight.x, world.height(b.weight.x, b.weight.y), b.weight.y);
                let next = p.after.take().unwrap_or(Doing::Pause(0.0));
                if p.chase.is_some() {
                    chase::resume(p);
                    return;
                }
                p.doing = if p.carrying.is_some() { Doing::Carrying } else { next };
                return;
            } else {
                // Held on to, whatever it takes.
                if let Some(it) = p.carrying.and_then(|i| items.get_mut(i)) {
                    let held = b.at[CHEST] + b.front * 0.2 * p.build.height - Vec3::Y * 0.12 * p.build.height;
                    it.pos = it.pos.lerp(held, 1.0 - (-18.0 * dt).exp());
                }
                Doing::Reeling(t + dt)
            }
        }
        Doing::Sprawled(t) => {
            if t < SHAKEN && t + dt >= SHAKEN {
                push_off(&mut b, movers);
            }
            sprawl(p, &mut b, world, movers, dt);
            let seat = b.at[PELVIS];
            let ridden = movers.iter().any(|r| r.pos.xz().distance(seat.xz()) < 0.75 && seat.y > r.pos.y && r.vel.length() > 0.6);
            // A moment to take stock. Nobody gets down off something that is moving.
            if (b.still > 0.9 && !ridden) || t > if ridden { 9.0 } else { 7.0 } {
                b.still = 0.0;
                stand_clear(p, &b, world, movers);
                Doing::Rising(0.0)
            } else {
                Doing::Sprawled(t + dt)
            }
        }
        Doing::Rising(t) => {
            gather(p, &mut b, world, dt);
            if t > 1.1 {
                // Down on their haunches with their feet under them; the
                // ordinary business of standing up does the rest.
                p.body = None;
                p.crouch = 1.0;
                p.doing = Doing::Pause(-0.6);
                return;
            }
            Doing::Rising(t + dt)
        }
        other => other,
    };
    if !matches!(p.doing, Doing::Rising(_)) {
        let c = b.at[PELVIS];
        p.pos = Vec3::new(c.x, world.height(c.x, c.z), c.z);
    }
    p.body = Some(b);
}

/// Upright, for now. True once it is past saving.
fn reel(p: &Resident, b: &mut Body, world: &World, movers: &mut [&mut Rover], t: f32, dt: f32) -> bool {
    let h = p.build.height;
    let m = mass(&p.build);
    let right = b.front.xz().perp().normalize_or(Vec2::X);
    let room = 0.05 * h;
    let mut held = false;
    // Whatever is among their feet takes them along, and feels it.
    for r in movers.iter_mut() {
        for i in [FEET, FEET + 1] {
            let Some((out, depth)) = underfoot(r, b.at[i], room) else {
                continue;
            };
            let closing = r.vel.xz().dot(out).max(0.0);
            // As much as a planted foot can stand before it slides.
            let grip = 0.4 * m * GRAVITY;
            let f = (9000.0 * depth + 260.0 * closing).min(grip);
            let contact = Vec3::new(b.at[i].x, r.pos.y, b.at[i].z) - flat(out) * room;
            r.shove(contact, -flat(out) * f);
            b.drift += out * f / m * dt;
            let slid = depth.min(closing.max(0.6) * dt + 0.25 * depth);
            b.at[i] += flat(out) * slid;
            b.shoved += slid;
            b.aside = None;
            held |= closing > 0.2;
        }
        // Nor does it go through their legs: whatever part of them is level
        // with the lid stops it, or goes with it.
        let lid = r.pos.y + r.spec.body_offset.y + r.spec.body_half.y;
        for i in [FEET, FEET + 1] {
            let (foot, hip) = (b.at[i], b.at[PELVIS]);
            let up = ((lid - foot.y) / (hip.y - foot.y).max(0.1)).clamp(0.0, 1.0);
            let shin = foot.lerp(hip, up);
            let Some((out, depth)) = underfoot(r, Vec3::new(shin.x, foot.y, shin.z), 0.04 * h) else {
                continue;
            };
            let closing = (r.vel.xz() - b.drift).dot(out).max(0.0);
            // Hit by the hip, all of them goes. Hit by the ankle, it is only
            // the legs that do, and they come down on top of it.
            let square = ((up - 0.38) / 0.4).clamp(0.12, 1.0);
            let f = (7000.0 * depth + 220.0 * closing).min(1600.0) * square;
            r.shove(Vec3::new(shin.x, r.pos.y, shin.z) - flat(out) * depth, -flat(out) * f);
            b.drift += out * f / m * dt;
            b.weight += out * depth * (6.0 * square * dt);
            b.aside = None;
        }
    }
    let sole = 0.055 * h;
    let planned = b.aside.is_some();
    let (ahead, base) = if planned { cross(p, b, world, dt) } else { catch(p, b, world, movers, t, dt) };

    // Now the rest of them, hung between the feet and the weight.
    let old = b.at;
    let (left, other) = (b.at[FEET], b.at[FEET + 1]);
    let mid = (left + other) * 0.5;
    let lean = b.weight - mid.xz();
    let spread = left.xz().distance(other.xz()) * 0.5;
    let drop = (0.09 * h).min(0.35 * spread + 0.22 * lean.length()) + 0.02 * h;
    let hips = Vec3::new(b.weight.x, left.y.min(other.y) + 0.5 * h - drop, b.weight.y) - flat(lean) * 0.22;
    // The back bends against the fall, late and a bit too far.
    let save = (ahead - base).clamp_length_max(0.35 * h);
    let up = (Vec3::Y + flat(lean) * (0.9 / h) - flat(save) * (0.75 / h) - flat(b.drift) * 0.05).normalize_or(Vec3::Y);
    let ease = 1.0 - (-14.0 * dt).exp();
    b.at[PELVIS] = old[PELVIS].lerp(hips, 1.0 - (-30.0 * dt).exp());
    let spine = (old[CHEST] - old[PELVIS]).normalize_or(Vec3::Y).lerp(up, ease).normalize_or(Vec3::Y);
    b.at[CHEST] = b.at[PELVIS] + spine * SPINE * h;
    b.at[HEAD] = b.at[CHEST] + (spine + Vec3::Y).normalize_or(Vec3::Y) * NECK * h;
    // Arms go out, up and round, the wilder the nearer they are to going.
    let wild = ((ahead - base).length() / (0.3 * h)).clamp(if held { 0.4 } else { 0.0 }, 1.0);
    for (n, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let shoulder = b.at[CHEST] + flat(right) * side * 0.11 * h * p.build.bulk;
        let round = t * 11.0 + 2.2 * n as f32;
        let to = if p.carrying.is_some() {
            b.at[CHEST] + (b.front * 0.2 + flat(right) * side * 0.07 - Vec3::Y * 0.12) * h
        } else {
            let easy = flat(right) * side * 0.08 - Vec3::Y * 0.3 + b.front * 0.03;
            let thrown = flat(right) * side * (0.24 + 0.04 * round.cos()) + Vec3::Y * (0.02 + 0.17 * round.sin()) + b.front * (0.05 + 0.12 * round.cos()) - flat(save) * (0.25 / h);
            shoulder + easy.lerp(thrown, wild) * h
        };
        b.at[HANDS + n] = old[HANDS + n].lerp(to, ease);
    }
    for (vel, (now, was)) in b.vel.iter_mut().zip(b.at.iter().zip(&old)) {
        *vel = vel.lerp((*now - *was) / dt, 0.25).clamp_length_max(8.0);
    }
    let settled = !planned && b.swing.is_none() && b.drift.length() < 0.16 && (ahead - base).length() < sole && !held;
    b.still = if settled { b.still + dt } else { 0.0 };
    if planned {
        return false;
    }

    // Tipped out over the lid of it, there is nowhere left to put a foot.
    let scooped = movers.iter().any(|r| underfoot(r, Vec3::new(b.weight.x, left.y, b.weight.y), -0.11).is_some());
    let (left, other) = (left.xz(), other.xz());
    let under = left.distance(b.weight).min(other.distance(b.weight));
    // Nothing under them, or nine steps on and still going.
    scooped || under > GONE * h || (b.steps > 9 && b.drift.length() > 0.5) || b.steps > 16 || left.distance(other) > 0.75 * h
}

/// On purpose: one foot, the weight, and then the other. Where their weight
/// is taking them and what is under it, as for `catch`.
fn cross(p: &Resident, b: &mut Body, world: &World, dt: f32) -> (Vec2, Vec2) {
    let Some(mut a) = b.aside else { return (b.weight, b.weight) };
    let h = p.build.height;
    let right = b.front.xz().perp().normalize_or(Vec2::X);
    let way = a.to - a.from;
    let lasts = 0.34 + 0.34 * way.length();
    a.t += dt;
    let k = (a.t / lasts).min(1.0);
    let ease = |k: f32| k * k * (3.0 - 2.0 * k);
    let was = b.weight;
    b.weight = a.from + way * ease(k);
    b.drift = (b.weight - was) / dt;
    let lead = (way.dot(right) > 0.0) as usize;
    b.steps = 1 + (k > 0.5) as u32;
    for n in 0..2 {
        let side = if n == 0 { -1.0 } else { 1.0 };
        let to = a.to + right * side * 0.085 * h * p.build.bulk;
        // Up off the ground before the weight has gone far, and the other
        // only once this one is down.
        let (off, down) = if n == lead { (0.0, 0.5) } else { (0.5, 1.0) };
        let k = ((k - off) / (down - off)).clamp(0.0, 1.0);
        let at = a.feet[n].lerp(to, ease(k));
        b.at[FEET + n] = Vec3::new(at.x, world.height(at.x, at.y) + (k * std::f32::consts::PI).sin().max(0.0) * 0.06 * h, at.y);
    }
    b.aside = (k < 1.0).then_some(a);
    if b.aside.is_none() {
        b.drift = Vec2::ZERO;
    }
    // Arms a little way out for it.
    (b.weight + b.drift * 0.09, b.weight)
}

/// Save it, if it can be saved: throw a foot out to where the weight is
/// going. Where that is, and what is under them.
fn catch(p: &Resident, b: &mut Body, world: &World, movers: &[&mut Rover], t: f32, dt: f32) -> (Vec2, Vec2) {
    let h = p.build.height;
    let right = b.front.xz().perp().normalize_or(Vec2::X);
    let room = 0.05 * h;
    // The weight tips away from whatever is holding it up.
    let w =(GRAVITY / (MIDDLE * h)).sqrt();
    let ahead = b.weight + b.drift / w;
    let (left, other) = (b.at[FEET].xz(), b.at[FEET + 1].xz());
    let base = match b.swing {
        Some((i, ..)) => b.at[if i == FEET { FEET + 1 } else { FEET }].xz(),
        // On both feet they can lean on whichever is nearer to where it is going.
        None => left + (other - left) * ((ahead - left).dot(other - left) / (other - left).length_squared().max(1e-4)).clamp(0.0, 1.0),
    };
    let sole = 0.055 * h;
    // Press harder on that side and it comes back, as far as a foot is long.
    // A foot lifted at leisure has had the weight taken off it first.
    let shifted = if b.swing.is_some() && b.tidy { 4.0 } else { 1.0 };
    let bearing = base + ((ahead - base) * 1.6).clamp_length_max(sole * shifted);
    b.drift += (b.weight - bearing) * w * w * dt;
    if b.swing.is_none() {
        b.drift *= 1.0 - (1.2 * dt).min(1.0);
    }
    let before = b.weight;
    b.weight += b.drift * dt;
    // A wall in the way holds them up.
    for ob in world.obstacles_near(b.weight.x, b.weight.y) {
        if ob.centre.y + ob.half.y < p.pos.y + 0.6 * h {
            continue;
        }
        let q = ob.to_local(Vec3::new(b.weight.x, ob.centre.y, b.weight.y));
        let clear = Vec2::new(ob.half.x + p.radius() - q.x.abs(), ob.half.z + p.radius() - q.z.abs());
        if clear.min_element() > 0.0 {
            let out = if clear.x < clear.y { Vec3::X * q.x.signum() * clear.x } else { Vec3::Z * q.z.signum() * clear.y };
            b.weight += ob.dir_to_world(out).xz();
            b.drift = ((b.weight - before) / dt * 0.2).clamp_length_max(0.5);
        }
    }

    let stance = 0.085 * h * p.build.bulk;
    match b.swing {
        None => {
            let mid = (left + other) * 0.5;
            let lost = (ahead - base).length() > sole * 1.1;
            let ragged = (other - left).dot(right) < stance || (other - left).length() > 3.2 * stance || (b.weight - mid).length() > 0.06 * h || b.shoved > 0.03 * h;
            // The young get a foot moving sooner.
            let quick = if p.young { 0.05 } else { 0.1 };
            // A few steps to sort their feet out, and they will do as they are.
            if t > quick && (lost || (ragged && b.steps < 7 && b.drift.length() < 0.3)) {
                b.tidy = !lost;
                // The foot on the side it is going to, or the one left furthest behind.
                let across = (ahead - mid).dot(right);
                let second = if across.abs() > 0.05 * h { across > 0.0 } else { other.distance(ahead) > left.distance(ahead) };
                let i = FEET + second as usize;
                b.swing = Some((i, b.at[i].xz(), 0.0));
                b.steps += 1;
                b.shoved = 0.0;
            }
        }
        Some((i, from, since)) => {
            let side = if i == FEET { -1.0 } else { 1.0 };
            let rush = (b.drift.length() / 2.0).min(1.0);
            let takes = 0.3 - 0.1 * rush;
            // Down where the weight will be by then, a little past it, and out to its own side.
            let then = ahead + b.drift * (takes - since).max(0.0) * 0.5;
            let mut to = then + (then - base).normalize_or_zero() * 0.02 * h + right * side * stance * 1.1;
            to = base + (to - base).clamp_length_max(LUNGE * h);
            if b.tidy {
                to = base + right * side * stance * 2.0;
            }
            // Never across the leg that is holding them up.
            let over = (to - base).dot(right) * side;
            if over < stance {
                to += right * side * (stance - over);
            }
            let k = ((since + dt) / takes).min(1.0);
            let mut at = from.lerp(to, k * k * (3.0 - 2.0 * k));
            let on_ground = |at: Vec2| Vec3::new(at.x, world.height(at.x, at.y), at.y);
            // Caught on the machine: it goes down short.
            let mut caught = false;
            for r in movers.iter() {
                if let Some((out, depth)) = underfoot(r, on_ground(at), room) {
                    at += out * depth;
                    caught = true;
                }
            }
            let foot = on_ground(at);
            if k >= 1.0 || (caught && k > 0.6) {
                b.at[i] = foot;
                b.swing = None;
            } else {
                b.at[i] = foot + Vec3::Y * (k * std::f32::consts::PI).sin() * (0.05 + 0.05 * rush) * h;
                b.swing = Some((i, from, since + dt));
            }
        }
    }
    (ahead, base)
}

/// Carried off on a machine that is still going, they have had enough of the
/// ride: a shove off the nearer side of it, and down.
fn push_off(b: &mut Body, movers: &mut [&mut Rover]) {
    let seat = b.at[PELVIS];
    for r in movers.iter_mut().filter(|r| r.pos.xz().distance(seat.xz()) < 0.75 && seat.y > r.pos.y && r.vel.length() > 0.6) {
        let side = (r.rot * Vec3::X).with_y(0.0).normalize_or(Vec3::X);
        let side = if (seat - r.pos).dot(side) < 0.0 { -side } else { side };
        for v in &mut b.vel {
            *v += side * 2.4 + Vec3::Y * 1.6;
        }
        r.vel -= side * 0.6;
    }
}

/// Off their feet: seven weights on strings, some of which are trying.
fn sprawl(p: &mut Resident, b: &mut Body, world: &World, movers: &mut [&mut Rover], dt: f32) {
    let h = p.build.height;
    let m = mass(&p.build);
    let grounded = b.still > 0.0;
    let up = (b.at[CHEST] - b.at[PELVIS]).normalize_or(Vec3::Y);
    let right = b.front.cross(up).normalize_or(Vec3::X);
    let mut push = [Vec3::NEG_Y * GRAVITY; 7];
    // The back tries to come up, harder once there is something to sit on.
    let sit = if grounded { 34.0 } else { 9.0 };
    let want = (Vec3::Y + b.front * 0.12).normalize();
    let muscle = ((want - up * want.dot(up)) * sit - (b.vel[CHEST] - b.vel[PELVIS]) * 3.2).clamp_length_max(40.0);
    // Every pull is a pull against some other part of them: nobody lifts
    // themselves by their own collar.
    let mut pull = |i: usize, on: usize, how: Vec3| {
        push[i] += how;
        push[on] -= how * SHARE[i] / SHARE[on];
    };
    pull(CHEST, PELVIS, muscle);
    pull(HEAD, PELVIS, muscle * 1.1);
    // Hands go out for whatever is coming up at them.
    let fall = Vec3::new(b.vel[CHEST].x, 0.0, b.vel[CHEST].z).clamp_length_max(1.5);
    for (n, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let i = HANDS + n;
        let shoulder = b.at[CHEST] + right * side * 0.11 * h;
        // Sat still they prop themselves up, a hand out behind to each side.
        let lean = right * side * 0.12 * h + if grounded { b.front * -0.1 * h } else { fall * 0.16 * h + b.front * 0.05 * h };
        let to = shoulder + lean - Vec3::Y * 0.3 * h;
        pull(i, CHEST, (to - b.at[i]) * 90.0 - (b.vel[i] - b.vel[CHEST]) * 12.0 + Vec3::Y * GRAVITY);
        // Legs loose, knees a bit bent, out in front of the hips.
        let f = FEET + n;
        let ahead = (b.front - up * 0.6).normalize_or(b.front);
        let to = b.at[PELVIS] + right * side * 0.12 * h + ahead * 0.42 * h;
        pull(f, PELVIS, (to - b.at[f]) * if grounded { 22.0 } else { 14.0 } - (b.vel[f] - b.vel[PELVIS]) * 4.0);
    }
    // Nor do they turn themselves round against thin air.
    let middle: Vec3 = (0..7).map(|i| b.at[i] * SHARE[i]).sum();
    let (mut twist, mut spread) = (0.0, 1e-4);
    for i in 0..7 {
        let arm = (b.at[i] - middle).with_y(0.0);
        twist += SHARE[i] * arm.cross(push[i]).y;
        spread += SHARE[i] * arm.length_squared();
    }
    for i in 0..7 {
        push[i] -= Vec3::Y.cross((b.at[i] - middle).with_y(0.0)) * (twist / spread);
    }
    let mut seat = None;
    let mut touching = false;
    let mut felt = [Vec3::ZERO; 7];
    // A machine underneath takes what lands on it.
    for (which, r) in movers.iter_mut().enumerate().filter(|(_, r)| r.pos.distance(b.at[PELVIS]) < 1.3 * h + 1.0) {
        // Each touch sees what the ones before it have already done, or hips
        // wedged between two rails would be stopped twice over, and buzz.
        let centre = r.centre_of_mass();
        let (mut vel, mut ang) = (r.point_vel(centre), r.ang);
        for solid in hull(r) {
            // Sat on it, bouncing or not.
            if solid.hit(b.at[PELVIS], SIZE[PELVIS] * h + 0.05, b.at[PELVIS]).is_some() {
                touching = true;
                seat = Some(which);
            }
            for i in 0..7 {
                // The rack's rails keep parcels in. A seat is wider than the
                // gap between them: it goes over the top, and can slide off.
                if solid.rail.is_some() && i < HANDS {
                    continue;
                }
                let size = SIZE[i] * h;
                let Some((n, depth)) = solid.hit(b.at[i], size, b.at[PELVIS]) else {
                    continue;
                };
                let mi = m * SHARE[i];
                let v = b.vel[i] + felt[i] - vel - ang.cross(b.at[i] - centre);
                let vn = v.dot(n);
                // What the two of them have to lose between them. Rubbing any
                // harder than that throws them about instead of slowing them.
                let heft = r.heft(b.at[i] - n * size);
                let both = mi * heft / (mi + heft);
                let load = (mi * 900.0 * depth.min(0.12) - (26.0 * mi).min(0.15 * both / dt) * vn).clamp(0.0, mi * GRAVITY * 6.0);
                let slip = v - n * vn;
                let drag = slip.normalize_or_zero() * (0.7 * load).min(both * slip.length() * 0.15 / dt);
                let f = n * load - drag;
                push[i] += f / mi;
                felt[i] += f / mi * dt;
                vel -= f / r.spec.mass * dt;
                ang -= r.turned_by((b.at[i] - n * size - centre).cross(f)) * dt;
                // All of it, or the pair of them would be winding each other up.
                r.shove(b.at[i] - n * size, -f);
            }
        }
    }
    // Worked out from close by, where the numbers are finer.
    let near = b.at[PELVIS].round();
    let was: [Vec3; 7] = std::array::from_fn(|i| b.at[i] - near + b.over[i]);
    let mut at = was;
    for i in 0..7 {
        b.vel[i] = (b.vel[i] + push[i] * dt).clamp_length_max(14.0);
        at[i] += b.vel[i] * dt;
    }
    // Bones do not stretch.
    let tie = |at: &mut [Vec3; 7], i: usize, j: usize, least: f32, most: f32| {
        let d = at[j] - at[i];
        let len = d.length().max(1e-4);
        let off = d / len * (len - len.clamp(least * h, most * h));
        let (wi, wj) = (1.0 / SHARE[i], 1.0 / SHARE[j]);
        at[i] += off * wi / (wi + wj);
        at[j] -= off * wj / (wi + wj);
    };
    for _ in 0..4 {
        tie(&mut at, PELVIS, CHEST, SPINE, SPINE);
        tie(&mut at, CHEST, HEAD, NECK, NECK);
        tie(&mut at, PELVIS, HEAD, 0.42, 1.0);
        for n in 0..2 {
            tie(&mut at, CHEST, HANDS + n, 0.12, 0.36);
            tie(&mut at, PELVIS, FEET + n, 0.24, 0.5);
            tie(&mut at, CHEST, FEET + n, 0.42, 1.0);
        }
        tie(&mut at, FEET, FEET + 1, 0.12, 0.6);
    }
    for i in 0..7 {
        b.vel[i] = (at[i] - was[i]) / dt;
        b.at[i] = near + at[i];
        b.over[i] = at[i] - (b.at[i] - near);
    }
    // The ground, and anything standing on it.
    for i in 0..7 {
        let size = SIZE[i] * h;
        let at = b.at[i];
        let depth = world.height(at.x, at.z) + size - at.y;
        if depth > 0.0 {
            let n = world.normal(at.x, at.z);
            b.at[i].y += depth;
            let vn = b.vel[i].dot(n);
            let slip = b.vel[i] - n * vn;
            let grip = world.ground(at.x, at.z).surface.grip().min(0.9) * if i >= HANDS { 0.4 } else { 0.8 };
            // A hard landing scrubs off more than lying there does.
            let scrub = grip * ((-vn).max(0.0) * 0.6 + 2.2 * GRAVITY * dt);
            let pace = slip.length();
            b.vel[i] = if pace > scrub { slip * (1.0 - scrub / pace) } else { Vec3::ZERO } + n * vn.max(-0.12 * vn);
        }
        // Sat is sat, whether or not this instant has weight on it.
        touching |= i == PELVIS && depth > -0.03;
        for ob in world.obstacles_near(at.x, at.z) {
            let q = ob.to_local(b.at[i]);
            let clear = ob.half + Vec3::splat(size) - q.abs();
            if clear.min_element() <= 0.0 {
                continue;
            }
            let axis = clear.min_position();
            let mut n = Vec3::ZERO;
            n[axis] = q[axis].signum();
            let n = ob.dir_to_world(n);
            b.at[i] += n * clear[axis].min(0.05);
            let vn = b.vel[i].dot(n);
            b.vel[i] -= n * vn.min(0.0) + (b.vel[i] - n * vn) * (3.0 * dt);
            touching |= i == PELVIS && n.y > 0.5;
        }
    }
    // Landed, the fight goes out of it: they stop rocking and sit there.
    if touching && let Doing::Sprawled(t) = p.doing {
        let calm = 1.0 - (-(0.6 + 2.5 * t).min(6.0) * dt).exp();
        // Sat on a machine they go where it goes, round and round if need
        // be, and it has the hauling of them.
        if let Some(r) = seat.and_then(|which| movers.get_mut(which)) {
            // Getting off it, they are not holding on.
            let calm = if t >= SHAKEN && r.vel.length() > 0.6 { 0.0 } else { calm };
            let centre = r.centre_of_mass();
            let (mut vel, mut ang) = (r.point_vel(centre), r.ang);
            for i in 0..7 {
                let hold = Vec3::new(b.at[i].x, b.at[PELVIS].y, b.at[i].z);
                // They weigh more than it does. An arm's length out they
                // could stop it and throw it back harder than it came, so
                // each takes no more than a share of what is between them,
                // after what the others have already done.
                let (mi, heft) = (m * SHARE[i], r.heft(hold));
                let change = (vel + ang.cross(hold - centre) - b.vel[i]) * calm.min(0.15 * heft / (mi + heft));
                b.vel[i] += change;
                let f = -change * (mi / dt);
                vel += f / r.spec.mass * dt;
                ang += r.turned_by((hold - centre).cross(f)) * dt;
                r.shove(hold, f);
            }
        } else {
            for v in &mut b.vel {
                *v *= 1.0 - calm;
            }
        }
    }
    let on = seat.and_then(|which| movers.get(which)).map_or(Vec3::ZERO, |r| {
        b.front = Quat::from_rotation_y(r.ang.y * dt) * b.front;
        r.point_vel(b.at[PELVIS])
    });
    // The chest keeps facing the way it did as the back turns under it.
    let up = (b.at[CHEST] - b.at[PELVIS]).normalize_or(up);
    b.front = (b.front - up * b.front.dot(up)).normalize_or(up.cross(right));
    // Which way they would be facing if they sat up.
    let legs = (b.at[FEET] + b.at[FEET + 1]) * 0.5 - b.at[PELVIS];
    let facing = b.front.xz() + legs.xz() * (0.5 / h) - up.xz() * b.front.y.signum() * (1.0 - up.y.abs()) * 0.5;
    p.turn(heading_to(facing.normalize_or(dir(p.heading))), dt);
    // Sat, or lying there, and not going anywhere.
    let quiet = touching && (b.vel[PELVIS] - on).length() < 0.35 && (b.vel[CHEST] - on).length() < 0.6;
    b.still = if quiet { b.still + dt } else { (b.still - 3.0 * dt).max(0.0) };
}

/// Off whoever they came down on top of. While they are still on their feet
/// it only leans on them.
pub(super) fn roll(p: &mut Resident, world: &World, by: Vec2) {
    match (&mut p.body, p.doing) {
        (Some(b), Doing::Reeling(_)) if b.aside.is_none() => b.drift += by,
        (Some(b), Doing::Sprawled(_)) => {
            for at in &mut b.at {
                *at += flat(by);
            }
            p.pos += flat(by);
        }
        // The rest of them comes after their feet.
        (Some(_), Doing::Rising(_)) => drop(p.shift(world, by)),
        _ => {}
    }
}

/// Pick somewhere to get up: here, or beside whatever they are lying on.
fn stand_clear(p: &mut Resident, b: &Body, world: &World, movers: &[&mut Rover]) {
    let room = p.radius() + 0.12;
    let mut at = b.at[PELVIS].xz();
    let legs = ((b.at[FEET] + b.at[FEET + 1]) * 0.5).xz() - at;
    for r in movers {
        let clear_of = |at: Vec2| underfoot(r, Vec3::new(at.x, r.pos.y - 0.2, at.y), room);
        if clear_of(at).is_none() {
            continue;
        }
        // Off the side their feet are already over.
        at += legs * 0.6;
        if let Some((out, depth)) = clear_of(at) {
            at += out * depth;
        }
    }
    p.pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
    p.shift(world, Vec2::ZERO);
}

/// Feet under them, hands on the ground, and up onto their haunches.
fn gather(p: &Resident, b: &mut Body, world: &World, dt: f32) {
    let h = p.build.height;
    let front = p.forward();
    let right = flat(dir(p.heading).perp());
    let down = |at: Vec3| Vec3::new(at.x, world.height(at.x, at.z), at.z);
    let hips = p.pos + Vec3::Y * 0.3 * h - front * 0.05 * h;
    let up = (Vec3::Y + front * 0.95).normalize();
    let chest = hips + up * SPINE * h;
    let mut to = [hips, chest, chest + (up + Vec3::Y * 0.8).normalize() * NECK * h, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO];
    for (n, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        to[HANDS + n] = down(p.pos + (front * 0.24 + right * side * 0.13) * h) + Vec3::Y * 0.02 * h;
        to[FEET + n] = down(p.pos + right * side * 0.085 * h * p.build.bulk);
    }
    // Feet come in first; the weight follows once there is something to put it on.
    for (i, to) in to.into_iter().enumerate() {
        let rate = if i >= FEET { 7.0 } else if i >= HANDS { 6.0 } else { 4.2 };
        b.at[i] = b.at[i].lerp(to, 1.0 - (-rate * dt).exp());
        b.vel[i] = Vec3::ZERO;
    }
    let up = (b.at[CHEST] - b.at[PELVIS]).normalize_or(Vec3::Y);
    let turned = b.front.lerp((front - Vec3::Y * 0.7).normalize(), 1.0 - (-6.0 * dt).exp());
    b.front = (turned - up * turned.dot(up)).normalize_or(front);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn making_room_includes_settling_after_the_last_step() {
        let game = crate::test_island::new_game();
        let mut p = game.people[crate::island::MARO].clone();
        p.doing = Doing::Walking;
        p.pos = game.rover.pos;
        let from = p.pos + Vec3::Z;
        let across = p.forward().xz().perp() * 0.2;
        sidestep(&mut p, &game.world, across, from);
        for _ in 0..60 {
            step(&mut p, &game.world, &mut [], &mut [], 1.0 / 120.0);
        }
        assert!(p.body.as_ref().unwrap().aside.is_none());
        assert!(p.stepping_aside(), "{:?} {:?}", p.doing, p.body);
        p.body.as_mut().unwrap().by = Culprit::Player;
        assert!(!p.stepping_aside());
    }
}
