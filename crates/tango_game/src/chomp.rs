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
//! - loaded, holding it swings the load the way the view faces, and letting
//!   go of the button lets go of the load;
//! - pressed while a load is on the move, it lets go there and then;
//! - with the hammer, holding it hammers at whatever the view is on.

use crate::Play;
use crate::sight::sight;
use bevy::prelude::*;
use tango_core::chompy::{self, Balk, Task};
use tango_core::game::Game;
use tango_core::game::hammer::Mark;
use tango_core::wagon;

/// How far from the middle of the view something can be and still be meant, radians.
const CONE: f32 = 0.5;
/// How far off a thing is still worth marking, out of reach, m.
const NOTICE: f32 = 1.7;
/// Held this long, the button swings the load instead of setting it down, s.
const HOLD: f32 = 0.2;

#[derive(Clone, Copy)]
pub struct Spot {
    /// Where the grip goes.
    pub point: Vec3,
    /// The bottom of the load once it is there, if it goes on a deck.
    pub corners: Option<[Vec3; 4]>,
    pub caution: bool,
}

#[derive(Default)]
pub struct Chomp {
    /// What it would go for, and what would stop it.
    pub item: Option<(usize, Option<Balk>)>,
    /// Where the load would go.
    pub spot: Option<Spot>,
    /// What the hammer would come down on, with that in its beak.
    pub mark: Option<Mark>,
    /// The load came off the rack, so it is wanted somewhere else.
    unloading: bool,
    pressed: Option<f32>,
}

impl Play {
    /// Chompy has the arm: nobody is working it by hand.
    pub fn chomping(&self) -> bool {
        self.game.arm.foot.is_some() && !self.mouse_arm
            && self.bench.is_none() && self.game.arm.bite.is_none() && !self.game.rover.tipped() && !self.game.rover.flooded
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
        if it.carried || it.planted || wagon::towable(it.kind) || far > NOTICE {
            return None;
        }
        let to = it.pos - eye;
        let wide = (it.half.length() * 0.6 / to.length().max(0.1)).atan();
        let off = (to.angle_between(forward) - wide).max(0.0);
        let stowed = game.aboard(i) && !game.in_tow(i) && off > 0.0;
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
fn place(game: &Game, view: (Vec3, Vec3), unloading: bool) -> Option<Spot> {
    let held = game.arm.held?.item;
    let reachable = |p: Vec3| chompy::cannot_reach(&game.arm, &game.world, &game.rover, &game.items, Some(held), p).is_none();
    let pointed = sight(game, view).filter(|a| !a.name.starts_with("OVER") && reachable(a.point));
    if let Some(aim) = pointed {
        return Some(Spot { point: aim.point, corners: aim.landing.map(|l| l.corners), caution: aim.landing.is_some_and(|l| l.caution) });
    }
    let r = &game.rover;
    let ground = |(turn, far): (f32, f32)| {
        let way = Quat::from_rotation_y(turn) * view.1.with_y(0.0).normalize_or_zero();
        let over = r.pos + r.rot * game.arm.spec.base + way * far + Vec3::Y;
        let aim = sight(game, (over, Vec3::NEG_Y)).filter(|a| matches!(a.name, "GROUND" | "CRADLE") && reachable(a.point))?;
        Some(Spot { point: aim.point, corners: None, caution: false })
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
            let landing = aim.landing.filter(|l| !l.caution && aim.name != "WAGON")?;
            let middle = r.rot.inverse() * (landing.corners.iter().sum::<Vec3>() * 0.25 - r.pos);
            let spot = Spot { point: aim.point, corners: Some(landing.corners), caution: false };
            game.arm.solve(r, aim.point).map(|_| (spot, (middle.z - from).abs() + middle.x.abs() * 0.5))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(spot, _)| spot)
}

/// Once a frame, before the hands: whose the arm is, and what is in sight.
pub fn look(play: &mut Play) {
    let on = play.chomping();
    play.game.arm.chompy.on = on;
    let looking = on && crate::osd::at_the_wheel(play) && play.shot.is_none();
    play.chase.aiming = looking && play.game.washer.out;
    play.chomp.item = if looking && play.game.arm.held.is_none() && !play.game.washer.out { meant(&play.game, play.view) } else { None };
    play.chomp.spot = if looking && play.game.arm.chompy.task == Task::Carry { place(&play.game, play.view, play.chomp.unloading) } else { None };
    play.chomp.mark = if looking { play.game.hammer_mark(play.view.0, play.view.1) } else { None };
    // What came out of the bin is as well off on the rack.
    play.chomp.unloading &= !matches!(play.game.arm.chompy.task, Task::Lift(_));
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
    play.game.spray(None, false);
    play.game.hammer_at(None);
    if let Task::Swing(_) = play.game.arm.chompy.task {
        play.game.arm.chompy.start(Task::Draw);
    }
}

/// What the middle of the view is on, for the washer's wand: the first thing
/// out past the rover, or the rover itself when the view is right down on it.
pub fn pointed(play: &Play) -> Vec3 {
    let (game, (eye, forward)) = (&play.game, play.view);
    if forward.y < -0.7 && let Some((far, _)) = game.hull(eye, forward) {
        return eye + forward * far;
    }
    let past = (game.rover.pos - eye).dot(forward).max(0.0);
    let from = eye + forward * past;
    let far = tango_core::grime::cast(&game.world, from, forward, 14.0).map_or(7.0, |hit| hit.far);
    from + forward * far
}

/// The one button, as it goes down, stays down and comes up.
pub fn hands(play: &mut Play, tapped: bool, down: bool, dt: f32) {
    let device = usize::from(play.pad.active);
    if play.game.washer.out {
        // The wand follows the view, and the button is its trigger.
        play.game.hints.sprayed[device] |= down;
        return play.game.spray(Some(pointed(play)), down);
    }
    let task = play.game.arm.chompy.task;
    if tapped {
        if play.game.arm.held.is_none() {
            let at = match play.chomp.item {
                Some((i, None | Some(Balk::Heavy))) => {
                    play.game.hints.chomped[device] = true;
                    play.chomp.unloading = play.game.aboard(i) && !play.game.in_tow(i);
                    return play.game.arm.chompy.start(Task::Fetch(i));
                }
                Some((i, _)) => play.game.items[i].pos,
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
    if play.game.hammering() {
        // Held down, it hammers; a tap still sets the hammer down.
        *held += dt;
        let working = *held > HOLD;
        let mark = play.chomp.mark.filter(|_| down && working);
        if down || working {
            play.game.hints.hammered[device] |= mark.is_some_and(|m| m.reach);
            play.chomp.pressed = play.chomp.pressed.filter(|_| down);
            return play.game.hammer_at(mark);
        }
    } else if down {
        *held += dt;
        if *held > HOLD && task == Task::Carry {
            let forward = play.view.1;
            play.game.arm.chompy.start(Task::Swing(forward.x.atan2(-forward.z)));
        }
        return;
    }
    play.chomp.pressed = None;
    play.game.hints.laid[device] = true;
    match (task, play.chomp.spot) {
        (Task::Swing(_), _) => _ = play.game.claw_open(),
        (_, Some(spot)) => play.game.arm.chompy.start(Task::Lay(spot.point)),
        _ => play.say("NO ROOM ON THE RACK  look where else it should go"),
    }
}
