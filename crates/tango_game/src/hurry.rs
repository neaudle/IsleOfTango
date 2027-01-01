// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Letting the time go by, for as long as the button is held. The island is
//! not told: it takes its ordinary steps, as many to a frame as there is
//! time for (`tango_core::game::wait`). It stops when the button comes up, or
//! by itself when something at the rover wants its driver.

use crate::Play;
use bevy::prelude::*;
use std::time::Instant;
use tango_core::game::wait::{Call, Event, Stop};
use tango_core::rover::Controls;

/// Shorter presses consult the clock or choose a stop, s.
const MEANT: f32 = 0.3;
/// How many times as fast at the most: an island hour goes by in a second.
const MOST: f32 = 120.0;
/// How long it takes to get there, and to come back out of it, s.
const GATHERS: f32 = 1.6;
const EASES: f32 = 0.35;
/// What a frame may spend on it, s. A slower computer lets time by more slowly.
const SPENDS: f32 = 0.02;
/// How long the almanac stays up after the button, s.
const LINGERS: f32 = 2.6;
/// A rover moved this far has been shoved, m.
const SHOVED: f32 = 0.3;

#[derive(Clone, Copy, Debug)]
pub enum Wake {
    Reached(Event),
    Call(Call),
    Moved,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Hurry {
    /// How long the button has been down, s.
    held: f32,
    /// 0 at the ordinary pace .. 1 flat out.
    pace: f32,
    /// How things stood with the rover when it began.
    began: Option<(Vec3, Option<Call>)>,
    /// Something came up. The button has to be let go of before it goes on.
    pub woken: bool,
    pub stop: Option<Stop>,
    pub wake: Option<Wake>,
    // A second short press pages forward. A hold always runs to the
    // displayed choice, so do not page until the button comes back up.
    page: bool,
    /// Seconds the almanac has left on the screen.
    pub shows: f32,
}

impl Hurry {
    /// The button is down for it.
    pub fn asked(&self) -> bool {
        self.held > MEANT && !self.woken
    }

    /// Time is going by faster than it should.
    pub fn on(&self) -> bool {
        self.pace > 0.0
    }
}

/// Close the almanac on the map or menu without treating it as a tap.
pub fn cancel(play: &mut Play) {
    play.hurry.page = false;
    ask(play, false, 1.0);
    play.hurry = Hurry::default();
}

/// The button, once a frame.
pub fn ask(play: &mut Play, down: bool, dt: f32) {
    // At the wheel it has to have come to a stand first.
    let rolling = play.at_the_wheel() && play.game.rover.vel.length() > 0.1;
    let h = &mut play.hurry;
    let was = h.on();
    if h.shows <= 0.0 {
        h.stop = None;
        h.wake = None;
        h.page = false;
    }
    if down && h.held == 0.0 {
        h.page = h.shows > 0.0 && !was && h.wake.is_none();
        h.wake = None;
    }
    if !down && h.page && h.held > 0.0 && h.held <= MEANT {
        h.stop = play.game.next_stop(h.stop.map_or(play.game.clock, |s| s.clock));
    }
    // Normal time can reach a close target while the button is winding up.
    if let Some(stop) = h.stop.filter(|s| s.clock <= play.game.clock) {
        h.stop = None;
        h.wake = Some(Wake::Reached(stop.event));
        h.woken = down;
        h.page = false;
    }
    h.held = if down { h.held + dt } else { 0.0 };
    h.woken &= down;
    h.shows = if down || h.page {
        if h.stop.is_some() { 6.0 } else { LINGERS }
    } else {
        (h.shows - dt).max(0.0)
    };
    h.page &= down;
    h.pace = if h.asked() && (was || !rolling) { (h.pace + dt / GATHERS).min(1.0) } else { (h.pace - dt / EASES).max(0.0) };
    let on = h.on();
    if on && !was {
        h.began = Some((play.game.rover.pos, play.game.call()));
    } else if !on && h.began.take().is_some() {
        // Whoever was being watched may be long gone.
        if let Some(cinema) = play.cinema.as_mut().filter(|c| !c.pinned) {
            *cinema = tango_core::cinema::Director::new(&play.game);
        }
    }
    play.game.arm.chompy.nap = on;
}

/// A frame of it. False if time is only passing as it always does.
pub fn run(play: &mut Play, dt: f32) -> bool {
    if !play.hurry.on() {
        return false;
    }
    let start = Instant::now();
    let input = Controls { handbrake: true, ..default() };
    let mut left = dt * (1.0 + (MOST - 1.0) * play.hurry.pace * play.hurry.pace);
    while left > 0.0 {
        let step = left.min(1.0 / 60.0);
        play.game.tick(&input, step);
        left -= step;
        if let Some(why) = comes_up(play) {
            play.hurry.stop = None;
            play.hurry.wake = Some(why);
            play.game.arm.chompy.nap = false;
            (play.hurry.woken, play.hurry.pace) = (true, 0.0);
            break;
        }
        // A playtest gets the same island however long it takes.
        if play.fixed_dt.is_none() && start.elapsed().as_secs_f32() > SPENDS {
            break;
        }
    }
    true
}

/// Whether something has happened at the rover since this began.
fn comes_up(play: &Play) -> Option<Wake> {
    let (stood, call) = play.hurry.began?;
    if let Some(now) = play.game.call().filter(|now| Some(*now) != call) {
        return Some(Wake::Call(now));
    }
    if play.game.rover.pos.distance(stood) > SHOVED {
        return Some(Wake::Moved);
    }
    let stop = play.hurry.stop?;
    (play.game.clock >= stop.clock).then_some(Wake::Reached(stop.event))
}
