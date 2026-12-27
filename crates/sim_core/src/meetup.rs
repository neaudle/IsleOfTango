//! A time and a place agreed in conversation, and what comes of it.
//!
//! Most talk ends where it began. This is the talk that leads somewhere: when
//! a conversation has gone well, the one who started it may ask the other to
//! meet later at a named place, at an hour they are free themselves. The
//! other answers from their own day: yes; or the shift they are written into
//! then, with an hour that suits them better; or the cold they are in bed
//! with; or the name of whoever they have already promised that evening.
//!
//! Then it is a promise both carry (`Agent::meetup`). Near the hour each
//! puts down what they are at and walks there (the `Keeping` provider).
//! Whoever is first waits. If both come they spend the better part of an
//! hour together. If one does not, the other waits half an hour, goes home
//! thinking less of them, and the reason is the true one: still at work,
//! asleep, laid up, still on the way, or simply forgot. The next time the
//! two talk, the one who did not come says so. A second chance can be refused.
//!
//! Every plan is kept as a [`Met`] in `State::meetups`, with what happened in
//! plain sentences and the words that were said.
use super::*;
use crate::dialogue::Line;
use crate::kitchen::clock;

/// The provider name a walk to a meeting has on its reason.
pub const MEETUP: &str = "a plan to meet";
/// The provider name of the walk to say sorry for a plan missed.
pub const SORRY: &str = "an apology owed";
/// How long the first to arrive waits for the other.
const WAIT: Minute = 30;
/// How much longer they wait for someone who is on the way.
const GRACE: Minute = 20;
/// How long the two stay together.
const TOGETHER: Minute = 40;
/// How many plans the island remembers.
const KEPT: usize = 60;
/// The longest walk from home to a meeting place.
const NEAR: Minute = 25;
/// The hours of the day people meet at, as minutes after midnight. They
/// stay clear of the three meals.
const SLOTS: [Minute; 9] = [600, 630, 900, 930, 960, 990, 1020, 1170, 1200];
/// How soon a plan can be for.
const NOTICE: Minute = 90;

/// How a plan ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    /// Both came.
    Kept,
    /// One waited and the other did not come.
    StoodUp,
    /// Neither went.
    Neither,
    /// One of them left the island before the day.
    Off,
}

/// Why the one who did not come did not come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Excuse {
    Ill,
    Asleep,
    Work,
    Meal,
    Errand,
    Wind,
    Forgot,
    OnWay,
    Talking,
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Delay {
    reason: Excuse,
    room: Id,
    dish: Option<Id>,
}

/// The promise one of the two is carrying.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meetup {
    pub serial: u32,
    pub with: Id,
    pub room: Id,
    pub at: Minute,
    /// The event in which it was agreed.
    #[serde(default)]
    pub event: u64,
    /// When they got to the place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrived: Option<Minute>,
    /// What occupied them at the agreed hour, before a wait or a walk
    /// can overwrite the very thing that held them up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delay: Option<Delay>,
    /// Whether the hour has been remembered: they put down what they were at.
    #[serde(default)]
    pub stirred: bool,
    /// The hour went by unnoticed.
    #[serde(default)]
    pub forgot: bool,
    /// They missed the last one and promised this one.
    #[serde(default)]
    pub owed: bool,
}

