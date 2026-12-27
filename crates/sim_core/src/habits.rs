//! The usual place, empty.
//!
//! Nobody on the island is given a routine. Each resident chooses, hour by
//! hour, from what the day offers. But choices repeat, and other people
//! come to count on that: the same stool at the Hall yard at noon, the same
//! bench at the forge by nine. This module keeps that ledger and nothing
//! else. On every hour it writes down where each settled resident is, and a
//! place somebody has been at the same hour for days running becomes their
//! usual one.
//!
//! When a resident's usual place is empty of them, and they are somewhere
//! they do not ordinarily go at all (or in bed with a cold), one of the
//! regulars who is there, and who knows them, notices. That is all the
//! regular knows: the empty place. Where the missing one really is, and
//! what took them there, is on the record of their own decision, for an
//! observer to follow. The regular carries the question until the two next
//! talk, and then asks it (`dialogue.rs`); the answer is what happened.
//!
//! Nothing here plans an absence or picks a reason. Whatever new thing the
//! island learns to do becomes a reason somebody was not where they always
//! are.
use super::*;
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "habit";
/// The provider of a walk to find someone who was missed and ask.
pub const ASK: &str = "go and ask after someone missed";
/// How long a regular lets it lie before going to look.
const LET_LIE: Minute = 60;
/// How many hours running at one place before a regular expects it.
const STRONG: u8 = 6;
/// A regular of a place is there at that hour this often.
const KNOWN: u8 = 3;
/// A habit is no surer than this, so it can be unlearned in a week or so.
const CAP: u8 = 12;
/// How many a village notices in a day, and the island in an hour. People
/// are missed more often than this; these are the ones worth a remark.
const A_DAY: usize = 2;
/// A habit kept this long is missed whatever the reason.
const LONG: u8 = 9;
const AN_HOUR: usize = 1;
/// How long before the same person is remarked on again.
const AGAIN: Minute = 4 * 1440;
/// How long a regular carries the question before letting it go.
const CARRIED: Minute = 3 * 1440;
/// How many the island remembers.
const KEPT: usize = 60;

/// Where one resident usually is at one hour of the day, and how sure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usual(pub u32, pub u8);

/// What the missing one was really doing, as their own decision recorded it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instead {
    /// The place they were, or were walking to.
    pub room: Id,
    pub act: Act,
    /// Still on the way there when they were missed.
    #[serde(default)]
    pub on_the_way: bool,
    /// The provider of the choice (`Reason::provider`), if it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub need: Option<Need>,
    /// Whoever the choice was about, or whoever they were with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Id>,
    /// Kept in by a cold.
    #[serde(default)]
    pub ill: bool,
    /// Why, in a story's words, from the decision itself (`Reason::tell`):
    /// "They wanted company, and they were fond of the company."
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
}

impl Instead {
    /// What they were doing there, to follow "Hal was": "eating", "with
    /// Mara", "in bed with a cold".
    pub fn doing(&self, d: &Content) -> String {
        let with = self.with.map(|j| first(&d.people[j].name).to_string());
        if self.ill && d.rooms[self.room].rule() == Entry::Household {
            return "in bed with a cold".into();
        }
        // A choice with a name of its own, unless the name is the place's.
        let place = d.rooms[self.room].name.to_lowercase();
        let named = self
            .provider
            .as_deref()
            .filter(|p| !GENERAL.contains(p) && !place.contains(&p.to_lowercase()));
        match (self.act, with, named) {
            (Talk, Some(j), _) => format!("talking with {j}"),
            (Assist, Some(j), _) => format!("giving {j} a hand"),
            (_, with, Some(p)) => {
                let what = match p.split(' ').next() {
                    Some("a" | "an" | "the") => format!("there for {p}"),
                    // "shore fishing", "dice cups", "tug of war".
                    _ => format!("there for the {p}"),
                };
                match with {
                    Some(j) => format!("{what}, with {j}"),
                    None => what,
                }
            }
            (Eat, with, _) => match with {
                Some(j) => format!("eating with {j}"),
                None => "eating".into(),
            },
            (Work, ..) => "at work".into(),
            (Wait, ..) => "waiting".into(),
            (Rest, ..) => "sitting down".into(),
            (Service, ..) => "on charge".into(),
            (Sleep | Wake, ..) => "asleep".into(),
            (_, Some(j), _) => format!("with {j}"),
            _ => "passing the time".into(),
        }
    }

