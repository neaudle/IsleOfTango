// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One running game: the world, the player's rover and the clock. The window feeds it controls and draws it. Tests and
//! tools feed it the same controls with no window at all.

mod community;
mod fitting;
mod workshop;
pub use workshop::Exchange;
mod motion;
mod tracks;
pub mod save;
pub mod wait;

use crate::arm::Arm;
use crate::cargo::{Item, ItemKind};
use crate::island;
use crate::people::{self, Chore, Resident};
use crate::rover::{Controls, Rover, RoverSpec, STEP};
use crate::trailer::Trailer;
use crate::weather::{self, Sky, Weather};
use crate::world::World;
use glam::{Vec2, Vec3Swizzles};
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

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(remote = "Self")]
pub struct Game<W = Arc<World>> {
    pub kickabouts: crate::people::kickabout::Kickabouts,
    pub otters: Option<crate::otters::Otters>,
    /// The sheep above the village.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flock: Option<crate::flock::Flock>,
    /// How far the rover has flown, and what people made of it.
    #[serde(default)]
    pub leaps: crate::leaps::Leaps,
    #[serde(default)]
    pub builds: [Option<Vec<(crate::rover::parts::Slot, crate::cargo::ItemKind)>>; 4],
    #[serde(default, skip_serializing_if = "crate::arm::Socket::all_centred")]
    pub build_sockets: [crate::arm::Socket; 4],
    #[serde(default, skip_serializing_if = "crate::rover::Ride::all_stock")]
    pub build_rides: [crate::rover::Ride; 4],
    pub tracks: tracks::Tracks,
    #[serde(default, skip_serializing_if = "crate::people::brolly::Umbrellas::empty")]
    pub umbrellas: crate::people::brolly::Umbrellas,
    /// The umbrella in Chompy's mouth, and the rover's own (`canopy.rs`).
    #[serde(default, skip_serializing_if = "crate::canopy::Canopy::untouched")]
    pub canopy: crate::canopy::Canopy,
    /// Houses with a fire in (`fires.rs`).
    pub lit: std::collections::BTreeSet<usize>,
    #[serde(serialize_with = "save::WriteTerrain::write", bound(serialize = "W: save::WriteTerrain"))]
    pub world: W,
    pub rover: Rover,
    pub arm: Arm,
    /// The back half the rover can put on.
    pub trailer: Option<Trailer>,
    /// Every loose thing on the island.
    pub items: Vec<Item>,
    /// Everybody who lives here.
    pub people: Vec<Resident>,
    /// Island time in seconds since midnight of day 0.
    pub clock: f64,
    /// What the driver has written on the map.
    pub atlas: crate::atlas::Atlas,
    /// What the rover is saying with its body and its lamps.
    pub body: crate::gesture::Body,
    /// What there is for anybody to carry about right now.
    pub chores: Vec<Chore>,
    /// What there is to put right (`works.rs`). What is up is in `items`.
    #[serde(skip)]
    pub works: Vec<crate::works::Work>,
    pub(crate) works_timer: f32,
    /// Where there is a street lamp burning just now (`lamps.rs`).
    pub lamplight: Vec<Vec2>,
    /// The boards that are off the houses, and who is putting them back.
    #[serde(default)]
    pub siding: crate::siding::Siding,
    /// Fish on their way in at a door.
    #[serde(default)]
    pub supper: crate::supper::Supper,
    /// What is ripe on the hills, and who is out with a basket.
    #[serde(default, skip_serializing_if = "crate::berries::Berries::absent")]
    pub berries: crate::berries::Berries,
    /// Everywhere there is to sit out of doors, who is there and how tired everybody is.
    #[serde(default)]
    pub sitting: crate::sitting::Sitting,
    /// How the swing is going, and who is there for a go.
    #[serde(default)]
    pub swing: crate::swing::Swing,
    /// The thing for throwing things, and what is on it.
    #[serde(default, skip_serializing_if = "crate::fling::Fling::untouched")]
    pub fling: crate::fling::Fling,
    /// Who is out waving the rover down, and what everybody has seen lying about.
    #[serde(default)]
    pub asking: crate::asking::Asking,
    /// What is being said to the rover, and what its driver has written down of it.
    #[serde(default)]
    pub talk: crate::talk::Talk,
    /// Whose boats there are, and where they have got to.
    #[serde(default)]
    pub boats: crate::boats::Boats,
    /// What people are making out of doors.
    #[serde(default)]
    pub makings: crate::makings::Makings,
    /// What has happened to everybody and at every house.
    #[serde(default)]
    pub pasts: crate::pasts::Pasts,
    /// Who is off to look at something, and the stones that have been left there.
    #[serde(default)]
    pub outings: crate::outings::Outings,
    /// What a gale does to the rover, and what the sea has left behind it.
    #[serde(default)]
    pub wrack: crate::wrack::Wrack,
    /// Wet paint, and everybody and everything that has some on.
    #[serde(default)]
    pub paint: crate::paint::Paint,
    /// The weather over the whole map, and the sky over the rover as of
    /// the last second.
    pub weather: Weather,
    pub sky: Sky,
    carry: f32,
    survey_timer: f32,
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
        let rover = Rover::parked(RoverSpec::runabout(), &world, at, heading);
        // Day 3, 12:20.
        let clock: f64 = 5060.0 * 60.0;
        world.set_tide(crate::tide::level(clock));
        let people = if world.places.is_empty() { Vec::new() } else { island::people(&world) };
        let lived_in = !world.places.is_empty();
        let items = if lived_in { island::stock(&world) } else { crate::rover::parts::own(rover.pos).collect() };
        let mut game = Game {
            kickabouts: crate::people::kickabout::Kickabouts::new(&world),
            otters: crate::otters::Otters::new(&world),
            flock: crate::flock::Flock::new(&world),
            leaps: Default::default(),
            builds: Default::default(),
            build_sockets: Default::default(),
            build_rides: Default::default(),
            tracks: tracks::Tracks::new(),
            umbrellas: crate::people::brolly::Umbrellas::new(&world, &people),
            canopy: Default::default(),
            lit: Default::default(),
            weather: Weather::new(world.seed),
            sky: Sky::FAIR,
            chores: Vec::new(),
            works: crate::works::all(&world),
            works_timer: 0.0,
            lamplight: Vec::new(),
            siding: crate::siding::Siding::new(&world),
            supper: crate::supper::Supper::new(&world, &people),
            berries: Default::default(),
            sitting: crate::sitting::Sitting::new(&world),
            swing: crate::swing::Swing::new(&world),
            fling: crate::fling::Fling::new(&world),
            asking: Default::default(),
            talk: Default::default(),
            boats: crate::boats::Boats::new(&world),
            makings: crate::makings::Makings::new(&world),
            pasts: Default::default(),
            outings: Default::default(),
            wrack: Default::default(),
            paint: Default::default(),
            people,
            over: 0.0,
            bogged: 0.0,
            items,
            arm: Arm::stock(&rover),
            trailer: lived_in.then(|| Trailer::parked(&world, island::TRAILER.0, island::TRAILER.1)),
            world,
            rover,
            clock,
            atlas: Default::default(),
            body: Default::default(),
            carry: 0.0,
            survey_timer: 0.0,
        };
        // A bare proving ground keeps its dry day: weather belongs to the island.
        if !lived_in {
            game.weather.forced = Some(Sky::FAIR);
        }
        game.berries = crate::berries::Berries::new(&game.world, &game.people, &game.items, &game.supper.kitchens);
        game.after_the_gale();
        game.look_up();
        game.gather();
        game.atlas.look(&game.world, &game.rover);
        game
    }

    /// Everybody already where this hour would have drawn them, for an island
    /// just opened or the clock put to some other time.
    pub fn gather(&mut self) {
        self.beach_boats();
        self.clear_the_swing();
        self.see_lamps();
        self.kickabouts.call(&mut self.people, &self.lamplight, self.clock);
        people::settle(&mut self.people, &self.world);
    }
}

