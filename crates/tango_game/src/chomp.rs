// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy from the driver's seat (`tango_core/src/chompy.rs`). Whatever loose
//! thing is nearest the middle of the ordinary view is what it goes for, so
//! there is no mode to enter and no lining up. One button does it all:
//!
//! - empty, a press sends it out for the thing and back over the rack;
//! - loaded, a tap sets the load down, where the view points if that is in
//!   reach and otherwise in the first free place on the rack, or on the ground
//!   the way the view faces if it came off the rack;
//! - loaded with a part for the rover, where it can be fitted, a tap puts it on
//!   and leaves the old one in its mouth, to be set down like anything else;
//! - loaded, holding it swings the load the way the view faces, and letting
//!   go of the button lets go of the load;
//! - with nothing loose to mean, it takes hold of the island that way, and hauls
//!   the rover along for as long as the button is held;
//! - with the rover on its side or its back, a press pushes it up again;
//! - pressed while a load is on the move, it lets go there and then.

use crate::Play;
use crate::sight::sight;
use bevy::prelude::*;
use tango_core::chompy::{self, Balk, Task};
use tango_core::game::Game;

/// How far from the middle of the view something can be and still be meant, radians.
const CONE: f32 = 0.5;
/// How far off a thing is still worth marking, out of reach, m.
const NOTICE: f32 = 1.7;
/// Held this long, the button swings the load instead of setting it down, s.
const HOLD: f32 = 0.2;
/// A tap is good for one tug this long, s.
const TUG: f32 = 0.5;
/// Faster than this there is no getting hold of anything standing still, m/s.
const PASSING: f32 = 2.0;

#[derive(Default)]
pub struct Chomp {
    /// What it would go for, and what would stop it.
    pub item: Option<(usize, Option<Balk>)>,
    /// Where the load would go.
    pub spot: Option<Vec3>,
    /// The load came off the rack, so it is wanted somewhere else.
    unloading: bool,
    pressed: Option<f32>,
}

impl Play {
    /// Chompy is fit to work: the rover is the right way up and out of the water.
    pub fn chomping(&self) -> bool {
        !self.game.rover.tipped() && !self.game.rover.swimming()
    }
}

/// The loose thing the driver most likely means. Anything on the ground comes
/// before the load already aboard, which has to be looked at to be meant while
/// the rover is on its way somewhere.
fn meant(game: &Game, (eye, forward): (Vec3, Vec3)) -> Option<(usize, Option<Balk>)> {
    let shoulder = game.rover.pos + game.rover.rot * game.arm.spec.base;
    let score = |i: usize| {
        let it = &game.items[i];
        let far = it.pos.distance(shoulder);
        if it.carried || far > NOTICE {
            return None;
        }
        let to = it.pos - eye;
        let wide = (it.half.length() * 0.6 / to.length().max(0.1)).atan();
        let off = (to.angle_between(forward) - wide).max(0.0);
        let stowed = game.aboard(i) && off > 0.0;
        if stowed && game.rover.vel.length() > 0.6 {
            return None;
        }
        let aboard = if stowed { 0.3 } else { 0.0 };
        let away = (far - game.arm.spec.max_len).max(0.0);
        (off < CONE).then_some(off + aboard + away)
    };
    let i = (0..game.items.len()).filter_map(|i| score(i).map(|s| (i, s))).min_by(|a, b| a.1.total_cmp(&b.1))?.0;
    Some((i, chompy::would_balk(&game.arm, &game.world, &game.rover, &game.items, i)))
}

