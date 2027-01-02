// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Getting a lift. Anybody with a long walk ahead of them, whatever it is for,
//! would sooner sit on the back of a trailer that has room. They wave to one
//! that comes by, and if it stops near them they climb on, facing backwards
//! with their legs over the tail.
//!
//! A picker can also accept a lift on an empty rover bed. Both vehicles
//! carry the riders' weight. They get down where it stops, if near enough, or
//! if it has been standing a while, and walk the rest.
//!
//! All that keeps them on is their hands on the rails. What the trailer does
//! under them is felt as a pull; more of it than they can hold and off they
//! come, at whatever speed it was going (`balance`).

use super::balance::{Body, Culprit, mass};
use super::*;
use crate::arm::Arm;
use crate::cargo::ItemKind;
use crate::trailer::{self, Trailer};

/// A walk this long is worth being spared, m along the way there.
pub const WORTH: f32 = 45.0;
/// They come over to one that has stopped this near, and wave to one that is
/// coming from this far, m.
const COMES: f32 = 9.0;
pub(crate) const HAILS: f32 = 26.0;
/// Near enough to walk the rest, m.
pub const NEAR: f32 = 24.0;
/// Seconds of standing before they get down where they wanted to be, and
/// anywhere else.
const THERE: f32 = 0.5;
const TIRED: f32 = 10.0;
/// They could not walk to a view, and will sit out a look at the map or a wrong turning.
const PATIENT: f32 = 75.0;
/// Going no faster than this it has stopped, m/s: its bar draws it up a little
/// as it stands.
const STANDS: f32 = 0.5;
/// Seconds of climbing on, and of getting off.
const CLIMBS: f32 = 0.8;
/// Down again, they walk for this long before they look for another, island seconds.
pub(super) const LATER: f64 = 2400.0;
/// And for this long if it went off without them.
const MISSED: f64 = 300.0;
/// What two hands on a rail will hold against, m/s², and how much more than
/// that they stand before they lose it, m/s.
const HOLDS: f32 = 7.6;
const LOSES: f32 = 1.5;
/// Set down this much nearer than they got on, it was a good turn, m.
const FAVOUR: f32 = 20.0;
/// Seconds from one time they point the way to the next, and how long for.
const POINTS: f32 = 7.0;
const POINTING: f32 = 2.4;
/// Two children fit side by side. Nobody fits beside a grown-up.
const SEATS: usize = 2;

/// Somebody's place on the trailer or the rover's own bed.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Ride {
    #[serde(default)]
    rack: bool,
    seat: usize,
    /// Where they are going, how far off that was when they got on, and how
    /// far off it is.
    pub to: Vec2,
    from: f32,
    left: f32,
    /// Seconds since they put a foot on it, and seconds of getting down.
    t: f32,
    down: Option<f32>,
    /// Seconds it has been standing.
    still: f32,
    /// What they were doing, and go back to.
    was: Doing,
    /// Where all of them was as they started to climb on or down, on the island.
    set_out: [Vec3; 7],
    /// How fast their seat was going, what they feel of its changes, and how
    /// far that has bent them over, in heights.
    vel: Vec3,
    felt: Vec3,
    sway: Vec3,
    swing: Vec3,
    /// How much of their hold has gone, m/s.
    slip: f32,
    /// Seconds to the next time they point: the last of them are the pointing.
    points: f32,
    /// Raised hand asking the driver to stop, from lap to overhead.
    #[serde(default)]
    stop_hand: f32,
}

impl Ride {
    pub fn drop_off_distance(&self) -> f32 {
        if self.rack { crate::berries::PARK_BY_PATCH } else { NEAR }
    }

    fn signal_stop(&mut self, dt: f32) {
        let signal = self.seated() && self.left < self.drop_off_distance();
        self.stop_hand = (self.stop_hand + dt * if signal { 5.0 } else { -3.5 }).clamp(0.0, 1.0);
    }

    pub fn stop_hand(&self) -> f32 {
        self.stop_hand * self.stop_hand * (3.0 - 2.0 * self.stop_hand)
    }

    pub fn seated(&self) -> bool {
        self.t >= CLIMBS && self.down.is_none()
    }

    /// 0 sat there easily .. 1 about to come off.
    pub fn strain(&self) -> f32 {
        (self.slip / LOSES).clamp(0.0, 1.0)
    }

    /// Whether they have an arm out to show the way.
    pub fn pointing(&self) -> bool {
        self.down.is_none() && self.points < POINTING && self.strain() < 0.25
            && (!self.rack || self.seated() && self.left >= self.drop_off_distance() && self.stop_hand == 0.0)
    }

