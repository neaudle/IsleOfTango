//! The island's own delivery bots: coolers on wheels that belong to a
//! kitchen, not to a visitor, and get on with their work whether or not
//! anyone is watching.
//!
//! A bot waits outside the kitchen it belongs to. When someone in its town
//! has worked through a meal and a pot stands open, it lifts one real
//! serving (the same serving a visitor's bot would lift) and sets off along
//! the streets people walk. It never goes indoors: it stops at the door.
//!
//! Nobody is driving. It follows its route to the letter, so the island
//! gets the better of it now and then: a doorstep, wet ground, a slope, a
//! rut, or it simply loses its bearings. Then it sits where it stuck until
//! someone who is really close by walks over and pushes it free. Who that
//! was, and how long the plate sat cooling, is part of what the plate's
//! eater hears about. People it has fed, and people who keep having to
//! rescue it, leave something on it: a ribbon, a paper star, a cap.
//!
//! Where a bot is at any moment is a pure function of its trip and the
//! clock (`town_bot_pose`), so whoever draws it and the island agree.
use super::*;
use crate::kitchen::dish_name;

/// Metres a bot covers in a minute. A walker does about eighty.
const SPEED: f64 = 62.;
/// An idle bot looks for work this often.
const POLL: Minute = 5;
/// Handing over, or being loaded.
const HAND: Minute = 1;
/// From someone noticing a stuck bot to its wheels being on the road again.
pub const PUSH: Minute = 3;
/// How near someone has to be to notice a stuck bot.
const EARSHOT: f64 = 34.;
/// A plate older than this is no longer hot.
const COLD: Minute = 100;
/// A plate nobody wanted is tipped out after this long.
const STALE: Minute = 200;
/// Hunger from which a bot is sent to someone still at their work.
const WANTED: i32 = 180;
const AT_IT: Minute = 30;
/// Hunger from which it is sent to someone who is not working, and how
/// much longer they must mean to stay where they are.
const FAMISHED: i32 = 265;
const STAYS: Minute = 15;
/// A bot back at its door sits on its lead this long before going out again.
const REST: Minute = 50;
const FLEET: usize = 4;
const TRIMS: usize = 5;
const NAMES: [&str; FLEET] = ["Biscuit", "Number Nine", "Limpet", "Old Pim"];

/// What got the better of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Snagged {
    Step,
    Mud,
    Slope,
    Rut,
    Lost,
    /// Knocked over by something that ran into it.
    Tipped,
}

/// What ran into a bot hard enough to matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Struck {
    /// The visitor's own delivery bot.
    Visitor,
    /// A truck, van or shuttle.
    Vehicle,
}

/// Something a resident left on a bot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trim {
    Ribbon,
    Star,
    Sprig,
    Cap,
    Pennant,
    /// A straw hat nobody will own up to. Only the visitor's bot has
    /// turned up in one so far (`bot_looks.rs`).
    Hat,
    /// Tied on by someone it has run into once too often. People hear it
    /// coming.
    Bell,
}

/// One stretch of a trip: part of the walk between two neighbouring rooms.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hop {
    pub from: Id,
    pub to: Id,
    pub t0: f64,
    pub t1: f64,
    pub start: Minute,
    pub end: Minute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snag {
    /// The minute of the trip's own clock at which it sticks.
    pub at: Minute,
    pub cause: Snagged,
    /// Who is coming over, and since when.
    pub helper: Option<(Id, Minute)>,
    pub freed: Option<Minute>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotErrand {
    Fetch { pot: u32 },
    Deliver { to: Id },
    Home,
    /// The driver's own bot, working alone (`bot_shift.rs`): to the depot
    /// for a bag meant for a shop, to the shop with it, or wherever it was
    /// sent.
    Load { station: Id },
    Stock { station: Id },
    Go,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trip {
    pub errand: BotErrand,
    /// The room it is making for.
    pub to: Id,
    pub depart: Minute,
    pub hops: Vec<Hop>,
    pub snag: Option<Snag>,
}

impl Trip {
    /// The trip's own clock: it stands still while the bot is stuck.
    pub(crate) fn clock(&self, time: f64) -> f64 {
        match self.snag {
            Some(s) if time >= s.at as f64 => match s.freed {
                Some(f) if time >= f as f64 => time - (f - s.at) as f64,
                _ => s.at as f64,
            },
            _ => time,
        }
    }
    /// When it gets there, unless it is stuck with nobody come yet.
    pub fn arrives(&self) -> Option<Minute> {
        let end = self.hops.last().map_or(self.depart + HAND, |h| h.end);
        match self.snag {
            None => Some(end),
            Some(Snag { at, freed: Some(f), .. }) => Some(end + (f - at)),
            Some(_) => None,
        }
    }
    pub fn stuck(&self, now: Minute) -> Option<Snag> {
        self.snag.filter(|s| s.freed.is_none() && now >= s.at)
    }
    pub(crate) fn hop_at(&self, minute: Minute) -> Option<&Hop> {
        self.hops.iter().rev().find(|h| h.start < minute).or(self.hops.first())
    }
}

/// What one resident and one bot have been to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotFriend {
    pub who: Id,
    pub fed: u32,
    pub pushed: u32,
    /// Times it has run into them.
    #[serde(default)]
    pub bumped: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotTrim {
    pub kind: Trim,
    pub by: Id,
    pub at: Minute,
}

/// Who last set it going and where, for whoever draws them walking away.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pushed {
    pub by: Id,
    pub freed: Minute,
    pub at: Waypoint,
    pub heading: f64,
}

/// The last time it had to be pushed, for whoever gets the plate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rescue {
    pub by: Id,
    pub waited: Minute,
    pub event: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TownBot {
    pub name: String,
    /// The kitchen it belongs to and waits outside.
    pub home: Id,
    /// Where it stands when it is not on a trip.
    pub room: Id,
    pub trip: Option<Trip>,
    pub plate: Option<RoverMeal>,
    /// Plates it has got to someone.
    pub runs: u32,
    /// Times it has had to be pushed.
    pub snags: u32,
    pub friends: Vec<BotFriend>,
    pub trims: Vec<BotTrim>,
    /// A rescue on the way with the plate it still carries.
    pub rescue: Option<Rescue>,
    /// Not before this minute does it go out again.
    #[serde(default)]
    pub rested: Minute,
    /// Times the visitor's bot has knocked it loose.
    #[serde(default)]
    pub shunts: u32,
    #[serde(default)]
    pub pushed: Option<Pushed>,
    /// What last knocked it over, until someone has set it up again.
    #[serde(default)]
    pub struck: Option<Struck>,
    /// When it last ran into somebody.
    #[serde(default)]
    pub bumped: Minute,
}

/// Where a bot is and what it is doing, for whoever draws or meets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotPose {
    pub xyz: Waypoint,
    pub heading: f64,
    pub rolling: bool,
    pub stuck: Option<Snagged>,
    /// Who is coming to push it, and since which minute.
    pub helper: Option<(Id, Minute)>,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// How a bot was found stuck, and what whoever found it did about it.
pub(crate) fn snag_words(cause: Snagged, place: &str, person: &Person) -> (String, &'static str) {
    let how = match cause {
        Snagged::Step => format!("wedged against the step at {place} with its wheels still turning"),
        Snagged::Mud => format!("bogged to the axles in the wet on the way to {place}"),
        Snagged::Slope => format!("stalled on the slope up to {place}, rolling back each time it tried"),
        Snagged::Rut => format!("going round in a slow circle with one wheel down a rut, short of {place}"),
        Snagged::Lost => format!("stopped dead short of {place}, turning from side to side as if it had forgotten the way"),
        Snagged::Tipped => format!("lying on its side on the way to {place} with its wheels turning in the air"),
    };
    let did = if person.machine.is_some() {
        "picked it up in one hand and set it down facing the right way"
    } else if cause == Snagged::Tipped {
        "heaved it back onto its wheels"
    } else if person.is_child() {
        "shoved it free with a good deal of shouting"
    } else {
        match cause {
            Snagged::Step => "tipped it back and lifted its front wheels over",
            Snagged::Mud => "put a boot behind it and heaved it out",
            Snagged::Slope => "walked it up the slope with a hand on its lid",
            Snagged::Rut => "lifted the wheel out",
            Snagged::Lost => "turned it round by the handle and gave it a pat to send it off",
            Snagged::Tipped => "heaved it back onto its wheels",
        }
    };
    (how, did)
}

fn person_can_bell(person: &Person) -> bool {
    person.machine.is_none() && !person.is_child()
}

fn local(data: &Content, room: Id, x: f64, y: f64) -> Waypoint {
    let r = &data.rooms[room];
    let (s, c) = data.yaw(room).sin_cos();
    [r.x + x * c + y * s, r.y - x * s + y * c, r.z]
}

/// Where a bot waits at a room: beside the door, out of the doorway.
pub(crate) fn berth(data: &Content, room: Id) -> (Waypoint, f64) {
    let r = &data.rooms[room];
    if data.door(room).is_some() {
        let (s, c) = data.yaw(room).sin_cos();
        (local(data, room, r.door_x + 2.4, r.depth / 2. + 1.1), c.atan2(s))
    } else {
        let a = data.anchor(room);
        ([a[0] + 2.5, a[1] + 2., a[2]], 0.)
    }
}

/// How far along a leg the street side of a room's door is.
fn kerb(data: &Content, leg: &Leg, room: Id) -> f64 {
    let points = leg.points();
    let outward = points.first() == Some(&data.anchor(room));
    let fallback = if outward { 0. } else { 1. };
    let Some(door) = data.door(room) else { return fallback };
    let Some(at) = points.iter().position(|p| *p == door) else { return fallback };
    let stop = if outward { (at + 1).min(points.len() - 1) } else { at.saturating_sub(1) };
    let along = |n: usize| {
        points[..=n]
            .windows(2)
            .map(|w| (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1]).hypot(w[0][2] - w[1][2]))
            .sum::<f64>()
    };
    let whole = leg.length();
    if whole > 0. { along(stop) / whole } else { fallback }
}

