// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Auklet, the depot's own cooler. It is the same machine as the player's
//! on the same wheels, without an arm and with nobody in it: a simple
//! controller that keeps to the roads. Every afternoon it takes a dinner
//! tin up the Saddle Road to the relay and brings yesterday's empty back.
//!
//! Nothing about its round is staged. It drives the real road on the real
//! physics, whatever is on its rack is a loose thing that can slide off,
//! and the two coolers are solid to each other. Its own small drone (`drone.rs`)
//! fetches the tin from the depot's crate. If it is held up, knocked
//! over or robbed on the way, the rest of its day follows from that.

use crate::cargo::{self, Item, Solid};
use crate::face::{self, Glyph, Mood, Sign};
use crate::game::Driver;
use crate::people::Resident;
use crate::rover::{Controls, GRAVITY, Rover, RoverSpec};
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

pub const NAME: &str = "Auklet";
/// Where it stands in the depot yard between rounds, and which way it faces.
pub const BAY: Vec2 = Vec2::new(2598.0, 2382.5);
pub const BAY_HEADING: f32 = 2.9;
/// Where it pulls up at the top of the Saddle Road, beside the relay.
pub const MAST_STOP: Vec2 = Vec2::new(2847.3, 1656.8);
/// Minutes of the day: when the depot starts loading it, when it leaves if
/// it has its tin, and when it gives up waiting and goes without.
pub const LOADING: f32 = 12.0 * 60.0 + 5.0;
pub const LEAVES: f32 = 12.0 * 60.0 + 30.0;
pub const LAST_CALL: f32 = 13.0 * 60.0;
/// The speed it tries to hold on the road, m/s. It is not in a hurry.
const CRUISE: f32 = 3.4;
/// Real seconds it stands at the top before starting down, at least and at most.
const TURNAROUND: (f32, f32) = (14.0, 120.0);
/// Real seconds it can be stranded before somebody from the depot fetches it.
const FETCHED_AFTER: f32 = 240.0;

/// Where it is in its day.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Leg {
    /// Standing in its bay in the yard.
    Depot,
    /// On the way up with dinner.
    Up,
    /// Stopped at the relay while the tins change over.
    Mast,
    /// On the way home.
    Down,
}

/// What is riding on its rack, as far as its round is concerned.
#[derive(Clone, Copy, Default, Debug)]
pub struct Load {
    /// A dinner on its way up.
    pub full: bool,
    pub empty: bool,
    /// An empty is still sitting on the shelf at the relay.
    pub empty_waiting: bool,
}

pub struct Bot {
    pub rover: Rover,
    pub leg: Leg,
    /// The day it last set out, so it goes once a day.
    pub run_day: Option<u32>,
    pub driver: Option<Driver>,
    /// Seconds it has been lying over.
    pub over: f32,
    /// The player's rover has been close enough to know it by.
    pub met: bool,
    /// A sign it is holding up in answer, and for how much longer.
    pub sign: Option<(Sign, f32)>,
    pub glad: f32,
    pub wince: f32,
    /// Seconds it has stood at the relay.
    waited: f32,
    /// Seconds it has waited behind the other rover.
    held_up: f32,
    /// Seconds of driving that got it nowhere, and of backing out of that.
    stuck: f32,
    backing: f32,
    back_steer: f32,
    side: f32,
    /// Seconds it has been stranded: over, drowned or going nowhere.
    stranded: f32,
    /// The last showing of the other rover's screen it answered.
    answered: u32,
    pub drone: crate::drone::Drone,
    /// What the drone has gone for, and the day it last came back without.
    pub fetching: Option<usize>,
    pub gave_up: Option<u32>,
}

#[derive(Serialize, Deserialize)]
pub struct BotSave {
    pub rover: crate::rover::RoverSave,
    pub leg: Leg,
    pub run_day: Option<u32>,
    pub waited: f32,
    #[serde(default)]
    pub met: bool,
}

impl Bot {
    pub fn parked(world: &World) -> Bot {
        // The depot's own cooler goes everywhere, so all four wheels pull.
        let mut spec = RoverSpec::cooler();
        spec.couple(true, true);
        Bot {
            rover: Rover::parked(spec, world, BAY, BAY_HEADING),
            leg: Leg::Depot,
            run_day: None,
            driver: None,
            over: 0.0,
            met: false,
            sign: None,
            glad: 0.0,
            wince: 0.0,
            waited: 0.0,
            held_up: 0.0,
            stuck: 0.0,
            backing: 0.0,
            back_steer: 0.0,
            side: 1.0,
            stranded: 0.0,
            answered: 0,
            drone: Default::default(),
            fetching: None,
            gave_up: None,
        }
    }