    /// How much of the rider's pose and weight is on the flatbed.
    pub fn flatbed_pose(&self) -> Option<f32> {
        self.rack.then(|| {
            let on = self.down.map_or(self.t / CLIMBS, |d| 1.0 - d / CLIMBS).clamp(0.0, 1.0);
            on * on * (3.0 - 2.0 * on)
        })
    }

    /// The hand leaving Chompy, and how far it has opened into the gesture.
    pub fn flatbed_gesture(&self, front: Vec3, hips: Vec3) -> Option<(usize, f32)> {
        if !self.rack || !self.seated() {
            return None;
        }
        if self.stop_hand > 0.0 {
            return Some((0, self.stop_hand()));
        }
        let right = front.cross(Vec3::Y);
        let hand = usize::from((self.to - hips.xz()).dot(right.xz()) > 0.0);
        let up = self.pointing().then(|| (self.points / 0.35).min((POINTING - self.points) / 0.35).clamp(0.0, 1.0))?;
        Some((hand, up * up * (3.0 - 2.0 * up)))
    }

    pub fn pace(&self) -> f32 {
        self.vel.length()
    }
}

/// Which places are taken, or spoken for by somebody on the way over, and
/// whether by a child.
pub(super) fn taken(people: &[Resident]) -> Vec<(usize, bool)> {
    people.iter().filter_map(|p| p.ride.map(|r| (r.seat, p.young))).collect()
}

/// Somewhere to sit for this one.
fn place(p: &Resident, taken: &[(usize, bool)]) -> Option<usize> {
    if !p.young {
        return taken.is_empty().then_some(0);
    }
    (0..SEATS).find(|seat| taken.iter().all(|&(s, young)| young && s != *seat))
}

/// Nothing lies where they would sit.
fn clear(t: &Trailer, items: &[Item]) -> bool {
    items.iter().all(|it| it.carried || it.pos.distance_squared(t.body.pos) > 1.0 || !t.holds(it.pos))
}

/// How far they have still to walk, m.
pub(super) fn walk_left(p: &Resident) -> f32 {
    let mut at = p.at();
    p.path.iter().map(|&next| next.distance(std::mem::replace(&mut at, next))).sum()
}

/// On their way somewhere on their own two feet, with nothing more pressing.
pub(super) fn afoot(p: &Resident) -> bool {
    p.body.is_none()
        && p.talk.is_none()
        && match p.doing {
            Doing::Walking => p.chase.is_none() && !p.called_out,
            Doing::Carrying => p.carrying.is_some(),
            _ => false,
        }
}

impl Resident {
    /// Their place on the trailer, from when they go over to it.
    pub fn lift(&self) -> Option<&Ride> {
        self.ride.as_ref()
    }

    /// However lately they got down, they would be glad of a lift now.
    pub(crate) fn would_ride(&mut self) {
        self.walks_until = 0.0;
    }

    /// They have something to stay for, and want no lift before `until`.
    pub(crate) fn would_stay(&mut self, until: f64) {
        self.walks_until = self.walks_until.max(until);
    }
}

/// Behind the tail, where they get on and off.
fn behind(b: &Rover, p: &Resident) -> Vec2 {
    let back = -b.forward().xz().normalize_or(Vec2::NEG_Y);
    b.pos.xz() + back * (b.spec.tail() + p.radius() + 0.3)
}

fn foothold(p: &Resident, world: &World, at: Vec2) -> bool {
    p.can_stand(world, at) && world.dry(at.x, at.y)
}

/// Standing, on its wheels, and on the back of a rover.
fn waits(body: &Rover, rover: &Rover) -> bool {
    body.vel.length() < STANDS && rover.vel.length() < STANDS && body.up().y > 0.85 && !body.swimming()
}

/// Whether they would like a lift from this. If it has stopped for them they
/// set off to get on, and that is true.
pub(super) fn look_out(p: &mut Resident, taken: &mut Vec<(usize, bool)>, a: &Around, dt: f32) -> bool {
    let Some(t) = a.trailer.as_deref().filter(|t| t.hitched) else { return false };
    let gap = t.body.pos.distance(p.pos);
    if gap > HAILS || a.clock < p.walks_until || !afoot(p) || !p.noticed() || p.news.rover() == Some(false) || walk_left(p) < WORTH {
        return false;
    }
    let Some(seat) = place(p, taken).filter(|_| clear(t, a.items)) else { return false };
    // It might be going their way.
    p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
    if p.carrying.is_none() {
        p.beckon -= dt;
        if p.beckon <= 0.0 {
            (p.beckon, p.wave) = (4.0, 1.6);
        }
    }
    let there = behind(&t.body, p);
    if gap > COMES || !waits(&t.body, a.rover) || !foothold(p, a.world, there) {
        return false;
    }
    let to = p.path.last().copied().unwrap_or(p.door);
    taken.push((seat, p.young));
    board(p, a.world, there, to, seat, false);
    true
}

