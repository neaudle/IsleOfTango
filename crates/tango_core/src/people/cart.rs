// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sharing the road with a cart (`crate::cart`). It is solid, and so are they:
//! anybody walking into one that stands there goes round it, and one that
//! swings into somebody shoves them out of the way or has them off their feet.

use super::*;
use crate::cart::{AXLE, CUP, Cart, HALF, TYRE};

/// Going at somebody faster than this it is a knock and not a nudge, m/s.
const KNOCK: f32 = 0.9;
/// With its brakes on and no faster than this it stands, however it rocks:
/// nobody shoves it along by leaning over for what is in it, m/s.
const STANDS: f32 = 0.15;
/// How far out from the middle somebody goes to be clear of its wheels and the
/// rover's, and how far ahead of it the rover's nose is, m.
const WIDE: f32 = 0.75;
const NOSE: f32 = 1.9;
/// How hard somebody holds one off, N/m, N s/m and the most of it, N.
const FIRM: f32 = 9_000.0;
const FIRM_D: f32 = 160.0;
const MOST: f32 = 900.0;

/// Whoever comes for something in a cart, or fallen beside it, from in front of the rover pulling it
/// goes down one side of the pair, and not at its nose.
pub(crate) fn round(people: &mut [Resident], world: &World, items: &[Item], cart: &Cart) {
    if !cart.hitched {
        return;
    }
    let ahead = cart.forward().xz().normalize_or(Vec2::NEG_Y);
    let side = ahead.perp();
    for p in people.iter_mut().filter(|p| p.doing == Doing::Fetching && p.path.len() == 1 && p.body.is_none()) {
        let Some(it) = p.job.map(|job| &items[job.item]).filter(|it| it.pos.distance(cart.pos) < 0.7) else { continue };
        let local = |at: Vec2| Vec2::new((at - cart.pos.xz()).dot(side), (at - cart.pos.xz()).dot(ahead));
        let (from, to) = (local(p.at()), local(it.pos.xz()));
        if from.y < HALF.z + 0.2 || from.length() > 5.0 {
            continue;
        }
        // Where the straight way comes in behind the rover.
        let k = (HALF.z + 0.2 - to.y) / (from.y - to.y);
        if to.lerp(from, k).x.abs() > WIDE {
            continue;
        }
        let spot = |x: f32, y: f32| cart.pos.xz() + side * x + ahead * y;
        let near = if from.x < 0.0 { -1.0 } else { 1.0 };
        let ways = [near, -near].map(|s| [spot(s * (WIDE + 0.3), from.y.min(NOSE)), spot(s * WIDE, 0.0)]);
        if let Some(way) = ways.into_iter().find(|way| way.iter().all(|at| p.can_stand(world, *at))) {
            let past = from.x.abs() > WIDE;
            p.path.splice(0..0, way.into_iter().skip(past as usize));
        }
    }
}

/// The two of them in the same place, seen to.
pub(crate) fn meet(people: &mut [Resident], world: &World, cart: &mut Cart, dt: f32) {
    let ahead = cart.forward().xz().normalize_or(Vec2::NEG_Y);
    let side = ahead.perp();
    for p in people.iter_mut().filter(|p| p.outdoors() && p.body.is_none()) {
        let rel = p.at() - cart.pos.xz();
        if rel.length() > 1.3 || (cart.pos.y - 0.3 - p.pos.y).abs() > 0.8 {
            continue;
        }
        let local = Vec2::new(rel.dot(side), rel.dot(ahead));
        // The box with its wheels, or the bar out in front of it.
        let box_ = Vec2::new(AXLE.x + TYRE, HALF.z);
        let near = if local.y > box_.y { Vec2::new(0.0, local.y.min(-CUP.z)) } else { local.clamp(-box_, box_) };
        let near = if local.y > box_.y && local.y < box_.y + p.radius() { local.clamp(-box_, box_) } else { near };
        let gap = local - near;
        let depth = p.radius() - gap.length();
        if depth <= 0.0 {
            continue;
        }
        let n = if gap.length() > 1e-4 {
            gap.normalize()
        } else if box_.x - local.x.abs() < box_.y - local.y.abs() {
            Vec2::X * local.x.signum()
        } else {
            Vec2::Y * local.y.signum()
        };
        let out = side * n.x + ahead * n.y;
        let flat = Vec3::new(out.x, 0.0, out.y);
        let at = cart.pos + Vec3::new(side.x * near.x + ahead.x * near.y, 0.0, side.y * near.x + ahead.y * near.y);
        let closing = cart.point_vel(at).dot(flat);
        if cart.at_rest() && closing <= 0.0 || cart.braked && cart.vel.length() < STANDS {
            // Round the end of it, whichever is nearer the way they were going.
            // Beside the bar that may be a pocket, with the rover across the
            // end of it: from there it is back past the box and not further in.
            let along = out.perp();
            let to = dir(p.heading);
            let back = local.y > box_.y && to.dot(ahead) < 0.0;
            let way = if (if back { -along.dot(ahead) } else { to.dot(along) }) >= 0.0 { along } else { -along };
            let against = (-to.dot(way)).max(0.0) * p.speed;
            let slide = if p.speed > 0.1 { way * (0.5 + against) * dt } else { Vec2::ZERO };
            p.shift(world, out * depth.min(1.2 * dt) + slide);
            continue;
        }
        cart.shove(at, -flat * (FIRM * depth + FIRM_D * closing.max(0.0)).min(MOST));
        if closing > KNOCK {
            balance::unbalance(p, world, Vec2::ZERO, dir(p.heading) * p.speed + out * closing * 0.6, balance::Culprit::Thing(cart.pos));
        } else {
            p.shift(world, out * depth.min(1.2 * dt));
        }
    }
}
