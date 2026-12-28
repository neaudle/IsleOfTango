//! An armful of shopping, and what happens to it on the way home.
//!
//! Groceries bought at a counter are in the buyer's own inventory until
//! the chore at home puts them away, and whoever has no bag (or more than
//! the bag holds) carries them in their arms. An armful is a real thing
//! to have in the lane: it stands as high as it is many, the carrier
//! cannot see their feet over four of anything, and both paws are busy.
//!
//! So when someone walks an armful into a place where somebody else is
//! standing, or comes into it at the same minute from another way, the
//! two can meet harder than they meant to. Nothing chooses who: the
//! chance is only the load, the light, the weather, the footing and how
//! many are in the way. What each body takes is the closing speed shared
//! by their weights, so a child at a run bounces off a grown wolf and
//! sits down, and two adults only stagger. Packed snow can take the feet
//! from under a carrier with nobody near at all.
//!
//! What was in the arms goes down. A jar may break, a sack may split
//! under whoever fell on it, a tin on a sloping lane may keep going, and
//! a gale takes anything light. Those are gone from the island for good:
//! the household is that much short and will find it out at the stove.
//! The rest is picked up, by the carrier and by whoever stoops to help,
//! and the two of them (and anyone who came over) stay for it.
//!
//! Who was to blame, who said sorry, who helped and who walked on are
//! kept between the two like any other dealing. Someone who cost a
//! neighbour a jar and has one to spare at home may leave it on their
//! step the next day.
//!
//! What must stay true:
//! - Nothing is made: every unit that goes down was in that inventory,
//!   and a unit made good comes out of the giver's own stores.
//! - The island's account is whole when the spill is written. The picture
//!   (`sim_preview::spill`) plays the same bodies and the same goods; it
//!   decides nothing.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "street";
/// How many spills the island keeps.
const KEPT: usize = 48;
/// Units in the arms from which the carrier cannot see where they tread.
pub const BLIND: usize = 4;
/// Walking and running pace, metres a second.
const WALK: f32 = 1.3;
const RUN: f32 = 3.0;
/// The quiet between two spills on the whole island.
const APART: Minute = 240;
/// A fall of the lane from which a round thing does not stop by itself.
const STEEP: f32 = 0.02;
/// How long someone who has dropped the lot once watches their feet.
const CAREFUL: Minute = 14 * 1440;

/// How it came about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// Walked into somebody.
    Bump,
    /// The feet went on packed snow.
    Ice,
    /// The delivery bot drove into them.
    Bot,
}

/// Whose doing it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fault {
    Carrier,
    Other,
    Nobody,
}

/// What became of one thing that went down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fate {
    /// Picked up again, by this resident.
    Saved(Id),
    /// Kept going down the lane.
    Rolled,
    /// A jar in pieces, a tomato flat.
    Broke,
    /// A sack split under somebody.
    Burst,
    /// Taken by the wind.
    Blown,
    /// Under somebody's foot in the scramble.
    Trodden,
}

impl Fate {
    pub fn lost(self) -> bool {
        !matches!(self, Fate::Saved(_))
    }
}

/// How a thing behaves once it is out of the arms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Tins, jars, balls of twine, tomatoes: round, and they roll.
    Round,
    /// Sacks and bags: they land and stay.
    Sack,
    /// Fish, soap, sticks of wood: they slap down and skid a little.
    Flat,
    /// Kelp and greens: next to no weight.
    Light,
}

pub fn shape(key: &str) -> Shape {
    match key {
        "luncheon-meat" | "tool-oil" | "berry-preserve" | "tarred-twine" | "ripe-tomatoes" => Shape::Round,
        "potato-flour" | "rice" | "coarse-salt" => Shape::Sack,
        "dried-kelp" | "salad-greens" | "fresh-basil" => Shape::Light,
        _ => Shape::Flat,
    }
}

fn breaks(key: &str) -> bool {
    matches!(key, "berry-preserve" | "ripe-tomatoes")
}

/// One of a thing, and several, as they read in a sentence.
pub(crate) fn noun(d: &Content, item: Id) -> (String, String) {
    let both = |one: &str, many: &str| (one.to_string(), many.to_string());
    match d.items[item].key.as_str() {
        "potato-flour" => both("a sack of potato flour", "sacks of potato flour"),
        "rice" => both("a bag of rice", "bags of rice"),
        "coarse-salt" => both("a bag of coarse salt", "bags of coarse salt"),
        "luncheon-meat" => both("a tin of luncheon meat", "tins of luncheon meat"),
        "tool-oil" => both("a can of tool oil", "cans of tool oil"),
        "berry-preserve" => both("a jar of berry preserve", "jars of berry preserve"),
        "tarred-twine" => both("a ball of tarred twine", "balls of tarred twine"),
        "ripe-tomatoes" => both("a tomato", "tomatoes"),
        "stove-wood" => both("a stick of stove wood", "sticks of stove wood"),
        "lye-soap" => both("a bar of lye soap", "bars of lye soap"),
        "dried-kelp" => both("a bundle of dried kelp", "bundles of dried kelp"),
        "salad-greens" => both("a head of greens", "heads of greens"),
        "fresh-basil" => both("a bunch of basil", "bunches of basil"),
        "smoked-fish" => both("a smoked fish", "smoked fish"),
        _ => {
            let name = d.items[item].name.to_lowercase();
            (format!("one {name}"), name)
        }
    }
}