    /// The same, as the one who was missed says it: where, and the first
    /// thing the decision turned on.
    pub fn answer(&self, d: &Content, home: bool) -> String {
        let place = if home { "At home".to_string() } else {
            let spoken = d.rooms[self.room].spoken();
            let at = if d.rooms[self.room].outdoor { "Out at" } else { "At" };
            format!("{at} {spoken}")
        };
        if self.ill {
            return "In bed with a cold. You'd not have wanted me.".into();
        }
        let why = self
            .because
            .as_deref()
            .map(|b| b.split([',', '.']).next().unwrap_or(b).to_string())
            .map(|b| {
                b.replace("They were", "I was")
                    .replace("They ", "I ")
                    .replace("It was", "I was")
                    .replace("It could", "I could")
                    .replace(" they were", " I was")
                    .replace(" they ", " I ")
                    .replace(" their ", " my ")
                    .replace(" them", " me")
            });
        let mut doing = self.doing(d);
        if let Some(rest) = doing.strip_prefix("there for ") {
            doing = format!("for {rest}");
        }
        let doing = doing.strip_prefix("at ").map_or(doing.clone(), |w| format!("at {w}"));
        match why {
            Some(why) if !matches!(self.act, Talk | Assist) => format!("{place}, {doing}. {why}."),
            _ => format!("{place}, {doing}."),
        }
    }
}

/// The providers every day is made of. A choice from any other has a name
/// worth saying: "dice cups", "a plan to meet".
const GENERAL: [&str; 9] = ["body", "shift", "haulage", "rest", "leisure", "company", "errands", "chores", ""];

