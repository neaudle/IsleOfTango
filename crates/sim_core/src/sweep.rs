//! A tail in company, and what it does when its owner turns round.
//!
//! A tail is part of a body that the body cannot see. A dragon's is as
//! long as its owner's leg and weighs what a sack of flour does; an
//! otter's rudder is shorter and nearly as solid; a wolf's is a whip and
//! a fox's brush is mostly air. Standing still it takes up the room of a
//! second person behind its owner. When the owner turns to go, the root
//! turns with the hips and the rest comes round after, faster the further
//! out, at about the height of somebody else's knees.
//!
//! So when someone with a tail sets out from a place where others are
//! standing, the tail may find one of them. Nothing chooses who: the
//! chance is the tail, how many are standing about, how young its owner
//! is (a tail is grown into), whether their arms are full, and whether
//! they have lately put somebody on the floor and are minding it. What
//! the other body takes is the tail's weight at the speed its end was
//! going, shared by their own weight, and where it lands on them is only
//! how tall each of them is. Behind the knees it takes the legs away for
//! far less than it would take to push the same person over. A grown
//! dragon floors an otter; an otter staggers an adult and sits a child
//! down; a brush across the face makes someone sneeze.
//!
//! The owner may feel it and turn back, or be out of the door without
//! knowing. Whoever was hit may laugh, or keep it. Someone who was never
//! told is told the next time the two are in one place. Someone who put
//! a neighbour on the floor and has something good on the shelf may leave
//! it on their step. And the third time in a fortnight, somebody ties a
//! strip of red rag to the end of it, so that the rest can see it coming,
//! and it stays there until six days have gone by with nobody caught.
//!
//! What must stay true:
//! - The island's account is whole when the sweep is written. The picture
//!   (`sim_preview::sweep`) plays the same two bodies, the same weight and
//!   the same outcome; it decides nothing.
//! - Nobody is hurt beyond a bruise and their dignity, and nobody's day is
//!   rewritten for it.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "street";
/// How many sweeps the island keeps.
const KEPT: usize = 160;
/// The quiet between two sweeps on the whole island.
const APART: Minute = 45;
/// How long someone who has just caught a neighbour minds their tail.
const CAREFUL: Minute = 36 * 60;
/// How long the one who was caught keeps an eye on that tail.
const WARY: Minute = 8 * 1440;
/// This many caught inside this long earns the rag.
const RAG_AT: usize = 3;
const RAG_SPAN: Minute = 14 * 1440;
/// Days with nobody caught before the rag comes off.
const RAG_OFF: Minute = 6 * 1440;
/// How long someone who was never told waits to say so before it sours.
const UNSAID: Minute = 3 * 1440;

/// A tail as a thing that can hit somebody.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tail {
    /// Kilograms of it.
    pub kg: f32,
    /// Metres from the hips to the end.
    pub reach: f32,
    /// How high the far half is carried, as a share of its owner's height.
    pub carry: f32,
    /// Fur over not much: a brush lands like a pillow.
    pub soft: bool,
    /// What its owner's neighbours call it.
    pub word: &'static str,
}

/// Where on the other body it landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Where {
    Knees,
    Hip,
    Ribs,
    Face,
}

impl Where {
    fn words(self) -> &'static str {
        match self {
            Where::Knees => "behind the knees",
            Where::Hip => "across the hip",
            Where::Ribs => "across the ribs",
            Where::Face => "across the face",
        }
    }

    fn part(self) -> &'static str {
        match self {
            Where::Knees => "knees",
            Where::Hip => "hip",
            Where::Ribs => "ribs",
            Where::Face => "nose",
        }
    }
}

/// What the other body did about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Took {
    /// Saw it coming and was not there.
    Hopped,
    /// Rocked on their feet.
    Rocked,
    /// Had to step to stay up.
    Stepped,
    /// Went down.
    Floored,
}

/// What the owner of the tail did about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Manner {
    /// Turned back and said so.
    Sorry,
    /// Two who can laugh at each other.
    Laughed,
    /// "You were stood behind me."
    Brazen,
    /// Never felt it, and went on out.
    Oblivious,
}

/// Something left on a step afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Amends {
    pub item: Id,
    /// The minute it was left, and the event that says so.
    pub left: Option<(Minute, u64)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sweep {
    pub serial: u32,
    /// The event that wrote it, and the one that closed it.
    pub event: u64,
    #[serde(default)]
    pub closed: Option<u64>,
    /// Whose tail, and who was behind it.
    pub who: Id,
    pub other: Id,
    pub room: Id,
    pub at: Minute,
    /// When both are on their feet and done with it.
    pub until: Minute,
    /// The tail's weight and length, and how fast its owner came round,
    /// radians a second.
    pub kg: f32,
    pub reach: f32,
    pub turn: f32,
    pub soft: bool,
    pub landed: Where,
    /// The change of speed the other body took, metres a second.
    pub jolt: f32,
    pub took: Took,
    pub manner: Manner,
    /// Whether the one caught holds it against the owner.
    pub sore: bool,
    /// How many times this tail has now caught this person.
    pub again: u32,
    /// Others who were standing there.
    #[serde(default)]
    pub saw: Vec<Id>,
    /// The event in which an owner who never knew was told.
    #[serde(default)]
    pub told: Option<u64>,
    #[serde(default)]
    pub amends: Option<Amends>,
    /// The event that tied a rag on for this one.
    #[serde(default)]
    pub ragged: Option<u64>,
    /// Each event of it as it was written and said, kept here because the
    /// island's own log does not reach back more than a few hours.
    #[serde(default)]
    pub tale: Vec<(u64, String)>,
}

impl Sweep {
    pub fn floored(&self) -> bool {
        self.took == Took::Floored
    }