/// The short word for a thing, for speech: "the jar", "the tin".
fn word(d: &Content, item: Id) -> &'static str {
    match d.items[item].key.as_str() {
        "potato-flour" => "flour",
        "rice" => "rice",
        "coarse-salt" => "salt",
        "luncheon-meat" => "tin",
        "tool-oil" => "oil",
        "berry-preserve" => "jar",
        "tarred-twine" => "twine",
        "ripe-tomatoes" => "tomato",
        "stove-wood" => "wood",
        "lye-soap" => "soap",
        "dried-kelp" => "kelp",
        "salad-greens" => "greens",
        "fresh-basil" => "basil",
        "smoked-fish" => "fish",
        _ => "lot",
    }
}

fn number(n: usize) -> String {
    ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"]
        .get(n)
        .map_or_else(|| n.to_string(), |w| w.to_string())
}

/// "a jar of berry preserve, two tins of luncheon meat and a smoked fish".
fn listed(d: &Content, items: impl Iterator<Item = Id>) -> String {
    let mut counts: Vec<(Id, usize)> = vec![];
    for item in items {
        match counts.iter_mut().find(|(k, _)| *k == item) {
            Some((_, n)) => *n += 1,
            None => counts.push((item, 1)),
        }
    }
    let parts: Vec<String> = counts
        .iter()
        .map(|&(item, n)| {
            let (one, many) = noun(d, item);
            if n == 1 { one } else { format!("{} {many}", number(n)) }
        })
        .collect();
    match parts.len() {
        0 => "nothing".to_string(),
        1 => parts[0].clone(),
        n => format!("{} and {}", parts[..n - 1].join(", "), parts[n - 1]),
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// One thing out of the arms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loose {
    pub item: Id,
    pub fate: Fate,
}

/// Something one neighbour means to make good to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Amends {
    pub by: Id,
    pub item: Id,
    /// The minute it was left on the step, and the event that says so.
    pub left: Option<(Minute, u64)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spill {
    pub serial: u32,
    /// The event that wrote it, and the one that closed it.
    pub event: u64,
    #[serde(default)]
    pub closed: Option<u64>,
    pub who: Id,
    pub other: Option<Id>,
    pub room: Id,
    /// Where the carrier was, and the way they were walking (east, north).
    pub place: [f64; 3],
    pub heading: [f64; 2],
    /// Rise over run of the lane the way they were walking.
    pub grade: f32,
    pub at: Minute,
    /// When the carrier has it all up again and goes on.
    pub until: Minute,
    pub why: Why,
    pub fault: Fault,
    /// Whether the other was walking in too, or standing there.
    pub meeting: bool,
    /// The change of speed each body took, metres a second, and whether
    /// it put them on the ground: the carrier, then the other.
    pub jolt: [f32; 2],
    pub down: [bool; 2],
    /// Units the carrier had in their arms before it.
    pub armful: usize,
    pub goods: Vec<Loose>,
    /// Whether the other stooped to help, and anyone else who came over.
    pub helped: bool,
    #[serde(default)]
    pub helpers: Vec<Id>,
    #[serde(default)]
    pub amends: Option<Amends>,
}

impl Spill {
    pub fn lost(&self) -> impl Iterator<Item = &Loose> {
        self.goods.iter().filter(|g| g.fate.lost())
    }

    /// Everyone picking things up, the carrier first.
    pub fn pickers(&self) -> Vec<Id> {
        let mut all = vec![self.who];
        all.extend(self.other.filter(|_| self.helped));
        all.extend(self.helpers.iter().copied());
        all
    }

    /// Whether there is enough in it to tell.
    fn worth_telling(&self) -> bool {
        self.lost().next().is_some() || self.down.iter().any(|&d| d) || self.amends.is_some()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Spills {
    #[serde(default)]
    pub all: Vec<Spill>,
    #[serde(default)]
    next: u32,
    #[serde(default)]
    last: Minute,
}

impl Spills {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.next == 0
    }
}

/// A walk that is about to end in a place out of doors, noted before the
/// walk is settled: who, where from, where they stand and the way they go.
pub(crate) struct Arrival {
    who: Id,
    /// Where they walked from and to.
    from: Id,
    room: Id,
    place: [f64; 3],
    heading: [f64; 2],
    grade: f32,
}

/// Kilograms, from age alone (as the picture's `tumble::Build` has it).
fn mass(age: u32) -> f32 {
    match age {
        0..=12 => {
            let grown = 0.55 + 0.035 * age as f32;
            70. * grown * grown * grown * 1.15
        }
        _ => 70.,
    }
}

/// The change of speed that puts someone of this age on the ground.
pub fn floors(age: u32) -> f32 {
    match age {
        0..=12 => 1.5,
        13..=64 => 2.3,
        _ => 1.9,
    }
}

impl Sim {
    /// Every spill the island still remembers, oldest first.
    pub fn spills(&self) -> &[Spill] {
        &self.s.spills.all
    }

    /// The spill this resident is in the middle of, as carrier or helper.
    pub fn spill_of(&self, i: Id) -> Option<&Spill> {
        let now = self.s.clock.now;
        self.s
            .spills
            .all
            .iter()
            .rev()
            .find(|s| now < s.until && (s.who == i || s.other == Some(i) || s.helpers.contains(&i)))
    }

    /// Units of stores a resident has in their arms rather than in a bag.
    pub fn armful(&self, i: Id) -> usize {
        let total: usize = self.carried_stores(i).iter().map(|&(_, n)| n).sum();
        match self.carried_capacity(i) {
            0 => total,
            holds => total.saturating_sub(holds),
        }
    }

    /// The units in someone's arms, bottom of the pile first.
    pub fn armful_items(&self, i: Id) -> Vec<Id> {
        let n = self.armful(i);
        let mut units: Vec<Id> =
            self.carried_stores(i).iter().flat_map(|&(item, count)| std::iter::repeat_n(item, count)).collect();
        // The heavy things go at the bottom.
        units.sort_by_key(|&item| match shape(&self.s.data.items[item].key) {
            Shape::Sack => 0,
            Shape::Round => 1,
            Shape::Flat => 2,
            Shape::Light => 3,
        });
        units.truncate(n);
        units
    }

    /// Everyone abroad with an armful, and what is in it.
    pub fn armfuls(&self) -> Vec<(Id, Vec<Id>)> {
        (0..self.agents.len())
            .filter(|&i| matches!(self.get(i).act, Travel | Wait | Talk) && self.on_foot(i))
            .filter_map(|i| {
                let units = self.armful_items(i);
                (!units.is_empty()).then_some((i, units))
            })
            .collect()
    }

    pub(crate) fn on_foot(&self, i: Id) -> bool {
        self.active_resident(i).is_some_and(|p| p.machine.is_none() && p.born_at.is_none() && p.age >= 6)
            && self.shared_ride(i).is_none()
            && !self.on_bike(i)
            && !self.in_truck(i)
    }

    /// Before a batch of turns is settled: whose walk ends this minute in
    /// a public place out of doors.
    pub(crate) fn arrivals(&self, batch: &[Id]) -> Vec<Arrival> {
        let d = &self.s.data;
        batch
            .iter()
            .filter_map(|&i| {
                let a = self.get(i);
                let r = &d.rooms[a.target];
                if a.act != Travel || a.room == a.target || !r.outdoor || r.private || !self.on_foot(i) {
                    return None;
                }
                let leg = d.travel_leg(a.room, a.target, a.crossing);
                let points = leg.points();
                let &place = points.last()?;
                // The way of the last few metres of the walk.
                let before = points.iter().rev().find(|p| (p[0] - place[0]).hypot(p[1] - place[1]) > 1.5)?;
                let (dx, dy) = (place[0] - before[0], place[1] - before[1]);
                let run = dx.hypot(dy);
                Some(Arrival {
                    who: i,
                    from: a.room,
                    room: a.target,
                    place,
                    heading: [dx / run, dy / run],
                    grade: ((place[2] - before[2]) / run) as f32,
                })
            })
            .collect()
    }

    /// After everyone due this minute has gone on to the next thing:
    /// someone who walked into a place out of doors and someone who has
    /// just set out from it the way they came pass each other at the
    /// lane's end. If either has an armful it may not get through; and
    /// packed snow can take the feet from under an armful with nobody
    /// near at all.
    pub(crate) fn spill_on_arrival(&mut self, came: &[Arrival]) {
        let now = self.s.clock.now;
        for c in came {
            if now < self.s.spills.last + APART && self.s.spills.last > 0 {
                return;
            }
            let i = c.who;
            // Whoever is setting out the other way along the same lane.
            let leaving = (0..self.agents.len()).find(|&j| {
                let b = self.get(j);
                j != i && b.act == Travel && b.start == now && b.room == c.room && b.target == c.from && self.on_foot(j)
            });
            // The one with the bigger armful is the one who drops it.
            let full = |x: Id| {
                let a = self.get(x);
                if a.carrying.is_some() || a.carried.is_some() || self.spills_lately(x) { 0 } else { self.armful(x) }
            };
            let (carrier, other, heading) = match leaving {
                Some(j) if full(j) > full(i) => (j, Some(i), [-c.heading[0], -c.heading[1]]),
                _ => (i, leaving, c.heading),
            };
            let armful = full(carrier);
            if armful < 2 {
                continue;
            }
            let (weather, d) = (self.weather(), &self.s.data);
            let dark = {
                let light = self.daylight();
                let minute = (now % 1440) as u32;
                light.sunrise.zip(light.sunset).is_some_and(|(up, down)| minute < up || minute > down)
            };
            // In a thousand, for this passing.
            let mut bump = 0u64;
            if let Some(j) = other {
                bump = 60;
                if armful >= BLIND {
                    bump *= 3;
                }
                if dark {
                    bump = bump * 3 / 2;
                }
                if weather.precip || weather.wind_kmh >= 40 {
                    bump = bump * 3 / 2;
                }
                if d.people[carrier].age <= 12 || d.people[j].age <= 12 {
                    bump *= 2;
                }
            }
            let ice = if self.town_snow_cm() >= 3. && carrier == i { 10 + 5 * armful.min(6) as u64 } else { 0 };
            let roll = draw(self.s.seed, carrier * 29 + 17, now) % 1000;
            let why = if roll < ice {
                Why::Ice
            } else if roll < ice + bump {
                Why::Bump
            } else {
                continue;
            };
            let place = Arrival { who: carrier, from: c.from, room: c.room, place: c.place, heading, grade: c.grade };
            self.spill_with(carrier, other, other.is_some(), why, &place, &[], false);
        }
    }

    /// Once bitten: nobody is that careless twice in a fortnight.
    fn spills_lately(&self, i: Id) -> bool {
        let now = self.s.clock.now;
        self.s.spills.all.iter().any(|s| s.who == i && now < s.at + CAREFUL)
    }

    /// The delivery bot knocked somebody with their arms full.
    pub fn spill_by_bot(&mut self, who: Id, floored: bool, place: [f64; 3], heading: [f64; 2]) -> Option<u32> {
        if !self.on_foot(who) || self.armful(who) == 0 || self.spill_of(who).is_some() {
            return None;
        }
        let room = self.get(who).room;
        let came = Arrival { who, from: room, room, place, heading, grade: 0. };
        let before = self.s.spills.next;
        self.spill_with(who, None, false, Why::Bot, &came, &[], floored);
        (self.s.spills.next > before).then_some(before)
    }

    #[allow(clippy::too_many_arguments)]
    fn spill_with(
        &mut self,
        i: Id,
        other: Option<Id>,
        meeting: bool,
        why: Why,
        came: &Arrival,
        standing: &[Id],
        bot_floored: bool,
    ) {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let serial = self.s.spills.next;
        let chance = |salt: usize| draw(seed, i * 31 + salt, now + u64::from(serial)) % 100;
        let d = &self.s.data;
        let (me, them) = (&d.people[i], other.map(|j| &d.people[j]));
        let armful = self.armful(i);
        let weather = self.weather();
        let room = came.room;

        // What each body takes: the closing speed, shared by their weights.
        let pace = |p: &Person| if p.age <= 12 { RUN } else if weather.precip { WALK + 0.6 } else { WALK };
        let (mut jolt, mut down, mut fault) = ([0_f32; 2], [false; 2], Fault::Nobody);
        match why {
            Why::Ice => {
                // The feet go forward and the rest sits down.
                jolt[0] = 3.4;
                down[0] = true;
                if other.is_some() {
                    // A paw thrown out catches the nearest sleeve.
                    jolt[1] = 0.9;
                }
            }
            Why::Bot => {
                jolt[0] = if bot_floored { 3.4 } else { 1.2 };
                down[0] = bot_floored;
            }
            Why::Bump => {
                let them = them.expect("a bump has two in it");
                let (mine, theirs) = (pace(me), if meeting { pace(them) } else { 0. });
                let closing = mine + theirs * 0.7;
                let (m, n) = (mass(me.age), mass(them.age));
                // A shoulder, not square on, and bodies are not billiard balls.
                let share = 0.7 * 1.3 * closing / (m + n);
                jolt = [share * n, share * m];
                down = [jolt[0] >= floors(me.age), jolt[1] >= floors(them.age)];
                fault = if theirs > mine {
                    Fault::Other
                } else if armful < BLIND {
                    Fault::Nobody
                } else {
                    Fault::Carrier
                };
            }
        }

        // What leaves the arms: more the harder the knock, all of it in a
        // fall, and a fall shakes half of what was in the bag out after it.
        let stores = self.carried_stores(i);
        let mut units: Vec<Id> = stores.iter().flat_map(|&(item, n)| std::iter::repeat_n(item, n)).collect();
        // Shuffle by the draw, so which things were on top is not the
        // order of the item table.
        for k in (1..units.len()).rev() {
            let swap = (draw(seed, i * 7 + k, now) % (k as u64 + 1)) as usize;
            units.swap(k, swap);
        }
        let bagged = units.len() - armful;
        let dropped = if down[0] {
            armful + bagged / 2
        } else {
            ((armful as f32 * (0.45 + 0.5 * jolt[0])).round() as usize).clamp(1, armful.max(1))
        }
        .min(units.len());
        if dropped == 0 {
            return;
        }
        units.truncate(dropped);

        // Who stoops. The one walked into helps unless they have reason
        // not to; a bystander who cares for the place comes over.
        let bond = |x: Id, y: Id| self.get(x).bonds.get(&y).map_or((0, 0, false), |b| (b.trust, b.rivalry, b.feud.is_some()));
        let helped = other.is_some_and(|j| {
            let (trust, rivalry, feud) = bond(j, i);
            let kind = d.people[j].community + trust * 2 - rivalry * 3;
            !down[1] && !feud && (fault == Fault::Other || kind + (chance(3) as i32) / 2 >= 68)
        });
        let helpers: Vec<Id> = standing
            .iter()
            .copied()
            .filter(|&j| Some(j) != other && d.people[j].community >= 60 && !bond(j, i).2)
            .take(1)
            .collect();
        let mut pickers = vec![i];
        pickers.extend(other.filter(|_| helped));
        pickers.extend(helpers.iter().copied());

        // What becomes of each thing. The walk is drawn flat; the lane's
        // fall is the ground's own, over the last few metres of it.
        let grade = {
            let ground = crate::geography::ground::Ground::new(seed, d);
            let (here, back) = (came.place, [came.place[0] - came.heading[0] * 4., came.place[1] - came.heading[1] * 4.]);
            ((ground.height(here[0], here[1]) - ground.height(back[0], back[1])) / 4.) as f32
        };
        let grade = if came.grade.abs() > grade.abs() { came.grade } else { grade };
        let downhill = grade.abs() >= STEEP;
        let goods: Vec<Loose> = units
            .iter()
            .enumerate()
            .map(|(k, &item)| {
                let key = d.items[item].key.as_str();
                let luck = chance(40 + k * 3);
                let fate = match shape(key) {
                    _ if breaks(key) && luck < if down[0] { 55 } else { 30 } => Fate::Broke,
                    Shape::Round if downhill && luck >= 100 - if pickers.len() > 1 { 25 } else { 55 } => Fate::Rolled,
                    Shape::Sack if luck < if down[0] { 35 } else { 10 } => Fate::Burst,
                    _ if other.is_some() && luck >= 86 && matches!(key, "smoked-fish" | "dried-kelp" | "salad-greens" | "fresh-basil") => {
                        Fate::Trodden
                    }
                    Shape::Light if weather.wind_kmh >= 35 && luck < 60 => Fate::Blown,
                    _ => Fate::Saved(pickers[k % pickers.len()]),
                };
                Loose { item, fate }
            })
            .collect();
        

        // Someone who cost a neighbour a thing, and has one to spare.
        let d = &self.s.data;
        let amends = other
            .filter(|&j| fault != Fault::Carrier && d.people[j].age > 12 || helped && d.people[j].community >= 70)
            .and_then(|j| {
                let home = d.people[j].home;
                goods
                    .iter()
                    .filter(|g| g.fate.lost())
                    .map(|g| g.item)
                    .find(|&item| self.stores_of(home, item) >= 2)
                    .map(|item| Amends { by: j, item, left: None })
            });

        // The account, and what was said.
        let place = d.rooms[room].spoken();
        let (name, theirs) = (me.name.clone(), them.map(|p| p.name.clone()));
        let what = listed(d, goods.iter().map(|g| g.item));
        let mut detail = match (why, &theirs) {
            (Why::Ice, _) => format!(
                "{name} came into {place} with {} and the packed snow took both feet at once.",
                if armful >= BLIND { "the shopping up to the chin" } else { "an armful of shopping" }
            ),
            (Why::Bot, _) => format!("The delivery bot drove into {name} in {place}, arms full of shopping."),
            (Why::Bump, Some(them)) if fault == Fault::Other => {
                format!("{them} came round the end of {place} at a run and straight into {name}, who had an armful of shopping.")
            }
            (Why::Bump, Some(them)) if armful >= BLIND => {
                format!("{name} came round the end of {place} with the shopping stacked to the chin, just as {them} came the other way.")
            }
            (Why::Bump, Some(them)) => {
                format!("{name} and {them} met at the end of {place}, {} with an armful of shopping and nowhere to put it.", first(&name))
            }
            (Why::Bump, None) => unreachable!(),
        };
        if down[0] && why != Why::Ice {
            write!(detail, " {} went down.", first(&name)).unwrap();
        }
        if let Some(them) = theirs.as_deref().filter(|_| down[1]) {
            write!(detail, " {} sat down in the road.", first(them)).unwrap();
        }
        write!(detail, " Down went {what}.").unwrap();
        for (fate, one, many) in [
            (Fate::Broke, "broke", "broke"),
            (Fate::Burst, "split", "split"),
            (Fate::Rolled, "rolled away down the lane", "rolled away down the lane"),
            (Fate::Blown, "went off on the wind", "went off on the wind"),
            (Fate::Trodden, "was trodden flat", "were trodden flat"),
        ] {
            let gone: Vec<Id> = goods.iter().filter(|g| g.fate == fate).map(|g| g.item).collect();
            if !gone.is_empty() {
                let mut text = listed(d, gone.iter().copied());
                if let Some(rest) = text.strip_prefix("a ") {
                    text = format!("The {rest}");
                } else {
                    text = format!("{}{}", text[..1].to_uppercase(), &text[1..]);
                }
                write!(detail, " {text} {}.", if gone.len() == 1 { one } else { many }).unwrap();
            }
        }
        let lost_word = goods.iter().find(|g| g.fate.lost()).map(|g| word(d, g.item));
        let top = word(d, goods[0].item);
        let pick = (chance(9) % 3) as usize;
        let mut said: Vec<Line> = vec![];
        let mut say = |who: Id, text: String| said.push(Line { who, text });
        match (why, other, fault) {
            (Why::Ice, Some(j), _) => {
                say(i, ["Don't. Don't say anything.", "It's the packed bit. Every winter, the packed bit.", "I meant to do that."][pick].into());
                say(j, ["I wasn't going to.", "You went down like a sack of salt.", "You did not."][pick].into());
            }
            (Why::Ice, None, _) => {
                say(i, ["Nobody saw that.", "Every winter. The same packed bit.", "Well. That's the eggs I didn't buy."][pick].into());
            }
            (Why::Bot, ..) => {
                say(i, ["Oi! That was supper, you tin menace!", "Look where you're rolling!", "Who's driving that thing?"][pick].into());
            }
            (Why::Bump, Some(j), Fault::Other) => {
                say(j, ["Oh no. Oh no, your shopping.", "I didn't see you! Is it all right?", "Sorry! Sorry. I was going too fast."][pick].into());
                say(
                    i,
                    match lost_word {
                        Some(w) => format!("That was the {w}."),
                        None => ["Nothing broken. Slow down, will you.", "It'll live. Pick that up.", "Mind where you put your feet now."][pick].into(),
                    },
                );
            }
            (Why::Bump, Some(j), _) => {
                say(
                    i,
                    [
                        format!("Sorry! I couldn't see over the {top}."),
                        "Was that you? I had it stacked up to my eyes.".to_string(),
                        format!("Sorry. Sorry. Mind the {top}, it's by your foot."),
                    ][pick]
                        .clone(),
                );
                say(
                    j,
                    if helped {
                        ["Stand still. I'll get that one.", "No harm. Hold out your arms.", "You want a bag. Here, I've got it."][pick].into()
                    } else {
                        ["You could carry less. Or look.", "That's my foot you're standing on.", "Two trips. It's not far."][pick].into()
                    },
                );
            }
            (Why::Bump, None, _) => {}
        }
        for g in goods.iter().filter(|g| g.fate.lost()) {
            self.edit(i).inventory[g.item].count -= 1;
        }
        let event = self.log(i, SYSTEM, "spilled the shopping", other, detail, Payload::Spill { serial }, vec![]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }

        // Nobody's own day is rewritten for it. The picture keeps them in
        // the lane until it is picked up; the island only says when.
        let minutes = 2 + (goods.len() as u64).div_ceil(4).min(2);
        let first_name = first(&name).to_string();
        self.remember(i, event, format!("My shopping went all over {place}."));
        if let Some(j) = other {
            self.remember(j, event, format!("{first_name}'s shopping went all over {place} and I was in it."));
        }
        self.s.spills.next += 1;
        self.s.spills.last = now;
        self.s.spills.all.push(Spill {
            serial,
            event,
            closed: None,
            who: i,
            other,
            room,
            place: came.place,
            heading: came.heading,
            grade,
            at: now,
            until: now + minutes,
            why,
            fault,
            meeting,
            jolt,
            down,
            armful,
            goods,
            helped,
            helpers,
            amends,
        });
        if self.s.spills.all.len() > KEPT {
            self.s.spills.all.remove(0);
        }
    }

    /// Each minute: a spill that has been picked up is closed, with what
    /// was said over it; a thing owed is left on the step.
    pub(crate) fn update_spills(&mut self) {
        let now = self.s.clock.now;
        for k in 0..self.s.spills.all.len() {
            let s = &self.s.spills.all[k];
            if s.closed.is_none() && now >= s.until {
                self.close_spill(k);
            }
            let s = &self.s.spills.all[k];
            if let Some(Amends { by, item, left: None }) = s.amends
                && s.closed.is_some()
                && now >= s.at + 90
            {
                if now > s.at + 3 * 1440 {
                    self.s.spills.all[k].amends = None;
                    continue;
                }
                let home = self.s.data.people[by].home;
                let a = self.get(by);
                if a.room != home || a.act == Sleep || a.end != now && a.act != Rest {
                    continue;
                }
                self.leave_on_step(k, by, item);
            }
        }
    }

    fn close_spill(&mut self, k: usize) {
        let s = self.s.spills.all[k].clone();
        let d = &self.s.data;
        let name = |i: Id| first(&d.people[i].name).to_string();
        let (who, place) = (name(s.who), d.rooms[s.room].spoken());
        let lost: Vec<Id> = s.lost().map(|g| g.item).collect();
        let saved = s.goods.len() - lost.len();
        let helper = s.other.filter(|_| s.helped).or(s.helpers.first().copied());
        let mut detail = match (helper, saved) {
            (_, 0) => format!("There was nothing left in {place} worth picking up."),
            (Some(h), _) => format!("{} got down and helped {who} pick it up.", name(h)),
            (None, _) => format!("{who} picked it all up alone."),
        };
        if lost.is_empty() {
            write!(detail, " {who} went on with everything.").unwrap();
        } else {
            write!(detail, " {who} went on {} short.", listed(d, lost.iter().copied())).unwrap();
        }
        let pick = (draw(self.s.seed, s.who * 37 + 3, s.at) % 3) as usize;
        let mut said: Vec<Line> = vec![];
        let lost_word = lost.first().map(|&item| word(d, item));
        let rolled = s.goods.iter().any(|g| g.fate == Fate::Rolled);
        match (helper, lost_word) {
            (Some(h), None) => {
                said.push(Line { who: s.who, text: ["All there. Thank you.", "That's the lot. You needn't have.", "Nothing gone. I owe you."][pick].into() });
                said.push(Line { who: h, text: ["Two trips next time.", "Get a bag. Everybody has a bag.", "You'd have done it for me."][pick].into() });
            }
            (Some(h), Some(w)) => {
                said.push(Line {
                    who: s.who,
                    text: if rolled {
                        format!("One {w} short. It'll be in the harbour by now.")
                    } else {
                        format!("That was the last {w} on the shelf.")
                    },
                });
                said.push(Line {
                    who: h,
                    text: if s.amends.is_some_and(|a| a.by == h) {
                        "I'll bring you one of ours.".to_string()
                    } else if rolled {
                        "Somebody's getting it free off the tide.".to_string()
                    } else {
                        "The gulls will have that clean by dark.".to_string()
                    },
                });
            }
            (None, Some(w)) => said.push(Line {
                who: s.who,
                text: [format!("Well. No {w} this week."), format!("That was the {w}. Of course it was."), format!("Goodbye, {w}.")][pick].clone(),
            }),
            (None, None) => {}
        }
        let event = self.log(s.who, SYSTEM, "picked it up", helper, detail, Payload::Spill { serial: s.serial }, vec![s.event]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        self.s.spills.all[k].closed = Some(event);
        let place = self.s.data.rooms[s.room].spoken();
        // What it leaves between them.
        for h in s.pickers().into_iter().skip(1) {
            for (x, y, by) in [(s.who, h, 3), (h, s.who, 1)] {
                if let Some(b) = self.edit(x).bonds.get_mut(&y) {
                    b.trust = (b.trust + by).min(40);
                    b.familiar += 1;
                }
            }
            let carrier = self.name(s.who);
            self.remember(h, event, format!("I helped {} pick up their shopping in {place}.", first(&carrier)));
        }
        if let Some(h) = helper {
            let helper = self.name(h);
            self.remember(s.who, event, format!("{} got down in {place} and helped me pick up my shopping.", first(&helper)));
        }
        if let Some(j) = s.other.filter(|_| !s.helped) {
            // Walked on, or stood and watched.
            let (holder, by) = match s.fault {
                Fault::Carrier => (j, 1),
                _ => (s.who, 2),
            };
            let against = if holder == j { s.who } else { j };
            if let Some(b) = self.edit(holder).bonds.get_mut(&against) {
                b.trust = (b.trust - by).max(-40);
            }
        }
    }

    /// One out of the giver's own stores, onto the other's shelf, with no
    /// note.
    fn leave_on_step(&mut self, k: usize, by: Id, item: Id) {
        let s = self.s.spills.all[k].clone();
        let (from, to) = (self.s.data.people[by].home, self.s.data.people[s.who].home);
        if self.stores_of(from, item) < 2 || self.draw_stores(from, item, 1).is_none() {
            self.s.spills.all[k].amends = None;
            return;
        }
        if self.stow_stores(to, item, 1) > 0 {
            // No room on their shelf: it goes back where it came from.
            self.stow_stores(from, item, 1);
            self.s.spills.all[k].amends = None;
            return;
        }
        let d = &self.s.data;
        let (giver, whom) = (d.people[by].name.clone(), d.people[s.who].name.clone());
        let (one, _) = noun(d, item);
        let detail = format!(
            "{giver} left {one} on {}'s step, for the one that went in {}. No note.",
            first(&whom),
            d.rooms[s.room].spoken()
        );
        let now = self.s.clock.now;
        let event = self.log(by, SYSTEM, "made it good", Some(s.who), detail, Payload::Spill { serial: s.serial }, vec![s.closed.unwrap_or(s.event)]);
        self.s.spills.all[k].amends = Some(Amends { by, item, left: Some((now, event)) });
        for (x, y, by) in [(s.who, by, 4), (by, s.who, 1)] {
            if let Some(b) = self.edit(x).bonds.get_mut(&y) {
                b.trust = (b.trust + by).min(40);
            }
        }
        let what = one.clone();
        self.remember(s.who, event, format!("{} left {what} on my step after the one I lost. No note.", first(&giver)));
        self.remember(by, event, format!("I left {what} on {}'s step. It seemed only right.", first(&whom)));
    }

    /// The Chronicle's account of each spill that came to something.
    pub fn spill_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.s
            .spills
            .all
            .iter()
            .filter(|s| s.closed.is_some() && s.worth_telling())
            .filter_map(|s| {
                let name = |i: Id| first(&d.people[i].name).to_string();
                let (who, place) = (name(s.who), d.rooms[s.room].spoken());
                let mut cited = vec![s.event];
                let mut story = String::new();
                let tell = |event: u64, story: &mut String| {
                    if let Some(e) = self.s.event(event) {
                        if !story.is_empty() {
                            story.push(' ');
                        }
                        story.push_str(&e.detail);
                        for line in &e.said {
                            write!(story, " “{}”", line.text).unwrap();
                        }
                    }
                };
                tell(s.event, &mut story);
                if story.is_empty() {
                    return None;
                }
                let mut last = s.event;
                if let Some(closed) = s.closed {
                    cited.push(closed);
                    tell(closed, &mut story);
                    last = closed;
                }
                let made_good = s.amends.and_then(|a| a.left.map(|(_, event)| (a.by, event)));
                if let Some((_, event)) = made_good {
                    cited.push(event);
                    tell(event, &mut story);
                    last = event;
                }
                let lost: Vec<Id> = s.lost().map(|g| g.item).collect();
                let headline = match (made_good, s.why, s.other) {
                    (Some((by, _)), ..) => format!("{} cost {who} {} and left another on the step", name(by), noun(d, s.amends?.item).0),
                    (_, Why::Ice, _) => format!("{who} sat down in the snow with the shopping"),
                    (_, Why::Bot, _) => format!("The bot put {who}'s shopping all over {place}"),
                    (_, _, Some(j)) if s.down[1] => format!("{who}'s shopping put {} on the ground", name(j)),
                    (_, _, Some(j)) if s.fault == Fault::Other => format!("{} ran into {who} and the shopping", name(j)),
                    (_, _, Some(j)) if !lost.is_empty() => format!("{who} walked into {} and lost {}", name(j), listed(d, lost.iter().copied())),
                    _ => format!("{who}'s shopping went all over {place}"),
                };
                if !story.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) && !place.to_lowercase().contains(needle) {
                    return None;
                }
                let mut people = vec![s.who];
                people.extend(s.other);
                people.extend(s.helpers.iter().copied().filter(|h| Some(*h) != s.other));
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                let day = self.s.event(last).map_or(s.at, |e| e.time) / 1440;
                Some(Told {
                    opening: s.event,
                    last,
                    day,
                    category: "On the lane",
                    headline,
                    story: crate::stories::brief(&story, &names),
                    cited,
                    people,
                    rooms: vec![s.room],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_island_drops_only_what_it_was_carrying() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut seen = 0;
        let mut closed = 0;
        for minute in 0..9 * 1440 {
            sim.advance(minute);
            let n = sim.spills().len();
            if n > seen {
                let s = sim.spills()[n - 1].clone();
                let d = &sim.state().data;
                println!(
                    "spill {} at minute {} in {} at {:?}: {} ({}) and {:?}, {:?} {:?}, down {:?}, jolt {:?}, grade {:.3}, helped {} +{:?}, goods {:?}",
                    s.serial,
                    s.at,
                    d.rooms[s.room].name,
                    s.place,
                    d.people[s.who].name,
                    d.people[s.who].age,
                    s.other.map(|j| (d.people[j].name.as_str(), d.people[j].age)),
                    s.why,
                    s.fault,
                    s.down,
                    s.jolt,
                    s.grade,
                    s.helped,
                    s.helpers,
                    s.goods.iter().map(|g| (d.items[g.item].key.as_str(), g.fate)).collect::<Vec<_>>()
                );
                assert_eq!(s.at, minute);
                assert!(s.until > s.at);
                assert!(s.armful >= 2 && !s.goods.is_empty());
                // Whoever picks a thing up is one of the people stooping.
                let pickers = s.pickers();
                assert!(s.goods.iter().all(|g| match g.fate {
                    Fate::Saved(by) => pickers.contains(&by),
                    _ => true,
                }));
                seen = n;
            }
            closed = sim.spills().iter().filter(|s| s.closed.is_some()).count();
        }
        assert!(seen >= 1, "nine days of shopping and only {seen} armfuls went down");
        assert!(closed + 1 >= seen);
    }

    #[test]
    fn a_child_at_a_run_bounces_off_a_grown_wolf() {
        // The closing speed shared by their weights: the light one takes
        // most of it.
        let (child, adult) = (mass(8), mass(30));
        let share = 0.7 * 1.3 * (WALK + RUN * 0.7) / (child + adult);
        let (on_adult, on_child) = (share * child, share * adult);
        assert!(on_child >= floors(8) && on_adult < floors(30), "{on_child} {on_adult}");
        // Two adults at a walk only stagger.
        let both = 0.7 * 1.3 * WALK / (adult + adult) * adult;
        assert!(both < floors(70));
    }

    #[test]
    fn things_are_named_as_they_would_be_said() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.state().data;
        let (jar, tin) = (d.item_id("berry-preserve").unwrap(), d.item_id("luncheon-meat").unwrap());
        assert_eq!(listed(d, [jar, tin, tin].into_iter()), "a jar of berry preserve and two tins of luncheon meat");
        assert_eq!(shape("luncheon-meat"), Shape::Round);
        assert!(breaks("berry-preserve") && !breaks("rice"));
    }
}