pub(crate) fn can_board(p: &Resident, world: &World, rover: &Rover) -> bool {
    afoot(p) && p.pos.distance(rover.pos) < COMES && foothold(p, world, behind(rover, p))
}

pub(crate) fn on_rack(p: &Resident) -> bool {
    p.ride.is_some_and(|r| r.rack)
}

pub(crate) fn board_rack(p: &mut Resident, world: &World, rover: &Rover, to: Vec2) {
    let tail = behind(rover, p);
    board(p, world, tail, to, 0, true);
    // Approach along the nearer flank if they were facing the nose.
    let ahead = rover.forward().xz().normalize_or(Vec2::NEG_Y);
    let side = ahead.perp();
    let from = p.at() - rover.pos.xz();
    if from.dot(ahead) > 0.0 && p.path.len() == 1 {
        let across = (rover.spec.body_half.x + p.radius() + 0.25) * if from.dot(side) < 0.0 { -1.0 } else { 1.0 };
        let front = rover.pos.xz() + ahead * from.dot(ahead).min(1.0) + side * across;
        let back = tail + side * across;
        if way::clear(world, p.at(), front, p.radius()) && way::clear(world, front, back, p.radius()) && way::clear(world, back, tail, p.radius()) {
            p.path = vec![front, back, tail];
        }
    }
}

fn board(p: &mut Resident, world: &World, there: Vec2, to: Vec2, seat: usize, rack: bool) {
    let far = to.distance(p.at());
    p.ride = Some(Ride {
        seat,
        rack,
        to,
        from: far,
        left: far,
        t: 0.0,
        down: None,
        still: 0.0,
        was: p.doing,
        set_out: [Vec3::ZERO; 7],
        vel: Vec3::ZERO,
        felt: Vec3::ZERO,
        sway: Vec3::ZERO,
        swing: Vec3::ZERO,
        slip: 0.0,
        stop_hand: 0.0,
        points: POINTING + 1.0,
    });
    p.wave = 0.0;
    p.path = path(world, p.at(), there, p.radius());
    p.doing = Doing::Boarding;
}

/// Back to what they were doing, on their own feet.
fn walk_on(p: &mut Resident, clock: f64) {
    p.walks_until = clock + LATER;
    p.body = None;
    p.path.clear();
    p.target = None;
    p.stuck = 0.0;
    let was = p.ride.take().map_or(Doing::Walking, |r| r.was);
    if p.chase.is_some() {
        chase::resume(p);
    } else {
        p.doing = if p.carrying.is_some() { was } else { Doing::Walking };
    }
}

/// One step of getting on, sitting there or getting off.
pub(super) fn step(p: &mut Resident, a: &mut Around, dt: f32) {
    let Some(r) = p.ride else { return };
    let (b, attached) = if r.rack {
        (&*a.rover, a.rover.spec.has_bed())
    } else if let Some(t) = a.trailer.as_deref() {
        (&t.body, t.hitched)
    } else {
        return walk_on(p, a.clock);
    };
    p.reach = None;
    if p.doing == Doing::Boarding {
        come_over(p, r, b, attached, a, dt);
    } else if b.pos.distance(p.pos) > 3.0 {
        // Taken from under them: they are where it left them.
        walk_on(p, a.clock);
    } else if !sit(p, r, b, attached, a, dt) {
        come_off(p, r, b, a.arm, a.items, a.clock);
        return;
    }
    if r.rack {
        if let Some(it) = p.carrying.and_then(|i| a.items.get_mut(i)) {
            let on = p.ride.and_then(|r| r.flatbed_pose()).unwrap_or(0.0);
            if on == 0.0 {
                load::along(p, it, dt);
            } else {
                let (at, rot) = load::rides(p, it);
                let basket = b.pos + b.rot * basket_on_bed(b, it.half);
                it.pos = at.lerp(basket, on);
                it.rot = rot.slerp(b.rot, on);
                it.vel = b.point_vel(it.pos);
            }
        }
    } else {
        carry_along(p, a.items, dt);
    }
}

