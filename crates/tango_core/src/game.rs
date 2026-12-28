// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One running game: the world, the player's rover, the clock and what the
//! rover has found. The window feeds it controls and draws it. Tests and
//! tools feed it the same controls with no window at all.

use crate::island;
use crate::rover::{Controls, Rover, RoverSave, RoverSpec, STEP};
use crate::world::World;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Island seconds per real second: a day lasts 48 minutes.
pub const TIME_RATE: f64 = 30.0;
pub const DAY: f64 = 86_400.0;
/// Yard charger power, W.
const CHARGER_W: f32 = 3600.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The rover reached a place for the first time.
    Found(usize),
    /// A hard knock, m/s.
    Knock(f32),
    Flooded,
    Recovered,
    ChargerOn,
    ChargerOff,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum JettyBattery {
    #[default]
    Depot,
    OnBoard,
    Installed,
}

pub const PACK_KG: f32 = 10.0;

pub struct Game {
    jetty_battery: JettyBattery,
    pub world: Arc<World>,
    pub rover: Rover,
    /// Island time in seconds since midnight of day 0.
    pub clock: f64,
    /// For each place, the island time it was first reached.
    pub found: Vec<Option<f64>>,
    /// Where the rover last stood safely on its wheels: position, heading.
    pub safe: (Vec2, f32),
    pub charging: bool,
    pub events: Vec<Event>,
    carry: f32,
    safe_timer: f32,
    knock_quiet: f32,
}

#[derive(Serialize, Deserialize)]
struct Save {
    #[serde(default)]
    jetty_battery: JettyBattery,
    version: u32,
    seed: u32,
    clock: f64,
    found: Vec<(String, f64)>,
    safe: ([f32; 2], f32),
    rover: RoverSave,
}

impl Game {
    pub fn new(seed: u32) -> Game {
        Self::in_world(Arc::new(World::new(seed)), island::START, island::START_HEADING)
    }

    pub fn in_world(world: Arc<World>, at: Vec2, heading: f32) -> Game {
        let rover = Rover::parked(RoverSpec::cooler(), &world, at, heading);
        Game {
            jetty_battery: JettyBattery::Depot,
            found: vec![None; world.places.len()],
            world,
            rover,
            // Day 3, 12:20.
            clock: 5060.0 * 60.0,
            safe: (at, heading),
            charging: false,
            events: Vec::new(),
            carry: 0.0,
            safe_timer: 0.0,
            knock_quiet: 0.0,
        }
    }

    pub fn jetty_battery(&self) -> JettyBattery {
        self.jetty_battery
    }

    fn set_battery(&mut self, next: JettyBattery) {
        // The pack rides inside the tub, centred between the axles.
        if self.jetty_battery == JettyBattery::OnBoard {
            self.rover.spec.mass -= PACK_KG;
        }
        if next == JettyBattery::OnBoard {
            self.rover.spec.mass += PACK_KG;
        }
        self.jetty_battery = next;
    }

    pub fn parked(&self) -> bool {
        let r = &self.rover;
        !r.flooded && r.vel.length() < 0.3 && r.grounded_wheels() >= 3 && r.up().y > 0.85
    }

    pub fn transfer_available(&self) -> bool {
        let here = Vec2::new(self.rover.pos.x, self.rover.pos.z);
        self.world.place_at(here).is_some_and(|i| {
            let p = &self.world.places[i];
            match self.jetty_battery {
                JettyBattery::Depot => p.kind == crate::world::PlaceKind::Depot,
                JettyBattery::OnBoard => p.name == island::JETTY,
                JettyBattery::Installed => false,
            }
        })
    }

    pub fn transfer(&mut self) -> bool {
        if !self.parked() || !self.transfer_available() {
            return false;
        }
        self.set_battery(match self.jetty_battery {
            JettyBattery::Depot => JettyBattery::OnBoard,
            JettyBattery::OnBoard => JettyBattery::Installed,
            JettyBattery::Installed => return false,
        });
        true
    }