/// Where the load would go: where the view points, or a place on the rack. One
/// being unloaded goes on the ground if it can.
fn place(game: &Game, view: (Vec3, Vec3), unloading: bool) -> Option<Vec3> {
    let held = game.arm.held?.item;
    let reachable = |p: Vec3| chompy::cannot_reach(&game.arm, &game.world, &game.rover, &game.items, Some(held), p).is_none();
    let pointed = sight(game, view).filter(|a| a.landing.is_none_or(|l| !l.over) && reachable(a.point));
    if let Some(aim) = pointed {
        return Some(aim.point);
    }
    let r = &game.rover;
    let ground = |(turn, far): (f32, f32)| {
        let way = Quat::from_rotation_y(turn) * view.1.with_y(0.0).normalize_or_zero();
        let over = r.pos + r.rot * game.arm.spec.base + way * far + Vec3::Y;
        let aim = sight(game, (over, Vec3::NEG_Y)).filter(|a| a.landing.is_none() && reachable(a.point))?;
        Some(aim.point)
    };
    let turns = [0.0, 0.4, -0.4, 0.8, -0.8].into_iter().flat_map(|turn| [(turn, 0.7), (turn, 0.55)]);
    if unloading && let Some(spot) = { turns }.find_map(ground) {
        return Some(spot);
    }
    // Looking straight down on the rack, all over it, from the crane outwards.
    let up = r.up();
    let (front, back) = r.spec.rack();
    let top = r.spec.body_offset.y + r.spec.body_half.y;
    let from = game.arm.spec.base.z;
    (0..21)
        .filter_map(|k| {
            let (x, z) = ((k % 3) as f32 - 1.0, (k / 3) as f32 / 6.0);
            let at = Vec3::new(r.spec.body_offset.x + x * r.spec.body_half.x * 0.5, top + 1.2, front + (back - front) * (0.04 + 0.92 * z));
            let aim = sight(game, (r.pos + r.rot * at, -up))?;
            let landing = aim.landing.filter(|l| !l.caution)?;
            let middle = r.rot.inverse() * (landing.corners.iter().sum::<Vec3>() * 0.25 - r.pos);
            let spot = aim.point;
            game.arm.solve(r, aim.point).map(|_| (spot, (middle.z - from).abs() + middle.x.abs() * 0.5))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(spot, _)| spot)
}

/// Once a frame, before the hands: what is in sight.
pub fn look(play: &mut Play) {
    let on = play.chomping();
    let looking = on && play.at_the_wheel() && play.shot.is_none();
    play.chomp.item = if looking && play.game.arm.held.is_none() { meant(&play.game, play.view) } else { None };
    play.chomp.spot = if looking && play.game.arm.chompy.task == Task::Carry { place(&play.game, play.view, play.chomp.unloading) } else { None };
    // It has an eye on whatever is in its reach, and on anybody close by.
    let game = &play.game;
    let shoulder = game.rover.pos + Vec3::Y * 0.3;
    let face = || {
        let near = game.people.iter().filter(|p| p.outdoors()).map(|p| p.pos + Vec3::Y * p.build.height * 0.9);
        near.filter(|at| at.distance(shoulder) < 3.0).min_by(|a, b| a.distance(shoulder).total_cmp(&b.distance(shoulder)))
    };
    let notice = play.chomp.item.map(|(i, _)| game.items[i].pos).or_else(face);
    play.game.arm.chompy.notice = notice;
    if !looking {
        let_go(play);
    }
}

/// The button is no longer in anybody's hand.
pub fn let_go(play: &mut Play) {
    play.chomp.pressed = None;
    match play.game.arm.chompy.task {
        Task::Swing(_) => play.game.arm.chompy.start(Task::Draw),
        Task::Haul(_) => play.game.arm.chompy.start(Task::Rest),
        _ => {}
    }
}

/// The one button, as it goes down, stays down and comes up.
pub fn hands(play: &mut Play, tapped: bool, down: bool, dt: f32) {
    if play.game.rover.toppled() {
        if tapped {
            play.game.brace();
        }
        return;
    }
    if !play.chomping() {
        return;
    }
    let task = play.game.arm.chompy.task;
    let bearing = play.view.1.x.atan2(-play.view.1.z);
    if let Task::Haul(was) = &mut play.game.arm.chompy.task {
        // It goes the way the driver looks, and stops when they let go.
        *was = bearing;
        if !down && play.game.arm.chompy.since > TUG {
            play.game.arm.chompy.start(Task::Rest);
        }
        return;
    }
    if tapped {
        if play.game.arm.held.is_none() {
            let at = match play.chomp.item {
                Some((i, None | Some(Balk::Heavy))) => {
                    play.chomp.unloading = play.game.aboard(i);
                    return play.game.arm.chompy.start(Task::Fetch(i));
                }
                Some((i, _)) => play.game.items[i].pos,
                None if play.game.rover.vel.length() < PASSING => return play.game.arm.chompy.start(Task::Haul(bearing)),
                None => play.game.rover.pos + play.view.1.with_y(0.0).normalize_or_zero() * 2.0,
            };
            if !matches!(task, Task::Fetch(_)) {
                play.game.arm.chompy.start(Task::Miss(at));
                play.game.arm.chompy.balked = true;
            }
        } else if play.game.arm.chompy.moving() {
            play.game.claw_open();
        } else {
            play.chomp.pressed = Some(0.0);
        }
        return;
    }
    let Some(held) = play.chomp.pressed.as_mut() else { return };
    if down {
        *held += dt;
        if *held > HOLD && task == Task::Carry {
            play.game.arm.chompy.start(Task::Swing(bearing));
        }
        return;
    }
    play.chomp.pressed = None;
    match (task, play.chomp.spot) {
        (Task::Swing(_), _) => _ = play.game.claw_open(),
        (Task::Carry, _) if play.game.arm.chompy.eager => play.game.arm.chompy.start(Task::Fit),
        (_, Some(spot)) => play.game.arm.chompy.start(Task::Lay(spot)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tango_core::cargo::{Item, ItemKind};
    use tango_core::{island::tagged, rover::Controls, world::World};

    fn wait(game: &mut Game, seconds: f32, throttle: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            game.tick(&Controls { throttle, ..default() }, 1.0 / 60.0);
        }
    }

    #[test]
    fn a_tap_stacks_boards_on_the_rack() {
        let mut game = Game::in_world(Arc::new(World::new(42)), Vec2::new(2600.0, 2404.0), 1.57);
        wait(&mut game, 0.5, 0.0);
        let boards = ["board-f", "board-g", "board-h"].map(|t| tagged(&game.items, t).unwrap());
        // Across the way, end on, and anyhow.
        for (i, lies) in boards.into_iter().zip([1.4, 0.0, 0.7]) {
            let at = game.rover.pos.xz() + game.rover.forward().xz() * 0.95;
            let laid = Item::on_ground(ItemKind::Plank, &game.world, at.x, at.y, game.rover.heading() + lies);
            game.items[i].stand(laid.pos, laid.rot);
            wait(&mut game, 0.3, 0.0);
            game.arm.chompy.start(Task::Fetch(i));
            wait(&mut game, 3.0, 0.0);
            assert_eq!(game.arm.chompy.task, Task::Carry);
            // Looking out ahead, over the top of everything.
            let view = (game.rover.pos + Vec3::Y, game.rover.forward());
            let spot = place(&game, view, false).expect("nowhere to put a board");
            game.arm.chompy.start(Task::Lay(spot));
            wait(&mut game, 2.5, 0.0);
            assert!(game.arm.held.is_none() && game.aboard(i));
        }
        wait(&mut game, 2.0, 0.4);
        assert!(boards.iter().all(|&i| game.aboard(i)), "shed on pulling away");
    }
}