/// One plan and what came of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Met {
    pub serial: u32,
    pub made: Minute,
    /// The guest (with) mentioned a birthday and the asker offered company.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub birthday: bool,
    /// A first date, including another attempt after an apology.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub date: bool,
    /// Who needed company after being turned down, even if the friend
    /// is the one who winds up waiting or apologizing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comfort: Option<Id>,
    /// Where the pair worked together before deciding to meet off duty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helped_at: Option<Id>,
    /// Who asked.
    pub who: Id,
    pub with: Id,
    pub room: Id,
    pub at: Minute,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<(Minute, End)>,
    /// Who did not come and why, when one waited in vain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub absent: Option<(Id, Excuse)>,
    /// What the absent one was doing instead, to follow their name:
    /// "was still at work at the smokehouse".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// Whether the one who did not come has since said sorry.
    #[serde(default)]
    pub mended: bool,
    /// The earlier plan this one makes up for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u32>,
    /// The event that tells it best so far.
    #[serde(default)]
    pub event: u64,
    /// What happened, in order, in plain sentences.
    #[serde(default)]
    pub steps: Vec<(Minute, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Line>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meetups {
    #[serde(default)]
    pub made: VecDeque<Met>,
    #[serde(default)]
    serial: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Invitation {
    Ordinary,
    Birthday,
    AfterHelp { room: Id, repaid: bool },
}

/// What a meeting place is like, for the words said there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    View,
    Shore,
    Sit,
    Hall,
}

/// A place worth meeting at: its room key, how one asks, what it is called
/// in a sentence, and what it is like.
const VENUES: &[(&str, &str, &str, Kind)] = &[
    ("reach-lookout", "Come up to the Lookout with me", "the Lookout", Kind::View),
    ("reach-north-point", "Walk down to Kettle strand with me", "Kettle strand", Kind::Shore),
    ("reach-harbor", "Come down to the Harbor with me", "the Harbor", Kind::Shore),
    ("reach-beer-hall", "Come for a glass at the Beer Hall with me", "the Beer Hall", Kind::Hall),
    ("reach-market-walk", "Take a turn along Market walk with me", "Market walk", Kind::Sit),
    ("bay-strand", "Walk along Lantern strand with me", "Lantern strand", Kind::Shore),
    ("bay-pavilion", "Sit with me at the Pavilion", "the Pavilion", Kind::Sit),
    ("bay-ridge", "Climb the Ridge with me", "the Ridge", Kind::View),
    ("bay-pier-walk", "Take a turn along Pier walk with me", "Pier walk", Kind::Shore),
    ("light-rocks", "Come out on Cape rocks with me", "Cape rocks", Kind::Shore),
    ("light-yard", "Sit out in the Lighthouse yard with me", "the Lighthouse yard", Kind::View),
    ("kitt-strand", "Walk along Kittiwake strand with me", "Kittiwake strand", Kind::Shore),
    ("kitt-rise", "Climb the rise with me", "the rise", Kind::View),
    ("alder-road-yard", "Sit out in the Road yard with me", "the Road yard", Kind::Sit),
    ("drift-strand", "Walk along Driftbank strand with me", "Driftbank strand", Kind::Shore),
    ("switch-yard", "Sit out in the Switchback yard with me", "the Switchback yard", Kind::Sit),
    ("mast-yard", "Sit out in the Landing yard with me", "the Landing yard", Kind::Sit),
];

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// "ten", "half past seven", "a quarter to six".
pub(crate) fn hour_words(at: Minute) -> String {
    const NAMES: [&str; 12] = [
        "twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven",
    ];
    let (h, m) = ((at % 1440 / 60) as usize, at % 60);
    match m {
        0 => NAMES[h % 12].to_string(),
        15 => format!("a quarter past {}", NAMES[h % 12]),
        30 => format!("half past {}", NAMES[h % 12]),
        45 => format!("a quarter to {}", NAMES[(h + 1) % 12]),
        _ => clock(at),
    }
}

/// "this evening", "tomorrow afternoon".
pub(crate) fn day_words(now: Minute, at: Minute) -> String {
    let part = match at % 1440 / 60 {
        0..=11 => "morning",
        12..=17 => "afternoon",
        _ => "evening",
    };
    match (at / 1440).saturating_sub(now / 1440) {
        0 => format!("this {part}"),
        1 => format!("tomorrow {part}"),
        _ => format!("the {part} after next"),
    }
}

/// "at half past seven this evening".
fn when_words(now: Minute, at: Minute) -> String {
    format!("at {} {}", hour_words(at), day_words(now, at))
}

/// "12 minutes", "half an hour".
fn minutes_words(n: Minute) -> String {
    match n {
        0..=1 => "a minute".into(),
        28..=33 => "half an hour".into(),
        43..=48 => "three quarters of an hour".into(),
        56..=65 => "an hour".into(),
        _ => format!("{n} minutes"),
    }
}

impl Plan {
    pub fn is_meetup(&self) -> bool {
        self.act == Act::Talk && self.why.as_ref().is_some_and(|why| why.provider == MEETUP)
    }
}

impl Sim {
    /// Every plan to meet the island remembers, oldest first.
    pub fn meetups(&self) -> &VecDeque<Met> {
        &self.s.meetups.made
    }

    fn met_mut(&mut self, serial: u32) -> Option<&mut Met> {
        self.s.meetups.made.iter_mut().rev().find(|m| m.serial == serial)
    }

    /// What each of two people is called beside the other: first names,
    /// unless they share one.
    fn called(&self, a: Id, b: Id) -> (String, String) {
        let (na, nb) = (self.name(a), self.name(b));
        if first(&na) == first(&nb) {
            (na, nb)
        } else {
            (first(&na).to_string(), first(&nb).to_string())
        }
    }

    fn met_step(&mut self, serial: u32, text: String) {
        let now = self.s.clock.now;
        if let Some(m) = self.met_mut(serial) {
            m.steps.push((now, text));
        }
    }

    fn venue(&self, room: Id) -> Option<&'static (&'static str, &'static str, &'static str, Kind)> {
        let key = self.s.data.rooms[room].key.as_str();
        VENUES.iter().find(|v| v.0 == key)
    }

    /// What the meeting place is called in a sentence: "the Lookout".
    pub fn meeting_place(&self, room: Id) -> String {
        self.venue(room)
            .map_or_else(|| self.s.data.rooms[room].spoken(), |v| v.2.to_string())
    }

    /// Whether the resident's written hours leave them free at `t`.
    fn free_at(&self, i: Id, t: Minute) -> bool {
        if t / 1440 % 7 >= 5 {
            return true;
        }
        let (open, minutes) = self.s.data.work_schedule(i, false);
        let clear = |t: Minute| (t % 1440 + 1440 - open % 1440) % 1440 >= minutes;
        minutes == 0 || (clear(t) && clear(t - 30))
    }

    /// The hours from `now + NOTICE` to the end of tomorrow that people meet at.
    fn slots(now: Minute) -> impl Iterator<Item = Minute> {
        let day = now / 1440;
        (0..2u64)
            .flat_map(move |d| SLOTS.iter().map(move |s| (day + d) * 1440 + s))
            .filter(move |&t| t >= now + NOTICE)
    }

    fn may_meet(&self, i: Id) -> bool {
        self.active_resident(i).is_some_and(|p| {
            p.machine.is_none() && p.born_at.is_none() && p.age >= 16
        })
    }

    /// A place both live within a short walk of, in the settlement both live in.
    fn meeting_room(&self, i: Id, j: Id, at: Minute) -> Option<Id> {
        let d = &self.s.data;
        let (hi, hj) = (d.people[i].home, d.people[j].home);
        let local = d.district(hi);
        if d.district(hj) != local {
            return None;
        }
        let wet = self.weather().precip;
        let dusk = at % 1440 >= 1140;
        let now = self.s.clock.now;
        let mut found: Vec<(Id, u64)> = Vec::new();
        for (n, v) in VENUES.iter().enumerate() {
            let Some(room) = d.rooms.iter().position(|r| r.key == v.0) else {
                continue;
            };
            let r = &d.rooms[room];
            if d.district(room) != local || r.private || r.rule() != Entry::Public || (wet && r.outdoor) {
                continue;
            }
            if v.3 == Kind::Hall && at % 1440 < 960 {
                continue;
            }
            let near = |x: Id, home: Id| {
                home == room || self.walk_estimate(x, home, room).is_some_and(|w| w <= NEAR)
            };
            if !near(i, hi) || !near(j, hj) {
                continue;
            }
            // A view is for the last of the light.
            let weight = if dusk && v.3 == Kind::View { 0 } else { 1 };
            found.push((room, weight * 1000 + draw(self.s.seed, i * 311 + j, now + n as u64 * 13) % 1000));
        }
        found.into_iter().min_by_key(|&(_, w)| w).map(|(room, _)| room)
    }

    /// The plan this resident let the other down over and has not yet
    /// answered for.
    pub(super) fn let_down(&self, absent: Id, waited: Id) -> Option<u32> {
        self.s
            .meetups
            .made
            .iter()
            .rev()
            .find(|m| {
                !m.mended
                    && m.end.is_some_and(|(_, e)| e == End::StoodUp)
                    && m.absent.is_some_and(|(x, _)| x == absent)
                    && (m.who == waited || m.with == waited)
            })
            .map(|m| m.serial)
    }

    /// Writes the promise onto both and into the island's record.
    #[allow(clippy::too_many_arguments)]
    fn agree(&mut self, i: Id, j: Id, room: Id, at: Minute, event: u64, owed: Option<(Id, u32)>, step: String) -> u32 {
        let now = self.s.clock.now;
        self.s.meetups.serial += 1;
        let serial = self.s.meetups.serial;
        for (x, y) in [(i, j), (j, i)] {
            let promised = owed.is_some_and(|(who, _)| who == x);
            // The hour slips by the careless; never one who has promised twice.
            let duty = self.s.data.people[x].duty;
            let forgot = !promised
                && draw(self.s.seed, x, at + 77) % 100 < (14 - duty / 6).clamp(3, 14) as u64;
            self.edit(x).meetup = Some(Meetup {
                serial,
                with: y,
                room,
                at,
                event,
                arrived: None,
                delay: None,
                stirred: false,
                forgot,
                owed: promised,
            });
        }
        self.s.meetups.made.push_back(Met {
            serial,
            made: now,
            birthday: false,
            date: false,
            comfort: None,
            helped_at: None,
            who: i,
            with: j,
            room,
            at,
            end: None,
            absent: None,
            why: String::new(),
            mended: false,
            after: owed.map(|(_, s)| s),
            event,
            steps: vec![(now, step)],
            said: Vec::new(),
        });
        while self.s.meetups.made.len() > KEPT {
            self.s.meetups.made.pop_front();
        }
        serial
    }

    pub(super) fn add_said(&mut self, event: u64, lines: &[Line]) {
        if let Some(e) = self.s.event_mut(event) {
            e.said.extend(lines.iter().cloned());
        }
    }

    // Don't let a chance encounter at home silently settle a date that
    // somebody is still waiting for, or an apology they are still owed.
    pub(super) fn date_outstanding(&self, i: Id, j: Id) -> bool {
        self.meetups().iter().rev().any(|m| {
            m.date && ((m.who, m.with) == (i, j) || (m.who, m.with) == (j, i))
                && (m.end.is_none() || (!m.mended && m.end.is_some_and(|(t, end)| {
                    end == End::StoodUp && self.s.clock.now < t + 2 * 1440
                })))
        })
    }

    /// A friend can offer company, with the same risk of letting someone
    /// down as any other promise.
    pub(super) fn offer_company(&mut self, friend: Id, hurt: Id, event: u64, lines: &mut Vec<Line>) {
        let now = self.s.clock.now;
        if [friend, hurt].into_iter().any(|x| {
            let a = self.get(x);
            a.meetup.is_some() || a.whisper.is_some() || a.ill_until > now
        }) {
            return;
        }
        let Some((at, room)) = Self::slots(now)
            .filter(|&t| self.free_at(friend, t) && self.free_at(hurt, t))
            .find_map(|t| self.meeting_room(friend, hurt, t).map(|r| (t, r)))
        else { return };
        let when = when_words(now, at);
        let (me, you) = self.called(friend, hurt);
        let place = self.meeting_place(room);
        let step = format!("{me} made plans to keep {you} company at {place} {when}.");
        let serial = self.agree(friend, hurt, room, at, event, None, step);
        lines.push(Line { who: friend, text: format!("Meet me at {place} {when}? We can talk about something else.") });
        lines.push(Line { who: hurt, text: "Yes, please. Anything else.".into() });
        if let Some(plan) = self.met_mut(serial) {
            plan.comfort = Some(hurt);
            plan.said = lines.clone();
        }
    }

    pub(super) fn plan_date(&mut self, i: Id, j: Id, event: u64) {
        if [i, j].into_iter().any(|x| self.get(x).meetup.is_some() || self.get(x).whisper.is_some()) {
            return;
        }
        let now = self.s.clock.now;
        let Some((at, room)) = Self::slots(now)
            .filter(|&t| t / 1440 > now / 1440 && t % 1440 >= 1170 && self.free_at(i, t) && self.free_at(j, t))
            .find_map(|t| self.meeting_room(i, j, t).map(|r| (t, r)))
        else { return };
        let place = self.meeting_place(room);
        let when = when_words(now, at);
        let (me, you) = self.called(i, j);
        let step = format!("{me} and {you} made a date at {place} {when}.");
        let Some(&(_, invitation, _, kind)) = self.venue(room) else { return };
        let serial = self.agree(i, j, room, at, event, None, step);
        let lines = vec![
            Line { who: i, text: format!("{invitation} {when}?") },
            Line { who: j, text: match kind {
                Kind::Shore => "Yes. If I take your hand, it won't be because the stones are slippery.",
                Kind::View => "Yes. You can point out all the things I'll be too busy looking at you to see.",
                Kind::Hall => "Yes. Do we tell people it's a date or let them guess?",
                Kind::Sit => "Yes. And if anyone asks, I'm calling it a date.",
            }.into() },
        ];
        self.add_said(event, &lines);
        if let Some(plan) = self.met_mut(serial) {
            plan.date = true;
            plan.said = lines;
        }
    }

    /// The end of a conversation that went well between `i`, who began it,
    /// and `j`: an apology owed for a plan missed, or a new plan.
    /// `urged` is the whisper that sent `i` here, if one did: someone who
    /// crossed town on a thought of the other asks without needing the luck.
    pub(super) fn talk_of_meeting(
        &mut self,
        i: Id,
        j: Id,
        talk: u64,
        intent: &str,
        feelings: [i32; 2],
        urged: Option<u32>,
    ) {
        if !self.may_meet(i) || !self.may_meet(j) {
            return;
        }
        // An apology owed comes first, whatever else the talk was about.
        for (absent, waited) in [(i, j), (j, i)] {
            if let Some(serial) = self.let_down(absent, waited) {
                return self.say_sorry(absent, waited, serial, talk);
            }
        }
        if !matches!(intent, "greet" | "chat" | "question" | "appreciate") {
            return;
        }
        // A new acquaintance can make time for someone too. A whisper
        // still belongs to the person the player sent.
        if urged.is_none() && feelings.iter().all(|&f| f >= 0) {
            for (guest, host) in [(i, j), (j, i)] {
                if self.quiet_birthday(guest, host)
                    && [guest, host].into_iter().all(|x| {
                        let a = self.get(x);
                        a.meetup.is_none() && a.whisper.is_none() && a.ill_until <= self.s.clock.now
                    })
                    && self.get(host).bonds.get(&guest).is_some_and(|b| b.trust >= 0 && b.feud.is_none())
                {
                    return self.propose_meeting(host, guest, talk, None, Invitation::Birthday);
                }
            }
        }
        if urged.is_none() && (feelings[0] <= 0 || feelings[1] <= 0) {
            return;
        }
        if urged.is_some() && feelings[1] < 0 {
            return;
        }
        self.propose_meeting(i, j, talk, urged, Invitation::Ordinary);
    }

    // The same pair and invitation minute pick both halves, even after
    // a save or a change in the weather. The guest opens both exchanges.
    fn birthday_exchange(&self, host: Id, guest: Id, made: Minute)
        -> (&'static str, &'static str, [&'static str; 4])
    {
        let quiet = self.s.data.people[guest].social < 50;
        match (quiet, draw(self.s.seed, host * 311 + guest, made + 955) % 4) {
            (true, 0) => (
                "It's my birthday. You won't tell everyone, will you?", "Just us two, then.",
                ["You didn't bring a crowd.", "I nearly brought a choir.", "Don't you dare.", "Can I hum?"],
            ),
            (true, 1) => (
                "I want one thing for my birthday. Half an hour of peace.", "I can be very quiet.",
                ["How long can you go without talking?", "Longer than you, apparently.", "Right. Starting now.", "Now."],
            ),
            (true, 2) => (
                "It's my birthday and I'm hiding from anyone who might sing.", "I'm safe. Can't carry a tune.",
                ["You really can't sing?", "I can do a fair imitation of a gull.", "Go on.", "You'll have every gull on the island here."],
            ),
            (true, _) => (
                "I wasn't going to say it, but it's my birthday.", "I'm glad you did.",
                ["I nearly stayed home.", "What changed your mind?", "I thought of you coming all this way.", "Funny. That's what got me out the door too."],
            ),
            (false, 0) => (
                "It's my birthday. I've been dying to tell somebody.", "Tell me what you're wishing for.",
                ["I've made my wish.", "Well?", "I wanted company.", "That was quick."],
            ),
            (false, 1) => (
                "I'm taking nominations for the best birthday spot on the island.", "I've got one.",
                ["So this is your favourite place?", "Depends who I'm here with.", "And today?", "Top of the list."],
            ),
            (false, 2) => (
                "It's my birthday. I've decided I get two this year.", "I'll come to one.",
                ["I think I'll have a third birthday.", "At this rate you'll be a hundred by winter.", "Will you come to that one?", "Try keeping me away."],
            ),
            (false, _) => (
                "It's my birthday. I could use someone to make a toast.", "Give me a little time to think.",
                ["Well? Let's hear the speech.", "To you.", "That's it?", "I had a longer one. I got nervous."],
            ),
        }
    }

    // Several pairs can get off work at the same hour. Vary the phrasing
    // across their scenes without changing who asks or what they decide.
    fn fresh_words<'a>(&self, count: usize, start: usize, words: impl Fn(usize) -> &'a str) -> usize {
        (0..count)
            .map(|n| (start + n) % count)
            .min_by_key(|&i| self.meetups().iter().rev().take(12)
                .filter(|m| m.said.iter().any(|l| l.text.starts_with(words(i)))).count())
            .unwrap()
    }

    pub(super) fn invite_after_help(&mut self, i: Id, j: Id, talk: u64) {
        let Some(e) = self.s.event(talk) else { return };
        let Payload::Exchange { aid: Some(aid), .. } = &e.payload else { return };
        // A whispered suggestion to help this very person has reached its
        // destination. They can make plans now without dropping the errand.
        let suggested = self.get(j).whisper.is_some_and(|w| {
            w.peer == i && w.nudge == crate::whisper::Nudge::Help
        });
        // Only real relief, and leave a conversation that already went on
        // to another subject alone. Don't preempt an apology or a whisper.
        // A whispered visit opens with one extra line about coming over.
        let turns = 2 + usize::from(suggested);
        if aid.relief < 30 || e.said.len() != turns || e.said[turns - 1].text.ends_with('?')
            || self.s.data.people[i].home == self.s.data.people[j].home
            || [(i, j), (j, i)].into_iter().any(|(x, y)| {
                !self.may_meet(x) || (self.get(x).whisper.is_some() && !(x == j && suggested))
                    || self.let_down(x, y).is_some()
                    || self.get(x).bonds.get(&y).is_none_or(|b| {
                        b.trust < 2 || b.feud.is_some() || b.rift.is_some()
                    })
            })
        {
            return;
        }
        let occasion = Invitation::AfterHelp { room: e.room, repaid: aid.repayment };
        self.propose_meeting(i, j, talk, None, occasion);
    }

    fn propose_meeting(&mut self, i: Id, j: Id, talk: u64, urged: Option<u32>, invitation: Invitation) {
        let birthday = invitation == Invitation::Birthday;
        let now = self.s.clock.now;
        let a = self.get(i);
        if a.meetup.is_some() || a.ill_until > now || (a.whisper.is_some() && urged.is_none()) {
            return;
        }
        let bond = a.bonds.get(&j);
        if bond.is_some_and(|b| b.rift.is_some() || b.feud.is_some()) {
            return;
        }
        let trust = bond.map_or(0, |b| b.trust);
        // Housemates see each other anyway; a plan is for someone you have
        // to cross the settlement to see.
        let kin = self.s.data.people[i].home == self.s.data.people[j].home;
        let friends = bond.is_some_and(|b| b.friends.is_some());
        let chance = match invitation {
            Invitation::Birthday => 100,
            Invitation::AfterHelp { .. } if self.get(j).whisper.is_some() => 85,
            Invitation::AfterHelp { repaid: true, .. } => 65,
            Invitation::AfterHelp { .. } => 5 + self.s.data.people[i].social as u64 / 4,
            Invitation::Ordinary if urged.is_some() => 100,
            Invitation::Ordinary if kin && friends => 8,
            Invitation::Ordinary if kin => return,
            Invitation::Ordinary if friends => 60,
            Invitation::Ordinary if trust >= 4 => 30,
            Invitation::Ordinary => return,
        };
        if draw(self.s.seed, i * 311 + j, now + 911) % 100 >= chance {
            return;
        }
        // One plan a day is company; more is a calendar.
        let recent = |x: Id| {
            self.s
                .meetups
                .made
                .iter()
                .rev()
                .take_while(|m| m.made + 1200 > now)
                .any(|m| m.who == x || m.with == x)
        };
        if recent(i) && urged.is_none() {
            return;
        }
        // The asker names an hour that suits their own day.
        let mine: Vec<Minute> = Self::slots(now).filter(|&t| self.free_at(i, t)).take(3).collect();
        if mine.is_empty() {
            return;
        }
        let asked = if birthday {
            mine[0]
        } else {
            mine[(draw(self.s.seed, i * 311 + j, now + 913) % mine.len() as u64) as usize]
        };
        let Some(room) = self.meeting_room(i, j, asked) else {
            return;
        };
        let v = *self.venue(room).unwrap();
        let (name, other) = (self.name(i), self.name(j));
        let (me, you) = self.called(i, j);
        let roll = |salt: u64, n: usize| (draw(self.s.seed, i * 311 + j, now + 920 + salt) % n as u64) as usize;
        let mut lines = if birthday {
            let (opening, reply, _) = self.birthday_exchange(i, j, now);
            vec![
                Line { who: j, text: opening.into() },
                Line { who: i, text: format!("{reply} {} {}?", v.1, when_words(now, asked)) },
            ]
        } else if let Invitation::AfterHelp { repaid, .. } = invitation {
            let choices: &[&str] = if repaid {
                &["So we're square. I'll need a new excuse to see you.", "Next time, let's leave the work out of it.",
                  "I was getting used to having an excuse to look you up."]
            } else if self.s.data.people[i].social < 50 {
                &["I like having you here.", "I'd like to talk when I've got my breath back.", "Before I lose my nerve."]
            } else {
                &["I could do with more of the company and less of the work.", "Let's get out of here when we're done.",
                  "I've got a better idea for our next half hour.", "I like this. The bit where you're here."]
            };
            let lead = choices[self.fresh_words(choices.len(), roll(1, choices.len()), |i| choices[i])];
            vec![Line { who: i, text: format!("{lead} {} {}?", v.1, when_words(now, asked)) }]
        } else {
            let ask = [
                format!("{} {}, {you}. Say {}?", v.1, day_words(now, asked), hour_words(asked)),
                format!("What are you doing {}, {you}? {}. {}.", day_words(now, asked), v.1, capital(&hour_words(asked))),
                format!("We never get past hello, {you}. {} {}, at {}.", v.1, day_words(now, asked), hour_words(asked)),
            ][roll(1, 3)]
            .clone();
            vec![Line { who: i, text: ask }]
        };
        let b = self.get(j);
        // The answer comes out of the other's own day.
        let refusal = if b.ill_until > now {
            Some(format!("Not with this cold, {me}. Ask me when I'm on my feet."))
        } else if let Some(m) = b.meetup {
            let third = self.name(m.with);
            Some(format!(
                "I've promised {} {}. Ask me again, {me}.",
                first(&third),
                day_words(now, m.at)
            ))
        } else if recent(j) {
            Some(format!("I've been out enough this week, {me}. Another day."))
        } else {
            None
        };
        if let Some(text) = refusal {
            lines.push(Line { who: j, text });
            return self.add_said(talk, &lines);
        }
        let today = asked / 1440 == now / 1440;
        let worn = today && (b.fatigue >= 620 || b.strain >= 150);
        // Nobody is asked to the Beer Hall before the afternoon is half gone.
        let fits = |t: Minute| v.3 != Kind::Hall || t % 1440 >= 960;
        let rested = Self::slots(now)
            .find(|&t| t / 1440 > now / 1440 && fits(t) && self.free_at(i, t) && self.free_at(j, t));
        let at = if self.free_at(j, asked) && !(worn && rested.is_some()) {
            lines.push(Line {
                who: j,
                text: [
                    format!("I'd like that. {}, {}.", capital(&hour_words(asked)), v.2),
                    format!("I'll be there, {me}."),
                    format!("{}. I'll hold you to it, {me}.", capital(&hour_words(asked))),
                    "Yes. I've been wanting an excuse to get out.".to_string(),
                    format!("{}? Yes. It's been too long, {me}.", capital(v.2)),
                    "You know, I will.".to_string(),
                ][roll(2, 6)]
                .clone(),
            });
            asked
        } else if self.free_at(j, asked) {
            // Free, but done in: tomorrow instead.
            let other_hour = rested.unwrap();
            lines.push(Line {
                who: j,
                text: [
                    format!("I'm dead on my feet today, {me}. {} at {}?", capital(&day_words(now, other_hour)), hour_words(other_hour)),
                    format!("Not today. I've nothing left in me. {} at {}?", capital(&day_words(now, other_hour)), hour_words(other_hour)),
                ][roll(2, 2)]
                .clone(),
            });
            lines.push(Line {
                who: i,
                text: [
                    format!("{}, then. Get some rest.", capital(&day_words(now, other_hour))),
                    format!("{} it is. At {}.", capital(&hour_words(other_hour)), v.2),
                ][roll(3, 2)]
                .clone(),
            });
            other_hour
        } else {
            let job = self.s.data.people[j].job;
            let work = self.s.data.rooms[job].spoken();
            let (open, minutes) = self.s.data.work_schedule(j, false);
            let until = hour_words(open + minutes);
            let Some(other_hour) = Self::slots(now)
                .find(|&t| t > asked && fits(t) && self.free_at(i, t) && self.free_at(j, t))
            else {
                lines.push(Line {
                    who: j,
                    text: format!("I'm at {work} every hour you're free, {me}. Another week."),
                });
                return self.add_said(talk, &lines);
            };
            let same_day = other_hour / 1440 == asked / 1440;
            lines.push(Line {
                who: j,
                text: if same_day {
                    format!("I'm at {work} till {until}. Make it {}?", hour_words(other_hour))
                } else {
                    format!(
                        "I'm at {work} till {until}. {} at {}?",
                        capital(&day_words(now, other_hour)),
                        hour_words(other_hour)
                    )
                },
            });
            lines.push(Line {
                who: i,
                text: [
                    format!("{}, then. At {}.", capital(&hour_words(other_hour)), v.2),
                    format!("{} it is. I'll be at {}.", capital(&hour_words(other_hour)), v.2),
                ][roll(3, 2)]
                .clone(),
            });
            other_hour
        };
        let place = v.2;
        let moved = if at == asked {
            String::new()
        } else if self.free_at(j, asked) {
            format!(" {me} had asked for {}, but {you} was worn out.", day_words(now, asked))
        } else {
            format!(" {you} was working at the hour {me} first named.")
        };
        let (occasion, helped_at) = match invitation {
            Invitation::Birthday => (format!(" for {you}'s birthday"), None),
            Invitation::AfterHelp { room, .. } => {
                let work = self.s.data.rooms[room].spoken();
                (format!(", just for company after working together at {work}"), Some(room))
            }
            Invitation::Ordinary => (String::new(), None),
        };
        let detail = format!("{name} and {other} agreed to meet at {place} {}{occasion}.{moved}", when_words(now, at));
        let kind = if birthday { "birthday plans" } else { "made" };
        let event = self.log(i, "meetup", kind, Some(j), detail, Payload::Meetup, vec![talk]);
        self.add_said(talk, &lines);
        self.add_said(event, &lines);
        let step = format!("{me} asked {you} to meet at {place} {}{occasion}.{moved}", when_words(now, at));
        if let Some(w) = urged {
            self.told_step(w, step.clone());
        }
        let serial = self.agree(i, j, room, at, event, None, step);
        if let Some(m) = self.met_mut(serial) {
            m.birthday = birthday;
            m.helped_at = helped_at;
            m.said = lines;
        }
        self.remember(i, event, format!("{other} and I are to meet at {place} {}.", when_words(now, at)));
        self.remember(j, event, format!("{name} and I are to meet at {place} {}.", when_words(now, at)));
    }

    /// The one who did not come says so, and offers another day.
    fn say_sorry(&mut self, absent: Id, waited: Id, serial: u32, talk: u64) {
        let now = self.s.clock.now;
        let Some(old) = self.s.meetups.made.iter().find(|m| m.serial == serial).cloned() else {
            return;
        };
        let excuse = old.absent.map_or(Excuse::Forgot, |(_, e)| e);
        let (name, other) = (self.name(absent), self.name(waited));
        let (me, you) = self.called(absent, waited);
        let place = self.meeting_place(old.room);
        let roll = |salt: u64, n: usize| (draw(self.s.seed, absent * 311 + waited, now + 940 + salt) % n as u64) as usize;
        // Use the same account the other half of the story showed, even
        // if the pair only meet again days later.
        let reason = if old.why.is_empty() {
            format!("I missed our time at {place}.")
        } else {
            format!("I {}.", old.why)
        };
        // The plan missed was itself the making-up for an earlier one.
        let again_missed = old.after.is_some() && old.who == absent;
        let reversed = old.after.is_some() && old.with == absent;
        let mut lines = vec![Line {
            who: absent,
            text: if reversed {
                format!("You came back for me and then I left you waiting. I'm sorry, {you}. {reason}")
            } else if again_missed {
                [
                    format!("Twice now, {you}. I know how it looks. {reason}"),
                    format!("I've done it to you again, {you}. {reason} I'm ashamed of it."),
                ][roll(1, 2)]
                .clone()
            } else {
                [
                    format!("I owe you an apology, {you}. {reason}"),
                    format!("About {place}, {you}. {reason} I'm sorry."),
                ][roll(1, 2)]
                .clone()
            },
        }];
        let warm = self.get(waited).bonds.get(&absent).is_some_and(|b| b.trust >= 0);
        // They can accept an apology without committing another evening.
        let refuse = again_missed || (!warm && excuse == Excuse::Forgot);
        lines.push(Line {
            who: waited,
            text: if reversed {
                "So that's one each. Can we sit here a minute?".into()
            } else if again_missed {
                [
                    format!("I kept thinking, any minute now. Right up to the end, {me}."),
                    "Once I can laugh off. Twice I start to take personally.".to_string(),
                    format!("I'm running out of ways to say it's all right, {me}."),
                ][roll(2, 3)]
                .clone()
            } else if excuse == Excuse::Ill {
                format!("How are you feeling now, {me}?")
            } else if excuse == Excuse::OnWay {
                "If only I'd stayed a little longer.".into()
            } else if old.date {
                "I thought you'd changed your mind about us.".into()
            } else if warm {
                [
                    "I waited a good while. But I'd rather know than wonder.".to_string(),
                    format!("I thought something had happened to you, {me}. Send word next time."),
                    "I stood there like a gatepost. Well. It's said now.".to_string(),
                ][roll(2, 3)]
                .clone()
            } else {
                [
                    "I stood there a long time.".to_string(),
                    format!("I'll believe it when I see you there, {me}."),
                ][roll(2, 2)]
                .clone()
            },
        });
        // Another day, if both have one and neither is already promised.
        let free = |x: Id| self.get(x).meetup.is_none() && self.get(x).ill_until <= now;
        let again = (!reversed && free(absent) && free(waited))
            .then(|| Self::slots(now).find(|&t| (!old.date || t % 1440 >= 1170) && self.free_at(absent, t) && self.free_at(waited, t)))
            .flatten()
            .filter(|_| {
                let r = &self.s.data.rooms[old.room];
                !(self.weather().precip && r.outdoor)
            });
        let declined = refuse && again.is_some();
        if let Some(at) = again {
            lines.push(Line {
                who: absent,
                text: if again_missed {
                    format!("What if I come and get you {} at {}?", day_words(now, at), hour_words(at))
                } else {
                    format!("Could we try again {}? Same place. I'll be there first.", when_words(now, at))
                },
            });
            lines.push(Line {
                who: waited,
                text: if declined {
                    if old.date {
                        "I liked you. I hated standing there wondering if you liked me. No.".into()
                    } else if again_missed {
                        "No. Stay a minute, though. You're here now.".into()
                    } else {
                        "No, I've got plans. Even if it's just putting my feet up.".into()
                    }
                } else {
                    ["Then I'll see you there.", "All right. Once more.", "First, you say. I'll hold you to that."][roll(4, 3)]
                        .to_string()
                },
            });
        }
        let again = again.filter(|_| !declined);
        let tail = match again {
            Some(at) => format!(", and they agreed to try again {}", when_words(now, at)),
            None if declined => format!(", but {you} turned down another invitation"),
            None => String::new(),
        };
        let detail = format!("{name} said sorry to {other} for not coming to {place}{tail}.");
        let event = self.log(absent, "meetup", "said sorry", Some(waited), detail, Payload::Meetup, vec![old.event, talk]);
        self.add_said(talk, &lines);
        self.add_said(event, &lines);
        if let Some(m) = self.met_mut(serial) {
            m.mended = true;
            m.steps.push((now, format!("{me} said sorry to {you}{tail}.")));
            m.said.extend(lines.iter().cloned());
        }
        let bond = self.edit(waited).bonds.entry(absent).or_default();
        let repair = match excuse {
            _ if declined || again_missed => 1,
            Excuse::Ill | Excuse::OnWay => 4,
            Excuse::Forgot if !warm => 2,
            _ => 3,
        };
        bond.trust = (bond.trust + repair).min(40);
        bond.cause = event;
        self.s.stats.changes += 1;
        if declined {
            self.remember(waited, event, format!("{name} asked me back to {place}. I said no."));
            self.remember(absent, event, format!("I asked {other} for another chance at {place} and got a no."));
        } else {
            self.remember(waited, event, format!("{name} said sorry for not coming to {place}."));
            self.remember(absent, event, format!("I said sorry to {other} for not coming to {place}."));
        }
        if let Some(at) = again {
            let step = format!("{me} had not come the last time, and promised {you} {place} {}.", when_words(now, at));
            let new = self.agree(absent, waited, old.room, at, event, Some((absent, serial)), step);
            if let Some(m) = self.met_mut(new) {
                m.date = old.date;
                m.comfort = old.comfort;
                m.helped_at = old.helped_at;
                m.said = lines;
            }
        }
    }

    /// Someone this resident left waiting within the last two days and has
    /// not yet faced: who, where they are now, and the walk. Not the same
    /// day, and not while the other is asleep, away or on the road.
    pub(crate) fn apology_goal(&self, i: Id) -> Option<(Id, Id, Minute)> {
        let now = self.s.clock.now;
        let a = self.get(i);
        if a.ill_until > now || now < a.last_chat + 115 {
            return None;
        }
        let m = self.s.meetups.made.iter().rev().find(|m| {
            !m.mended
                && m.absent.is_some_and(|(x, _)| x == i)
                && m.end.is_some_and(|(t, e)| e == End::StoodUp && now >= t + 120 && now < t + 2 * 1440)
        })?;
        let waited = if m.who == i { m.with } else { m.who };
        if !self.within_reach(i, waited) || !self.available(waited) {
            return None;
        }
        let room = self.get(waited).room;
        let r = &self.s.data.rooms[room];
        if r.private && room != self.s.data.people[i].home {
            return None;
        }
        if room == a.room {
            return Some((waited, room, 0));
        }
        let walk = self.walk_estimate(i, a.room, room)?;
        (walk <= 30).then_some((waited, room, walk))
    }

    /// Where the promise takes the resident now, and the walk: nowhere until
    /// it is nearly time, then the place, and there until the other comes or
    /// the wait runs out.
    pub(crate) fn meetup_goal(&self, i: Id) -> Option<(Id, Minute)> {
        let a = self.get(i);
        let m = a.meetup?;
        let now = self.s.clock.now;
        if m.forgot || a.ill_until > now || now > m.at + WAIT + GRACE {
            return None;
        }
        if a.room == m.room {
            return (now + 20 >= m.at).then_some((m.room, 0));
        }
        if m.arrived.is_some() {
            return None;
        }
        let walk = self.walk_estimate(i, a.room, m.room)?;
        let early = if m.owed { 26 } else { 18 };
        (now + walk + early >= m.at && now <= m.at + WAIT).then_some((m.room, walk))
    }

    /// A sentence on where the resident's plan stands, for whoever is watching.
    pub fn meetup_ahead(&self, i: Id) -> Option<String> {
        let now = self.s.clock.now;
        let a = self.get(i);
        let m = a.meetup?;
        let other = self.name(m.with);
        let place = self.meeting_place(m.room);
        Some(if let Some(since) = m.arrived.filter(|_| a.room == m.room) {
            format!(
                "Waiting at {place} for {other} since {}. They agreed on {}.",
                clock(since),
                clock(m.at)
            )
        } else if a.plan.as_ref().is_some_and(Plan::is_meetup) && a.act == Travel {
            format!("On the way to {place} to meet {other} at {}.", clock(m.at))
        } else if now > m.at {
            format!("Was to meet {other} at {place} at {}, and has not gone.", clock(m.at))
        } else {
            format!(
                "Is to meet {other} at {place} {}{}.",
                when_words(now, m.at),
                if m.owed { ", and has promised to be there first" } else { "" }
            )
        })
    }

    /// Whom the resident has a plan with.
    pub fn meetup_with(&self, i: Id) -> Option<Id> {
        self.get(i).meetup.map(|m| m.with)
    }

    /// Whom the resident is waiting for at a meeting place, or walking to meet.
    pub fn meeting_whom(&self, i: Id) -> Option<(Id, bool)> {
        let a = self.get(i);
        let m = a.meetup?;
        if m.arrived.is_some() && a.room == m.room {
            Some((m.with, true))
        } else if a.plan.as_ref().is_some_and(Plan::is_meetup) && a.act == Travel {
            Some((m.with, false))
        } else {
            None
        }
    }

    fn close_meetup(&mut self, serial: u32, end: End, step: Option<String>) {
        let now = self.s.clock.now;
        let Some(m) = self.met_mut(serial) else {
            return;
        };
        m.end = Some((now, end));
        if let Some(step) = step {
            m.steps.push((now, step));
        }
        let (a, b) = (m.who, m.with);
        for x in [a, b] {
            if self.get(x).meetup.is_some_and(|m| m.serial == serial) {
                self.edit(x).meetup = None;
            }
        }
    }

    fn delay_at_hour(&self, x: Id, m: Meetup) -> Delay {
        let a = self.get(x);
        let reason = if a.ill_until > self.s.clock.now {
            Excuse::Ill
        } else if a.act == Travel && a.target == m.room && a.plan.as_ref().is_some_and(Plan::is_meetup) {
            Excuse::OnWay
        } else {
            match a.act {
                Sleep => Excuse::Asleep,
                Work | MendBoat => Excuse::Work,
                Eat => Excuse::Meal,
                Assist | Fetch | Supply => Excuse::Errand,
                Talk => Excuse::Talking,
                _ if a.carrying.is_some() => Excuse::Errand,
                _ => Excuse::Elsewhere,
            }
        };
        Delay { reason, room: a.room, dish: a.plate.map(|p| p.item) }
    }

    /// The verb phrase follows either a name in the account or "I" in speech.
    fn excuse(&self, x: Id, room: Id) -> (Excuse, String) {
        let a = self.get(x);
        let Some(m) = a.meetup else {
            return (Excuse::Elsewhere, "missed the meeting".into());
        };
        let current = self.delay_at_hour(x, m);
        let mut delay = m.delay.unwrap_or(current);
        // Starting late is still an attempt. Don't call a traveller forgetful.
        if current.reason == Excuse::OnWay && delay.reason != Excuse::OnWay {
            delay = current;
        }
        let Delay { reason, room: origin, dish } = delay;
        let at = self.s.data.rooms.get(origin).map_or_else(|| "another place".into(), |r| r.spoken());
        let hour = hour_words(m.at);
        if m.forgot && !matches!(reason, Excuse::Ill | Excuse::OnWay) {
            let why = match reason {
                Excuse::Meal => format!("sat down to eat at {at} and forgot the time"),
                Excuse::Talking => format!("got talking at {at} and forgot the time"),
                Excuse::Work => format!("got wrapped up in work at {at} and forgot the time"),
                _ if origin == room => "was right there and forgot the time".into(),
                _ => format!("lost track of time at {at}"),
            };
            return (Excuse::Forgot, why);
        }
        let why = match reason {
            Excuse::Forgot => format!("lost track of time at {at}"),
            Excuse::Ill => "was laid up with a cold".into(),
            Excuse::Asleep => format!("slept through {hour}"),
            Excuse::Work => format!("was still working at {at} come {hour}"),
            Excuse::Meal => match dish.and_then(|id| self.s.data.items.get(id)) {
                Some(food) => format!("was still eating {} at {at}", food.name.to_lowercase()),
                None => format!("was still at the table at {at}"),
            },
            Excuse::Errand => format!("was out on an errand at {hour}"),
            Excuse::Talking => format!("got caught up in a conversation at {at}"),
            Excuse::OnWay => format!("was on the way from {at}"),
            Excuse::Wind => "stayed in out of the wind".into(),
            Excuse::Elsewhere if origin == room => "was there but lost track of the time".into(),
            Excuse::Elsewhere => format!("was still at {at} come {hour}"),
        };
        (reason, why)
    }

    /// Near the hour, those with a plan put down what they are at. Plans
    /// nobody went to are closed.
    pub(super) fn update_meetups(&mut self) {
        let now = self.s.clock.now;
        let open: Vec<(u32, Id, Id, Id, Minute)> = self
            .s
            .meetups
            .made
            .iter()
            .filter(|m| m.end.is_none() && now + 60 >= m.at)
            .map(|m| (m.serial, m.who, m.with, m.room, m.at))
            .collect();
        for (serial, who, with, room, at) in open {
            if self.active_resident(who).is_none() || self.active_resident(with).is_none() {
                self.close_meetup(serial, End::Off, None);
                continue;
            }
            for x in [who, with] {
                let a = self.get(x);
                let Some(m) = a.meetup.filter(|m| m.serial == serial) else {
                    continue;
                };
                if m.arrived.is_some() {
                    continue;
                }
                if now >= at && m.delay.is_none() {
                    let delay = self.delay_at_hour(x, m);
                    self.edit(x).meetup.as_mut().unwrap().delay = Some(delay);
                }
                if m.stirred || self.get(x).room == room {
                    continue;
                }
                let Some(walk) = self.walk_estimate(x, self.get(x).room, room) else {
                    continue;
                };
                let early = if m.owed { 16 } else { 8 };
                if m.forgot || now + walk + early < at || now > at + WAIT {
                    continue;
                }
                // They look up, see the hour and put down what they are at:
                // an idle hour, or work that has run on past their shift.
                let a = self.get(x);
                let idle = matches!(a.act, Personal | Rest) || (a.act == Work && !self.on_shift(x));
                if idle && a.end > now + 2 && a.ill_until <= now && self.can_interrupt_routine(x) {
                    let last = a.last_chat;
                    self.account_for_interrupted_chat(x, now);
                    self.edit(x).last_chat = last;
                    self.start(x, Wait, self.get(x).room, 1);
                    if let Some(mine) = &mut self.edit(x).meetup {
                        mine.stirred = true;
                    }
                }
            }
            if now <= at + WAIT + GRACE + 10 {
                continue;
            }
            // Past any waiting: whoever is still holding it did not meet.
            let came = |x: Id| self.get(x).meetup.is_some_and(|m| m.serial == serial && m.arrived.is_some());
            let on_the_way = |x: Id| {
                let a = self.get(x);
                a.plan.as_ref().is_some_and(Plan::is_meetup) && a.end > now
            };
            if on_the_way(who) || on_the_way(with) {
                continue;
            }
            let (a, b) = self.called(who, with);
            let step = match (came(who), came(with)) {
                (false, false) => {
                    let (_, wa) = self.excuse(who, room);
                    let (_, wb) = self.excuse(with, room);
                    format!("Neither went. {a} {wa}. {b} {wb}.")
                }
                _ => format!("{a} and {b} missed each other."),
            };
            self.close_meetup(serial, End::Neither, Some(step));
        }
    }

    fn meeting_lines(&self, a: Id, b: Id, waited: Minute, debtor: Option<Id>, helped_at: Option<Id>) -> Vec<Line> {
        let now = self.s.clock.now;
        let here = self.get(a).room;
        let (fa, fb) = self.called(a, b);
        let kind = self.venue(here).map_or(Kind::Sit, |v| v.3);
        let roll = |salt: u64, n: usize| (draw(self.s.seed, a * 311 + b, now + 960 + salt) % n as u64) as usize;
        let mut lines = Vec::new();
        let mut say = |who: Id, text: String| lines.push(Line { who, text });
        let due = self.get(b).meetup.map_or(now, |m| m.at);
        if debtor == Some(a) && waited > 0 {
            say(a, format!("Here first, as I promised. By {}.", minutes_words(waited)));
            say(b, format!("You kept your word, {fa}."));
        } else if let Some(d) = debtor {
            say(a, if d == b && waited > 0 { "You said you'd be first.".into() } else { "We both made it.".into() });
            say(b, if d == b { "I wasn't missing this twice.".into() } else { "I'm glad we tried again.".into() });
        } else if now > due + 10 && waited > 3 {
            let (reason, why) = self.excuse(b, here);
            let time = minutes_words(waited);
            let (remark, reply) = match reason {
                Excuse::Meal if self.get(a).hunger >= 140 =>
                    ("Did you bring me anything?", "Oh. I didn't think. Hungry?"),
                Excuse::Meal if waited >= 30 =>
                    ("Next time we meet at the table.", "Make room for two, then."),
                Excuse::Meal => {
                    let pairs = [
                        ("You could've asked me along.", "I thought I'd be through in time."),
                        ("Was it worth the wait?", "Mine or yours?"),
                        ("Well, at least you ate.", "I was hoping you'd see it that way."),
                        ("I'd have waited somewhere warm if I'd known.", "I should've sent word."),
                    ];
                    let n = if self.s.data.rooms[here].outdoor { pairs.len() } else { pairs.len() - 1 };
                    pairs[self.fresh_words(n, roll(2, n), |i| pairs[i].0)]
                }
                Excuse::Work | Excuse::Errand =>
                    ("All done now?", "Done enough. I'm yours."),
                _ => ("I nearly went home.", "I'm glad you stayed."),
            };
            say(a, match roll(1, 3) {
                0 => format!("There you are, {fb}. I've been here {time}."),
                1 => format!("{}. I was beginning to wonder, {fb}.", capital(&time)),
                _ => format!("I got here {time} ago. Where were you?"),
            });
            say(b, format!("Sorry, {fa}. I {why}."));
            say(a, remark.into());
            say(b, reply.into());
            // Let the apology land instead of immediately asking about a hobby.
            return lines;
        } else {
            say(a, [format!("You came, {fb}."), format!("There you are, {fb}."), format!("Good timing, {fb}."), format!("{fb}. I kept you a place."), "I half thought I'd dreamt this.".to_string()][roll(1, 5)].clone());
            say(b, ["Said I would.", "I've looked forward to it all day.", "I wasn't going to miss it.", "I nearly came an hour ago.", "You asked. Here I am."][roll(2, 5)].to_string());
        }
        let w = self.weather();
        let outdoor = self.s.data.rooms[here].outdoor;
        let dusk = now % 1440 >= 1140;
        let (remark, answer): (&str, &str) = if outdoor && w.precip {
            [
                ("We'll get wet.", "We're wet already. Come on."),
                ("Of all the days to pick.", "I'd have come in worse."),
                ("Under my coat, quick.", "There's not room for two. Try anyway."),
            ][roll(3, 3)]
        } else if outdoor && w.fog {
            [
                ("Can't see a thing in this fog.", "Then nobody can see us idling."),
                ("I heard you before I saw you.", "I walked into the fence twice."),
                ("So much for the view.", "I didn't come for the view."),
            ][roll(3, 3)]
        } else if outdoor && w.wind_kmh >= 35 {
            [
                ("Hold on to your hat.", "It went an hour ago."),
                ("We'll have to shout.", "Then shout. I came to hear you."),
            ][roll(3, 2)]
        } else {
            match (kind, dusk) {
                (Kind::View, true) => [
                    ("Look at that light on the water.", "Worth the climb."),
                    ("You can count the lamps coming on from here.", "I forget to look, most days."),
                    ("That's the ferry light, there. And the mainland behind it.", "It looks nearer than it is."),
                    ("I come up here when the day's been too loud.", "Then I'm glad you asked me along."),
                ][roll(3, 4)],
                (Kind::View, false) => [
                    ("You can see clear across from up here.", "I forget to look, most days."),
                    ("Listen. No engines, no radio.", "I could stand a lot of this."),
                    ("There's weather out past the point. See it?", "It'll miss us. It usually does."),
                    ("I can see my own roof from here.", "And mine. It wants mending."),
                ][roll(3, 4)],
                (Kind::Shore, true) => [
                    ("The last boats are in. Walk as far as the light lasts?", "Lead on."),
                    ("It's quiet down here after supper.", "That's why I like it."),
                    ("Mind the weed. It's slick in this light.", "Give me your arm, then."),
                    ("You can hear the whole bay from here.", "And nobody in it wants anything from us."),
                ][roll(3, 4)],
                (Kind::Shore, false) => [
                    ("The tide's on its way out. We can go along the water.", "Lead on."),
                    ("Smell that. Kelp and tar.", "Better than the inside of a shed."),
                    ("I used to skip stones here. I was good, too.", "Show me. I don't believe a word."),
                    ("As far as the rocks and back?", "Further, if the talk's good."),
                ][roll(3, 4)],
                (Kind::Hall, _) => [
                    ("The first one's mine.", "Then the second's mine."),
                    ("Find us the corner by the stove.", "If nobody's in it already."),
                    ("To the end of the day.", "And to whoever does the washing up."),
                    ("I've been thinking of this glass since noon.", "You could have said so sooner."),
                ][roll(3, 4)],
                (Kind::Sit, _) => [
                    ("Sit. Nobody needs us for an hour.", "That's the best thing I've heard today."),
                    ("I've not sat still since morning.", "Then sit. The work will keep."),
                    ("Watch them all hurrying. And us with nowhere to be.", "Don't say it too loud."),
                    ("I saved us the bench out of the wind.", "You think of everything."),
                ][roll(3, 4)],
            }
        };
        say(a, remark.to_string());
        say(b, answer.to_string());
        // Keep the actual arrival, weather and place. What brought them
        // here supplies the last exchange instead of changing the subject.
        if let Some(room) = helped_at {
            let work = self.s.data.rooms[room].spoken();
            let compare = format!("Beats working at {work}, doesn't it?");
            let job = format!("I nearly brought you a job, {fa}.");
            let mut pairs = vec![
                (job.as_str(), "You can ask me out without one, you know."),
                ("We should do this more often.", "Which bit? I'm quite keen on the part where we stop working."),
                ("If anyone asks, we're helping each other.", "We are, aren't we?"),
                ("What do I owe you for this?", "Another half hour. Whenever you've got one."),
            ];
            if here == room {
                pairs.push(("Funny being back here with nothing to do.", "Give it a minute. Somebody will ask."));
            } else {
                pairs.push((&compare, "I liked the company there too."));
            }
            if kind == Kind::Shore {
                pairs.push(("All these stones need sorting.", "Let the tide have a go first."));
            }
            if self.s.data.people[b].social < 50 {
                pairs.push(("I'm better at working than talking.", "You can be quiet with me."));
            }
            let pick = self.fresh_words(pairs.len(), roll(6, pairs.len()), |i| pairs[i].1);
            let (remark, reply) = pairs[pick];
            say(b, remark.into());
            say(a, reply.into());
            return lines;
        }
        // Something of their own to talk about.
        let (pa, pb) = (&self.s.data.people[a], &self.s.data.people[b]);
        if pa.likes == pb.likes {
            say(b, format!("Bring the {} next time. We could make an afternoon of it.", pa.likes));
            say(a, "I'd like that.".to_string());
        } else {
            say(b, [format!("Still at the {}, {fa}?", pa.likes), format!("And the {}? You were full of it last time.", pa.likes), format!("Tell me about the {}. I never ask.", pa.likes)][roll(4, 3)].clone());
            say(a, ["When I get the hour. You'd take to it.".to_string(), "Every hour I can steal. Come and see for yourself.".to_string(), format!("Not as much as I'd like. And your {}?", pb.likes), "I'll bore you with it all the way home.".to_string()][roll(5, 4)].clone());
        }
        lines
    }

    /// The end of the walk: at the place, looking for the other.
    pub(super) fn keep_meetup(&mut self, i: Id, peer: Id) {
        let now = self.s.clock.now;
        let here = self.get(i).room;
        let Some(m) = self.get(i).meetup.filter(|m| m.with == peer) else {
            return self.fail(i, "no plan to keep");
        };
        if here != m.room {
            return self.fail(i, "could not get to the meeting place");
        }
        let (me, you) = self.called(i, peer);
        let place = self.meeting_place(here);
        if m.arrived.is_none() {
            if let Some(mine) = &mut self.edit(i).meetup {
                mine.arrived = Some(now);
            }
            let how = if now + 3 < m.at {
                format!(", {} early", minutes_words(m.at - now))
            } else if now > m.at + 5 {
                format!(", {} late", minutes_words(now - m.at))
            } else {
                String::new()
            };
            self.met_step(m.serial, format!("{me} got to {place} at {}{how}.", clock(now)));
        }
        let b = self.get(peer);
        let theirs = b.meetup.filter(|o| o.serial == m.serial);
        let there = b.room == here && theirs.is_some() && !matches!(b.act, Travel | Sleep);
        if there && (theirs.is_some_and(|o| o.arrived.is_some()) || b.act == Wait || self.can_interrupt_routine(peer)) {
            return self.meet(i, peer, m);
        }
        let coming = b.end > now
            && (b.plan.as_ref().is_some_and(Plan::is_meetup) || (b.act == Travel && theirs.is_some() && b.target == m.room));
        // Someone late themselves still gives the other twenty minutes.
        let since = self.get(i).meetup.and_then(|x| x.arrived).unwrap_or(now);
        let limit = (m.at + WAIT).max(since + 20) + if coming { GRACE } else { 0 };
        if now >= limit && !there {
            return self.stood_up(i, peer, m);
        }
        if now >= m.at + WAIT + GRACE + 5 {
            // Here, but never free to turn round: the plan is let go.
            self.close_meetup(m.serial, End::Neither, Some(format!("{me} and {you} were both at {place} and never found the moment.")));
            return self.fail(i, "the plan came to nothing");
        }
        self.start(i, Wait, here, 5);
    }

    fn date_lines(&self, plan: &Met, a: Id, b: Id, kept_waiting: bool) -> Vec<Line> {
        let (x, y, words) = if plan.after.is_some() {
            (plan.who, plan.with, [
                "I owe you a whole evening.",
                "You owe me the truth. Did you still want to come?",
                "Yes. I wanted to turn up at your door and ask to start over.",
                "All right. Ask me.",
            ])
        } else if kept_waiting && self.venue(plan.room).is_some_and(|v| v.3 == Kind::View) {
            (a, b, [
                "I could see you coming the whole way up.",
                "Then you saw me running. Sorry I'm late.",
                "I saw you stop to fix your hair.",
                "I wanted to look nice for you.",
            ])
        } else if kept_waiting {
            (a, b, [
                "I've said goodbye to you three times in my head.",
                "I'm sorry I'm late. How did I take it?",
                "Badly. You asked me to stay.",
                "At least I got that bit right. Please stay.",
            ])
        } else {
            let words = match self.venue(plan.room).map(|v| v.3) {
                Some(Kind::Shore) => [
                    "I've been looking for a really slippery stone.",
                    "I said I didn't need one.",
                    "I know. I do.",
                    "Here. Give me your hand.",
                ],
                Some(Kind::Hall) => [
                    "I've thought it over. Let them guess.",
                    "How long do you give them?",
                    "Until you look at me like that again.",
                    "Oh. So everybody knows.",
                ],
                Some(Kind::View) => [
                    "You're supposed to be looking at the view.",
                    "I can see the view any day.",
                    "Actually, I came up here to look at you too.",
                    "Then we picked a good spot.",
                ],
                _ => [
                    "There. I've done it.",
                    "Done what?",
                    "Called it a date. Out loud.",
                    "Say it again. I missed it.",
                ],
            };
            (plan.who, plan.with, words)
        };
        [x, y, x, y].into_iter().zip(words)
            .map(|(who, text)| Line { who, text: text.into() }).collect()
    }

    /// Both are here.
    fn meet(&mut self, i: Id, peer: Id, m: Meetup) {
        let now = self.s.clock.now;
        let here = self.get(i).room;
        let theirs = self.get(peer).meetup;
        // The one who was here first, and the one who has just come.
        let mine_at = m.arrived.unwrap_or(now);
        let peer_at = theirs.and_then(|o| o.arrived).unwrap_or(now);
        let peer_first = peer_at < mine_at;
        let waited = mine_at.abs_diff(peer_at);
        let (a, b) = if peer_first { (peer, i) } else { (i, peer) };
        if let Some(mine) = &mut self.edit(peer).meetup
            && mine.arrived.is_none()
        {
            mine.arrived = Some(now);
        }
        let (na, nb) = (self.name(a), self.name(b));
        let (fa, fb) = self.called(a, b);
        let place = self.meeting_place(here);
        let late = mine_at.max(peer_at).saturating_sub(m.at);
        let debtor = [i, peer]
            .into_iter()
            .find(|&x| self.get(x).meetup.is_some_and(|o| o.owed));
        let plan = self.meetups().iter().find(|r| r.serial == m.serial);
        let birthday = plan.filter(|r| r.birthday)
            .map(|r| (r.who, r.with, r.made));
        let date = plan.filter(|r| r.date)
            .filter(|_| [(a, b), (b, a)].into_iter().all(|(x, y)| {
                self.get(x).bonds.get(&y).is_some_and(|bond| {
                    bond.rift.is_none() && bond.feud.is_none()
                        && bond.romance.is_some_and(|r| r.mutual && r.evening.is_none())
                })
            }));
        let helped_at = plan.and_then(|r| r.helped_at);
        let mut present = None;
        let (kind, detail, lines) = if let Some((host, guest, made)) = birthday {
            let mut lines = Vec::new();
            let mut say = |who, text: String| lines.push(Line { who, text });
            if late > 10 && waited > 3 {
                say(a, "I was just about to go.".into());
                say(b, "I'm sorry. Can you stay a little longer?".into());
            }
            let (_, _, exchange) = self.birthday_exchange(host, guest, made);
            for (who, words) in [guest, host, guest, host].into_iter().zip(exchange) {
                say(who, words.into());
            }
            // The host may have parted with the keepsake on the way.
            if let Some(item) = self.keepsake_to_give(host, guest) {
                present = Some((host, guest));
                let gift = self.s.data.items[item].name.to_lowercase();
                say(host, format!("Here. I want you to have this {gift}. Happy birthday."));
                say(guest, "For keeps? Wait till I show them at home.".into());
            }
            let detail = format!("{} met {} at {place} for {}'s birthday.",
                self.name(host), self.name(guest), first(&self.name(guest)));
            ("birthday outing", detail, lines)
        } else if let Some(hurt) = plan.and_then(|p| p.comfort) {
            let friend = if a == hurt { b } else { a };
            let mut lines = Vec::new();
            if let Some(x) = debtor {
                lines.push(Line { who: x, text: "I made it this time. Sorry about the other day.".into() });
            }
            let words = if self.venue(here).is_some_and(|v| v.3 == Kind::View) {
                ["I thought if I came up here I could pick out everybody's house.",
                 "I can't even tell which one's mine.",
                 "It's nice, isn't it? Not knowing which one to look at.",
                 "Want to stay a while?"]
            } else if self.s.data.rooms[here].outdoor {
                ["Right. Something else. How many gulls do you reckon it takes to carry me off?",
                 "Depends. Are you going willingly?",
                 "Earlier I might have. Today I'm staying here with you.",
                 "Good. I haven't got a plan for getting you back."]
            } else {
                ["I know I said let's talk about something else.",
                 "We can talk about it if you like.",
                 "Actually, could we just sit here a bit?",
                 "Move over a little."]
            };
            lines.extend([hurt, friend, hurt, friend].into_iter().zip(words)
                .map(|(who, text)| Line { who, text: text.into() }));
            let detail = format!("{} kept {} company at {place}.", self.name(friend), self.name(hurt));
            ("met", detail, lines)
        } else if let Some(plan) = date {
            let mut lines = self.date_lines(plan, a, b, late > 10 && waited > 3);
            let mut detail = format!("{na} and {nb} had their first date at {place}.");
            for (giver, receiver) in [(a, b), (b, a)] {
                if let Some(item) = self.keepsake_to_give(giver, receiver) {
                    present = Some((giver, receiver));
                    let gift = crate::errands::with_article(&self.s.data.items[item].name);
                    detail.push_str(&format!(" {} gave {} {gift}.", self.name(giver), self.name(receiver)));
                    lines.push(Line { who: giver, text: format!("I brought you {gift}. I've been saving it.") });
                    lines.push(Line { who: receiver, text: "For me? I'm keeping this.".into() });
                    break;
                }
            }
            ("first evening", detail, lines)
        } else {
            let how = if let Some(d) = debtor {
                format!(", as {} had promised after missing the last time", first(&self.name(d)))
            } else if late > 10 && waited <= 3 {
                format!(", both running late by about {}", minutes_words(late))
            } else if late > 10 {
                format!(" as they had agreed, {fb} {} late", minutes_words(late))
            } else {
                " as they had agreed".to_string()
            };
            let mut detail = format!("{na} and {nb} met at {place}{how}.");
            if let Some(room) = helped_at {
                detail.push_str(&format!(" They'd enjoyed working together at {}.", self.s.data.rooms[room].spoken()));
            }
            ("met", detail, self.meeting_lines(a, b, waited, debtor, helped_at))
        };
        let is_date = date.is_some();
        let (system, payload) = if is_date { ("romance", Payload::Romance) } else { ("meetup", Payload::Meetup) };
        let (speaker, listener) = if is_date { (lines[0].who, lines[1].who) } else { (a, b) };
        let event = self.log(speaker, system, kind, Some(listener), detail, payload, vec![m.event]);
        self.add_said(event, &lines);
        let step = if waited > 3 {
            format!("{fb} came at {}. {fa} had waited {}. They stayed {}.", clock(now), minutes_words(waited), minutes_words(TOGETHER))
        } else {
            format!("They met at {} and stayed {}.", clock(now), minutes_words(TOGETHER))
        };
        if let Some(r) = self.met_mut(m.serial) {
            r.said.extend(lines);
            r.event = event;
        }
        self.close_meetup(m.serial, End::Kept, Some(step));
        if let Some((host, guest)) = present {
            self.give_keepsake(host, guest, event);
        }
        if is_date {
            self.date_to_tell(a, b, here, event);
        }
        // The one already here puts down the waiting; both stay.
        self.account_for_interrupted_chat(peer, now);
        self.s.stats.social += 1;
        for (x, y) in [(i, peer), (peer, i)] {
            self.start(x, Talk, here, TOGETHER);
            let ag = self.edit(x);
            ag.last_chat = now;
            ag.partner = Some(y);
            ag.started_talk = false;
            ag.cause = event;
            let bond = ag.bonds.entry(y).or_default();
            bond.trust = (bond.trust + 3).min(40);
            if is_date && let Some(r) = &mut bond.romance {
                r.evening = Some(now);
            }
            bond.familiar += 1;
            bond.cause = event;
            ag.emotion = (ag.emotion + 12).min(1000);
            self.s.stats.changes += 1;
            let other = self.name(y);
            let note = match birthday {
                Some((_, guest, _)) if x == guest => format!("{other} made time for me on my birthday outing to {place}."),
                Some(_) => format!("I took {other} to {place} for their birthday."),
                None if helped_at.is_some() => format!("{other} and I went to {place} just for the company."),
                None if is_date => format!("My first date with {other} was at {place}."),
                None => format!("{other} and I met at {place}, as we had said we would."),
            };
            self.remember(x, event, note);
        }
        // The meeting itself can be the encounter that makes them friends.
        self.befriend(i, peer, event);
    }

    /// The wait is over and nobody came.
    fn stood_up(&mut self, i: Id, peer: Id, m: Meetup) {
        let now = self.s.clock.now;
        let here = self.get(i).room;
        let (name, other) = (self.name(i), self.name(peer));
        let (me, you) = self.called(i, peer);
        let place = self.meeting_place(here);
        let (excuse, why) = self.excuse(peer, here);
        let waited = now.saturating_sub(m.arrived.unwrap_or(now)).max(5);
        // Left waiting a second time, after the apology and the promise.
        let plan = self.meetups().iter().find(|r| r.serial == m.serial);
        let second = plan.is_some_and(|r| r.after.is_some() && r.who == peer);
        let birthday = plan.filter(|r| r.birthday).map(|r| r.with);
        let roll = |n: usize| (draw(self.s.seed, i * 311 + peer, now + 980) % n as u64) as usize;
        let lines = vec![Line {
            who: i,
            text: if m.owed {
                format!("I was here first, {you}. Like I said I'd be.")
            } else if birthday == Some(i) {
                "I wish I'd kept my birthday to myself.".into()
            } else if birthday == Some(peer) {
                format!("Happy birthday, {you}. Wherever you are.")
            } else if let Some(hurt) = plan.and_then(|r| r.comfort) {
                if i == hurt { "I just wanted someone to sit with.".into() }
                else { format!("I hope you're all right, {you}.") }
            } else if plan.is_some_and(|r| r.helped_at.is_some()) && !second {
                format!("Should've said I needed a hand, {you}.")
            } else if plan.is_some_and(|r| r.date) && !second {
                format!("It was a date, wasn't it, {you}? I didn't imagine that.")
            } else if second {
                [
                    format!("Twice, {you}. I'll not be asked a third time."),
                    format!("Not again, {you}. You promised."),
                    "Fool me twice. That's on me.".to_string(),
                ][roll(3)]
                .clone()
            } else {
                [
                format!("{you} isn't coming."),
                format!("{}. That's long enough.", capital(&minutes_words(waited))),
                format!("Well, {you}. I was here."),
                "I'll not stand here till dark.".to_string(),
                ][roll(4)]
                .clone()
            },
        }];
        let detail = format!(
            "{name} waited {} at {place} for {other}, who did not come. {you} {why}.",
            minutes_words(waited)
        );
        let event = self.log(i, "meetup", "stood up", Some(peer), detail, Payload::Meetup, vec![m.event]);
        self.add_said(event, &lines);
        if let Some(r) = self.met_mut(m.serial) {
            r.absent = Some((peer, excuse));
            r.why.clone_from(&why);
            r.event = event;
            r.said.extend(lines);
        }
        self.close_meetup(
            m.serial,
            End::StoodUp,
            Some(format!("{me} waited until {} and went. {you} {why}.", clock(now))),
        );
        let ag = self.edit(i);
        let bond = ag.bonds.entry(peer).or_default();
        bond.trust = (bond.trust - 4).max(-40);
        bond.cause = event;
        ag.emotion = (ag.emotion - 10).max(-1000);
        self.s.stats.changes += 1;
        self.remember(i, event, format!("I waited at {place} for {other}, who did not come."));
        self.remember(peer, event, format!("I was to meet {name} at {place}. I {why}."));
        self.start(i, Wait, here, 3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tell(sim: &Sim, m: &Met) {
        let d = &sim.s.data;
        println!(
            "PLAN d{} {} {} + {} at {} for d{} {} [{:?}]{}",
            m.made / 1440,
            clock(m.made),
            d.people[m.who].name,
            d.people[m.with].name,
            sim.meeting_place(m.room),
            m.at / 1440,
            clock(m.at),
            m.end.map(|(_, end)| end),
            if m.after.is_some() { " (second try)" } else { "" }
        );
        for (at, step) in &m.steps {
            println!("   d{} {} {step}", at / 1440, clock(*at));
        }
        for line in &m.said {
            println!("   SAID {}: {}", first(&d.people[line.who].name), line.text);
        }
    }

    /// Every plan made in some days, with what came of it. A reading aid:
    /// cargo test -p sim_core --lib meetup::tests -- --include-ignored --nocapture
    #[test]
    #[ignore]
    fn plans() {
        for seed in [42u64, 7, 3, 5, 11] {
            let mut sim = Sim::new(seed, ISLAND);
            let days = if seed == 42 { 8 } else { 4 };
            sim.advance(days * 1440);
            let all = sim.meetups();
            let count = |end: End| all.iter().filter(|m| m.end.is_some_and(|(_, e)| e == end)).count();
            println!(
                "SEED {seed}: {} plans in {days} days: kept {} stood up {} neither {} off {} open {} sorry {} audit {:?}",
                all.len(),
                count(End::Kept),
                count(End::StoodUp),
                count(End::Neither),
                count(End::Off),
                all.iter().filter(|m| m.end.is_none()).count(),
                all.iter().filter(|m| m.mended).count(),
                sim.audit()
            );
            if seed == 42 {
                for m in all {
                    tell(&sim, m);
                }
                for e in sim.s.events.iter().filter(|e| e.system == "meetup") {
                    println!("EVENT d{} {} [{}] {}", e.time / 1440, clock(e.time), e.kind, e.detail);
                }
            }
        }
    }

    #[test]
    fn the_apology_remembers_the_hour_not_the_end_of_the_wait() {
        let mut sim = Sim::new(42, ISLAND);
        let here = sim.get(0).room;
        let away = (here + 1) % sim.s.data.rooms.len();
        let now = sim.s.clock.now;
        let id = sim.agree(0, 1, here, now, 0, None, "Meet here.".into());
        let other = sim.edit(1);
        other.room = away;
        other.act = Work;
        other.meetup.as_mut().unwrap().forgot = false;
        sim.update_meetups();
        let saved = toml::to_string(&sim.get(1).meetup.unwrap()).unwrap();
        sim.edit(1).meetup = Some(toml::from_str(&saved).unwrap());
        sim.edit(1).act = Eat;
        sim.stood_up(0, 1, sim.get(0).meetup.unwrap());
        sim.say_sorry(1, 0, id, 0);
        let plan = sim.meetups().iter().find(|m| m.serial == id).unwrap();
        assert_eq!(plan.absent, Some((1, Excuse::Work)));
        assert!(plan.why.contains(&sim.s.data.rooms[away].spoken()));
        assert!(plan.said.iter().any(|l| l.who == 1 && l.text.contains(&plan.why)));
    }

    #[test]
    fn a_second_chance_depends_on_who_waited() {
        for (absent, waited) in [(0, 1), (1, 0)] {
            let mut sim = Sim::new(42, ISLAND);
            let room = sim.get(0).room;
            let id = sim.agree(0, 1, room, 600, 0, Some((0, 0)), "Another try.".into());
            sim.met_mut(id).unwrap().absent = Some((absent, Excuse::Work));
            sim.close_meetup(id, End::StoodUp, None);
            let before = sim.get(waited).bonds.get(&absent).map_or(0, |b| b.trust);
            sim.say_sorry(absent, waited, id, 0);
            let m = sim.meetups().back().unwrap();
            assert!(m.mended && m.serial == id);
            assert!(sim.get(0).meetup.is_none() && sim.get(1).meetup.is_none());
            let trust = sim.get(waited).bonds[&absent].trust;
            if absent == 0 {
                assert!(m.said.last().unwrap().text.starts_with("No."));
                assert!(m.steps.last().unwrap().1.contains("turned down"));
                assert_eq!(trust - before, 1);
            } else {
                assert!(m.said.last().unwrap().text.contains("one each"));
                assert_eq!(trust - before, 3);
            }
        }
    }

    #[test]
    fn a_plan_made_in_talk_is_kept_or_answered_for() {
        let mut sim = Sim::new(42, ISLAND);
        sim.advance(3 * 1440);
        let all = sim.meetups();
        assert!(!all.is_empty(), "nobody made a plan in three days");
        assert!(all.iter().any(|m| m.end.is_some_and(|(_, e)| e == End::Kept)));
        for m in all {
            assert!(m.at >= m.made + NOTICE);
            assert!(!m.said.is_empty());
            // A closed plan is no longer on either of them.
            if m.end.is_some() {
                for x in [m.who, m.with] {
                    assert!(sim.get(x).meetup.is_none_or(|mine| mine.serial != m.serial));
                }
            }
        }
        assert!(sim.audit().is_empty());
    }

    #[test]
    fn off_duty_plans_remember_the_actual_favor() {
        let mut sim = Sim::new(42, EVERYONE);
        let open = |sim: &Sim| sim.meetups().iter()
            .find(|m| m.helped_at.is_some() && m.after.is_none() && m.end.is_none()).cloned();
        while open(&sim).is_none() && sim.s.clock.now < 7 * 1440 {
            sim.advance(sim.s.clock.now + 20);
        }
        let plan = open(&sim).expect("no invitation after a week of favors");
        let proposal = sim.s.event(plan.event).unwrap();
        let work = sim.s.event(proposal.parents[0]).unwrap();
        let Payload::Exchange { aid: Some(aid), .. } = &work.payload else { panic!() };
        assert_eq!((plan.who, plan.with), (aid.recipient, aid.helper));
        assert_eq!(plan.helped_at, Some(work.room));
        assert!(aid.relief >= 30 && work.said.ends_with(&plan.said));
        let (state, agents) = sim.snapshot();
        let mut restored = Sim::restore(state, agents).unwrap();
        restored.advance(plan.at + WAIT + GRACE + 10);
        let done = restored.meetups().iter().find(|m| m.serial == plan.serial).unwrap();
        assert_eq!(done.helped_at, plan.helped_at);
        assert!(done.end.is_some());
        if matches!(done.end, Some((_, End::Kept))) {
            assert!(done.said.len() >= plan.said.len() + 4);
        }
        assert!(restored.audit().is_empty());
    }

    #[test]
    fn a_birthday_invitation_survives_until_both_arrive() {
        let mut sim = Sim::new(42, ISLAND);
        // The first open birthday plan of the fortnight, whenever it is made.
        let open = |sim: &Sim| sim.meetups().iter().find(|r| r.birthday && r.end.is_none()).cloned();
        while open(&sim).is_none() && sim.s.clock.now < 14 * 1440 {
            sim.advance(sim.s.clock.now + 20);
        }
        let plan = open(&sim).expect("nobody planned a birthday in a fortnight");
        assert_eq!(plan.made / 1440, sim.birthday_of(plan.with));
        assert!(!sim.quiet_birthday(plan.with, plan.who));
        let (state, agents) = sim.snapshot();
        let mut restored = Sim::restore(state, agents).unwrap();
        restored.advance(plan.at + WAIT + GRACE);
        let kept = restored.meetups().iter().find(|r| r.serial == plan.serial).unwrap();
        assert_eq!(kept.end.unwrap().1, End::Kept);
        assert!(kept.said.starts_with(&plan.said));
        let (opening, _, reply) = restored.birthday_exchange(plan.who, plan.with, plan.made);
        assert_eq!(kept.said[0].text, opening);
        assert!(kept.said.iter().any(|l| l.who == plan.who && l.text == reply[3]));
        assert!(restored.audit().is_empty());
    }

    #[test]
    fn a_date_survives_the_night_and_counts_only_when_both_arrive() {
        let mut sim = Sim::new(42, ISLAND);
        assert!(sim.close_family(0, 1));
        // Every first date arranged in a month, whoever it is between and
        // however it ends, until one is kept. A date somebody misses must
        // not count as an evening together.
        let open = |sim: &Sim| sim.meetups().iter().find(|m| m.date && m.end.is_none()).cloned();
        let mut kept_one = false;
        while !kept_one && sim.s.clock.now < 28 * 1440 {
            let Some(plan) = open(&sim) else {
                sim.advance(sim.s.clock.now + 20);
                continue;
            };
            let (a, b) = (plan.who, plan.with);
            assert!(sim.date_outstanding(b, a));
            assert!(sim.get(a).bonds[&b].romance.unwrap().evening.is_none());
            let (state, agents) = sim.snapshot();
            let mut restored = Sim::restore(state, agents).unwrap();
            restored.advance(plan.at + WAIT + GRACE);
            let ended = restored.meetups().iter().find(|m| m.serial == plan.serial).unwrap();
            let (time, end) = ended.end.expect("the date never ended");
            assert!(ended.said.starts_with(&plan.said));
            let evenings = [(a, b), (b, a)].map(|(x, y)| restored.get(x).bonds[&y].romance.unwrap().evening);
            if end == End::Kept {
                assert!(!restored.date_outstanding(a, b));
                assert!(ended.said.len() >= 6);
                assert_eq!(evenings, [Some(time); 2]);
                kept_one = true;
            } else {
                assert_eq!(evenings, [None; 2], "{end:?} counted as an evening together");
            }
            assert!(restored.audit().is_empty());
            sim = restored;
        }
        assert!(kept_one, "nobody kept a first date in four weeks");
    }

    #[test]
    fn hours_are_said_the_way_people_say_them() {
        assert_eq!(hour_words(1170), "half past seven");
        assert_eq!(hour_words(600), "ten");
        assert_eq!(hour_words(1005), "a quarter to five");
        assert_eq!(day_words(100, 1200), "this evening");
        assert_eq!(day_words(1300, 1440 + 600), "tomorrow morning");
    }
}
