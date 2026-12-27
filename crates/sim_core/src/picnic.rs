//! A blanket on the grass, and the wind's opinion of it.
//!
//! On a fair day somebody with food in the house and no shift to stand
//! takes a blanket and a basket out to the place their settlement goes to
//! for air: the strand or the meadow, whichever lies better out of the
//! wind that day. People of the house come too, and friends who see them
//! there. They eat what was really in the larder.
//!
//! The blanket has four corners and the island has wind. A corner stays
//! down while what is on it weighs more than the air under it can lift:
//! the cloth alone goes in a breeze, a flask in a stiff one, a basket once
//! it has been eaten light, a stone or a sitter never. So the corners are
//! held by whatever the party has, and the party has less than four of
//! most things. Whoever gets up to see to a corner has stopped sitting on
//! their own. Nothing here decides that a corner should escape; it is
//! weights against a gust, a minute at a time.
//!
//! Stones fetched to a blanket are left where it lay, in a square. The
//! next party there finds them to hand.
//!
//! What must stay true:
//! - Every meal eaten came out of the host's own larder, and what was not
//!   eaten goes home in somebody's bag.
//! - Everyone on the blanket walked there and is there.
//! - The picture (`sim_preview::picnic`) lifts the corners the island says
//!   lifted, when it says; it decides nothing.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "picnic";
pub const KIND: &str = "picnic";
/// The provider name of going out to one.
pub(crate) const OFFER: &str = "picnic";
/// How many the island keeps.
const KEPT: usize = 24;
const KEPT_FLAPS: usize = 64;
/// The mast reading, km/h, above which nobody takes a blanket out.
const TOO_WINDY: u64 = 40;
/// The coldest anybody sits on the ground for pleasure.
const TOO_COLD: i32 = 8;
/// Days before the same host thinks of it again.
const AGAIN: Minute = 3 * 1440;
/// How long after the blanket is down a friend may still set out for it.
const WELCOME: Minute = 30;
/// The most on one blanket.
pub const ROOM: usize = 5;
/// Meals the host packs, at most.
const PACKED: usize = 4;
/// The blanket: metres along the wind and across it.
pub const LONG: f32 = 2.6;
pub const WIDE: f32 = 2.2;
/// Down among the grass it blows this much of what the mast reads.
const LOW: f32 = 0.58;
const G: f32 = 9.81;
/// Newtons a corner of cloth takes from air at one metre a second.
const SAIL: f32 = 0.19;
/// How much of the wind the two lee corners get while the windward edge
/// lies flat, and once it has lifted.
const LEE: f32 = 0.5;
const LEE_OPEN: f32 = 0.85;

/// What is on a corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hold {
    Bare,
    Flask,
    Basket,
    Stone,
}

/// Kilograms the wind has to lift at a corner.
pub fn weight(hold: Hold, meals: usize) -> f32 {
    match hold {
        Hold::Bare => 0.25,
        Hold::Flask => 1.1,
        Hold::Basket => 1.8 + 0.45 * meals as f32,
        Hold::Stone => 6.,
    }
}

/// Whether a gust of `speed` metres a second, of which this corner gets
/// `share`, lifts `kg`.
pub fn lifts(speed: f32, share: f32, kg: f32) -> bool {
    SAIL * speed * speed * share > kg * G
}

/// The gust that just lifts `kg` off a windward corner.
pub fn lifting_gust(kg: f32) -> f32 {
    (kg * G / SAIL).sqrt()
}

/// Whether corner `c` is one of the two the wind reaches first. Corners
/// go round from the windward left: 0 and 1 to windward, 2 and 3 in the lee.
pub fn windward(c: usize) -> bool {
    c < 2
}

/// How somebody saw to a corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fix {
    /// Shuffled over and sat on it.
    Sat,
    /// Got up for a stone, back at this minute.
    Stone(Minute),
    /// Came back from their own errand and sat down on it again.
    Back,
}

/// One corner the wind got under.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flap {
    pub serial: u32,
    pub picnic: u32,
    pub corner: u8,
    /// The minute, and the second of it the gust came.
    pub at: Minute,
    pub second: f32,
    /// Metres a second in the grass.
    pub gust: f32,
    /// What had been on it; a flask goes over.
    pub was: Hold,
    /// Whoever had been sitting on it and had got up.
    #[serde(default)]
    pub left_by: Option<Id>,
    /// Whoever the fold came down on.
    #[serde(default)]
    pub over: Vec<Id>,
    /// Who saw to it and how.
    #[serde(default)]
    pub by: Option<(Id, Fix)>,
    /// The minute it lay flat again.
    #[serde(default)]
    pub down: Option<Minute>,
    #[serde(default)]
    pub event: Option<u64>,
}

/// Somebody on the blanket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sitter {
    pub who: Id,
    pub came: Minute,
    /// The corner they are sitting on; `None` is the middle.
    #[serde(default)]
    pub on: Option<u8>,
    /// Up and away for a stone: from, until, and the corner it is for.
    #[serde(default)]
    pub away: Option<(Minute, Minute, u8)>,
    /// What they have eaten, and when.
    #[serde(default)]
    pub ate: Option<(Id, Minute)>,
    #[serde(default)]
    pub gone: Option<Minute>,
}

/// The blanket got clean away.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Adrift {
    pub at: Minute,
    pub second: f32,
    pub metres: f32,
    pub after: Id,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picnic {
    pub serial: u32,
    pub room: Id,
    pub host: Id,
    pub laid: Minute,
    /// The bearing the wind came from when it was laid, degrees; the
    /// blanket lies square to it.
    pub wind_from: f32,
    pub corners: [Hold; 4],
    /// The minute each corner went up, while it is up.
    #[serde(default)]
    pub up: [Option<Minute>; 4],
    /// The meals still in the basket.
    #[serde(default)]
    pub basket: Vec<Id>,
    #[serde(default)]
    pub packed_meals: u8,
    pub sitters: Vec<Sitter>,
    /// How many times a corner has gone.
    #[serde(default)]
    pub flaps: u32,
    /// Stones that were lying there from the last blanket.
    #[serde(default)]
    pub found: u8,
    #[serde(default)]
    pub adrift: Option<Adrift>,
    /// Said once: every corner had something on it that would stay.
    #[serde(default)]
    pub settled: Option<Minute>,
    #[serde(default)]
    pub packed: Option<Minute>,
    #[serde(default)]
    pub event: Option<u64>,
    /// Flap events written, so that not every corner is news.
    #[serde(default)]
    told: u8,
    #[serde(default)]
    pub tale: Vec<(u64, String)>,
}

