// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the load in the claw would come to rest along a line of sight: on
//! the rack, on the trailer, on another load or on the ground. Chompy looks for
//! a place with this (`chomp.rs`).
use bevy::prelude::*;
use tango_core::rover::Rover;
use tango_core::{arm::Held, cargo, chompy::askew, game::Game};

#[derive(Clone, Copy)]
pub struct Landing {
    pub corners: [Vec3; 4],
    pub caution: bool,
    /// It would hang on the rail or the bare edge.
    pub over: bool,
}

pub struct Aim {
    /// None on the open ground.
    pub landing: Option<Landing>,
    pub point: Vec3,
}

/// Test the projected boxes along each edge normal. Two diagonal
/// parcels can fit beside each other even when their bounds overlap.
fn overlap(delta: Vec2, a: Quat, ha: Vec3, b: Quat, hb: Vec3) -> bool {
    for rot in [a, b] {
        for edge in [Vec3::X, Vec3::Y, Vec3::Z] {
            let axis = (rot * edge).xz().perp();
            if axis.length_squared() < 1e-8 { continue; }
            let n = Vec3::new(axis.x, 0.0, axis.y);
            let reach = (a.inverse() * n).abs().dot(ha) + (b.inverse() * n).abs().dot(hb);
            if delta.dot(axis).abs() >= reach { return false; }
        }
    }
    true
}

struct Deck {
    centre: Vec3,
    rot: Quat,
    floor: Vec2,
    rim: Vec2, // thickness, height
    /// It is the trailer's: the load is turned square with it on the way.
    behind: bool,
}

impl Deck {
    /// The bed of the rover, or of what it has behind it.
    fn of(r: &Rover) -> Deck {
        let (front, back) = r.spec.rack();
        Deck {
            centre: cargo::rack_centre(r),
            rot: r.rot,
            floor: Vec2::new(r.spec.body_half.x, (back - front) * 0.5),
            rim: Vec2::new(cargo::RAIL_T, r.spec.rails),
            behind: false,
        }
    }
}

/// Predict the box at the end of the swing. The wrist turns with the
/// boom, and the fingers need not have caught the centre of the box.
fn place(game: &Game, held: Held, deck: Deck, hit: Vec3, load: &[usize]) -> Aim {
    let r = &game.rover;
    let Deck { centre, rot: frame, floor, rim, behind } = deck;
    let half = game.items[held.item].half;
    let inside = floor - Vec2::splat(rim.x);
    let cursor = (frame.inverse() * (hit - centre)).xz();
    let available = inside;
    let margin = Vec2::splat(0.006);
    // A little play at centre makes a balanced load easy to pick.
    let wanted = cursor.map(|v| v.signum() * (v.abs() - 0.02).max(0.0));
    // Boards go straight across the middle, one on another.
    let board = game.items[held.item].spans_rack();
    let wanted = if board { Vec2::ZERO } else { wanted };
    // The boom turns in rover space, while clearance is measured
    // in the deck frame, which can yaw and pitch independently.
    let origin = r.rot.inverse() * (centre - r.pos) - game.arm.spec.base;
    let to_deck = frame.inverse() * r.rot;
    let relative = Quat::from_array(held.rel);
    let anchor = Vec3::from(held.anchor);
    let squared = Quat::from_rotation_y(askew(&game.items[held.item], relative, 0.0)) * relative;
    let pose = |grip: Vec3| {
        let d = (origin + to_deck.inverse() * grip).xz();
        let rot = if behind { squared } else { to_deck * Quat::from_rotation_y(-d.x.atan2(-d.y) - game.arm.wrist) * relative };
        let span = Mat3::from_quat(rot).abs() * half;
        (rot, span, rot * anchor)
    };
    // Moving in from a rail changes the swing angle too. Relax toward
    // the nearest fit, centring loads too long to tuck between rails.
    let mut grip = Vec3::new(wanted.x, half.y + 0.035, wanted.y);
    for _ in 0..10 {
        let (_, span, offset) = pose(grip);
        let room = (available - span.xz() - margin).max(Vec2::ZERO);
        let mut at = wanted.clamp(-room, room);
        // Even if the case is in the way, stay between the rails.
        let limit = (inside.y - span.z).max(0.0);
        at.y = at.y.clamp(-limit, limit);
        grip = grip.lerp(Vec3::new(at.x, span.y + 0.035, at.y) + offset, 0.55);
    }
    let (rot, span, offset) = pose(grip);
    let at = grip.xz() - offset.xz();
    let over = (at.abs() + span.xz()).cmpgt(inside).any();
    let mut height = if over { rim.y } else { 0.0 };
    let mut under = None;
    for &i in load {
        let other = &game.items[i];
        let p = frame.inverse() * (other.pos - centre);
        let other_rot = frame.inverse() * other.rot;
        let top = p.y + (Mat3::from_quat(other_rot).abs() * other.half).y;
        if top > height && overlap(p.xz() - at, rot, half, other_rot, other.half) {
            height = top;
            under = Some(i);
        }
    }
    let bottom = centre + frame * Vec3::new(at.x, height, at.y);
    const ROUND: [(f32, f32); 4] = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)];
    let corners = ROUND.map(|(x, z)| bottom + frame * (Vec3::Y * span.y + rot * (half * Vec3::new(x, -1., z))));
    let point = bottom + frame * (offset + Vec3::Y * (span.y + 0.035));
    // A bundle can overhang the bare edge and still lie flat when its
    // centre is supported. A rail or a stack lifts it off the lid.
    let supported = height == 0.0 && at.abs().cmplt(floor).all();
    // A parcel with only a couple of millimetres to spare can catch
    // on the rail as it drops. Turning the wrist can free up room.
    let tight = supported && !over && (span.xz() + margin).cmpgt(available).any();
    let across = (rot * Vec3::Z).x.abs() > 0.95 && at.length() < 0.08;
    let on = |i: usize| game.items[i].spans_rack() && (frame.inverse() * (game.items[i].pos - centre)).xz().distance(at) < 0.08;
    let spans = board && across && under.is_none_or(on);
    let caution = !spans && (tight || !supported || over);
    Aim { point, landing: Some(Landing { corners, caution, over: over && under.is_none() }) }
}