    fn worth_telling(&self) -> bool {
        self.floored()
            || self.ragged.is_some()
            || self.amends.is_some_and(|a| a.left.is_some())
            || (self.again >= 2 && self.took == Took::Stepped)
    }
}

/// A strip of red rag on the end of a tail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rag {
    pub who: Id,
    pub by: Id,
    pub at: Minute,
    pub event: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Sweeps {
    #[serde(default)]
    pub all: Vec<Sweep>,
    #[serde(default)]
    pub rags: Vec<Rag>,
    #[serde(default)]
    next: u32,
    #[serde(default)]
    last: Minute,
}

impl Sweeps {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.rags.is_empty() && self.next == 0
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// How much of a grown body someone of this age is.
fn grown(age: u32) -> f32 {
    match age {
        0..=12 => 0.55 + 0.035 * age as f32,
        13..=17 => 0.9 + 0.02 * (age - 13) as f32,
        _ => 1.,
    }
}

/// The change of speed that floors someone hit square on.
fn floors(age: u32) -> f32 {
    match age {
        0..=12 => 1.5,
        13..=64 => 2.3,
        _ => 1.9,
    }
}

/// Where a tail carried at `height` metres meets a body `tall` metres high.
pub fn lands(height: f32, tall: f32) -> Where {
    match height / tall {
        r if r < 0.31 => Where::Knees,
        r if r < 0.48 => Where::Hip,
        r if r < 0.68 => Where::Ribs,
        _ => Where::Face,
    }
}

/// What a tail of this weight does to a body of this one: the change of
/// speed, and what the body makes of it. The tail is driven by the hips
/// behind it, so the whole of it counts, at the speed of its middle.
pub fn strike(tail: Tail, turn: f32, heft: f32, age: u32, landed: Where) -> (f32, Took) {
    let speed = turn * tail.reach * 0.5;
    let jolt = tail.kg * speed * if tail.soft { 0.6 } else { 1.3 } / heft;
    // Behind the knees the legs fold; across the face the head goes back.
    let floor = floors(age)
        * match landed {
            Where::Knees => 0.55,
            Where::Face => 0.8,
            _ => 1.,
        };
    let took = if jolt >= floor {
        Took::Floored
    } else if jolt >= 0.45 {
        Took::Stepped
    } else {
        Took::Rocked
    };
    (jolt, took)
}

impl Sim {
    /// Every sweep the island still remembers, oldest first.
    pub fn sweeps(&self) -> &[Sweep] {
        &self.s.sweeps.all
    }

    /// Whose tails have a rag on.
    pub fn tail_rags(&self) -> &[Rag] {
        &self.s.sweeps.rags
    }

    /// The sweep this resident is in the middle of.
    pub fn sweep_of(&self, i: Id) -> Option<&Sweep> {
        let now = self.s.clock.now;
        self.s.sweeps.all.iter().rev().find(|s| now < s.until && (s.who == i || s.other == i))
    }

    /// This resident's tail, if it is one that can catch somebody.
    pub fn tail_of(&self, i: Id) -> Option<Tail> {
        let d = &self.s.data;
        let p = &d.people[i];
        let body = &d.bodies[p.body];
        if p.machine.is_some() || body.tail == "none" || body.tail.is_empty() {
            return None;
        }
        let (share, reach, carry, soft, word) = match body.key.as_str() {
            "engineered-dragon" => (0.14, 2.2, 0.24, false, "tail"),
            "engineered-otter" => (0.17, 1.0, 0.22, false, "tail"),
            "engineered-wolf" => (0.045, 0.9, 0.3, false, "tail"),
            "engineered-fox" => (0.05, 1.1, 0.58, true, "brush"),
            _ if body.tail == "thick" => (0.12, 1.0, 0.25, false, "tail"),
            _ => (0.04, 0.9, 0.3, false, "tail"),
        };
        let g = grown(p.age);
        Some(Tail { kg: self.heft(i) * share, reach: reach * g, carry, soft, word })
    }

    /// Kilograms of a resident, from what they are and how old.
    pub(crate) fn heft(&self, i: Id) -> f32 {
        let d = &self.s.data;
        let p = &d.people[i];
        let frame = match d.bodies[p.body].key.as_str() {
            "engineered-seal" => 92.,
            "engineered-dragon" => 88.,
            "engineered-wolf" => 80.,
            "engineered-lynx" => 66.,
            "engineered-otter" => 62.,
            "engineered-fox" => 60.,
            _ => 70.,
        };
        let broad = match p.build.as_str() {
            "broad" => 1.1,
            "narrow" => 0.92,
            _ => 1.,
        };
        let g = grown(p.age);
        frame * broad * g * g * g
    }

    /// Metres from the ground to the top of someone's head.
    pub(crate) fn tallness(&self, i: Id) -> f32 {
        let d = &self.s.data;
        let p = &d.people[i];
        let kind = match d.bodies[p.body].key.as_str() {
            "engineered-dragon" => 1.12,
            "engineered-seal" => 1.08,
            "engineered-wolf" => 1.05,
            "engineered-fox" => 0.95,
            "engineered-otter" => 0.92,
            "engineered-lynx" => 0.97,
            _ => 1.,
        };
        let stature = match p.stature.as_str() {
            "tall" => 1.06,
            "short" => 0.94,
            _ => 1.,
        };
        1.7 * kind * stature * grown(p.age)
    }

    /// Whether this tail has a rag on it.
    pub fn tail_ragged(&self, i: Id) -> bool {
        self.s.sweeps.rags.iter().any(|r| r.who == i)
    }