/// Approach the tail and turn to face the way they will sit.
fn come_over(p: &mut Resident, mut r: Ride, b: &Rover, attached: bool, a: &Around, dt: f32) {
    let there = behind(b, p);
    p.gaze = Some(b.pos);
    if !attached || !waits(b, a.rover) || p.stuck > 4.0 || b.pos.distance(p.pos) > COMES + 4.0 {
        // It was not stopping for them after all.
        walk_on(p, a.clock);
        (p.shrug, p.walks_until) = (1.9, a.clock + MISSED);
        return;
    }
    if p.path.last().is_none_or(|end| end.distance(there) > 0.4) {
        p.path = path(a.world, p.at(), there, p.radius());
    }
    let last = p.path.len() < 2;
    let next = p.path.first().copied().unwrap_or(there);
    if !p.walk(a.world, next, if last { 0.15 } else { p.corner(a.world) }, dt) {
        return;
    }
    let facing = if r.rack { b.forward() } else { -b.forward() };
    if !last {
        p.path.remove(0);
    } else if p.turn(heading_to(facing.xz()), dt).abs() < 0.2 {
        p.speed = 0.0;
        p.path.clear();
        r.set_out = balance::stood(p, a.world);
        r.vel = b.vel;
        p.ride = Some(r);
        p.doing = Doing::Riding;
    }
}

/// On it. False once they have lost their hold.
fn sit(p: &mut Resident, mut r: Ride, b: &Rover, attached: bool, a: &Around, dt: f32) -> bool {
    if p.carrying.is_none() && p.chase.is_none() {
        // What they set out for may have changed on the way.
        r.to = match p.wanted() {
            Target::Home => p.door,
            Target::Spot(s) => s.at,
        };
    }
    r.t += dt;
    r.left = r.to.distance(b.pos.xz());
    r.still = if b.vel.length() < STANDS { r.still + dt } else { 0.0 };
    feel(p, &mut r, b, dt);
    let settled = r.t > CLIMBS && r.down.is_none();
    if settled && (r.slip > LOSES || b.up().y < 0.5) {
        return false;
    }
    let outing = matches!(p.wanted(), Target::Spot(s) if s.act == Act::View);
    let stood_long = r.still > if outing || r.rack { PATIENT } else { TIRED } || a.bogged > 2.0 || !attached;
    let gets_down = r.still > THERE && (r.left < r.drop_off_distance() || stood_long);
    if settled && gets_down && foothold(p, a.world, behind(b, p)) {
        r.down = Some(0.0);
        r.set_out = p.body.as_ref().map_or(r.set_out, Body::all);
    }
    if r.rack && p.carrying.is_some() {
        r.signal_stop(dt);
    }
    r.points -= dt;
    if r.points <= 0.0 {
        // With the way behind them they are more pressing about it.
        r.points = if r.left > r.from + 15.0 { POINTS * 0.6 } else { POINTS };
    }
    let sat = ride_pose(p, &r, b, a.arm).map(|v| b.pos + b.rot * v);
    let vel = b.point_vel(sat[0]);
    let (to, k) = match r.down {
        Some(d) if d > CLIMBS => {
            // Down, and off with whatever it is.
            stand_behind(p, b, a.world);
            if r.left < r.from - FAVOUR {
                thanks::say(p);
            }
            walk_on(p, a.clock);
            return true;
        }
        Some(d) => {
            r.down = Some(d + dt);
            stand_behind(p, b, a.world);
            (balance::stood(p, a.world), d / CLIMBS)
        }
        None => (sat, (r.t / CLIMBS).min(1.0)),
    };
    let k = k * k * (3.0 - 2.0 * k);
    let hop = Vec3::Y * ((k * std::f32::consts::PI).sin().max(0.0) * 0.05 * p.build.height);
    let at: [Vec3; 7] = std::array::from_fn(|i| r.set_out[i].lerp(to[i], k) + hop);
    let front = if r.rack {
        let turn = r.down.map_or(0.0, |_| 1.0 - r.flatbed_pose().unwrap_or(0.0));
        b.rot * (Quat::from_rotation_y(std::f32::consts::PI * turn) * Vec3::NEG_Z)
    } else {
        b.rot * (Vec3::Z + Vec3::Y * 0.08).normalize()
    };
    p.body = Some(Body::posed(at, vel, front, Culprit::Nobody));
    p.pos = Vec3::new(at[0].x, a.world.height(at[0].x, at[0].z), at[0].z);
    p.heading = heading_to(front.xz());
    p.speed = 0.0;
    p.gaze = if r.strain() > 0.3 {
        Some(a.rover.pos)
    } else if r.pointing() {
        Some(Vec3::new(r.to.x, p.pos.y + p.build.height, r.to.y))
    } else {
        None
    };
    p.ride = Some(r);
    true
}

