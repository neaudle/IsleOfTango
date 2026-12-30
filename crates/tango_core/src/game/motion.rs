// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::events::CargoEvent::{FishedOut, Slipped};
use crate::game::events::FerryEvent::{Boarded, Landed, Sailed};
use crate::game::events::MotionEvent::{Dried, Flooded, Knock, Scuffed, Woke};
use super::{Event, Game, sun_height};
use crate::arm::ClawEvent;
use crate::cargo;
use crate::chompy::{self, Task};
use crate::ferry::{self, Ferry};
use crate::ledger::Deed;
use crate::people::{Bearing, Resident};
use crate::rover::{Air, Controls, STEP};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

impl Game {
    /// Is the rover standing on the ferry's deck?
    pub fn on_ferry(&self) -> bool {
        self.world.deck.as_ref().is_some_and(|d| ferry::aboard(d, self.rover.pos))
    }

    /// Real seconds that have gone by since the last physics step. Frames
    /// rarely land on a step, and something drawn where the step left it
    /// covers an uneven distance from one frame to the next.
    pub fn lead(&self) -> f32 {
        self.carry
    }

    /// Where to draw something this frame: carried on from the last step by
    /// its own velocity and, if it is riding the ferry, by the deck's.
    pub fn shown(&self, pos: Vec3, vel: Vec3) -> Vec3 {
        pos + (vel + self.deck_velocity(pos)) * self.carry
    }

    /// Somebody as drawn this frame, wherever in their turn it falls.
    pub fn shown_person(&self, p: &Resident) -> Bearing {
        let now = p.now(self.carry);
        Bearing { pos: self.shown(now.pos, Vec3::ZERO), ..now }
    }

    /// The same for something that turns as well.
    pub fn shown_pose(&self, pos: Vec3, rot: Quat, vel: Vec3, ang: Vec3) -> (Vec3, Quat) {
        (self.shown(pos, vel), (Quat::from_scaled_axis(ang * self.carry) * rot).normalize())
    }

    /// The player's rover as drawn this frame.
    pub fn shown_rover(&self) -> (Vec3, Quat) {
        let r = &self.rover;
        self.shown_pose(r.pos, r.rot, r.vel, r.ang)
    }

    /// How fast the ferry is carrying whatever stands at `p`, m/s.
    pub fn deck_velocity(&self, p: Vec3) -> Vec3 {
        match &self.world.deck {
            Some(deck) if self.ferry.way > 0.0 && ferry::aboard(deck, p) => {
                let v = self.ferry.velocity(deck);
                Vec3::new(v.x, 0.0, v.y)
            }
            _ => Vec3::ZERO,
        }
    }

    /// Move the ferry to where the timetable has it, and with it everything
    /// that is standing on its deck.
    pub fn sail(&mut self) {
        let start = self.events.len();
        self.move_ferry();
        self.note_since(start);
    }

    pub(super) fn move_ferry(&mut self) {
        let world = self.world.clone();
        let Some(deck) = &world.deck else {
            return;
        };
        let riding = |p: Vec3| ferry::aboard(deck, p);
        let rover = riding(self.rover.pos);
        let items: Vec<bool> = self.items.iter().map(|it| !it.carried && riding(it.pos)).collect();
        let people: Vec<bool> = self.people.iter().map(|p| p.outdoors() && riding(p.pos)).collect();
        let before = self.ferry;
        self.ferry = Ferry::at(self.minute_of_day());
        // What the pilot would want to know, if the rover is aboard.
        if rover && !self.riding {
            self.events.push(Event::Ferry(Boarded));
        }
        self.riding = rover;
        if rover && before.berth.is_some() && self.ferry.berth.is_none() {
            self.events.push(Event::Ferry(Sailed(self.ferry.eastbound)));
        }
        if let (true, Some(east)) = (rover, self.ferry.berth)
            && before.ramps[east as usize] > 0.0
            && self.ferry.ramps[east as usize] == 0.0
        {
            self.events.push(Event::Ferry(Landed(east)));
        }
        let facing = if self.ferry.eastbound { 0.0 } else { std::f32::consts::PI };
        for p in &mut self.people {
            if let Some((_, face)) = &mut p.station {
                *face = facing;
            }
        }
        let by = self.ferry.moor(deck);
        if by == Vec2::ZERO {
            return;
        }
        let by = Vec3::new(by.x, 0.0, by.y);
        if rover {
            self.rover.pos += by;
        }
        for (it, on) in self.items.iter_mut().zip(items) {
            if on {
                it.pos += by;
            }
        }
        for (p, on) in self.people.iter_mut().zip(people) {
            if on {
                p.pos += by;
                if let Some(body) = &mut p.body {
                    body.carry(by, deck);
                }
            }
            p.man_station(&world);
        }
    }

    pub(super) fn drive_arm(&mut self, input: &Controls) {
        self.arm.chompy.turned |= input.wrist != 0.0;
        match chompy::step(&mut self.arm, &self.world, &self.rover, &self.items, STEP) {
            chompy::Does::Close => {
                let after = self.arm.chompy.task;
                if let Some(i) = self.arm.close(&mut self.items, &self.rover) {
                    self.took(i);
                    self.arm.chompy.start(Task::Draw);
                } else {
                    // It got there, and there was nothing to close on.
                    self.arm.open();
                    let at = if let Task::Fetch(i) = after { self.items[i].pos } else { self.arm.grip(&self.rover) };
                    self.arm.chompy.start(Task::Miss(at));
                    self.arm.chompy.balked = true;
                }
            }
            chompy::Does::Open => _ = self.claw_open(),
            chompy::Does::Take => self.draw_from_bin(),
            chompy::Does::Clear => self.clear_of_bin(),
            chompy::Does::Drop => self.drop_in_bin(),
            chompy::Does::Blow => self.land_blow(),
            chompy::Does::Nothing => {}
        }
        let load = self.arm.held.and_then(|h| self.items.get(h.item)).map_or(0.0, |it| it.mass);
        self.arm.drive(&self.world, &self.rover, input, load, STEP);
    }

