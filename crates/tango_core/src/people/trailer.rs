// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sharing the road with a trailer (`crate::trailer`). It is as solid as the
//! rover and gets in people's way by the same rules (`notice`, `balance`).

use super::*;
use crate::trailer::Trailer;

/// How far out from the middle somebody goes to be clear of its wheels and
/// the rover's, m.
const WIDE: f32 = 0.8;

/// The two of them in the same place, seen to.
pub(crate) fn meet(people: &mut [Resident], world: &World, trailer: &mut Trailer, dt: f32) {
    let it = &mut trailer.body;
    let reach = notice::reach(it);
    // On the rover it is part of the rover, and so is what it runs into.
    let by = if trailer.hitched { balance::Culprit::Player } else { balance::Culprit::Thing(it.pos) };
    for p in people.iter_mut().filter(|p| p.outdoors() && p.body.is_none()) {
        if p.at().distance(it.pos.xz()) < reach && p.level_with(it) && !balance::strike(p, world, it, by) {
            notice::mind(p, world, it, notice::ready(p), dt);
        }
    }
}

/// Whoever comes for something on it goes to the nearer side of it, round the
/// end of the pair and not through the rover.
pub(crate) fn round(people: &mut [Resident], world: &World, items: &[Item], trailer: &Trailer) {
    let it = &trailer.body;
    let (ahead, half) = (it.forward().xz().normalize_or(Vec2::NEG_Y), it.spec.body_half.z);
    let side = ahead.perp();
    let nose = half + if trailer.hitched { 1.6 } else { 0.4 };
    for p in people.iter_mut().filter(|p| p.doing == Doing::Fetching && p.path.len() == 1 && p.body.is_none()) {
        if !p.job.is_some_and(|job| trailer.holds(items[job.item].pos)) {
            continue;
        }
        let from = Vec2::new((p.at() - it.pos.xz()).dot(side), (p.at() - it.pos.xz()).dot(ahead));
        if from.x.abs() > WIDE * 0.7 && from.y.abs() < half || from.length() > 6.0 {
            continue;
        }
        let spot = |x: f32, y: f32| it.pos.xz() + side * x + ahead * y;
        let near = if from.x < 0.0 { -1.0 } else { 1.0 };
        let ways = [near, -near].map(|s| [spot(s * (WIDE + 0.15), from.y.clamp(-half - 0.4, nose)), spot(s * WIDE, 0.0)]);
        if let Some(way) = ways.into_iter().find(|way| way.iter().all(|at| p.can_stand(world, *at))) {
            let past = from.x.abs() > WIDE;
            p.path.splice(0..0, way.into_iter().skip(past as usize));
        }
    }
}