impl Game {
    /// The first item of a kind, if the island has one.
    pub fn item_of(&self, kind: ItemKind) -> Option<usize> {
        self.items.iter().position(|it| it.kind == kind)
    }

    /// Does this go where the rover goes: on its rack, in the claw, or on the
    /// trailer while that is on?
    pub fn aboard(&self, item: usize) -> bool {
        self.on_rover(item) || (self.trailer.as_ref().is_some_and(|t| t.hitched) && self.on_trailer(item))
    }

    /// Is this on the rover itself: on the rack or in the claw?
    pub fn on_rover(&self, item: usize) -> bool {
        let it = &self.items[item];
        let local = self.rover.rot.inverse() * (it.pos - self.rover.pos);
        self.arm.held.is_some_and(|held| held.item == item)
            || (!it.carried && self.rover.spec.over_lid(local) && it.vel.distance(self.rover.vel) < 1.0)
    }

    /// Is this thing on the trailer, wherever that is?
    pub fn on_trailer(&self, item: usize) -> bool {
        let it = &self.items[item];
        !it.carried && self.trailer.as_ref().is_some_and(|t| t.holds(it.pos))
    }

    /// Let the trailer go, or take hold of it if it is close behind. True if
    /// there was either to do.
    pub fn hitch(&mut self) -> bool {
        if self.bed_passenger() { return false; }
        let Some(trailer) = &mut self.trailer else { return false };
        if trailer.hitched {
            trailer.let_go();
            return true;
        }
        trailer.hitch(&self.rover)
    }

    /// Open the claw.
    pub fn claw_open(&mut self) -> Option<usize> {
        self.arm.open()
    }