    pub fn at(&self) -> Vec2 {
        self.rover.pos.xz()
    }

    /// Standing still on its wheels at a stop, where somebody can load it.
    pub fn standing_at(&self, stop: Vec2) -> bool {
        self.driver.is_none() && self.at().distance(stop) < 3.0 && self.rover.vel.length() < 0.3 && self.rover.up().y > 0.85 && !self.rover.flooded
    }

    /// Is the depot loading it right now?
    pub fn loading(&self, minute: f32, day: u32) -> bool {
        self.leg == Leg::Depot && self.run_day != Some(day) && (LOADING..LAST_CALL).contains(&minute) && self.standing_at(BAY)
    }

    /// Is it stopped at the relay with its rack free to be changed over?
    pub fn at_mast(&self) -> bool {
        self.leg == Leg::Mast && self.standing_at(MAST_STOP)
    }

    /// Is this thing lying on its rack?
    pub fn carries(&self, it: &Item) -> bool {
        let local = self.rover.rot.inverse() * (it.pos - self.rover.pos);
        let h = self.rover.spec.body_half;
        !it.carried && local.x.abs() < h.x + 0.05 && local.z.abs() < h.z + 0.05 && local.y > 0.0 && local.y < h.y + 0.5 && it.vel.distance(self.rover.vel) < 1.0
    }

    pub fn save(&self) -> BotSave {
        BotSave { rover: self.rover.save(), leg: self.leg, run_day: self.run_day, waited: self.waited, met: self.met }
    }

    pub fn restore(&mut self, world: &World, s: &BotSave) {
        if !Vec3::from(s.rover.pos).is_finite() {
            return;
        }
        self.rover.restore(&s.rover);
        self.drone.dock();
        self.fetching = None;
        self.set_out(world, s.leg);
        self.run_day = s.run_day;
        self.waited = s.waited;
        self.met = s.met;
    }

    fn drive_to(&self, world: &World, to: Vec2) -> Driver {
        Driver::to(world, &self.rover, to, CRUISE)
    }

    /// Start a leg of the round from wherever it is standing.
    pub fn set_out(&mut self, world: &World, leg: Leg) {
        self.leg = leg;
        self.waited = 0.0;
        self.driver = match leg {
            Leg::Up => Some(self.drive_to(world, MAST_STOP)),
            Leg::Down => Some(self.drive_to(world, BAY)),
            Leg::Depot | Leg::Mast => None,
        };
    }

    /// Somebody from the depot has been out for it.
    fn fetch_home(&mut self, world: &World) {
        let battery = self.rover.battery_wh;
        self.rover = Rover::parked(self.rover.spec.clone(), world, BAY, BAY_HEADING);
        self.drone.dock();
        self.fetching = None;
        self.rover.battery_wh = battery;
        self.leg = Leg::Depot;
        self.driver = None;
        self.stranded = 0.0;
        self.over = 0.0;
    }

