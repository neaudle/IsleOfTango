//! Off the back of the truck.
//!
//! Whoever drives a long road with something they are fetching puts it
//! in the bed behind them, where nothing holds it but the tailgate. The
//! soft place in every road (`soft`) is also its roughest: a truck that
//! takes the ruts at speed throws whatever is loose in the back, and
//! now and then part of a load goes over the tailgate there.
//!
//! Somebody riding in the bed sees it go and bangs on the cab roof; a
//! driver alone sometimes catches it in the mirror. Then the truck
//! stands a little way on while one of them walks back for it. Otherwise
//! nobody knows. The truck comes in short, the driver finds out with
//! the tailgate down, and what fell lies in the road where it stopped
//! rolling: a real part of a real load, owed to the room that was
//! waiting for it.
//!
//! It stays there until someone brings it in. Its owner stops for it
//! the next time they drive that road, either way. Anyone else driving
//! the way it was going stops too, unless there is something between
//! them and the owner. And the delivery bot can pick it up and take it
//! to the owner or to the door it was meant for (`rover_brings_fallen`).
//! A driver who has come in short ropes the load down for a few days.
//!
//! What must stay true:
//! - Nothing is made or lost. What goes over the tailgate comes out of
//!   that driver's load, and goes into the store it was bound for when
//!   it is brought in.
//! - A thing in the road is in one place: lying, in one truck, or on
//!   the bot.
//! - The picture (`sim_preview::tailgate`) draws the same fall, the
//!   same walk back and the same thing lying there; it decides nothing.
use super::*;

/// How long a driver ropes a load down after coming in short.
const TIED: Minute = 4 * 1440;
/// Things the island will leave lying in its roads at once.
const LYING: usize = 6;
/// How far past the ruts a thing stops rolling, metres.
const ROLL: f64 = 5.;
/// How long before a hand comes down on the cab roof, minutes.
const SEEN: f64 = 0.07;
/// How far short of a thing in the road a truck pulls up, metres.
const SHORT: f64 = 7.;
/// What somebody on foot in the road makes with a truck waiting,
/// metres a minute.
const TROT: f64 = 130.;

/// Part of a load going over the tailgate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shed {
    /// The minute it goes, with its fraction, and how far along.
    pub at: f64,
    pub frac: f64,
    pub resource: Id,
    /// Kilograms that went.
    pub kg: usize,
    /// Where it stops rolling.
    pub spot: Waypoint,
    /// What `roll` said about the mirror.
    pub mirror: bool,
    #[serde(default)]
    pub told: bool,
    /// Lying in the road as this, if nobody saw it go.
    #[serde(default)]
    pub lies: Option<u32>,
}

/// The truck standing while somebody walks to a thing in the road and
/// comes back with it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Retrieve {
    pub who: Id,
    pub at: f64,
    pub hold: f64,
    /// Where the truck stands, and where the thing lies.
    pub pull: f64,
    pub spot: Waypoint,
    pub resource: Id,
    /// A thing somebody else lost, or this truck did on another day.
    #[serde(default)]
    pub found: Option<u32>,
    #[serde(default)]
    pub done: bool,
}

impl Retrieve {
    /// The stoop, as a share of the stop: before it the walk out, after
    /// it the walk back with the thing in hand.
    pub const STOOP: [f64; 2] = [0.46, 0.6];
    const DOWN: f64 = 0.1;
    const UP: f64 = 0.88;

    /// The thing is off the ground and in the fetcher's hands, or back
    /// in the bed.
    pub fn lifted(&self, t: f64) -> bool {
        t >= self.at + self.hold * (Self::STOOP[0] + Self::STOOP[1]) / 2.
    }