impl Picnic {
    pub fn open(&self) -> bool {
        self.packed.is_none()
    }
    /// Who is on the blanket this minute, not off after a stone.
    pub fn seated(&self, now: Minute) -> impl Iterator<Item = &Sitter> {
        self.sitters.iter().filter(move |s| s.gone.is_none() && s.away.is_none_or(|(_, until, _)| until <= now))
    }
    /// Whether somebody's weight is on this corner.
    pub fn sat_on(&self, c: usize, now: Minute) -> Option<Id> {
        self.seated(now).find(|s| s.on == Some(c as u8)).map(|s| s.who)
    }
    pub fn stones(&self) -> usize {
        self.corners.iter().filter(|&&h| h == Hold::Stone).count()
    }
    /// The blanket's colours, by which of the island's it is.
    pub fn cloth(&self) -> usize {
        self.sitters.first().map_or(self.host, |s| s.who) % CLOTHS.len()
    }
}

pub const CLOTHS: [&str; 5] = ["red check", "blue wool", "mustard", "green tartan", "grey striped"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Picnics {
    #[serde(default)]
    pub all: Vec<Picnic>,
    #[serde(default)]
    pub flaps: Vec<Flap>,
    /// Stones left in a square where a blanket lay, by place.
    #[serde(default)]
    pub left: BTreeMap<Id, u8>,
    #[serde(default)]
    next: u32,
    #[serde(default)]
    next_flap: u32,
}

impl Picnics {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.left.is_empty() && self.next == 0
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn times(n: u32) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        3 => "three times".into(),
        4 => "four times".into(),
        5 => "five times".into(),
        6 => "six times".into(),
        7 => "seven times".into(),
        8 => "eight times".into(),
        9 => "nine times".into(),
        n => format!("{n} times"),
    }
}

const ROCKS: [&str; 4] = ["One stone", "Two stones", "Three stones", "Four stones"];

fn quarter(from_deg: f32) -> &'static str {
    ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"]
        [((from_deg.rem_euclid(360.) + 22.5) / 45.) as usize % 8]
}

fn which(c: usize) -> &'static str {
    ["windward corner", "other windward corner", "lee corner", "far lee corner"][c % 4]
}

impl Sim {
    pub fn picnics(&self) -> &[Picnic] {
        &self.s.picnics.all
    }
    pub fn picnic_flaps(&self) -> &[Flap] {
        &self.s.picnics.flaps
    }
    /// Stones lying in a square from blankets gone home, by place.
    pub fn picnic_stones(&self) -> &BTreeMap<Id, u8> {
        &self.s.picnics.left
    }

    /// Whether a resident has got to a blanket and is at it.
    pub fn picnicking(&self, j: Id) -> bool {
        let a = self.get(j);
        a.act == Personal && a.chore_run.is_some_and(|k| self.s.data.chores[k].kind == KIND)
    }

    /// Whether it is a day anybody would sit on the ground.
    pub fn picnic_weather(&self) -> bool {
        let w = self.weather();
        !w.precip && !w.fog && w.celsius >= TOO_COLD && w.wind_kmh <= TOO_WINDY && self.town_snow_cm() < 0.5
    }

    /// The air in the grass at a place: metres a second, steady.
    pub fn picnic_air(&self, room: Id) -> f32 {
        let r = &self.s.data.rooms[room];
        let now = self.s.clock.now;
        let bare = self.wind_exposure_from(r.x, r.y, self.wind_from_deg_at(now)).clamp(0.5, 1.15);
        self.weather().wind_kmh as f32 / 3.6 * LOW * bare as f32
    }

    /// This minute's gust there, and the second of the minute it comes.
    pub fn picnic_gust(&self, room: Id, now: Minute) -> (f32, f32) {
        let roll = draw(self.s.seed, 9300 + room, now);
        // Most minutes it only breathes; one in a few it leans.
        let frac = ((roll >> 20) % 100) as f32 / 100.;
        let lean = match roll % 100 {
            0..=54 => 0.8 + 0.3 * frac,
            55..=89 => 1.1 + 0.3 * frac,
            _ => 1.4 + 0.45 * frac,
        };
        (self.picnic_air(room) * lean, 4. + ((roll >> 32) % 44) as f32)
    }

    /// The better of the settlement's two places for a blanket today: the
    /// one lying more out of the wind, and one this resident can walk to.
    fn picnic_ground(&self, i: Id) -> Option<Id> {
        let d = &self.s.data;
        let a = self.get(i);
        let town = &d.index.towns[d.district(d.people[i].home)];
        let from = self.wind_from_deg_at(self.s.clock.now);
        [town.shore, town.trail]
            .into_iter()
            .filter(|&r| {
                let room = &d.rooms[r];
                room.outdoor && !room.private && room.restricted != Some(true) && d.route_for(i, a.room, r).is_some()
            })
            .min_by(|&x, &y| {
                let bare = |r: Id| self.wind_exposure_from(d.rooms[r].x, d.rooms[r].y, from);
                bare(x).total_cmp(&bare(y)).then(x.cmp(&y))
            })
    }

    /// The blanket that is down in a settlement.
    fn picnic_in(&self, district: Id) -> Option<usize> {
        let d = &self.s.data;
        self.s.picnics.all.iter().position(|p| p.open() && d.district(p.room) == district)
    }

    /// Meals in a home's larder still fit to eat, as many as there are.
    fn picnic_fare(&self, home: Id) -> Vec<Id> {
        let Some(l) = self.larder(home) else { return vec![] };
        let d = &self.s.data;
        (0..d.items.len())
            .filter(|&item| d.items[item].category == "meal")
            .flat_map(|item| std::iter::repeat_n(item, self.fresh_in(l, item)))
            .collect()
    }