    /// Someone on their feet in a public place with their mind on
    /// something else.
    fn stands_about(&self, j: Id) -> bool {
        let a = self.get(j);
        matches!(a.act, Wait | Talk | Work | Service)
            && a.seat.is_none()
            && a.carrying.is_none()
            && self.on_foot(j)
            && self.spill_of(j).is_none()
            && self.sweep_of(j).is_none()
    }

    /// After everyone due this minute has gone on to the next thing:
    /// someone with a tail who has just turned to go from a place where
    /// others are standing may catch one of them with it.
    pub(crate) fn sweep_on_leaving(&mut self) {
        let now = self.s.clock.now;
        if self.s.sweeps.last > 0 && now < self.s.sweeps.last + APART {
            return;
        }
        let seed = self.s.seed;
        for i in 0..self.agents.len() {
            let a = self.get(i);
            if a.act != Travel || a.start != now || a.room == a.target || self.s.data.rooms[a.room].private {
                continue;
            }
            let Some(tail) = self.tail_of(i) else { continue };
            if !self.on_foot(i) || self.spill_of(i).is_some() || self.sweep_of(i).is_some() {
                continue;
            }
            // Once it has put somebody on the floor it is carried with care.
            if self.s.sweeps.all.iter().any(|s| s.who == i && s.took != Took::Hopped && now < s.at + CAREFUL) {
                continue;
            }
            let room = a.room;
            let about: Vec<Id> = (0..self.agents.len())
                .filter(|&j| j != i && self.get(j).room == room && self.stands_about(j))
                .collect();
            if about.is_empty() {
                continue;
            }
            let age = self.s.data.people[i].age;
            // In a thousand, for this turn.
            let mut chance = if tail.kg >= 6. { 15. } else { 5. };
            chance *= 1. + 0.5 * (about.len() - 1).min(4) as f32;
            if age <= 17 {
                chance *= 2.;
            }
            if self.armful(i) >= crate::spill::BLIND {
                chance *= 1.5;
            }
            if self.tail_ragged(i) {
                chance *= 0.35;
            }
            if draw(seed, i * 41 + 23, now) % 1000 >= chance as u64 {
                continue;
            }
            let other = about[(draw(seed, i * 43 + 5, now) % about.len() as u64) as usize];
            self.sweep_with(i, other, tail, &about);
            return;
        }
    }

