// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One running game: the world, the player's rover, the clock and what the
//! rover has found. The window feeds it controls and draws it. Tests and
//! tools feed it the same controls with no window at all.

mod community;
mod deliveries;
mod exploration;
mod history;
mod motion;
mod service;

use crate::arm::{Arm, ArmSave};
use crate::bot::{Bot, BotSave};
use crate::cargo::{self, Item, ItemKind, ItemSave};
use crate::face::{self, Face, Glyph, Mood, Sign};
use crate::ferry::Ferry;
use crate::flock::{Flock, FlockSave};
use crate::island;
use crate::ledger::Ledger;
use crate::people::{self, Answer, Chore, Errand, ErrandSave, PersonSave, Resident, Spot, Stage};
use crate::walls::Hole;
use crate::roster::{self, Map, Remap};
use crate::rover::{Controls, Rover, RoverSave, RoverSpec, STEP};
use crate::setup::{Dial, Setup};
use crate::wear::{Keepsake, Wear};
use crate::weather::{self, Sky, Weather};
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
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

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The rover reached a place for the first time.
    Found(usize),
    /// The rover came up to a signpost that had something new on it.
    Signpost(usize),
    /// A hard knock, m/s.
    Knock(f32),
    Flooded,
    Recovered,
    ChargerOn,
    ChargerOff,
    /// The claw took hold of a loose thing.
    Took(usize),
    /// The claw let a thing go on purpose.
    Released(usize),
    /// A thing was torn out of the claw.
    Slipped(usize),
    /// The jetty charger gained or lost its battery.
    JettyPower(bool),
    /// A thing lost in the water was fished out and put back where it belongs.
    FishedOut(usize),
    /// The rover came close enough to a resident to be greeted, the first time.
    Met(usize),
    /// A resident took a thing into their own hands: who, what.
    Handed(usize, usize),
    /// The rover ran into somebody hard enough to matter.
    Bumped(usize),
    /// A resident tipped the rover back onto its wheels.
    Righted(usize),
    /// The work an errand was holding up is finished.
    Finished(usize),
    /// The claw closed on a lost thing for the first time: which errand.
    PickedUp(usize),
    /// A resident read the rover's screen and answered it: who, how.
    Answered(usize, Answer),
    /// A resident set a thing on the rack of the depot's cooler: who, what.
    Loaded(usize, usize),
    /// A resident tipped the depot's cooler back onto its wheels.
    SetUp(usize),
    /// The depot's cooler read the rover's screen and answered in kind.
    BotAnswered,
    /// The rover came close to the depot's cooler for the first time.
    MetBot,
    /// The rover drove onto the ferry's deck.
    Boarded,
    /// The ferry left a slip with the rover aboard: bound for the east one?
    Sailed(bool),
    /// The ferry's ramp came down with the rover aboard: at the east slip?
    Landed(bool),
    /// The rover came close to the sheep for the first time.
    MetFlock,
    /// The dark ewe took to trailing after the rover, the first time.
    Followed,
    /// A sheep that had strayed is back with the others, with the rover's help.
    Herded(usize),
    /// A resident fixed a keepsake of theirs to the rover: who.
    Gifted(usize),
    /// A hard knock left a mark in the paint.
    Scuffed,
    /// A cooler went through a board wall: which hole.
    Broke(usize),
    /// The keeper of a wall found out about the hole in it.
    Noticed(usize),
    /// A hole has been boarded over.
    Mended(usize),
    /// A spanner moved one of the rover's settings a hole.
    Tuned(Dial),
    /// The rover drove away from a post set up differently from how it came.
    Refitted,
}

/// One of the two dinner tins that go up to the relay and come back.
#[derive(Clone, Copy, Debug)]
pub struct Tin {
    pub item: usize,
    /// Dinner is in it.
    pub full: bool,
    /// When it next changes: eaten at the relay, or filled at the depot.
    turns: Option<f64>,
}