fn stand_behind(p: &mut Resident, b: &Rover, world: &World) {
    let foot = behind(b, p);
    p.pos = Vec3::new(foot.x, world.height(foot.x, foot.y), foot.y);
    p.heading = heading_to(-b.forward().xz());
}

/// What they have in their arms stays there.
fn carry_along(p: &Resident, items: &mut [Item], dt: f32) {
    let Some(it) = p.carrying.and_then(|i| items.get_mut(i)) else { return };
    let (to, vel) = match &p.body {
        Some(b) => (b.chest() + (b.front * 0.2 - Vec3::Y * 0.12) * p.build.height, b.pace()),
        None => (p.hands(), Vec3::ZERO),
    };
    let ease = 1.0 - (-18.0 * dt).exp();
    it.pos = (it.pos + vel * dt).lerp(to, ease);
    it.rot = it.rot.slerp(load::hugged(p.heading, it), ease);
}

/// How fast somebody's seat is going, what they feel of its changes, and how
/// far that has bent them over, in heights.
#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Pull {
    pub vel: Vec3,
    pub felt: Vec3,
    pub sway: Vec3,
    pub swing: Vec3,
}

impl Pull {
    /// Their seat is going like this now. What they have to hold on against, in
    /// its own frame, m/s².
    pub(super) fn feel(&mut self, vel: Vec3, rot: Quat, dt: f32) -> Vec3 {
        // The seat shakes. What pulls at them is what is left of that.
        let pull = ((self.vel - vel) / dt).clamp_length_max(80.0);
        self.vel = vel;
        self.felt = self.felt.lerp(pull, 1.0 - (-14.0 * dt).exp());
        // That and their own weight, on a slope or on the level.
        let all = rot.inverse() * (self.felt - Vec3::Y * crate::rover::GRAVITY);
        // Bent over by it, and springing back a bit too far.
        let to = Vec3::new(all.x, 0.0, all.z).clamp_length_max(12.0) * 0.016;
        self.swing += ((to - self.sway) * 70.0 - self.swing * 9.0) * dt;
        self.sway += self.swing * dt;
        all
    }
}

/// What the trailer does to somebody holding on to it.
fn feel(p: &Resident, r: &mut Ride, b: &Rover, dt: f32) {
    let hips = if r.rack { flatbed_body(p, b, r.sway)[0] } else { seated(p, r, b)[0] };
    let vel = b.point_vel(b.pos + b.rot * hips);
    let mut pull = Pull { vel: r.vel, felt: r.felt, sway: r.sway, swing: r.swing };
    let all = pull.feel(vel, b.rot, dt);
    (r.vel, r.felt, r.sway, r.swing) = (pull.vel, pull.felt, pull.sway, pull.swing);
    // There is a rail behind their knees, and only their arms to either side.
    let along = all.x.hypot(all.z * 0.8);
    // Children have less of themselves to hold on to.
    let hold = HOLDS * if p.young { 1.15 } else { 1.0 } * if p.carrying.is_some() { 0.8 } else { 1.0 };
    let lifted = all.y.max(0.0) * 0.35;
    r.slip = (r.slip + ((along - hold).max(-2.5) + lifted) * dt).max(0.0);
}

fn basket_on_bed(b: &Rover, half: Vec3) -> Vec3 {
    let (o, hull) = b.spec.hull();
    let (front, back) = b.spec.rack();
    Vec3::new(o.x, o.y + hull.y + half.y + 0.006, (front + half.z + 0.012).min((front + back) * 0.5))
}

/// Sat on the deck with knees up, feet planted either side of the basket.
/// Back from the paw to the hock, in the seat's own frame (forward is -Z):
/// the sole flat on the deck with the heel just off it.
pub const FLATBED_SOLE: Vec3 = Vec3::new(0.0, 0.2, 1.0);

/// Which way each knee rises, in the seat's own frame: up, a little out
/// round the basket and a little forward.
pub fn flatbed_knee(side: f32) -> Vec3 {
    Vec3::new(side * 0.45, 1.0, -0.3).normalize()
}