    /// The picnic chore, where it is, and how much this resident wants to
    /// go: to lay one, or to walk out to one that is down.
    pub(crate) fn picnic_offer(&self, i: Id) -> Option<(Id, Id, i32)> {
        let d = &self.s.data;
        let k = d.chores.iter().position(|c| c.kind == KIND)?;
        if !self.picnic_weather() || self.snowed_in(i) {
            return None;
        }
        let c = &d.chores[k];
        let p = &d.people[i];
        let a = self.get(i);
        let now = self.s.clock.now;
        let minute = now % 1440;
        if p.machine.is_some()
            || p.age < 5
            || a.task.is_some()
            || a.hunger >= 430
            || a.fatigue > 850
            || minute < c.from
            || minute + c.minutes > c.until
            || self.on_shift(i)
            || !self.on_foot(i)
            || self.sun_altitude() < 6.
        {
            return None;
        }
        let child = self.is_child(i);
        if child && !self.free_day() && minute < crate::school::HOME_TIME {
            return None;
        }
        let local = d.district(a.room);
        if local != d.district(p.home) {
            return None;
        }
        if let Some(n) = self.picnic_in(local) {
            // One is down: go, if it is the house's or a friend is on it.
            let pic = &self.s.picnics.all[n];
            if now > pic.laid + WELCOME
                || pic.sitters.iter().filter(|s| s.gone.is_none()).count() >= ROOM
                || pic.sitters.iter().any(|s| s.who == i)
                || a.chores.get(&k).is_some_and(|&(_, last)| now < last + 720)
                || d.route_for(i, a.room, pic.room).is_none()
            {
                return None;
            }
            let house = d.people[pic.host].home == p.home;
            let liked = pic.sitters.iter().map(|s| self.regard(i, s.who)).max().unwrap_or(0);
            if pic.sitters.iter().any(|s| self.feuding(i, s.who)) {
                return None;
            }
            let whim = draw(self.s.seed, 9310 + i, now / 1440) % 100;
            let odds = if house { 100 } else if liked >= 30 { 70 } else if liked >= 12 { 40 } else { 0 };
            if whim >= odds {
                return None;
            }
            return Some((k, pic.room, 132 + liked.clamp(0, 30) / 2 + if house { 14 } else { 0 }));
        }
        // Nobody has one down. Lay one: someone grown, with dinner in the
        // house and somewhere to be when the day is like this.
        if child
            || p.age < 15
            || a.hunger < 60
            || a.chores.get(&k).is_some_and(|&(_, last)| now < last + AGAIN)
            || d.household_room(a.room) != p.home
        {
            return None;
        }
        let w = self.weather();
        let whim = draw(self.s.seed, 9320 + i, now / 1440) % 100;
        let odds = if self.free_day() { 30 } else { 12 } + if w.celsius >= 14 { 10 } else { 0 } + if w.wind_kmh <= 22 { 5 } else { 0 };
        // With nothing to put in the basket it is a flask and a sit down,
        // and fewer think that worth the walk.
        let fed = !self.picnic_fare(p.home).is_empty() || self.carried_meal(i).is_some();
        if whim >= if fed { odds } else { odds / 2 } {
            return None;
        }
        let room = self.picnic_ground(i)?;
        Some((k, room, 128 + (a.hunger / 20).min(12)))
    }

    /// The chore's minutes are up.
    pub(crate) fn settle_picnic(&mut self, i: Id, here: Id) -> String {
        let d = &self.s.data;
        let place = d.rooms[here].spoken();
        let Some(p) = self.s.picnics.all.iter().rev().find(|p| p.room == here && p.sitters.iter().any(|s| s.who == i)) else {
            return format!("sat a while on {place}");
        };
        match p.sitters.iter().find(|s| s.who == i).and_then(|s| s.ate) {
            Some((item, _)) => format!("ate {} on a blanket on {place}", d.items[item].name),
            None => format!("sat on a blanket on {place}"),
        }
    }

    /// Each minute: whoever has come to lay a blanket lays it; each one
    /// that is down takes the minute's wind.
    pub(crate) fn update_picnics(&mut self) {
        let now = self.s.clock.now;
        for n in 0..self.s.picnics.all.len() {
            if self.s.picnics.all[n].open() {
                self.picnic_minute(n);
            }
        }
        if !self.picnic_weather() && self.s.picnics.all.iter().all(|p| !p.open()) {
            return;
        }
        // Somebody out with a blanket and no blanket down there yet.
        for i in 0..self.agents.len() {
            if !self.picnicking(i) {
                continue;
            }
            let room = self.get(i).room;
            if !self.s.data.rooms[room].outdoor || self.s.picnics.all.iter().any(|p| p.open() && p.room == room) {
                continue;
            }
            // Came for one that has since been packed up.
            if self.s.picnics.all.iter().any(|p| p.sitters.iter().any(|s| s.who == i) && p.packed.is_some_and(|t| t + 90 > now)) {
                continue;
            }
            self.lay_picnic(i, room);
        }
        if self.s.picnics.all.len() > KEPT {
            let over = self.s.picnics.all.len() - KEPT;
            self.s.picnics.all.drain(..over);
        }
        if self.s.picnics.flaps.len() > KEPT_FLAPS {
            let over = self.s.picnics.flaps.len() - KEPT_FLAPS;
            self.s.picnics.flaps.drain(..over);
        }
    }

    fn picnic_tale(&mut self, n: usize, event: u64) {
        let Some(e) = self.s.event(event) else { return };
        let mut text = e.detail.clone();
        for line in &e.said {
            write!(text, " “{}”", line.text).unwrap();
        }
        self.s.picnics.all[n].tale.push((event, text));
    }

    fn picnic_said(&mut self, event: u64, said: Vec<Line>) {
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
    }

    fn lay_picnic(&mut self, host: Id, room: Id) {
        let now = self.s.clock.now;
        let home = self.s.data.people[host].home;
        // What was packed: out of the larder, leaving the house its supper.
        let fare = self.picnic_fare(home);
        let take = if fare.len() >= 3 { fare.len() - 1 } else { fare.len() }.min(PACKED);
        let mut basket = vec![];
        if let Some(l) = self.larder(home) {
            for &item in fare.iter().take(take) {
                self.sync_lots(l, now);
                self.s.container_inventory[l][item].count -= 1;
                self.sync_lots(l, now);
                basket.push(item);
            }
        }
        let serial = self.s.picnics.next;
        self.s.picnics.next += 1;
        let from = self.wind_from_deg_at(now) as f32;
        // Children and sheep have been through since: one at most is
        // still where it was put.
        let found = self.s.picnics.left.remove(&room).unwrap_or(0).min(1);
        // The basket and the flask go on the side the wind comes from;
        // stones somebody left go on the rest.
        let mut corners = [Hold::Basket, Hold::Flask, Hold::Bare, Hold::Bare];
        for c in corners.iter_mut().rev().take(found as usize) {
            *c = Hold::Stone;
        }
        let d = &self.s.data;
        let place = d.rooms[room].spoken();
        let air = self.picnic_air(room);
        let blowing = match air {
            x if x < 2.4 => "hardly any wind",
            x if x < 4. => "a breeze",
            x if x < 5.4 => "a fair wind",
            _ => "a stiff wind",
        };
        let pic = Picnic {
            serial,
            room,
            host,
            laid: now,
            wind_from: from,
            corners,
            up: [None; 4],
            packed_meals: basket.len() as u8,
            basket,
            sitters: vec![Sitter { who: host, came: now, on: None, away: None, ate: None, gone: None }],
            flaps: 0,
            found,
            adrift: None,
            settled: None,
            packed: None,
            event: None,
            told: 0,
            tale: vec![],
        };
        let mut detail = format!(
            "{} spread the {} blanket on {place} with {blowing} off the {}, the basket on one windward corner and the flask on the other.",
            d.people[host].name,
            CLOTHS[pic.cloth()],
            quarter(from)
        );
        if found > 0 {
            write!(
                detail,
                " {} left by the last blanket went on the {}.",
                match found {
                    1 => "A stone",
                    2 => "Two stones",
                    3 => "Three stones",
                    _ => "Four stones",
                },
                if found == 1 { "far corner" } else { "rest" }
            )
            .unwrap();
        }
        let event = self.log(host, SYSTEM, "blanket down", None, detail, Payload::Picnic { serial }, vec![]);
        let mut pic = pic;
        pic.event = Some(event);
        self.s.picnics.all.push(pic);
        let n = self.s.picnics.all.len() - 1;
        self.picnic_tale(n, event);
    }