    pub fn stowed(&self, t: f64) -> bool {
        t >= self.at + self.hold * Self::UP
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Taker {
    /// In the bed of the truck on this drive.
    Truck(u32),
    Bot,
}

/// Something lying in a road that fell off a truck.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fallen {
    pub serial: u32,
    pub resource: Id,
    pub kg: usize,
    /// The drive it fell from, and the way that was going.
    pub run: u32,
    pub from: Id,
    pub to: Id,
    pub at: Waypoint,
    pub since: Minute,
    pub owner: Id,
    /// The room that was waiting for it.
    pub dest: Id,
    #[serde(default)]
    pub taken: Option<Taker>,
    /// Put down again somewhere no truck will see it.
    #[serde(default)]
    pub astray: bool,
}

/// What a load of this is called when it is one thing in the road.
pub fn bundle(data: &Content, resource: Id) -> String {
    let r = &data.resources[resource];
    let name = r.name.to_lowercase();
    let key = r.key.as_str();
    if key.contains("driftwood") {
        "bundle of driftwood".into()
    } else if key.contains("steel") || key.contains("cable") {
        format!("bundle of {name}")
    } else if key.contains("rope") {
        "coil of rope".into()
    } else if key.contains("cloth") || key.contains("linen") {
        format!("bolt of {name}")
    } else if key.contains("water") {
        "can of spring water".into()
    } else {
        format!("sack of {name}")
    }
}

impl Run {
    /// The minute the truck gets to `frac` along the stretch.
    pub fn time_at(&self, frac: f64) -> f64 {
        let (mut t0, mut f0) = (self.start as f64 + START, 0.);
        for (at, hold, pull, _) in self.halts() {
            if frac <= f0 + (at - t0) / self.pace {
                break;
            }
            (t0, f0) = (at + hold, pull);
        }
        t0 + (frac - f0).max(0.) * self.pace
    }

    /// Standing for somebody gone to pick something up.
    pub fn fetching(&self, t: f64) -> Option<&Retrieve> {
        self.fetch.as_ref().filter(|f| t >= f.at && t < f.at + f.hold)
    }

    /// Whoever is down in the road after a thing, from leaving their
    /// place in the truck until they are back in it.
    pub(super) fn fetcher(&self, data: &Content, who: Id, t: f64, truck: Waypoint, heading: f64) -> Option<LiftPose> {
        let f = self.fetching(t).filter(|f| f.who == who)?;
        let seat = if who == self.driver { 0 } else { self.stops.iter().find(|s| s.who == who && s.answer == Answer::Aboard && s.met != Met::Gone)?.seat };
        let pose = |person, facing, phase, phase_t| Some(LiftPose { person, facing, phase, phase_t, seat, truck, heading });
        let place = from_truck(truck, heading, seat_offset(seat));
        let [right, forward, _] = seat_offset(seat);
        let foot = from_truck(truck, heading, if seat < 2 { [right * 2.6, forward, 0.] } else { [right * 0.6, -2.75, 0.] });
        // A step short of it, to bend over it.
        let way = toward(foot, f.spot, heading);
        let by = [f.spot[0] - way.cos() * 0.8, f.spot[1] - way.sin() * 0.8, f.spot[2]];
        let _ = data;
        let u = (t - f.at) / f.hold;
        let [stoop, rise] = Retrieve::STOOP;
        if u < Retrieve::DOWN {
            pose(lerp(place, foot, u / Retrieve::DOWN), heading, Phase::Down, u / Retrieve::DOWN)
        } else if u < stoop {
            let c = (u - Retrieve::DOWN) / (stoop - Retrieve::DOWN);
            pose(lerp(foot, by, c), way, Phase::Walking, c)
        } else if u < rise {
            pose(by, way, Phase::Fetching, (u - stoop) / (rise - stoop))
        } else if u < Retrieve::UP {
            let c = (u - rise) / (Retrieve::UP - rise);
            pose(lerp(by, foot, c), toward(by, foot, heading), Phase::Walking, c)
        } else {
            let c = (u - Retrieve::UP) / (1. - Retrieve::UP);
            pose(lerp(foot, place, c), heading, Phase::Climbing, c)
        }
    }
}

impl Sim {
    /// Everything lying in a road, in a truck that picked it up or on
    /// the bot, that fell off the back of a truck.
    pub fn fallen(&self) -> &[Fallen] {
        &self.s.lifts.fallen
    }

    fn tied(&self, i: Id) -> bool {
        self.s.lifts.tied.iter().any(|&(who, until)| who == i && until > self.s.clock.now)
    }

    fn tie_down(&mut self, i: Id) {
        let until = self.s.clock.now + TIED;
        let tied = &mut self.s.lifts.tied;
        tied.retain(|&(who, was)| who != i && was + TIED > until);
        tied.push((i, until));
    }