    /// Minutes since midnight today.
    pub fn minute_of_day(&self) -> f32 {
        (self.clock.rem_euclid(DAY) / 60.0) as f32
    }
    pub fn day(&self) -> u32 {
        (self.clock / DAY) as u32
    }

    /// Advance by `dt` real seconds with the given controls held.
    pub fn tick(&mut self, input: &Controls, dt: f32) {
        self.carry += dt.min(0.25);
        while self.carry >= STEP {
            self.carry -= STEP;
            self.step(input);
        }
    }

    fn step(&mut self, input: &Controls) {
        let was_flooded = self.rover.flooded;
        self.rover.step(&self.world, input, STEP);
        self.clock += STEP as f64 * TIME_RATE;
        let r = &self.rover;
        if !r.pos.is_finite() || !r.vel.is_finite() {
            self.recover();
            return;
        }
        self.knock_quiet -= STEP;
        if r.knock > 1.8 && self.knock_quiet <= 0.0 {
            self.events.push(Event::Knock(r.knock));
            self.knock_quiet = 0.4;
        }
        if r.flooded && !was_flooded {
            self.events.push(Event::Flooded);
        }
        let here = Vec2::new(r.pos.x, r.pos.z);
        // Remember good footing every so often, for a recovery to return to.
        self.safe_timer += STEP;
        if self.safe_timer > 1.0 {
            self.safe_timer = 0.0;
            let dry = self.world.ground(here.x, here.y).water.is_none();
            if dry && r.grounded_wheels() == 4 && r.up().y > 0.85 && !r.flooded && r.vel.length() < 9.0 {
                self.safe = (here, r.heading());
            }
            if let Some(i) = self.world.place_at(here)
                && self.found[i].is_none()
            {
                self.found[i] = Some(self.clock);
                self.events.push(Event::Found(i));
            }
        }
        let at_charger = self
            .world
            .places
            .iter()
            .any(|p| {
                (p.charger || (p.name == island::JETTY && self.jetty_battery == JettyBattery::Installed))
                    && p.pos.distance(here) < p.radius
            })
            && self.parked()
            && (r.battery_wh < r.spec.battery_wh * 0.985 || self.charging && r.battery_wh < r.spec.battery_wh);
        if at_charger != self.charging {
            self.charging = at_charger;
            self.events.push(if at_charger { Event::ChargerOn } else { Event::ChargerOff });
        }
        if self.charging {
            let cap = self.rover.spec.battery_wh;
            self.rover.battery_wh = (self.rover.battery_wh + CHARGER_W * STEP / 3600.0).min(cap);
        }
    }

    /// Somebody fetches the rover back to where it last stood safely. It
    /// costs half an hour of island time and dries the machine out.
    pub fn recover(&mut self) {
        let (at, heading) = self.safe;
        let battery = self.rover.battery_wh;
        let odometer = self.rover.odometer;
        self.rover = Rover::parked(self.rover.spec.clone(), &self.world, at, heading);
        self.rover.battery_wh = if battery.is_finite() { battery } else { 0.0 };
        self.rover.odometer = odometer;
        self.clock += 30.0 * 60.0;
        self.events.push(Event::Recovered);
    }

    /// Put the rover somewhere on purpose (tools and tests, not play).
    pub fn place_rover(&mut self, at: Vec2, heading: f32) {
        let battery = self.rover.battery_wh;
        self.rover = Rover::parked(self.rover.spec.clone(), &self.world, at, heading);
        self.rover.battery_wh = battery;
        self.safe = (at, heading);
    }

    pub fn found_count(&self) -> usize {
        self.found.iter().flatten().count()
    }

    pub fn save(&self) -> String {
        let save = Save {
            version: 2,
            jetty_battery: self.jetty_battery,
            seed: self.world.seed,
            clock: self.clock,
            found: self
                .found
                .iter()
                .enumerate()
                .filter_map(|(i, t)| t.map(|t| (self.world.places[i].name.to_string(), t)))
                .collect(),
            safe: (self.safe.0.to_array(), self.safe.1),
            rover: self.rover.save(),
        };
        serde_json::to_string_pretty(&save).unwrap()
    }

