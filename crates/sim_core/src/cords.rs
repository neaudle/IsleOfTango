//! The long extension cord.
//!
//! Every home on the Reach grid has one breaker, and it carries what the
//! house draws: the lamps, the fridge, the heater on its thermostat and the
//! stove when someone cooks. A few households own a long cord on a reel by
//! the door. Nothing here is a scripted scene; these are the rules:
//!
//! - **The bench.** Someone with an idle hour at home may spend it at the
//!   bench in the yard (the pottering chore `bench`). When it is cold or dark
//!   the bench wants a heater and a lamp, and those want the cord: the
//!   household's own, or the nearest neighbour's within the cord's reach,
//!   asked for at the door and owed like any favour. The cord stays plugged
//!   in at the reel's house, so what it carries is on *that* house's breaker.
//! - **The block.** Whatever is plugged in at the far end draws: the bench
//!   heater, the lamp, and a kettle when the one at the bench, or a neighbour
//!   who has come by to keep them company (`bench-call`), puts one on.
//! - **The breaker.** When the house and the cord together ask for more than
//!   the breaker carries, it trips. The house goes dark, the stove dies, the
//!   heater stops, the fridge starts to warm, and so does everything on the
//!   cord. Somebody of the house who is in and awake goes and throws it back
//!   (`breaker`). If the load is still there it trips again under their
//!   hand, and then they go and pull whatever is on the cord. If nobody is
//!   in, it stays dark until someone comes home.
//! - **Afterwards.** A fridge that stood warm sends whoever finds it to the
//!   stove with what will not keep, and a pot of it goes round to the yard
//!   the cord ran to. People who were there are wary of kettles on that reel
//!   for a few days. A neighbour who was not there knows nothing about it.
//! - **Hands other than residents'.** The observer can throw any breaker
//!   either way, and the delivery bot can drag a cord out of its socket by
//!   driving through it.
//!
//! What must stay true:
//! - A breaker trips only on watts really drawn that minute.
//! - A cord carries nothing while it is out of its socket.
//! - Nobody is hurt and nothing is lost that a stove cannot save.

use super::*;
use std::fmt::Write;

pub const BENCH_KIND: &str = "bench";
pub const BREAKER_KIND: &str = "breaker";
pub const CALL_KIND: &str = "bench-call";
/// Provider names, as written on a plan's reason.
pub(crate) const RESET: &str = "the breaker";
pub(crate) const CALL: &str = "a call at the bench";

/// What one house breaker carries, in watts.
pub const BREAKER_WATTS: u32 = 4000;
/// How far a reel's cord reaches, door to door, in metres.
pub const CORD_METRES: f64 = 48.;
/// Outdoor temperature below which nobody stays at a bench without heat.
const COLD: i32 = 10;
/// Powered minutes a kettle needs to boil.
const BOIL: u8 = 6;
/// A fridge holds its cold this long with the door shut.
const INSULATION: Minute = 45;
/// How long people who saw a trip stay wary of that reel.
const WARY: Minute = 12 * 1440;
/// How long a warmed fridge sends its household to the stove.
const USE_UP: Minute = 8 * 60;
/// Tales kept.
const KEPT: usize = 60;

const HEATER_W: u32 = 1500;
const LAMP_W: u32 = 60;
const KETTLE_W: u32 = 1800;

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// A cord run out from a reel to a bench.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// The home whose reel and socket it runs from.
    pub reel: Id,
    /// The home whose yard bench it reaches.
    pub bench: Id,
    /// Who ran it out.
    pub by: Id,
    pub since: Minute,
    /// The event that ran it out.
    pub event: u64,
    /// The bench heater is switched on.
    pub heater: bool,
    /// The work lamp is switched on.
    pub lamp: bool,
    /// A kettle on the block: whose, and the powered minutes it still needs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kettle: Option<(Id, u8)>,
    /// Whoever came by to keep the worker company this session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller: Option<Id>,
    /// Nobody is at the bench any more and the cord was not reeled in.
    #[serde(default)]
    pub left: bool,
    /// Dragged out of its socket, and when.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pulled: Option<Minute>,
}

impl Run {
    /// Whether anything can flow down it.
    pub fn plugged(&self) -> bool {
        self.pulled.is_none()
    }

    /// What the block at the far end asks for, in watts.
    pub fn watts(&self) -> u32 {
        if !self.plugged() {
            return 0;
        }
        u32::from(self.heater) * HEATER_W
            + u32::from(self.lamp) * LAMP_W
            + u32::from(self.kettle.is_some()) * KETTLE_W
    }
}

/// A breaker that is off, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip {
    pub at: Minute,
    /// What was drawing, heaviest first: a name and its watts.
    pub loads: Vec<(String, u32)>,
    /// Whose load was the last straw, when it was somebody's.
    pub culprit: Option<Id>,
    /// The yard the cord ran to, when a cord was part of it.
    pub bench: Option<Id>,
    pub event: u64,
    /// Times it has gone since it last held.
    pub times: u8,
}

impl Trip {
    /// "the heater, the stove and Rafe's kettle".
    pub fn words(&self) -> String {
        list(&self.loads.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>())
    }
}