    /// One minute at a blanket.
    fn picnic_minute(&mut self, n: usize) {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let (room, host, serial) = {
            let p = &self.s.picnics.all[n];
            (p.room, p.host, p.serial)
        };
        let here: Vec<Id> = self.present[room].iter().copied().filter(|&j| self.picnicking(j)).collect();
        // Whoever has gone home has gone.
        for s in &mut self.s.picnics.all[n].sitters {
            if s.gone.is_none() && !here.contains(&s.who) {
                s.gone = Some(now);
                s.away = None;
            }
        }
        // The one who brought it has gone and left it with whoever is
        // still eating, the eldest of them.
        let host = if here.contains(&host) {
            host
        } else if let Some(&next) = here.iter().max_by_key(|&&j| (self.s.data.people[j].age, j)) {
            self.s.picnics.all[n].host = next;
            next
        } else {
            host
        };
        if !here.contains(&host) || !self.picnic_weather_holds() {
            self.pack_picnic(n);
            return;
        }
        // Whoever has just walked up sits down in the middle.
        for &j in &here {
            let p = &mut self.s.picnics.all[n];
            if !p.sitters.iter().any(|s| s.who == j) && p.sitters.iter().filter(|s| s.gone.is_none()).count() < ROOM {
                p.sitters.push(Sitter { who: j, came: now, on: None, away: None, ate: None, gone: None });
            }
        }
        // Whoever went for a stone and is back puts it down and sits again.
        let back: Vec<(Id, u8)> = self.s.picnics.all[n]
            .sitters
            .iter()
            .filter_map(|s| s.away.filter(|&(_, until, _)| until <= now).map(|(_, _, c)| (s.who, c)))
            .collect();
        for (who, c) in back {
            let p = &mut self.s.picnics.all[n];
            p.corners[c as usize] = Hold::Stone;
            p.up[c as usize] = None;
            let own = p.sitters.iter().find(|s| s.who == who).and_then(|s| s.on);
            for s in &mut p.sitters {
                if s.who == who {
                    s.away = None;
                }
            }
            for f in self.s.picnics.flaps.iter_mut().filter(|f| f.picnic == serial && f.down.is_none()) {
                if f.corner == c {
                    f.down = Some(now);
                } else if Some(f.corner) == own {
                    // Their own went while they were gone; they sit on it.
                    f.down = Some(now);
                    f.by = Some((who, Fix::Back));
                }
            }
            if let Some(own) = own {
                self.s.picnics.all[n].up[own as usize] = None;
            }
        }
        // A blanket that went and was brought back is laid again.
        if let Some(adrift) = self.s.picnics.all[n].adrift
            && adrift.at < now
            && self.s.picnics.all[n].up.iter().all(Option::is_some)
        {
            let p = &mut self.s.picnics.all[n];
            p.up = [None; 4];
            for s in &mut p.sitters {
                if s.gone.is_none() && s.away.is_none() {
                    s.on = None;
                }
            }
            // Whoever ran for it sits on a windward corner now.
            let mut c = 0u8;
            for s in p.sitters.iter_mut().filter(|s| s.gone.is_none() && s.away.is_none()) {
                while (c as usize) < 4 && p.corners[c as usize] == Hold::Stone {
                    c += 1;
                }
                if c >= 4 {
                    break;
                }
                s.on = Some(c);
                c += 1;
            }
            for f in self.s.picnics.flaps.iter_mut().filter(|f| f.picnic == serial && f.down.is_none()) {
                f.down = Some(now);
            }
            return;
        }

        // The wind.
        let (gust, second) = self.picnic_gust(room, now);
        let p = &self.s.picnics.all[n];
        let meals = p.basket.len();
        let open = (0..2).any(|c| p.up[c].is_some());
        let mut went: Vec<usize> = vec![];
        for c in 0..4 {
            if p.up[c].is_some() || p.sat_on(c, now).is_some() {
                continue;
            }
            let share = if windward(c) { 1. } else if open { LEE_OPEN } else { LEE };
            if lifts(gust, share, weight(p.corners[c], meals)) {
                went.push(c);
            }
        }
        // With the windward edge up this minute the lee corners have it too.
        if went.iter().any(|&c| windward(c)) && !open {
            for c in 2..4 {
                if p.up[c].is_none()
                    && p.sat_on(c, now).is_none()
                    && !went.contains(&c)
                    && lifts(gust, LEE_OPEN, weight(p.corners[c], meals))
                {
                    went.push(c);
                }
            }
        }
        let on_it: Vec<Id> = p.seated(now).map(|s| s.who).collect();
        let middle: Vec<Id> = p.seated(now).filter(|s| s.on.is_none()).map(|s| s.who).collect();
        let fold_over = went.iter().filter(|&&c| windward(c)).count() == 2;
        let mut events: Vec<u32> = vec![];
        for &c in &went {
            let p = &mut self.s.picnics.all[n];
            let was = p.corners[c];
            // A flask goes over and rolls into the middle; a basket is
            // only shoved. Neither is on the corner any more.
            if matches!(was, Hold::Flask | Hold::Basket) {
                p.corners[c] = Hold::Bare;
            }
            p.up[c] = Some(now);
            p.flaps += 1;
            let left_by = p.sitters.iter().find(|s| s.gone.is_none() && s.on == Some(c as u8) && s.away.is_some()).map(|s| s.who);
            let over = if windward(c) {
                if fold_over { middle.clone() } else { middle.iter().copied().skip(c).step_by(2).take(1).collect() }
            } else {
                vec![]
            };
            let flap = self.s.picnics.next_flap;
            self.s.picnics.next_flap += 1;
            self.s.picnics.flaps.push(Flap {
                serial: flap,
                picnic: serial,
                corner: c as u8,
                at: now,
                second,
                gust,
                was,
                left_by,
                over,
                by: None,
                down: None,
                event: None,
            });
            events.push(flap);
        }
        // Nobody on it at all and most of it in the air: it goes.
        let p = &self.s.picnics.all[n];
        let loose = p.up.iter().filter(|u| u.is_some()).count();
        if on_it.is_empty() && loose >= 3 && !went.is_empty() && p.adrift.is_none_or(|a| a.at + 10 < now) {
            let metres = (gust * gust * 0.35).clamp(4., 30.);
            let after = p.sitters.iter().filter(|s| s.gone.is_none()).map(|s| s.who).min_by_key(|&j| (self.s.data.people[j].age, j)).unwrap_or(host);
            let p = &mut self.s.picnics.all[n];
            p.up = [Some(now); 4];
            p.adrift = Some(Adrift { at: now, second, metres, after });
            self.tell_adrift(n, metres, after);
            return;
        }
        // Somebody sees to each corner that is up, oldest first.
        let mut busy: Vec<Id> = vec![];
        let mut ups: Vec<(Minute, usize)> = (0..4).filter_map(|c| self.s.picnics.all[n].up[c].map(|t| (t, c))).collect();
        ups.sort();
        let shore = {
            let key = &self.s.data.rooms[room].key;
            ["strand", "rocks", "point", "beach", "shore"].iter().any(|w| key.contains(w))
        };
        for (_, c) in ups {
            let p = &self.s.picnics.all[n];
            // Already being fetched for.
            if p.sitters.iter().any(|s| s.away.is_some_and(|(_, _, for_c)| for_c as usize == c)) {
                continue;
            }
            let free = |s: &&Sitter| s.gone.is_none() && s.away.is_none() && !busy.contains(&s.who);
            let fix = if let Some(s) = p.sitters.iter().filter(free).find(|s| s.on.is_none()) {
                Some((s.who, Fix::Sat))
            } else {
                // Everyone is on a corner already. One of them gets up
                // for a stone; the fussiest, and not the same one twice
                // running if there is anybody else.
                let last = self.s.picnics.flaps.iter().rev().find(|f| f.picnic == serial && f.by.is_some()).and_then(|f| f.by).map(|b| b.0);
                p.sitters
                    .iter()
                    .filter(free)
                    .filter(|s| !self.is_child(s.who) || p.sitters.iter().filter(free).count() == 1)
                    .min_by_key(|s| (Some(s.who) == last, draw(seed, s.who, u64::from(serial)) % 16, s.who))
                    .map(|s| {
                        let far = if p.found as usize > p.stones() {
                            1
                        } else if shore {
                            1
                        } else {
                            2 + draw(seed, 9330 + s.who, now) % 2
                        };
                        (s.who, Fix::Stone(now + far))
                    })
            };
            let Some((who, fix)) = fix else { continue };
            busy.push(who);
            let p = &mut self.s.picnics.all[n];
            for s in &mut p.sitters {
                if s.who == who {
                    match fix {
                        Fix::Sat => s.on = Some(c as u8),
                        Fix::Stone(until) => s.away = Some((now, until, c as u8)),
                        Fix::Back => {}
                    }
                }
            }
            if fix == Fix::Sat {
                p.up[c] = None;
            }
            for f in self.s.picnics.flaps.iter_mut().filter(|f| f.picnic == serial && f.corner as usize == c && f.down.is_none()) {
                f.by = Some((who, fix));
                if fix == Fix::Sat {
                    f.down = Some(now + 1);
                }
            }
        }
        for flap in events {
            self.tell_flap(n, flap, fold_over);
        }
        // Dinner: one of them reaches into the basket each minute.
        let p = &self.s.picnics.all[n];
        let eater = p.seated(now).find(|s| s.ate.is_none() && now >= s.came + 3 && !busy.contains(&s.who)).map(|s| s.who);
        let ready = p.adrift.is_none_or(|a| a.at + 2 < now);
        // Out of the basket while there is anything in it; after that,
        // whatever they brought in their own pocket.
        let own = |i: Id| self.carried_meal(i).filter(|&item| self.agents[i].inventory[item].count > 0);
        let eater = eater.filter(|&i| ready && (!p.basket.is_empty() || own(i).is_some()));
        if let Some(eater) = eater {
            // Their favourite of what is there, or what is on top.
            let fav = self.favorite_meal(eater);
            let item = if self.s.picnics.all[n].basket.is_empty() {
                own(eater).expect("checked")
            } else {
                let p = &mut self.s.picnics.all[n];
                let k = p.basket.iter().position(|&item| Some(item) == fav).unwrap_or(0);
                let item = p.basket[k];
                if self.agents[eater].inventory[item].count < self.s.data.items[item].stack {
                    self.s.picnics.all[n].basket.remove(k);
                    self.agents[eater].inventory[item].count += 1;
                }
                item
            };
            if let Some(relief) = self.consume_meal(eater, item) {
                self.appreciate_meal(eater, item);
                let a = self.edit(eater);
                a.hunger = a.hunger.saturating_sub(relief).max(0);
                a.emotion = (a.emotion + 4).clamp(-1000, 1000);
            }
            for s in &mut self.s.picnics.all[n].sitters {
                if s.who == eater {
                    s.ate = Some((item, now));
                }
            }
        }
        // Every corner under a stone or a sitter: say so, once.
        let p = &self.s.picnics.all[n];
        if p.settled.is_none()
            && p.flaps >= 2
            && p.up.iter().all(Option::is_none)
            && (0..4).all(|c| p.corners[c] == Hold::Stone || p.sat_on(c, now).is_some())
        {
            self.tell_settled(n);
        }
    }