    /// A truck has just pulled away with something loose in the back:
    /// whether the ruts will have part of it, and where.
    pub(super) fn plan_shed(&self, k: usize) -> Option<Shed> {
        let run = &self.s.lifts.recent[k];
        let d = &self.s.data;
        let load = self.get(run.driver).carried.filter(|c| c.lifted != Minute::MAX && c.vehicle.is_none() && c.kg >= 2)?;
        if run.bog.is_some() || self.tied(run.driver) || self.s.lifts.fallen.len() >= LYING {
            return None;
        }
        let metres = d.leg(run.from, run.to).length();
        let frac = self.soft_spots().iter().find_map(|s| s.along(d, run.from, run.to))?;
        let clear = BOG_CLEAR / metres;
        if !(clear * 0.5..=1. - clear * 0.5).contains(&frac) {
            return None;
        }
        // Wet ruts are deeper, and a drift is a ramp.
        let odds = match self.soft_wet(d.leg(run.from, run.to).sample(frac).0[2]) {
            Wet::Dry => 30,
            Wet::Mud => 50,
            Wet::Snow => 40,
        };
        let roll = draw(self.s.seed, run.driver * 73 + 9_320, run.start);
        if roll % 100 >= odds {
            return None;
        }
        let leg = d.leg(run.from, run.to);
        let (p, heading) = leg.sample((frac + ROLL / metres).min(1.));
        let side = if roll / 100 % 2 == 0 { 0.7 } else { -0.7 };
        let spot = [p[0] + heading.sin() * side, p[1] - heading.cos() * side, p[2]];
        Some(Shed { at: run.time_at(frac), frac, resource: load.resource, kg: load.kg.div_ceil(2).min(load.kg - 1), spot, mirror: roll / 200 % 100 < 35, told: false, lies: None })
    }

    /// The minute something goes over the tailgate: who sees it, and
    /// what becomes of it if nobody does.
    pub(super) fn shed_minute(&mut self, k: usize) {
        let now = self.s.clock.now;
        let run = self.s.lifts.recent[k].clone();
        let Some(shed) = run.shed.clone().filter(|s| !s.told && (s.at.floor() as Minute) <= now) else { return };
        self.s.lifts.recent[k].shed.as_mut().unwrap().told = true;
        let driver = run.driver;
        // Only a load that is still in the truck can leave it.
        let Some(load) = self.get(driver).carried.filter(|c| c.lifted != Minute::MAX && c.resource == shed.resource && c.kg > shed.kg) else {
            self.s.lifts.recent[k].shed = None;
            return;
        };
        if run.bog.is_some() || self.get(driver).start != run.start {
            self.s.lifts.recent[k].shed = None;
            return;
        }
        let d = &self.s.data;
        let metres = d.leg(run.from, run.to).length();
        let back = run.stops.iter().find(|s| s.answer == Answer::Aboard && s.met == Met::Done && s.seat >= 2 && s.at + s.hold < shed.at && d.people[s.who].age >= 10).map(|s| s.who);
        let who = back.or(shed.mirror.then_some(driver));
        if let Some(who) = who {
            // The truck stands a little way on, and waits.
            let at = shed.at + SEEN;
            let pull = shed.frac + SEEN / run.pace;
            if pull + 40. / metres < 1. {
                let far = (pull - shed.frac) * metres - ROLL;
                let hold = 0.3 + 2. * far.max(4.) / TROT;
                let was = run.end;
                let kept: Vec<Stop> = run.stops.iter().filter(|s| s.at < at).cloned().collect();
                self.s.lifts.recent[k].fetch = Some(Retrieve { who, at, hold, pull, spot: shed.spot, resource: shed.resource, found: None, done: false });
                let (stops, _) = self.plan_stops(k, kept, at + hold, pull, None);
                self.s.lifts.recent[k].stops = stops;
                self.retime_run(k, was);
                return;
            }
        }
        // Nobody saw. It lies where it stopped, and the truck goes on light.
        self.edit(driver).carried = Some(Carried { kg: load.kg - shed.kg, ..load });
        let lifts = &mut self.s.lifts;
        let serial = lifts.fell;
        lifts.fell += 1;
        lifts.fallen.push(Fallen { serial, resource: shed.resource, kg: shed.kg, run: run.serial, from: run.from, to: run.to, at: shed.spot, since: now, owner: driver, dest: load.to, taken: None, astray: false });
        lifts.recent[k].shed.as_mut().unwrap().lies = Some(serial);
    }