    /// What the weather is to the rover where it stands.
    fn air(&self) -> Air {
        let sun = sun_height(self.minute_of_day());
        let mut air = Air { light: sun - self.sky.gloom(), wet: self.sky.wet, rain: self.sky.rain };
        // Under a roof, or an umbrella and whoever has hold of it.
        if self.umbrellas.over_lens || self.world.hall_at(self.rover.pos.xz()).is_some() {
            air.rain = 0.0;
        }
        air
    }

    pub(super) fn move_rover_and_cargo(&mut self, input: &Controls) {
        let indoors = self.world.hall_at(self.rover.pos.xz()).is_some();
        // The tank is the kit's: a rover put down somewhere afresh has nothing in its own.
        self.rover.engine.fuel_ml = self.kit.fuel_ml;
        if self.beat > STEP {
            self.rest_rover_and_cargo(self.air());
        } else {
            self.push_rover_and_cargo(input);
        }
        // A second pack wired apart is the kit's to keep count of.
        if self.rover.spec.pack_apart() {
            self.kit.pack_wh = self.rover.apart_wh;
        }
        self.kit.fuel_ml = self.rover.engine.fuel_ml;
        self.wear.step(&self.rover, if indoors { 0.0 } else { self.sky.rain }, self.sky.wet, self.beat);
    }

    fn push_rover_and_cargo(&mut self, input: &Controls) {
        cargo::forces(&mut self.items, &self.world, &mut [&mut self.rover], STEP);
        self.pull_wagon();
        self.pull_winch();
        match self.arm.hold(&self.world, &mut self.rover, &mut self.items, STEP) {
            Some(ClawEvent::Slipped(i)) => self.events.push(Event::Cargo(Slipped(i))),
            Some(ClawEvent::Took(_) | ClawEvent::Tore) | None => {}
        }
        self.weigh_bin();
        let air = self.air();
        self.rover.hauling = self.arm.bite.filter(|_| input.reach != 0.0).map(|b| {
            let ahead = (Vec3::from(b.at) - self.rover.pos).dot(self.rover.forward());
            (-ahead * input.reach).signum()
        });
        if self.rover.hauling.is_none() {
            self.rover.hauling = self.winch_haul();
        }
        // Behind the truck on its rope, the wheels go round with it.
        if self.rover.hauling.is_none() {
            self.rover.hauling = self.truck.as_ref().and_then(crate::truck::Truck::hauls);
        }
        self.rover.step(&self.world, input, STEP, air);
        self.rover.also_draw(self.winch.draw_w);
        self.strike();
        cargo::integrate(&mut self.items, STEP);
        self.hitch.trundle(&self.items, &self.world);
    }

    pub(super) fn track_tip(&mut self) {
        self.over = if self.rover.tipped() && self.rover.vel.length() < 1.0 { self.over + self.beat } else { 0.0 };
        let over = self.over > 1.0;
        if over && !self.was_over {
            self.write_down(self.rover.pos.xz(), Deed::Tipped);
        }
        self.was_over = over;
    }

    pub(super) fn recover_lost_items(&mut self) {
        let dt = self.beat;
        for i in 0..self.items.len() {
            let it = &mut self.items[i];
            if it.carried {
                continue;
            }
            let lost = !it.pos.is_finite() || !it.vel.is_finite() || !it.rot.is_finite();
            let deep = self.world.water_level(it.pos.x, it.pos.z) > it.pos.y + 0.3;
            it.sunk = if deep { it.sunk + dt } else { 0.0 };
            // Somebody with a boat hook brings it back, eventually, unless
            // it was the sea's to begin with.
            if lost || it.sunk > 8.0 {
                if self.lost_at_sea(i) {
                    continue;
                }
                self.items[i].send_home();
                if self.arm.held.is_some_and(|h| h.item == i) {
                    self.arm.open();
                }
                self.events.push(Event::Cargo(FishedOut(i)));
            }
        }
    }

    pub(super) fn record_damage(&mut self, was_flooded: bool, was_damp: bool) {
        let r = &self.rover;
        self.knock_quiet -= self.beat;
        if r.knock > 1.8 && self.knock_quiet <= 0.0 {
            self.events.push(Event::Motion(Knock(r.knock)));
            self.knock_quiet = 0.4;
            if let Some(at) = r.knock_at
                && self.wear.knock(&r.spec, at, r.knock, self.clock, r.pos.xz())
            {
                self.events.push(Event::Motion(Scuffed));
            }
        }
        if r.flooded && !was_flooded {
            self.events.push(Event::Motion(Flooded));
        } else if was_flooded && !r.flooded && r.damp > 0.0 {
            self.events.push(Event::Motion(Woke));
        } else if was_damp && !was_flooded && r.damp == 0.0 {
            self.events.push(Event::Motion(Dried));
        }
    }
}
