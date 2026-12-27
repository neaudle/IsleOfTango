//! The driver's own bot, left to work by itself.
//!
//! Leaving the wheel is a choice: park it, or leave it working. Left
//! working it is an island machine like the kitchens' bots, on the same
//! streets and with the same troubles, but everything it does is what the
//! driver would have done by hand: a real bag off the depot shelf onto a
//! real shop shelf, a real serving off a pot to someone who missed a meal,
//! tips from real pockets, metres off the cell and the tyres.
//!
//! As it comes it is not good at this. It follows its route to the letter,
//! sticks on steps and in ruts until someone pushes it free, drives into
//! whoever is standing where it was going, and runs its cell flat in the
//! road. Three parts at the depot each cure one of those, and each costs
//! the driver something at the wheel (`bot_kit.rs`).
//!
//! Whatever happened is kept as short notes for the driver to read back.
use super::*;
use crate::kitchen::dish_name;
use crate::town_bots::{berth, snag_words, trip_pose};

/// An idle bot looks for work this often.
const POLL: Minute = 3;
const HAND: Minute = 1;
/// A dead bot lies in the road this long before someone wheels it home.
const FOUND: Minute = 90;
/// A plate nobody wanted is tipped out after this long.
const STALE: Minute = 200;
/// Notes kept for the driver.
const NOTES: usize = 14;
/// A shelf that is not short is topped up no more often than this.
const TOP_UP: Minute = 60;
/// The salt for the hash that picks who notices it.
const SELF: usize = 97;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShiftEnd {
    /// The driver took the wheel or called it in.
    Wheel,
    /// The cell ran flat in the road.
    Flat,
    /// Someone wheeled it back to the depot and put it on the lead.
    Fetched,
    /// It hit one person too many and was carried home.
    Grounded,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShiftNote {
    pub minute: Minute,
    pub text: String,
    pub bad: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shift {
    pub since: Minute,
    /// The room it stands at when it is not on a trip.
    pub room: Id,
    /// Exactly where it stands, when that is not the room's own berth:
    /// where the driver left it, or where it died.
    pub left: Option<(Waypoint, f64)>,
    pub trip: Option<Trip>,
    pub pushed: Option<Pushed>,
    pub ended: Option<(Minute, ShiftEnd)>,
    /// The driver has had the wheel since: the bot is where they put it.
    pub taken: bool,
    /// Told to wait where it is.
    pub hold: bool,
    /// Told to go somewhere.
    pub sent: Option<Id>,
    pub notes: Vec<ShiftNote>,
    pub bags: u32,
    pub plates: u32,
    pub snags: u32,
    pub knocks: u32,
    /// The kit's takings and odometer when it was left.
    pub earned: u64,
    pub odometer: u64,
    pub rested: Minute,
}

impl Shift {
    pub fn working(&self) -> bool {
        self.ended.is_none()
    }
    /// Whether the island, and not the driver, says where the bot is.
    pub fn placed(&self) -> bool {
        !self.taken
    }
}

/// Where the bot is while the island has it.
pub fn shift_pose(data: &Content, shift: &Shift, time: f64) -> BotPose {
    match (&shift.trip, shift.left) {
        (None, Some((xyz, heading))) => BotPose { xyz, heading, rolling: false, stuck: None, helper: None },
        _ => trip_pose(data, shift.room, shift.trip.as_ref(), time),
    }
}

/// Where the bot stands when it is at a place.
pub fn shift_berth(data: &Content, room: Id) -> Waypoint {
    berth(data, room).0
}

/// The way still ahead of a bot on a trip: points along the ground from
/// where it is now to where it is going. Empty when it is standing.
pub fn shift_route(data: &Content, shift: &Shift, time: f64) -> Vec<Waypoint> {
    let Some(trip) = &shift.trip else { return vec![] };
    let clock = trip.clock(time);
    let mut way = vec![];
    for h in trip.hops.iter().filter(|h| clock < h.end as f64) {
        let span = (h.end - h.start).max(1) as f64;
        let done = ((clock - h.start as f64) / span).clamp(0., 1.);
        let leg = data.leg(h.from, h.to);
        const STEPS: usize = 16;
        for k in 0..=STEPS {
            let u = done + (1. - done) * k as f64 / STEPS as f64;
            way.push(leg.sample(h.t0 + (h.t1 - h.t0) * u).0);
        }
    }
    way
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn hop_metres(data: &Content, h: &Hop) -> f64 {
    data.leg(h.from, h.to).length() * (h.t1 - h.t0)
}

impl State {
    pub(crate) fn validate_rover_shift(&self) -> Result<(), String> {
        let (people, rooms) = (self.data.people.len(), self.data.rooms.len());
        let bad = self.rover_shift.as_ref().is_some_and(|s| {
            s.room >= rooms
                || s.sent.is_some_and(|r| r >= rooms)
                || s.pushed.is_some_and(|p| p.by >= people)
                || s.trip.as_ref().is_some_and(|t| {
                    t.to >= rooms
                        || t.hops.iter().any(|h| h.from >= rooms || h.to >= rooms || h.end <= h.start)
                        || matches!(t.errand, BotErrand::Deliver { to } if to >= people)
                        || matches!(t.errand, BotErrand::Load { station } | BotErrand::Stock { station } if station >= rooms)
                        || t.snag.is_some_and(|s| s.helper.is_some_and(|(who, _)| who >= people))
                })
        });
        if bad { Err("invalid bot shift".into()) } else { Ok(()) }
    }
}

impl Sim {
    pub fn rover_shift(&self) -> Option<&Shift> {
        self.s.rover_shift.as_ref()
    }

    fn shift_depot(&self) -> Option<Id> {
        self.salt_stops().first().map(|s| s.depot)
    }

    /// Metres a minute with nobody at the wheel: a brisk walk as it comes.
    fn shift_speed(&self) -> f64 {
        let h = self.s.rover_kit.handling();
        let dents = [1., 0.85, 0.7, 0.3][usize::from(self.s.rover_dents.min(crate::BENT))];
        (f64::from(h.top) * 9.5 * dents).max(8.)
    }

    pub(super) fn shift_note(&mut self, text: String, bad: bool) {
        let minute = self.s.clock.now;
        if let Some(s) = &mut self.s.rover_shift {
            // The same trouble twice running is said once.
            if let Some(last) = s.notes.last_mut().filter(|n| n.text == text) {
                last.minute = minute;
                return;
            }
            s.notes.push(ShiftNote { minute, text, bad });
            if s.notes.len() > NOTES {
                s.notes.remove(0);
            }
        }
    }

    /// The way from one door to another for a bot nobody is driving.
    fn shift_way(&self, from: Id, to: Id, depart: Minute) -> Option<Vec<Hop>> {
        if from == to {
            return Some(vec![]);
        }
        let d = &self.s.data;
        let pass = self.active_residents().map(|p| p.id).find(|&j| d.route_for(j, from, to).is_some())?;
        self.bot_hops(pass, from, to, depart, self.shift_speed())
    }

    /// The driver leaves the bot working where it stands.
    pub fn rover_shift_start(&mut self, at: Waypoint, heading: f64) -> bool {
        if self.s.rover_grounded.is_some() || self.s.rover_bench.is_some() || self.s.rover_kit.fitting.is_some() {
            return false;
        }
        let Some(depot) = self.shift_depot() else { return false };
        let d = &self.s.data;
        // The nearest door or yard it can find its way home from.
        let mut rooms: Vec<(f64, Id)> = (0..d.rooms.len())
            .filter(|&r| d.district(r) == d.district(depot))
            .map(|r| {
                let b = berth(d, r).0;
                ((b[0] - at[0]).hypot(b[1] - at[1]) + (b[2] - at[2]).abs() * 4., r)
            })
            .collect();
        rooms.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let now = self.s.clock.now;
        let room = rooms
            .iter()
            .take(10)
            .map(|&(_, r)| r)
            .find(|&r| r == depot || self.shift_way(r, depot, now).is_some())
            .unwrap_or(depot);
        let kit = &self.s.rover_kit;
        self.s.rover_shift = Some(Shift {
            since: now,
            room,
            left: Some((at, heading)),
            trip: None,
            pushed: None,
            ended: None,
            taken: false,
            hold: false,
            sent: None,
            notes: vec![],
            bags: 0,
            plates: 0,
            snags: 0,
            knocks: 0,
            earned: kit.earned,
            odometer: kit.odometer,
            rested: 0,
        });
        true
    }

    /// The driver takes the wheel again, or calls it in. The bot is theirs
    /// from where it stands, with whatever is in its tray.
    pub fn rover_shift_end(&mut self) {
        let now = self.s.clock.now;
        let Some(s) = &mut self.s.rover_shift else { return };
        s.taken = true;
        s.trip = None;
        s.sent = None;
        s.ended.get_or_insert((now, ShiftEnd::Wheel));
    }

    /// The driver has read the notes.
    pub fn rover_shift_clear(&mut self) {
        if self.s.rover_shift.as_ref().is_some_and(|s| s.taken) {
            self.s.rover_shift = None;
        }
    }

    /// Send the working bot to a place and have it wait there, or (with
    /// nowhere named) tell it to carry on with its round.
    pub fn rover_shift_send(&mut self, room: Option<Id>) -> bool {
        let now = self.s.clock.now;
        let rooms = self.s.data.rooms.len();
        let Some(s) = &mut self.s.rover_shift else { return false };
        if !s.working() || room.is_some_and(|r| r >= rooms) {
            return false;
        }
        s.sent = room;
        s.hold = room.is_some();
        s.rested = 0;
        // Stop at the end of the stretch it is on, not at the far end of
        // the errand.
        if room.is_some()
            && let Some(t) = &mut s.trip
        {
            let clock = t.clock(now as f64);
            if let Some(n) = t.hops.iter().position(|h| clock < h.end as f64) {
                t.hops.truncate(n + 1);
                t.to = t.hops[n].to;
                t.errand = BotErrand::Go;
                let end = t.hops[n].end;
                if t.snag.is_some_and(|s| s.at > end) {
                    t.snag = None;
                }
            }
        }
        true
    }

    pub(super) fn rover_shift_deadline(&self) -> Minute {
        let now = self.s.clock.now;
        let Some(s) = self.s.rover_shift.as_ref().filter(|s| !s.taken) else { return Minute::MAX };
        let mut next = (now / POLL + 1) * POLL;
        if let Some(t) = &s.trip {
            let due = match t.snag {
                Some(g) if g.freed.is_none() => match g.helper {
                    _ if now < g.at => g.at,
                    Some((_, since)) => since + PUSH,
                    None => now + 1,
                },
                _ => t.arrives().unwrap_or(now + 1),
            };
            next = next.min(due);
        }
        next.max(now + 1)
    }

    pub(super) fn update_rover_shift(&mut self) {
        for _ in 0..4 {
            if !self.shift_step() {
                break;
            }
        }
    }

    fn shift_step(&mut self) -> bool {
        let now = self.s.clock.now;
        let Some(s) = self.s.rover_shift.as_ref().filter(|s| !s.taken) else { return false };
        if let Some((since, end)) = s.ended {
            let day = (7..21).contains(&(now % 1440 / 60));
            if end == ShiftEnd::Flat && now >= since + FOUND && now % POLL == 0 && day {
                self.shift_fetched();
            }
            return false;
        }
        if self.s.rover_grounded.is_some() {
            self.shift_grounded();
            return false;
        }
        let Some(trip) = &s.trip else {
            return now % POLL == 0 && now >= s.rested && self.shift_idle();
        };
        if let Some(g) = trip.stuck(now) {
            match g.helper {
                None => {
                    let at = shift_pose(&self.s.data, s, now as f64).xyz;
                    let door = (g.cause == Snagged::Step).then_some(trip.to);
                    if let Some(who) = self.bot_passerby(at, door, SELF) {
                        self.shift_found(who);
                    }
                }
                Some((by, since)) if now >= since + PUSH => {
                    let at = shift_pose(&self.s.data, s, now as f64);
                    let s = self.s.rover_shift.as_mut().unwrap();
                    if let Some(g) = s.trip.as_mut().and_then(|t| t.snag.as_mut()) {
                        g.freed = Some(now);
                    }
                    s.snags += 1;
                    s.pushed = Some(Pushed { by, freed: now, at: at.xyz, heading: at.heading });
                    return true;
                }
                Some(_) => {}
            }
            return false;
        }
        if trip.arrives().is_some_and(|t| now >= t) {
            self.shift_arrives();
            return true;
        }
        false
    }

    /// Whether this trip is one the island gets the better of.
    fn shift_snag(&self, hops: &[Hop], depart: Minute) -> Option<Snag> {
        let roll = draw(self.s.seed, 7900, depart);
        let kit = &self.s.rover_kit;
        let careful = kit.has(Fit::Feelers);
        let wet = self.weather_at(depart).precip;
        let dark = !(6..20).contains(&(depart % 1440 / 60));
        let odds = if careful { 4 } else { 22 }
            + if wet { if careful { 4 } else { 12 } } else { 0 }
            + if dark { if careful { 2 } else { 8 } } else { 0 }
            + if kit.bald() { 10 } else { 0 }
            // Lamps under a crust of mud see less of the road.
            + if crate::Grime::of(kit.soil) == crate::Grime::Caked { 8 } else { 0 };
        if hops.is_empty() || roll % 100 >= odds {
            return None;
        }
        let n = (roll >> 8) as usize % hops.len();
        let hop = hops[n];
        let (cause, at) = if n + 1 == hops.len() && hop.t1 < 1. && (roll >> 20) % 2 == 0 {
            (Snagged::Step, hop.end)
        } else {
            let span = hop.end - hop.start;
            let at = hop.start + (span * (30 + (roll >> 24) % 50) / 100).max(1);
            let climb = self.s.data.leg(hop.from, hop.to).ascent() * (hop.t1 - hop.t0);
            let cause = if wet {
                Snagged::Mud
            } else if climb > 2. {
                Snagged::Slope
            } else if (roll >> 32) % 3 == 0 {
                Snagged::Lost
            } else {
                Snagged::Rut
            };
            (cause, at.min(hop.end))
        };
        Some(Snag { at, cause, helper: None, freed: None })
    }

    /// Set off for a room on an errand. With no way there, says so.
    fn shift_go(&mut self, errand: BotErrand, to: Id) -> bool {
        let now = self.s.clock.now;
        let Some(room) = self.s.rover_shift.as_ref().map(|s| s.room) else { return false };
        let depart = now + HAND;
        let Some(mut hops) = self.shift_way(room, to, depart) else {
            let place = self.s.data.rooms[to].spoken();
            self.shift_note(format!("Could not find a way to {place}"), true);
            if let Some(s) = &mut self.s.rover_shift {
                s.rested = now + TOP_UP;
            }
            return false;
        };
        let d = &self.s.data;
        let mut left = f64::from(self.s.rover_kit.range());
        // With the lamp it will not start what it could not get home from.
        if self.s.rover_kit.has(Fit::Homing)
            && errand != BotErrand::Home
            && let Some(depot) = self.shift_depot()
        {
            let out: f64 = hops.iter().map(|h| hop_metres(d, h)).sum();
            let back: f64 = self
                .shift_way(to, depot, depart)
                .map_or(0., |way| way.iter().map(|h| hop_metres(d, h)).sum());
            if out + back > left * 0.9 {
                let kit = &self.s.rover_kit;
                if room != depot {
                    return self.shift_go(BotErrand::Home, depot);
                }
                if kit.charge < kit.cell() {
                    if self.rover_plug(true) {
                        self.shift_note("Low on charge: put itself on the lead".to_string(), false);
                    }
                } else {
                    let place = d.rooms[to].spoken();
                    self.shift_note(format!("{place} is further than a full cell would get it there and back"), true);
                    self.s.rover_shift.as_mut().unwrap().rested = now + TOP_UP;
                }
                return false;
            }
        }
        // The cell may not last the whole way: it stops where it runs out.
        let mut to = to;
        for n in 0..hops.len() {
            let metres = hop_metres(d, &hops[n]);
            if metres > left {
                let h = &mut hops[n];
                let part = (left / metres).clamp(0.05, 1.);
                h.t1 = h.t0 + (h.t1 - h.t0) * part;
                h.end = h.start + (((h.end - h.start) as f64 * part).ceil() as Minute).max(1);
                to = h.to;
                hops.truncate(n + 1);
                break;
            }
            left -= metres;
        }
        let snag = self.shift_snag(&hops, depart).filter(|g| hops.last().is_some_and(|h| g.at <= h.end));
        self.s.rover_kit.plugged = false;
        let s = self.s.rover_shift.as_mut().unwrap();
        if !hops.is_empty() {
            s.left = None;
        }
        s.trip = Some(Trip { errand, to, depart, hops, snag });
        true
    }

    fn shift_flat(&mut self, at: BotPose) {
        let now = self.s.clock.now;
        let place = self.s.rover_shift.as_ref().map_or(String::new(), |s| self.s.data.rooms[s.room].spoken());
        self.shift_note(format!("Ran its cell flat by {place} and stopped dead"), true);
        let s = self.s.rover_shift.as_mut().unwrap();
        s.left = Some((at.xyz, at.heading));
        s.ended = Some((now, ShiftEnd::Flat));
    }

    fn shift_grounded(&mut self) {
        let now = self.s.clock.now;
        let Some(depot) = self.shift_depot() else { return };
        let by = self.s.rover_grounded.map(|g| self.name(g.by));
        if let Some(by) = by {
            self.shift_note(
                format!("{} carried it back to the depot and left it facing the wall", first(&by)),
                true,
            );
        }
        let s = self.s.rover_shift.as_mut().unwrap();
        s.trip = None;
        s.left = None;
        s.room = depot;
        s.ended = Some((now, ShiftEnd::Grounded));
    }

    /// Someone finds it dead in the road and wheels it home.
    fn shift_fetched(&mut self) {
        let now = self.s.clock.now;
        let Some(depot) = self.shift_depot() else { return };
        let Some(s) = &self.s.rover_shift else { return };
        let at = shift_pose(&self.s.data, s, now as f64).xyz;
        let lain = s.ended.map_or(0, |(t, _)| now - t);
        let place = self.s.data.rooms[s.room].spoken();
        let Some(who) = self.rover_mechanic().or_else(|| self.bot_passerby(at, None, SELF + 1)) else { return };
        let name = self.name(who);
        let hours = lain / 60;
        let long = match hours {
            0 | 1 => "over an hour".to_string(),
            n => format!("{n} hours"),
        };
        let detail = format!(
            "{name} found the visiting delivery bot dead in the road by {place}, its cell flat and nobody driving it. \
             It had lain there {long}. {} wheeled it back to the depot and put it on the lead.",
            first(&name)
        );
        let event = self.log(who, "street", "wheeled the bot home", None, detail, Payload::Bot, vec![]);
        let roll = (draw(self.s.seed, who * 71 + 13, now) % 3) as usize;
        let text = [
            "Flat as a flounder. Who leaves a bot out to work all day with nobody minding it?",
            "Come on, you. Home. Somebody ought to be looking after you.",
            "Dead in the road like a dropped glove. Up. I’ll walk you back.",
        ][roll]
            .to_string();
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who, text }];
        }
        self.remember(
            who,
            event,
            "I found the visiting delivery bot dead in the road and wheeled it back to the depot.".to_string(),
        );
        self.shift_note(format!("{} found it and wheeled it home to the lead", first(&name)), false);
        let s = self.s.rover_shift.as_mut().unwrap();
        s.left = None;
        s.room = depot;
        s.ended = Some((now, ShiftEnd::Fetched));
        self.rover_plug(true);
    }

    /// Someone has seen it stuck and is walking over.
    pub(super) fn shift_found(&mut self, who: Id) {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let Some(s) = &self.s.rover_shift else { return };
        let Some(trip) = &s.trip else { return };
        let Some(snag) = trip.snag else { return };
        let waited = now - snag.at;
        let name = self.name(who);
        let place = trip.hop_at(snag.at).map_or_else(|| d.rooms[trip.to].spoken(), |h| d.rooms[h.to].spoken());
        let person = &d.people[who];
        let (how, did) = snag_words(snag.cause, &place, person);
        let helped = self.s.rover_meals.iter().any(|r| r.who == who) || self.s.rover_favors.iter().any(|r| r.who == who);
        let roll = (draw(self.s.seed, who * 331 + 5, now) % 3) as usize;
        let text = if person.machine.is_some() {
            "Out alone, small cousin? Up you come. That way."
        } else if person.is_child() {
            ["Nobody’s driving it! I’ve got it! I’ve got it!", "It’s the visitor’s one! Push! Push!", "Go on! Go! That way!"][roll]
        } else if helped {
            [
                "You brought me my dinner once. Fair’s fair. Up you come.",
                "On your own today? I owe you one. There.",
                "I know you. Hold still, I’ve got you.",
            ][roll]
        } else if waited >= 60 {
            "How long have you been sat here? And where’s whoever drives you?"
        } else {
            [
                "Nobody at the wheel? Thought not. There. Off you go.",
                "Left you to it, have they? You’re not ready for that. Come on.",
                "It’s the visitor’s bot, out by itself. Mind the step next time.",
            ][roll]
        };
        let cargo = if let Some(m) = self.s.rover_meal {
            let cook = self.name(m.cook);
            format!(" {}’s {} was going cold in its tray.", first(&cook), dish_name(d, m.dish))
        } else if self.s.rover_loaded {
            if self.s.rover_pile > 0 { " It had a pile of salt aboard." } else { " It had a bag of salt aboard." }.to_string()
        } else {
            String::new()
        };
        let after = if waited >= 3 { format!(" It had been there {waited} minutes.") } else { String::new() };
        let detail = format!(
            "{name} found the visiting delivery bot, out working with nobody driving it, {how}, and {did}.{after}{cargo}"
        );
        let parents: Vec<u64> = self.s.rover_meal.map(|m| m.event).into_iter().collect();
        let short = match snag.cause {
            Snagged::Step => "on a step",
            Snagged::Mud => "in the wet",
            Snagged::Slope => "on a slope",
            Snagged::Rut => "in a rut",
            Snagged::Lost => "lost",
            Snagged::Tipped => "on its side",
        };
        let event = self.log(who, "street", "pushed the bot free", None, detail, Payload::Bot, parents);
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who, text: text.to_string() }];
        }
        let a = self.edit(who);
        a.emotion = (a.emotion + 8).min(1000);
        self.remember(who, event, "I found the visiting delivery bot stuck and got it going again.".to_string());
        if snag.cause == Snagged::Mud {
            self.rover_bogged();
        }
        self.rover_pushed_free(who, event);
        let wait = if waited >= 3 { format!(" after {waited} min") } else { String::new() };
        self.shift_note(format!("Stuck {short}. {} pushed it free{wait}", first(&name)), true);
        if let Some(g) = self.s.rover_shift.as_mut().and_then(|s| s.trip.as_mut()).and_then(|t| t.snag.as_mut()) {
            g.helper = Some((who, now));
        }
    }

    /// Without feelers it sometimes drives into whoever is standing where
    /// it was going. They take it up with the bot, as they would at the wheel.
    fn shift_bumps(&mut self, room: Id) {
        let now = self.s.clock.now;
        if self.s.rover_kit.has(Fit::Feelers) || draw(self.s.seed, 8100, now) % 100 >= 9 {
            return;
        }
        let d = &self.s.data;
        let who = self
            .active_residents()
            .map(|p| p.id)
            .filter(|&j| {
                let a = self.get(j);
                a.room == room
                    && !matches!(a.act, Sleep | Travel)
                    && d.people[j].machine.is_none()
                    && d.people[j].born_at.is_none()
            })
            .min_by_key(|&j| draw(self.s.seed, j + 8200, now));
        let Some(who) = who else { return };
        if !self.rover_knock(who, false) {
            return;
        }
        let name = self.name(who);
        let place = self.s.data.rooms[room].spoken();
        self.shift_note(format!("Drove into {} at {place}", first(&name)), true);
        if let Some(s) = &mut self.s.rover_shift {
            s.knocks += 1;
        }
        if self.s.rover_grounded.is_some() {
            self.shift_grounded();
        }
    }

    fn shift_arrives(&mut self) {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let Some(s) = &self.s.rover_shift else { return };
        let end = shift_pose(d, s, now as f64);
        let Some(trip) = self.s.rover_shift.as_mut().and_then(|s| s.trip.take()) else { return };
        let metres: f64 = trip.hops.iter().map(|h| hop_metres(&self.s.data, h)).sum();
        self.s.rover_shift.as_mut().unwrap().room = trip.to;
        let mut metres = metres.round() as u32;
        while metres > 0 {
            let part = metres.min(400);
            self.rover_rolled(part);
            metres -= part;
        }
        if self.s.rover_kit.flat() && !(self.shift_depot() == Some(trip.to) && trip.errand == BotErrand::Home) {
            self.shift_flat(end);
            return;
        }
        self.shift_bumps(trip.to);
        if self.s.rover_shift.as_ref().is_none_or(|s| !s.working()) {
            return;
        }
        let place = self.s.data.rooms[trip.to].spoken();
        let before = self.s.rover_kit.earned;
        let tipped = |sim: &Sim| match sim.s.rover_kit.earned - before {
            0 => String::new(),
            n => {
                let who = sim.s.rover_kit.ledger.last().map(|t| sim.name(t.who)).unwrap_or_default();
                format!(". {} tipped {n}", first(&who))
            }
        };
        match trip.errand {
            BotErrand::Load { station } => {
                if self.rover_transfer(station, false) {
                    self.shift_go(BotErrand::Stock { station }, station);
                } else {
                    self.shift_note("Went to the depot for salt and found the shelf bare".to_string(), true);
                    self.s.rover_shift.as_mut().unwrap().rested = now + TOP_UP;
                }
            }
            BotErrand::Stock { station } => {
                if self.rover_transfer(station, true) {
                    let tip = tipped(self);
                    self.shift_note(format!("Put a bag of salt on the shelf at {place}{tip}"), false);
                    let short = self.salt_stops().iter().any(|s| s.station == station && s.bags < s.low);
                    let s = self.s.rover_shift.as_mut().unwrap();
                    s.bags += 1;
                    if !short {
                        s.rested = now + TOP_UP;
                    }
                } else {
                    self.shift_note(format!("Took salt to {place} and found the shelf full"), true);
                }
            }
            BotErrand::Fetch { pot } => {
                if !self.rover_meal_take(pot) {
                    self.shift_note(format!("Went to {place} for a plate and the pot was empty"), true);
                    self.s.rover_shift.as_mut().unwrap().rested = now + 20;
                }
            }
            BotErrand::Deliver { to } => {
                let Some(meal) = self.s.rover_meal else { return };
                let dish = format!(
                    "{} of {}",
                    crate::carried::unit_of(&self.s.data, meal.dish),
                    dish_name(&self.s.data, meal.dish)
                );
                let there = self.get(to).room == trip.to && self.get(to).act != Travel;
                let whom = self.name(to);
                if there && self.rover_meal_give(to) && self.s.rover_meal.is_none() {
                    let tip = tipped(self);
                    self.shift_note(format!("Brought {} a {dish} at {place}{tip}", first(&whom)), false);
                    self.s.rover_shift.as_mut().unwrap().plates += 1;
                } else {
                    // It was sent to a place, and it is literal about that.
                    let mut others: Vec<Id> = self
                        .active_residents()
                        .map(|p| p.id)
                        .filter(|&j| {
                            let a = self.get(j);
                            j != to && a.room == trip.to && !matches!(a.act, Sleep | Travel) && a.hunger >= 120
                        })
                        .collect();
                    others.sort_by_key(|&j| (std::cmp::Reverse(self.get(j).hunger), j));
                    let got = others.into_iter().find(|&j| self.rover_meal_give(j) && self.s.rover_meal.is_none());
                    if let Some(j) = got {
                        let name = self.name(j);
                        let tip = tipped(self);
                        self.shift_note(
                            format!(
                                "Took {}’s {dish} to {place}. {} was not there, so {} had it{tip}",
                                first(&whom),
                                first(&whom),
                                first(&name)
                            ),
                            true,
                        );
                        self.s.rover_shift.as_mut().unwrap().plates += 1;
                    } else {
                        self.shift_note(
                            format!("Took a {dish} to {place} for {} and nobody wanted it", first(&whom)),
                            true,
                        );
                        self.s.rover_shift.as_mut().unwrap().rested = now + 15;
                    }
                }
            }
            BotErrand::Home => {
                if crate::Grime::of(self.s.rover_kit.soil) >= crate::Grime::Muddy && self.rover_wash() {
                    self.shift_note("Came home muddy and got itself hosed down".to_string(), false);
                } else if self.rover_plug(true) {
                    self.shift_note("Went home and put itself on the lead".to_string(), false);
                }
            }
            BotErrand::Go => {
                let sent = self.s.rover_shift.as_ref().and_then(|s| s.sent);
                if sent == Some(trip.to) {
                    self.s.rover_shift.as_mut().unwrap().sent = None;
                    self.shift_note(format!("Waiting at {place}, as told"), false);
                }
            }
        }
    }

    /// Standing somewhere with nothing in hand: what next.
    fn shift_idle(&mut self) -> bool {
        let now = self.s.clock.now;
        let Some(s) = &self.s.rover_shift else { return false };
        let (room, sent, hold) = (s.room, s.sent, s.hold);
        let kit = &self.s.rover_kit;
        if kit.fitting.is_some() || self.s.rover_bench.is_some() {
            return false;
        }
        if let Some(to) = sent {
            if to == room {
                self.s.rover_shift.as_mut().unwrap().sent = None;
                return false;
            }
            if !self.shift_go(BotErrand::Go, to) {
                self.s.rover_shift.as_mut().unwrap().sent = None;
                return false;
            }
            return true;
        }
        if hold || kit.plugged {
            return false;
        }
        let Some(depot) = self.shift_depot() else { return false };
        if kit.flat() {
            let at = shift_pose(&self.s.data, s, now as f64);
            self.shift_flat(at);
            return false;
        }
        if kit.has(Fit::Homing) && kit.charge * 4 < kit.cell() {
            if room == depot {
                // Home anyway: a bot that knows the depot gets itself
                // cleaned up there when someone is in to do it.
                if crate::Grime::of(self.s.rover_kit.soil) >= crate::Grime::Muddy && self.rover_wash() {
                    self.shift_note("Came home muddy and got itself hosed down".to_string(), false);
                    return false;
                }
                if self.rover_plug(true) {
                    self.shift_note("Low on charge: put itself on the lead".to_string(), false);
                }
                return false;
            }
            return self.shift_go(BotErrand::Home, depot);
        }
        // The lamp knows where the hose is too: caked, with nothing in the
        // tray and someone in at the depot, it goes home to be cleaned.
        if kit.has(Fit::Homing)
            && crate::Grime::of(kit.soil) == crate::Grime::Caked
            && self.s.rover_meal.is_none()
            && !self.s.rover_loaded
            && self.rover_mechanic().is_some()
        {
            if room != depot {
                return self.shift_go(BotErrand::Home, depot);
            }
            if self.rover_wash() {
                self.shift_note("Caked in mud: got itself hosed down".to_string(), false);
            }
            return false;
        }
        if let Some(meal) = self.s.rover_meal {
            if now >= meal.took + STALE {
                self.shift_tips_out(meal);
                return true;
            }
            let call = self
                .meal_calls()
                .into_iter()
                .find(|c| self.shift_way(room, c.room, now).is_some());
            return call.is_some_and(|c| self.shift_go(BotErrand::Deliver { to: c.who }, c.room));
        }
        let stops = self.salt_stops();
        if self.s.rover_loaded {
            let stop = stops.iter().filter(|s| s.space).min_by_key(|s| (s.bags, s.station));
            return stop.is_some_and(|s| self.shift_go(BotErrand::Stock { station: s.station }, s.station));
        }
        // A plate for someone kept at their work comes before a shelf.
        if kit.has(Fit::HotBox) {
            let d = &self.s.data;
            let pots = self.open_pots();
            let job = self.meal_calls().into_iter().find_map(|c| {
                let pot = pots
                    .iter()
                    .filter(|p| d.district(p.room) == d.district(c.room) && p.room != c.room)
                    .min_by_key(|p| p.serial)?;
                self.shift_way(pot.room, c.room, now)?;
                self.shift_way(room, pot.room, now)?;
                Some(*pot)
            });
            if let Some(pot) = job {
                return self.shift_go(BotErrand::Fetch { pot: pot.serial }, pot.room);
            }
        }
        let wanted = |s: &&SaltStop| s.space && s.available > 0;
        let stop = stops
            .iter()
            .filter(wanted)
            .filter(|s| s.bags < s.low)
            .min_by_key(|s| (s.bags, s.station))
            .or_else(|| stops.iter().filter(wanted).min_by_key(|s| (s.bags, s.station)));
        let Some(stop) = stop else { return false };
        let (station, from) = (stop.station, stop.depot);
        self.shift_go(BotErrand::Load { station }, from)
    }

    /// Nobody wanted the plate and it has gone cold.
    fn shift_tips_out(&mut self, meal: RoverMeal) {
        let d = &self.s.data;
        let dish = dish_name(d, meal.dish).to_string();
        let unit = crate::carried::unit_of(d, meal.dish);
        let detail = format!(
            "The visiting delivery bot, out by itself, carried a {unit} of {dish} round until it went cold. It was tipped out."
        );
        self.log(
            meal.cook,
            "kitchen",
            "bot spilled a bowl",
            None,
            detail,
            Payload::Item { item: meal.dish, container: None, quantity: 1, used: false },
            vec![meal.event],
        );
        self.s.rover_meal = None;
        self.shift_note(format!("Carried a plate of {dish} round until it went cold"), true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left_at_the_depot(sim: &mut Sim) {
        let depot = sim.salt_stops()[0].depot;
        let (at, heading) = berth(&sim.s.data, depot);
        assert!(sim.rover_shift_start(at, heading));
    }

    fn week(seed: u64, fits: &[Fit], days: u64) -> (Sim, Shift) {
        let mut sim = Sim::new(seed, crate::EVERYONE);
        sim.advance(8 * 60);
        sim.s.rover_kit.fitted = fits.to_vec();
        left_at_the_depot(&mut sim);
        let start = sim.s.clock.now;
        let mut last = sim.s.rover_shift.clone().unwrap();
        for minute in (start + 1..=start + days * 1440).step_by(7) {
            sim.advance(minute);
            sim.s.validate_rover_shift().unwrap();
            let s = sim.s.rover_shift.as_ref().unwrap();
            let pose = shift_pose(&sim.s.data, s, minute as f64);
            assert!(pose.xyz.iter().all(|v| v.is_finite()));
            last = s.clone();
            if !s.working() && s.ended.is_some_and(|(_, e)| e != ShiftEnd::Flat) {
                break;
            }
        }
        (sim, last)
    }

    /// As it comes, a bot left to itself does real work and comes to grief.
    #[test]
    fn a_stock_bot_left_working_stocks_shelves_and_runs_itself_flat() {
        let (sim, s) = week(42, &[], 3);
        for n in &s.notes {
            println!("{} {}", n.minute, n.text);
        }
        println!("{:?} bags {} plates {} snags {} knocks {}", s.ended, s.bags, s.plates, s.snags, s.knocks);
        assert!(s.bags >= 1, "never stocked a shelf");
        assert_eq!(s.plates, 0, "a stock bot carries no plates");
        assert_eq!(sim.s.rover_deliveries, u64::from(s.bags));
        assert!(sim.s.rover_kit.odometer > s.odometer + 100);
        // Nothing sends it home to charge: sooner or later it stops dead,
        // and somebody wheels it back.
        assert!(matches!(s.ended, Some((_, ShiftEnd::Fetched | ShiftEnd::Flat | ShiftEnd::Grounded))), "{:?}", s.ended);
        assert!(s.notes.iter().any(|n| n.bad));
    }

    /// With all three parts it keeps itself going and feeds people too.
    #[test]
    fn a_fitted_bot_keeps_itself_charged_and_carries_plates() {
        let (sim, s) = week(42, &[Fit::Feelers, Fit::Homing, Fit::HotBox], 4);
        for n in &s.notes {
            println!("{} {}", n.minute, n.text);
        }
        println!("{:?} bags {} plates {} snags {} knocks {}", s.ended, s.bags, s.plates, s.snags, s.knocks);
        assert!(s.working(), "{:?}", s.ended);
        assert_eq!(s.knocks, 0);
        assert!(s.bags + s.plates >= 3);
        assert!(s.plates >= 1, "never carried a plate");
        assert!(sim.s.rover_kit.earned >= s.earned);
        assert!(s.notes.iter().any(|n| n.text.contains("lead")), "never went home to charge");
    }

    /// The driver can send it somewhere to wait, take the wheel with its
    /// cargo aboard, and read what happened.
    #[test]
    fn sent_held_and_taken_back() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(9 * 60);
        left_at_the_depot(&mut sim);
        let stop = sim.salt_stops()[0];
        assert!(sim.rover_shift_send(Some(stop.station)));
        let now = sim.s.clock.now;
        sim.advance(now + 90);
        let s = sim.rover_shift().unwrap().clone();
        assert_eq!(s.room, stop.station, "{:?}", s.notes);
        assert!(s.hold && s.trip.is_none() && s.sent.is_none());
        assert_eq!(s.bags, 0, "it waits where it was sent");
        assert!(sim.rover_shift_send(None));
        sim.advance(now + 400);
        let moved = sim.rover_shift().unwrap().clone();
        assert!(moved.trip.is_some() || moved.bags > 0 || !moved.working(), "{:?}", moved.notes);
        let loaded = (sim.s.rover_loaded, sim.s.rover_meal);
        sim.rover_shift_end();
        let s = sim.rover_shift().unwrap();
        assert!(s.taken && !s.working());
        assert_eq!(loaded, (sim.s.rover_loaded, sim.s.rover_meal));
        let (state, agents) = sim.snapshot();
        let back = Sim::restore(state, agents).unwrap();
        assert_eq!(back.s.rover_shift, sim.s.rover_shift);
        sim.rover_shift_clear();
        assert!(sim.rover_shift().is_none());
    }
}