/// Hips a little back from the basket, a slight lean into the brace, and paws
/// flat on the deck either side of the basket.
fn flatbed_body(p: &Resident, b: &Rover, sway: Vec3) -> [Vec3; 5] {
    let (o, half) = b.spec.hull();
    let h = p.build.height;
    let crossing = (b.socket.x() * 0.24).clamp(-0.035, 0.035);
    let bk = ItemKind::Basket.facts().half;
    let basket = basket_on_bed(b, bk);
    let floor = o.y + half.y;
    let hips = Vec3::new(o.x + crossing, floor + 0.11 * h, (basket.z + bk.z + 0.07 * h).min(b.spec.rack().1 - 0.1 * h));
    let up = (Vec3::new(crossing * 2.0, 1.0, -0.3) + sway * 0.4).normalize();
    let chest = hips + up * balance::SPINE * h;
    let head = chest + (up + Vec3::Y * 1.6).normalize() * balance::NECK * h;
    let wide = (bk.x + 0.02 * h).min(half.x - 0.03 * h);
    let foot = |side: f32| Vec3::new(o.x + side * wide, floor + 0.008 * h, (hips.z - 0.34 * h).max(o.z - half.z + 0.02));
    [hips, chest, head, foot(-1.0), foot(1.0)]
}

fn ride_pose(p: &Resident, r: &Ride, b: &Rover, arm: &Arm) -> [Vec3; 7] {
    if !r.rack {
        return seated(p, r, b);
    }
    let [hips, chest, head, left, right] = flatbed_body(p, b, r.sway);
    let h = p.build.height;
    // Grip either side of the folded upper link where it meets the shoulder.
    // Use the same moving centreline as the model.
    let brace = arm.along((arm.swing, arm.elev, arm.len), arm.bow, 0.38);
    let side = Quat::from_rotation_y(-arm.swing) * Vec3::X * 0.029;
    let mut hands = [brace - side, brace + side];
    let world_hips = b.pos + b.rot * hips;
    if let Some((hand, amount)) = r.flatbed_gesture(b.forward(), world_hips) {
        let reach = if r.stop_hand > 0.0 {
            chest + Vec3::new(-0.24, 0.27, -0.08) * h
        } else {
            let to = r.to - world_hips.xz();
            let way = b.rot.inverse() * Vec3::new(to.x, 0.0, to.y).normalize_or(Vec3::NEG_Z);
            let shoulder = chest + Vec3::X * (if hand == 0 { -0.11 } else { 0.11 }) * h * p.build.bulk;
            shoulder + (way * 0.29 + Vec3::Y * 0.12) * h
        };
        hands[hand] = hands[hand].lerp(reach, amount);
    }
    [hips, chest, head, hands[0], hands[1], left, right]
}

/// The trailer pose, in its own frame and facing its tail.
fn seated(p: &Resident, r: &Ride, b: &Rover) -> [Vec3; 7] {
    let (h, k) = (p.build.height, p.build.bulk);
    let (o, half) = b.spec.hull();
    let bed = o.y + half.y;
    // Children are up on the side rails, one to each, or they would be in each
    // other's laps.
    let (across, up) = if p.young { (half.x * if r.seat == 0 { -0.95 } else { 0.95 }, b.spec.rails * 0.6) } else { (0.0, 0.0) };
    let hips = Vec3::new(across, bed + 0.085 * h + up, b.spec.tail() - 0.14 * h);
    let up = (Vec3::Y + r.sway * 1.6 - Vec3::Z * 0.1).normalize_or(Vec3::Y);
    let chest = hips + up * balance::SPINE * h;
    // The head goes further, and then comes round to level.
    let head = chest + (up + Vec3::Y * 0.8 + r.sway * 1.2).normalize_or(Vec3::Y) * balance::NECK * h;
    let held = |out: f32| {
        let x = if p.young { across + out * 0.12 * h } else { out * half.x };
        Vec3::new(x.clamp(-half.x, half.x), bed + b.spec.rails + 0.015, (hips.z + 0.04 * h).min(b.spec.tail()))
    };
    let mut hands = [held(1.0), held(-1.0)];
    if p.carrying.is_some() {
        // Cradle the basket in their lap, with a hand either side of the rim.
        for (hand, side) in hands.iter_mut().zip([1.0, -1.0]) {
            *hand = chest + Vec3::new(side * 0.14, -0.09 * h, 0.19 * h);
        }
    } else if r.pointing() {
        // The arm on that side, straight out at it, up off the rail and back down.
        let way = Vec3::new(r.to.x - b.pos.x, 0.0, r.to.y - b.pos.z).normalize_or(Vec3::Z);
        let way = b.rot.inverse() * way;
        let n = (way.x < 0.0) as usize;
        let out = if n == 0 { 1.0 } else { -1.0 };
        let shoulder = chest + Vec3::X * (out * 0.11 * h * k);
        let up = (r.points / 0.35).min((POINTING - r.points) / 0.35).clamp(0.0, 1.0);
        hands[n] = hands[n].lerp(shoulder + (way * 0.36 + Vec3::Y * 0.08) * h, up * up * (3.0 - 2.0 * up));
    }
    // Their feet hang, and trail a little, kept up off the road.
    let road = b.wheels[2].compression - b.spec.ride.strut() - b.spec.wheels[2].radius();
    let foot = |out: f32| Vec3::new(across + out * 0.08 * h * k, (hips.y - 0.4 * h).max(road + 0.07), hips.z + 0.43 * h) + r.sway * 0.25 * h;
    [hips, chest, head, hands[0], hands[1], foot(1.0), foot(-1.0)]
}

