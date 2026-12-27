//! Passing on the lane.
//!
//! Two people walking the same stretch opposite ways meet somewhere along
//! it. Nothing is arranged: the island only works out, from when each set
//! out and how long each takes, the minute and the place where they come
//! level. What each then does is their own, and it is read off what is
//! between the two: nothing at all for a stranger, a look for a face seen
//! before, a nod, a hand lifted, or stopping in the road; and for somebody
//! they have fallen out with, a sudden interest in the far side of it.
//!
//! The two sides are decided apart, so they need not agree. A hand goes up
//! and is not seen, because the other has shopping up to the chin, or the
//! rain in their face, or a bad day behind them. That is kept: twice
//! unanswered, and the hand stays down next time, until the other one
//! lifts theirs first.
//!
//! It adds up over days. Two who have never spoken but keep meeting on
//! the same stretch begin to nod, and after some days of that one of them
//! says good morning, and they are acquainted from then on like anybody
//! else. Two friends with no dealing of any kind for a fortnight stop
//! being counted friends, without a quarrel and without anyone deciding
//! it; if they then meet on the lane, one may stop, and the other may too.
//!
//! What must stay true:
//! - A pass is only written for two residents who are both, at that
//!   minute, on foot on the same stretch going opposite ways.
//! - Nobody's day is rewritten for it. The picture (`sim_preview::passing`)
//!   plays the same two with the manners written here and decides nothing.
//! - Only a change between two people is an event; an ordinary nod is not.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "street";
/// How many passes the island keeps for the picture.
const KEPT: usize = 40;
/// Days of passing before a stranger may be nodded at, and days of nods
/// before one of them may speak.
const SEEN: u16 = 3;
const NODS: u8 = 1;
/// Greetings that go unanswered before the hand stays down.
const STUNG: u8 = 2;
/// Days without a dealing of any kind after which two friends are no
/// longer counted friends.
pub const DRIFT: u64 = 14;
/// The mood and the weariness that take someone's eyes off the road.
const SOUR: i32 = -100;
const WORN: i32 = 900;
/// How near the two must come for it to be a meeting, metres.
const NEAR: f64 = 5.;
/// What a pair keeps of what was written about them.
const LINES: usize = 8;

/// What one of the two does as they come level, coldest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Manner {
    /// Finds something to look at on the other side.
    Away,
    /// Walks by, eyes ahead.
    Blank,
    /// A look, and no more.
    Glance,
    Nod,
    /// A hand lifted without breaking step.
    Wave,
    /// Stops in the road and turns to them.
    Stop,
}

impl Manner {
    fn cooler(self) -> Manner {
        match self {
            Manner::Stop => Manner::Wave,
            Manner::Wave => Manner::Nod,
            Manner::Nod => Manner::Glance,
            other => other,
        }
    }
    /// Whether it is a greeting at all.
    pub fn greets(self) -> bool {
        self >= Manner::Nod
    }
}

/// Why someone gave less than they usually would.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Damper {
    #[default]
    None,
    /// Arms full.
    Load,
    /// Head down against rain or wind.
    Weather,
    /// A bad day behind them.
    Mood,
    Tired,
    /// On the way to a shift that has begun.
    Late,
    /// Greeted this one before and got nothing for it.
    Stung,
}

/// What a pass changed between the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Turn {
    /// Strangers who had only looked: one nodded and got a nod.
    FirstNod,
    /// Two who had only nodded: one spoke.
    FirstWord,
    /// A hand lifted and not seen.
    Unanswered,
    /// The hand that used to go up stayed down.
    GaveUp,
    /// The other lifted theirs first, and it was answered.
    Thawed,
    /// One of two who have fallen out tried, and got the side of a head.
    Cut,
    /// Friends who had not stopped for each other in a long while did.
    LongTime,
    /// Two who had drifted: one stopped, and so did the other.
    PickedUp,
    /// One stopped; the other kept walking.
    WalkedOn,
}

/// One meeting on the lane. `who[0]` set out first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pass {
    pub serial: u32,
    /// The minute they come level, and how far into it.
    pub at: Minute,
    #[serde(default)]
    pub frac: f32,
    /// The ends of the stretch: where `who[0]` came from and is going.
    pub from: Id,
    pub to: Id,
    /// Where they come level, and the way `who[0]` is walking (east, north).
    pub place: [f64; 3],
    pub heading: [f64; 2],
    pub who: [Id; 2],
    #[serde(default)]
    pub settled: bool,
    pub manner: [Manner; 2],
    #[serde(default)]
    pub damper: [Damper; 2],
    #[serde(default)]
    pub turn: Option<Turn>,
    #[serde(default)]
    pub event: Option<u64>,
}

impl Pass {
    /// Whether the two stand together a moment.
    pub fn stood(&self) -> bool {
        self.manner == [Manner::Stop; 2]
    }
}