    /// A truck coming up on a thing lying in its road.
    pub(super) fn found_minute(&mut self, k: usize) {
        let now = self.s.clock.now;
        let run = &self.s.lifts.recent[k];
        if run.fetch.is_some() || self.s.lifts.fallen.is_empty() {
            return;
        }
        let t = now as f64;
        let d = &self.s.data;
        let driver = run.driver;
        let driving = self.s.lifts.trucks.get(run.truck).is_some_and(|t| t.driver == Some(driver)) && self.get(driver).start == run.start;
        let (cur, standing) = run.frac_at(t);
        if !driving || standing.is_some() || t <= run.start as f64 + START || run.bogged(t).is_some() || run.bog.as_ref().is_some_and(|b| !b.out && b.at > t) || run.shed.as_ref().is_some_and(|s| !s.told) {
            return;
        }
        let leg = d.leg(run.from, run.to);
        let metres = leg.length();
        let mut best: Option<(f64, &Fallen)> = None;
        for f in self.s.lifts.fallen.iter().filter(|f| f.taken.is_none() && !f.astray && f.since < now) {
            let same = (f.from, f.to) == (run.from, run.to);
            if !same && (f.to, f.from) != (run.from, run.to) {
                continue;
            }
            // Its owner stops for it either way; anyone else only when
            // they are taking it where it was going.
            if f.owner != driver && (!same || self.lift_grudge(driver, f.owner)) {
                continue;
            }
            let near = |x: f64| {
                let p = leg.sample(x).0;
                (p[0] - f.at[0]).hypot(p[1] - f.at[1])
            };
            let n = (metres / 4.).ceil().max(1.);
            let Some(frac) = (0..=n as usize).map(|i| i as f64 / n).min_by(|a, b| near(*a).total_cmp(&near(*b))).filter(|x| near(*x) < 9.) else { continue };
            let pull = frac - SHORT / metres;
            if pull > cur + 31. / metres && best.is_none_or(|(b, _)| pull < b) {
                best = Some((pull, f));
            }
        }
        let Some((pull, f)) = best else { return };
        let at = run.time_at(pull).max(t);
        let hold = 0.3 + 2. * SHORT / TROT;
        let fetch = Retrieve { who: driver, at, hold, pull, spot: f.at, resource: f.resource, found: Some(f.serial), done: false };
        let was = run.end;
        let kept: Vec<Stop> = run.stops.iter().filter(|s| s.at < at).cloned().collect();
        self.s.lifts.recent[k].fetch = Some(fetch);
        let (stops, bog) = self.plan_stops(k, kept, at + hold, pull, None);
        let run = &mut self.s.lifts.recent[k];
        run.stops = stops;
        if run.bog.as_ref().is_some_and(|b| b.at > at) {
            run.bog = bog;
        }
        self.retime_run(k, was);
    }