/// Off it, at whatever it was doing.
fn come_off(p: &mut Resident, r: Ride, b: &Rover, arm: &Arm, items: &mut [Item], clock: f64) {
    let at = ride_pose(p, &r, b, arm).map(|v| b.pos + b.rot * v);
    let out = b.rot * (Vec3::Z * 0.8 + r.sway.normalize_or_zero() * 1.4);
    let vel = b.point_vel(at[0]) + out + Vec3::Y * 1.4;
    let front = if r.rack { b.forward() } else { b.rot * Vec3::Z };
    walk_on(p, clock);
    // Whatever was in their hands goes its own way.
    if let Some(it) = p.carrying.take().and_then(|i| items.get_mut(i)) {
        it.carried = false;
        it.kick(vel * 0.9 + Vec3::Y * 0.6);
    }
    (p.job, p.after, p.wave) = (None, None, 0.0);
    p.body = Some(Body::posed(at, vel, front, Culprit::Player));
    p.heading = heading_to(front.xz());
    p.doing = Doing::Sprawled(0.0);
}

/// The trailer weighs what is sat on it as well: more of it, higher up and
/// further back.
pub(super) fn weigh(people: &[Resident], t: &mut Trailer) {
    let plain = trailer::spec();
    let (mut kg, mut middle) = (plain.mass, plain.balance * plain.mass);
    add_trailer_riders(people, &t.body, &mut kg, &mut middle);
    if (kg - t.body.spec.mass).abs() > 1e-3 {
        (t.body.spec.mass, t.body.spec.balance) = (kg, middle / kg);
        t.body.stir();
    }
}

/// Apply the load for the physics step only. The workshop and save always see the bare build.
pub(crate) fn load_rack(people: &[Resident], items: &[Item], body: &mut Rover) {
    let mut kg = body.spec.mass;
    let mut moment = body.spec.balance * kg;
    for p in people.iter().filter(|p| p.doing == Doing::Riding) {
        let Some(on) = p.lift().and_then(Ride::flatbed_pose) else { continue };
        let [hips, chest, ..] = flatbed_body(p, body, Vec3::ZERO);
        let rider = mass(&p.build) * on;
        kg += rider;
        moment += hips.lerp(chest, 0.4) * rider;
        if let Some(basket) = p.carrying.and_then(|i| items.get(i)).filter(|it| it.carried && it.kind == ItemKind::Basket) {
            let load = basket.mass * on;
            kg += load;
            moment += basket_on_bed(body, basket.half) * load;
        }
    }
    if kg > body.spec.mass {
        (body.spec.mass, body.spec.balance) = (kg, moment / kg);
        body.stir();
    }
}

fn add_trailer_riders(people: &[Resident], body: &Rover, kg: &mut f32, middle: &mut Vec3) {
    for p in people.iter().filter(|p| p.doing == Doing::Riding && !on_rack(p)) {
        let Some(r) = p.ride else { continue };
        // Climbing on or down, their weight comes on to it or off it bit by bit.
        let on = (r.t / CLIMBS).min(1.0) * r.down.map_or(1.0, |d| 1.0 - (d / CLIMBS).min(1.0));
        let m = mass(&p.build) * on;
        // Taken low down: somebody sat loose gives with it, and does not have it
        // over the way a crate that tall would.
        let at = seated(p, &Ride { sway: Vec3::ZERO, ..r }, body)[0] * Vec3::new(0.55, 0.6, 0.6);
        *kg += m;
        *middle += at * m;
    }
}

