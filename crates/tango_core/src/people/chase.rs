// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Running after something that has got away from somebody. A loose cabbage
//! rolls downhill, and an umbrella can blow away in a gust.

use super::*;
use crate::cargo::ItemKind;

/// Seconds of clutching at the air.
const FUMBLE: f32 = 0.5;
/// Seconds bent double afterwards, and how far they have to have run for it, m.
const PUFF: f32 = 2.4;
const FAR: f32 = 9.0;
/// Nobody runs after a thing for longer than this, s, or further, m.
const ENOUGH: f32 = 70.0;
const GONE: f32 = 70.0;

/// What somebody is after, including the trip home with a cabbage.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Chase {
    pub item: usize,
    /// Seconds they have been after it, and how far they have come.
    after: f32,
    pub(super) ran: f32,
}

impl Chase {
    pub(super) fn of(item: usize) -> Chase {
        Chase { item, after: 0.0, ran: 0.0 }
    }
}

impl Resident {
    /// Out of the door for something that has turned up at it.
    pub(super) fn fetch_in(&mut self, world: &World, item: usize) {
        self.come_out(world);
        self.basket = Some(Chase::of(item));
        self.doing = Doing::Chasing;
    }
}

/// Up against the side of a rover, or one of its wheels.
pub(super) fn against(rover: &Rover, it: &Item) -> bool {
    let q = rover.rot.inverse() * (it.pos - rover.pos) - rover.spec.body_offset;
    let half = rover.spec.body_half + Vec3::new(0.08, 0.15, 0.03);
    (q.abs() - half).max(Vec3::ZERO).length() < it.half.y + 0.04
}

/// In water deep enough to have it.
pub(super) fn afloat(world: &World, it: &Item) -> bool {
    world.tide() > it.pos.y - it.half.y * 0.5
}

/// The ones on the run, for everybody else to look at.
pub(super) fn runaways(people: &[Resident], items: &[Item]) -> Vec<Vec3> {
    people.iter().filter(|p| matches!(p.doing, Doing::Fumbling(_) | Doing::Chasing)).filter_map(|p| items.get(p.basket?.item)).map(|it| it.pos).collect()
}

/// On their feet and able to get out of a rover's way.
pub(super) fn afoot(p: &Resident) -> bool {
    matches!(p.doing, Doing::Lugging | Doing::Chasing)
}

/// Back to it, after whatever got in the way.
pub(super) fn resume(p: &mut Resident) {
    p.path.clear();
    p.target = None;
    p.doing = if p.carrying.is_some() { Doing::Lugging } else { Doing::Chasing };
}

/// Out of their arms it goes, at this speed.
pub(super) fn drop(p: &mut Resident, items: &mut [Item], vel: Vec3) {
    let Some(it) = p.carrying.take().and_then(|k| items.get_mut(k)) else { return };
    it.carried = false;
    it.kick(vel);
    if let Some(b) = &mut p.basket {
        (b.after, b.ran) = (0.0, 0.0);
    }
    p.path.clear();
    p.doing = Doing::Fumbling(0.0);
}

