// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Loose things in the cart (`cart.rs`), or in the way of it. Whatever lies in
//! it bears on it, by the same contacts as a load on the rover does.

use super::{Item, Solid, press, round};
use crate::cart::{Cart, RADIUS, TYRE};
use crate::rover::GRAVITY;
use glam::Vec3;

/// Nothing of the cart reaches further than this from its middle, m.
const REACH: f32 = 0.85;
/// Something put down in it, or thrown at it, faster than this wakes it, m/s.
const DROPPED: f32 = 0.25;
/// A load of this much lies as firmly as one on the ground, kg.
const LIGHT: f32 = 9.0;

/// Work out every push between the cart and the loose things, and give each
/// its share. It comes after the other forces on them.
pub fn forces(items: &mut [Item], cart: &mut Cart, dt: f32) {
    let near = |it: &Item| !it.carried && it.pos.distance_squared(cart.pos) < (REACH + it.half.length()).powi(2);
    let all: Vec<usize> = (0..items.len()).filter(|&i| near(&items[i])).collect();
    if all.is_empty() {
        return;
    }
    if cart.at_rest() && all.iter().any(|&i| !items[i].asleep && items[i].vel.length() > DROPPED) {
        cart.wake();
    }
    let still = cart.at_rest();
    // The load can weigh a good deal more than the cart. The more of it there
    // is, the softer each thing has to lie, or the cart would be thrown about
    // between them faster than a step can follow.
    let weight: f32 = all.iter().map(|&i| &items[i]).filter(|it| cart.holds(it.pos)).map(|it| it.mass).sum();
    let soft = (LIGHT / weight.max(1.0)).min(1.0);
    let solids = cart.solids();
    for i in all {
        let it = &mut items[i];
        // What sleeps has no weight, and the cart is only right with all of it.
        if !still {
            it.wake();
        }
        if it.asleep {
            continue;
        }
        if let Some(radius) = it.round() {
            for solid in &solids {
                let Some(touch) = solid.meets(it.pos, radius) else { continue };
                let rel = it.point_vel(touch.0) - cart.point_vel(touch.0);
                let f = round::bounce(it.mass.min(6.0), round::STIFF, round::DULL, 0.6, touch, rel, dt);
                it.push_at(touch.0, f);
                cart.shove(touch.0, -f);
            }
            continue;
        }
        let (k, c, cap) = (it.mass * 2600.0 * soft.max(0.5), it.mass * 22.0 * soft, it.mass * GRAVITY * 20.0);
        for ci in 0..8 {
            let p = it.corner(ci);
            let mut anchor = it.bed[ci];
            let mut gripped = false;
            for solid in &solids {
                let Some((n, depth)) = solid.hit(p, 0.0, it.pos) else { continue };
                let rel = it.point_vel(p) - cart.point_vel(p);
                let hold = (!gripped && n.dot(cart.rot * Vec3::Y) > 0.7).then_some((&mut anchor, it.mass * 1500.0 * soft, dt));
                gripped |= hold.is_some();
                let f = press(k, c, 0.6, depth, n, rel, cap, hold);
                it.push_at(p, f);
                cart.shove(p, -f);
            }
            it.bed[ci] = if gripped { anchor } else { Vec3::ZERO };
        }
        // Its rim against the middle of something, and its wheels.
        let me = Solid { centre: it.pos, rot: it.rot, half: it.half, rail: None };
        for local in cart.points() {
            let p = cart.point(local);
            if let Some((n, depth)) = me.hit(p, 0.0, cart.pos) {
                let rel = cart.point_vel(p) - it.point_vel(p);
                let f = press(k, c, 0.5, depth, n, rel, cap, None);
                it.push_at(p, -f);
                cart.shove(p, f);
            }
        }
        for w in 0..2 {
            let hub = cart.hub(w);
            let p = me.centre + me.rot * (me.rot.inverse() * (hub - me.centre)).clamp(-me.half, me.half);
            let off = hub - p;
            if off.length() < RADIUS && off.dot(cart.rot * Vec3::X).abs() < TYRE + 0.01 {
                let rel = cart.point_vel(p) - it.point_vel(p);
                let f = press(k, c, 0.4, RADIUS - off.length(), off.normalize_or(Vec3::Y), rel, cap, None);
                it.push_at(p, -f);
                cart.shove(p, f);
            }
        }
    }
}