#[test]
fn flatbed_pose_braces_through_pointing_and_stop_signals() {
    let mut game = crate::test_island::new_game();
    let p = game.people.iter_mut().find(|p| p.name == "Yrsa").unwrap();
    let basket = game.berries.baskets[0].item;
    board_rack(p, &game.world, &game.rover, p.at());
    p.doing = Doing::Riding;
    p.carrying = Some(basket);
    let mut ride = p.ride.unwrap();
    ride.t = CLIMBS;
    ride.left = 40.0;


    for socket in [crate::arm::Socket::Centre, crate::arm::Socket::Left, crate::arm::Socket::Right] {
        let rover = &mut game.rover;
        rover.socket = socket;
        let arm = Arm::stock(rover);
        ride.points = POINTING + 1.0;
        let braced = ride_pose(p, &ride, rover, &arm);
        let deck = basket_on_bed(rover, game.items[basket].half);
        assert!(braced[1].z < braced[0].z, "torso leans forward");
        let (o, half) = rover.spec.hull();
        for foot in [braced[5], braced[6]] {
            // Planted on the deck, beside the basket and within the body, ahead of the hips.
            assert!((foot.y - (o.y + half.y)).abs() < 0.02);
            assert!(foot.x.abs() > game.items[basket].half.x && foot.x.abs() < half.x);
            assert!(foot.z < braced[0].z && foot.z > o.z - half.z);
        }
        assert!(deck.z < braced[0].z);
        assert!(braced[3].distance(braced[4]) < 0.065);
        assert!((braced[3].lerp(braced[4], 0.5).x - arm.spec.base.x).abs() < 0.025);

        let hips = rover.pos + rover.rot * braced[0];
        ride.to = hips.xz() + (rover.forward() + rover.rot * Vec3::X).xz() * 40.0;
        ride.points = POINTING * 0.5;
        assert_eq!(ride.flatbed_gesture(rover.forward(), hips), Some((1, 1.0)));
        let point = ride_pose(p, &ride, rover, &arm);
        assert_eq!(point[3], braced[3]);
        assert!(point[4].x > braced[4].x);
        ride.slip = LOSES * 0.3;
        assert_eq!(ride_pose(p, &ride, rover, &arm), braced);
        ride.slip = 0.0;

        for distance in [15.9, 9.0, 16.1, 15.9] {
            ride.left = distance;
            for _ in 0..20 {
                ride.signal_stop(1.0 / 60.0);
            }
            let pose = ride_pose(p, &ride, rover, &arm);
            if distance < 16.0 {
                assert!(!ride.pointing());
                assert_eq!(pose[4], braced[4]);
                assert!(pose[3].y > pose[2].y);
            } else {
                assert_eq!(pose, point);
            }
        }
        ride.stop_hand = 0.0;
        ride.left = 40.0;
    }
}

#[test]
fn flatbed_load_uses_the_rider_and_basket_positions() {
    let mut game = crate::test_island::new_game();
    let p = game.people.iter_mut().find(|p| p.name == "Yrsa").unwrap();
    let basket = game.berries.baskets[0].item;
    game.items[basket].carried = true;
    game.items[basket].mass = 3.0;
    board_rack(p, &game.world, &game.rover, p.at());
    p.doing = Doing::Riding;
    p.carrying = Some(basket);
    p.ride.as_mut().unwrap().t = CLIMBS;
    let rover = &mut game.rover;
    let (bare, balance) = (rover.spec.mass, rover.spec.balance);
    let [hips, chest, ..] = flatbed_body(p, rover, Vec3::ZERO);
    let rider = mass(&p.build);
    let load = game.items[basket].mass;
    let deck = basket_on_bed(rover, game.items[basket].half);
    let moment = hips.lerp(chest, 0.4) * rider + deck * load;
    for (down, fraction) in [(None, 1.0), (Some(CLIMBS * 0.5), 0.5), (Some(CLIMBS), 0.0)] {
        p.ride.as_mut().unwrap().down = down;
        (rover.spec.mass, rover.spec.balance) = (bare, balance);
        load_rack(std::slice::from_ref(p), &game.items, rover);
        let kg = bare + (rider + load) * fraction;
        assert!((rover.spec.mass - kg).abs() < 0.001);
        assert!(rover.spec.balance.distance((balance * bare + moment * fraction) / kg) < 0.001);
    }
}