/// Where the bot is at `time` (minutes, fractional for whoever draws it).
pub fn town_bot_pose(data: &Content, bot: &TownBot, time: f64) -> BotPose {
    trip_pose(data, bot.room, bot.trip.as_ref(), time)
}

/// Where any bot is that stands at `room` or is out on `trip`.
pub fn trip_pose(data: &Content, room: Id, trip: Option<&Trip>, time: f64) -> BotPose {
    let parked = |room: Id| {
        let (xyz, heading) = berth(data, room);
        BotPose { xyz, heading, rolling: false, stuck: None, helper: None }
    };
    let Some(trip) = trip else { return parked(room) };
    let Some(last) = trip.hops.last() else { return parked(room) };
    let stuck = trip.snag.filter(|s| s.freed.is_none() && time >= s.at as f64);
    let clock = trip.clock(time);
    let hop = trip
        .hops
        .iter()
        .find(|h| clock < h.end as f64)
        .unwrap_or(last);
    let span = (hop.end - hop.start) as f64;
    let u = ((clock - hop.start as f64) / span).clamp(0., 1.);
    let (xyz, heading) = data.leg(hop.from, hop.to).sample(hop.t0 + (hop.t1 - hop.t0) * u);
    BotPose {
        xyz,
        heading,
        rolling: stuck.is_none() && clock > trip.hops[0].start as f64 && clock < last.end as f64,
        stuck: stuck.map(|s| s.cause),
        helper: stuck.and_then(|s| s.helper),
    }
}

impl TownBot {
    fn friend(&mut self, who: Id) -> &mut BotFriend {
        let at = self.friends.iter().position(|f| f.who == who).unwrap_or_else(|| {
            self.friends.push(BotFriend { who, fed: 0, pushed: 0, bumped: 0 });
            self.friends.len() - 1
        });
        &mut self.friends[at]
    }
}

impl State {
    pub(crate) fn validate_town_bots(&self) -> Result<(), String> {
        let (people, rooms, now) = (self.data.people.len(), self.data.rooms.len(), self.clock.now);
        let bad = self.town_bots.iter().any(|b| {
            b.home >= rooms
                || b.room >= rooms
                || b.friends.iter().any(|f| f.who >= people)
                || b.trims.iter().any(|t| t.by >= people || t.at > now)
                || b.rescue.is_some_and(|r| r.by >= people)
                || b.pushed.is_some_and(|p| p.by >= people || p.freed > now)
                || b.plate.is_some_and(|m| {
                    m.dish >= self.data.items.len()
                        || m.cook >= people
                        || m.counter >= self.data.objects.len()
                        || m.took > now
                })
                || b.trip.as_ref().is_some_and(|t| {
                    t.to >= rooms
                        || t.depart > now + HAND
                        || t.hops.iter().any(|h| h.from >= rooms || h.to >= rooms || h.end <= h.start)
                        || matches!(t.errand, BotErrand::Deliver { to } if to >= people)
                        || t.snag.is_some_and(|s| s.helper.is_some_and(|(who, _)| who >= people))
                })
        });
        if bad { Err("invalid town bot".into()) } else { Ok(()) }
    }
}

impl Sim {
    pub fn town_bots(&self) -> &[TownBot] {
        &self.s.town_bots
    }

    /// What a bot is called in a sentence the first time it comes up.
    fn bot_title(&self, k: usize) -> String {
        let b = &self.s.town_bots[k];
        let home = &self.s.data.rooms[b.home].name;
        let home = home.strip_prefix("The ").unwrap_or(home);
        let home = if home.contains(' ') { home.to_string() } else { home.to_lowercase() };
        format!("{}, the {home}’s delivery bot,", b.name)
    }