    fn sweep_with(&mut self, i: Id, j: Id, tail: Tail, about: &[Id]) {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let serial = self.s.sweeps.next;
        let roll = |salt: usize, n: u64| draw(seed, i * 47 + salt, now + u64::from(serial) * 13) % n;
        let d = &self.s.data;
        let (me, them) = (&d.people[i], &d.people[j]);
        let room = self.get(i).room;
        let ragged = self.tail_ragged(i);

        // How fast the hips came round, and where the far half met them.
        let turn = 4.5 + roll(1, 300) as f32 / 100.;
        let landed = lands(tail.carry * self.tallness(i), self.tallness(j));
        let before = self.s.sweeps.all.iter().filter(|s| s.who == i && s.other == j && s.took != Took::Hopped).count() as u32;
        let wary = self.s.sweeps.all.iter().any(|s| s.who == i && s.other == j && now < s.at + WARY);
        // Someone who has had it before, or can see the rag, watches it.
        let mut hop = 12 + if wary { 30 } else { 0 } + if ragged { 35 } else { 0 };
        if them.age >= 60 {
            hop /= 2;
        }
        let (jolt, took) = if roll(2, 100) < hop {
            (0., Took::Hopped)
        } else {
            strike(tail, turn, self.heft(j), them.age, landed)
        };

        // Whether its owner felt it, and what they are like about it.
        let bond = |x: Id, y: Id| self.get(x).bonds.get(&y).map_or((0, 0, false), |b| (b.trust, b.rivalry, b.feud.is_some()));
        let (trust, rivalry, feud) = bond(i, j);
        let felt = match took {
            Took::Floored => true,
            Took::Stepped => roll(3, 100) < 70,
            Took::Hopped => roll(3, 100) < 55,
            Took::Rocked => roll(3, 100) < 35,
        };
        let manner = if !felt {
            Manner::Oblivious
        } else if feud || rivalry >= 8 {
            Manner::Brazen
        } else if took != Took::Floored && trust + bond(j, i).0 >= 6 && roll(4, 100) < 60 {
            Manner::Laughed
        } else {
            Manner::Sorry
        };
        let again = before + u32::from(took != Took::Hopped);
        let sore = took != Took::Hopped
            && manner != Manner::Laughed
            && (manner == Manner::Brazen
                || again >= 2
                || (took == Took::Floored && (roll(5, 100) as i32) < 30 - bond(j, i).0 * 2)
                || (manner == Manner::Oblivious && took != Took::Rocked));
        let saw: Vec<Id> = about.iter().copied().filter(|&k| k != j).take(2).collect();

        // The account.
        let (name, theirs) = (first(&me.name).to_string(), first(&them.name).to_string());
        let place = d.rooms[room].spoken();
        let w = tail.word;
        let mut detail = match roll(6, 3) {
            0 => format!("{} turned to go in {place} and the {w} came round a moment after.", me.name),
            1 if about.len() >= 3 => {
                format!("{} swung round in {place} with the place full and a {w} that wants the room of two.", me.name)
            }
            1 => format!("{} swung round in {place} without a look behind.", me.name),
            _ => format!("{} remembered something in {place}, spun on one heel, and the {w} kept going.", me.name),
        };
        match took {
            Took::Hopped => write!(
                detail,
                " {} {}.",
                them.name,
                if wary || ragged { "knew that tail and was not there when it arrived" } else { "saw it coming and hopped it like a skipping rope" }
            )
            .unwrap(),
            _ => {
                write!(detail, " It took {} {}.", them.name, landed.words()).unwrap();
                match (took, landed) {
                    (Took::Floored, Where::Knees) => write!(detail, " The legs went one way and {theirs} sat down where the legs had been."),
                    (Took::Floored, _) => write!(detail, " {theirs} went over backwards."),
                    (Took::Stepped, _) => write!(detail, " {theirs} took two fast steps to stay up."),
                    (_, Where::Face) if tail.soft => write!(detail, " {theirs} sneezed."),
                    _ => write!(detail, " {theirs} rocked and stayed up."),
                }
                .unwrap();
            }
        }
        if again >= 2 && took != Took::Hopped {
            write!(detail, " That made {} for {theirs} off the one {w}.", ["one", "one", "two", "three", "four"].get(again as usize).unwrap_or(&"too many")).unwrap();
        }
        match manner {
            Manner::Oblivious => write!(detail, " {name} never felt a thing.").unwrap(),
            _ if took == Took::Floored => write!(detail, " {name} heard the place go quiet and looked round.").unwrap(),
            _ => {}
        }

        let pick = roll(7, 4) as usize;
        let mut said: Vec<Line> = vec![];
        let cry: String = match (took, landed) {
            (Took::Hopped, _) => [
                "Not today!".to_string(),
                "Hup. Saw that one coming.".to_string(),
                format!("I know that {w} by now."),
                "Ha! Missed.".to_string(),
            ][pick]
                .clone(),
            (Took::Floored, Where::Knees) => {
                ["Ow! Who took the floor away?", "Oof. Both knees. Both!", "Agh! I was standing here. Was.", "Ow, ow. Right behind the knees."][pick].into()
            }
            (Took::Floored, _) => ["Oof! What was that, a boom?", "Ow! I never even saw it.", "Agh. That's me down.", "Hey! I was using those feet."][pick].into(),
            (Took::Stepped, _) => [
                format!("Oi! Mind that {w}!"),
                format!("Whoa! That's a {w}, not a broom."),
                "Steady! There's people behind you.".to_string(),
                "Ow. Watch the back end!".to_string(),
            ][pick]
                .clone(),
            (_, Where::Face) if tail.soft => ["Pfff. Fur.", "Achoo! Brush!", "Ptoo. I've a mouthful of you.", "Mmf. Was that your brush?"][pick].into(),
            _ => [
                "Hm? Was that you?".to_string(),
                format!("Mind the {w}."),
                format!("Excuse me. Your {w}."),
                "I felt that.".to_string(),
            ][pick]
                .clone(),
        };
        said.push(Line { who: j, text: cry });
        if took == Took::Floored && manner != Manner::Brazen {
            said.push(Line {
                who: i,
                text: [
                    "Oh no. Was that me?".to_string(),
                    format!("Oh. Oh, that was the {w}."),
                    "Sorry! I forget it's back there.".to_string(),
                    "I felt that. Who did I get?".to_string(),
                ][(pick + 1) % 4]
                    .clone(),
            });
        }
        let event = self.log(i, SYSTEM, "tail caught", Some(j), detail, Payload::Sweep { serial }, vec![]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        let hard = match took {
            Took::Floored => 18,
            Took::Stepped => 8,
            Took::Rocked => 3,
            Took::Hopped => 0,
        };
        let a = self.edit(j);
        a.emotion = (a.emotion - hard).max(-1000);
        match took {
            Took::Hopped => {
                self.remember(j, event, format!("{name}'s {w} came round at me in {place} and I hopped it."));
            }
            _ => {
                self.remember(j, event, format!("{name}'s {w} caught me {} in {place}.", landed.words()));
                if manner != Manner::Oblivious {
                    self.remember(i, event, format!("My {w} caught {theirs} {} in {place}.", landed.words()));
                }
            }
        }
        let until = now
            + match took {
                Took::Floored => 3,
                Took::Hopped => 1,
                _ => 2,
            };
        self.s.sweeps.next += 1;
        self.s.sweeps.last = now;
        self.s.sweeps.all.push(Sweep {
            serial,
            event,
            closed: None,
            who: i,
            other: j,
            room,
            at: now,
            until,
            kg: tail.kg,
            reach: tail.reach,
            turn,
            soft: tail.soft,
            landed,
            jolt,
            took,
            manner,
            sore,
            again,
            saw,
            told: None,
            amends: None,
            ragged: None,
            tale: vec![],
        });
        self.sweep_tale(self.s.sweeps.all.len() - 1, event);
        if self.s.sweeps.all.len() > KEPT {
            self.s.sweeps.all.remove(0);
        }
    }

    /// Keep what an event of sweep `k` said, for the telling.
    fn sweep_tale(&mut self, k: usize, event: u64) {
        let Some(e) = self.s.event(event) else { return };
        let mut text = e.detail.clone();
        for line in &e.said {
            write!(text, " “{}”", line.text).unwrap();
        }
        self.s.sweeps.all[k].tale.push((event, text));
    }

    /// Each minute: a sweep whose two are on their feet again is closed,
    /// with what was said; an owner who never knew is told when the two
    /// are next in one place; a thing owed is left on the step; a rag that
    /// has done its time comes off.
    pub(crate) fn update_sweeps(&mut self) {
        let now = self.s.clock.now;
        for k in 0..self.s.sweeps.all.len() {
            let s = &self.s.sweeps.all[k];
            if s.closed.is_none() {
                if now >= s.until {
                    self.close_sweep(k);
                }
                continue;
            }
            let (who, other, at) = (s.who, s.other, s.at);
            if s.manner == Manner::Oblivious && s.told.is_none() && s.took != Took::Hopped && s.took != Took::Rocked {
                if now > at + UNSAID {
                    // Never said, and it has gone sour.
                    self.s.sweeps.all[k].told = Some(0);
                    if let Some(b) = self.edit(other).bonds.get_mut(&who) {
                        b.rivalry = (b.rivalry + 1).min(40);
                    }
                } else if now >= at + 20 && self.can_be_told(who, other) {
                    self.tell_of_sweep(k);
                }
                continue;
            }
            let s = &self.s.sweeps.all[k];
            if let Some(Amends { item, left: None }) = s.amends {
                if now > at + 3 * 1440 {
                    self.s.sweeps.all[k].amends = None;
                    continue;
                }
                let home = self.s.data.people[who].home;
                let a = self.get(who);
                if now < at + 90 || a.room != home || a.act == Sleep || a.end != now && a.act != Rest {
                    continue;
                }
                self.leave_for_sweep(k, item);
            }
        }
        // The rag comes off when its tail has behaved.
        for n in (0..self.s.sweeps.rags.len()).rev() {
            let rag = self.s.sweeps.rags[n];
            let last = self.s.sweeps.all.iter().filter(|s| s.who == rag.who && s.took != Took::Hopped).map(|s| s.at).max().unwrap_or(0);
            if now < last.max(rag.at) + RAG_OFF || self.active_resident(rag.who).is_none() || self.get(rag.who).act == Sleep {
                continue;
            }
            self.s.sweeps.rags.remove(n);
            let name = self.name(rag.who);
            let w = self.tail_of(rag.who).map_or("tail", |t| t.word);
            let detail = format!("{name} took the red rag off the {w} after six days with nobody caught, folded it, and kept it.");
            let event = self.log(rag.who, SYSTEM, "rag came off", Some(rag.by), detail, Payload::Sweep { serial: u32::MAX }, vec![rag.event]);
            let pick = (draw(self.s.seed, rag.who * 53 + 1, now) % 3) as usize;
            if let Some(e) = self.s.event_mut(event) {
                e.said = vec![Line {
                    who: rag.who,
                    text: ["Six days. Not one person.", "I'm keeping the rag. In case.", "There. I can count to six."][pick].into(),
                }];
            }
            self.remember(rag.who, event, "I took the red rag off my tail. Six days and nobody on the floor.".to_string());
        }
    }

    fn can_be_told(&self, who: Id, other: Id) -> bool {
        let (a, b) = (self.get(who), self.get(other));
        let free = |x: &Agent| matches!(x.act, Wait | Rest | Talk | Eat | Personal | Work | Service);
        a.room == b.room && free(a) && free(b) && self.active_resident(who).is_some() && self.active_resident(other).is_some()
    }

    fn close_sweep(&mut self, k: usize) {
        let s = self.s.sweeps.all[k].clone();
        let seed = self.s.seed;
        let roll = |salt: usize, n: u64| draw(seed, s.who * 59 + salt, s.at + u64::from(s.serial) * 7) % n;
        let d = &self.s.data;
        let (name, theirs) = (first(&d.people[s.who].name).to_string(), first(&d.people[s.other].name).to_string());
        let place = d.rooms[s.room].spoken();
        let w = self.tail_of(s.who).map_or("tail", |t| t.word);
        let pick = roll(1, 4) as usize;
        let floored = s.floored();
        let mut said: Vec<Line> = vec![];
        let mut say = |who: Id, text: String| said.push(Line { who, text });
        let detail = match (s.took, s.manner) {
            (Took::Hopped, Manner::Oblivious) => format!("{name} went on out of {place} none the wiser."),
            (Took::Hopped, _) => {
                say(s.who, ["Mind what?", "Did I nearly? Sorry.", "It was nowhere near you.", "Good feet."][pick].into());
                format!("{name} looked round too late to see what {theirs} was grinning at.")
            }
            (_, Manner::Sorry) => {
                say(
                    s.who,
                    if floored {
                        [
                            "It has a mind of its own. Are you all right?".to_string(),
                            "I'm sorry. I never know where the end of it is.".to_string(),
                            "Up you come. Nothing broken?".to_string(),
                            "I owe you for that. Truly.".to_string(),
                        ][pick]
                            .clone()
                    } else {
                        [
                            "Sorry. Did I get you?".to_string(),
                            "Was that me? Sorry.".to_string(),
                            "Sorry! It follows me about.".to_string(),
                            format!("My fault. The {w}'s longer than I think."),
                        ][pick]
                            .clone()
                    },
                );
                say(
                    s.other,
                    match (s.sore, floored) {
                        (true, _) if s.again >= 2 => ["That's twice now. Twice.", "Again. It's always me.", "You said that the last time.", "Carry it in your arms if you can't steer it."][pick].into(),
                        (true, _) => ["Sorry doesn't unbruise it.", "Look behind you. It's not hard.", "You want a bell on that.", "Hm."][pick].into(),
                        (false, true) => [
                            "I'll live. Tuck it in next time.",
                            "Nothing broken. Like being hit with a wet sack.",
                            "I've had worse off a boom.",
                            "Give me a paw. There.",
                        ][pick]
                            .into(),
                        (false, false) => [
                            format!("No harm. It's only a {w}."),
                            "I've a shin left. Go on.".to_string(),
                            "It's all right. Look behind you, though.".to_string(),
                            "You're fine.".to_string(),
                        ][pick]
                            .clone(),
                    },
                );
                if floored {
                    format!("{name} hauled {theirs} up by one paw and brushed at a coat that did not need it.")
                } else {
                    format!("{name} turned back and said sorry to {theirs}.")
                }
            }
            (_, Manner::Laughed) => {
                say(
                    s.other,
                    [
                        "You great lump. Do that again and I'll tie a knot in it.".to_string(),
                        "Every time you turn round somebody falls over.".to_string(),
                        format!("That {w} wants its own door."),
                        "You did that on purpose. Say you did.".to_string(),
                    ][pick]
                        .clone(),
                );
                say(s.who, ["It likes you.", "It was aiming for you.", "It does what it wants. I only feed it.", "It missed you. That was a hello."][pick].into());
                format!("{theirs} laughed first, and then {name} did.")
            }
            (_, Manner::Brazen) => {
                say(
                    s.who,
                    [
                        "You were stood right behind me.".to_string(),
                        format!("It's a {w}. It's where it's always been."),
                        "Then don't stand there.".to_string(),
                        "You've eyes. Use them.".to_string(),
                    ][pick]
                        .clone(),
                );
                say(s.other, ["I was here first.", "One day somebody will stand on it.", "Charming.", "And you've a neck. Turn it."][pick].into());
                format!("{name} looked at {theirs}{} and did not say sorry.", if floored { " on the ground" } else { "" })
            }
            (_, Manner::Oblivious) => {
                say(
                    s.other,
                    [
                        "And off they go.".to_string(),
                        "Not a word. Not a look.".to_string(),
                        "Didn't even feel it. Imagine.".to_string(),
                        format!("{name} will hear about that."),
                    ][pick]
                        .clone(),
                );
                if let Some(&k) = s.saw.first() {
                    say(k, ["I saw it. I'll say so.", "Went like a gate, that did.", "You're not the first.", "Are you all right down there?"][if floored { pick } else { pick.min(2) }].into());
                }
                format!("{name} was out of {place} and gone, {w} and all.")
            }
        };
        let event = self.log(s.who, SYSTEM, "after the tail", Some(s.other), detail, Payload::Sweep { serial: s.serial }, vec![s.event]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        self.s.sweeps.all[k].closed = Some(event);
        self.sweep_tale(k, event);

        // What it leaves between them.
        let (mine, yours) = match (s.took, s.manner) {
            (Took::Hopped, _) => (0, 0),
            (_, Manner::Laughed) => (2, 2),
            (_, Manner::Sorry) if !s.sore => (1, 1),
            (_, Manner::Sorry) => (0, -1),
            (_, Manner::Brazen) => (-1, -3),
            (_, Manner::Oblivious) => (0, if s.sore { -2 } else { 0 }),
        };
        for (x, y, by) in [(s.who, s.other, mine), (s.other, s.who, yours)] {
            if let Some(b) = self.edit(x).bonds.get_mut(&y) {
                b.trust = (b.trust + by).clamp(-40, 40);
                b.familiar += 1;
                if s.manner == Manner::Brazen && x == s.other {
                    b.rivalry = (b.rivalry + 1).min(40);
                }
            }
        }
        if s.manner == Manner::Laughed {
            for x in [s.who, s.other] {
                let a = self.edit(x);
                a.emotion = (a.emotion + 10).min(1000);
            }
        }
        if floored && s.manner == Manner::Sorry {
            self.remember(s.other, event, format!("{name} put me on the ground in {place} with that {w}, and pulled me up again."));
            // Someone who minds, with something good on the shelf.
            let d = &self.s.data;
            if d.people[s.who].community >= 55 && d.people[s.who].home != d.people[s.other].home {
                let home = d.people[s.who].home;
                let item = ["berry-preserve", "smoked-fish", "luncheon-meat", "ripe-tomatoes", "lye-soap"]
                    .iter()
                    .filter_map(|key| d.item_id(key))
                    .find(|&item| self.stores_of(home, item) >= 2);
                self.s.sweeps.all[k].amends = item.map(|item| Amends { item, left: None });
            }
        }

        // The third in a fortnight earns the rag.
        let now = self.s.clock.now;
        let lately = self.s.sweeps.all.iter().filter(|x| x.who == s.who && x.took != Took::Hopped && now < x.at + RAG_SPAN).count();
        if s.took != Took::Hopped && lately >= RAG_AT && !self.tail_ragged(s.who) {
            // Whoever was caught, unless they are past speaking to its owner.
            let by = if s.manner == Manner::Brazen { s.saw.first().copied() } else { Some(s.other) };
            if let Some(by) = by.filter(|&by| self.active_resident(by).is_some()) {
                let (owner, tier) = (self.name(s.who), self.name(by));
                let detail = format!(
                    "{tier} tied a strip of red rag to the end of {owner}'s {w} in {place}, so the next one can see it coming. That made three in a fortnight."
                );
                let rag = self.log(by, SYSTEM, "tied a rag on", Some(s.who), detail, Payload::Sweep { serial: s.serial }, vec![event]);
                let pick = roll(2, 3) as usize;
                if let Some(e) = self.s.event_mut(rag) {
                    e.said = vec![
                        Line {
                            who: by,
                            text: ["Hold still. There. Now we can all see where it ends.", "Three's enough. You're flying a flag.", "Red. So the rest of us get a warning."][pick].into(),
                        },
                        Line { who: s.who, text: ["It's quite smart, actually.", "I'll have that off by the end of the week.", "Fair."][pick].into() },
                    ];
                }
                self.s.sweeps.rags.push(Rag { who: s.who, by, at: now, event: rag });
                self.s.sweeps.all[k].ragged = Some(rag);
                self.sweep_tale(k, rag);
                self.remember(s.who, rag, format!("{} tied a red rag to my {w}. Three people in a fortnight.", first(&tier)));
                self.remember(by, rag, format!("I tied a red rag to {}'s {w} so people can see it coming.", first(&owner)));
            }
        }
    }

    /// The two are in one place again, and the one who was caught says so.
    fn tell_of_sweep(&mut self, k: usize) {
        let s = self.s.sweeps.all[k].clone();
        let now = self.s.clock.now;
        let d = &self.s.data;
        let (owner, caught) = (d.people[s.who].name.clone(), d.people[s.other].name.clone());
        let (name, theirs) = (first(&owner).to_string(), first(&caught).to_string());
        let place = d.rooms[s.room].spoken();
        let w = self.tail_of(s.who).map_or("tail", |t| t.word);
        let when = match now / 1440 - s.at / 1440 {
            0 => "earlier",
            1 => "yesterday",
            _ => "the other day",
        };
        let pick = (draw(self.s.seed, s.other * 61 + 9, s.at) % 3) as usize;
        let detail = format!(
            "{caught} told {owner} about the {w} in {place} {when}. {name} had not known.{}",
            if s.sore { "" } else { " It was said kindly." }
        );
        let said = vec![
            Line {
                who: s.other,
                text: if s.floored() {
                    [
                        format!("You had me over in {place} {when}. With that."),
                        format!("Your {w} owes me a pair of knees."),
                        format!("You knocked me flat {when} and walked off."),
                    ][pick]
                        .clone()
                } else {
                    [
                        format!("You caught me a good one in {place} {when}."),
                        format!("Your {w} and I have met. You weren't there."),
                        format!("You nearly had me over {when} and never looked round."),
                    ][pick]
                        .clone()
                },
            },
            Line {
                who: s.who,
                text: ["I never. Did I? Oh, no.", "That was you? I thought I'd caught the door.", "I'd no idea. I'm sorry. Truly."][pick].into(),
            },
            Line { who: s.other, text: ["Well. Now you know.", "Just look behind you.", "It's forgotten. Mostly."][pick].into() },
        ];
        let event = self.log(s.other, SYSTEM, "told about the tail", Some(s.who), detail, Payload::Sweep { serial: s.serial }, vec![s.closed.unwrap_or(s.event)]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        self.s.sweeps.all[k].told = Some(event);
        self.sweep_tale(k, event);
        for (x, y, by) in [(s.who, s.other, 1), (s.other, s.who, 3)] {
            if let Some(b) = self.edit(x).bonds.get_mut(&y) {
                b.trust = (b.trust + by).min(40);
                b.familiar += 1;
            }
        }
        self.remember(s.who, event, format!("{theirs} told me my {w} had caught them in {place}. I never felt it."));
        self.remember(s.other, event, format!("I told {name} about the {w}. {name} had no idea."));
        let d = &self.s.data;
        if s.floored() && d.people[s.who].community >= 50 && d.people[s.who].home != d.people[s.other].home {
            let home = d.people[s.who].home;
            let item = ["berry-preserve", "smoked-fish", "luncheon-meat", "ripe-tomatoes", "lye-soap"]
                .iter()
                .filter_map(|key| d.item_id(key))
                .find(|&item| self.stores_of(home, item) >= 2);
            self.s.sweeps.all[k].amends = item.map(|item| Amends { item, left: None });
            // Counted from the telling, not from the fall.
            self.s.sweeps.all[k].at = self.s.sweeps.all[k].at.max(now.saturating_sub(3 * 1440 - 1440));
        }
    }

    /// One out of the owner's own stores onto the other's shelf.
    fn leave_for_sweep(&mut self, k: usize, item: Id) {
        let s = self.s.sweeps.all[k].clone();
        let (from, to) = (self.s.data.people[s.who].home, self.s.data.people[s.other].home);
        if self.stores_of(from, item) < 2 || self.draw_stores(from, item, 1).is_none() {
            self.s.sweeps.all[k].amends = None;
            return;
        }
        if self.stow_stores(to, item, 1) > 0 {
            self.stow_stores(from, item, 1);
            self.s.sweeps.all[k].amends = None;
            return;
        }
        let d = &self.s.data;
        let (giver, whom) = (d.people[s.who].name.clone(), d.people[s.other].name.clone());
        let (one, _) = crate::spill::noun(d, item);
        let detail = format!("{giver} left {one} on {}'s step, for the {}. No note.", first(&whom), s.landed.part());
        let now = self.s.clock.now;
        let event = self.log(s.who, SYSTEM, "made it good", Some(s.other), detail, Payload::Sweep { serial: s.serial }, vec![s.told.filter(|&e| e > 0).or(s.closed).unwrap_or(s.event)]);
        self.s.sweeps.all[k].amends = Some(Amends { item, left: Some((now, event)) });
        self.sweep_tale(k, event);
        for (x, y, by) in [(s.other, s.who, 4), (s.who, s.other, 1)] {
            if let Some(b) = self.edit(x).bonds.get_mut(&y) {
                b.trust = (b.trust + by).min(40);
            }
        }
        let w = self.tail_of(s.who).map_or("tail", |t| t.word);
        self.remember(s.other, event, format!("{} left {one} on my step after the {w}. No note.", first(&giver)));
        self.remember(s.who, event, format!("I left {one} on {}'s step. It seemed only right.", first(&whom)));
    }

    /// The Chronicle's account of each sweep that came to something.
    pub fn sweep_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.s
            .sweeps
            .all
            .iter()
            .filter(|s| s.closed.is_some() && s.worth_telling())
            .filter_map(|s| {
                let name = |i: Id| first(&d.people[i].name).to_string();
                let (who, other, place) = (name(s.who), name(s.other), d.rooms[s.room].spoken());
                let w = self.tail_of(s.who).map_or("tail", |t| t.word);
                let cited: Vec<u64> = s.tale.iter().map(|(event, _)| *event).collect();
                let story = s.tale.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(" ");
                let &last = cited.last()?;
                let made_good = s.amends.and_then(|a| a.left.map(|(_, event)| event));
                let headline = if s.ragged.is_some() {
                    format!("{who} wears a red rag on the {w} now")
                } else if made_good.is_some() {
                    format!("{who} floored {other} with a {w} and left something on the step")
                } else if s.told.is_some_and(|e| e > 0) {
                    format!("{who} never knew what the {w} did to {other}")
                } else if s.floored() {
                    format!("{who}'s {w} put {other} on the ground in {place}")
                } else if s.took == Took::Hopped {
                    format!("{other} hopped {who}'s {w} in {place}")
                } else {
                    format!("{who}'s {w} found {other} again")
                };
                if !story.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) && !place.to_lowercase().contains(needle) {
                    return None;
                }
                let mut people = vec![s.who, s.other];
                people.extend(s.saw.iter().copied().filter(|_| s.manner == Manner::Oblivious).take(1));
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                let day = match s.amends {
                    Some(Amends { left: Some((minute, _)), .. }) => minute,
                    _ => self.s.event(last).map_or(s.until, |e| e.time),
                } / 1440;
                Some(Told {
                    opening: s.event,
                    last,
                    day,
                    category: "Tails",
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

    fn tail(kg: f32, reach: f32, soft: bool) -> Tail {
        Tail { kg, reach, carry: 0.24, soft, word: "tail" }
    }

    #[test]
    fn a_dragon_floors_an_otter_and_a_brush_only_tickles() {
        let dragon = tail(12.3, 2.2, false);
        // Behind the knees of a grown otter at an ordinary turn.
        let (jolt, took) = strike(dragon, 6., 62., 30, Where::Knees);
        assert!(took == Took::Floored, "{jolt}");
        // The same tail across the hip of a seal twice the weight.
        let (jolt, took) = strike(dragon, 5., 101., 30, Where::Hip);
        assert!(took == Took::Stepped, "{jolt}");
        // An otter's rudder staggers an adult and sits a child down.
        let otter = tail(10.5, 1.0, false);
        assert_eq!(strike(otter, 6., 70., 30, Where::Knees).1, Took::Stepped);
        assert_eq!(strike(otter, 6., 46., 8, Where::Knees).1, Took::Floored);
        // A wolf's whip and a fox's brush are felt and no more.
        assert_eq!(strike(tail(3.6, 0.9, false), 6., 70., 30, Where::Hip).1, Took::Rocked);
        assert_eq!(strike(tail(3., 1.1, true), 7.5, 46., 8, Where::Face).1, Took::Rocked);
        // A low tail finds a grown body's knees and a child's hip; a high
        // brush finds a child's face.
        assert_eq!(lands(0.24 * 1.9, 1.7), Where::Knees);
        assert_eq!(lands(0.24 * 1.9, 1.41), Where::Hip);
        assert_eq!(lands(0.58 * 1.6, 1.29), Where::Face);
    }

    /// Sixteen days of the whole island: every sweep is between two who were
    /// in one public place, the body that went down was one the tail could
    /// floor, and what follows is written.
    #[test]
    fn tails_catch_only_whoever_was_standing_behind_them() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut seen = 0;
        let mut by_hour = [0usize; 24];
        for minute in 0..16 * 1440 {
            sim.advance(minute);
            let n = sim.s.sweeps.next as usize;
            if n > seen {
                let s = sim.sweeps().last().unwrap().clone();
                let d = &sim.state().data;
                println!(
                    "sweep {} minute {} x {:.0} z {:.0} day {} {:02}:{:02} in {}: {} ({}, {}) caught {} ({}, {}) {:?} jolt {:.2} {:?} {:?} sore {} again {} saw {:?}",
                    s.serial,
                    s.at,
                    d.rooms[s.room].x,
                    d.rooms[s.room].y,
                    s.at / 1440,
                    s.at % 1440 / 60,
                    s.at % 60,
                    d.rooms[s.room].name,
                    d.people[s.who].name,
                    d.bodies[d.people[s.who].body].key,
                    d.people[s.who].age,
                    d.people[s.other].name,
                    d.bodies[d.people[s.other].body].key,
                    d.people[s.other].age,
                    s.landed,
                    s.jolt,
                    s.took,
                    s.manner,
                    s.sore,
                    s.again,
                    s.saw.len()
                );
                assert_eq!(s.at, minute);
                assert!(s.who != s.other && !d.rooms[s.room].private);
                assert!(sim.tail_of(s.who).is_some());
                assert_eq!(s.took == Took::Hopped, s.jolt == 0.);
                let e = sim.s.event(s.event).unwrap();
                assert!(e.detail.contains(&d.people[s.other].name) && !e.said.is_empty());
                by_hour[(s.at % 1440 / 60) as usize] += 1;
                seen = n;
            }
        }
        println!("by hour: {by_hour:?}");
        for e in sim.s.events.iter().filter(|e| matches!(e.payload, Payload::Sweep { .. })) {
            println!("{} [{}] {} {:?}", e.time, e.kind, e.detail, e.said.iter().map(|l| l.text.as_str()).collect::<Vec<_>>());
        }
        for t in sim.sweep_told("") {
            println!("TOLD day {} · {} · {}", t.day, t.headline, t.story);
        }
        assert!(seen >= 9, "nine days and only {seen} tails found anybody");
        assert!(seen <= 190, "{seen} in sixteen days is a plague");
        let closed = sim.sweeps().iter().filter(|s| s.closed.is_some()).count();
        assert!(closed + 1 >= sim.sweeps().len());
        assert!(sim.sweeps().iter().any(|s| s.floored()), "nobody went down in nine days");
        assert!(sim.audit().is_empty(), "{:?}", sim.audit());
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.sweeps(), sim.sweeps());
    }
}
