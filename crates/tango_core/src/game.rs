// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One running game: the world, the player's rover, the clock and what the
//! rover has found. The window feeds it controls and draws it. Tests and
//! tools feed it the same controls with no window at all.

pub mod accessory;
mod bench;
pub use bench::NO_SPANNERS;
mod community;
mod deliveries;
mod drone;
pub mod events;
pub use events::Event;
mod exploration;
mod hitch;
mod history;
mod kit;
mod loom;
mod motion;
mod save;
mod service;
pub mod shelves;
pub mod stores;
mod tracks;
mod weld;
mod winch;

use crate::game::events::CargoEvent::{PickedUp, Released, Took};
use crate::game::events::MotionEvent::Recovered;
use crate::arm::Arm;
use crate::cargo::{Item, ItemKind};
use crate::face::{self, Face, Glyph, Mood, Sign};
use crate::ferry::Ferry;
use crate::island;
use crate::people::{self, Chore, Errand, Resident, Spot, Stage};
use crate::walls::Hole;
use crate::rover::{Controls, Rover, RoverSpec, STEP};
use crate::setup::Setup;
use crate::wear::{Keepsake, Wear};
use crate::weather::{self, Sky, Weather};
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;

/// Sun height at which outdoor lamps switch on.
pub const DUSK: f32 = 0.12;
/// Sun height above the horizon (-1..1) for a minute of the day.
pub fn sun_height(minute: f32) -> f32 {
    // Noon at 13:00 local, a long northern summer day.
    let phase = (minute / 1440.0 - 13.0 / 24.0) * std::f32::consts::TAU;
    0.42 + 0.58 * phase.cos() - 0.18
}

/// Island seconds per real second: a day lasts 48 minutes.
pub const TIME_RATE: f64 = 30.0;
pub const DAY: f64 = 86_400.0;
/// How close the rover has to come to a signpost to take in its boards, m.
pub const SIGN_READ: f32 = 14.0;

/// One of the two dinner tins that go up to the relay and come back.
#[derive(Clone, Copy, Debug)]
pub struct Tin {
    pub item: usize,
    /// Dinner is in it.
    pub full: bool,
    /// When it next changes: eaten at the relay, or filled at the depot.
    turns: Option<f64>,
}