/// How far two who have never been introduced have got.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    #[default]
    Strangers,
    Nodding,
    Speaking,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Written {
    event: u64,
    at: Minute,
    text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    said: Vec<Line>,
}

/// What the lane has seen of two people; the lower id is side 0.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pair {
    /// Days on which they have met on the lane, and the last of them.
    pub days: u16,
    pub last_day: u64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub stage: Stage,
    /// Days on which a nod was returned.
    #[serde(default, skip_serializing_if = "is_default")]
    pub nods: u8,
    /// Greetings each has given since the last one that was answered.
    #[serde(default, skip_serializing_if = "is_default")]
    pub unanswered: [u8; 2],
    /// The falling-out over which one of them was last cut.
    #[serde(default, skip_serializing_if = "is_default")]
    cut: u64,
    /// The dealings the two have had of every kind, as last counted, and
    /// when that count last grew.
    #[serde(default, skip_serializing_if = "is_default")]
    dealings: u32,
    #[serde(default, skip_serializing_if = "is_default")]
    dealt: Minute,
    /// Since when two former friends are not counted friends.
    #[serde(default, skip_serializing_if = "is_default")]
    pub lapsed: Option<Minute>,
    /// The last day they stopped for each other.
    #[serde(default, skip_serializing_if = "is_default")]
    stopped: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    written: Vec<Written>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Passings {
    #[serde(default)]
    pairs: BTreeMap<u64, Pair>,
    #[serde(default)]
    pub recent: Vec<Pass>,
    #[serde(default)]
    next: u32,
    /// The last day the friendships were looked over.
    #[serde(default)]
    swept: u64,
    #[serde(default)]
    pub lapses: u32,
}

impl Passings {
    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty() && self.next == 0 && self.swept == 0
    }
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

fn key(a: Id, b: Id) -> u64 {
    ((a.min(b) as u64) << 32) | a.max(b) as u64
}