    pub fn parked(&self) -> bool {
        let r = &self.rover;
        r.vel.length() < 0.3 && r.grounded_wheels() >= 3 && r.up().y > 0.85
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

    fn follow_tide(&self) {
        self.world.set_tide(crate::tide::level(self.clock));
    }

    /// Take in the weather: over the rover, and over everybody who has to decide whether to stay out in it.
    pub fn look_up(&mut self) {
        self.sky = self.sky_at(self.rover.pos.xz());
        self.follow_tide();
        let gale = self.weather.gale(self.clock);
        self.world.set_risen(crate::world::river::spate(&self.weather, self.clock, island::spill::HILL));
        for i in 0..self.people.len() {
            let p = &self.people[i];
            let at = if p.outdoors() { p.at() } else { p.door };
            // It rains on nobody who is under the depot's roof.
            let rain = if self.world.hall_at(at).is_some() { 0.0 } else { self.sky_at(at).rain };
            let p = &mut self.people[i];
            // In at a real shower, out again when it has all but stopped.
            // Anybody with an umbrella can stand a good deal more of it.
            let covered = p.brolly.is_some() || p.keeps_brolly && !p.outdoors();
            let (most, ease) = if covered { (people::brolly::DOWNPOUR, 0.95) } else { (weather::SHELTER, 0.4) };
            p.rain = rain;
            let blows = gale > if p.sheltering { weather::BATTENS * 0.5 } else { weather::BATTENS };
            p.sheltering = blows || rain > if p.sheltering { most * ease } else { most };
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
        let automatic = self.rover.dusk(self.light());
        let next = !self.rover.head_override.unwrap_or(automatic);
        self.rover.head_override = (next != automatic).then_some(next);
    }

    /// Advance by `dt` real seconds with the given controls held.
    pub fn tick(&mut self, input: &Controls, dt: f32) {
        self.tick_with(input, dt, |_| {});
    }

    /// Sample even brief contacts between displayed frames.
    pub fn tick_with(&mut self, input: &Controls, dt: f32, mut after_step: impl FnMut(&Game)) {
        self.carry += dt.min(0.25);
        while self.carry >= STEP {
            self.carry -= STEP;
            self.turn(input);
            after_step(self);
        }
    }

    fn turn(&mut self, input: &Controls) {
        self.drive_arm();
        self.step_works();
        self.meet_walls();
        self.step_canopy();
        self.lean_on_it();
        self.blow_about();
        self.move_rover_and_cargo(input);
        self.jolt_baskets();
        self.step_fling();

        // Residents see the result of the move.
        self.clock += STEP as f64 * TIME_RATE;
        self.world.set_tide(crate::tide::level(self.clock));
        self.track_tip();
        self.mind_the_hat();
        self.step_community();
        self.step_otters();
        self.step_flock();
        self.leave_tracks();
        self.step_paint();

        let r = &self.rover;
        if !r.pos.is_finite() || !r.vel.is_finite() {
            self.recover();
            return;
        }
        self.lose_the_sunk(STEP);

        // Sample the island once per real second.
        self.survey_timer += STEP;
        let survey = self.survey_timer > 1.0;
        if survey {
            self.survey_timer = 0.0;
            self.look_up();
        }
        if survey {
            self.mend_ground();
            // Nothing new comes into view of a rover that stands still.
            if self.rover.vel.length() > 0.1 {
                self.atlas.look(&self.world, &self.rover);
            }
        }
    }

    /// Somebody fetches the rover back to the depot, and whatever it is short of. It
    /// costs half an hour of island time.
    pub fn recover(&mut self) {
        self.clock += 30.0 * 60.0;
        self.follow_tide();
        let (at, heading) = (island::START, island::START_HEADING);
        self.sky = self.sky_at(at);
        self.arm.open();
        self.arm.go_limp();
        self.make_whole();
        self.set_rover(at, heading);
        // The trailer comes too if it was on. What was in that does not.
        if self.trailer.as_ref().is_some_and(|t| t.hitched) {
            self.trailer = Some(Trailer::behind(&self.world, &self.rover));
        }
    }

    /// Put the rover somewhere on purpose (tools and tests, not play).
    pub fn place_rover(&mut self, at: Vec2, heading: f32) {
        self.arm.open();
        self.arm.go_limp();
        if let Some(trailer) = &mut self.trailer {
            trailer.let_go();
        }
        self.set_rover(at, heading);
        self.body.settle(self.rover.lamps(self.light()).0);
        self.look_up();
    }

    /// The same machine, standing somewhere else.
    fn set_rover(&mut self, at: Vec2, heading: f32) {
        let (odometer, lamps) = (self.rover.odometer, self.rover.head_override);
        let socket = self.rover.socket;
        self.rover = Rover::parked(self.rover.spec.clone(), &self.world, at, heading);
        self.rover.socket = socket;
        (self.rover.odometer, self.rover.head_override) = (odometer, lamps);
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
        let ease_in = 0.8 + remaining * 0.6;
        let want = (self.cruise * (1.0 - 0.65 * off.abs().min(1.0))).min(ease_in);
        Controls {
            throttle: ((want - speed) * 0.9 + 0.03).clamp(-1.0, 1.0),
            steer: (off * 2.4).clamp(-1.0, 1.0),
            ..Default::default()
        }
    }
}
