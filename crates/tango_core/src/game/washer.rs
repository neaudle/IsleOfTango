// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pressure washer: a tank, a pump and a wand on a hose. Chompy takes
//! the wand in its beak and holds it on whatever the driver points at. The
//! jet is a straight line from the nozzle to the first thing in its way, and
//! does to that what water would: takes the dirt off a wall (`grime.rs`) or
//! the mud off the rover, rolls a loose thing along, and annoys anybody it
//! lands on. It pushes back a little.
//!
//! The tank fills from any water the rover stands in, from the hose at a
//! charging post, and slowly in the rain.

use super::{Event, Game};
use crate::chompy::Task;
use crate::game::events::GrimeEvent::{Uncovered, Washed};
use crate::grime::{self, Hit, On};
use crate::inspect;
use crate::loom::Wire;
use crate::people;
use glam::{Vec2, Vec3, Vec3Swizzles};

/// What the tank holds, litres.
pub const TANK: f32 = 12.0;
/// How fast a jet at full strength empties it, l/s.
const USES: f32 = 0.1;
/// How fast it fills from a ford, from a post, and in a downpour, l/s.
const DIPS: f32 = 0.9;
const TAP: f32 = 1.2;
const RAIN: f32 = 0.02;
/// What the pump draws, W.
pub const DRAW_W: f32 = 80.0;
/// How far the jet carries, m, and how far off it is still at its strongest.
pub const RANGE: f32 = 5.5;
const KEEN: f32 = 1.6;
/// How long it takes to clean a spot at its strongest, s.
const SCOURS: f32 = 0.13;
/// How hard it pushes, N.
const KICK: f32 = 12.0;
/// From the end of the boom to the end of the wand, m.
pub const WAND: f32 = 0.34;
/// What somebody pays to see a wall come up like new.
const PAYS: u32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Washer {
    /// Litres in the tank.
    pub water: f32,
    /// Chompy has the wand.
    pub out: bool,
    /// Where in the world it is pointed.
    pub aim: Option<Vec3>,
    /// The driver is squeezing the trigger.
    pub trigger: bool,
    /// How strong the jet is right now, 0 to 1.
    pub jet: f32,
    /// What it is landing on.
    pub hit: Option<Hit>,
    /// It is landing on the rover's own hull.
    pub own: bool,
    /// The tank is being filled.
    pub filling: bool,
    /// Dirt taken off since the wand came out, square metres.
    pub shifted: f32,
}

/// How wide the jet is once it has gone this far, from the middle out, m.
pub fn spread(far: f32) -> f32 {
    0.12 + 0.045 * far
}

/// How much of its strength it still has there.
fn keeps(far: f32) -> f32 {
    1.0 - 0.75 * ((far - KEEN) / (RANGE - KEEN)).clamp(0.0, 1.0)
}