/// One step of getting it back. Returns how far down they are.
pub(super) fn step(p: &mut Resident, a: &mut Around, dt: f32) -> f32 {
    if let (Doing::Puffing(t), None) = (p.doing, p.basket) {
        return puff(p, t, dt);
    }
    let Some(mut b) = p.basket.filter(|b| b.item < a.items.len()) else {
        p.basket = None;
        p.target = None;
        p.doing = Doing::Walking;
        return 0.0;
    };
    let mut crouch = 0.0;
    let at = a.items[b.item].pos;
    let off = at.xz() - p.at();
    match p.doing {
        Doing::Fumbling(t) => {
            p.gaze = Some(at);
            p.reach = Some(at);
            p.speed = (p.speed - 4.0 * dt).max(0.0);
            p.shift(a.world, dir(p.heading) * p.speed * dt);
            p.doing = if t > FUMBLE { Doing::Chasing } else { Doing::Fumbling(t + dt) };
        }
        Doing::Chasing => {
            b.after += dt;
            let it = &a.items[b.item];
            p.gaze = Some(at);
            let riding = a.arm.held.is_some_and(|h| h.item == b.item) || at.distance(a.rover.pos) < 0.9;
            let off_with_it = riding && a.rover.vel.length() > 0.5 && off.length() > 16.0;
            if it.carried || b.after > ENOUGH || off.length() > GONE || off_with_it || afloat(a.world, it) && (off.length() < 4.0 || b.after > 6.0) {
                // That is that, then.
                p.basket = None;
                p.shrug = 1.9;
                p.put_off = 45.0;
                p.doing = Doing::Puffing(0.0);
                return 0.0;
            }
            p.hurry = 1.95;
            let still = it.vel.length() < 1.4 && (!riding || a.rover.vel.length() < 0.35);
            if off.length() < 0.9 && still {
                p.doing = Doing::Scooping(0.0);
            } else {
                // To where it will be by the time they are.
                let to = at.xz() + it.vel.xz() * (off.length() / p.pace()).min(1.2) * 0.6;
                // Nobody goes round the houses after a thing that is still
                // rolling, unless a wall has already stopped them.
                if !still && p.stuck < 1.0 {
                    p.path.clear();
                } else if (b.after % 1.0) < dt && !way::clear(a.world, p.at(), to, p.radius()) {
                    p.path = path(a.world, p.at(), to, p.radius());
                }
                if p.path.len() > 1 {
                    if p.walk(a.world, p.path[0], p.corner(a.world), dt) {
                        p.path.remove(0);
                    }
                } else if a.world.dry(to.x, to.y) {
                    p.walk(a.world, to, if still { 0.75 } else { 0.4 }, dt);
                } else {
                    p.speed = (p.speed - 5.0 * dt).max(0.0);
                    p.turn(heading_to(off), dt);
                }
                b.ran += p.speed * dt;
            }
        }
        Doing::Scooping(t) => {
            let it = &mut a.items[b.item];
            if it.carried || off.length() > 1.3 || it.vel.length() > 1.8 {
                p.doing = Doing::Chasing;
            } else {
                // Still going along with it on the way down.
                p.speed = (p.speed - 3.5 * dt).max(0.0);
                if off.length() > 0.55 {
                    p.shift(a.world, off.normalize_or_zero() * p.speed * dt);
                }
                p.gaze = Some(at);
                p.reach = Some(at);
                p.turn(heading_to(off), dt);
                crouch = p.stoop(at.y);
                if p.crouch > 0.45 * crouch && off.length() < 0.95 {
                    // A hand on it.
                    it.vel *= (-7.0 * dt).exp();
                    it.ang *= (-7.0 * dt).exp();
                }
                let ready = (p.crouch - crouch).abs() < 0.12;
                p.doing = Doing::Scooping(t + if ready { dt } else { 0.0 });
                if t > 0.4 {
                    if a.arm.held.is_some_and(|h| h.item == b.item) {
                        a.arm.open();
                    }
                    it.stand(at, it.rot);
                    it.carried = true;
                    if it.kind == ItemKind::Umbrella {
                        // Not something to be taken home: up with it.
                        brolly::regain(p, b.item);
                        (p.basket, p.target) = (None, None);
                        p.doing = if b.ran > FAR { Doing::Puffing(0.0) } else { Doing::Walking };
                        return 0.0;
                    }
                    p.carrying = Some(b.item);
                    if b.ran > FAR { p.doing = Doing::Puffing(0.0) } else { resume(p) }
                    b.ran = 0.0;
                }
            }
        }
        Doing::Puffing(t) => {
            p.speed = 0.0;
            crouch = if p.wave > 0.0 { 0.0 } else { 0.3 };
            p.doing = Doing::Puffing(t + dt);
            if t > PUFF {
                resume(p);
            }
        }
        _ => {}
    }
    p.basket = Some(b);
    crouch
}

/// Somebody with nothing to show for it, getting their breath back.
fn puff(p: &mut Resident, t: f32, dt: f32) -> f32 {
    p.speed = 0.0;
    p.target = None;
    p.doing = if t > PUFF { Doing::Walking } else { Doing::Puffing(t + dt) };
    if p.shrug > 0.0 { 0.0 } else { 0.3 }
}
