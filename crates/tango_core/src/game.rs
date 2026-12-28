// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One running game: the world, the player's rover, the clock and what the
//! rover has found. The window feeds it controls and draws it. Tests and
//! tools feed it the same controls with no window at all.

use crate::arm::{Arm, ArmSave, ClawEvent};
use crate::bot::{self, Bot, BotSave, Load};
use crate::cargo::{self, Item, ItemKind, ItemSave};
use crate::face::{self, Face, Glyph, Mood, Sign};
use crate::ferry::{self, Ferry};
use crate::flock::{Flock, FlockSave};
use crate::island;
use crate::ledger::{Deed, Ledger, Whereabouts};
use crate::people::{self, Answer, Chore, Errand, ErrandSave, PersonSave, Put, Resident, Shown, Spot, Stage};
use crate::walls::Hole;
use crate::roster::{self, Map, Remap};
use crate::rover::{Air, Controls, Rover, RoverSave, RoverSpec, STEP};
use crate::setup::{self, Dial, Setup};
use crate::wear::{self, Gift, Keepsake, Wear};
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
/// Yard charger power, W.
const CHARGER_W: f32 = 3600.0;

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
    /// How many of `events` the ledger has already taken in.
    noted: usize,
    was_over: bool,
    /// Where each tin stands on each shelf, and where to stand to reach it:
    /// depot then relay, by tin.
    shelves: [Vec<(Vec3, Vec2)>; 2],
    jetty_power: bool,
    /// The rover was on the ferry's deck at the last step.
    riding: bool,
    carry: f32,
    safe_timer: f32,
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
            noted: 0,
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
            safe_timer: 0.0,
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

    /// Parked at a live charging post, where the spanners hang.
    pub fn at_post(&self) -> bool {
        let here = self.rover.pos.xz();
        self.parked() && !self.rover.tipped() && self.world.places.iter().any(|p| (p.charger || (p.name == island::JETTY && self.jetty_power)) && p.pos.distance(here) < p.radius)
    }

    /// Put a spanner on one of the rover's settings and move it a hole.
    /// Only at a post, and only as far as the holes go.
    pub fn turn_dial(&mut self, dial: Dial, by: i8) -> bool {
        if !self.at_post() {
            return false;
        }
        let before = self.setup;
        if !self.setup.turn(dial, by) {
            return false;
        }
        self.bench_from.get_or_insert(before);
        self.fitting = true;
        self.events.push(Event::Tuned(dial));
        true
    }

    /// The jetty charger works while a battery lies in its cradle.
    pub fn jetty_powered(&self) -> bool {
        self.jetty_power
    }

    fn battery_in_cradle(&self) -> bool {
        let cradle = island::JETTY_CRADLE;
        let floor = self.world.height(cradle.x, cradle.y);
        self.items.iter().enumerate().any(|(i, it)| {
            it.kind == ItemKind::Battery
                && Vec2::new(it.pos.x, it.pos.z).distance(cradle) < island::CRADLE_REACH
                && (it.pos.y - floor).abs() < 0.3
                && it.vel.length() < 0.25
                && self.arm.held.is_none_or(|h| h.item != i)
        })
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
            self.events.push(Event::Took(i));
            // A thing nobody sent for goes in the logbook the first time it is picked up.
            if let Some(e) = self.errands.iter().position(|e| e.item == i && !e.known) {
                self.errands[e].known = true;
                self.events.push(Event::PickedUp(e));
            }
            self.note();
        }
        took
    }

    /// Open the claw.
    pub fn claw_open(&mut self) -> Option<usize> {
        let dropped = self.arm.open();
        if let Some(i) = dropped {
            self.events.push(Event::Released(i));
            self.note();
        }
        dropped
    }

    /// The shelf a tin is standing on: `false` the depot's, `true` the relay's.
    pub fn tin_shelved(&self, t: usize) -> Option<bool> {
        let it = &self.items[self.tins[t].item];
        [false, true].into_iter().find(|&mast| it.carried && it.pos.distance(self.shelves[mast as usize][t].0) < 0.05)
    }

    /// Whose a dinner tin is to deal with: Renn's while his dinner is in
    /// it, the depot's once it is empty.
    pub fn tin_for(&self, item: usize) -> Option<usize> {
        self.tins.iter().find(|t| t.item == item).map(|t| if t.full { island::RENN } else { island::MARO })
    }

    /// Work out who would move which tin where, and what the depot's
    /// cooler has on its rack. Nobody is sent anywhere: each of them takes
    /// a tin up when it is within their own reach.
    fn plan_chores(&mut self) -> Load {
        self.chores.clear();
        let Some(bot) = &self.bot else {
            return Load::default();
        };
        let loading = bot.loading(self.minute_of_day(), self.day());
        let home = bot.leg == bot::Leg::Depot && bot.standing_at(bot::BAY);
        let at_mast = bot.at_mast();
        let mut load = Load::default();
        for (t, tin) in self.tins.iter().enumerate() {
            let it = &self.items[tin.item];
            let shelf = self.tin_shelved(t);
            let on_bot = bot.carries(it);
            let holder = self.people.iter().position(|p| p.carrying == Some(tin.item));
            load.full |= on_bot && tin.full;
            load.empty |= on_bot && !tin.full;
            load.empty_waiting |= shelf == Some(true) && !tin.full;
            let put = |mast: bool| {
                let (at, stand) = self.shelves[mast as usize][t];
                Put::Shelf { at, stand }
            };
            // The depot sends dinner up and takes the empty in. The relay
            // keeps dinner and sends the empty down.
            let maro = (island::MARO, if tin.full && loading { Put::Rack } else { put(false) }, shelf == Some(false), home && !loading);
            let renn = (island::RENN, if !tin.full && at_mast { Put::Rack } else { put(true) }, shelf == Some(true), at_mast);
            // On the player's rack it is on its way to somebody: only the
            // one it is for takes it off.
            let passing = self.aboard(tin.item).then(|| if tin.full { island::RENN } else { island::MARO });
            for (who, to, there, unloading) in [maro, renn] {
                let done = if to == Put::Rack { on_bot } else { there };
                // What is on the cooler's rack stays there until it has stopped for them.
                if done || holder.is_some_and(|h| h != who) || (on_bot && !unloading) || passing.is_some_and(|p| p != who) {
                    continue;
                }
                self.chores.push(Chore { who, item: tin.item, to, shelved: shelf.is_some() });
            }
        }
        load
    }

    /// Dinner gets eaten and tins get filled, in their own time.
    fn turn_tins(&mut self) {
        for t in 0..self.tins.len() {
            let shelf = self.tin_shelved(t);
            let held = self.people.iter().any(|p| p.carrying == Some(self.tins[t].item));
            let clock = self.clock;
            let tin = &mut self.tins[t];
            // Left in mid-air by somebody who was called away: it drops.
            if shelf.is_none() && !held && self.items[tin.item].carried {
                self.items[tin.item].carried = false;
                self.items[tin.item].wake();
            }
            let due = match (shelf, tin.full) {
                // Eaten a couple of hours after it reaches the relay.
                (Some(true), true) => Some(clock + 2.0 * 3600.0),
                // Filled for the next run at half past eleven.
                (Some(false), false) => {
                    let at = (clock / DAY).floor() * DAY + 11.5 * 3600.0;
                    Some(if at > clock { at } else { at + DAY })
                }
                _ => None,
            };
            match (due, tin.turns) {
                (None, _) => tin.turns = None,
                (Some(at), None) => tin.turns = Some(at),
                (Some(_), Some(at)) if clock >= at => {
                    tin.full = !tin.full;
                    tin.turns = None;
                }
                _ => {}
            }
        }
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

    /// Is the rover standing on the ferry's deck?
    pub fn on_ferry(&self) -> bool {
        self.world.deck.as_ref().is_some_and(|d| ferry::aboard(d, self.rover.pos))
    }

    /// Move the ferry to where the timetable has it, and with it everything
    /// that is standing on its deck.
    pub fn sail(&mut self) {
        let world = self.world.clone();
        let Some(deck) = &world.deck else {
            return;
        };
        let riding = |p: Vec3| ferry::aboard(deck, p);
        let rover = riding(self.rover.pos);
        let bot = self.bot.as_ref().is_some_and(|b| riding(b.rover.pos));
        let items: Vec<bool> = self.items.iter().map(|it| !it.carried && riding(it.pos)).collect();
        let people: Vec<bool> = self.people.iter().map(|p| p.outdoors() && riding(p.pos)).collect();
        let before = self.ferry;
        self.ferry = Ferry::at(self.minute_of_day());
        // What the pilot would want to know, if the rover is aboard.
        if rover && !self.riding {
            self.events.push(Event::Boarded);
        }
        self.riding = rover;
        if rover && before.berth.is_some() && self.ferry.berth.is_none() {
            self.events.push(Event::Sailed(self.ferry.eastbound));
        }
        if let (true, Some(east)) = (rover, self.ferry.berth)
            && before.ramps[east as usize] > 0.0
            && self.ferry.ramps[east as usize] == 0.0
        {
            self.events.push(Event::Landed(east));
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
        if let Some(b) = self.bot.as_mut().filter(|_| bot) {
            b.rover.pos += by;
        }
        for (it, on) in self.items.iter_mut().zip(items) {
            if on {
                it.pos += by;
            }
        }
        for (p, on) in self.people.iter_mut().zip(people) {
            if on {
                p.pos += by;
            }
            p.man_station(&world);
        }
    }

    fn step(&mut self, input: &Controls) {
        self.sail();
        let was_flooded = self.rover.flooded;
        let load = self.arm.held.and_then(|h| self.items.get(h.item)).map_or(0.0, |it| it.mass);
        self.arm.drive(&self.world, &self.rover, input, load, STEP);
        let round = self.plan_chores();
        self.plan_walls();
        match &mut self.bot {
            Some(bot) => cargo::forces(&mut self.items, &self.world, &mut [&mut self.rover, &mut bot.rover], STEP),
            None => cargo::forces(&mut self.items, &self.world, &mut [&mut self.rover], STEP),
        }
        match self.arm.hold(&self.world, &mut self.rover, &mut self.items, STEP) {
            Some(ClawEvent::Slipped(i)) => self.events.push(Event::Slipped(i)),
            Some(ClawEvent::Took(_)) | None => {}
        }
        let sun = sun_height(self.minute_of_day());
        let air = |sky: &Sky| Air { light: sun - sky.gloom(), wet: sky.wet, rain: sky.rain };
        let (air, bot_air) = (air(&self.sky), air(&self.bot_sky));
        let (minute, day) = (self.minute_of_day(), self.day());
        // The other cooler: solid to this one, and getting on with its day.
        let mut met = 0.0;
        if let Some(bot) = &mut self.bot {
            met = bot::collide(&mut self.rover, &mut bot.rover);
            if met > 1.2 {
                bot.wince = 1.0;
            }
            let controls = bot.think(&self.world, minute, day, round, &self.rover, STEP);
            bot.rover.step(&self.world, &controls, STEP, bot_air);
            if !bot.rover.pos.is_finite() || !bot.rover.vel.is_finite() {
                *bot = Bot::parked(&self.world);
            }
        }
        self.rover.step(&self.world, input, STEP, air);
        if met > self.rover.knock
            && let Some(bot) = &self.bot
        {
            // The other cooler's corner, wherever it came in from.
            self.rover.knock_at = Some(self.rover.rot.inverse() * (bot.rover.pos - self.rover.pos));
        }
        self.rover.knock = self.rover.knock.max(met);
        self.strike();
        self.wear.step(&self.rover, self.sky.rain, self.sky.wet, STEP);
        cargo::integrate(&mut self.items, STEP);
        self.clock += STEP as f64 * TIME_RATE;
        self.over = if self.rover.tipped() && self.rover.vel.length() < 1.0 { self.over + STEP } else { 0.0 };
        let over = self.over > 1.0;
        if over && !self.was_over {
            self.ledger.write(self.clock, self.rover.pos.xz(), Deed::Tipped);
        }
        self.was_over = over;
        self.face.step(STEP);
        let shown = if let Some(sign) = self.face.showing() {
            let item = self.in_question();
            // Everybody knows where the jetty's battery goes.
            let belongs = item.filter(|&i| self.items[i].kind == ItemKind::Battery).map(|_| {
                let c = island::JETTY_CRADLE;
                Vec3::new(c.x, self.world.height(c.x, c.y) + 0.3, c.y)
            });
            // And whose dinner tin it is, and where that person is just now.
            let whose = item.and_then(|i| self.tin_for(i));
            // And which wall is waiting on boards: the village talks.
            let hole = item.filter(|&i| self.items[i].kind == ItemKind::Boards).and_then(|_| self.wants_boards()).map(|h| self.holes[h]);
            let belongs = belongs.or(hole.map(|h| h.sill(&self.world.obstacles[h.ob]) + Vec3::Y * 0.4));
            let whose = whose.or(hole.and_then(|h| h.keeper));
            let belongs = belongs.or(whose.map(|w| {
                let p = &self.people[w];
                let at = if p.outdoors() { p.pos } else { Vec3::new(p.door.x, self.world.height(p.door.x, p.door.y), p.door.y) };
                at + Vec3::Y * p.build.height * 0.6
            }));
            Some(Shown { found: &self.found, heard: &self.heard, sign, serial: self.face.serial, item, belongs, whose })
        } else { None };
        let heard = self.events.len();
        if let (Some(s), Some(bot)) = (shown, &mut self.bot)
            && bot.read(&self.rover, s.sign, s.serial)
        {
            self.events.push(Event::BotAnswered);
        }
        let around = people::Around {
            bot_over: self.bot.as_ref().map_or(0.0, |b| b.over),
            bot: self.bot.as_mut().map(|b| &mut b.rover),
            chores: &self.chores,
            tasks: &self.tasks,
            sore: &self.sore,
            owed: &self.owed,
            shown,
            world: &self.world,
            rover: &mut self.rover,
            arm: &mut self.arm,
            items: &mut self.items,
            clock: self.clock,
            over: self.over,
        };
        people::step(&mut self.people, &mut self.errands, around, STEP, &mut self.events);
        self.work_walls(STEP);
        let mut given = false;
        for event in &self.events[heard..] {
            match *event {
                Event::Answered(_, Answer::Directions(j)) => self.heard[j] = true,
                Event::Gifted(who) => {
                    if let Some(what) = self.owed.iter().find(|(w, _)| *w == who).map(|(_, k)| *k).filter(|&k| !self.wear.has(k)) {
                        self.wear.gifts.push(Gift { what, t: self.clock });
                    }
                    given = true;
                }
                _ => {}
            }
        }
        if given {
            self.owe();
        }
        if let Some(flock) = &mut self.flock {
            let hit = match &mut self.bot {
                Some(bot) => flock.step(&self.world, &mut [&mut self.rover, &mut bot.rover], &self.people, minute, STEP, &mut self.events),
                None => flock.step(&self.world, &mut [&mut self.rover], &self.people, minute, STEP, &mut self.events),
            };
            if hit {
                self.face.wince = 1.2;
            }
            // Sorrel sees one of hers brought back.
            if self.events[heard..].iter().any(|e| matches!(e, Event::Herded(_)))
                && let Some(p) = self.people.get_mut(island::SORREL).filter(|p| p.outdoors() && p.pos.distance(self.rover.pos) < 70.0)
            {
                p.wave = 2.5;
            }
        }
        // Its eyes show what just happened to it.
        if self.events[heard..].iter().any(|e| matches!(e, Event::Handed(..) | Event::Righted(_) | Event::Answered(_, Answer::Wave | Answer::Nod) | Event::Met(_) | Event::BotAnswered | Event::Herded(_) | Event::Followed | Event::Gifted(_))) {
            self.face.glad = 2.5;
        }
        if let Some(bot) = &mut self.bot
            && self.events[heard..].iter().any(|e| matches!(e, Event::Loaded(..) | Event::SetUp(_)))
        {
            bot.glad = 2.5;
        }
        if self.events[heard..].iter().any(|e| matches!(e, Event::Bumped(_) | Event::Answered(_, Answer::Blame))) {
            self.face.wince = 1.2;
        }
        let r = &self.rover;
        if !r.pos.is_finite() || !r.vel.is_finite() {
            self.recover();
            return;
        }
        for i in 0..self.items.len() {
            let it = &mut self.items[i];
            if it.carried {
                continue;
            }
            let lost = !it.pos.is_finite() || !it.vel.is_finite() || !it.rot.is_finite();
            let deep = self.world.water_level(it.pos.x, it.pos.z) > it.pos.y + 0.3;
            it.sunk = if deep { it.sunk + STEP } else { 0.0 };
            // Somebody with a boat hook brings it back, eventually.
            if lost || it.sunk > 8.0 {
                it.send_home();
                if self.arm.held.is_some_and(|h| h.item == i) {
                    self.arm.open();
                }
                self.events.push(Event::FishedOut(i));
            }
        }
        if self.safe_timer + STEP > 1.0 {
            if let Some(bot) = self.bot.as_mut().filter(|b| !b.met && b.rover.pos.distance(self.rover.pos) < 9.0) {
                bot.met = true;
                self.events.push(Event::MetBot);
            }
            self.turn_tins();
            self.mind_walls();
            self.owe();
            self.look_up();
            self.take_stock(false);
        }
        let r = &self.rover;
        self.knock_quiet -= STEP;
        if r.knock > 1.8 && self.knock_quiet <= 0.0 {
            self.events.push(Event::Knock(r.knock));
            self.knock_quiet = 0.4;
            self.face.wince = 0.8;
            if let Some(at) = r.knock_at
                && self.wear.knock(&r.spec, at, r.knock, self.clock, r.pos.xz())
            {
                self.events.push(Event::Scuffed);
            }
        }
        if r.flooded && !was_flooded {
            self.events.push(Event::Flooded);
        }
        let here = Vec2::new(r.pos.x, r.pos.z);
        // Remember good footing every so often, for a recovery to return to.
        self.safe_timer += STEP;
        if self.safe_timer > 1.0 {
            self.safe_timer = 0.0;
            let powered = self.battery_in_cradle();
            if powered != self.jetty_power {
                self.jetty_power = powered;
                self.events.push(Event::JettyPower(powered));
            }
            let r = &self.rover;
            let dry = self.world.ground(here.x, here.y).water.is_none();
            if dry && r.grounded_wheels() == 4 && r.up().y > 0.85 && !r.flooded && r.vel.length() < 9.0 && !self.on_ferry() {
                self.safe = (here, r.heading());
            }
            if let Some(i) = self.world.place_at(here)
                && self.found[i].is_none()
            {
                self.found[i] = Some(self.clock);
                self.events.push(Event::Found(i));
            }
            // Close enough to a signpost to read it.
            let world = self.world.clone();
            for (i, sign) in world.signs.iter().enumerate() {
                if sign.pos.distance(here) < SIGN_READ {
                    let mut news = false;
                    for f in &sign.fingers {
                        news |= !self.heard[f.place] && self.found[f.place].is_none();
                        self.heard[f.place] = true;
                    }
                    if news {
                        self.events.push(Event::Signpost(i));
                    }
                }
            }
        }
        let at_charger = self
            .world
            .places
            .iter()
            .any(|p| {
                (p.charger || (p.name == island::JETTY && self.jetty_power))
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
        // Struts and axles creep to where the spanner left them.
        if self.fitting {
            self.fitting = setup::ease(&mut self.rover.spec, &self.setup.spec(), STEP);
        }
        // Driving off is what makes a setup one to live with: write it down then.
        if let Some(from) = self.bench_from
            && !self.parked()
            && self.rover.speed().abs() > 0.5
        {
            self.bench_from = None;
            if from != self.setup {
                self.events.push(Event::Refitted);
            }
        }
        self.note();
    }

    /// Write down whatever has happened since the ledger last looked.
    fn note(&mut self) {
        let here = self.rover.pos.xz();
        for k in self.noted.min(self.events.len())..self.events.len() {
            let item_at = |i: usize| self.items[i].pos.xz();
            let person_at = |p: usize| self.people[p].pos.xz();
            let (deed, at) = match self.events[k] {
                Event::Took(i) => (Deed::Lifted(i), item_at(i)),
                Event::Slipped(i) => (Deed::Slipped(i), item_at(i)),
                Event::FishedOut(i) => {
                    if let Some(last) = self.ledger.last.get_mut(i) {
                        *last = Whereabouts::Loose;
                    }
                    (Deed::Fished(i), item_at(i))
                }
                Event::Loaded(p, i) => (Deed::Loaded(p, i), person_at(p)),
                Event::JettyPower(on) => (Deed::Cradle(on), island::JETTY_CRADLE),
                Event::Finished(e) => (Deed::Finished(e), person_at(self.errands[e].who)),
                Event::Met(p) => (Deed::Met(p), person_at(p)),
                Event::Bumped(p) => (Deed::Bumped(p), person_at(p)),
                Event::Righted(p) => (Deed::Righted(p), here),
                Event::SetUp(p) => (Deed::SetUp(p), person_at(p)),
                Event::Answered(p, Answer::Point) => match self.in_question() {
                    Some(i) => (Deed::Pointed(p, i), person_at(p)),
                    None => continue,
                },
                Event::Answered(p, Answer::Directions(place)) => (Deed::Directed(p, place), person_at(p)),
                Event::Found(place) => (Deed::Found(place), here),
                Event::Knock(v) if v >= 2.5 => {
                    // One line for a rough stretch, not one for every stone.
                    let recent = self.ledger.entries.last().is_some_and(|e| matches!(e.deed, Deed::Knock(_)) && self.clock - e.t < 900.0);
                    if recent {
                        continue;
                    }
                    (Deed::Knock(v * 3.6), here)
                }
                Event::Flooded => (Deed::Flooded, here),
                Event::Recovered => (Deed::Recovered, here),
                Event::Landed(east) => (Deed::Crossed(east), here),
                Event::MetBot => (Deed::MetBot, here),
                Event::MetFlock => (Deed::MetFlock, here),
                Event::Followed => (Deed::Followed, here),
                Event::Herded(i) => (Deed::Herded(i), here),
                Event::Gifted(p) => (Deed::Gifted(p), here),
                Event::Refitted => (Deed::Tuned(self.setup), here),
                _ => continue,
            };
            self.ledger.write(self.clock, at, deed);
        }
        self.noted = self.events.len();
    }

    /// Work out who has a keepsake for the rover that it does not wear yet.
    fn owe(&mut self) {
        self.owed = wear::KEEPSAKES.into_iter().filter(|&k| k.who() < self.people.len() && self.wear.owed(k.who(), &self.errands, &self.ledger).is_some()).map(|k| (k.who(), k)).collect();
    }

    /// See where every loose thing has got to since the last look, and
    /// write down the ones that changed hands. `quietly` only takes note
    /// of where things are (a new game, a load, a rover set down by hand).
    fn take_stock(&mut self, quietly: bool) {
        let n = self.items.len();
        self.ledger.rides.resize(n, 0.0);
        self.ledger.last.resize(n, Whereabouts::Loose);
        let moved = if quietly { 0.0 } else { (self.rover.odometer - self.ledger.odometer).clamp(0.0, 60.0) };
        self.ledger.odometer = self.rover.odometer;
        let h = self.rover.spec.body_half;
        for i in 0..n {
            let it = &self.items[i];
            let was = self.ledger.last[i];
            let local = self.rover.rot.inverse() * (it.pos - self.rover.pos);
            // A bounce on a rough road is not a fall.
            let over_rack = !it.carried && local.x.abs() < h.x + 0.05 && local.z.abs() < h.z + 0.05 && local.y > 0.0 && local.y < h.y + 0.5;
            let now = if self.arm.held.is_some_and(|held| held.item == i) {
                Whereabouts::Held
            } else if it.carried {
                Whereabouts::Kept
            } else if self.aboard(i) || (was == Whereabouts::Rack && over_rack) {
                Whereabouts::Rack
            } else {
                Whereabouts::Loose
            };
            self.ledger.last[i] = now;
            if quietly {
                continue;
            }
            // It rode this far whether it is still aboard or has just left.
            if matches!(was, Whereabouts::Held | Whereabouts::Rack) {
                self.ledger.rides[i] += moved;
            }
            let deed = match (was, now) {
                _ if was == now => None,
                (_, Whereabouts::Kept) => self.people.iter().position(|p| p.carrying == Some(i)).map(|p| Deed::Handed(p, i)),
                (Whereabouts::Held | Whereabouts::Loose, Whereabouts::Rack) => Some(Deed::Stowed(i)),
                (Whereabouts::Held, Whereabouts::Loose) => Some(Deed::SetDown(i)),
                (Whereabouts::Rack, Whereabouts::Loose) => Some(Deed::Fell(i, self.rover.vel.length() * 3.6)),
                _ => None,
            };
            if let Some(deed) = deed {
                self.ledger.write(self.clock, self.items[i].pos.xz(), deed);
            }
        }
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
        self.events.push(Event::Recovered);
        self.note();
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
        self.noted = 0;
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