/// What a line of sight from anywhere comes to first, and where the claw
/// would go to leave its load there. None with nothing in the claw, or with
/// something in the way.
pub fn sight(game: &Game, (eye, dir): (Vec3, Vec3)) -> Option<Aim> {
    let r = &game.rover;
    let held = game.arm.held?;
    // Intersect the three pairs of faces in each object's local frame.
    let hit = |centre: Vec3, rot: Quat, half: Vec3| {
        let origin = rot.inverse() * (eye - centre);
        let ray = rot.inverse() * dir;
        let a = (-half - origin) / ray;
        let b = (half - origin) / ray;
        let near = a.min(b).max_element().max(0.0);
        (near <= a.max(b).min_element()).then_some(near)
    };
    let mut best = 5.0;
    let mut deck = None;
    let body = cargo::rover_solids(r)[0];
    if let Some(t) = hit(body.centre, body.rot, body.half) {
        best = t;
        let local = body.rot.inverse() * (eye + dir * t - body.centre);
        let (front, back) = r.spec.rack();
        if local.y >= body.half.y - 0.002 && (front..=back).contains(&local.z) {
            deck = Some(Deck::of(r));
        }
    }
    // Any side of the trailer will do, up to the top of its rails: there is
    // only one place to put a thing on it.
    let mut behind = false;
    if let Some(bed) = game.trailer.as_ref().map(|t| &t.body).filter(|b| !b.tipped())
        && let body = cargo::rover_solids(bed)[0]
        && let up = Vec3::Y * bed.spec.rails * 0.5
        && let Some(t) = hit(body.centre + bed.rot * up, body.rot, body.half + up)
        && t < best
    {
        best = t;
        behind = true;
        deck = Some(Deck { behind, ..Deck::of(bed) });
    }
    // An existing load can be aimed through to the bed it lies on.
    let there = |i: usize| if behind { game.on_trailer(i) } else { game.on_rover(i) };
    let load: Vec<usize> = if deck.is_some() { (0..game.items.len()).filter(|&i| i != held.item && there(i)).collect() } else { Vec::new() };
    let mut aim = deck.map(|d| place(game, held, d, eye + dir * best, &load));
    // Boards lie across the top of its rails.
    if behind
        && game.items[held.item].spans_rack()
        && let Some(landing) = aim.as_mut().and_then(|a| a.landing.as_mut())
    {
        (landing.over, landing.caution) = (false, false);
    }
    for (i, item) in game.items.iter().enumerate() {
        if held.item == i || load.contains(&i) {
            continue;
        }
        if let Some(t) = hit(item.pos, item.rot, item.half) && t < best {
            (best, aim) = (t, None);
        }
    }
    for ob in game.world.obstacles_near(r.pos.x, r.pos.z) {
        if let Some(t) = hit(ob.centre, Quat::from_rotation_y(ob.yaw), ob.half) && t < best {
            (best, aim) = (t, None);
        }
    }
    // The view points steeply down. Bisect to the ground only if it
    // comes before the nearest solid.
    let above = |t| {
        let p: Vec3 = eye + dir * t;
        p.y > game.world.height(p.x, p.z)
    };
    if above(best) { return aim; }
    let mut lo = 0.0;
    for _ in 0..14 {
        let mid = (lo + best) * 0.5;
        if above(mid) { lo = mid; } else { best = mid; }
    }
    let mut point = eye + dir * best;
    let it = &game.items[held.item];
    point.y += 0.035 + it.half.y;
    Some(Aim { landing: None, point })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::cargo::ItemKind;

    #[test]
    fn diagonal_boxes_can_clear_each_other() {
        let rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
        let half = ItemKind::StockSprings.build().0;
        let across = (rot * Vec3::X).xz();
        assert!(!overlap(across * 0.19, rot, half, rot, half));
        assert!(overlap(across * 0.17, rot, half, rot, half));
    }
}