// Use the same file list for live fields and their saved counterparts.
// Build each field before moving the world into Game. No section can
// depend on another having already started.
macro_rules! sections {
    ($($name:ident $file:literal,)*) => {
        pub struct Game {
            $(pub $name: save::$name::State,)*
            unrecognized_sections: save::Unrecognized,
            pub world: Arc<World>,
            pub rover: Rover,
            pub arm: Arm,
            /// Every loose thing on the island.
            pub items: Vec<Item>,
            /// Everybody who lives here, and what each is waiting on.
            pub people: Vec<Resident>,
            pub errands: Vec<Errand>,
            /// Island time in seconds since midnight of day 0.
            pub clock: f64,
            /// For each place, the island time it was first reached.
            pub found: Vec<Option<f64>>,
            /// Places a signpost or resident has named, whether or not the rover has been.
            pub heard: Vec<bool>,
            /// Where the rover last stood safely on its wheels: position, heading.
            pub safe: (Vec2, f32),
            /// First good footing below a steep drop, while the tow still leads uphill.
            landing: Option<Vec2>,
            pub charging: bool,
            pub events: Vec<Event>,
            /// The screen on the rover's nose.
            pub face: Face,
            /// What the rover is saying with its body and its lamps.
            pub body: crate::gesture::Body,
            pub tins: Vec<Tin>,
            /// Where the ferry is on its timetable right now.
            pub ferry: Ferry,
            /// What there is for anybody to carry about right now.
            pub chores: Vec<Chore>,
            /// The weather over the whole map, and the sky over the rover as of
            /// the last second.
            pub weather: Weather,
            pub sky: Sky,
            bot_sky: Sky,
            /// Every board wall that has been gone through, mended or not.
            pub holes: Vec<Hole>,
            /// Where a wall has each keeper going right now, and whether it will
            /// not wait for the weather or the hour.
            pub tasks: Vec<Option<(Spot, bool)>>,
            /// Who is sore at the rover over a hole, and where the hole is.
            pub sore: Vec<Option<Vec3>>,
            /// What the rover's body shows of where it has been.
            pub wear: Wear,
            /// How the driver has the rover set up.
            pub setup: Setup,
            /// A strut or an axle is still creeping to where the spanner put it.
            pub fitting: bool,
            /// How it was set up when the spanners last came off the post.
            bench_from: Option<Setup>,
            /// Everything anybody has to show, and what of it they would show
            /// the rover right now.
            pub sights: Vec<people::Sight>,
            open_sights: Vec<people::Sight>,
            /// Who has a keepsake to give the rover and has not given it yet.
            owed: Vec<(usize, Keepsake)>,
            was_over: bool,
            /// Where each tin stands on each shelf, and where to stand to reach it:
            /// depot then relay, by tin.
            shelves: [Vec<(Vec3, Vec2)>; 2],
            jetty_power: bool,
            /// The rover was on the ferry's deck at the last step.
            riding: bool,
            carry: f32,
            survey_timer: f32,
            knock_quiet: f32,
            /// Seconds the rover has been lying over.
            over: f32,
            /// Seconds it has spent spinning its wheels and getting nowhere.
            pub bogged: f32,
        }

        impl Game {
            pub fn new(seed: u32) -> Game {
                Self::in_world(Arc::new(World::new(seed)), island::START, island::START_HEADING)
            }

            /// A game on this island. What moves on it is its own, so two games
            /// on one island do not drive in each other's ruts.
            pub fn in_world(world: Arc<World>, at: Vec2, heading: f32) -> Game {
                let world = Arc::new(world.apart());
                let rover = Rover::parked(RoverSpec::cooler(), &world, at, heading);
                // Day 3, 12:20.
                let clock: f64 = 5060.0 * 60.0;
                world.set_tide(crate::tide::level(clock));
                let (mut people, errands) = if world.places.is_empty() { (Vec::new(), Vec::new()) } else { island::people(&world) };
                let ferry = Ferry::at((clock.rem_euclid(DAY) / 60.0) as f32);
                if let Some(deck) = &world.deck {
                    ferry.moor(deck);
                }
                for p in &mut people {
                    p.man_station(&world);
                }
                people::settle(&mut people, &errands, &world, clock);
                let lived_in = !world.places.is_empty();
                let items = if lived_in { island::stock(&world) } else { Vec::new() };
                let tins: Vec<usize> = island::TINS.iter().filter_map(|tag| island::tagged(&items, tag)).collect();
                let shelf = |mast: bool| (0..tins.len()).map(|t| island::tin_shelf(&world, mast, t)).collect::<Vec<_>>();
                let mut game = Game {
                    $($name: save::$name::new(&world, clock),)*
                    unrecognized_sections: Default::default(),
                    weather: Weather::new(world.seed),
                    sky: Sky::FAIR,
                    bot_sky: Sky::FAIR,
                    holes: Vec::new(),
                    tasks: Vec::new(),
                    sore: Vec::new(),
                    wear: Wear::worn(&rover.spec),
                    setup: Setup::default(),
                    fitting: false,
                    bench_from: None,
                    sights: island::sights(&world),
                    open_sights: Vec::new(),
                    owed: Vec::new(),
                    was_over: false,
                    ferry,
                    shelves: [shelf(false), shelf(true)],
                    // The first is on the depot's crate with dinner in it, the second empty at the relay.
                    tins: tins.iter().enumerate().map(|(t, &item)| Tin { item, full: t == 0, turns: None }).collect(),
                    chores: Vec::new(),
                    people,
                    errands,
                    over: 0.0,
                    bogged: 0.0,
                    found: vec![None; world.places.len()],
                    heard: vec![false; world.places.len()],
                    items,
                    arm: Arm::stock(&rover),
                    world,
                    rover,
                    clock,
                    safe: (at, heading),
                    landing: None,
                    charging: false,
                    events: Vec::new(),
                    face: Face::default(),
                    body: Default::default(),
                    jetty_power: false,
                    riding: false,
                    carry: 0.0,
                    survey_timer: 0.0,
                    knock_quiet: 0.0,
                };
                // A bare proving ground keeps its dry day: weather belongs to the island.
                if !lived_in {
                    game.weather.forced = Some(Sky::FAIR);
                }
                game.step_drift();
                game.keep_kit();
                game.look_up();
                game.take_stock(true);
                game
            }
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/sections.rs"));

impl Game {
    /// The first item of a kind, if the island has one.
    pub fn item_of(&self, kind: ItemKind) -> Option<usize> {
        self.items.iter().position(|it| it.kind == kind)
    }

    /// Is this thing riding with the rover: on the rack, in the claw or in
    /// the wagon behind?
    pub fn aboard(&self, item: usize) -> bool {
        let it = &self.items[item];
        let local = self.rover.rot.inverse() * (it.pos - self.rover.pos);
        self.arm.held.is_some_and(|held| held.item == item)
            || (!it.carried && self.rover.spec.over_lid(local) && it.vel.distance(self.rover.vel) < 1.0)
            || self.in_tow(item)
    }

    /// Close the claw on whatever it is around.
    pub fn claw_close(&mut self) -> Option<usize> {
        let grip = self.arm.grip(&self.rover);
        for item in self.tins.iter().map(|t| t.item).collect::<Vec<_>>() {
            if self.items[item].pos.distance(grip) < 0.15 {
                self.reach_for(item);
            }
        }
        let took = self.arm.close(&mut self.items, &self.rover);
        if let Some(i) = took {
            self.took(i);
        } else {
            // Nothing loose in it: the fingers set into the island itself.
            self.arm.bite(&self.world, &self.rover);
        }
        took
    }

    /// The crane or the drone has just taken hold of this.
    fn took(&mut self, i: usize) {
        self.record(Event::Cargo(Took(i)));
        // A thing nobody sent for is known the first time it is picked up.
        if let Some(e) = self.errands.iter().position(|e| e.item == i && !e.known) {
            self.errands[e].known = true;
            self.events.push(Event::Cargo(PickedUp(e)));
        }
    }

    /// Open the claw.
    pub fn claw_open(&mut self) -> Option<usize> {
        let dropped = self.arm.open();
        if let Some(i) = dropped {
            self.record(Event::Cargo(Released(i)));
        }
        dropped
    }

    /// What a question on the screen would be about: the first thing aboard
    /// that somebody is still without.
    pub fn in_question(&self) -> Option<usize> {
        let unsettled = |i: &usize| {
            self.addressed(*i).is_some() || self.tin_for(*i).is_some() || self.runs.of(*i).is_some_and(|r| r.packed) || (self.items[*i].kind == ItemKind::Battery && !self.jetty_power) || (self.items[*i].kind == ItemKind::Boards && self.wants_boards().is_some())
        };
        (0..self.items.len()).filter(|&i| self.aboard(i)).find(unsettled)
    }

    /// How the machine is getting on, for its eyes.
    pub fn mood(&self) -> Mood {
        let r = &self.rover;
        let real = self.clock / TIME_RATE;
        if r.flooded {
            Mood::Out
        } else if r.tipped() {
            Mood::Dizzy
        } else if self.face.wince > 0.0 || self.arm.strain > 0.9 {
            Mood::Wince
        } else if self.face.glad > 0.0 {
            Mood::Glad
        } else if r.battery_wh <= 0.0 || self.charging {
            Mood::Drowsy
        } else if real.rem_euclid(4.3) < 0.13 {
            Mood::Blink
        } else {
            Mood::Calm
        }
    }

    /// The lamps lit on the screen right now, as somebody facing it sees them.
    pub fn face_glyph(&self) -> Glyph {
        if !self.kit.has(crate::kit::Fitting::Screen) {
            return Glyph::default();
        }
        if self.face.sign != Sign::Eyes {
            return face::sign_glyph(self.face.sign);
        }
        // The eyes go to whoever is standing nearest in front.
        let r = &self.rover;
        let look = self
            .people
            .iter()
            .filter(|p| p.outdoors())
            .map(|p| r.rot.inverse() * (p.pos - r.pos))
            .filter(|local| local.z < -0.3 && local.length() < people::READ_RANGE)
            .min_by(|a, b| a.length().total_cmp(&b.length()))
            .map_or(0, |local| if local.x.abs() < 0.35 * local.z.abs() { 0 } else { -local.x.signum() as i32 });
        face::eyes(self.mood(), look)
    }

    pub fn parked(&self) -> bool {
        let r = &self.rover;
        !r.flooded && r.vel.length() < 0.3 && r.grounded_wheels() >= 3 && r.up().y > 0.85
    }

    /// Minutes since midnight today.
    pub fn minute_of_day(&self) -> f32 {
        (self.clock.rem_euclid(DAY) / 60.0) as f32
    }
    pub fn day(&self) -> u32 {
        (self.clock / DAY) as u32
    }

    /// The weather at a spot on the ground right now.
    pub fn sky_at(&self, at: Vec2) -> Sky {
        self.weather.at(self.clock, at, self.world.height(at.x, at.y).max(0.0))
    }

    /// Daylight where the rover is: the sun's height less what the cloud
    /// and fog take away. Lamps switch on below `DUSK`.
    pub fn light(&self) -> f32 {
        sun_height(self.minute_of_day()) - self.sky.gloom()
    }

    /// Daylight at some other spot.
    pub fn light_at(&self, at: Vec2) -> f32 {
        sun_height(self.minute_of_day()) - self.sky_at(at).gloom()
    }

    fn update_runoff(&self) {
        self.world.set_tide(crate::tide::level(self.clock));
        // The rain that fell on the hill is in the burns by now.
        for burn in &self.world.burns {
            burn.set_spate(self.weather.runoff(self.clock, burn.source()));
        }
    }

    /// Take in the weather: over the rover, over the depot's cooler, and
    /// over everybody who has to decide whether to stay out in it.
    pub fn look_up(&mut self) {
        self.sky = self.sky_at(self.rover.pos.xz());
        self.update_runoff();
        if let Some(at) = self.bot.as_ref().map(|b| b.rover.pos.xz()) {
            self.bot_sky = self.sky_at(at);
        }
        for i in 0..self.people.len() {
            let p = &self.people[i];
            let at = if p.outdoors() { p.at() } else { p.threshold() };
            // It rains on nobody who is under the depot's roof.
            let rain = if self.world.hall_at(at).is_some() { 0.0 } else { self.sky_at(at).rain };
            let p = &mut self.people[i];
            // In at a real shower, out again when it has all but stopped.
            // Anybody with an umbrella can stand a good deal more of it.
            let covered = p.brolly.is_some() || p.keeps_brolly && !p.outdoors();
            let (most, ease) = if covered { (people::brolly::DOWNPOUR, 0.85) } else { (weather::SHELTER, 0.4) };
            p.rain = rain;
            p.sheltering = !p.hardy && p.station.is_none() && rain > if p.sheltering { most * ease } else { most };
        }
        self.see_fires();
    }

    /// Put one sky over the whole map, or hand it back to the weather.
    pub fn force_sky(&mut self, sky: Option<Sky>) {
        self.weather.forced = sky;
        self.look_up();
    }

    /// Whether the headlamp switch stands at on, by hand or by the dusk relay.
    pub fn lights_asked(&self) -> bool {
        self.rover.head_override.unwrap_or(self.rover.dusk(self.light()))
    }

    pub fn toggle_lights(&mut self) {
        if !self.rover.spec.headlamps {
            return;
        }
        let automatic = self.rover.dusk(self.light());
        let next = !self.rover.head_override.unwrap_or(automatic);
        self.rover.head_override = (next != automatic).then_some(next);
    }

    /// Advance by `dt` real seconds with the given controls held.
    pub fn tick(&mut self, input: &Controls, dt: f32) {
        self.tick_with(input, dt, |_| {});
    }

    /// Sample even brief contacts between displayed frames.
    pub fn tick_with(&mut self, input: &Controls, dt: f32, mut after_step: impl FnMut(&Rover)) {
        self.carry += dt.min(0.25);
        while self.carry >= STEP {
            self.carry -= STEP;
            self.step(input, None);
            after_step(&self.rover);
        }
    }

    /// Run whole steps while waiting. Leave the fractional frame in carry
    /// untouched. The caller can yield after any step to draw and read input.
    /// Returns the remaining target, or None on arrival or loss of footing.
    pub fn wait_parked(&mut self, input: &Controls, until: f64, mut yield_now: impl FnMut(&Rover) -> bool) -> Option<f64> {
        let world = self.world.clone();
        let mut terrain = crate::world::Terrain::stationary(&world);
        while self.clock < until && self.parked() {
            self.step(input, Some(&mut terrain));
            if yield_now(&self.rover) {
                return (self.clock < until && self.parked()).then_some(until);
            }
        }
        None
    }

    // Fixed-step order is shared by driving, watching and fast-forward.
    fn step(&mut self, input: &Controls, terrain: Option<&mut crate::world::Terrain>) {
        let minute = self.minute_of_day();
        let (was_flooded, was_damp) = (self.rover.flooded, self.rover.damp > 0.0);
        let start = self.events.len();
        (self.rover.blower_switch, self.rover.lock_switch, self.rover.no_dusk) = (self.panel.fan, self.panel.locks, self.panel.no_dusk);
        self.move_ferry();
        self.drive_arm(input);
        let round = self.plan_chores();
        self.plan_runs();
        self.plan_walls();
        self.plan_spring();
        self.plan_wrack();
        self.plan_hearths();
        self.move_rovers_and_cargo(input, round, terrain);

        // Residents see the result of the move. The flock follows the same
        // time of day as the vehicles, even across a timetable boundary.
        self.clock += STEP as f64 * TIME_RATE;
        self.world.set_tide(crate::tide::level(self.clock));
        self.track_tip();
        self.step_truck(input, STEP);
        self.step_community(minute);
        self.step_gossip();
        self.step_skiff();
        self.step_otters();
        self.step_drift();
        self.step_spring();
        self.leave_tracks();

        let r = &self.rover;
        if !r.pos.is_finite() || !r.vel.is_finite() {
            self.note_since(start);
            self.recover();
            return;
        }
        self.recover_lost_items();

        // Sample the island once per real second. Keep changes of custody
        // ahead of impact reports and discoveries in the log.
        self.survey_timer += STEP;
        let survey = self.survey_timer > 1.0;
        if survey {
            self.survey_timer = 0.0;
            self.check_chores();
            self.look_up();
            self.take_stock(false);
        }
        self.record_damage(was_flooded, was_damp);
        if survey {
            self.check_jetty_power();
            self.step_scree();
            self.survey();
            self.mend_ground();
        }
        self.service_rover();
        self.keep_kit();
        self.note_since(start);
    }

    /// Somebody fetches the rover back to where it last stood safely. It
    /// costs half an hour of island time and dries the machine out.
    pub fn recover(&mut self) {
        self.clock += 30.0 * 60.0;
        self.update_runoff();
        let (last, heading) = self.safe;
        let at = self.tow_footing(last, heading);
        self.safe = (at, heading);
        self.sky = self.sky_at(at);
        self.landing = None;
        self.arm.open();
        self.drone.dock();
        // A wagon stays where the rover came to grief, like the load.
        self.hitch.let_go();
        let battery = self.rover.battery_wh;
        let odometer = self.rover.odometer;
        let drive = self.rover.drive;
        let tyres = self.rover.tyres;
        let glass = std::mem::take(&mut self.rover.glass);
        let head_override = self.rover.head_override;
        self.rover = Rover::parked(self.rover.spec.clone(), &self.world, at, heading);
        self.rover.drive.mode = drive.mode; // Cooled during the tow.
        self.rover.tyres = tyres;
        self.rover.glass = glass;
        self.rover.head_override = head_override;
        self.rover.battery_wh = if battery.is_finite() { battery } else { 0.0 };
        self.rover.odometer = odometer;
        self.record(Event::Motion(Recovered));
        // Whatever was on the rack stayed where the rover came to grief.
        self.take_stock(true);
    }

    /// Put the rover somewhere on purpose (tools and tests, not play).
    pub fn place_rover(&mut self, at: Vec2, heading: f32) {
        self.arm.open();
        self.drone.dock();
        self.hitch.let_go();
        let battery = self.rover.battery_wh;
        let drive = self.rover.drive;
        let tyres = self.rover.tyres;
        let glass = std::mem::take(&mut self.rover.glass);
        let head_override = self.rover.head_override;
        self.rover = Rover::parked(self.rover.spec.clone(), &self.world, at, heading);
        self.rover.drive = drive;
        self.rover.tyres = tyres;
        self.rover.glass = glass;
        self.rover.head_override = head_override;
        self.rover.battery_wh = battery;
        self.safe = (at, heading);
        self.landing = None;
        self.body.settle(self.rover.lamps(self.light()).0);
        self.look_up();
        self.take_stock(true);
    }

    /// The errand this thing is for, while somebody is still waiting on it.
    pub fn addressed(&self, item: usize) -> Option<&Errand> {
        self.errands.iter().find(|e| e.item == item && e.stage == Stage::Waiting)
    }

    pub fn found_count(&self) -> usize {
        self.found.iter().flatten().count()
    }
}

/// A stand-in driver that works the same controls a player has. Automated
/// playtests use it to make real journeys.
pub struct Driver {
    pub path: Vec<Vec2>,
    pub next: usize,
    /// Speed it tries to hold, m/s.
    pub cruise: f32,
    /// Parking: creep right up to the last point instead of rolling in.
    pub precise: bool,
}

impl Driver {
    pub fn along(path: Vec<Vec2>, cruise: f32) -> Driver {
        Driver { path, next: 0, cruise, precise: false }
    }

    /// Straight to a spot, slowly, stopping on it.
    pub fn creep(target: Vec2) -> Driver {
        Driver { path: vec![target], next: 0, cruise: 0.9, precise: true }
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
            let close = if self.precise { 0.1 } else { 1.2 };
            if self.path[self.next].distance(here) < if last { close } else { look } {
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
        let ease_in = if self.precise { 0.25 + remaining * 0.9 } else { 0.8 + remaining * 0.6 };
        let want = (self.cruise * (1.0 - 0.65 * off.abs().min(1.0))).min(ease_in);
        Controls {
            throttle: ((want - speed) * 0.9).clamp(-1.0, 1.0),
            steer: (off * 2.4).clamp(-1.0, 1.0),
            ..Default::default()
        }
    }
}