    /// Rain, fog or a gale ends it.
    fn picnic_weather_holds(&self) -> bool {
        let w = self.weather();
        !w.precip && w.wind_kmh <= TOO_WINDY + 8
    }

    fn tell_flap(&mut self, n: usize, flap: u32, fold_over: bool) {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let Some(f) = self.s.picnics.flaps.iter().find(|f| f.serial == flap).cloned() else { return };
        let p = &self.s.picnics.all[n];
        let serial = p.serial;
        let d = &self.s.data;
        let name = |i: Id| first(&d.people[i].name).to_string();
        let c = f.corner as usize;
        // What is worth saying: the first one, a flask going over, a
        // corner lost by whoever got up for another, the whole windward
        // edge coming over. Not every corner, and the fold only once.
        let chain = f.left_by.is_some();
        let both = fold_over && windward(c);
        if both && c == 1 && self.s.picnics.flaps.iter().any(|g| g.picnic == serial && g.at == f.at && g.corner == 0 && g.event.is_some()) {
            return;
        }
        // Two that went together behind the same back are one piece of news.
        if chain && self.s.picnics.flaps.iter().any(|g| g.picnic == serial && g.at == f.at && g.serial != f.serial && g.left_by.is_some() && g.event.is_some()) {
            return;
        }
        let news = p.told == 0 || chain || both || (f.was == Hold::Flask && p.told < 3);
        if !news || p.told >= 5 {
            return;
        }
        let host = p.host;
        let mut detail = if both {
            let under: Vec<String> = f.over.iter().map(|&j| name(j)).collect();
            if under.is_empty() {
                "A gust took both windward corners at once and folded the blanket over the dinner like a letter.".to_string()
            } else {
                format!("A gust took both windward corners at once and folded the blanket over {} like a letter.", list(&under))
            }
        } else if let Some(j) = f.left_by {
            match draw(seed, 9345 + j, now) % 3 {
                0 => format!("{} had got up for a stone, and the {} went, the one {} had been sitting on.", name(j), which(c), name(j)),
                1 => format!("With {} off looking for a stone there was nothing on the {} but the place {} had been. It went.", name(j), which(c), name(j)),
                _ => format!("The {} waited until {} was ten paces off after a stone, and got up.", which(c), name(j)),
            }
        } else {
            let mut s = match f.was {
                Hold::Flask => format!("The wind got under the {} and put the flask over.", which(c)),
                Hold::Basket => format!("The basket had been eaten too light to hold the {}, and it went.", which(c)),
                _ => format!("The wind got under the {} of {}'s blanket.", which(c), name(host)),
            };
            if let Some(&j) = f.over.first() {
                write!(s, " It came down across {}'s knees.", name(j)).unwrap();
            }
            s
        };
        let mut said = vec![];
        let pick = (draw(seed, 9340 + c, now) % 4) as usize;
        match f.by {
            Some((who, Fix::Sat)) => {
                if f.over.contains(&who) {
                    write!(detail, " {} fought out from under it and sat on the corner.", name(who)).unwrap();
                } else {
                    write!(detail, " {} shuffled over and sat on it.", name(who)).unwrap();
                }
                said.push(Line {
                    who,
                    text: ["I'm a stone now. Pass me things.", "Got it. Nobody move.", "There. I can't reach the basket from here.", "That one's mine, then."][pick].into(),
                });
            }
            Some((who, Fix::Stone(_))) => {
                let own = p.sitters.iter().find(|s| s.who == who).and_then(|s| s.on);
                write!(detail, " {} got up to find a stone for it", name(who)).unwrap();
                detail.push_str(if own.is_some() { ", off a corner of their own." } else { "." });
                said.push(Line {
                    who,
                    text: ["Stay on yours. I'll get a stone.", "Don't anybody get up. I mean it.", "One stone. That's all it needs.", "Hold everything down. Back in a minute."][pick].into(),
                });
            }
            _ => {
                if let Some(&j) = f.over.first() {
                    said.push(Line { who: j, text: ["Who put the lights out?", "I'm still eating under here.", "Is it still on my head?", "Don't. I can hear you laughing."][pick].into() });
                }
            }
        }
        let peer = f.by.map(|b| b.0).or(f.left_by).filter(|&j| j != host);
        let kind = if both {
            "folded over"
        } else if chain {
            "another corner"
        } else {
            "corner up"
        };
        let parents = p.event.into_iter().collect();
        let event = self.log(host, SYSTEM, kind, peer, detail, Payload::Picnic { serial }, parents);
        self.picnic_said(event, said);
        self.picnic_tale(n, event);
        self.s.picnics.all[n].told += 1;
        for g in self.s.picnics.flaps.iter_mut().filter(|g| g.serial == flap) {
            g.event = Some(event);
        }
    }

