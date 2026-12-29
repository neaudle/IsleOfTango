// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's helper drone and the depot cooler's (`drone.rs`): when they
//! go up, what the claw does, and what comes of letting a part go over the
//! place on the rover where it belongs.

use super::{Event, Game};
use crate::bot::BAY;
use crate::cargo::{rack_centre, rover_solids};
use crate::drone::{Change, FILL_S, FULL_WH, Perch, Phase};
use crate::game::events::{BotEvent, CargoEvent};
use crate::kit::{Fitting, Mount, Spot, Turn};
use crate::rover::STEP;
use glam::{Vec2, Vec3, Vec3Swizzles};

/// How near its place a part has to be let go for the drone to clip it on, m.
const CLIPS: f32 = 0.4;
/// And how far above or below it, m.
const CLIPS_UP: f32 = 0.8;
/// Less than this and it stays on its perch to fill, 0..1.
const ENOUGH: f32 = 0.2;

impl Game {
    /// Send it up. Says why not if it will not go.
    pub fn launch_drone(&mut self) -> Result<(), &'static str> {
        if !self.kit.has(Fitting::Drone) {
            return Err("NO DRONE ON  the depot sells one");
        }
        if self.rover.flooded {
            return Err("THE DRONE'S PERCH IS UNDER WATER");
        }
        if self.drone.charge < ENOUGH {
            return Err("THE DRONE IS CHARGING  give it a moment");
        }
        if !self.drone.out() {
            self.drone.launch(&Perch::on(&self.rover));
        }
        Ok(())
    }

    /// Close its claw on what is under it, or let go of what it has. A light
    /// part let go over its place on the parked rover is bolted on there.
    pub fn drone_claw(&mut self) -> Result<Option<usize>, &'static str> {
        if self.drone.phase != Phase::Out || self.drone.dazed > 0.0 {
            return Ok(None);
        }
        if let Some(load) = self.drone.load {
            let place = self.drone_place(load.item);
            self.drone.let_go();
            self.record(Event::Cargo(CargoEvent::Released(load.item)));
            if let Some(spot) = place {
                self.put(load.item, spot)?;
            }
            return Ok(Some(load.item));
        }
        let held = self.arm.held.map(|h| h.item);
        let Some(i) = self.drone.under(&self.items).filter(|i| Some(*i) != held) else { return Ok(None) };
        self.drone.take(i, &mut self.items);
        self.took(i);
        Ok(Some(i))
    }

    /// Where on the rover the part in its claw would go if let go now.
    pub fn drone_place(&self, i: usize) -> Option<Spot> {
        use Fitting::*;
        let r = &self.rover;
        let it = &self.items[i];
        let fitting = Fitting::of(it.kind)?;
        // The rest are heavy, or go on under the body with the spanners.
        let clips = matches!(fitting, Rack | Screen | Lamps | Pennant | Pump | Gauge | Meters | Relays | Controller | Crane | Winch | Blower);
        if !clips || self.kit.wears(it.tag) || r.vel.length() > 0.3 || r.tipped() {
            return None;
        }
        let local = r.rot.inverse() * (it.pos - r.pos);
        if !fitting.movable() {
            // It is aimed from above, so its height matters less.
            let off = local - fitting.room(&r.spec).0;
            return (off.xz().length() < CLIPS && off.y.abs() < CLIPS_UP).then_some(Spot::On);
        }
        if !r.spec.over_lid(local) {
            return None;
        }
        let ahead = r.rot.inverse() * (it.rot * Vec3::NEG_Z);
        let turn = Turn::ALL.into_iter().max_by(|a, b| a.out().dot(ahead).total_cmp(&b.out().dot(ahead)))?;
        fitting.nearest(Mount::near(local - r.spec.body_offset, turn), &r.spec).map(Spot::At)
    }

    /// What it hangs over: where that is, which way it faces, and whether
    /// the claw has something to do there.
    pub fn drone_mark(&self) -> (Vec3, Vec3, bool) {
        let d = &self.drone;
        let (x, z) = (d.pos.x, d.pos.z);
        let ground = |x: f32, z: f32| self.world.height(x, z);
        let mut top = ground(x, z);
        let mut faces = Vec3::new(ground(x - 0.1, z) - ground(x + 0.1, z), 0.2, ground(x, z - 0.1) - ground(x, z + 0.1)).normalize_or(Vec3::Y);
        let mut over = |y: f32| {
            if y > top && y < d.pos.y {
                (top, faces) = (y, Vec3::Y);
            }
        };
        over(self.world.water_level(x, z));
        for ob in self.world.solids_near(x, z) {
            let q = ob.to_local(Vec3::new(x, ob.centre.y, z)).abs();
            if q.x < ob.half.x && q.z < ob.half.z {
                over(ob.centre.y + ob.half.y);
            }
        }
        let held = d.load.map(|l| l.item);
        let loose = self.items.iter().enumerate().filter(|(i, it)| Some(*i) != held && !it.carried && it.pos.distance_squared(d.pos) < 144.0);
        let boxes = loose.map(|(_, it)| (it.pos, it.rot, it.half));
        for (pos, rot, half) in boxes.chain(rover_solids(&self.rover).iter().map(|s| (s.centre, s.rot, s.half))) {
            let q = rot.inverse() * (Vec3::new(x, pos.y, z) - pos);
            if q.x.abs() < half.x && q.z.abs() < half.z {
                over(pos.y + half.y);
            }
        }
        let live = match held {
            Some(i) => self.drone_place(i).is_some(),
            None => d.under(&self.items).is_some(),
        };
        (Vec3::new(x, top, z), faces, live)
    }

    pub(super) fn fly_drones(&mut self) {
        self.fly_own();
        self.fly_the_depots();
    }

    fn fly_own(&mut self) {
        if !self.kit.has(Fitting::Drone) {
            if self.drone.out() {
                self.drone.dock();
            }
            return;
        }
        if !self.drone.out() {
            if self.drone.charge < 1.0 && self.rover.battery_wh > FULL_WH {
                self.drone.charge = (self.drone.charge + STEP / FILL_S).min(1.0);
                self.rover.battery_wh -= FULL_WH * STEP / FILL_S;
            }
            return;
        }
        let at = self.drone.pos.xz();
        let wind = if self.world.hall_at(at).is_some() {
            Vec2::ZERO
        } else {
            self.sky.wind * (0.4 + 0.8 * self.weather.gust(self.clock, at))
        };
        let (perch, solids) = (Perch::on(&self.rover), rover_solids(&self.rover));
        let change = self.drone.step(&self.world, &mut self.items, &solids, &perch, Vec3::new(wind.x, 0.0, wind.y), STEP);
        match change {
            Some(Change::Slipped(i)) => self.events.push(Event::Cargo(CargoEvent::Slipped(i))),
            Some(Change::Set(i)) => self.events.push(Event::Cargo(CargoEvent::Released(i))),
            Some(Change::Low | Change::Faint | Change::Knocked | Change::Landed) | None => {}
        }
    }

    /// Whether the depot's cooler has a dinner tin to fetch for itself.
    pub(super) fn drone_fetches(&self, tin: usize) -> bool {
        let Some(bot) = &self.bot else { return false };
        let item = self.tins[tin].item;
        bot.fetching == Some(item)
            || (self.tins[tin].full
                && bot.gave_up != Some(self.day())
                && bot.loading(self.minute_of_day(), self.day())
                && self.tin_shelved(tin) == Some(false))
    }

    /// Dinner goes from the depot's crate to the cooler's rack by air. If
    /// that comes to nothing Maro carries it over.
    fn fly_the_depots(&mut self) {
        let next = (0..self.tins.len()).find(|&t| self.drone_fetches(t)).map(|t| self.tins[t].item);
        let day = self.day();
        // Somebody else may have it by now.
        let going = self.bot.as_ref().and_then(|b| b.fetching);
        let there = (0..self.tins.len()).any(|t| going == Some(self.tins[t].item) && self.tin_shelved(t) == Some(false));
        let Some(bot) = &mut self.bot else { return };
        let perch = Perch::on(&bot.rover);
        let (world, items) = (&*self.world, &mut self.items);
        match bot.drone.phase {
            Phase::Home => {
                bot.drone.charge = (bot.drone.charge + STEP / FILL_S).min(1.0);
                if let Some(item) = next.filter(|_| bot.at().distance(BAY) < 3.0) {
                    bot.fetching = Some(item);
                    bot.drone.launch(&perch);
                }
            }
            Phase::Out => {
                let to = |item: usize, items: &[crate::cargo::Item]| rack_centre(&bot.rover) + bot.rover.up() * (items[item].half.y + 0.012);
                let done = match bot.fetching {
                    Some(_) if bot.drone.load.is_none() && !there => None,
                    Some(item) => {
                        let to = to(item, items);
                        bot.drone.fetch(world, items, item, to, bot.rover.vel, STEP)
                    }
                    None => Some(true),
                };
                if done == Some(false) {
                    return;
                }
                bot.drone.let_go();
                bot.drone.recall();
                let item = bot.fetching.take();
                if done.is_none() {
                    bot.gave_up = Some(day);
                } else if let Some(i) = item {
                    bot.glad = 2.5;
                    self.events.push(Event::Bot(BotEvent::Hoisted(i)));
                }
            }
            Phase::Homing => _ = bot.drone.go_home(world, items, &perch, Vec3::ZERO, STEP),
        }
    }
}