fn unkey(k: u64) -> (Id, Id) {
    ((k >> 32) as Id, (k & 0xffff_ffff) as Id)
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn days(n: u64) -> String {
    match n {
        0 | 1 => "a day".into(),
        2..=12 => format!(
            "{} days",
            ["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"][n as usize - 2]
        ),
        _ => format!("{n} days"),
    }
}

impl Sim {
    /// The passes the island still remembers, oldest first; the newest
    /// may be a minute or two ahead of the clock and not yet settled.
    pub fn passes(&self) -> &[Pass] {
        &self.s.passings.recent
    }

    /// What the lane has seen of these two.
    pub fn lane_pair(&self, a: Id, b: Id) -> Option<&Pair> {
        self.s.passings.pairs.get(&key(a, b))
    }

    /// Friendships that lapsed for want of any dealing.
    pub fn lapses(&self) -> u32 {
        self.s.passings.lapses
    }

    fn afoot(&self, i: Id) -> bool {
        let a = self.get(i);
        a.act == Travel
            && a.room != a.target
            && a.end > a.start
            && self.active_resident(i).is_some_and(|p| p.machine.is_none() && p.born_at.is_none() && p.age >= 6)
            && self.shared_ride(i).is_none()
            && !self.in_truck(i)
            && self.spill_of(i).is_none()
    }

    /// After this minute's plans are under way: whoever has just set out
    /// along a stretch that somebody is already walking the other way
    /// will come level with them, and the island notes where and when.
    pub(crate) fn plan_passes(&mut self) {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let lane = |r: Id| {
            let room = &d.rooms[r];
            room.outdoor && !room.private && !matches!(room.portal, Portal::Sea | Portal::Ferry | Portal::Stairs)
        };
        let walkers: Vec<Id> = (0..self.agents.len())
            .filter(|&i| {
                let a = self.get(i);
                a.act == Travel && a.room != a.target && lane(a.room) && lane(a.target) && self.afoot(i)
            })
            .collect();
        let mut found: Vec<Pass> = vec![];
        for &j in &walkers {
            let b = self.get(j);
            if b.start != now {
                continue;
            }
            for &i in &walkers {
                let a = self.get(i);
                if i == j || a.room != b.target || a.target != b.room || a.crossing != b.crossing {
                    continue;
                }
                // Both set out this minute: count the pair once.
                if a.start == now && i > j {
                    continue;
                }
                let (si, di) = (a.start as f64, (a.end - a.start) as f64);
                let (sj, dj) = (b.start as f64, (b.end - b.start) as f64);
                // Where each has got to adds up to the whole stretch.
                let t = (1. + si / di + sj / dj) / (1. / di + 1. / dj);
                if t < now as f64 || t >= a.end.min(b.end) as f64 {
                    continue;
                }
                let (fi, fj) = ((t - si) / di, (t - sj) / dj);
                // Not in the crowd at either end.
                if !(0.06..=0.94).contains(&fi) {
                    continue;
                }
                let (leg_i, leg_j) = (d.travel_leg(a.room, a.target, a.crossing), d.travel_leg(b.room, b.target, b.crossing));
                if leg_i.length() < 12. {
                    continue;
                }
                let ((place, yaw), (other, _)) = (leg_i.sample(fi), leg_j.sample(fj));
                if (place[0] - other[0]).hypot(place[1] - other[1]) > NEAR {
                    continue;
                }
                let at = t.floor() as Minute;
                let busy = |x: Id| {
                    self.s.passings.recent.iter().chain(found.iter()).any(|p| p.who.contains(&x) && p.at + 1 >= at && !p.settled)
                };
                if busy(i) || busy(j) {
                    continue;
                }
                found.push(Pass {
                    serial: 0,
                    at,
                    frac: (t - t.floor()) as f32,
                    from: a.room,
                    to: a.target,
                    place,
                    heading: [yaw.cos(), yaw.sin()],
                    who: [i, j],
                    settled: false,
                    manner: [Manner::Blank; 2],
                    damper: [Damper::None; 2],
                    turn: None,
                    event: None,
                });
            }
        }
        for mut p in found {
            p.serial = self.s.passings.next;
            self.s.passings.next += 1;
            self.s.passings.recent.push(p);
        }
        let all = &mut self.s.passings.recent;
        if all.len() > KEPT {
            let extra = all.len() - KEPT;
            all.drain(..extra);
        }
    }

    /// Each minute: the two who have come level do what they do, and once
    /// a day the island looks over who is still a friend of whom.
    pub(crate) fn update_passes(&mut self) {
        let now = self.s.clock.now;
        for k in 0..self.s.passings.recent.len() {
            let p = &self.s.passings.recent[k];
            // A minute ahead, so the picture knows what is coming.
            if p.settled || p.at > now + 1 {
                continue;
            }
            let [i, j] = p.who;
            let (from, to) = (p.from, p.to);
            let on = |x: Id, a: Id, b: Id| {
                let w = self.get(x);
                w.room == a && w.target == b && self.afoot(x)
            };
            if p.at + 2 < now || !on(i, from, to) || !on(j, to, from) {
                // One of them never got there.
                self.s.passings.recent[k].settled = true;
                self.s.passings.recent[k].manner = [Manner::Blank; 2];
                continue;
            }
            self.settle_pass(k);
        }
        let day = now / 1440;
        if day > self.s.passings.swept && now % 1440 >= 240 {
            self.s.passings.swept = day;
            self.sweep_friendships();
        }
    }

    /// What `x` would give `y` on the lane, before anything damps it.
    fn lane_manner(&self, x: Id, y: Id, pair: &Pair, serial: u32) -> Manner {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let (me, them) = (&d.people[x], &d.people[y]);
        let roll = |salt: usize| draw(self.s.seed, x * 41 + salt, now + u64::from(serial) * 7) % 100;
        let outgoing = (me.social - 50) / 2;
        let kin = me.home == them.home || me.family.parents.contains(&y) || them.family.parents.contains(&x);
        match self.get(x).bonds.get(&y) {
            Some(b) if b.rift.is_some() || b.feud.is_some() => {
                // Whoever holds themselves in the wrong still tries.
                if b.feud.is_none() && b.rift.is_some_and(|r| r.blame == x) { Manner::Nod } else { Manner::Away }
            }
            Some(_) if kin => Manner::Wave,
            Some(b) if b.friends.is_some() || b.romance.is_some_and(|r| r.mutual) => Manner::Stop,
            Some(b) if pair.lapsed.is_some() => {
                // Someone who used to be a friend: a nod, or more.
                if (roll(3) as i32) < 30 + outgoing + b.trust { Manner::Stop } else { Manner::Nod }
            }
            Some(b) if b.trust < -5 => Manner::Glance,
            Some(b) if b.familiar >= 3 => Manner::Wave,
            Some(_) => Manner::Nod,
            None if kin => Manner::Wave,
            None => match pair.stage {
                Stage::Speaking => Manner::Wave,
                Stage::Nodding => {
                    if pair.nods >= NODS && (roll(5) as i32) < 25 + outgoing + 6 * i32::from(pair.nods) {
                        Manner::Wave
                    } else {
                        Manner::Nod
                    }
                }
                Stage::Strangers if pair.days >= SEEN => {
                    if (roll(7) as i32) < 12 + outgoing + 9 * i32::from(pair.days.min(8)) { Manner::Nod } else { Manner::Glance }
                }
                Stage::Strangers if pair.days >= 1 => Manner::Glance,
                Stage::Strangers => Manner::Blank,
            },
        }
    }

    /// What is in the way of `x` giving it.
    fn damper(&self, x: Id, y: Id, pair: &Pair) -> Damper {
        let a = self.get(x);
        let side = usize::from(x > y);
        let weather = self.weather();
        if pair.unanswered[side] >= STUNG {
            Damper::Stung
        } else if self.armful(x) > 0 || a.carrying.is_some() {
            Damper::Load
        } else if weather.precip || weather.wind_kmh >= 40 {
            Damper::Weather
        } else if a.emotion <= SOUR {
            Damper::Mood
        } else if a.target == self.s.data.people[x].job && self.on_shift(x) {
            Damper::Late
        } else if a.fatigue >= WORN {
            Damper::Tired
        } else {
            Damper::None
        }
    }

    fn settle_pass(&mut self, k: usize) {
        let now = self.s.clock.now;
        let day = now / 1440;
        let p = self.s.passings.recent[k].clone();
        let [i, j] = p.who;
        let pk = key(i, j);
        let mut pair = self.s.passings.pairs.get(&pk).cloned().unwrap_or_default();
        let side = |x: Id| usize::from(x == i.max(j));
        let new_day = pair.days == 0 || day > pair.last_day;

        // Each on their own.
        let mut manner = [self.lane_manner(i, j, &pair, p.serial), self.lane_manner(j, i, &pair, p.serial)];
        let usual = manner;
        let mut damper = [self.damper(i, j, &pair), self.damper(j, i, &pair)];
        for s in 0..2 {
            let m = manner[s];
            manner[s] = match (damper[s], m) {
                (Damper::None, m) => m,
                // Stacked to the eyes, nobody is seen at all; with less,
                // there is no hand to lift, though a friend still stops.
                (Damper::Load, m) if m.greets() && self.armful(p.who[s]) >= crate::spill::BLIND => Manner::Blank,
                (Damper::Load, Manner::Wave) => Manner::Nod,
                (Damper::Load, m) => m,
                (Damper::Weather, m) if m.greets() => {
                    let down = draw(self.s.seed, p.who[s] * 43 + 5, now) % 100 < 25;
                    if down { Manner::Blank } else { m.cooler() }
                }
                (Damper::Late, Manner::Stop) => Manner::Wave,
                (Damper::Late, m) => m,
                (Damper::Stung, m) if m.greets() => m.cooler(),
                // Somewhere else entirely.
                (Damper::Mood | Damper::Tired, m) if m.greets() => {
                    let lost = draw(self.s.seed, p.who[s] * 43 + 9, now) % 100 < 45;
                    if lost { Manner::Blank } else { m.cooler() }
                }
                (_, m) => m,
            };
            if manner[s] == m {
                damper[s] = Damper::None;
            }
        }
        // Then each answers what they are given. A stop is met with a
        // stop, a greeting from someone who only looked with a nod; nobody
        // answers who is turned away, or lost in their own day.
        for s in 0..2 {
            let (mine, theirs) = (manner[s], manner[1 - s]);
            let lost = mine == Manner::Blank && damper[s] != Damper::None;
            if mine == Manner::Away || lost {
                continue;
            }
            if theirs == Manner::Stop && mine >= Manner::Nod && !matches!(damper[s], Damper::Late | Damper::Weather | Damper::Stung) && usual[s] >= Manner::Wave {
                manner[s] = Manner::Stop;
            } else if theirs.greets() && mine < Manner::Nod && damper[s] == Damper::None {
                let warm = self.s.data.people[p.who[s]].social;
                if ((draw(self.s.seed, p.who[s] * 47 + 11, now) % 100) as i32) < 55 + warm / 2 {
                    manner[s] = Manner::Nod;
                }
            } else if theirs.greets() && damper[s] == Damper::Stung && mine < usual[s] {
                // The other went first this time.
                manner[s] = usual[s].min(Manner::Wave);
            }
        }

        // What it comes to.
        let d = &self.s.data;
        let name = |x: Id| first(&d.people[x].name).to_string();
        let lane = if d.rooms[p.to].name.len() <= d.rooms[p.from].name.len() { p.to } else { p.from };
        let place = d.rooms[lane].spoken();
        let (ni, nj) = (name(i), name(j));
        let bonded = self.get(i).bonds.contains_key(&j) && self.get(j).bonds.contains_key(&i);
        let friends = |sim: &Sim| sim.get(i).bonds.get(&j).is_some_and(|b| b.friends.is_some());
        let pick = (draw(self.s.seed, i * 53 + j, now) % 3) as usize;
        let hour = (now % 1440) / 60;
        let hello = match hour {
            4..=11 => "Morning",
            12..=16 => "Afternoon",
            _ => "Evening",
        };
        let mut turn = None;
        let mut gave_up = None;
        let mut text = String::new();
        let mut said: Vec<Line> = vec![];
        let mut say = |who: Id, line: String| said.push(Line { who, text: line });
        // The one who gave more, and the one who gave less.
        let (hi, lo) = if manner[0] >= manner[1] { (0, 1) } else { (1, 0) };
        let (x, y) = (p.who[hi], p.who[lo]);
        let (nx, ny) = (name(x), name(y));
        let why = |damper: Damper| match damper {
            Damper::Load => "had both arms full and could not see over it",
            Damper::Weather => "had a head down against the weather",
            Damper::Mood => "was somewhere else entirely",
            Damper::Tired => "was asleep on both feet",
            Damper::Late => "was late and looking at the ground",
            Damper::Stung => "kept walking",
            Damper::None => "walked on",
        };
        let rift = self.get(y).bonds.get(&x).and_then(|b| b.rift).map(|r| r.event);
        if !bonded && pair.stage == Stage::Strangers {
            if pair.days + 1 < SEEN {
                // Too soon to be anything.
            } else if manner[hi] == Manner::Nod && manner[lo] == Manner::Nod && usual[lo] < Manner::Nod {
                turn = Some(Turn::FirstNod);
                pair.stage = Stage::Nodding;
                write!(
                    text,
                    "{nx} and {ny} had passed each other by {place} on {} without a sign. Today {nx} nodded. {ny} nodded back.",
                    days(u64::from(pair.days))
                )
                .unwrap();
            } else if manner == [Manner::Nod; 2] {
                turn = Some(Turn::FirstNod);
                pair.stage = Stage::Nodding;
                write!(
                    text,
                    "{ni} and {nj} had passed each other by {place} on {} without a sign. Today both of them nodded at once.",
                    days(u64::from(pair.days))
                )
                .unwrap();
            }
        } else if !bonded && pair.stage == Stage::Nodding {
            if manner[hi] == Manner::Wave && manner[lo].greets() {
                turn = Some(Turn::FirstWord);
                pair.stage = Stage::Speaking;
                write!(text, "{nx} and {ny} had been nodding by {place} for {}. Today {nx} said something.", days(u64::from(pair.days))).unwrap();
                match pick {
                    0 => {
                        say(x, format!("{hello}."));
                        say(y, format!("{hello}. I was beginning to think you couldn't."));
                    }
                    1 => {
                        say(x, "We keep doing this.".into());
                        say(y, format!("We do. {ny}."));
                        say(x, format!("{nx}."));
                    }
                    _ => {
                        say(x, format!("{hello}. I don't know your name and it's got silly."));
                        say(y, format!("{ny}. It had, a bit."));
                    }
                }
            } else if new_day && manner == [Manner::Nod; 2] {
                pair.nods = pair.nods.saturating_add(1);
            }
        } else if bonded {
            let answered = manner[lo].greets();
            let stale = pair.dealt > 0 && now.saturating_sub(pair.dealt) >= 7 * 1440;
            if let Some(since) = pair.lapsed.filter(|_| manner[hi] == Manner::Stop) {
                let gone = days((now.saturating_sub(since)) / 1440 + DRIFT);
                if manner[lo] == Manner::Stop {
                    turn = Some(Turn::PickedUp);
                    write!(text, "{nx} stopped in the road by {place} for {ny}. They had not had a word for each other in {gone}. {ny} stopped too.").unwrap();
                    say(x, ["It's been an age.", "Is it you? I'd forgotten your face.", "I keep meaning to come by."][pick].into());
                    say(y, ["It has. Come by. I mean it this time.", "You hadn't. Nor had I.", "So do I. One of us should."][pick].into());
                } else {
                    turn = Some(Turn::WalkedOn);
                    write!(text, "{nx} stopped in the road by {place} for {ny}, after {gone} of nothing. {ny} {}.", match manner[lo] {
                        Manner::Wave => "lifted a hand and kept walking",
                        Manner::Nod => "nodded and kept walking",
                        _ => why(damper[lo]),
                    })
                    .unwrap();
                    say(x, ["Another time, then.", "Right. Well.", "…Good to see you too."][pick].into());
                }
            } else if manner[hi] >= Manner::Nod && manner[lo] == Manner::Away && rift.is_some_and(|r| r != pair.cut) {
                turn = Some(Turn::Cut);
                pair.cut = rift.unwrap_or(0);
                write!(text, "{nx} tried a nod at {ny} by {place}. {ny} found something to look at on the other side of it.").unwrap();
            } else if manner[hi] >= Manner::Wave && !answered && manner[lo] != Manner::Away {
                pair.unanswered[side(x)] = pair.unanswered[side(x)].saturating_add(1);
                if pair.unanswered[side(x)] == 1 {
                    turn = Some(Turn::Unanswered);
                    write!(text, "{nx} lifted a hand to {ny} by {place}. {ny} {} and never saw it.", why(damper[lo])).unwrap();
                    say(x, ["Right.", format!("…{hello}, then.").as_str(), "I'll just put that down."][pick].into());
                }
            } else if let Some(s) = (0..2).find(|&s| {
                damper[s] == Damper::Stung && usual[s] >= Manner::Wave && manner[s] < Manner::Wave && pair.unanswered[side(p.who[s])] == STUNG
            }) {
                // Counted once: the day the hand first stays down.
                let (a, b) = (name(p.who[s]), name(p.who[1 - s]));
                pair.unanswered[side(p.who[s])] = STUNG + 1;
                turn = Some(Turn::GaveUp);
                gave_up = Some(s);
                write!(text, "{a} used to lift a hand to {b} by {place}. It went unseen twice. Today {a} kept it down.").unwrap();
            } else if manner[0].greets() && manner[1].greets() {
                // Whoever had given up, and was greeted first.
                let thawed = (0..2).find(|&s| pair.unanswered[side(p.who[s])] > STUNG);
                if let Some(s) = thawed {
                    let (a, b) = (name(p.who[s]), name(p.who[1 - s]));
                    turn = Some(Turn::Thawed);
                    write!(text, "{b} lifted a hand first by {place} this time, and {a}, who had given up, lifted one back.").unwrap();
                    say(p.who[1 - s], ["I've been walking past you, haven't I.", "Don't look like that. I see you.", format!("{hello}, {a}. Properly, this time.").as_str()][pick].into());
                    say(p.who[s], ["A bit.", "I'd stopped expecting it.", format!("{hello}.").as_str()][pick].into());
                } else if manner == [Manner::Stop; 2] && stale && friends(self) && pair.stopped + 7 <= day {
                    turn = Some(Turn::LongTime);
                    write!(text, "{ni} and {nj} stopped for each other by {place}. It had been {}.", days(now.saturating_sub(pair.dealt) / 1440)).unwrap();
                    say(i, ["Where have you been?", "You've got thinner. Or I've got shorter.", "I thought you'd moved."][pick].into());
                    say(j, ["Here. Where have you been?", "Neither. Walk with me a bit.", "To where? It's an island."][pick].into());
                }
                for s in 0..2 {
                    pair.unanswered[s] = 0;
                }
            }
        }
        if new_day {
            pair.days = pair.days.saturating_add(1);
            pair.last_day = day;
        }

        // What it leaves between them.
        let stood = manner == [Manner::Stop; 2];
        let event = turn.map(|turn| {
            let kind = match turn {
                Turn::FirstNod => "first nod",
                Turn::FirstWord => "first word",
                Turn::Unanswered => "not seen",
                Turn::GaveUp => "kept the hand down",
                Turn::Thawed => "went first",
                Turn::Cut => "looked away",
                Turn::LongTime => "stopped after a while",
                Turn::PickedUp => "picked up again",
                Turn::WalkedOn => "walked on",
            };
            let event = self.log(x, SYSTEM, kind, Some(y), text.clone(), Payload::Pass { serial: p.serial }, vec![]);
            if let Some(e) = self.s.event_mut(event) {
                e.said = said.clone();
            }
            event
        });
        let mut trust = [0i32; 2];
        match turn {
            Some(Turn::FirstWord) => {
                for (a, b) in [(i, j), (j, i)] {
                    let bond = self.edit(a).bonds.entry(b).or_default();
                    bond.familiar += 1;
                    bond.trust = (bond.trust + 2).min(40);
                    bond.cause = event.unwrap_or(0);
                }
                let (a, b) = (self.name(x), self.name(y));
                self.remember(x, event.unwrap(), format!("I finally said good morning to {}, after all those days of nodding.", first(&b)));
                self.remember(y, event.unwrap(), format!("{} spoke to me on the lane at last. We had only ever nodded.", first(&a)));
            }
            Some(Turn::Unanswered) => trust[hi] = -1,
            Some(Turn::GaveUp) => {
                let s = gave_up.unwrap_or(hi);
                trust[s] = -2;
                let b = self.name(p.who[1 - s]);
                self.remember(p.who[s], event.unwrap(), format!("I have stopped waving at {}. It was only ever me.", first(&b)));
            }
            Some(Turn::Thawed) => trust = [2, 2],
            Some(Turn::Cut) => self.edit(x).emotion -= 2,
            Some(Turn::WalkedOn) => trust[hi] = -1,
            Some(Turn::PickedUp) => {
                for (a, b) in [(i, j), (j, i)] {
                    let bond = self.edit(a).bonds.get_mut(&b).unwrap();
                    bond.friends = event;
                    bond.trust = bond.trust.max(10);
                    bond.cause = event.unwrap_or(0);
                    let other = self.name(b);
                    self.remember(a, event.unwrap(), format!("{} and I stopped in the road and are friends again. Nobody had fallen out.", first(&other)));
                }
                pair.lapsed = None;
                pair.dealt = now;
            }
            _ => {}
        }
        if stood && bonded && pair.stopped < day {
            // Standing a minute in the road is a dealing like any other.
            pair.stopped = day;
            for (a, b) in [(i, j), (j, i)] {
                if let Some(bond) = self.edit(a).bonds.get_mut(&b) {
                    bond.familiar += 1;
                    if bond.trust < 20 {
                        bond.trust += 1;
                    }
                }
            }
        }
        for s in 0..2 {
            if trust[s] != 0
                && let Some(bond) = self.edit(p.who[s]).bonds.get_mut(&p.who[1 - s])
            {
                bond.trust = (bond.trust + trust[s]).clamp(-40, 40);
            }
        }
        if let Some(event) = event {
            pair.written.push(Written { event, at: now, text, said });
            if pair.written.len() > LINES {
                pair.written.remove(0);
            }
        }
        self.s.passings.pairs.insert(pk, pair);
        let p = &mut self.s.passings.recent[k];
        p.settled = true;
        p.manner = manner;
        p.damper = damper;
        p.turn = turn;
        p.event = event;
    }

    /// Once a day: two friends who have had no dealing of any kind for a
    /// fortnight are not counted friends any more. Nobody decides it and
    /// nobody is told.
    fn sweep_friendships(&mut self) {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let mut lapse = vec![];
        let mut seen = vec![];
        let mut near = vec![];
        for x in 0..self.agents.len() {
            for (&y, b) in &self.get(x).bonds {
                if y <= x || y >= self.agents.len() {
                    continue;
                }
                let Some(back) = self.get(y).bonds.get(&x) else { continue };
                let (px, py) = (&d.people[x], &d.people[y]);
                let close = px.home == py.home
                    || px.family.parents.contains(&y)
                    || py.family.parents.contains(&x)
                    || b.romance.is_some()
                    || back.romance.is_some()
                    || px.machine.is_some()
                    || py.machine.is_some();
                if close {
                    // Under one roof, or courting: there is no drifting.
                    if let Some(pair) = self.s.passings.pairs.get(&key(x, y)).filter(|p| p.dealt > 0) {
                        let _ = pair;
                        near.push(key(x, y));
                    }
                    continue;
                }
                if b.friends.is_none() || back.friends.is_none() {
                    continue;
                }
                seen.push((x, y, b.familiar + back.familiar));
            }
        }
        for k in near {
            if let Some(pair) = self.s.passings.pairs.get_mut(&k) {
                pair.dealt = 0;
                pair.lapsed = None;
            }
        }
        for (x, y, dealings) in seen {
            let pair = self.s.passings.pairs.entry(key(x, y)).or_default();
            pair.lapsed = None;
            if dealings > pair.dealings || pair.dealt == 0 {
                pair.dealings = dealings;
                pair.dealt = now;
            } else if now - pair.dealt >= DRIFT * 1440 {
                lapse.push((x, y));
            }
        }
        for (x, y) in lapse {
            let (nx, ny) = (self.name(x), self.name(y));
            let text = format!(
                "{} and {} have had nothing to do with each other in {}. Nobody fell out. It only stopped.",
                first(&nx),
                first(&ny),
                days(DRIFT)
            );
            let event = self.log(x, SYSTEM, "drifted", Some(y), text.clone(), Payload::Pass { serial: u32::MAX }, vec![]);
            for (a, b) in [(x, y), (y, x)] {
                let bond = self.edit(a).bonds.get_mut(&b).unwrap();
                bond.friends = None;
                // It takes more than one good turn to be friends again.
                bond.trust = bond.trust.min(6);
            }
            let pair = self.s.passings.pairs.entry(key(x, y)).or_default();
            pair.lapsed = Some(now);
            pair.written.push(Written { event, at: now, text, said: vec![] });
            if pair.written.len() > LINES {
                pair.written.remove(0);
            }
            self.s.passings.lapses += 1;
        }
        // A face seen once or twice and not again in ten days is a
        // stranger's face again.
        let day = now / 1440;
        self.s.passings.pairs.retain(|_, p| {
            !p.written.is_empty() || p.lapsed.is_some() || p.dealt > 0 || p.stage != Stage::Strangers || p.last_day + 10 >= day
        });
    }

    /// The Chronicle's account of each pair the lane has changed something
    /// between.
    pub fn pass_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.s
            .passings
            .pairs
            .iter()
            .filter(|(_, p)| !p.written.is_empty())
            .filter_map(|(&k, p)| {
                let (a, b) = unkey(k);
                let (na, nb) = (first(&d.people.get(a)?.name), first(&d.people.get(b)?.name));
                let mut story = String::new();
                for w in &p.written {
                    if !story.is_empty() {
                        story.push(' ');
                    }
                    story.push_str(&w.text);
                    for line in &w.said {
                        write!(story, " “{}”", line.text).unwrap();
                    }
                }
                let last = p.written.last()?;
                let kind = self.s.event(last.event).map(|e| e.kind.clone());
                let friends = self.get(a).bonds.get(&b).is_some_and(|x| x.friends.is_some());
                let headline = match kind.as_deref() {
                    Some("first nod") => format!("{na} and {nb} nod to each other now"),
                    Some("first word") => format!("{na} and {nb} are on speaking terms"),
                    Some("not seen") => format!("A wave between {na} and {nb} went unseen"),
                    Some("kept the hand down") => format!("One of {na} and {nb} has stopped waving"),
                    Some("went first") => format!("{na} and {nb} wave to each other again"),
                    Some("looked away") => format!("{na} and {nb} do not see each other on the lane"),
                    Some("stopped after a while") => format!("{na} and {nb} stopped for each other after a while"),
                    Some("picked up again") => format!("{na} and {nb} picked up where they left off"),
                    Some("walked on") => format!("One of {na} and {nb} stopped; the other did not"),
                    Some("drifted") => format!("{na} and {nb} drifted apart"),
                    _ if p.lapsed.is_some() => format!("{na} and {nb} drifted apart"),
                    _ if friends => format!("{na} and {nb}, on the lane"),
                    _ => format!("{na} and {nb} on the lane"),
                };
                if !story.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) {
                    return None;
                }
                let names = [d.people[a].name.as_str(), d.people[b].name.as_str()];
                Some(Told {
                    opening: p.written[0].event,
                    last: last.event,
                    day: last.at / 1440,
                    category: "On the lane",
                    headline,
                    story: crate::stories::brief(&story, &names),
                    cited: p.written.iter().map(|w| w.event).collect(),
                    people: vec![a, b],
                    rooms: vec![],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test -p sim_core --release passing::tests::where_to_look -- --ignored --nocapture`
    /// lists the first days' passes that are more than two people
    /// walking by, with where to point a capture.
    #[test]
    #[ignore]
    fn where_to_look() {
        for seed in [42, 7] {
            let mut sim = Sim::new(seed, EVERYONE);
            let mut seen = std::collections::BTreeSet::new();
            for minute in 0..12 * 1440 {
                sim.advance(minute);
                for p in sim.passes().iter().filter(|p| p.settled) {
                    if !seen.insert(p.serial) || p.manner.iter().all(|m| *m <= Manner::Glance) || (minute > 3 * 1440 && p.turn.is_none() && !p.manner.contains(&Manner::Stop) && !p.manner.contains(&Manner::Away)) {
                        continue;
                    }
                    let d = &sim.state().data;
                    println!(
                        "seed {seed} minute {} (+{:.2}) x {:.1} z {:.1}: {} {:?} / {} {:?} {:?} {:?}",
                        p.at, p.frac, p.place[0], p.place[1], d.people[p.who[0]].name, p.manner[0], d.people[p.who[1]].name, p.manner[1], p.damper, p.turn
                    );
                }
            }
        }
    }

    #[test]
    fn the_lane_adds_up_over_days() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut seen = std::collections::BTreeSet::new();
        let mut manners: BTreeMap<String, u32> = BTreeMap::new();
        let mut turns: BTreeMap<String, u32> = BTreeMap::new();
        let mut settled = 0u32;
        for minute in 0..24 * 1440 {
            sim.advance(minute);
            for p in sim.passes().iter().filter(|p| p.settled) {
                if !seen.insert(p.serial) {
                    continue;
                }
                if p.manner == [Manner::Blank; 2] && p.turn.is_none() {
                    *manners.entry("blank".into()).or_default() += 1;
                } else {
                    *manners.entry(format!("{:?}", p.manner)).or_default() += 1;
                }
                settled += 1;
                if let Some(t) = p.turn {
                    *turns.entry(format!("{t:?}")).or_default() += 1;
                    let e = sim.state().event(p.event.unwrap()).unwrap();
                    if !matches!(t, Turn::FirstNod | Turn::Unanswered) { println!("day {} {:02}:{:02} {} {:?}", minute / 1440, minute % 1440 / 60, minute % 60, e.detail, e.said.iter().map(|l| l.text.as_str()).collect::<Vec<_>>()); }
                }
            }
        }
        println!("{settled} passes: {manners:?}");
        println!("turns {turns:?}; lapses {}", sim.lapses());
        println!("{} pairs", sim.s.passings.pairs.len());
        let mut hist: BTreeMap<(u16, String), u32> = BTreeMap::new();
        for p in sim.s.passings.pairs.values() {
            *hist.entry((p.days, format!("{:?}", p.stage))).or_default() += 1;
        }
        println!("days {hist:?}");
        let friends: usize = (0..sim.agents.len()).map(|i| sim.get(i).bonds.iter().filter(|(j, b)| **j > i && b.friends.is_some()).count()).sum();
        println!("{friends} friend pairs");
        for t in sim.pass_told("") {
            println!("TOLD {} :: {}", t.headline, t.story);
        }
        assert!(settled > 100, "{settled} passes in 24 days");
        assert!(turns.contains_key("FirstNod"), "nobody ever nodded at a stranger");
        // Both were on that stretch, going opposite ways, and it is told
        // of the two it happened to.
        for t in sim.pass_told("") {
            assert_eq!(t.people.len(), 2);
            assert!(!t.story.is_empty());
        }
    }
}