    /// Decide what to do next and work the controls for one step.
    /// `watched` is how far away the player's rover is: nothing is tidied
    /// away while somebody is close enough to see it.
    pub fn think(&mut self, world: &World, minute: f32, day: u32, load: Load, other: &Rover, dt: f32) -> Controls {
        self.glad = (self.glad - dt).max(0.0);
        self.wince = (self.wince - dt).max(0.0);
        self.sign = self.sign.and_then(|(s, t)| (t > dt).then_some((s, t - dt)));
        let r = &self.rover;
        self.over = if r.tipped() && r.vel.length() < 1.0 { self.over + dt } else { 0.0 };
        let going = self.driver.is_some();
        let helpless = r.flooded || r.tipped() || (going && self.stuck > 20.0);
        self.stranded = if helpless { self.stranded + dt } else { 0.0 };
        if self.stranded > FETCHED_AFTER && other.pos.distance(r.pos) > 60.0 {
            self.fetch_home(world);
        }
        if self.rover.flooded || self.rover.tipped() {
            return Controls::default();
        }
        match self.leg {
            Leg::Depot => {
                // Plugged in at its bay.
                let cap = self.rover.spec.battery_wh;
                self.rover.battery_wh = (self.rover.battery_wh + 600.0 * dt / 3600.0).min(cap);
                let due = self.run_day != Some(day) && (LEAVES..LAST_CALL + 60.0).contains(&minute);
                if due && ((load.full && !self.drone.out()) || minute >= LAST_CALL) {
                    self.run_day = Some(day);
                    self.set_out(world, Leg::Up);
                }
            }
            Leg::Up | Leg::Down => {
                if self.driver.as_ref().is_none_or(|d| d.arrived()) {
                    self.driver = None;
                    self.waited = 0.0;
                    self.leg = if self.leg == Leg::Up { Leg::Mast } else { Leg::Depot };
                }
            }
            Leg::Mast => {
                self.waited += dt;
                // Off again once dinner is off the rack and the empty is on it.
                let changed_over = !load.full && (load.empty || !load.empty_waiting);
                if (changed_over && self.waited > TURNAROUND.0) || self.waited > TURNAROUND.1 {
                    self.set_out(world, Leg::Down);
                }
            }
        }
        let Some(driver) = &mut self.driver else {
            return Controls { handbrake: true, ..Default::default() };
        };
        let r = &self.rover;
        let mut c = driver.controls(r);
        let speed = r.speed();
        // The other cooler is in the road ahead: stop short of it, give it a
        // moment, then pull out round it.
        let f = r.forward();
        let to = other.pos - r.pos;
        // Measured along the line it means to drive, so a bend in the road
        // neither hides what is on it nor shows what is beside it.
        let (mut ahead, mut aside) = (f32::MAX, f32::MAX);
        let (mut from, mut gone) = (r.pos.xz(), 0.0);
        for &p in driver.path.iter().skip(driver.next) {
            let leg = p - from;
            let len = leg.length();
            if len > 1e-3 {
                let t = ((other.pos.xz() - from).dot(leg) / (len * len)).clamp(0.0, 1.0);
                let off = (other.pos.xz() - (from + leg * t)).length();
                if off < aside {
                    (ahead, aside) = (gone + len * t, off);
                }
            }
            gone += len;
            from = p;
            if gone > 8.0 {
                break;
            }
        }
        // Once stopped for it, it stays stopped until there is clear room.
        let (reach, width) = if self.held_up > 0.0 { (3.4, 1.0) } else { (1.6 + speed.max(0.0) * 0.9, 0.8) };
        let in_the_way = to.dot(f) > 0.0 && ahead < reach && aside < width && to.y.abs() < 1.0;
        if in_the_way && self.held_up >= 0.0 {
            self.held_up += dt;
            c.throttle = (-speed * 0.9).clamp(-1.0, 1.0);
            if self.held_up > 3.5 {
                // Back off for room to turn, then out past its side and on
                // beyond it before coming back to the line of the road.
                let right = Vec2::new(-f.z, f.x).normalize_or_zero();
                let pass = if to.xz().dot(right) > 0.0 { -1.0 } else { 1.0 };
                let beside = other.pos.xz() + right * pass * 1.8;
                let at = driver.next.min(driver.path.len());
                let on = f.xz().normalize_or_zero();
                // It steers for a point a good way ahead and so cuts every
                // corner: aim well wide, or the wheels hook.
                driver.path.insert(at, beside + on * 2.2);
                driver.path.insert(at, beside + on * 0.4);
                self.backing = 1.2;
                self.back_steer = 0.0;
                // Committed: it goes, and nudges past if it has to.
                self.held_up = -7.0;
            }
            return c;
        }
        self.held_up = if self.held_up < 0.0 { (self.held_up + dt).min(0.0) } else { 0.0 };
        // Pushing against something and getting nowhere: back off and come
        // at it from one side, then the other.
        if self.backing > 0.0 {
            self.backing -= dt;
            return Controls { throttle: -0.7, steer: self.back_steer, ..Default::default() };
        }
        if c.throttle > 0.3 && r.vel.length() < 0.15 {
            self.stuck += dt;
            if self.stuck % 6.0 > 2.5 && (self.stuck - dt) % 6.0 <= 2.5 {
                self.backing = 1.3;
                self.side = -self.side;
                self.back_steer = self.side;
            }
        } else if speed > 0.6 {
            self.stuck = 0.0;
        }
        c
    }

    /// What its eyes are doing.
    pub fn mood(&self, real: f64) -> Mood {
        let r = &self.rover;
        if r.flooded {
            Mood::Out
        } else if r.tipped() {
            Mood::Dizzy
        } else if self.wince > 0.0 {
            Mood::Wince
        } else if self.glad > 0.0 {
            Mood::Glad
        } else if self.leg == Leg::Depot && self.driver.is_none() && r.battery_wh < r.spec.battery_wh {
            Mood::Drowsy
        } else if (real + 1.7).rem_euclid(5.1) < 0.13 {
            Mood::Blink
        } else {
            Mood::Calm
        }
    }