fn list(names: &[String]) -> String {
    match names {
        [] => "nothing".into(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// One home's breaker and what it remembers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Breaker {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tripped: Option<Trip>,
    /// Minutes the fridge has gone without power, as in the grid's own count.
    #[serde(default)]
    pub warm: Minute,
    /// Until when the household cooks what will not keep, and for whose yard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_up: Option<(Minute, Option<Id>)>,
    /// People who saw it go, and until when they remember.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wary: Vec<(Id, Minute)>,
    /// Households that have been lent this reel before and need not ask.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lent: Vec<Id>,
    /// The tale open about it, as an index into `Cords::tales`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tale: Option<usize>,
}

/// The account of one breaker's bad hour, in the order things happened.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tale {
    pub opened: u64,
    pub last: u64,
    pub day: u64,
    pub home: Id,
    pub people: Vec<Id>,
    pub lines: Vec<String>,
    pub cited: Vec<u64>,
    /// How it came out, for the headline.
    pub end: TaleEnd,
    /// The last straw, in words: "Gus's kettle".
    #[serde(default)]
    pub spark: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaleEnd {
    /// Still dark.
    #[default]
    Dark,
    /// Thrown back and it held.
    Held,
    /// Somebody had to pull a plug.
    Pulled,
    /// It ended at the stove.
    Stew,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cords {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<Run>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub breakers: BTreeMap<Id, Breaker>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tales: Vec<Tale>,
    /// The minute the rules last ran.
    #[serde(default)]
    pub at: Minute,
    /// A chore set aside by someone called to the breaker box.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stashed: BTreeMap<Id, Task>,
}

/// What throwing a breaker by hand did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thrown {
    /// It was on, and is now off.
    Off,
    /// It was off, and holds.
    On,
    /// It was off, went on, and went straight off again.
    Again,
}

/// One home's breaker, for whoever draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomePower {
    pub home: Id,
    /// Owns a reel.
    pub reel: bool,
    pub tripped: Option<Trip>,
    /// Who is at the box throwing it back.
    pub resetting: Option<Id>,
}

/// One cord on the ground, for whoever draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunView {
    pub reel: Id,
    pub bench: Id,
    pub by: Id,
    pub plugged: bool,
    /// The far end has power now.
    pub live: bool,
    pub heater: bool,
    pub lamp: bool,
    pub kettle: Option<Id>,
    pub left: bool,
    /// Who is at the bench now.
    pub worker: Option<Id>,
    pub caller: Option<Id>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CordScene {
    pub homes: Vec<HomePower>,
    pub runs: Vec<RunView>,
}

impl Sim {
    /// The halls of every home with a breaker.
    pub fn breaker_homes(&self) -> Vec<Id> {
        (0..self.s.data.rooms.len())
            .filter(|&r| self.s.data.household_room(r) == r && self.on_home_circuit(r))
            .collect()
    }

    /// Whether a household owns a long cord on a reel: about one in three,
    /// and always the same ones in a given island.
    pub fn has_reel(&self, home: Id) -> bool {
        self.on_home_circuit(home)
            && self.s.data.household_room(home) == home
            && draw(self.s.seed, home, 0xc02d) % 100 < 34
    }

    fn metres(&self, a: Id, b: Id) -> f64 {
        let (a, b) = (&self.s.data.rooms[a], &self.s.data.rooms[b]);
        (a.x - b.x).hypot(a.y - b.y)
    }

    /// The reel a bench at `home` would be run from: its own, or the nearest
    /// within reach that is not already run out.
    pub fn reel_for(&self, home: Id) -> Option<Id> {
        let free = |r: Id| !self.s.cords.runs.iter().any(|run| run.reel == r);
        if self.has_reel(home) {
            return free(home).then_some(home);
        }
        self.breaker_homes()
            .into_iter()
            .filter(|&r| r != home && self.has_reel(r) && free(r))
            .map(|r| (self.metres(home, r), r))
            .filter(|&(m, _)| m <= CORD_METRES)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, r)| r)
    }

    /// Whether a home's breaker is off.
    pub fn breaker_off(&self, home: Id) -> bool {
        let hall = self.s.data.household_room(home);
        self.s.cords.breakers.get(&hall).is_some_and(|b| b.tripped.is_some())
    }

    /// The trip a home's breaker is in, if it is off.
    pub fn breaker_trip(&self, home: Id) -> Option<&Trip> {
        let hall = self.s.data.household_room(home);
        self.s.cords.breakers.get(&hall)?.tripped.as_ref()
    }

    fn in_house(&self, j: Id, hall: Id) -> bool {
        self.s.data.household_room(self.get(j).room) == hall
    }

    fn up_in_house(&self, hall: Id) -> Option<Id> {
        self.household(hall).into_iter().find(|&j| {
            self.in_house(j, hall)
                && self.s.data.people[j].machine.is_none()
                && !matches!(self.get(j).act, Sleep | Travel)
        })
    }

    /// Whether the house heater is drawing this minute. It runs on a
    /// thermostat: two ten-minute spells in three while it is cold out.
    fn heater_drawing(&self, hall: Id) -> bool {
        let now = self.s.clock.now;
        self.weather().celsius < power::HEAT_BELOW
            && self.s.power.home_service() == power::Service::Normal
            && (now / 10 + hall as u64) % 3 != 0
    }

    /// What a house itself would draw with its breaker on, heaviest first.
    fn house_loads(&self, hall: Id) -> Vec<(String, u32)> {
        let mut out = vec![];
        if self.s.power.home_service() == power::Service::Unavailable {
            return out;
        }
        let now = self.s.clock.now;
        let cooking = self.present[hall].iter().copied().find(|&i| {
            let a = self.get(i);
            a.act == Personal
                && a.end > now
                && a.chore_run.is_some_and(|k| self.s.data.chores[k].uses_stove())
        });
        if let Some(cook) = cooking {
            out.push((format!("{}'s stove", first(&self.s.data.people[cook].name)), 2000));
        }
        if self.heater_drawing(hall) {
            out.push(("the house heater".into(), 1500));
        }
        out.push(("the fridge".into(), 150));
        if self.light() != Light::Day && self.up_in_house(hall).is_some() {
            out.push(("the lamps".into(), 60));
        }
        out
    }

    /// Everything on a breaker this minute: the house and the cord.
    fn breaker_loads(&self, hall: Id) -> (Vec<(String, u32)>, Option<Id>, Option<Id>) {
        let d = &self.s.data;
        let mut loads = self.house_loads(hall);
        let mut culprit = None;
        let mut bench = None;
        for run in self.s.cords.runs.iter().filter(|r| r.reel == hall && r.plugged()) {
            bench = Some(run.bench);
            let whose = first(&d.people[run.by].name);
            if run.heater {
                loads.push((format!("{whose}'s bench heater"), HEATER_W));
                culprit = culprit.or(Some(run.by));
            }
            if run.lamp {
                loads.push((format!("{whose}'s work lamp"), LAMP_W));
            }
            if let Some((who, _)) = run.kettle {
                loads.push((format!("{}'s kettle", first(&d.people[who].name)), KETTLE_W));
                culprit = Some(who);
            }
        }
        loads.sort_by_key(|l| std::cmp::Reverse(l.1));
        (loads, culprit, bench)
    }

    /// Watts on a home's breaker now; nothing while it is off.
    pub fn breaker_watts(&self, home: Id) -> u32 {
        let hall = self.s.data.household_room(home);
        if self.breaker_off(hall) {
            return 0;
        }
        self.breaker_loads(hall).0.iter().map(|l| l.1).sum()
    }

    /// Who is working at a home's yard bench now.
    pub fn bench_worker(&self, home: Id) -> Option<Id> {
        let now = self.s.clock.now;
        self.household(home).into_iter().find(|&j| {
            let a = self.get(j);
            a.act == Personal
                && a.end > now
                && a.room == home
                && a.chore_run.is_some_and(|k| self.s.data.chores[k].kind == BENCH_KIND)
        })
    }

    /// Whether a resident is at the box throwing a breaker.
    pub fn at_breaker(&self, j: Id) -> bool {
        let a = self.get(j);
        a.act == Personal
            && a.chore_run.is_some_and(|k| self.s.data.chores[k].kind == BREAKER_KIND)
    }

    /// Whether a resident has come by somebody's bench.
    pub fn calling_at_bench(&self, j: Id) -> Option<Id> {
        let a = self.get(j);
        (a.act == Personal
            && a.end > self.s.clock.now
            && a.chore_run.is_some_and(|k| self.s.data.chores[k].kind == CALL_KIND))
        .then(|| self.s.cords.runs.iter().find(|r| r.caller == Some(j)).map(|r| r.bench))
        .flatten()
    }

    fn cord_wary(&self, i: Id, reel: Id) -> bool {
        let now = self.s.clock.now;
        self.s.cords.breakers.get(&reel).is_some_and(|b| {
            b.wary.iter().any(|&(j, until)| j == i && now < until)
        })
    }

    /// How much an idle hour at the yard bench is worth to this resident now.
    /// Offered through the pottering planner (`chores/pottering.rs`).
    pub(crate) fn bench_offer(&self, i: Id) -> Option<i32> {
        let p = &self.s.data.people[i];
        let home = p.home;
        if self.is_child(i)
            || p.age >= 80
            || !self.on_home_circuit(home)
            || self.bench_worker(home).is_some()
            || self.breaker_off(home)
            || self.snowed_in(i)
        {
            return None;
        }
        let w = self.weather();
        if w.precip || w.celsius < -8 {
            return None;
        }
        let needs_cord = w.celsius < COLD || self.light() != Light::Day;
        if needs_cord && self.reel_for(home).is_none() {
            return None;
        }
        // Some people are bench people and some are not.
        let bent = (draw(self.s.seed, i, 0xbe2c) % 60) as i32;
        let handy = matches!(p.likes.as_str(), "carving" | "repairing" | "tinkering" | "woodwork")
            || p.role.contains("mechanic")
            || p.role.contains("fitter")
            || p.role.contains("carpenter")
            || p.role.contains("wright");
        let score = bent + p.duty / 5 + if handy { 30 } else { 0 };
        (score >= 42).then_some(score)
    }

    /// Why they went out to the bench, for the line that says they began.
    pub(crate) fn bench_motive(&self, i: Id) -> String {
        let home = self.s.data.people[i].home;
        match self.s.cords.runs.iter().find(|r| r.bench == home) {
            Some(r) if r.reel != home => format!(
                ", with {}'s long cord run across for the heater",
                self.s.data.rooms[r.reel].name
            ),
            Some(_) => ", with the long cord run out for the heater".into(),
            None => String::new(),
        }
    }

    /// The bench is reached: run the cord out if the hour wants one. Returns
    /// why the work cannot go on.
    pub(crate) fn begin_bench(&mut self, i: Id) -> Option<String> {
        let now = self.s.clock.now;
        let home = self.s.data.people[i].home;
        let w = self.weather();
        let cold = w.celsius < COLD;
        let dark = self.light() != Light::Day;
        if !cold && !dark {
            return None;
        }
        if self.s.cords.runs.iter().any(|r| r.bench == home) {
            // Still run out from last time: plug back in and switch on.
            let run = self.s.cords.runs.iter_mut().find(|r| r.bench == home).unwrap();
            run.left = false;
            run.pulled = None;
            run.heater = cold;
            run.lamp = dark;
            run.caller = None;
            return None;
        }
        let Some(reel) = self.reel_for(home) else {
            return Some("there was no cord to be had for the heater".into());
        };
        let me = self.s.data.people[i].name.clone();
        let mut lender = None;
        if reel != home {
            let place = self.s.data.rooms[reel].name.clone();
            let known = self.s.cords.breakers.get(&reel).is_some_and(|b| b.lent.contains(&home));
            let answer = self.up_in_house(reel);
            match answer {
                None if known => {}
                None => {
                    self.log(
                        i,
                        "household",
                        "cord",
                        None,
                        format!("{me} knocked at {place} to ask for the long cord and nobody was in"),
                        Payload::Cord,
                        vec![],
                    );
                    return Some(format!("nobody was in at {place} to ask for the cord"));
                }
                Some(m) => {
                    let supper = matches!(now % 1440 / 60, 16..=19);
                    let no = self.feuding(m, i)
                        || self.regard(m, i) < -8
                        || (supper && self.cord_wary(m, reel));
                    if no {
                        let why = if supper && self.cord_wary(m, reel) {
                            "not at supper time, not after last time"
                        } else {
                            "they would rather not"
                        };
                        self.log(
                            i,
                            "household",
                            "cord",
                            Some(m),
                            format!(
                                "{me} asked {} for the long cord and was told {why}",
                                self.s.data.people[m].name
                            ),
                            Payload::Cord,
                            vec![],
                        );
                        return Some(format!("{} would not lend the cord", self.s.data.people[m].name));
                    }
                    lender = Some(m);
                }
            }
        }
        let what = match (cold, dark) {
            (true, true) => "the heater and the lamp",
            (true, false) => "the heater",
            _ => "the lamp",
        };
        let detail = match (reel == home, lender) {
            (true, _) => format!("{me} ran the long cord out to the bench for {what}"),
            (false, Some(m)) => format!(
                "{me} asked {} for the long cord and ran it across from {} to the bench for {what}",
                self.s.data.people[m].name, self.s.data.rooms[reel].name
            ),
            (false, None) => format!(
                "{me} ran {}'s long cord across to the bench for {what}, as they had been told they could",
                self.s.data.rooms[reel].name
            ),
        };
        let event = self.log(i, "household", "cord", lender, detail, Payload::Cord, vec![]);
        if let Some(m) = lender {
            self.owe_favour(i, m, "the long cord", event);
            let b = self.s.cords.breakers.entry(reel).or_default();
            if !b.lent.contains(&home) {
                b.lent.push(home);
            }
        }
        self.s.cords.runs.push(Run {
            reel,
            bench: home,
            by: i,
            since: now,
            event,
            heater: cold,
            lamp: dark,
            kettle: None,
            caller: None,
            left: false,
            pulled: None,
        });
        None
    }

    /// The hour at the bench has run.
    pub(crate) fn settle_bench(&mut self, i: Id) -> String {
        let home = self.s.data.people[i].home;
        let tea = self
            .s
            .cords
            .runs
            .iter()
            .find(|r| r.bench == home)
            .and_then(|r| r.caller);
        match tea {
            Some(j) => format!(
                "put in an hour at the bench, with {} for company",
                self.s.data.people[j].name
            ),
            None => "put in an hour at the bench".into(),
        }
    }

    /// Someone idle who would walk over to a friend at their bench, taking
    /// the kettle: the friend, the doorstep and how much they want to.
    pub(crate) fn call_offer(&self, i: Id) -> Option<(Id, Id, Id, i32)> {
        let d = &self.s.data;
        let p = &d.people[i];
        let a = self.get(i);
        let now = self.s.clock.now;
        let k = d.chores.iter().position(|c| c.kind == CALL_KIND)?;
        let c = &d.chores[k];
        let minute = now % 1440;
        if self.s.cords.runs.is_empty()
            || p.machine.is_some()
            || self.is_child(i)
            || a.task.is_some()
            || a.hunger >= 300
            || a.fatigue > 850
            || self.on_shift(i)
            || minute < c.from
            || minute + c.minutes > c.until
            || a.chores.get(&k).is_some_and(|&(_, last)| now < last + 720)
        {
            return None;
        }
        let local = d.district(a.room);
        let mut best: Option<(Id, Id, Id, i32)> = None;
        for run in &self.s.cords.runs {
            if run.left || run.caller.is_some() || !run.plugged() || self.breaker_off(run.reel) {
                continue;
            }
            let Some(w) = self.bench_worker(run.bench) else {
                continue;
            };
            // Long enough left to boil a kettle and drink it.
            if w == i || p.home == run.bench || self.get(w).end < now + c.minutes + 8 {
                continue;
            }
            let door = d.rooms[run.bench].parent;
            if d.district(door) != local || d.route_for(i, a.room, door).is_none() {
                continue;
            }
            let regard = self.regard(i, w);
            if regard < 10 || self.feuding(i, w) || self.feuding(w, i) {
                continue;
            }
            let near = 20 - (self.metres(p.home, run.bench) / 8.) as i32;
            let want = 48 + regard.min(40) + p.social / 4 + near.max(-10);
            if best.is_none_or(|b| want > b.3) {
                best = Some((k, w, door, want));
            }
        }
        best.filter(|b| b.3 >= 80)
    }

    /// The caller has reached the bench. Returns why the call came to nothing.
    pub(crate) fn begin_call(&mut self, i: Id, peer: Option<Id>) -> Option<String> {
        let Some(w) = peer else {
            return Some("nobody to call on".into());
        };
        let bench = self.s.data.people[w].home;
        if self.bench_worker(bench) != Some(w) {
            return Some(format!("{} had gone in", self.s.data.people[w].name));
        }
        let Some(at) = self.s.cords.runs.iter().position(|r| r.bench == bench) else {
            return Some("the bench had no power for a kettle".into());
        };
        let reel = self.s.cords.runs[at].reel;
        let me = self.s.data.people[i].name.clone();
        let them = self.s.data.people[w].name.clone();
        // Somebody who saw this breaker go keeps the kettle in the house.
        let warned = self.cord_wary(i, reel) || self.cord_wary(w, reel);
        let run = &mut self.s.cords.runs[at];
        run.caller = Some(i);
        let detail = if warned || !run.plugged() {
            format!("{me} came by {them}'s bench with a flask, not trusting the cord with a kettle")
        } else {
            run.kettle = Some((i, BOIL));
            format!("{me} came by {them}'s bench with the kettle and plugged it in beside the heater")
        };
        self.log(i, "household", "cord", Some(w), detail, Payload::Cord, vec![]);
        None
    }

    /// The tea is drunk.
    pub(crate) fn settle_call(&mut self, i: Id, with: Option<Id>) -> String {
        let Some(w) = with.or_else(|| {
            self.s.cords.runs.iter().find(|r| r.caller == Some(i)).map(|r| r.by)
        }) else {
            return "went home again".into();
        };
        self.bond_over(i, w, 2);
        format!("had tea at the bench with {}", self.s.data.people[w].name)
    }

    /// Whether this resident should go and throw their home's breaker now.
    pub(crate) fn reset_offer(&self, i: Id) -> Option<(Id, i32)> {
        let d = &self.s.data;
        let p = &d.people[i];
        let home = p.home;
        self.breaker_trip(home)?;
        let k = d.chores.iter().position(|c| c.kind == BREAKER_KIND)?;
        if p.machine.is_some()
            || p.age < 12
            || !self.in_house(i, home)
            || self.household(home).into_iter().any(|j| j != i && self.at_breaker(j))
        {
            return None;
        }
        Some((k, 420))
    }

    /// The lever is thrown. Says what came of it.
    pub(crate) fn settle_breaker(&mut self, i: Id) -> String {
        let home = self.s.data.people[i].home;
        let me = self.s.data.people[i].name.clone();
        let Some(trip) = self.breaker_trip(home).cloned() else {
            return "found the breaker already on".into();
        };
        let now = self.s.clock.now;
        // What it will have to carry once it is on: what is drawing now,
        // the house heater when its thermostat next cuts in, and the pot
        // somebody had to leave on a dead stove.
        let total = |sim: &Sim| {
            let loads = sim.breaker_loads(home).0;
            let heater = sim.weather().celsius < power::HEAT_BELOW
                && !loads.iter().any(|l| l.0 == "the house heater");
            let pot = !loads.iter().any(|l| l.0.ends_with("stove"))
                && sim.household(home).into_iter().any(|j| {
                    let waiting = |t: &Task| t.room == home && sim.s.data.chores[t.chore].uses_stove();
                    sim.get(j).task.as_ref().is_some_and(waiting)
                        || sim.s.cords.stashed.get(&j).is_some_and(waiting)
                });
            loads.iter().map(|l| l.1).sum::<u32>()
                + u32::from(heater) * 1500
                + u32::from(pot) * 2000
        };
        let mut pulled = None;
        if total(self) > BREAKER_WATTS {
            // It goes straight off again under the hand; then they go and
            // pull whatever is on the cord.
            let on_cord = self
                .s
                .cords
                .runs
                .iter()
                .position(|r| r.reel == home && r.plugged() && r.watts() > 0);
            if let Some(at) = on_cord {
                let run = self.s.cords.runs[at].clone();
                let whose = self.s.data.people[run.by].name.clone();
                let what = if let Some((who, _)) = run.kettle {
                    self.s.cords.runs[at].kettle = None;
                    format!("{}'s kettle", first(&self.s.data.people[who].name))
                } else {
                    self.s.cords.runs[at].pulled = Some(now);
                    self.s.cords.runs[at].left = true;
                    if run.bench == home { "the cord".into() } else { format!("{}'s cord", first(&whose)) }
                };
                pulled = Some(what);
                // Still too much with the kettle gone: the whole cord comes out.
                if total(self) > BREAKER_WATTS {
                    self.s.cords.runs[at].pulled = Some(now);
                    self.s.cords.runs[at].left = true;
                    pulled = Some(if run.bench == home {
                        "the cord".into()
                    } else {
                        format!("{}'s cord", first(&whose))
                    });
                }
                if run.by != i && run.bench != home {
                    let b = self.edit(i).bonds.entry(run.by).or_default();
                    b.respect = (b.respect - 2).max(-40);
                }
            }
        }
        let warm = self.s.cords.breakers.get(&home).map_or(0, |b| b.warm);
        let dark_for = now.saturating_sub(trip.at);
        let result = match &pulled {
            Some(what) => format!(
                "threw the breaker back on, had it go straight off again, pulled {what} out and threw it once more"
            ),
            None => "threw the breaker back on".to_string(),
        };
        let event = self.log(
            i,
            "household",
            "breaker",
            trip.culprit.filter(|&c| c != i),
            format!("{me} {result}, after {dark_for} minutes in the dark"),
            Payload::Cord,
            vec![trip.event],
        );
        let stood_warm = warm >= INSULATION && self.larder(home).is_some();
        let perishable = self.larder(home).is_some_and(|l| {
            (0..self.s.data.items.len()).any(|item| {
                self.shelf_life(item).is_some() && self.s.container_inventory[l][item].count > 0
            })
        });
        let spoiling = stood_warm && perishable;
        let b = self.s.cords.breakers.entry(home).or_default();
        b.tripped = None;
        if spoiling {
            b.use_up = Some((now + USE_UP, trip.bench.filter(|&h| h != home)));
        }
        let line = match (&pulled, stood_warm) {
            (Some(what), _) => format!(
                "{me} threw it back on and it went straight off again under the hand. {} went out, pulled {what} out of the block and threw it once more; this time it held.",
                first(&me)
            ),
            (None, true) => format!(
                "{me} came in to a dark house {} later and threw it back on. The fridge had stood warm for {warm} minutes{}.",
                span(dark_for),
                if perishable { "" } else { ", with nothing in it to lose" }
            ),
            (None, false) => format!("{me} threw it back on {} later, and it held.", span(dark_for)),
        };
        let end = if pulled.is_some() { TaleEnd::Pulled } else { TaleEnd::Held };
        self.cord_tale(home, event, &[i], line, end);
        // What a warm fridge will not keep is better eaten next door than
        // thrown out: some of it goes round to the yard the cord ran to.
        if spoiling
            && let Some(to) = trip.bench.filter(|&h| h != home)
            && let Some((dish, sent)) = self.share_out(home, to)
        {
            let name = self.s.data.items[dish].name.to_lowercase();
            let what = if self.s.data.items[dish].category == "meal" {
                format!("{} of {name}", portions(sent))
            } else if sent == 1 {
                format!("the {name}")
            } else {
                format!("{sent} {name}")
            };
            let place = self.s.data.rooms[to].name.clone();
            let to_whom = self
                .household(to)
                .into_iter()
                .max_by_key(|&j| (self.regard(i, j), std::cmp::Reverse(j)));
            if let Some(j) = to_whom {
                self.bond_over(i, j, 2);
            }
            let event = self.log(
                i,
                "household",
                "stew",
                to_whom,
                format!("{me} carried {what} round to {place} rather than see it turn in a warm fridge"),
                Payload::Cord,
                vec![event],
            );
            let people: Vec<Id> = std::iter::once(i).chain(to_whom).collect();
            self.cord_tale(
                home,
                event,
                &people,
                format!(
                    "{} would not see it wasted: {what} went round to {place}, where the cord had gone, to be eaten that day.",
                    first(&me)
                ),
                TaleEnd::Stew,
            );
            let b = self.s.cords.breakers.entry(home).or_default();
            b.use_up = None;
            b.tale = None;
        }
        if !spoiling {
            self.s.cords.breakers.entry(home).or_default().tale = None;
        }
        // The pot they left to come to the box is theirs to take up again.
        if let Some(t) = self.s.cords.stashed.remove(&i) {
            self.edit(i).task = Some(t);
        }
        result
    }

    /// Move up to three portions of the dish that will keep least from one
    /// home's larder to another's. Returns the dish and how many went.
    fn share_out(&mut self, from: Id, to: Id) -> Option<(Id, usize)> {
        let l = self.larder(from)?;
        self.larder(to)?;
        let dish = (0..self.s.data.items.len())
            .filter(|&item| self.shelf_life(item).is_some())
            .filter(|&item| self.s.container_inventory[l][item].count > 0)
            .max_by_key(|&item| {
                (
                    self.s.data.items[item].category == "meal",
                    self.s.container_inventory[l][item].count,
                    std::cmp::Reverse(item),
                )
            })?;
        let give = self.stores_of(from, dish).min(3);
        if give == 0 {
            return None;
        }
        self.draw_stores(from, dish, give)?;
        let spilled = self.stow_stores(to, dish, give);
        if spilled > 0 {
            self.stow_stores(from, dish, spilled);
        }
        (give > spilled).then_some((dish, give - spilled))
    }

    /// Someone called to the breaker box with another chore unfinished (a
    /// pot on the dead stove) sets it aside until the lights are back.
    pub(crate) fn set_aside_for_breaker(&mut self, i: Id, k: Id) {
        if let Some(t) = self.get(i).task.clone()
            && t.chore != k
        {
            self.s.cords.stashed.insert(i, t);
            self.edit(i).task = None;
        }
    }

    /// A pot has come off a stove: if the house is using up what a warm
    /// fridge would have spoiled, some of it goes round to the yard the cord
    /// ran to. Returns what to add to the cook's line.
    pub(crate) fn stew_after_outage(&mut self, i: Id, produces: &[(Id, usize)]) -> Option<String> {
        let home = self.s.data.people[i].home;
        let now = self.s.clock.now;
        let (until, bench) = self.s.cords.breakers.get(&home)?.use_up?;
        if now > until {
            self.s.cords.breakers.get_mut(&home)?.use_up = None;
            return None;
        }
        let me = self.s.data.people[i].name.clone();
        let &(dish, made) = produces.first()?;
        let name = self.s.data.items[dish].name.to_lowercase();
        let mut sent = 0;
        if let Some(to) = bench {
            let give = (made / 2).clamp(1, 3).min(self.stores_of(home, dish));
            if give > 0 && self.draw_stores(home, dish, give).is_some() {
                let spilled = self.stow_stores(to, dish, give);
                if spilled > 0 {
                    self.stow_stores(home, dish, spilled);
                }
                sent = give - spilled;
            }
        }
        let to_whom = bench.filter(|_| sent > 0).and_then(|h| {
            self.household(h)
                .into_iter()
                .max_by_key(|&j| (self.regard(i, j), std::cmp::Reverse(j)))
        });
        let (tail, line) = match (bench.filter(|_| sent > 0), to_whom) {
            (Some(h), Some(j)) => {
                self.bond_over(i, j, 2);
                let place = self.s.data.rooms[h].name.clone();
                (
                    format!(", with what would not keep after the fridge stood warm; {sent} went round to {place}"),
                    format!(
                        "{me} cooked {name} out of everything the warm fridge would have spoiled, and carried {} round to {place}, where the cord had gone.",
                        portions(sent)
                    ),
                )
            }
            _ => (
                ", with what would not keep after the fridge stood warm".to_string(),
                format!("{me} cooked {name} out of everything the warm fridge would have spoiled."),
            ),
        };
        let event = self.log(
            i,
            "household",
            "stew",
            to_whom,
            format!("{me} cooked {name}{tail}"),
            Payload::Cord,
            vec![],
        );
        let people: Vec<Id> = std::iter::once(i).chain(to_whom).collect();
        self.cord_tale(home, event, &people, line, TaleEnd::Stew);
        let b = self.s.cords.breakers.get_mut(&home)?;
        b.use_up = None;
        b.tale = None;
        Some(tail)
    }

    /// Whether a household is cooking what a warm fridge would spoil.
    pub(crate) fn using_up(&self, home: Id) -> bool {
        let now = self.s.clock.now;
        self.s
            .cords
            .breakers
            .get(&home)
            .and_then(|b| b.use_up)
            .is_some_and(|(until, _)| now <= until)
    }

    fn cord_tale(&mut self, home: Id, event: u64, people: &[Id], line: String, end: TaleEnd) {
        let day = self.s.clock.now / 1440;
        let at = match self.s.cords.breakers.get(&home).and_then(|b| b.tale) {
            Some(at) if at < self.s.cords.tales.len() => at,
            _ => {
                if self.s.cords.tales.len() >= KEPT {
                    // Old tales go; open ones point past them.
                    self.s.cords.tales.remove(0);
                    for b in self.s.cords.breakers.values_mut() {
                        b.tale = b.tale.and_then(|t| t.checked_sub(1));
                    }
                }
                self.s.cords.tales.push(Tale {
                    opened: event,
                    home,
                    ..Tale::default()
                });
                let at = self.s.cords.tales.len() - 1;
                self.s.cords.breakers.entry(home).or_default().tale = Some(at);
                at
            }
        };
        let t = &mut self.s.cords.tales[at];
        t.last = event;
        t.day = day;
        t.end = end;
        t.lines.push(line);
        t.cited.push(event);
        for &p in people {
            if !t.people.contains(&p) {
                t.people.push(p);
            }
        }
    }

    /// Take a resident off what they are doing so they look about them.
    fn rouse(&mut self, j: Id, reason: &str) {
        let now = self.s.clock.now;
        let a = self.get(j);
        let (room, end) = (a.room, a.end);
        if end <= now || !matches!(a.act, Personal | Rest | Wait) || !self.can_interrupt_routine(j) {
            return;
        }
        self.s.clock.queue.remove(&(end, j));
        if self.get(j).chore_run.is_some() {
            self.break_off_because(j, Some(reason));
        }
        self.start(j, Wait, room, 1);
    }

    /// Switch a breaker off for what is on it now.
    fn trip(&mut self, hall: Id, by_hand: bool) {
        let now = self.s.clock.now;
        let (loads, mut culprit, bench) = self.breaker_loads(hall);
        if by_hand {
            culprit = None;
        }
        let place = self.s.data.rooms[hall].name.clone();
        let words = list(&loads.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>());
        let watts: u32 = loads.iter().map(|l| l.1).sum();
        let actor = culprit
            .or_else(|| self.up_in_house(hall))
            .or_else(|| self.household(hall).into_iter().next());
        let Some(actor) = actor else {
            return;
        };
        let times = self
            .s
            .cords
            .breakers
            .get(&hall)
            .and_then(|b| b.tripped.as_ref())
            .map_or(1, |t| t.times.saturating_add(1));
        let detail = if by_hand {
            format!("The breaker at {place} went off by itself, with nothing much on it")
        } else {
            format!(
                "The breaker at {place} tripped: {words} were all on the one circuit, {watts} watts on a breaker that carries {BREAKER_WATTS}"
            )
        };
        let run = self.s.cords.runs.iter().find(|r| r.reel == hall && r.plugged()).cloned();
        let mut parents = vec![];
        parents.extend(run.as_ref().map(|r| r.event));
        let event = self.log(actor, "household", "trip", None, detail, Payload::Cord, parents);
        // Whoever was there remembers.
        let mut saw: Vec<Id> = self
            .household(hall)
            .into_iter()
            .filter(|&j| self.in_house(j, hall) && self.get(j).act != Sleep)
            .collect();
        if let Some(r) = &run {
            saw.extend(self.bench_worker(r.bench));
            saw.extend(r.caller);
            saw.push(r.by);
        }
        saw.sort_unstable();
        saw.dedup();
        let opening = self.s.cords.breakers.get(&hall).and_then(|b| b.tale).is_none();
        let b = self.s.cords.breakers.entry(hall).or_default();
        if !by_hand {
            b.wary.retain(|&(j, until)| now < until && !saw.contains(&j));
            b.wary.extend(saw.iter().map(|&j| (j, now + WARY)));
        }
        b.tripped = Some(Trip {
            at: now,
            loads: loads.clone(),
            culprit,
            bench,
            event,
            times,
        });
        // The tale opens on how the cord came to be there.
        let mut people = saw.clone();
        people.extend(culprit);
        if opening && let Some(r) = &run {
            let by = self.s.data.people[r.by].name.clone();
            let back = if r.reel == r.bench {
                format!("{by} had the household's long cord run out to the bench in the yard at {place}.")
            } else {
                format!(
                    "{by} had borrowed the long cord from {place} and run it across to the bench at {}.",
                    self.s.data.rooms[r.bench].name
                )
            };
            self.cord_tale(hall, r.event, &[r.by], back, TaleEnd::Dark);
        }
        let line = if by_hand {
            format!("At {}, the breaker at {place} went off with nothing much on it.", clock(now))
        } else {
            format!(
                "At {} the breaker at {place} went: {words}, {watts} watts on a {BREAKER_WATTS}-watt breaker. The house went dark{}.",
                clock(now),
                if run.is_some() { " and the bench with it" } else { "" }
            )
        };
        self.cord_tale(hall, event, &people, line, TaleEnd::Dark);
        // The last straw: a kettle if there was one, else whatever the
        // cord carried, else the heaviest thing on.
        let spark = loads
            .iter()
            .find(|l| l.0.ends_with("kettle"))
            .or_else(|| loads.iter().find(|l| l.0.ends_with("bench heater")))
            .or(loads.first())
            .map(|l| l.0.clone())
            .filter(|_| !by_hand)
            .unwrap_or_default();
        if let Some(t) = self
            .s
            .cords
            .breakers
            .get(&hall)
            .and_then(|b| b.tale)
            .and_then(|at| self.s.cords.tales.get_mut(at))
            && t.spark.is_empty()
        {
            t.spark = spark;
        }
        // The house and the bench find out.
        self.stop_unpowered_stoves();
        for j in self.household(hall) {
            if self.in_house(j, hall) {
                self.rouse(j, "the lights went out");
            }
        }
        if let Some(r) = run {
            if let Some(w) = self.bench_worker(r.bench)
                && r.reel != r.bench
            {
                // Not their house and not their breaker: they switch their
                // own things off and go in, or go and say so.
                let in_now = self.up_in_house(hall);
                let them = self.s.data.people[w].name.clone();
                let line = match in_now {
                    Some(m) => format!(
                        "{them} went across to tell {}.",
                        first(&self.s.data.people[m].name)
                    ),
                    None => format!(
                        "{them} switched everything off at the bench and knocked at {place}. Nobody was in."
                    ),
                };
                self.cord_tale(hall, event, &[w], line, TaleEnd::Dark);
                if in_now.is_none()
                    && let Some(run) = self.s.cords.runs.iter_mut().find(|x| x.reel == hall)
                {
                    run.heater = false;
                    run.lamp = false;
                    run.kettle = None;
                    run.left = true;
                }
                self.rouse(w, "the heater went dead");
            }
        }
    }

    /// The observer throws a home's breaker by hand, either way.
    pub fn throw_breaker(&mut self, home: Id) -> Option<Thrown> {
        let hall = self.s.data.household_room(home);
        if !self.on_home_circuit(hall) {
            return None;
        }
        let now = self.s.clock.now;
        if !self.breaker_off(hall) {
            self.trip(hall, true);
            return Some(Thrown::Off);
        }
        let over = self.breaker_loads(hall).0.iter().map(|l| l.1).sum::<u32>() > BREAKER_WATTS;
        if over {
            if let Some(t) = self.s.cords.breakers.get_mut(&hall).and_then(|b| b.tripped.as_mut()) {
                t.times = t.times.saturating_add(1);
            }
            return Some(Thrown::Again);
        }
        let trip = self.breaker_trip(hall).cloned()?;
        let actor = self.household(hall).into_iter().next()?;
        let place = self.s.data.rooms[hall].name.clone();
        let event = self.log(
            actor,
            "household",
            "breaker",
            None,
            format!("The breaker at {place} went back on with nobody near it"),
            Payload::Whisper,
            vec![trip.event],
        );
        self.s.cords.breakers.entry(hall).or_default().tripped = None;
        self.cord_tale(
            hall,
            event,
            &[],
            format!(
                "{} later it went back on by itself. Nobody was near the box.",
                capital(&span(now.saturating_sub(trip.at)))
            ),
            TaleEnd::Held,
        );
        self.s.cords.breakers.entry(hall).or_default().tale = None;
        Some(Thrown::On)
    }

    /// The delivery bot has driven through a cord and dragged it out of its
    /// socket. Returns whether there was a plugged cord to drag.
    pub fn rover_pulls_cord(&mut self, reel: Id) -> bool {
        let now = self.s.clock.now;
        let Some(at) = self.s.cords.runs.iter().position(|r| r.reel == reel && r.plugged()) else {
            return false;
        };
        self.s.cords.runs[at].pulled = Some(now);
        let run = self.s.cords.runs[at].clone();
        let worker = self.bench_worker(run.bench);
        let actor = worker.unwrap_or(run.by);
        let place = self.s.data.rooms[run.reel].name.clone();
        self.log(
            actor,
            "household",
            "cord",
            None,
            format!(
                "The delivery bot drove through the long cord and dragged it out of the socket at {place}{}",
                if worker.is_some() && run.heater { ", and the bench heater went dead" } else { "" }
            ),
            Payload::Bot,
            vec![run.event],
        );
        true
    }

    /// When the cord rules next need to run.
    pub(crate) fn cord_deadline(&self) -> Minute {
        let now = self.s.clock.now;
        let c = &self.s.cords;
        if c.runs.iter().any(|r| !r.left || r.watts() > 0) {
            now + 1
        } else if !c.runs.is_empty() || c.breakers.values().any(|b| b.tripped.is_some()) {
            now + 5 - now % 5
        } else {
            u64::MAX
        }
    }

    /// The rules, run once for the minutes since they last ran.
    pub(crate) fn update_cords(&mut self) {
        let now = self.s.clock.now;
        let elapsed = now.saturating_sub(self.s.cords.at);
        self.s.cords.at = now;
        if elapsed == 0 || (self.s.cords.runs.is_empty() && self.s.cords.breakers.is_empty()) {
            return;
        }
        // Fridges behind an open breaker warm; behind a shut one they recover.
        let halls: Vec<Id> = self.s.cords.breakers.keys().copied().collect();
        for hall in halls {
            let b = self.s.cords.breakers.get_mut(&hall).unwrap();
            if b.tripped.is_some() {
                let before = b.warm;
                b.warm = (b.warm + elapsed).min(8 * 60);
                let warm = b.warm.saturating_sub(INSULATION.max(before));
                if warm > 0
                    && let Some(l) = self.larder(hall)
                    && let Some(lots) = self.s.larder_lots.get_mut(&l)
                {
                    for lot in lots {
                        lot.warm_age += 3 * warm;
                    }
                }
            } else {
                b.warm = b.warm.saturating_sub(elapsed);
            }
        }
        // The cords.
        let mut at = 0;
        while at < self.s.cords.runs.len() {
            let run = self.s.cords.runs[at].clone();
            let worker = self.bench_worker(run.bench);
            let powered = run.plugged() && !self.breaker_off(run.reel);
            // A kettle boils on powered minutes, then switches itself off.
            if let Some((who, left)) = run.kettle
                && powered
            {
                let left = left.saturating_sub(elapsed.min(255) as u8);
                self.s.cords.runs[at].kettle = (left > 0).then_some((who, left));
            }
            // The one at the bench puts a kettle on themselves, some days.
            if let Some(w) = worker
                && powered
                && run.kettle.is_none()
                && run.caller.is_none()
                && run.heater
                && !self.cord_wary(w, run.reel)
                && now == self.get(w).start + 22
                && draw(self.s.seed, w, now / 1440 ^ 0x7ea) % 100 < 30
            {
                self.s.cords.runs[at].kettle = Some((w, BOIL));
                let me = self.s.data.people[w].name.clone();
                self.log(
                    w,
                    "household",
                    "cord",
                    None,
                    format!("{me} plugged a kettle in at the bench beside the heater"),
                    Payload::Cord,
                    vec![run.event],
                );
            }
            // Dragged out by the bot: whoever is at the bench plugs it back.
            if let (Some(w), Some(t)) = (worker, run.pulled)
                && now >= t + 2
                && !run.left
            {
                self.s.cords.runs[at].pulled = None;
                let me = self.s.data.people[w].name.clone();
                self.log(
                    w,
                    "household",
                    "cord",
                    None,
                    format!("{me} walked the cord back and plugged it in again"),
                    Payload::Cord,
                    vec![run.event],
                );
            }
            if worker.is_none() && !run.left {
                // The hour is over. A careful body reels the cord in; a
                // careless one leaves it, and some leave the heater on.
                let duty = self.s.data.people[run.by].duty;
                let roll = (draw(self.s.seed, run.by, run.since ^ 0xf02) % 100) as i32;
                if roll >= (58 - duty / 2).clamp(8, 55) {
                    self.s.cords.runs.remove(at);
                    continue;
                }
                let r = &mut self.s.cords.runs[at];
                r.left = true;
                r.kettle = None;
                r.caller = None;
                r.lamp = false;
                r.heater = r.heater && roll % 2 == 0;
                let by = self.s.data.people[run.by].name.clone();
                let on = self.s.cords.runs[at].heater;
                self.log(
                    run.by,
                    "household",
                    "cord",
                    None,
                    format!(
                        "{by} went in and left the long cord lying across the yard{}",
                        if on { ", with the bench heater still on" } else { "" }
                    ),
                    Payload::Cord,
                    vec![run.event],
                );
            } else if run.left
                && worker.is_none()
                && now / 1440 > run.since / 1440
                && now % 1440 >= 7 * 60
                && self.get(run.by).act != Sleep
            {
                // The morning after.
                let by = self.s.data.people[run.by].name.clone();
                self.log(
                    run.by,
                    "household",
                    "cord",
                    None,
                    format!(
                        "{by} reeled the long cord back in, a day late{}",
                        if run.heater && run.plugged() {
                            ", and found the bench heater had been on all night"
                        } else {
                            ""
                        }
                    ),
                    Payload::Cord,
                    vec![run.event],
                );
                self.s.cords.runs.remove(at);
                continue;
            }
            at += 1;
        }
        // The breakers that carry a cord.
        let mut reels: Vec<Id> = self.s.cords.runs.iter().filter(|r| r.plugged()).map(|r| r.reel).collect();
        reels.sort_unstable();
        reels.dedup();
        for hall in reels {
            if self.breaker_off(hall) {
                continue;
            }
            let watts: u32 = self.breaker_loads(hall).0.iter().map(|l| l.1).sum();
            if watts > BREAKER_WATTS {
                self.trip(hall, false);
            }
        }
        // Wariness and the urge to cook wear off.
        for b in self.s.cords.breakers.values_mut() {
            b.wary.retain(|&(_, until)| now < until);
            if b.use_up.is_some_and(|(until, _)| now > until) {
                b.use_up = None;
                b.tale = None;
            }
        }
        self.s.cords.breakers.retain(|_, b| {
            b.tripped.is_some()
                || b.warm > 0
                || b.use_up.is_some()
                || !b.wary.is_empty()
                || !b.lent.is_empty()
        });
    }

    /// Every breaker and every cord as they stand, for whoever draws them.
    pub fn cord_scene(&self) -> CordScene {
        let homes = self
            .breaker_homes()
            .into_iter()
            .map(|home| HomePower {
                home,
                reel: self.has_reel(home),
                tripped: self.breaker_trip(home).cloned(),
                resetting: self
                    .household(home)
                    .into_iter()
                    .find(|&j| self.at_breaker(j) && self.get(j).end > self.s.clock.now),
            })
            .collect();
        let runs = self
            .s
            .cords
            .runs
            .iter()
            .map(|r| {
                let live = r.plugged() && !self.breaker_off(r.reel);
                RunView {
                    reel: r.reel,
                    bench: r.bench,
                    by: r.by,
                    plugged: r.plugged(),
                    live,
                    heater: r.heater,
                    lamp: r.lamp,
                    kettle: r.kettle.map(|k| k.0),
                    left: r.left,
                    worker: self.bench_worker(r.bench),
                    caller: r.caller.filter(|&j| self.calling_at_bench(j).is_some()),
                }
            })
            .collect();
        CordScene { homes, runs }
    }

    /// The Chronicle's account of each breaker that went.
    pub fn cord_told(&self, needle: &str) -> Vec<stories::Told> {
        let d = &self.s.data;
        let mut out = vec![];
        for t in &self.s.cords.tales {
            // A lever thrown and holding with no cord in it is not a story.
            if t.lines.len() < 2 {
                continue;
            }
            let place = d.rooms[t.home].name.as_str();
            let headline = match (t.end, t.spark.is_empty()) {
                (TaleEnd::Dark, true) => format!("{place} is dark: the breaker went"),
                (TaleEnd::Held, true) => format!("The lights went out at {place}"),
                (TaleEnd::Pulled, true) => format!("One breaker at {place}, and too much on it"),
                (TaleEnd::Stew, true) => format!("A tripped breaker at {place} ended as supper"),
                (TaleEnd::Dark, _) => format!("{place} is dark: {} was one thing too many", t.spark),
                (TaleEnd::Held, _) => format!("{} put {place} in the dark", capital(&t.spark)),
                (TaleEnd::Pulled, _) => {
                    format!("{place} could not carry {} as well, and somebody pulled the plug", t.spark)
                }
                (TaleEnd::Stew, _) => {
                    format!("{} tripped {place}, and it ended as supper next door", capital(&t.spark))
                }
            };
            let mut story = String::new();
            for line in &t.lines {
                if !story.is_empty() {
                    story.push(' ');
                }
                write!(story, "{line}").unwrap();
            }
            if !needle.is_empty()
                && !story.to_lowercase().contains(needle)
                && !headline.to_lowercase().contains(needle)
            {
                continue;
            }
            let names: Vec<&str> = t.people.iter().map(|&i| d.people[i].name.as_str()).collect();
            let mut rooms = vec![t.home];
            rooms.extend(
                t.people
                    .iter()
                    .map(|&i| d.people[i].home)
                    .filter(|&h| h != t.home)
                    .take(1),
            );
            out.push(stories::Told {
                opening: t.opened,
                last: t.last,
                day: t.day,
                category: "Households",
                headline,
                story: stories::brief(&story, &names),
                cited: t.cited.clone(),
                people: t.people.clone(),
                rooms,
            });
        }
        out
    }
}