pub struct Game {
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
    pub charging: bool,
    pub events: Vec<Event>,
    /// The screen on the rover's nose.
    pub face: Face,
    /// The depot's own cooler, out on its round or standing in its bay.
    pub bot: Option<Bot>,
    pub tins: Vec<Tin>,
    /// Where the ferry is on its timetable right now.
    pub ferry: Ferry,
    /// The sheep at Ramsfold.
    pub flock: Option<Flock>,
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
    /// What has happened, written down as it happened.
    pub ledger: Ledger,
    /// What the rover's body shows of where it has been.
    pub wear: Wear,
    /// How the driver has the rover set up.
    pub setup: Setup,
    /// A strut or an axle is still creeping to where the spanner put it.
    pub fitting: bool,
    /// How it was set up when the spanners last came off the post.
    bench_from: Option<Setup>,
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
}

/// Where the jetty battery was in saves from before it was a real object.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
enum OldBattery {
    #[default]
    Depot,
    OnBoard,
    Installed,
}

#[derive(Serialize, Deserialize)]
struct Save {
    #[serde(default, skip_serializing)]
    jetty_battery: OldBattery,
    version: u32,
    seed: u32,
    clock: f64,
    found: Vec<(String, f64)>,
    #[serde(default)]
    heard: Vec<String>,
    safe: ([f32; 2], f32),
    rover: RoverSave,
    #[serde(default)]
    items: Vec<ItemSave>,
    #[serde(default)]
    arm: Option<ArmSave>,
    #[serde(default)]
    people: Vec<PersonSave>,
    #[serde(default)]
    errands: Vec<ErrandSave>,
    #[serde(default)]
    bot: Option<BotSave>,
    #[serde(default)]
    flock: Option<FlockSave>,
    /// For each tin: is dinner in it, and when that next changes.
    #[serde(default)]
    tins: Vec<(bool, Option<f64>)>,
    #[serde(default)]
    ledger: Ledger,
    #[serde(default)]
    wear: Wear,
    #[serde(default)]
    holes: Vec<Hole>,
    /// For each hole, where the middle of its building stands.
    #[serde(default)]
    hole_sites: Vec<[f32; 2]>,
    /// Every place by name, in the order the ledger counts them.
    #[serde(default)]
    places: Vec<String>,
    #[serde(default)]
    setup: Setup,
}

impl Game {
    pub fn new(seed: u32) -> Game {
        Self::in_world(Arc::new(World::new(seed)), island::START, island::START_HEADING)
    }

    pub fn in_world(world: Arc<World>, at: Vec2, heading: f32) -> Game {
        let rover = Rover::parked(RoverSpec::cooler(), &world, at, heading);
        // Day 3, 12:20.
        let clock: f64 = 5060.0 * 60.0;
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
            weather: Weather::new(world.seed),
            sky: Sky::FAIR,
            bot_sky: Sky::FAIR,
            ledger: Ledger::default(),
            holes: Vec::new(),
            tasks: Vec::new(),
            sore: Vec::new(),
            wear: Wear::worn(&rover.spec),
            setup: Setup::default(),
            fitting: false,
            bench_from: None,
            owed: Vec::new(),
            was_over: false,
            ferry,
            flock: lived_in.then(|| Flock::new(&world, (clock.rem_euclid(DAY) / 60.0) as f32)),
            bot: lived_in.then(|| Bot::parked(&world)),
            shelves: [shelf(false), shelf(true)],
            // The first is on the depot's crate with dinner in it, the second empty at the relay.
            tins: tins.iter().enumerate().map(|(t, &item)| Tin { item, full: t == 0, turns: None }).collect(),
            chores: Vec::new(),
            people,
            errands,
            over: 0.0,
            found: vec![None; world.places.len()],
            heard: vec![false; world.places.len()],
            items,
            arm: Arm::stock(&rover),
            world,
            rover,
            clock,
            safe: (at, heading),
            charging: false,
            events: Vec::new(),
            face: Face::default(),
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
        game.look_up();
        game.take_stock(true);
        game
    }

    /// The first item of a kind, if the island has one.
    pub fn item_of(&self, kind: ItemKind) -> Option<usize> {
        self.items.iter().position(|it| it.kind == kind)
    }

    /// Is this thing riding on the rover (on the rack or in the claw)?
    pub fn aboard(&self, item: usize) -> bool {
        let it = &self.items[item];
        let local = self.rover.rot.inverse() * (it.pos - self.rover.pos);
        let h = self.rover.spec.body_half;
        self.arm.held.is_some_and(|held| held.item == item)
            || (!it.carried && local.x.abs() < h.x + 0.05 && local.z.abs() < h.z + 0.05 && local.y > 0.0 && local.y < h.y + 0.5 && it.vel.distance(self.rover.vel) < 1.0)
    }