    /// The next minute a bot needs the island's attention.
    pub(super) fn town_bot_deadline(&self) -> Minute {
        let now = self.s.clock.now;
        let mut next = (now / POLL + 1) * POLL;
        for t in self.s.town_bots.iter().filter_map(|b| b.trip.as_ref()) {
            let due = match t.snag {
                Some(s) if s.freed.is_none() => match s.helper {
                    _ if now < s.at => s.at,
                    Some((_, since)) => since + PUSH,
                    None => now + 1,
                },
                _ => t.arrives().unwrap_or(now + 1),
            };
            next = next.min(due);
        }
        next.max(now + 1)
    }

    pub(super) fn update_town_bots(&mut self) {
        let now = self.s.clock.now;
        if now % POLL == 0 {
            self.commission_bots();
        }
        for k in 0..self.s.town_bots.len() {
            for _ in 0..4 {
                if !self.town_bot_step(k) {
                    break;
                }
            }
        }
    }

    /// A kitchen with a pot on gets a bot of its own, the first time.
    fn commission_bots(&mut self) {
        for pot in self.open_pots() {
            let d = &self.s.data;
            let bots = &self.s.town_bots;
            if bots.len() >= FLEET
                || d.rooms[pot.room].outdoor
                || d.door(pot.room).is_none()
                || bots.iter().any(|b| b.home == pot.room)
                || bots.iter().filter(|b| d.district(b.home) == d.district(pot.room)).count() >= 2
                || !self.active_residents().map(|p| p.id).any(|j| {
                    let room = self.get(j).room;
                    room != pot.room
                        && d.district(room) == d.district(pot.room)
                        && self.bot_wanted(j)
                        && self.bot_hops(j, pot.room, room, 0, SPEED).is_some()
                })
            {
                continue;
            }
            let name = NAMES[bots.len()].to_string();
            self.s.town_bots.push(TownBot {
                name,
                home: pot.room,
                room: pot.room,
                trip: None,
                plate: None,
                runs: 0,
                snags: 0,
                friends: vec![],
                trims: vec![],
                rescue: None,
                rested: 0,
                shunts: 0,
                pushed: None,
                struck: None,
                bumped: 0,
            });
        }
    }

    fn town_bot_step(&mut self, k: usize) -> bool {
        let now = self.s.clock.now;
        let Some(trip) = &self.s.town_bots[k].trip else {
            return now % POLL == 0 && self.bot_idle(k);
        };
        if let Some(s) = trip.stuck(now) {
            return match s.helper {
                None => {
                    if let Some(who) = self.bot_helper(k) {
                        self.bot_found(k, who);
                    }
                    false
                }
                Some((by, since)) if now >= since + PUSH => {
                    let at = town_bot_pose(&self.s.data, &self.s.town_bots[k], now as f64);
                    let bot = &mut self.s.town_bots[k];
                    if let Some(s) = bot.trip.as_mut().and_then(|t| t.snag.as_mut()) {
                        s.freed = Some(now);
                    }
                    bot.snags += 1;
                    bot.struck = None;
                    bot.pushed = Some(Pushed { by, freed: now, at: at.xyz, heading: at.heading });
                    true
                }
                Some(_) => false,
            };
        }
        if trip.arrives().is_some_and(|t| now >= t) {
            self.bot_arrives(k);
            return true;
        }
        false
    }

    /// Whether a plate should go out to someone: kept at their work through
    /// a meal, or gone properly hungry somewhere there is nothing to eat,
    /// with nobody already on the way to them.
    fn bot_wanted(&self, j: Id) -> bool {
        let now = self.s.clock.now;
        let a = self.get(j);
        let d = &self.s.data;
        let kept = a.act == Work && a.hunger >= WANTED && now >= a.start + AT_IT;
        let gone_without = !matches!(a.act, Work | Sleep | Travel | Eat)
            && a.hunger >= FAMISHED
            && now >= a.start + 5
            && a.end >= now + STAYS;
        (kept || gone_without)
            && a.carrying.is_none()
            && d.people[j].machine.is_none()
            && d.people[j].born_at.is_none()
            && self.can_interrupt_routine(j)
            && !self.s.kitchen.pots.iter().any(|p| p.done.is_none() && d.objects[p.counter].room == a.room)
            && !self.s.kitchen.runs.iter().any(|r| r.to == j && r.end.is_none())
            && !self
                .s
                .town_bots
                .iter()
                .any(|b| b.trip.as_ref().is_some_and(|t| t.errand == BotErrand::Deliver { to: j }))
    }

    /// The hungriest person in the bot's own town it could get to.
    fn bot_call(&self, k: usize, from: Id) -> Option<(Id, Vec<Hop>)> {
        let d = &self.s.data;
        let town = d.district(self.s.town_bots[k].home);
        let mut calls: Vec<Id> = self
            .active_residents()
            .map(|p| p.id)
            .filter(|&j| d.district(self.get(j).room) == town && self.bot_wanted(j))
            .collect();
        calls.sort_by_key(|&j| (self.get(j).act != Work, std::cmp::Reverse(self.get(j).hunger), j));
        let depart = self.s.clock.now + HAND;
        calls
            .into_iter()
            .find_map(|j| Some((j, self.bot_hops(j, from, self.get(j).room, depart, SPEED)?)))
    }

    /// The way from one room's door to another's, along the walks people
    /// use. A bot does not go indoors, over water or up a trail.
    pub(super) fn bot_hops(&self, pass: Id, from: Id, to: Id, depart: Minute, speed: f64) -> Option<Vec<Hop>> {
        let d = &self.s.data;
        if from == to {
            return Some(vec![]);
        }
        let mut rooms = vec![from];
        rooms.extend(d.route_for(pass, from, to)?);
        if rooms.iter().any(|&r| {
            matches!(d.rooms[r].portal, Portal::Trail | Portal::Sea)
        }) {
            return None;
        }
        let indoors = |r: Id| !d.rooms[r].outdoor;
        let mut first = 0;
        while first + 1 < rooms.len() && indoors(rooms[first]) && indoors(rooms[first + 1]) {
            first += 1;
        }
        let mut hops: Vec<Hop> = vec![];
        let mut clock = depart;
        for w in rooms[first..].windows(2) {
            let (a, b) = (w[0], w[1]);
            let leg = d.leg(a, b);
            let t0 = if hops.is_empty() && indoors(a) { kerb(d, leg, a) } else { 0. };
            let stop = indoors(b);
            let t1 = if stop { kerb(d, leg, b) } else { 1. };
            if t1 > t0 {
                let minutes = ((leg.length() * (t1 - t0) / speed).ceil() as Minute).max(1);
                hops.push(Hop { from: a, to: b, t0, t1, start: clock, end: clock + minutes });
                clock += minutes;
            }
            if stop {
                break;
            }
        }
        Some(hops)
    }