fn clock(now: Minute) -> String {
    format!("{:02}:{:02}", now % 1440 / 60, now % 60)
}

fn span(minutes: Minute) -> String {
    match minutes {
        0..=1 => "a minute".into(),
        2..=89 => format!("{minutes} minutes"),
        _ => format!("{} hours", (minutes + 30) / 60),
    }
}

fn portions(n: usize) -> String {
    match n {
        1 => "a bowl".into(),
        n => format!("{n} bowls"),
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reach_home_with_reel(sim: &Sim) -> Id {
        sim.breaker_homes()
            .into_iter()
            .find(|&h| sim.has_reel(h) && !sim.household(h).is_empty())
            .expect("a Reach household with a reel")
    }

    #[test]
    fn some_reach_households_own_a_reel_and_most_benches_are_in_reach_of_one() {
        let sim = Sim::new(42, 60);
        let homes = sim.breaker_homes();
        let reels = homes.iter().filter(|&&h| sim.has_reel(h)).count();
        assert!(homes.len() >= 8, "{} homes on the grid", homes.len());
        assert!((2..homes.len()).contains(&reels), "{reels} reels among {} homes", homes.len());
        let reached = homes.iter().filter(|&&h| sim.reel_for(h).is_some()).count();
        assert!(reached * 2 >= homes.len(), "{reached} of {} homes can reach a cord", homes.len());
    }

    #[test]
    fn a_kettle_on_the_cord_trips_the_house_and_a_hand_cannot_hold_it_on() {
        let mut sim = Sim::new(42, 60);
        let home = reach_home_with_reel(&sim);
        let who = sim.household(home)[0];
        sim.s.cords.runs.push(Run {
            reel: home,
            bench: home,
            by: who,
            since: sim.s.clock.now,
            event: 0,
            heater: true,
            lamp: true,
            kettle: Some((who, BOIL)),
            caller: None,
            left: true,
            pulled: None,
        });
        // The cord alone: heater, lamp, kettle and the fridge are under the
        // breaker only if the house heater is resting; force the question by
        // reading the real load.
        let watts = sim.breaker_watts(home);
        assert!(watts >= HEATER_W + KETTLE_W + 150, "{watts} W");
        sim.s.cords.at = sim.s.clock.now.saturating_sub(1);
        sim.s.clock.now += 0;
        sim.update_cords();
        if watts > BREAKER_WATTS {
            assert!(sim.breaker_off(home), "{watts} W did not trip {BREAKER_WATTS}");
            assert_eq!(sim.breaker_watts(home), 0);
            assert!(!sim.stove_live(home), "a tripped house cannot cook");
            assert_eq!(sim.throw_breaker(home), Some(Thrown::Again));
            // With the cord dragged out it holds.
            assert!(sim.rover_pulls_cord(home));
            assert_eq!(sim.throw_breaker(home), Some(Thrown::On));
            assert!(!sim.breaker_off(home));
        }
    }

    #[test]
    fn a_breaker_thrown_by_hand_goes_off_and_comes_back() {
        let mut sim = Sim::new(42, 60);
        let home = reach_home_with_reel(&sim);
        assert_eq!(sim.throw_breaker(home), Some(Thrown::Off));
        assert!(sim.breaker_off(home));
        assert_eq!(sim.throw_breaker(home), Some(Thrown::On));
        assert!(!sim.breaker_off(home));
    }

    #[test]
    fn a_winter_month_has_breakers_go_and_lights_come_back() {
        let mut sim = Sim::new(42, 60);
        sim.advance(30 * 1440);
        let events = sim.state().events.iter();
        let (mut trips, mut resets) = (0, 0);
        for e in events.filter(|e| matches!(e.payload, Payload::Cord)) {
            match e.kind.as_str() {
                "trip" => trips += 1,
                "breaker" => resets += 1,
                _ => {}
            }
        }
        assert!(!sim.cord_told("").is_empty(), "a month of winter benches and no breaker went");
        // Nobody is left in the dark for good.
        let dark: Vec<_> = sim
            .breaker_homes()
            .into_iter()
            .filter(|&h| sim.breaker_trip(h).is_some_and(|t| sim.s.clock.now > t.at + 1440))
            .collect();
        assert!(dark.is_empty(), "dark for over a day: {dark:?} ({trips} trips, {resets} resets)");
    }
}