    /// Close the claw on whatever it is around.
    pub fn claw_close(&mut self) -> Option<usize> {
        let took = self.arm.close(&mut self.items, &self.rover);
        if let Some(i) = took {
            self.record(Event::Took(i));
            // A thing nobody sent for goes in the logbook the first time it is picked up.
            if let Some(e) = self.errands.iter().position(|e| e.item == i && !e.known) {
                self.errands[e].known = true;
                self.events.push(Event::PickedUp(e));
            }
        }
        took
    }

    /// Open the claw.
    pub fn claw_open(&mut self) -> Option<usize> {
        let dropped = self.arm.open();
        if let Some(i) = dropped {
            self.record(Event::Released(i));
        }
        dropped
    }

    /// What a question on the screen would be about: the first thing aboard
    /// that somebody is still without.
    pub fn in_question(&self) -> Option<usize> {
        let unsettled = |i: &usize| {
            self.addressed(*i).is_some() || self.tin_for(*i).is_some() || (self.items[*i].kind == ItemKind::Battery && !self.jetty_power) || (self.items[*i].kind == ItemKind::Boards && self.wants_boards().is_some())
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

    /// Take in the weather: over the rover, over the depot's cooler, and
    /// over everybody who has to decide whether to stay out in it.
    pub fn look_up(&mut self) {
        self.sky = self.sky_at(self.rover.pos.xz());
        // The rain that fell on the hill is in the burns by now.
        for burn in &self.world.burns {
            burn.set_spate(self.weather.runoff(self.clock, burn.source()));
        }
        if let Some(at) = self.bot.as_ref().map(|b| b.rover.pos.xz()) {
            self.bot_sky = self.sky_at(at);
        }
        for i in 0..self.people.len() {
            let p = &self.people[i];
            let rain = self.sky_at(if p.outdoors() { p.at() } else { p.door }).rain;
            let p = &mut self.people[i];
            // In at a real shower, out again when it has all but stopped.
            p.sheltering = !p.hardy && p.station.is_none() && rain > if p.sheltering { weather::SHELTER * 0.4 } else { weather::SHELTER };
        }
    }

    /// Put one sky over the whole map, or hand it back to the weather.
    pub fn force_sky(&mut self, sky: Option<Sky>) {
        self.weather.forced = sky;
        self.look_up();
    }

    pub fn toggle_lights(&mut self) {
        let automatic = self.light() < DUSK;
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
            self.step(input);
            after_step(&self.rover);
        }
    }

    // Fixed-step order is shared by driving, watching and fast-forward.
    fn step(&mut self, input: &Controls) {
        let minute = self.minute_of_day();
        let was_flooded = self.rover.flooded;
        let start = self.events.len();
        self.move_ferry();
        self.drive_arm(input);
        let round = self.plan_chores();
        self.plan_walls();
        self.move_rovers_and_cargo(input, round);

        // Residents see the result of the move. The flock follows the same
        // time of day as the vehicles, even across a timetable boundary.
        self.clock += STEP as f64 * TIME_RATE;
        self.track_tip();
        self.step_community(minute);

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
        self.record_damage(was_flooded);
        if survey {
            self.check_jetty_power();
            self.survey();
        }
        self.service_rover();
        self.note_since(start);
    }

    /// Somebody fetches the rover back to where it last stood safely. It
    /// costs half an hour of island time and dries the machine out.
    pub fn recover(&mut self) {
        let (at, heading) = self.safe;
        self.arm.open();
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
        self.clock += 30.0 * 60.0;
        self.record(Event::Recovered);
        // Whatever was on the rack stayed where the rover came to grief.
        self.take_stock(true);
    }

    /// Put the rover somewhere on purpose (tools and tests, not play).
    pub fn place_rover(&mut self, at: Vec2, heading: f32) {
        self.arm.open();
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

    pub fn save(&self) -> String {
        let save = Save {
            // 5: everything is named, so the island's lists can change
            // under a save (see `roster`).
            version: 5,
            people: self.people.iter().map(Resident::save).collect(),
            places: self.world.places.iter().map(|p| p.name.to_string()).collect(),
            hole_sites: self.holes.iter().map(|h| self.world.obstacles[h.ob].centre.xz().to_array()).collect(),
            errands: self
                .errands
                .iter()
                .map(|e| ErrandSave {
                    key: self.items[e.item].tag.to_string(),
                    stage: e.stage,
                    progress: e.progress,
                    delivered: e.delivered,
                    finished: e.finished,
                    known: e.known,
                    told: e.told.map(|(who, at)| (self.people[who].name.to_string(), at.to_array())),
                })
                .collect(),
            jetty_battery: OldBattery::Depot,
            items: self.items.iter().map(Item::save).collect(),
            arm: Some(self.arm.save()),
            seed: self.world.seed,
            clock: self.clock,
            found: self
                .found
                .iter()
                .enumerate()
                .filter_map(|(i, t)| t.map(|t| (self.world.places[i].name.to_string(), t)))
                .collect(),
            heard: self.heard.iter().enumerate().filter(|(_, h)| **h).map(|(i, _)| self.world.places[i].name.to_string()).collect(),
            safe: (self.safe.0.to_array(), self.safe.1),
            rover: self.rover.save(),
            bot: self.bot.as_ref().map(Bot::save),
            flock: self.flock.as_ref().map(Flock::save),
            tins: self.tins.iter().map(|t| (t.full, t.turns)).collect(),
            ledger: self.ledger.clone(),
            wear: self.wear.clone(),
            holes: self.holes.clone(),
            setup: self.setup,
        };
        serde_json::to_string_pretty(&save).unwrap()
    }

    /// Returns to a saved moment. Fails, changing nothing, if the text is not
    /// a save of this island.
    pub fn load(&mut self, text: &str) -> Result<(), String> {
        let save: Save = serde_json::from_str(text).map_err(|e| format!("not a Tango save: {e}"))?;
        if !matches!(save.version, 1..=5) || save.seed != self.world.seed {
            return Err("this save is from a different island".into());
        }
        if !Vec3::from(save.rover.pos).is_finite() {
            return Err("the save is damaged".into());
        }
        // Where everything the save counted is in today's lists. Saves from
        // before they named things are read against the island as it was.
        let old = save.version < 5;
        let fresh = island::stock(&self.world);
        let names = |named: Vec<String>, was: &[&str]| if old && named.is_empty() { was.iter().map(|s| s.to_string()).collect() } else { named };
        let people = names(save.people.iter().map(|p| p.name.clone()).collect(), &roster::v4::PEOPLE);
        let items = names(save.items.iter().map(|i| i.tag.clone()).filter(|_| !old).collect(), &roster::v4::ITEMS);
        let errands = names(save.errands.iter().map(|e| e.key.clone()).filter(|_| !old).collect(), &roster::v4::ERRANDS);
        let item_map = Map::named(&items, fresh.len(), |tag| island::tagged(&fresh, tag));
        let mut now = Remap {
            people: Map::named(&people, self.people.len(), |name| self.people.iter().position(|p| p.name == name)),
            errands: Map::named(&errands, self.errands.len(), |key| {
                self.errands.iter().position(|e| fresh.get(e.item).is_some_and(|i| i.tag == key))
            }),
            places: if save.places.is_empty() {
                Map::same(self.world.places.len())
            } else {
                Map::named(&save.places, self.world.places.len(), |name| self.world.place_named(name))
            },
            items: item_map,
            holes: Map::same(0),
        };
        self.clock = save.clock;
        // The ferry is wherever that hour has it; a rover saved on its deck
        // is already standing there.
        self.ferry = Ferry::at(self.minute_of_day());
        if let Some(deck) = &self.world.deck {
            self.ferry.moor(deck);
        }
        for p in &mut self.people {
            p.man_station(&self.world);
        }
        self.found = vec![None; self.world.places.len()];
        for (name, t) in &save.found {
            if let Some(i) = self.world.place_named(name) {
                self.found[i] = Some(*t);
            }
        }
        self.heard = vec![false; self.world.places.len()];
        for name in &save.heard {
            if let Some(i) = self.world.place_named(name) {
                self.heard[i] = true;
            }
        }
        self.safe = (Vec2::from(save.safe.0), save.safe.1);
        self.setup = save.setup.fitted();
        self.rover.spec = self.setup.spec();
        self.fitting = false;
        self.bench_from = None;
        self.rover.restore(&save.rover);
        self.items = fresh;
        self.arm = Arm::stock(&self.rover);
        if save.version < 3 {
            // The battery used to be a note in the save. Put the real one
            // where that note said it was.
            if let Some(i) = self.item_of(ItemKind::Battery) {
                match save.jetty_battery {
                    OldBattery::Depot => {}
                    OldBattery::OnBoard => {
                        self.items[i].pos = cargo::rack_centre(&self.rover) + self.rover.up() * (self.items[i].half.y + 0.01);
                        self.items[i].rot = self.rover.rot;
                    }
                    OldBattery::Installed => {
                        let c = island::JETTY_CRADLE;
                        self.items[i] = Item::on_ground(ItemKind::Battery, &self.world, c.x, c.y, 0.0);
                    }
                }
            }
        } else {
            for (was, saved) in save.items.iter().enumerate() {
                if let Some(item) = now.items.get(was).map(|i| &mut self.items[i])
                    && item.kind == saved.kind
                {
                    item.restore(saved);
                }
            }
            if let Some(arm) = &save.arm {
                // The claw lets go of a thing the island no longer has.
                let held = arm.held.and_then(|h| Some(crate::arm::Held { item: now.items.get(h.item)?, ..h }));
                self.arm.restore(&ArmSave { held, ..*arm }, &self.items);
            }
        }
        self.jetty_power = self.battery_in_cradle();
        // The depot's cooler and its tins, wherever the round had got to.
        // In a save from before it existed, today's run has already gone.
        if let Some(bot) = &mut self.bot {
            *bot = Bot::parked(&self.world);
            match &save.bot {
                Some(saved) => bot.restore(&self.world, saved),
                None => bot.run_day = Some((save.clock / DAY) as u32),
            }
        }
        for t in 0..self.tins.len() {
            let (full, turns) = save.tins.get(t).copied().unwrap_or((t == 0, None));
            self.tins[t].full = full;
            self.tins[t].turns = turns;
            let it = &mut self.items[self.tins[t].item];
            it.carried = self.shelves.iter().any(|shelf| shelf[t].0.distance(it.pos) < 0.05);
        }
        // Everybody goes back to their day, and to whatever they had got on with.
        (self.people, self.errands) = island::people(&self.world);
        for (was, saved) in save.errands.iter().enumerate() {
            let Some(errand) = now.errands.get(was).map(|e| &mut self.errands[e]) else {
                continue;
            };
            errand.stage = saved.stage;
            errand.progress = saved.progress.clamp(0.0, 1.0);
            errand.delivered = saved.delivered;
            errand.finished = saved.finished;
            errand.known |= saved.known;
            errand.told = saved.told.as_ref().and_then(|(name, at)| Some((self.people.iter().position(|p| p.name == name)?, Vec2::from(*at))));
            if errand.stage != Stage::Waiting
                && let Some(item) = self.items.get_mut(errand.item)
            {
                item.pos = errand.bench;
                item.rot = glam::Quat::from_rotation_y(-errand.bench_yaw);
                item.vel = Vec3::ZERO;
                item.ang = Vec3::ZERO;
                item.carried = true;
            }
        }
        people::settle(&mut self.people, &self.errands, &self.world, self.clock);
        people::restore(&mut self.people, &self.world, &save.people);
        if let Some(flock) = &mut self.flock {
            flock.settle(&self.world, (self.clock.rem_euclid(DAY) / 60.0) as f32);
            if let Some(was) = &save.flock {
                flock.restore(&self.world, was);
            }
        }
        self.over = 0.0;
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
        self.face = Face::default();
        self.events.clear();
        self.was_over = self.rover.tipped();
        now.holes = self.fit_walls(save.holes, &save.hole_sites, &now);
        self.ledger = save.ledger;
        self.ledger.fit(&now);
        self.wear = save.wear;
        self.wear.mud = if self.wear.mud.is_finite() { self.wear.mud.clamp(0.0, 1.0) } else { 0.0 };
        self.wear.scuffs.retain(|s| Vec3::from(s.at).is_finite());
        self.owe();
        self.take_stock(true);
        self.look_up();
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