    fn tell_adrift(&mut self, n: usize, metres: f32, after: Id) {
        let now = self.s.clock.now;
        let p = &self.s.picnics.all[n];
        let (serial, host, room) = (p.serial, p.host, p.room);
        let d = &self.s.data;
        let place = d.rooms[room].spoken();
        let up: Vec<String> = p.sitters.iter().filter(|s| s.gone.is_none()).map(|s| first(&d.people[s.who].name).to_string()).collect();
        let whole = metres.round() as i32;
        let detail = if up.len() == 1 {
            format!(
                "{} was up after a stone and there was nobody on the blanket. It went {whole} metres down {place} on the wind, basket and all left behind, with {} after it.",
                up[0],
                first(&d.people[after].name)
            )
        } else {
            format!(
                "{} were all up at once and there was nobody on the blanket. It went {whole} metres down {place} on the wind with {} after it.",
                list(&up),
                first(&d.people[after].name)
            )
        };
        let pick = (draw(self.s.seed, 9350 + after, now) % 4) as usize;
        let said = vec![Line {
            who: after,
            text: ["It's a kite. We brought a kite.", "Somebody sit on SOMETHING.", "I've got it! I've got most of it!", "Next time we eat indoors."][pick].into(),
        }];
        let parents = p.event.into_iter().collect();
        let event = self.log(after, SYSTEM, "blanket away", Some(host).filter(|&h| h != after), detail, Payload::Picnic { serial }, parents);
        self.picnic_said(event, said);
        self.picnic_tale(n, event);
        let a = self.edit(after);
        a.emotion = (a.emotion + 2).clamp(-1000, 1000);
    }