    /// Returns to a saved moment. Fails, changing nothing, if the text is not
    /// a save of this island.
    pub fn load(&mut self, text: &str) -> Result<(), String> {
        let save: Save = serde_json::from_str(text).map_err(|e| format!("not a Tango save: {e}"))?;
        if !matches!(save.version, 1 | 2) || save.seed != self.world.seed {
            return Err("this save is from a different island".into());
        }
        if !Vec3::from(save.rover.pos).is_finite() {
            return Err("the save is damaged".into());
        }
        self.clock = save.clock;
        self.found = vec![None; self.world.places.len()];
        for (name, t) in &save.found {
            if let Some(i) = self.world.place_named(name) {
                self.found[i] = Some(*t);
            }
        }
        self.safe = (Vec2::from(save.safe.0), save.safe.1);
        self.set_battery(save.jetty_battery);
        self.rover.restore(&save.rover);
        // The old jetty ran downhill to the water. Lift older saves onto
        // the new deck and move any rover under the new post back to gravel.
        if save.version == 1 {
            let r = &mut self.rover;
            let at = Vec2::new(r.pos.x, r.pos.z);
            if let Some(jetty) = self.world.places.iter().find(|p| p.name == island::JETTY)
                && at.distance(jetty.pos) < 40.0
            {
                if self.world.obstacles.iter().any(|o| {
                    o.look == crate::world::Look::JettyCharger
                        && at.distance(Vec2::new(o.centre.x, o.centre.z)) < 0.85
                }) {
                    r.pos.x = jetty.pos.x;
                    r.pos.z = jetty.pos.y;
                    self.safe = (jetty.pos, r.heading());
                }
                let floor = self.world.height(r.pos.x, r.pos.z);
                r.pos.y = r.pos.y.max(floor + r.spec.ride_height());
            }
        }
        self.charging = false;
        self.events.clear();
        Ok(())
    }
}

/// A stand-in driver that works the same controls a player has. Automated
/// playtests use it to make real journeys.
pub struct Driver {
    pub path: Vec<Vec2>,
    pub next: usize,
    /// Speed it tries to hold, m/s.
    pub cruise: f32,
}

impl Driver {
    pub fn along(path: Vec<Vec2>, cruise: f32) -> Driver {
        Driver { path, next: 0, cruise }
    }

    pub fn to(world: &World, rover: &Rover, target: Vec2, cruise: f32) -> Driver {
        Self::along(world.route(Vec2::new(rover.pos.x, rover.pos.z), target), cruise)
    }

    pub fn arrived(&self) -> bool {
        self.next >= self.path.len()
    }

    pub fn controls(&mut self, rover: &Rover) -> Controls {
        let here = Vec2::new(rover.pos.x, rover.pos.z);
        let speed = rover.speed();
        let look = 1.6 + 0.45 * speed.abs();
        while self.next < self.path.len() {
            let last = self.next + 1 == self.path.len();
            if self.path[self.next].distance(here) < if last { 1.2 } else { look } {
                self.next += 1;
            } else {
                break;
            }
        }
        let Some(&target) = self.path.get(self.next) else {
            return Controls::default();
        };
        let to = target - here;
        let f = rover.forward();
        // Positive when the target is to the right of the nose.
        let off = (-f.z * to.x + f.x * to.y).atan2(f.x * to.x + f.z * to.y);
        let remaining = to.length() + (self.path.len() - self.next - 1) as f32 * 4.0;
        let want = (self.cruise * (1.0 - 0.65 * off.abs().min(1.0))).min(0.8 + remaining * 0.6);
        Controls {
            throttle: ((want - speed) * 0.9).clamp(-1.0, 1.0),
            steer: (off * 2.4).clamp(-1.0, 1.0),
            ..Default::default()
        }
    }
}