    /// The lamps lit on its screen, as somebody facing it sees them. Its
    /// eyes go to the nearest of the other rover and the people in front.
    pub fn glyph(&self, real: f64, other: &Rover, people: &[Resident]) -> Glyph {
        if let Some((sign, _)) = self.sign {
            return face::sign_glyph(sign);
        }
        let r = &self.rover;
        let look = people
            .iter()
            .filter(|p| p.outdoors())
            .map(|p| p.pos)
            .chain([other.pos])
            .map(|at| r.rot.inverse() * (at - r.pos))
            .filter(|local| local.z < -0.3 && local.length() < crate::people::READ_RANGE)
            .min_by(|a, b| a.length().total_cmp(&b.length()))
            .map_or(0, |local| if local.x.abs() < 0.35 * local.z.abs() { 0 } else { -local.x.signum() as i32 });
        face::eyes(self.mood(real), look)
    }

    /// The other rover is showing a sign where this one can see it: answer
    /// in kind. It knows hello, and it knows when it is being thanked. A
    /// question it can only hand straight back.
    pub fn read(&mut self, other: &Rover, sign: Sign, serial: u32) -> bool {
        let to = self.rover.pos - other.pos;
        let near = to.length();
        let facing = other.forward().dot(to) > 0.3 * near;
        if serial == self.answered || near > crate::people::READ_RANGE || !facing || self.rover.tipped() || self.rover.flooded {
            return false;
        }
        self.answered = serial;
        match sign {
            Sign::Eyes => return false,
            Sign::Hello => self.sign = Some((Sign::Hello, 2.6)),
            Sign::Thanks => self.glad = 2.6,
            Sign::Ask => self.sign = Some((Sign::Ask, 2.6)),
            // It has no charge to spare and no hands to give it with.
            Sign::Low => return false,
        }
        true
    }

    /// The other rover said something with its body or its lamps where
    /// this one could see: a hello for a hello, and gladness for a nod.
    pub fn hailed(&mut self, other: &Rover, gesture: crate::gesture::Gesture) -> bool {
        use crate::gesture::Gesture;
        if !gesture.seen(other, self.rover.pos) || self.rover.tipped() || self.rover.flooded {
            return false;
        }
        match gesture {
            Gesture::Wiggle | Gesture::Flash => self.sign = Some((Sign::Hello, 2.6)),
            Gesture::Nod => self.glad = 2.6,
        }
        true
    }
}

/// The outside of a cooler as another one meets it: the tub and the wheels
/// that stand out beside it.
fn hull(r: &Rover) -> Solid {
    let (o, h) = r.spec.hull();
    let low = r.spec.wheels[0].attach.y - r.spec.strut - r.spec.wheel_radius * 0.6;
    let top = o.y + h.y;
    let wide = r.spec.wheels[0].attach.x.abs() + 0.035;
    Solid { centre: r.pos + r.rot * Vec3::new(o.x, (top + low) * 0.5, o.z), rot: r.rot, half: Vec3::new(wide, (top - low) * 0.5, h.z + 0.02), rail: None }
}

/// Two coolers are solid to each other: each one's corners and wheels
/// against the other's hull. Returns how hard they came together, m/s.
pub fn collide(a: &mut Rover, b: &mut Rover) -> f32 {
    if a.pos.distance(b.pos) > 2.2 {
        return 0.0;
    }
    let mut hardest = 0.0f32;
    let m = a.spec.mass.min(b.spec.mass);
    let mut dig = |a: &mut Rover, b: &mut Rover| {
        let other = hull(b);
        for (at, &point) in cargo::rover_points(a).iter().take(cargo::WHEELS.end).enumerate() {
            if let Some((p, n, depth)) = cargo::rover_contact(a, at, point, &other) {
                let rel = a.point_vel(p) - b.point_vel(p);
                hardest = hardest.max(-rel.dot(n));
                let f = cargo::press(m * 1500.0, m * 26.0, 0.45, depth, n, rel, m * GRAVITY * 20.0, None);
                a.shove(p, f);
                b.shove(p, -f);
            }
        }
    };
    dig(a, b);
    dig(b, a);
    hardest
}