    fn tell_settled(&mut self, n: usize) {
        let now = self.s.clock.now;
        let p = &self.s.picnics.all[n];
        let (serial, host, flaps, stones) = (p.serial, p.host, p.flaps, p.stones());
        let sat = (0..4).filter(|&c| p.corners[c] != Hold::Stone && p.sat_on(c, now).is_some()).count();
        let d = &self.s.data;
        let holding = match (stones, sat) {
            (4, _) => "A stone on every corner".to_string(),
            (0, _) => "Somebody on every corner and nobody able to reach the basket".to_string(),
            (s, 1) => format!("{} and one sitter who is not to move", ROCKS[s.clamp(1, 4) - 1]),
            (s, 2) => format!("{} and two sitters who are not to move", ROCKS[s.clamp(1, 4) - 1]),
            (s, _) => format!("{} and three sitters who are not to move", ROCKS[s.clamp(1, 4) - 1]),
        };
        let detail = format!("{holding}: after getting up {} the {} blanket stayed down.", times(flaps), CLOTHS[p.cloth()]);
        let pick = (draw(self.s.seed, 9360 + host, now) % 4) as usize;
        let said = vec![Line {
            who: host,
            text: [
                "Right. Now. Where were we.".to_string(),
                "Nobody breathe on it.".to_string(),
                match p.sitters.iter().filter(|s| s.gone.is_none()).count() {
                    0 | 1 => "Me against a blanket. I'd call it a draw.".to_string(),
                    k => format!("It only took {k} of us."),
                },
                "I've had a flatter dinner. Not a better one.".to_string(),
            ][pick]
                .clone(),
        }];
        let _ = d;
        let parents = p.event.into_iter().collect();
        let event = self.log(host, SYSTEM, "stayed down", None, detail, Payload::Picnic { serial }, parents);
        self.picnic_said(event, said);
        self.picnic_tale(n, event);
        self.s.picnics.all[n].settled = Some(now);
    }

    fn pack_picnic(&mut self, n: usize) {
        let now = self.s.clock.now;
        let p = &self.s.picnics.all[n];
        let (serial, host, room, flaps, stones) = (p.serial, p.host, p.room, p.flaps, p.stones());
        let d = &self.s.data;
        let place = d.rooms[room].spoken();
        let came: Vec<Id> = p.sitters.iter().map(|s| s.who).collect();
        let names: Vec<String> = came.iter().map(|&j| first(&d.people[j].name).to_string()).collect();
        let mut dishes: Vec<String> = vec![];
        for s in &p.sitters {
            if let Some((item, _)) = s.ate {
                let name = d.items[item].name.to_lowercase();
                if !dishes.contains(&name) {
                    dishes.push(name);
                }
            }
        }
        let rained = self.weather().precip;
        let mut detail = if dishes.is_empty() {
            format!("{} sat on the blanket on {place}", list(&names))
        } else {
            format!("{} ate {} on the blanket on {place}", list(&names), list(&dishes))
        };
        detail.push_str(&match flaps {
            0 => ", and it lay as flat as a table the whole time.".to_string(),
            n => format!(", and it got up {}.", times(n)),
        });
        if rained {
            detail.push_str(" The rain came and they packed up in it.");
        }
        if stones > 0 {
            write!(
                detail,
                " {} left the {} in a square for whoever comes next.",
                first(&d.people[host].name),
                ["stone", "two stones", "three stones", "four stones"][stones.clamp(1, 4) - 1]
            )
            .unwrap();
        }
        let leftovers = p.basket.clone();
        let parents = p.event.into_iter().collect();
        let peer = came.iter().copied().find(|&j| j != host);
        let event = self.log(host, SYSTEM, "packed up", peer, detail, Payload::Picnic { serial }, parents);
        self.picnic_tale(n, event);
        // What was not eaten goes home in somebody's bag.
        for item in leftovers {
            let stack = self.s.data.items[item].stack;
            if let Some(&j) = [host].iter().chain(&came).find(|&&j| self.agents[j].inventory[item].count < stack) {
                self.agents[j].inventory[item].count += 1;
            }
        }
        if stones > 0 {
            self.s.picnics.left.insert(room, stones as u8);
        }
        let p = &mut self.s.picnics.all[n];
        p.basket.clear();
        p.packed = Some(now);
        p.up = [None; 4];
        for f in self.s.picnics.flaps.iter_mut().filter(|f| f.picnic == serial && f.down.is_none()) {
            f.down = Some(now);
        }
        // Eating off one blanket is a small thing between people.
        for &x in &came {
            for &y in &came {
                if x != y {
                    let b = self.edit(x).bonds.entry(y).or_default();
                    b.trust = (b.trust + 1).min(40);
                }
            }
            let note = match flaps {
                0 => format!("We had the blanket out on {place}."),
                n => format!("We had the blanket out on {place} and it got up {}.", times(n)),
            };
            self.remember(x, event, note);
        }
    }