    /// Somebody has the thing off the ground: what is said about it.
    pub(super) fn fetch_minute(&mut self, k: usize) {
        let now = self.s.clock.now;
        let run = self.s.lifts.recent[k].clone();
        let Some(f) = run.fetch.clone().filter(|f| !f.done && f.lifted(now as f64)) else { return };
        self.s.lifts.recent[k].fetch.as_mut().unwrap().done = true;
        let driver = run.driver;
        let nd = first(&self.name(driver)).to_string();
        let road = self.road_name(run.from, run.to);
        let what = bundle(&self.s.data, f.resource);
        let pick = (draw(self.s.seed, driver * 79 + 9_321, run.start) % 3) as usize;
        let Some(serial) = f.found else {
            // Their own, seen going.
            let (text, said) = if f.who == driver {
                (
                    format!("A {what} went over the tailgate of {nd}'s truck in the ruts on {road}. {nd} saw it go in the mirror, stopped and walked back for it."),
                    vec![Line { who: driver, text: ["Oh no you don't.", "I saw that. I saw you.", "Every time. The same ruts."][pick].into() }],
                )
            } else {
                let nw = first(&self.name(f.who)).to_string();
                (
                    format!("A {what} went over the tailgate of {nd}'s truck in the ruts on {road}. {nw}, in the back, banged on the cab roof, got down and ran back for it."),
                    vec![
                        Line { who: f.who, text: ["Stop! Stop! You've dropped half of it!", "Whoa! Your load's in the road!", "Hold up! Something went over!"][pick].into() },
                        Line { who: driver, text: ["Was that what that was.", "I thought that was you banging about.", "Good thing somebody's looking backwards."][pick].into() },
                    ],
                )
            };
            let event = self.log(driver, SYSTEM, "dropped and fetched", (f.who != driver).then_some(f.who), text, Payload::Lift { serial: run.serial }, run.event.into_iter().collect());
            if let Some(e) = self.s.event_mut(event) {
                e.said = said;
            }
            if f.who != driver {
                let bond = self.edit(driver).bonds.entry(f.who).or_default();
                bond.trust = (bond.trust + 1).min(40);
                if bond.cause == 0 {
                    bond.cause = event;
                }
                self.remember(f.who, event, format!("I ran back along {road} for a {what} that had gone off {nd}'s truck."));
            }
            self.tie_down(driver);
            return;
        };
        let Some(n) = self.s.lifts.fallen.iter().position(|x| x.serial == serial && x.taken.is_none()) else { return };
        self.s.lifts.fallen[n].taken = Some(Taker::Truck(run.serial));
        let owner = self.s.lifts.fallen[n].owner;
        let no = first(&self.name(owner)).to_string();
        let (text, line) = if owner == driver {
            (
                format!("{nd} stopped the truck on {road} for the {what} that had gone off the back of it, and threw it in again."),
                ["There you are.", "Still here. Nobody wanted you either.", "Right where I thought."][pick].to_string(),
            )
        } else {
            (
                format!("{nd} stopped the truck on {road} for a {what} lying in it, and threw it in the back."),
                [format!("That'll be {no}'s."), "Somebody's short of this.".to_string(), format!("{no} came in light. Well, well.")][pick].clone(),
            )
        };
        let event = self.log(driver, SYSTEM, "picked up from the road", (owner != driver).then_some(owner), text, Payload::Lift { serial: run.serial }, run.event.into_iter().collect());
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who: driver, text: line }];
        }
    }

    /// The truck is in: the driver finds out what is not in the back.
    pub(super) fn settle_shed(&mut self, k: usize) {
        let run = self.s.lifts.recent[k].clone();
        let Some(serial) = run.shed.as_ref().and_then(|s| s.lies) else { return };
        let Some(f) = self.s.lifts.fallen.iter().find(|f| f.serial == serial).cloned() else { return };
        let driver = run.driver;
        let nd = first(&self.name(driver)).to_string();
        let road = self.road_name(run.from, run.to);
        let place = self.s.data.rooms[run.to].spoken();
        let what = bundle(&self.s.data, f.resource);
        let pick = (draw(self.s.seed, driver * 83 + 9_322, run.start) % 3) as usize;
        let text = format!("{nd} got down at {place} and found the back of the truck lighter than it left. A {what}, {} kg, is lying somewhere on {road}.", f.kg);
        let event = self.log(driver, SYSTEM, "came in short", None, text, Payload::Lift { serial: run.serial }, run.event.into_iter().collect());
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who: driver, text: ["It was all there when I left.", "It'll be at the hole. It's always the hole.", "Who's had half my load?"][pick].into() }];
        }
        self.remember(driver, event, format!("I came in short off {road}: a {what} went off the back of the truck somewhere."));
        self.tie_down(driver);
    }

    /// What was lost is put in the store it was bound for.
    fn stow_fallen(&mut self, n: usize) -> Fallen {
        let f = self.s.lifts.fallen.remove(n);
        let kg = f.kg.min(self.resource_store_room(f.resource));
        self.s.resources[f.resource].stored += kg;
        // A store filled in the meantime leaves the rest where the
        // material is worked from.
        self.s.resources[f.resource].gathered += f.kg - kg;
        f
    }

    /// A truck that picked something up has arrived, or come off the
    /// road with it: it is brought in.
    pub(super) fn bring_in_found(&mut self) {
        let now = self.s.clock.now;
        while let Some((n, serial)) = self.s.lifts.fallen.iter().enumerate().find_map(|(n, f)| match f.taken {
            Some(Taker::Truck(serial)) if self.s.lifts.recent.iter().all(|r| r.serial != serial || r.settled) => Some((n, serial)),
            _ => None,
        }) {
            let finder = self.s.lifts.recent.iter().find(|r| r.serial == serial).map(|r| (r.driver, r.from, r.to, r.event));
            let f = self.stow_fallen(n);
            let Some((finder, from, to, cause)) = finder else { continue };
            let what = bundle(&self.s.data, f.resource);
            let road = self.road_name(from, to);
            let (nf, no) = (first(&self.name(finder)).to_string(), first(&self.name(f.owner)).to_string());
            let lay = span(now.saturating_sub(f.since));
            let pick = (draw(self.s.seed, finder * 89 + 9_323, f.since) % 3) as usize;
            if finder == f.owner {
                let event = self.log(finder, SYSTEM, "brought in what fell", None, format!("{nf} brought in the {what} that lay on {road} for {lay}."), Payload::Lift { serial }, cause.into_iter().collect());
                self.remember(finder, event, format!("I found my {what} on {road} where it fell, and brought it in."));
                continue;
            }
            let event = self.log(finder, SYSTEM, "brought in what fell", Some(f.owner), format!("{nf} brought in the {what} {no} lost on {road}. It had lain there {lay}."), Payload::Lift { serial }, cause.into_iter().collect());
            if let Some(e) = self.s.event_mut(event) {
                e.said = vec![Line { who: finder, text: [format!("Tell {no} it's in the store. And to buy some rope."), format!("{no}'s, off the road. Don't all thank me."), "Found in the ruts. It's somebody's supper fire.".to_string()][pick].clone() }];
            }
            let bond = self.edit(f.owner).bonds.entry(finder).or_default();
            bond.trust = (bond.trust + 1).min(40);
            if bond.familiar < 6 {
                bond.familiar += 1;
            }
            if bond.cause == 0 {
                bond.cause = event;
            }
            self.remember(f.owner, event, format!("{nf} brought in the {what} I lost off the truck on {road}."));
        }
    }

    /// The delivery bot has the thing off the ground.
    pub fn rover_lifts_fallen(&mut self, serial: u32) -> bool {
        let Some(f) = self.s.lifts.fallen.iter_mut().find(|f| f.serial == serial && f.taken.is_none()) else { return false };
        f.taken = Some(Taker::Bot);
        true
    }

    /// The bot has put it down again, here.
    pub fn rover_sets_fallen(&mut self, serial: u32, at: Waypoint) -> bool {
        let Some(f) = self.s.lifts.fallen.iter_mut().find(|f| f.serial == serial && f.taken == Some(Taker::Bot)) else { return false };
        // Close to where it lay, a truck will still see it.
        f.astray = (f.at[0] - at[0]).hypot(f.at[1] - at[1]) > 6.;
        f.at = at;
        f.taken = None;
        true
    }

    /// The bot has brought it to its owner (`handed`) or to the door it
    /// was meant for.
    pub fn rover_brings_fallen(&mut self, serial: u32, handed: bool) -> bool {
        let Some(n) = self.s.lifts.fallen.iter().position(|f| f.serial == serial && f.taken == Some(Taker::Bot)) else { return false };
        let now = self.s.clock.now;
        let f = self.stow_fallen(n);
        let what = bundle(&self.s.data, f.resource);
        let road = self.road_name(f.from, f.to);
        let no = first(&self.name(f.owner)).to_string();
        let door = self.s.data.rooms[f.dest].spoken();
        let lay = span(now.saturating_sub(f.since));
        let pick = (draw(self.s.seed, f.owner * 97 + 9_324, f.since) % 3) as usize;
        let text = if handed {
            format!("The delivery bot brought {no} the {what} that went off the back of the truck on {road}. It had lain there {lay}.")
        } else {
            format!("The delivery bot left the {what} {no} lost on {road} at {door}. It had lain there {lay}.")
        };
        let event = self.log(f.owner, SYSTEM, "brought in by the bot", None, text, Payload::Lift { serial: f.run }, vec![]);
        if handed && let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who: f.owner, text: ["That's mine! Where did you find that?", "You went and got it. You actual marvel.", "I looked for that. Twice. Give it here."][pick].into() }];
        }
        self.rover_tip(f.owner, 2, Thanks::Found);
        self.rover_helped(f.owner, Some(event), Earned::Found);
        self.remember(f.owner, event, format!("The delivery bot brought back the {what} I lost off the truck on {road}."));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kilograms(sim: &Sim, resource: Id) -> usize {
        let r = &sim.s.resources[resource];
        r.gathered + r.stored
            + sim.agents.iter().filter_map(|a| a.carried).filter(|c| c.resource == resource && c.lifted != Minute::MAX).map(|c| c.kg).sum::<usize>()
            + sim.fallen().iter().filter(|f| f.resource == resource).map(|f| f.kg).sum::<usize>()
    }

    /// Nine days of the whole island: loads go over tailgates, some
    /// are seen and fetched, some lie in the road until a truck brings
    /// them in, and the bot can bring one in and be thanked.
    #[test]
    fn loads_go_off_the_back_and_are_brought_in() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut kinds = BTreeMap::<String, u32>::new();
        let (mut last, mut bot, mut most) = (0, 0, 0);
        let mut seen = BTreeSet::new();
        for minute in 1..=9 * 1440u64 {
            sim.advance(minute);
            for e in sim.s.events.iter().filter(|e| e.id > last && e.system == SYSTEM && matches!(e.kind.as_str(), "dropped and fetched" | "came in short" | "picked up from the road" | "brought in what fell" | "brought in by the bot")) {
                *kinds.entry(e.kind.clone()).or_default() += 1;
                println!("{:>2}d {:02}:{:02} {}", e.time / 1440, e.time % 1440 / 60, e.time % 60, e.detail);
                for l in &e.said {
                    println!("          {}: {}", sim.name(l.who), l.text);
                }
            }
            last = sim.s.events.iter().map(|e| e.id).max().unwrap_or(last).max(last);
            most = most.max(sim.fallen().len());
            for r in sim.lift_runs().iter().filter(|r| !r.settled && r.planned) {
                assert_eq!(sim.get(r.driver).end, r.end, "the driver arrives with the truck");
                if let Some(f) = &r.fetch {
                    assert!(f.at >= r.start as f64 && f.at + f.hold <= r.end as f64 + 1e-6, "a fetch inside the drive");
                }
            }
            for f in sim.fallen() {
                assert!(f.kg > 0);
                assert!(f.taken != Some(Taker::Bot) || bot > 0);
            }
            // Every second thing that has lain a few hours, the bot goes for.
            let lying: Vec<u32> = sim.fallen().iter().filter(|f| f.taken.is_none() && f.since + 30 < minute && seen.insert(f.serial)).map(|f| f.serial).collect();
            for serial in lying {
                if serial % 2 == 1 {
                    continue;
                }
                let f = sim.fallen().iter().find(|f| f.serial == serial).unwrap().clone();
                let before = kilograms(&sim, f.resource);
                let tips = sim.s.rover_kit.tips;
                assert!(sim.rover_lifts_fallen(serial) && !sim.rover_lifts_fallen(serial));
                assert!(sim.rover_brings_fallen(serial, true) && !sim.rover_brings_fallen(serial, true));
                assert_eq!(kilograms(&sim, f.resource), before, "nothing made or lost");
                assert!(sim.s.rover_kit.tips >= tips);
                bot += 1;
            }
        }
        println!("{kinds:?}, most lying at once {most}, brought in by the bot {bot}, still lying {}", sim.fallen().len());
        assert!(kinds.get("came in short").copied().unwrap_or(0) >= 1, "nothing was ever lost unseen");
        assert!(kinds.get("dropped and fetched").copied().unwrap_or(0) >= 1, "nobody ever saw one go");
        let brought = |kind| kinds.get(kind).copied().unwrap_or(0);
        assert!(brought("brought in what fell") + brought("brought in by the bot") >= 1, "nothing that fell unseen was ever brought in");
        assert!(bot >= 1);
    }

    #[test]
    fn a_fetch_holds_the_truck_and_the_fetcher_walks_there_and_back() {
        let mut r = Run { serial: 0, truck: 0, driver: 0, from: 0, to: 1, start: 100, end: 130, pace: 20., bays: [0, 0], stops: vec![], planned: true, settled: false, event: None, bog: None, shed: None, fetch: None };
        let free = r.arrives();
        assert!((r.time_at(0.5) - (100. + START + 10.)).abs() < 1e-9);
        r.fetch = Some(Retrieve { who: 0, at: 110.4, hold: 1., pull: 0.5, spot: [0.; 3], resource: 0, found: None, done: false });
        assert!((r.arrives() - free - 1.).abs() < 1e-9);
        assert_eq!(r.frac_at(110.9).0, 0.5);
        assert!(!r.moving(110.9) && r.moving(111.5));
        assert!((r.time_at(0.75) - (free - 5. + 1.)).abs() < 1e-9);
        let f = r.fetch.as_ref().unwrap();
        assert!(!f.lifted(110.8) && f.lifted(111.) && f.stowed(111.39));
    }
}