    /// Whether this trip is one the island gets the better of, where and how.
    fn bot_snag(&self, k: usize, hops: &[Hop], depart: Minute) -> Option<Snag> {
        let roll = draw(self.s.seed, 7700 + k, depart);
        let wet = self.weather_at(depart).precip;
        let dark = !(6..20).contains(&(depart % 1440 / 60));
        let odds = 6 + if wet { 10 } else { 0 } + if dark { 5 } else { 0 };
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

    fn bot_sets_off(&mut self, k: usize, errand: BotErrand, to: Id, hops: Vec<Hop>) {
        let depart = self.s.clock.now + HAND;
        let snag = self.bot_snag(k, &hops, depart);
        self.s.town_bots[k].trip = Some(Trip { errand, to, depart, hops, snag });
    }

    fn bot_goes_home(&mut self, k: usize) {
        let (home, room) = (self.s.town_bots[k].home, self.s.town_bots[k].room);
        let depart = self.s.clock.now + HAND;
        // Anyone may walk to a kitchen door: the cook's own way will do.
        let pass = self
            .active_residents()
            .map(|p| p.id)
            .find(|&j| self.s.data.route_for(j, room, home).is_some());
        match pass.and_then(|j| self.bot_hops(j, room, home, depart, SPEED)) {
            Some(hops) if !hops.is_empty() => self.bot_sets_off(k, BotErrand::Home, home, hops),
            _ => {
                let b = &mut self.s.town_bots[k];
                b.trip = None;
                b.room = home;
            }
        }
    }

    /// Standing at its own door with nothing to do.
    fn bot_idle(&mut self, k: usize) -> bool {
        let now = self.s.clock.now;
        let b = &self.s.town_bots[k];
        let (home, room) = (b.home, b.room);
        if let Some(meal) = b.plate.filter(|m| now >= m.took + STALE) {
            self.bot_tips_out(k, meal);
            return true;
        }
        if now < b.rested {
            return false;
        }
        let Some((to, hops)) = self.bot_call(k, room) else { return false };
        if self.s.town_bots[k].plate.is_none() {
            let d = &self.s.data;
            let town = d.district(home);
            let Some(pot) = self
                .open_pots()
                .into_iter()
                .filter(|p| d.district(p.room) == town)
                .min_by_key(|p| (p.room != room, p.serial))
            else {
                return false;
            };
            if pot.room != room {
                let Some(way) = self.bot_hops(pot.cook, room, pot.room, now + HAND, SPEED) else { return false };
                self.bot_sets_off(k, BotErrand::Fetch { pot: pot.serial }, pot.room, way);
                return true;
            }
            if !self.bot_takes(k, pot.serial, to) {
                return false;
            }
        }
        let dest = self.get(to).room;
        self.bot_sets_off(k, BotErrand::Deliver { to }, dest, hops);
        true
    }

    /// The bot lifts one real serving off a pot, for someone in particular.
    fn bot_takes(&mut self, k: usize, pot: u32, to: Id) -> bool {
        let now = self.s.clock.now;
        let free = self
            .s
            .kitchen
            .pot(pot)
            .is_some_and(|p| p.done.is_none() && p.ready <= now && self.bowl_free_for(p, Id::MAX));
        if !free {
            return false;
        }
        let Some(p) = self.take_for_another(pot) else { return false };
        let d = &self.s.data;
        let (dish, unit) = (dish_name(d, p.dish), crate::carried::unit_of(d, p.dish));
        let cook = self.name(p.cook);
        let whom = self.name(to);
        let place = d.rooms[self.get(to).room].spoken();
        let why = if self.get(to).act == Work {
            format!("still at work at {place} and not eaten")
        } else {
            format!("at {place} and gone hungry")
        };
        let detail = format!(
            "{} set off with a {unit} of {}’s {dish} for {whom}, {why}.",
            self.bot_title(k),
            first(&cook)
        );
        let event = self.log(
            p.cook,
            "street",
            "bot round",
            Some(to),
            detail,
            Payload::Item { item: p.dish, container: None, quantity: 1, used: false },
            vec![p.event],
        );
        let b = &mut self.s.town_bots[k];
        b.plate = Some(RoverMeal { pot: p.serial, counter: p.counter, cook: p.cook, dish: p.dish, took: now, spilt: 0, event });
        b.rescue = None;
        true
    }

    fn bot_arrives(&mut self, k: usize) {
        let Some(trip) = self.s.town_bots[k].trip.take() else { return };
        self.s.town_bots[k].room = trip.to;
        match trip.errand {
            BotErrand::Home => self.s.town_bots[k].rested = self.s.clock.now + REST,
            BotErrand::Load { .. } | BotErrand::Stock { .. } | BotErrand::Go => {}
            BotErrand::Fetch { pot } => {
                if let Some((to, hops)) = self.bot_call(k, trip.to)
                    && self.bot_takes(k, pot, to)
                {
                    let dest = self.get(to).room;
                    self.bot_sets_off(k, BotErrand::Deliver { to }, dest, hops);
                } else {
                    self.bot_goes_home(k);
                }
            }
            BotErrand::Deliver { to } => {
                let here = trip.to;
                let there = self.get(to).room == here && self.get(to).act != Travel;
                if !(there && self.bot_offers(k, to, true)) {
                    // It was sent to a place, and it is literal about that:
                    // whoever is here and hungry will do.
                    let mut others: Vec<Id> = self
                        .active_residents()
                        .map(|p| p.id)
                        .filter(|&j| {
                            let a = self.get(j);
                            j != to && a.room == here && !matches!(a.act, Sleep | Travel) && a.hunger >= 120
                        })
                        .collect();
                    others.sort_by_key(|&j| (std::cmp::Reverse(self.get(j).hunger), j));
                    let _ = others.into_iter().any(|j| self.bot_offers(k, j, false));
                }
                self.bot_goes_home(k);
            }
        }
    }

    /// The bot stops in front of someone with its lid up. They eat, keep
    /// the plate for later, or wave it on.
    fn bot_offers(&mut self, k: usize, to: Id, meant: bool) -> bool {
        let Some(meal) = self.s.town_bots[k].plate else { return false };
        if self.active_resident(to).is_none_or(|p| p.machine.is_some() || p.born_at.is_some())
            || matches!(self.get(to).act, Sleep)
        {
            return false;
        }
        let now = self.s.clock.now;
        let d = &self.s.data;
        let a = self.get(to);
        let hunger = a.hunger;
        let has_room = a.inventory[meal.dish].count < d.items[meal.dish].stack;
        let busy = !self.can_interrupt_routine(to);
        if !has_room || hunger < 120 {
            return false;
        }
        let eats = !busy;
        let bot = self.s.town_bots[k].name.clone();
        let name = self.name(to);
        let dish = dish_name(d, meal.dish);
        let unit = crate::carried::unit_of(d, meal.dish);
        let place = d.rooms[a.room].spoken();
        let cook_name = self.name(meal.cook);
        let cook = first(&cook_name).to_string();
        let cold = now >= meal.took + COLD;
        let rescue = self.s.town_bots[k].rescue;
        let shunted = self.s.event(meal.event).is_some_and(|e| e.kind == "shunted the bot");
        let known = self.s.town_bots[k].friends.iter().find(|f| f.who == to).map_or(0, |f| f.fed);
        let roll = |n: usize| (draw(self.s.seed, to * 313 + k, now) % n as u64) as usize;
        let text = if !eats {
            format!("Not now, {bot}. Leave it there by me. I’ll have it when I’m done.")
        } else if !meant {
            [
                format!("That wasn’t meant for me, was it, {bot}? Well. They’re not here, and I am."),
                format!("Looking for somebody, {bot}? I’ll take it off your hands."),
            ][roll(2)]
            .clone()
        } else if shunted {
            if cold {
                format!("Cold right through. Good thing that little bot came along, {bot}. I’m starving.")
            } else {
                format!("Took two of you to get my {dish} here, {bot}? It’s still hot!")
            }
        } else if meal.cook == to {
            format!("My own {dish}, {bot}? You’ve brought me my own cooking. Go on, then.")
        } else if let Some(r) = rescue.filter(|r| r.waited >= 10) {
            let by = self.name(r.by);
            let by = first(&by);
            if cold {
                format!("Stone cold. Stuck again, were you, {bot}? {by} told me. I’ll eat it anyway.")
            } else {
                format!("{by} had to push you, I hear. It’s still warm, {bot}. Just.")
            }
        } else if cold {
            format!("You took your time, {bot}. {cook}’s {dish}, and not a bit of heat left in it.")
        } else if known >= 2 {
            [
                format!("There you are, {bot}. I’d started listening for your wheels."),
                format!("{bot}! Right on time. What has {cook} sent me today?"),
            ][roll(2)]
            .clone()
        } else if hunger >= 330 {
            format!("Oh, {bot}, you good little box. I hadn’t stopped since morning.")
        } else {
            [
                format!("Is that for me, {bot}? {cook}’s {dish}. Thank you."),
                format!("{bot}! I’d lost track of the time. Tell {cook} thank you."),
                format!("Well, look who made it all the way here. Thank you, {bot}."),
            ][roll(3)]
            .clone()
        };
        let mut detail = format!(
            "{} brought {name} a {unit} of {cook}’s {dish} at {place}",
            self.bot_title(k)
        );
        let who = first(&name);
        detail.push_str(&match (eats, meant, cold) {
            (false, ..) => format!(". {who} kept it for later."),
            (_, false, _) => ". It had been sent to someone else, who was not there.".to_string(),
            (_, _, true) => format!(". {who} had gone without, and it was cold by the time it got there."),
            _ => format!(". {who} had gone without a meal."),
        });
        if let Some(r) = rescue {
            let by = self.name(r.by);
            detail.push_str(&format!(
                " On the way it had sat stuck for {} minutes until {} pushed it free.",
                r.waited,
                first(&by)
            ));
        }
        if shunted {
            detail.push_str(" The visiting delivery bot had got it moving again on the way.");
        }
        let mut parents = vec![meal.event];
        parents.extend(rescue.map(|r| r.event));
        // A plate that simply arrived is the bot's ordinary round. One that
        // came late, cold, or to the wrong person is worth telling.
        let told = rescue.is_some() || shunted || cold || !meant;
        let event = self.log(
            to,
            if told { "kitchen" } else { "street" },
            if told { "bot brought a bowl" } else { "bot round" },
            Some(meal.cook).filter(|&c| c != to),
            detail,
            Payload::Item { item: meal.dish, container: None, quantity: 1, used: eats },
            parents,
        );
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who: to, text }];
        }
        self.plate_lands(&meal, to, eats);
        let a = self.edit(to);
        a.emotion = (a.emotion + if eats { 20 } else { 8 }).min(1000);
        self.s.stats.changes += 1;
        self.remember(to, event, format!("{bot} the delivery bot brought me a {unit} of {cook}’s {dish}."));
        let b = &mut self.s.town_bots[k];
        b.plate = None;
        b.rescue = None;
        b.runs += 1;
        let f = b.friend(to);
        f.fed += 1;
        if f.fed == 3 {
            self.bot_trimmed(k, to, event, false);
        }
        true
    }

    /// Nobody wanted it and it has gone cold.
    fn bot_tips_out(&mut self, k: usize, meal: RoverMeal) {
        let d = &self.s.data;
        let dish = dish_name(d, meal.dish);
        let unit = crate::carried::unit_of(d, meal.dish);
        let detail = format!(
            "{} came home with a {unit} of {dish} nobody had wanted. It had gone cold and was tipped out.",
            self.bot_title(k)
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
        let b = &mut self.s.town_bots[k];
        b.plate = None;
        b.rescue = None;
    }

    /// Someone really close enough to see or hear a stuck bot, who walks over.
    fn bot_helper(&self, k: usize) -> Option<Id> {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let bot = &self.s.town_bots[k];
        let trip = bot.trip.as_ref()?;
        let at = town_bot_pose(d, bot, now as f64).xyz;
        let door = trip.snag.filter(|s| s.cause == Snagged::Step).map(|_| trip.to);
        self.bot_passerby(at, door, k)
    }

    /// Someone near `at` who is free to walk over to a bot in trouble.
    pub(super) fn bot_passerby(&self, at: Waypoint, door: Option<Id>, k: usize) -> Option<Id> {
        let now = self.s.clock.now;
        let d = &self.s.data;
        self.active_residents()
            .map(|p| p.id)
            .filter(|&j| {
                let a = self.get(j);
                let out = a.act == Travel || d.rooms[a.room].outdoor || Some(a.room) == door;
                // Only someone free to: on foot, or at something they can
                // put down, and not in the middle of talking to anybody.
                out && matches!(a.act, Travel | Rest | Personal | Work | Wait)
                    && (a.act == Travel || a.end > now + PUSH)
                    && a.partner.is_none()
                    && self.shared_ride(j).is_none()
                    && d.people[j].born_at.is_none()
                    && draw(self.s.seed, 7800 + k * 131 + j, now) % 100 < if a.act == Travel { 45 } else { 18 }
            })
            .filter_map(|j| {
                let p = self.position(j).xyz;
                let gap = (p[0] - at[0]).hypot(p[1] - at[1]);
                (gap < EARSHOT && (p[2] - at[2]).abs() < 3.).then_some((gap, j))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, j)| j)
    }

    /// Someone has seen the stuck bot and is walking over. What they do and
    /// say is settled here; the bot is on its way again `PUSH` minutes on.
    pub(super) fn bot_found(&mut self, k: usize, who: Id) {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let bot = &self.s.town_bots[k];
        let Some(trip) = &bot.trip else { return };
        let Some(snag) = trip.snag else { return };
        let waited = now - snag.at;
        let name = self.name(who);
        let b = bot.name.clone();
        let hop = trip.hop_at(snag.at);
        let place = hop.map_or_else(|| d.rooms[trip.to].spoken(), |h| d.rooms[h.to].spoken());
        let pushed = bot.friends.iter().find(|f| f.who == who).map_or(0, |f| f.pushed);
        let person = &d.people[who];
        let (how, did) = snag_words(snag.cause, &place, person);
        let roll = |n: usize| (draw(self.s.seed, who * 317 + k, now) % n as u64) as usize;
        let text = if person.machine.is_some() {
            format!("Up you come, small cousin. That way, {b}.")
        } else if snag.cause == Snagged::Tipped {
            match bot.struck {
                Some(Struck::Visitor) if person.is_child() => format!("The other bot knocked {b} over! I saw it!"),
                Some(Struck::Visitor) => format!("That visiting bot did this, didn’t it, {b}? Up you come."),
                Some(Struck::Vehicle) => format!("You don’t argue with a truck, {b}. Up you come. Nothing broken."),
                None => format!("Who put you on your side, {b}? Up you come."),
            }
        } else if person.is_child() {
            [format!("{b}’s stuck! {b}’s stuck! I’ve got it!"), format!("Go on, {b}! Go! Go!")][roll(2)].clone()
        } else if pushed >= 2 {
            [
                format!("{b}. Again. One day I’ll leave you here, I swear."),
                format!("Third time this month, {b}. You know the way by now."),
                format!("Come on, you daft box. Same place as last time."),
            ][roll(3)]
            .clone()
        } else if waited >= 60 {
            format!("How long have you been sat here, {b}? Nobody thought to give you a shove?")
        } else {
            match snag.cause {
                Snagged::Step => format!("It’s a step, {b}. You have to go round a step."),
                Snagged::Mud => format!("Oh, {b}. Look at the state of you. Hold still."),
                Snagged::Slope => format!("Too steep for you, {b}? Come on. I’ve got you."),
                Snagged::Rut => format!("Round and round, {b}. There. Off you go."),
                Snagged::Lost => format!("Lost, are you, {b}? It’s that way. That way."),
                Snagged::Tipped => format!("Up you come, {b}."),
            }
        };
        let blame = match bot.struck.filter(|_| snag.cause == Snagged::Tipped) {
            Some(Struck::Visitor) => " The visiting delivery bot had run into it.",
            Some(Struck::Vehicle) => " It had been in the way of something a good deal bigger.",
            None => "",
        };
        let cargo = bot.plate.map(|m| {
            let cook = self.name(m.cook);
            format!(" {}’s {} was going cold under its lid.", first(&cook), dish_name(d, m.dish))
        });
        let after = if waited >= 3 { format!(" It had been there {waited} minutes.") } else { String::new() };
        let detail = format!(
            "{name} found {} {how}, and {did}.{blame}{after}{}",
            self.bot_title(k),
            cargo.unwrap_or_default()
        );
        let parents: Vec<u64> = bot.plate.map(|m| m.event).into_iter().collect();
        let event = self.log(who, "street", "pushed the bot free", None, detail, Payload::Bot, parents);
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who, text }];
        }
        let a = self.edit(who);
        a.emotion = (a.emotion + 8).min(1000);
        self.remember(who, event, format!("I found {b} the delivery bot stuck and got it going again."));
        let bot = &mut self.s.town_bots[k];
        if let Some(s) = bot.trip.as_mut().and_then(|t| t.snag.as_mut()) {
            s.helper = Some((who, now));
        }
        if bot.plate.is_some() {
            bot.rescue = Some(Rescue { by: who, waited, event });
        }
        let f = bot.friend(who);
        f.pushed += 1;
        if f.pushed == 2 {
            self.bot_trimmed(k, who, event, true);
        }
    }

    /// The visitor's own bot drove up against a stuck one and knocked it
    /// loose. Nobody had come yet; nobody needs to now.
    pub fn town_bot_shunt(&mut self, k: usize) -> bool {
        let now = self.s.clock.now;
        let Some(bot) = self.s.town_bots.get(k) else { return false };
        let Some(trip) = &bot.trip else { return false };
        let Some(snag) = trip.stuck(now).filter(|s| s.helper.is_none()) else { return false };
        let waited = now - snag.at;
        if let (BotErrand::Deliver { to }, Some(meal)) = (trip.errand, bot.plate) {
            let d = &self.s.data;
            let cook = self.name(meal.cook);
            let action = match (snag.cause, bot.struck) {
                (Snagged::Tipped, Some(Struck::Visitor)) => "set the bot it had knocked over back on its wheels",
                (Snagged::Tipped, _) => "pushed it back onto its wheels",
                _ => "pushed it free",
            };
            let detail = format!(
                "{} was stuck for {waited} minutes. The visiting delivery bot {action}. {}’s {} went on to {}.",
                self.bot_title(k),
                first(&cook),
                dish_name(d, meal.dish),
                self.name(to)
            );
            let event = self.log(to, "street", "shunted the bot", Some(meal.cook).filter(|&c| c != to), detail, Payload::Bot, vec![meal.event]);
            // Carry this link forward with this very plate, even if it goes to a different diner.
            if let Some(plate) = &mut self.s.town_bots[k].plate {
                plate.event = event;
            }
        }
        let bot = &mut self.s.town_bots[k];
        if let Some(s) = bot.trip.as_mut().and_then(|t| t.snag.as_mut()) {
            s.freed = Some(now);
        }
        bot.struck = None;
        bot.shunts += 1;
        true
    }

    /// Something ran into a bot on its way, hard enough to put it on its
    /// side. It lies where it fell until someone close by sets it up
    /// again, exactly as for any other trouble it gets into. Whoever draws
    /// the island calls this when it really happens there.
    pub fn town_bot_upset(&mut self, k: usize, by: Struck) -> bool {
        let now = self.s.clock.now;
        let Some(bot) = self.s.town_bots.get(k) else { return false };
        let Some(trip) = &bot.trip else { return false };
        let rolling = trip.hops.first().is_some_and(|h| now >= h.start) && trip.arrives().is_some_and(|t| now < t);
        // A trip keeps one piece of trouble: one it has not met yet gives
        // way to this, one it has already had does not.
        if !rolling || trip.snag.is_some_and(|s| s.at <= now) {
            return false;
        }
        if let (BotErrand::Deliver { to }, Some(meal)) = (trip.errand, bot.plate) {
            let d = &self.s.data;
            let cook = self.name(meal.cook);
            let what = match by {
                Struck::Visitor => "The visiting delivery bot ran into",
                Struck::Vehicle => "A truck caught",
            };
            let detail = format!(
                "{what} {} and left it on its side, with {}’s {} for {} still under its lid.",
                self.bot_title(k),
                first(&cook),
                dish_name(d, meal.dish),
                self.name(to)
            );
            let event = self.log(to, "street", "knocked the bot over", Some(meal.cook).filter(|&c| c != to), detail, Payload::Bot, vec![meal.event]);
            // Carry this link forward with this very plate, even if it goes to a different diner.
            if let Some(plate) = &mut self.s.town_bots[k].plate {
                plate.event = event;
            }
        }
        let bot = &mut self.s.town_bots[k];
        if let Some(t) = bot.trip.as_mut() {
            t.snag = Some(Snag { at: now, cause: Snagged::Tipped, helper: None, freed: None });
        }
        bot.struck = Some(by);
        true
    }

    /// A bot ran into someone in the street. They say what they think of
    /// it, and the second time it happens to the same person they tie a
    /// bell on it.
    pub fn town_bot_bump(&mut self, k: usize, who: Id, hard: bool) -> bool {
        let now = self.s.clock.now;
        let Some(bot) = self.s.town_bots.get(k) else { return false };
        if self.active_resident(who).is_none_or(|p| p.born_at.is_some())
            || matches!(self.get(who).act, Sleep)
            || (!hard && bot.bumped > 0 && now < bot.bumped + 2)
        {
            return false;
        }
        let d = &self.s.data;
        let person = &d.people[who];
        let b = bot.name.clone();
        let name = self.name(who);
        let place = d.rooms[self.get(who).room].spoken();
        let friend = bot.friends.iter().find(|f| f.who == who).copied();
        let (before, fed) = friend.map_or((0, 0), |f| (f.bumped, f.fed));
        let belled = bot.trims.iter().any(|t| t.kind == Trim::Bell);
        let roll = |n: usize| (draw(self.s.seed, who * 331 + k, now) % n as u64) as usize;
        let text = if person.machine.is_some() {
            format!("Mind yourself, {b}. I am not a doorstep.")
        } else if person.is_child() {
            [format!("{b} got me! {b} got me!"), format!("Hey! {b}! That’s my foot!")][roll(2)].clone()
        } else if hard {
            [
                format!("Ow! {b}! Right behind the knees."),
                format!("{b}! You great daft box. Help me up, somebody."),
            ][roll(2)]
            .clone()
        } else if belled {
            format!("You’ve a bell on, {b}, and I still didn’t hear you. That one’s mine.")
        } else if before >= 1 {
            format!("Twice now, {b}. Right. You’re getting a bell.")
        } else if fed >= 2 {
            format!("Steady, {b}. I’m fond of you, but those are my shins.")
        } else {
            [
                format!("Oi! Mind my shins, {b}."),
                format!("Look where you’re going, {b}."),
                format!("Was I in your way, {b}? I was standing still."),
            ][roll(3)]
            .clone()
        };
        let how = if person.machine.is_some() {
            "and stopped dead"
        } else if hard {
            "and knocked them off their feet"
        } else {
            "from behind"
        };
        let detail = format!("{} ran into {name} at {place} {how}.", self.bot_title(k));
        let parents: Vec<u64> = bot.plate.map(|m| m.event).into_iter().collect();
        let can_bell = person_can_bell(person);
        let event = self.log(who, "street", "town bot bumped", None, detail, Payload::Bot, parents);
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who, text }];
        }
        let a = self.edit(who);
        a.emotion = (a.emotion - if hard { 15 } else { 4 }).max(-1000);
        if hard {
            self.remember(who, event, format!("{b} the delivery bot knocked me clean off my feet."));
        }
        let bot = &mut self.s.town_bots[k];
        bot.bumped = now;
        let f = bot.friend(who);
        f.bumped += 1;
        let again = f.bumped == 2;
        if again && !belled && can_bell && !bot.trims.iter().any(|t| t.by == who) {
            let detail = format!(
                "{name} tied a bell to {b}’s handle, having been run into by it twice, “so the next one hears it coming”."
            );
            let tied = self.log(who, "street", "decorated the bot", None, detail, Payload::Bot, vec![event]);
            self.remember(who, tied, format!("I tied a bell to {b}’s handle."));
            self.s.town_bots[k].trims.push(BotTrim { kind: Trim::Bell, by: who, at: now });
        }
        true
    }

    /// Someone who has to do with the bot leaves something on it.
    fn bot_trimmed(&mut self, k: usize, by: Id, because: u64, rescuer: bool) {
        let now = self.s.clock.now;
        let bot = &self.s.town_bots[k];
        let person = &self.s.data.people[by];
        let worn = bot.trims.iter().filter(|t| t.kind != Trim::Bell).count();
        if worn >= TRIMS || person.machine.is_some() || bot.trims.iter().any(|t| t.by == by) {
            return;
        }
        let kind = [Trim::Ribbon, Trim::Star, Trim::Sprig, Trim::Cap, Trim::Pennant][worn];
        let b = &bot.name;
        let did = match kind {
            Trim::Ribbon => format!("tied a red ribbon round {b}’s handle"),
            Trim::Star => format!("stuck a paper star on {b}’s lid"),
            Trim::Sprig => format!("tucked a sprig of lupin under {b}’s lid strap"),
            Trim::Cap => format!("pulled an old knitted cap down over {b}’s lamp"),
            Trim::Pennant => format!("fixed a little pennant on a wire to {b}’s back"),
            Trim::Bell => format!("tied a bell to {b}’s handle"),
            Trim::Hat => format!("left a straw hat on {b}"),
        };
        let why = if rescuer {
            format!("having pushed it out of trouble twice now, “so the next one knows it’s somebody’s”")
        } else {
            format!("after the third plate it had brought out")
        };
        let name = self.name(by);
        let detail = format!("{name} {did}, {why}.");
        let event = self.log(by, "street", "decorated the bot", None, detail, Payload::Bot, vec![because]);
        self.remember(by, event, format!("I {did}."));
        self.s.town_bots[k].trims.push(BotTrim { kind, by, at: now });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bots really work: plates off real pots reach hungry people, the
    /// island gets the better of a bot, and someone close by frees it.
    #[test]
    fn bots_carry_plates_get_stuck_and_are_pushed_free() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let (mut rolled, mut far) = (false, 0f64);
        for minute in 1..=6 * 1440 {
            sim.advance(minute);
            sim.s.validate_town_bots().unwrap();
            for b in sim.town_bots() {
                let pose = town_bot_pose(&sim.s.data, b, minute as f64);
                assert!(pose.xyz.iter().all(|v| v.is_finite()));
                // Where to look, for whoever wants a picture of a rescue.
                if minute < 2000 && pose.helper.is_some_and(|(_, since)| since + 1 == minute) {
                    println!("rescue at minute {minute}: {} at {:?} ({:?})", b.name, pose.xyz, pose.stuck);
                }
                rolled |= pose.rolling;
                let home = berth(&sim.s.data, b.home).0;
                far = far.max((pose.xyz[0] - home[0]).hypot(pose.xyz[1] - home[1]));
            }
        }
        let bots = sim.town_bots();
        assert!(!bots.is_empty(), "no kitchen ever had a pot on");
        let runs: u32 = bots.iter().map(|b| b.runs).sum();
        let snags: u32 = bots.iter().map(|b| b.snags).sum();
        println!(
            "{} bots, {runs} plates, {snags} rescues, furthest {far:.0} m: {:?}",
            bots.len(),
            bots.iter().map(|b| (&b.name, b.runs, b.snags, b.trims.len())).collect::<Vec<_>>()
        );
        for e in sim.s.events.iter().filter(|e| e.kind.contains("bot") && e.system != "kitchen" || e.kind == "bot brought a bowl") {
            println!("{} {}", e.time, e.detail);
        }
        assert!(rolled && far > 20., "no bot ever left its door");
        assert!(runs >= 3, "only {runs} plates in six days");
        assert!(snags >= 1, "the island never got the better of a bot");
    }

    /// The visitor's bot can knock a stuck one loose before anyone comes.
    #[test]
    fn the_visitors_bot_can_shunt_a_stuck_one_loose() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        for minute in 1..=3 * 1440 {
            sim.advance(minute);
            let stuck = sim
                .town_bots()
                .iter()
                .position(|b| b.trip.as_ref().is_some_and(|t| t.stuck(minute).is_some_and(|s| s.helper.is_none())));
            let Some(k) = stuck else { continue };
            assert!(!sim.town_bot_shunt(k + 9));
            assert!(sim.town_bot_shunt(k));
            assert!(!sim.town_bot_shunt(k));
            let bot = &sim.town_bots()[k];
            assert_eq!((bot.shunts, bot.snags), (1, 0));
            let trip = bot.trip.as_ref().unwrap();
            assert!(trip.stuck(minute).is_none() && trip.arrives().is_some());
            sim.s.validate_town_bots().unwrap();
            return;
        }
        panic!("no bot stuck alone in three days");
    }

    #[test]
    fn righting_a_bot_follows_the_plate_to_the_diner() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        for minute in 1..=3 * 1440 {
            sim.advance(minute);
            let Some(k) = sim.town_bots().iter().position(|b| {
                b.plate.is_some() && town_bot_pose(&sim.s.data, b, minute as f64).rolling
                    && matches!(b.trip.as_ref().map(|t| t.errand), Some(BotErrand::Deliver { .. }))
            }) else { continue };
            if !sim.town_bot_upset(k, Struck::Visitor) {
                continue;
            }
            let fall = sim.town_bots()[k].plate.unwrap().event;
            assert!(sim.town_bot_shunt(k));
            let bot = &sim.town_bots()[k];
            assert_eq!(bot.struck, None);
            let push = bot.plate.unwrap().event;
            assert!(sim.s.event(push).unwrap().parents.contains(&fall));
            let arrival = bot.trip.as_ref().unwrap().arrives().unwrap();
            sim.advance(arrival);
            if let Some(e) = sim.s.events.iter().find(|e| e.kind == "bot brought a bowl" && e.parents.contains(&push)) {
                println!("{} {} {:?}", e.time, e.detail, e.said.first().map(|l| &l.text));
                assert!(e.detail.contains("visiting delivery bot"));
                return;
            }
            // The first clear run in this seed reaches a hungry diner.
            break;
        }
        panic!("did not see the rescued plate arrive");
    }

    /// Something that knocks a rolling bot over leaves it lying until
    /// someone sets it up, and a bot that keeps running into the same
    /// person is given a bell.
    #[test]
    fn a_bot_knocked_over_lies_there_until_someone_rights_it() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let mut upset = None;
        for minute in 1..=6 * 1440 {
            sim.advance(minute);
            sim.s.validate_town_bots().unwrap();
            let Some((k, at)) = upset else {
                let rolling = sim.town_bots().iter().position(|b| {
                    b.trip.as_ref().is_some_and(|t| t.snag.is_none())
                        && town_bot_pose(&sim.s.data, b, minute as f64).rolling
                });
                let Some(k) = rolling else { continue };
                assert!(!sim.town_bot_upset(k + 9, Struck::Visitor));
                assert!(sim.town_bot_upset(k, Struck::Visitor));
                assert!(!sim.town_bot_upset(k, Struck::Vehicle), "it is already down");
                let pose = town_bot_pose(&sim.s.data, &sim.town_bots()[k], minute as f64);
                assert_eq!((pose.stuck, pose.rolling), (Some(Snagged::Tipped), false));
                upset = Some((k, pose.xyz));
                continue;
            };
            let bot = &sim.town_bots()[k];
            if bot.snags == 0 {
                // It has not moved from where it fell.
                let pose = town_bot_pose(&sim.s.data, bot, minute as f64);
                assert_eq!(pose.xyz, at);
                continue;
            }
            assert_eq!(bot.struck, None);
            let found = sim.s.events.iter().rev().find(|e| e.kind == "pushed the bot free").unwrap();
            println!("{} {} {:?}", found.time, found.detail, found.said.first().map(|l| &l.text));
            assert!(found.detail.contains("on its side") && found.detail.contains("visiting delivery bot"));
            // The same person run into twice ties a bell on it.
            let who = found.actor;
            let trims = bot.trims.len();
            assert!(sim.town_bot_bump(k, who, false));
            assert!(!sim.town_bot_bump(k, who, false), "one grumble, not one a frame");
            assert!(sim.town_bot_bump(k, who, true));
            let bot = &sim.town_bots()[k];
            let adult = person_can_bell(&sim.s.data.people[who]);
            assert_eq!(bot.trims.iter().any(|t| t.kind == Trim::Bell), adult);
            assert_eq!(bot.trims.len(), trims + usize::from(adult));
            let said = sim.s.events.iter().rev().find(|e| e.kind == "town bot bumped").unwrap();
            println!("{} {:?}", said.detail, said.said.first().map(|l| &l.text));
            sim.s.validate_town_bots().unwrap();
            return;
        }
        panic!("no bot was knocked over and set up again in six days");
    }

    /// A stuck bot stays exactly where it stuck until it is freed, then
    /// takes up the rest of its way.
    #[test]
    fn a_stuck_bot_waits_where_it_stuck() {
        let trip = Trip {
            errand: BotErrand::Home,
            to: 0,
            depart: 10,
            hops: vec![Hop { from: 0, to: 1, t0: 0., t1: 1., start: 10, end: 20 }],
            snag: Some(Snag { at: 14, cause: Snagged::Rut, helper: None, freed: None }),
        };
        assert_eq!(trip.clock(12.5), 12.5);
        assert_eq!(trip.clock(300.), 14.);
        assert_eq!(trip.arrives(), None);
        let mut freed = trip.clone();
        freed.snag.as_mut().unwrap().freed = Some(50);
        assert_eq!(freed.clock(49.), 14.);
        assert_eq!(freed.clock(53.), 17.);
        assert_eq!(freed.arrives(), Some(56));
    }
}