    /// The Chronicle's account of each blanket that came to something.
    pub fn picnic_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.s
            .picnics
            .all
            .iter()
            .filter(|p| p.packed.is_some() && p.tale.len() >= 2 && (p.sitters.len() >= 2 || p.flaps >= 4 || p.adrift.is_some()))
            .filter_map(|p| {
                let name = |i: Id| first(&d.people[i].name).to_string();
                let place = d.rooms[p.room].spoken();
                let cited: Vec<u64> = p.tale.iter().map(|(event, _)| *event).collect();
                let story = p.tale.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(" ");
                let &last = cited.last()?;
                let kinds: Vec<&str> = cited.iter().filter_map(|&e| self.s.event(e).map(|e| e.kind.as_str())).collect();
                let headline = if kinds.contains(&"blanket away") {
                    format!("{}'s picnic blanket got away on {place}", name(p.host))
                } else if kinds.contains(&"folded over") {
                    format!("The wind folded {}'s picnic up with everyone in it", name(p.host))
                } else if p.flaps >= 3 {
                    format!("{}'s blanket would not stay down", name(p.host))
                } else if p.sitters.len() >= 2 {
                    format!("{} and {} ate out on {place}", name(p.host), if p.sitters.len() == 2 { name(p.sitters[1].who) } else { format!("{} more", p.sitters.len() - 1) })
                } else {
                    format!("{} took a blanket out to {place}", name(p.host))
                };
                if !story.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) && !place.to_lowercase().contains(needle) {
                    return None;
                }
                let mut people = vec![p.host];
                for s in &p.sitters {
                    if !people.contains(&s.who) {
                        people.push(s.who);
                    }
                }
                people.truncate(6);
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                let day = self.s.event(last).map_or(p.laid, |e| e.time) / 1440;
                Some(Told {
                    opening: p.event.unwrap_or(cited[0]),
                    last,
                    day,
                    category: "Out of doors",
                    headline,
                    story: crate::stories::brief(&story, &names),
                    cited,
                    people,
                    rooms: vec![p.room],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_stays_down_under_what_outweighs_the_gust() {
        // Bare cloth goes in a breeze; a flask needs a stiff one; a full
        // basket outlasts an eaten one; no wind anybody picnics in lifts
        // a stone.
        let bare = lifting_gust(weight(Hold::Bare, 0));
        let flask = lifting_gust(weight(Hold::Flask, 0));
        let full = lifting_gust(weight(Hold::Basket, 4));
        let eaten = lifting_gust(weight(Hold::Basket, 0));
        let stone = lifting_gust(weight(Hold::Stone, 0));
        assert!((3. ..4.5).contains(&bare), "{bare}");
        assert!(flask > bare * 1.8 && flask < eaten, "{flask} {eaten}");
        assert!(full > eaten * 1.3, "{full} {eaten}");
        let worst = (TOO_WINDY + 8) as f32 / 3.6 * LOW * 1.15 * 1.85;
        assert!(stone > worst, "{stone} against {worst}");
        // The lee corners want more wind than the windward ones.
        assert!(lifts(bare * 1.05, 1., weight(Hold::Bare, 0)));
        assert!(!lifts(bare * 1.05, LEE, weight(Hold::Bare, 0)));
        assert!(lifts(bare * 1.05 / LEE_OPEN.sqrt() * 1.01, LEE_OPEN, weight(Hold::Bare, 0)));
    }

    #[test]
    #[ignore = "a probe: prints every blanket of seed 42's first summer weeks"]
    fn when_things_happen() {
        probe(false);
    }

    #[test]
    #[ignore = "a probe: the same for the island the preview opens on"]
    fn when_things_happen_on_the_island() {
        probe(true);
    }

    fn probe(village: bool) {
        let mut sim = Sim::new(42, if village { ISLAND } else { EVERYONE });
        let from = if village { 2 } else { 30 } * 1440;
        sim.advance(from);
        let mut told = 0;
        for minute in from..from + 21 * 1440 {
            sim.advance(minute);
            for p in sim.picnics().iter().filter(|p| p.packed == Some(minute)) {
                told += 1;
                let room = &sim.s.data.rooms[p.room];
                println!(
                    "day {} {:02}:{:02}-{:02}:{:02} {} sitters {} flaps {} stones {} meals {}/{}",
                    minute / 1440,
                    p.laid % 1440 / 60,
                    p.laid % 60,
                    minute % 1440 / 60,
                    minute % 60,
                    room.key,
                    p.sitters.len(),
                    p.flaps,
                    p.stones(),
                    p.packed_meals as usize - p.basket.len(),
                    p.packed_meals
                );
                let flaps: Vec<String> = sim
                    .picnic_flaps()
                    .iter()
                    .filter(|f| f.picnic == p.serial)
                    .map(|f| {
                        let how = match f.by {
                            Some((_, Fix::Sat)) => "sat".to_string(),
                            Some((_, Fix::Stone(t))) => format!("stone@{t}"),
                            Some((_, Fix::Back)) => "back".to_string(),
                            None => "-".to_string(),
                        };
                        format!("{}c{}{}:{how}", f.at, f.corner, if f.left_by.is_some() { "*" } else { "" })
                    })
                    .collect();
                println!("    laid {} at x {:.0} z {:.0} wind from {:.0}; flaps {}", p.laid, room.x, room.y, p.wind_from, flaps.join(" "));
                if let Some(a) = p.adrift {
                    println!("    adrift at {} {:.0}s {:.0} m", a.at, a.second, a.metres);
                }
                for (_, text) in &p.tale {
                    println!("    {text}");
                }
            }
        }
        println!("{told} blankets in three weeks");
    }

    #[test]
    #[ignore = "a probe: how many would go, hour by hour"]
    fn who_would_go() {
        let mut sim = Sim::new(42, EVERYONE);
        let from = 30 * 1440;
        for minute in (from..from + 8 * 1440).step_by(30) {
            sim.advance(minute);
            if !(660..1110).contains(&(minute % 1440)) {
                continue;
            }
            let w = sim.weather();
            let offers: Vec<(Id, i32)> = (0..sim.agents.len()).filter_map(|i| sim.picnic_offer(i).map(|o| (i, o.2))).collect();
            let free = (0..sim.agents.len()).filter(|&i| sim.get(i).task.is_none() && !sim.on_shift(i)).count();
            let home = (0..sim.agents.len())
                .filter(|&i| sim.s.data.household_room(sim.get(i).room) == sim.s.data.people[i].home && !sim.on_shift(i))
                .count();
            let fed = (0..sim.agents.len()).filter(|&i| sim.picnic_fare(sim.s.data.people[i].home).len() >= 2).count();
            println!(
                "day {} {:02}:{:02} fair {} {}C {}km/h rain {} fog {} free {free} home {home} larder {fed} offers {:?} open {}",
                minute / 1440,
                minute % 1440 / 60,
                minute % 60,
                sim.picnic_weather(),
                w.celsius,
                w.wind_kmh,
                w.precip,
                w.fog,
                offers.iter().take(4).collect::<Vec<_>>(),
                sim.picnics().iter().filter(|p| p.open()).count()
            );
        }
    }

    /// Seed 42 in early summer: people take blankets out, eat what was in
    /// the larder, and the wind lifts only what it could lift.
    #[test]
    fn blankets_go_out_in_fair_weather_and_the_wind_has_its_say() {
        let mut sim = Sim::new(42, EVERYONE);
        let from = 30 * 1440;
        sim.advance(from + 14 * 1440);
        let all = sim.picnics();
        assert!(all.len() >= 3, "{} blankets in a fortnight of early summer", all.len());
        assert!(all.iter().any(|p| p.sitters.len() >= 2), "nobody ever came to anybody's blanket");
        assert!(all.iter().any(|p| p.flaps > 0), "the wind never lifted a corner");
        for p in all {
            let room = &sim.state().data.rooms[p.room];
            assert!(room.outdoor && !room.private, "{}", room.key);
            // What was packed was eaten or went home; none of it is lost.
            assert!(p.basket.len() <= p.packed_meals as usize);
            if p.packed.is_some() {
                assert!(p.basket.is_empty() && p.up.iter().all(Option::is_none));
            }
        }
        for f in sim.picnic_flaps() {
            let share = if windward(f.corner as usize) { 1. } else { LEE_OPEN };
            assert!(f.left_by.is_some() || lifts(f.gust, share, weight(f.was, 0)), "{f:?}");
            assert!(f.was != Hold::Stone, "{f:?}");
        }
    }
}
