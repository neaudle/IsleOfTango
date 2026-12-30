// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the load in the claw would come to rest along a line of sight: on
//! the rack, on another load or on the ground. Chompy looks for
//! a place with this (`chomp.rs`).
use bevy::prelude::*;
use tango_core::{arm::Held, cargo, game::Game};

#[derive(Clone, Copy)]
pub struct Landing {
    pub corners: [Vec3; 4],
    pub caution: bool,
}

pub struct Aim {
    pub landing: Option<Landing>,
    pub point: Vec3,
    pub name: &'static str,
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
}

/// Predict the box at the end of the swing. The wrist turns with the
/// boom, and the fingers need not have caught the centre of the box.
fn place(game: &Game, held: Held, deck: Deck, hit: Vec3, load: &[usize]) -> Aim {
    let r = &game.rover;
    let Deck { centre, rot: frame, floor, rim } = deck;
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
    let pose = |grip: Vec3| {
        let d = (origin + to_deck.inverse() * grip).xz();
        let rot = to_deck * Quat::from_rotation_y(-d.x.atan2(-d.y) - game.arm.wrist) * relative;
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
    let mut name = match (over, rim.y > 0.0) {
        (false, _) => "RACK",
        (true, true) => "OVER RAIL",
        (true, false) => "OVER EDGE",
    };
    let mut under = None;
    for &i in load {
        let other = &game.items[i];
        let p = frame.inverse() * (other.pos - centre);
        let other_rot = frame.inverse() * other.rot;
        let top = p.y + (Mat3::from_quat(other_rot).abs() * other.half).y;
        if top > height && overlap(p.xz() - at, rot, half, other_rot, other.half) {
            height = top;
            name = "STACK";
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
    if tight { name = "TIGHT FIT"; }
    let across = (rot * Vec3::Z).x.abs() > 0.95 && at.length() < 0.08;
    let on = |i: usize| game.items[i].spans_rack() && (frame.inverse() * (game.items[i].pos - centre)).xz().distance(at) < 0.08;
    let spans = board && across && under.is_none_or(on);
    let caution = !spans && (tight || !supported || over);
    Aim { point, name, landing: Some(Landing { corners, caution }) }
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
            let middle = body.half.y * Vec3::Y + Vec3::Z * (front + back) * 0.5;
            deck = Some(Deck {
                centre: body.centre + r.rot * middle, rot: r.rot,
                floor: Vec2::new(r.spec.body_half.x, (back - front) * 0.5),
                rim: Vec2::new(cargo::RAIL_T, cargo::RAIL_H),
            });
        }
    }
    // An existing load can be aimed through to the rack it stands on.
    let load: Vec<usize> = if deck.is_some() { (0..game.items.len()).filter(|&i| i != held.item && game.aboard(i)).collect() } else { Vec::new() };
    let mut aim = deck.map(|d| place(game, held, d, eye + dir * best, &load));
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
    Some(Aim { landing: None, point, name: "GROUND" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tango_core::{cargo::{Item, ItemKind}, chompy::grip_on, rover::Controls, world::World};

    /// Looking down over the crane's shoulder, `x` and `y` screen heights
    /// right and down of the middle.
    fn above(game: &Game, x: f32, y: f32) -> Option<Aim> {
        let r = &game.rover;
        let turn = Quat::from_rotation_y(-r.heading()) * Quat::from_rotation_x(-1.18);
        let eye = r.pos + r.rot * game.arm.spec.base - Vec3::Y * 0.12 + turn * Vec3::Z * 2.25;
        let lens = 2.0 * 0.47_f32.tan();
        sight(game, (eye, turn * Vec3::new(x * lens, -y * lens, -1.0)))
    }

    /// Work the claw towards `target` for so many frames, turning the wrist.
    fn work(game: &mut Game, frames: usize, wrist: f32, target: impl Fn(&Game) -> Option<Vec3>) {
        for _ in 0..frames {
            let reach = target(game).and_then(|p| game.arm.steer_to(&game.rover, p)).unwrap_or(0.0);
            game.tick(&Controls { reach, wrist, ..default() }, 1.0 / 60.0);
        }
    }

    fn idle(game: &mut Game, seconds: usize) {
        work(game, 60 * seconds, 0.0, |_| None);
    }

    /// Go and get hold of this one.
    fn fetch(game: &mut Game, i: usize, seconds: usize) {
        work(game, 60 * seconds, 0.0, |g| Some(grip_on(&g.arm, &g.rover, &g.items[i])));
        assert_eq!(game.claw_close(), Some(i));
    }

    fn carry(game: &mut Game, x: f32, y: f32, seconds: usize) {
        work(game, 60 * seconds, 0.0, |g| above(g, x, y).map(|a| a.point));
    }

    #[test]
    fn diagonal_boxes_can_clear_each_other() {
        let rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
        let half = ItemKind::Parcel.build().0;
        let across = (rot * Vec3::X).xz();
        assert!(!overlap(across * 0.19, rot, half, rot, half));
        assert!(overlap(across * 0.17, rot, half, rot, half));
    }

    #[test]
    fn pack_a_second_parcel_behind_the_first() {
        // The parcel lying beside the rover, and another fetched from across
        // the yard.
        let mut game = Game::in_world(Arc::new(World::new(42)), Vec2::new(2590.4, 2375.65), 0.0);
        let i = tango_core::island::tagged(&game.items, "yard-box-a").unwrap();
        let j = tango_core::island::tagged(&game.items, "yard-box-b").unwrap();
        let across = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let front = cargo::rack_centre(&game.rover) + Vec3::new(0.0, 0.065, -0.11);
        game.items[j] = Item::at(ItemKind::Parcel, front, across);
        game.items[i].rot = Quat::IDENTITY;
        idle(&mut game, 1);
        fetch(&mut game, i, 3);
        assert_eq!(above(&game, 0.0, 0.085).unwrap().name, "STACK");
        assert_eq!(above(&game, 0.0, 0.22).unwrap().name, "RACK");
        carry(&mut game, 0.0, 0.22, 4);
        assert!(game.arm.at(&game.rover, above(&game, 0.0, 0.22).unwrap().point, 0.025));
        assert_eq!(game.claw_open(), Some(i));
        idle(&mut game, 2);
        let local = |index: usize| game.rover.rot.inverse() * (game.items[index].pos - cargo::rack_centre(&game.rover));
        assert!(local(j).z < -0.08 && local(i).z > 0.08 && local(i).y < 0.08, "{:?} {:?}", local(j), local(i));

        // Lift the rear parcel again and set it down on the front one.
        fetch(&mut game, i, 2);
        carry(&mut game, 0.0, 0.08, 3);
        let target = above(&game, 0.0, 0.08).unwrap();
        assert_eq!(target.name, "STACK");
        assert!(game.arm.at(&game.rover, target.point, 0.025));
        assert_eq!(game.claw_open(), Some(i));
        idle(&mut game, 2);
        let separation = game.rover.rot.inverse() * (game.items[i].pos - game.items[j].pos);
        assert!((separation.y - 0.12).abs() < 0.015, "{separation:?}");
    }

    #[test]
    fn turn_a_paddle_on_the_shoulder() {
        let lies = Vec2::new(2944.0, 2268.0);
        let at = lies + Vec2::new(0.0, 0.76);
        let mut game = Game::in_world(Arc::new(World::new(42)), at, 0.0);
        let i = tango_core::island::tagged(&game.items, "yard-box-a").unwrap();
        game.items[i] = Item::on_ground(ItemKind::Paddle, &game.world, lies.x, lies.y, 0.9);
        let onto = |g: &Game| Some(grip_on(&g.arm, &g.rover, &g.items[i]));
        let rack = |g: &Game| above(g, 0.0, 0.13).map(|a| a.point);
        idle(&mut game, 1);
        work(&mut game, 240, 0.0, onto);
        assert!(game.arm.at(&game.rover, game.items[i].pos, 0.025));
        assert_eq!(game.claw_close(), None);
        game.claw_open();
        work(&mut game, 26, 1.0, onto);
        assert_eq!(game.claw_close(), Some(i));
        assert_eq!(above(&game, 0.0, 0.13).unwrap().name, "OVER RAIL");
        work(&mut game, 300, 0.0, rack);
        // Which way it lies across the rover, however it hangs.
        let axis = |g: &Game| (g.rover.rot.inverse() * (g.items[i].rot * Vec3::Z)).with_y(0.0).normalize();
        let before = axis(&game);
        work(&mut game, 32, -1.0, rack);
        idle(&mut game, 1);
        assert!(game.items[i].ang.length() < 0.2, "paddle still spinning");
        assert!(axis(&game).z.abs() > 0.95, "{before} came round to {}", axis(&game));
        assert!(before.dot(axis(&game)) < 0.8, "{before} came round to {}", axis(&game));
        assert_eq!(game.claw_open(), Some(i));
        work(&mut game, 150, 0.0, |_| None);
        assert!(game.aboard(i));
    }
}