/// Somebody was not where they always are, and somebody noticed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Missed {
    pub serial: u32,
    /// The one who was missed, and the regular who noticed.
    pub who: Id,
    pub by: Id,
    /// The usual place, the hour of the day, and how many days running.
    pub usual: Id,
    pub hour: u8,
    pub run: u8,
    pub at: Minute,
    /// How long a walk it was from the usual place to where they were, if
    /// there was a way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walk: Option<Minute>,
    pub instead: Instead,
    /// The noticing, as an event, and the missing one's own last step.
    pub event: u64,
    pub cause: u64,
    /// What the regular said to the empty place.
    pub said: Vec<Line>,
    /// When the two next talked and the question was asked, the event, and
    /// what was said.
    /// The regular went to find them, whether or not it came to a word.
    #[serde(default)]
    pub sought: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<(Minute, u64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answer: Vec<Line>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Habits {
    /// Every resident's day, hour by hour.
    #[serde(default)]
    days: Vec<Vec<Usual>>,
    /// Questions still carried, then the ones asked or let go.
    #[serde(default)]
    pub open: Vec<Missed>,
    #[serde(default)]
    pub kept: VecDeque<Missed>,
    #[serde(default)]
    serial: u32,
}

impl Habits {
    pub fn is_empty(&self) -> bool {
        self.days.is_empty() && self.open.is_empty() && self.kept.is_empty()
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// "nine in the morning", for the hour of a habit.
pub fn hour_words(hour: u8) -> String {
    const N: [&str; 12] = [
        "twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    ];
    match hour {
        0 => "midnight".into(),
        12 => "noon".into(),
        1..=11 => format!("{} in the morning", N[hour as usize]),
        13..=17 => format!("{} in the afternoon", N[hour as usize - 12]),
        _ => format!("{} at night", N[hour as usize % 12]),
    }
}

impl Sim {
    /// The place a room belongs to, as a neighbour would name it: any room
    /// of a home is that home.
    pub fn habit_place(&self, room: Id) -> Id {
        let d = &self.s.data;
        if d.rooms[room].rule() == Entry::Household {
            d.household_room(room)
        } else {
            room
        }
    }

    /// Where this resident usually is at this hour of the day, and for how
    /// many days running, once it is a habit somebody could count on.
    pub fn usual_place(&self, i: Id, hour: u8) -> Option<(Id, u8)> {
        let u = self.s.habits.days.get(i)?.get(hour as usize)?;
        (u.1 >= STRONG).then_some((u.0 as Id, u.1))
    }

    /// Everything noticed, newest last: the questions let go or asked, then
    /// the ones still carried.
    pub fn missed(&self) -> impl Iterator<Item = &Missed> {
        self.s.habits.kept.iter().chain(&self.s.habits.open)
    }

    /// The question this regular is still carrying about that resident.
    pub fn wondering(&self, by: Id, who: Id) -> Option<&Missed> {
        self.s.habits.open.iter().find(|m| m.by == by && m.who == who)
    }

    /// Whom this regular would go and find now, to ask: the room they are
    /// in and the walk. Not the same hour, not across the water, and
    /// nobody is woken or chased down the road for it.
    pub(crate) fn asking_goal(&self, i: Id) -> Option<(Id, Id, Minute)> {
        let now = self.s.clock.now;
        let m = self
            .s
            .habits
            .open
            .iter()
            .find(|m| m.by == i && !m.sought && now >= m.at + LET_LIE)?;
        if !self.within_reach(i, m.who) {
            return None;
        }
        let (a, b) = (self.get(i), self.get(m.who));
        if matches!(b.act, Sleep | Wake | Travel) || !self.can_interrupt_routine(m.who) {
            return None;
        }
        if b.room == a.room {
            return Some((m.who, b.room, 0));
        }
        self.walk_estimate(i, a.room, b.room).map(|walk| (m.who, b.room, walk))
    }

    /// The regular has walked over. Once is enough: whatever comes of the
    /// talk, they do not go looking a second time.
    pub(crate) fn sought_out(&mut self, i: Id, peer: Id) {
        if let Some(m) = self.s.habits.open.iter_mut().find(|m| m.by == i && m.who == peer) {
            m.sought = true;
        }
    }

    /// What `i` is doing now, as their own decision recorded it.
    fn instead(&self, i: Id) -> Instead {
        let a = self.get(i);
        let now = self.s.clock.now;
        let ill = a.ill_until > now;
        let d = &self.s.data;
        let because = |why: Option<&Reason>| {
            let why = why?;
            let counter = |c: Id| d.rooms[d.objects[c].room].spoken();
            Some(match (why.counter_fallback, why.passed_over_route) {
                (Some(CounterFallback::SoldOut(c)), _) => format!("They found {} sold out.", counter(c)),
                (Some(CounterFallback::Shut(c)), _) => format!("They found nobody serving at {}.", counter(c)),
                (Some(CounterFallback::BelievedClosed(c)), _) => format!("They believed {} was closed.", counter(c)),
                (Some(CounterFallback::RunningLow(c)), _) => format!("They saw {} running low.", counter(c)),
                (Some(CounterFallback::RecentlyUnavailable(c)), _) => {
                    format!("They had been turned away from {} already.", counter(c))
                }
                (None, Some(room)) => format!("They could not get through to {}.", d.rooms[room].spoken()),
                _ => why.tell(),
            })
        };
        if a.act == Travel
            && let Some(plan) = &a.plan
        {
            return Instead {
                room: self.habit_place(plan.to),
                act: plan.act,
                on_the_way: true,
                provider: plan.why.as_ref().map(|w| w.provider.clone()),
                need: plan.why.as_ref().map(|w| w.need),
                with: plan.peer,
                ill,
                because: because(plan.why.as_ref()).filter(|_| !ill),
            };
        }
        let why = a
            .activity_reason
            .as_ref()
            .filter(|r| r.act == a.act && r.start == a.start)
            .map(|r| &r.reason);
        Instead {
            room: self.habit_place(a.room),
            act: a.act,
            on_the_way: false,
            provider: why.map(|w| w.provider.clone()),
            need: why.map(|w| w.need),
            with: a.partner,
            ill,
            because: because(why).filter(|_| !ill),
        }
    }

    /// On the hour: write down where everyone is, and let the regulars of
    /// each place miss whoever is not there.
    pub(super) fn mark_habits(&mut self) {
        let now = self.s.clock.now;
        let hour = (now % 1440 / 60) as usize;
        let n = self.agents.len();
        if self.s.habits.days.len() < n {
            self.s.habits.days.resize(n, vec![Usual::default(); 24]);
        }
        // A question nobody got round to asking is let go, not forgotten.
        let (open, lapsed): (Vec<Missed>, Vec<Missed>) =
            std::mem::take(&mut self.s.habits.open).into_iter().partition(|m| now < m.at + CARRIED);
        self.s.habits.open = open;
        self.s.habits.kept.extend(lapsed);
        // Where everyone is, or is headed.
        let mut absent: Vec<(Id, Id, u8, Instead)> = vec![];
        let mut settled: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        for i in 0..n {
            let Some(p) = self.active_resident(i) else { continue };
            if p.born_at.is_some() {
                continue;
            }
            let home = p.home;
            let a = self.get(i);
            let was = self.s.habits.days[i][hour];
            let instead = self.instead(i);
            let here = instead.room;
            if a.act != Travel {
                // Whoever is free to look round: not asleep, and not
                // deep in talk or with their hands on someone's job.
                if !matches!(a.act, Sleep | Wake | Talk | Assist) {
                    settled.entry(here).or_default().push(i);
                }
                let u = &mut self.s.habits.days[i][hour];
                if u.1 > 0 && u.0 as Id == here {
                    u.1 = (u.1 + 1).min(CAP);
                } else if u.1 <= 1 {
                    *u = Usual(here as u32, 1);
                } else {
                    u.1 -= if u.1 >= STRONG { 2 } else { 1 };
                }
            }
            // Being out of the house is not news. Being out of the place
            // they go to is, if where they are instead is none of theirs:
            // somewhere they go at some other hour is only a day running
            // late or early.
            let home = self.habit_place(home);
            if was.1 >= STRONG && was.0 as Id != here && was.0 as Id != home {
                let theirs = self.s.habits.days[i].iter().any(|u| u.1 >= 1 && u.0 as Id == here);
                if !theirs || (instead.ill && here == home) {
                    absent.push((i, was.0 as Id, was.1, instead));
                }
            }
        }
        // Whoever would be missed most, first.
        let day = now / 1440;
        let today = |m: &Missed, x: Id| m.at / 1440 == day && (m.who == x || m.by == x);
        // Said once, it is not said again of the same person for a while.
        let lately = |x: Id| self.missed().any(|m| m.who == x && now < m.at + AGAIN);
        let mut noticed: Vec<(i32, Id, Id, Id, u8, Instead)> = absent
            .into_iter()
            .filter(|&(i, ..)| !self.missed().any(|m| today(m, i)) && !lately(i))
            .filter_map(|(i, usual, run, instead)| {
                // A regular: here now, here at this hour as a rule, and
                // close to the one who is not.
                let (known, by) = settled
                    .get(&usual)
                    .into_iter()
                    .flatten()
                    .copied()
                    .filter(|&j| {
                        j != i
                            && self.s.data.people[j].born_at.is_none()
                            && self.s.habits.days[j][hour].1 >= KNOWN
                            && self.s.habits.days[j][hour].0 as Id == usual
                            && !self.missed().any(|m| today(m, j))
                    })
                    .filter_map(|j| {
                        let bond = self.get(j).bonds.get(&i)?;
                        let known = bond.familiar as i32 * 3 + bond.trust + if bond.friends.is_some() { 30 } else { 0 };
                        (bond.familiar >= 2 && bond.feud.is_none() && bond.rift.is_none()).then_some((known, j))
                    })
                    .max_by_key(|&(known, j)| (known, std::cmp::Reverse(j)))?;
                let named = instead.provider.as_deref().is_some_and(|p| !GENERAL.contains(&p));
                let telling = i32::from(instead.ill) * 40
                    + i32::from(instead.with.is_some()) * 20
                    + i32::from(named) * 30;
                // An ordinary hour somewhere else is only worth a remark
                // from someone who has seen the habit kept a long while.
                (telling > 0 || run >= LONG).then_some((run as i32 * 10 + known.min(60) + telling, i, by, usual, run, instead))
            })
            .collect();
        noticed.sort_by_key(|&(score, i, ..)| (std::cmp::Reverse(score), i));
        let mut this_hour = 0;
        for (_, i, by, usual, run, instead) in noticed {
            let district = self.s.data.district(usual);
            let there = self
                .missed()
                .filter(|m| m.at / 1440 == day && self.s.data.district(m.usual) == district)
                .count();
            if this_hour >= AN_HOUR {
                break;
            }
            if there >= A_DAY || self.missed().any(|m| today(m, by)) {
                continue;
            }
            this_hour += 1;
            self.miss(i, by, usual, hour as u8, run, instead);
        }
    }

    /// `by` looks round for `who` and does not find them.
    fn miss(&mut self, who: Id, by: Id, usual: Id, hour: u8, run: u8, instead: Instead) {
        let now = self.s.clock.now;
        let (name, them) = (self.name(by), self.name(who));
        let place = self.s.data.rooms[usual].spoken();
        let at_home = usual == self.habit_place(self.s.data.people[who].home);
        let aloud = [
            format!("No {} today?", first(&them)),
            format!("Where's {} got to?", first(&them)),
            format!("{}'s never late.", first(&them)),
            format!("That's {}'s place. Where are they?", first(&them)),
            format!("Not like {} to miss this.", first(&them)),
        ];
        let text = aloud[(draw(self.s.seed, by, now ^ 0x4ab1) % aloud.len() as u64) as usize].clone();
        let detail = if at_home {
            format!(
                "{name} looked round for {them}, who is at home at {} as a rule, {run} days running. “{text}”",
                hour_words(hour)
            )
        } else {
            format!(
                "{name} looked round {place} for {them}, who is there at {} as a rule, {run} days running. “{text}”",
                hour_words(hour)
            )
        };
        let cause = self.get(who).cause;
        let serial = self.s.habits.serial + 1;
        self.s.habits.serial = serial;
        let event = self.log(by, SYSTEM, "missed", Some(who), detail, Payload::Habit { serial }, vec![cause]);
        let said = vec![Line { who: by, text }];
        if let Some(e) = self.s.event_mut(event) {
            e.said = said.clone();
        }
        self.remember(by, event, format!("{them} was not at {place} when they always are."));
        self.s.habits.open.push(Missed {
            serial,
            who,
            by,
            usual,
            hour,
            run,
            at: now,
            walk: self.walk_estimate(by, usual, instead.room),
            instead,
            event,
            cause,
            said,
            sought: false,
            asked: None,
            answer: vec![],
        });
        let all = self.s.habits.open.len() + self.s.habits.kept.len();
        for _ in KEPT..all {
            self.s.habits.kept.pop_front();
        }
    }
}

impl Sim {
    /// The two are talking, on good terms, and one of them has been
    /// carrying the question: it is asked, and answered with what happened.
    /// Returns the lines of the conversation `talk` between `i` and `j`.
    pub(super) fn ask_after_absence(&mut self, talk: u64, i: Id, j: Id) -> Option<Vec<Line>> {
        let now = self.s.clock.now;
        let at = self
            .s
            .habits
            .open
            .iter()
            .position(|m| ((m.by == i && m.who == j) || (m.by == j && m.who == i)) && now >= m.at + 30)?;
        let mut m = self.s.habits.open.remove(at);
        let d = &self.s.data;
        let (by, who) = (first(&d.people[m.by].name).to_string(), first(&d.people[m.who].name).to_string());
        let place = d.rooms[m.usual].spoken();
        let when = match now / 1440 - m.at / 1440 {
            0 => "earlier".to_string(),
            1 => "yesterday".to_string(),
            n => format!("{n} days back"),
        };
        let pick = |salt: u64, n: usize| (draw(self.s.seed, m.by, m.at ^ salt) % n as u64) as usize;
        let ask = [
            format!("You weren't at {place} {when}. I looked."),
            format!("Missed you at {place} {when}, {who}."),
            format!("{place}, {when}. Your place was empty."),
            format!("I kept looking at the door {when}, {who}."),
        ][pick(0x51, 4)]
        .clone();
        let ask = ask[..1].to_uppercase() + &ask[1..];
        let home = m.instead.room == self.habit_place(d.people[m.who].home);
        let answer = m.instead.answer(d, home);
        let friends = self.friends(m.by, m.who);
        let close = if m.instead.ill {
            ["I'd have brought soup.", "You look better for it.", "Next time send word."][pick(0x52, 3)]
        } else if m.instead.with == Some(m.by) {
            "So you were. I never thought to look."
        } else if friends {
            ["I kept your place anyway.", "You could have said.", "And was it worth it?", "Next time I'm coming too."][pick(0x53, 4)]
        } else {
            ["Well. It was noticed.", "It was quiet without you.", "Fair enough.", "I only wondered."][pick(0x54, 4)]
        };
        let lines = if m.by == i {
            vec![
                Line { who: m.by, text: ask },
                Line { who: m.who, text: answer },
                Line { who: m.by, text: close.into() },
            ]
        } else {
            // The missed one walked up first and got the question for a hello.
            vec![
                Line { who: m.who, text: format!("{by}.") },
                Line { who: m.by, text: ask },
                Line { who: m.who, text: answer },
                Line { who: m.by, text: close.into() },
            ]
        };
        let detail = format!(
            "{by} asked {who} about {place}. “{}” “{}”",
            lines[lines.len().min(3) - 2].text,
            lines[lines.len().min(3) - 1].text
        );
        let (asker, missed, usual) = (m.by, m.who, m.usual);
        let event = self.log(asker, SYSTEM, "asked", Some(missed), detail, Payload::Habit { serial: m.serial }, vec![m.event, talk]);
        // To have been missed is to be told you belong somewhere.
        self.bond_over(asker, missed, 1);
        let a = self.edit(missed);
        a.mood = (a.mood + 4).min(100);
        let spoken = self.s.data.rooms[usual].spoken();
        self.remember(missed, event, format!("{by} noticed when I was not at {spoken}, and asked."));
        m.asked = Some((now, event));
        m.answer = lines.clone();
        self.s.habits.kept.push_back(m);
        Some(lines)
    }

    /// The Chronicle's account of each absence that was noticed.
    pub fn habit_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.missed()
            .filter_map(|m| {
                let name = |i: Id| first(&d.people[i].name).to_string();
                let (by, who) = (name(m.by), name(m.who));
                let place = d.rooms[m.usual].spoken();
                let home = m.instead.room == self.habit_place(d.people[m.who].home);
                let found = if home { "at home".to_string() } else { format!("at {}", d.rooms[m.instead.room].spoken()) };
                let headline = if m.asked.is_some() {
                    format!("{by} asked where {who} had been")
                } else {
                    format!("{who} was not at {place}, and {by} noticed")
                };
                let mut story = format!(
                    "{who} had been at {place} at {} for {} days running, and then was not. {by} looked round. “{}” {who} was {found}, {}.",
                    hour_words(m.hour),
                    m.run,
                    m.said.first().map_or("", |l| l.text.as_str()),
                    m.instead.doing(d),
                );
                if let Some(because) = &m.instead.because {
                    write!(story, " {because}").unwrap();
                }
                let mut cited = vec![m.event];
                let mut last = (m.event, m.at);
                if let Some((at, event)) = m.asked {
                    write!(story, " When the two next talked, {by} asked.").unwrap();
                    for line in &m.answer {
                        write!(story, " “{}”", line.text).unwrap();
                    }
                    cited.push(event);
                    last = (event, at);
                } else if !self.s.habits.open.iter().any(|o| o.serial == m.serial) {
                    write!(story, " {by} never did ask.").unwrap();
                }
                if !needle.is_empty()
                    && !story.to_lowercase().contains(needle)
                    && !headline.to_lowercase().contains(needle)
                {
                    return None;
                }
                let mut people = vec![m.by, m.who];
                people.extend(m.instead.with.filter(|w| !people.contains(w)));
                Some(Told {
                    opening: m.event,
                    last: last.0,
                    day: last.1 / 1440,
                    category: "Habits",
                    headline,
                    story,
                    cited,
                    people,
                    rooms: vec![m.usual, m.instead.room],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over twelve days people are missed only from places that were
    /// really theirs, by regulars who were really there and free to look;
    /// the island says it of few, never twice running of the same person;
    /// and a question that gets asked is answered with where they were.
    #[test]
    fn a_regular_notices_and_the_answer_is_what_happened() {
        let mut sim = Sim::new(42, ISLAND);
        let mut seen = 0;
        for hour in 1..=(12 * 24) {
            sim.advance(hour * 60);
            let now = sim.s.clock.now;
            let new: Vec<Missed> = sim.missed().filter(|m| m.serial > seen).cloned().collect();
            assert!(new.len() <= AN_HOUR, "{} noticed in one hour", new.len());
            for m in new {
                seen = seen.max(m.serial);
                let d = &sim.s.data;
                assert_eq!(m.at, now);
                assert!(m.run >= STRONG && m.by != m.who);
                assert_ne!(m.usual, m.instead.room);
                assert_ne!(m.usual, sim.habit_place(d.people[m.who].home), "being out of the house is not news");
                let by = sim.get(m.by);
                assert_eq!(sim.habit_place(by.room), m.usual);
                // Whoever looked round may pick up a load and set out with
                // it in the same minute.
                assert!(!matches!(by.act, Sleep | Wake | Talk | Assist | Travel) || by.start == now);
                assert!(sim.get(m.by).bonds[&m.who].familiar >= 2);
                assert_eq!(m.said.len(), 1);
                assert!(sim.s.event(m.event).is_some_and(|e| e.kind == "missed" && e.parents.contains(&m.cause)));
            }
        }
        let all: Vec<&Missed> = sim.missed().collect();
        assert!(all.len() >= 4, "only {} noticed", all.len());
        for (k, m) in all.iter().enumerate() {
            let day = m.at / 1440;
            let district = sim.s.data.district(m.usual);
            let there = all.iter().filter(|o| o.at / 1440 == day && sim.s.data.district(o.usual) == district).count();
            assert!(there <= A_DAY);
            assert!(!all[..k].iter().any(|o| o.who == m.who && m.at < o.at + AGAIN), "missed twice running");
        }
        let asked: Vec<&&Missed> = all.iter().filter(|m| m.asked.is_some()).collect();
        assert!(!asked.is_empty(), "nobody ever asked");
        for m in asked {
            let d = &sim.s.data;
            let (at, _) = m.asked.unwrap();
            assert!(at >= m.at + 30 && at < m.at + CARRIED);
            assert!(m.answer.len() >= 3);
            let home = m.instead.room == sim.habit_place(d.people[m.who].home);
            let answer = m.instead.answer(d, home);
            assert!(m.answer.iter().any(|l| l.who == m.who && l.text == answer));
            let place = d.rooms[m.instead.room].spoken();
            assert!(answer.contains(&place) || answer.starts_with("At home") || answer.contains("cold"), "{answer}");
            assert!(!answer.contains("They ") && !answer.contains(" they ") && !answer.contains(" their "), "{answer}");
        }
        let told = sim.habit_told("");
        assert_eq!(told.len(), all.len());
        assert!(told.iter().all(|t| t.category == "Habits" && !t.story.contains("  ")));
        let chronicle = crate::stories::Stories::default().told(&sim, None, 12);
        assert!(chronicle.iter().any(|t| t.category == "Habits"));
    }

    #[test]
    fn an_hour_and_an_answer_read_like_speech() {
        assert_eq!(hour_words(0), "midnight");
        assert_eq!(hour_words(9), "nine in the morning");
        assert_eq!(hour_words(12), "noon");
        assert_eq!(hour_words(15), "three in the afternoon");
        assert_eq!(hour_words(20), "eight at night");
    }

    /// A reading aid: `cargo test --release -p sim_core habits::tests::roll_call -- --ignored --nocapture`.
    #[test]
    #[ignore = "reading aid: who was missed over a fortnight, by whom, and where they were"]
    fn roll_call() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut seen = 0;
        for step in 1..=(14 * 48) {
            sim.advance(step * 30);
            for e in sim.s.events.iter().filter(|e| e.id > seen && e.system == SYSTEM) {
                println!("d{} {:02}:{:02} [{}] {}", e.time / 1440 + 1, e.time % 1440 / 60, e.time % 60, e.kind, e.detail);
                if let Payload::Habit { serial } = e.payload
                    && let Some(m) = sim.missed().find(|m| m.serial == serial)
                    && e.kind == "missed"
                {
                    let i = &m.instead;
                    println!(
                        "      -> {} {:?} {:?} need {:?} with {:?} ill {} on_the_way {}",
                        sim.s.data.rooms[i.room].name,
                        i.act,
                        i.provider,
                        i.need,
                        i.with.map(|w| sim.name(w)),
                        i.ill,
                        i.on_the_way
                    );
                }
            }
            seen = sim.s.events.back().map_or(seen, |e| e.id);
        }
        println!("sought {} asked {} of {}", sim.missed().filter(|m| m.sought).count(), sim.missed().filter(|m| m.asked.is_some()).count(), sim.missed().count());
        for t in sim.habit_told("") {
            println!("\n{} | {}", t.headline, t.story);
        }
    }
}