impl Game {
    /// Give Chompy the wand, or have it put away.
    pub fn toggle_wand(&mut self) -> Result<(), &'static str> {
        if self.washer.out {
            self.stow_wand();
            return Ok(());
        }
        if let Some(why) = self.no_wand() {
            return Err(why);
        }
        self.washer.out = true;
        self.washer.shifted = 0.0;
        self.arm.chompy.start(Task::Wield(self.ahead()));
        Ok(())
    }

    /// Why Chompy cannot hold the wand, if it cannot.
    fn no_wand(&self) -> Option<&'static str> {
        if !self.rover.spec.washer {
            Some("NO PRESSURE WASHER ON THE LID")
        } else if self.arm.foot.is_none() {
            Some("NO CHOMPY TO HOLD THE WAND  it wants the crane")
        } else if self.arm.held.is_some() || self.arm.bite.is_some() {
            Some("CHOMPY HAS ITS MOUTH FULL")
        } else if !self.arm.chompy.on {
            Some("YOU HAVE THE ARM  give it back to Chompy first")
        } else if self.rover.tipped() || self.rover.flooded {
            Some("NOT LIKE THIS")
        } else {
            None
        }
    }

    fn stow_wand(&mut self) {
        self.washer = super::washer::Washer { water: self.washer.water, filling: self.washer.filling, ..Default::default() };
        if matches!(self.arm.chompy.task, Task::Wield(_)) {
            self.arm.chompy.start(Task::Rest);
        }
    }

    /// Somewhere out in front, for when nobody is pointing it.
    fn ahead(&self) -> Vec3 {
        self.rover.pos + self.rover.rot * Vec3::new(0.0, 0.5, -3.0)
    }

    /// Point the wand at something in the world, and squeeze or let go.
    pub fn spray(&mut self, at: Option<Vec3>, trigger: bool) {
        if self.washer.out {
            self.washer.aim = at.or(self.washer.aim);
            self.washer.trigger = trigger;
        }
    }

    /// The end of the wand and the way it points, in the world.
    pub fn nozzle(&self) -> (Vec3, Vec3) {
        let arm = &self.arm;
        let dir = (self.rover.rot * arm.regard).normalize_or(self.rover.forward());
        let beak = self.rover.pos + self.rover.rot * arm.along((arm.swing, arm.elev, arm.len), arm.bow, 1.0);
        (beak + dir * WAND, dir)
    }

    /// How far along a line from here it meets the rover's own hull, and out
    /// of which side of it, in the world.
    pub fn hull(&self, from: Vec3, dir: Vec3) -> Option<(f32, Vec3)> {
        let r = &self.rover;
        let back = r.rot.inverse();
        grime::slab(back * (from - r.pos) - r.spec.body_offset, back * dir, r.spec.body_half).map(|(far, face)| (far, r.rot * face))
    }

    /// The rover is standing in something it can fill the tank from.
    fn dipping(&self) -> bool {
        let at = self.rover.pos;
        let ground = self.world.ground(at.x, at.z);
        ground.water.is_some_and(|w| w > ground.height + 0.04 && at.y - w < 0.4)
    }

    pub(super) fn step_washer(&mut self) {
        self.rover.washing = 0.0;
        self.grime.age(self.clock);
        if !self.rover.spec.washer {
            if self.washer.out {
                self.stow_wand();
            }
            return;
        }
        let fills = if self.dipping() {
            DIPS
        } else if self.at_post() {
            TAP
        } else if self.world.hall_at(self.rover.pos.xz()).is_none() {
            RAIN * self.sky.rain
        } else {
            0.0
        };
        self.washer.filling = fills >= DIPS && self.washer.water < TANK;
        self.washer.water = (self.washer.water + fills * self.beat).min(TANK);
        if !self.washer.out {
            return;
        }
        if self.no_wand().is_some() {
            self.stow_wand();
            return;
        }
        let aim = self.washer.aim.unwrap_or_else(|| self.ahead());
        self.arm.chompy.task = Task::Wield(aim);
        // The pump picks up and runs down; the wand has to be up first.
        let strong = self.rover.vigour(Wire::Washer).clamp(0.0, 1.0);
        let going = self.washer.trigger && self.arm.chompy.since > 0.35 && self.washer.water > 0.0 && self.rover.powered(Wire::Washer);
        let want = if going { strong } else { 0.0 };
        self.washer.jet += (want - self.washer.jet) * (self.beat / 0.07).min(1.0);
        if !going && self.washer.jet < 0.02 || self.washer.water <= 0.0 {
            self.washer.jet = 0.0;
        }
        (self.washer.hit, self.washer.own) = (None, false);
        if going {
            self.rover.washing = DRAW_W;
        }
        if self.washer.jet > 0.0 {
            self.washer.water = (self.washer.water - USES * self.washer.jet * self.beat).max(0.0);
            self.play_jet();
        }
    }

    /// What a step of the jet does to whatever it lands on.
    fn play_jet(&mut self) {
        let (from, dir) = self.nozzle();
        let jet = self.washer.jet;
        self.rover.shove(from, dir * -KICK * jet);
        let mut hit = grime::cast(&self.world, from, dir, RANGE);
        // Its own hull, if it is pointed down past the lid.
        if let Some((far, normal)) = self.hull(from, dir).filter(|(far, _)| hit.is_none_or(|h| *far < h.far)) {
            hit = Some(Hit { at: from + dir * far, normal, far, on: On::Solid });
            self.washer.own = true;
            self.wear.mud = (self.wear.mud - 0.3 * jet * self.beat).max(0.0);
        }
        let reach = hit.map_or(RANGE, |h| h.far);
        // Anybody in the way gets it first.
        let along = |p: Vec3| {
            let t = (p - from).dot(dir).clamp(0.0, reach);
            (t, from + dir * t)
        };
        let mut wet: Option<(f32, usize)> = None;
        for (i, p) in self.people.iter().enumerate().filter(|(_, p)| p.outdoors() && p.pos.distance_squared(from) < 64.0) {
            let chest = p.pos + Vec3::Y * (0.6 * p.build.height);
            let (t, at) = along(chest);
            let hits = t > 0.0 && t < reach && at.xz().distance(chest.xz()) < 0.32 && (at.y - chest.y).abs() < 0.6 * p.build.height;
            if hits && wet.is_none_or(|(far, _)| t < far) {
                wet = Some((t, i));
            }
        }
        if let Some((far, i)) = wet {
            people::drench::drench(&mut self.people[i], from, jet * keeps(far) * self.beat);
            self.washer.own = false;
            self.washer.hit = Some(Hit { at: from + dir * far, normal: -dir, far, on: On::Solid });
            return;
        }
        for it in self.items.iter_mut().filter(|it| !it.carried && it.pos.distance_squared(from) < 40.0) {
            let (t, at) = along(it.pos);
            if t > 0.05 && at.distance(it.pos) < it.half.min_element() + spread(t) {
                it.shove(it.pos, dir * KICK * jet * keeps(t));
            }
        }
        self.washer.hit = hit;
        let Some(Hit { on: On::Wall(wall, at), far, .. }) = hit else { return };
        let scour = self.beat / SCOURS * jet * keeps(far);
        let rinsed = self.grime.rinse(&self.world, wall, at, spread(far), scour);
        self.washer.shifted += rinsed.came_off;
        if rinsed.done {
            self.thank_for_wall(wall.ob);
        }
        if rinsed.uncovered
            && let Some(place) = self.world.place_named(grime::SIGN_TO)
        {
            self.heard[place] = true;
            self.events.push(Event::Grime(Uncovered(place, wall.ob)));
        }
    }

    /// Whoever lives there sees what has been done, and says so.
    fn thank_for_wall(&mut self, ob: usize) {
        if let Some(who) = inspect::tenant(self, &self.world.obstacles[ob]) {
            self.people[who].make_up();
            self.put_in_book(who, PAYS);
            self.events.push(Event::Grime(Washed(who, ob)));
        }
    }

    /// Stand the rover square in front of the nearest wall worth washing, for
    /// tools and tests. Which wall it is.
    pub fn go_to_dirt(&mut self) -> Option<grime::Wall> {
        let (wall, at) = grime::worst_near(&self.world, self.rover.pos.xz())?;
        let to: Vec2 = self.world.obstacles[wall.ob].centre.xz() - at;
        self.place_rover(at, people::heading_to(to));
        Some(wall)
    }
}
