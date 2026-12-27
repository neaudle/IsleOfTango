//! The old custom: nobody leaves an Icon sitting alone.
//!
//! An Icon keeps itself steady on company. One that has gone most of a day
//! without a word with anyone stops what it is doing, goes home to its dock
//! and stands down there. Nothing is wrong with it that anyone could mend
//! with a spanner. The island has always known what to do about it, without
//! quite knowing why: somebody who is free walks over and sits with it for
//! a while. Nobody is sent. If the day goes by and nobody has come, another
//! Icon notices the gap on the net and goes to look.
//!
//! What must stay true:
//! - The quiet is real: it is measured from the Icon's own last conversation
//!   and ends with its next one, whoever that is with.
//! - The visit is a walk across town by somebody with the time for it, to a
//!   place anybody may enter. Nobody on shift, hungry or ready for bed goes.
//! - One sitting ends a quiet. A second caller finds the Icon in company and
//!   stays a few minutes; nothing more is written.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

/// The provider name of the walk to a quiet Icon's dock.
pub const SIT: &str = "sit with a quiet Icon";
/// The provider name of an Icon's own standing down at its dock.
pub const STAND_DOWN: &str = "stand down at the dock";

/// How long without a word before an Icon goes quiet.
const QUIET: Minute = 19 * 60;
/// For this long after it is noticed only a few feel it is theirs to go.
const FIRST_CALL: Minute = 3 * 60;
/// How long nobody has come before another Icon goes to look.
const SEARCH: Minute = 6 * 60;
/// How long somebody sits.
const SITTING: Minute = 40;
/// The longest walk anyone takes for it.
const FAR: Minute = 45;
/// How many sittings the island remembers.
const KEPT: usize = 40;

/// An Icon that has stood down, and since when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quiet {
    /// The minute of its last conversation.
    pub last_word: Minute,
    /// When it stood down, and the event written for that.
    pub noticed: Minute,
    pub event: u64,
}

/// Somebody went and sat with a quiet Icon; kept past the event ring.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sat {
    pub icon: Id,
    pub who: Id,
    pub at: Minute,
    pub room: Id,
    pub last_word: Minute,
    /// The standing down and the sitting, as events.
    pub noticed: u64,
    pub event: u64,
    pub said: Vec<Line>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Custom {
    #[serde(default)]
    quiet: BTreeMap<Id, Quiet>,
    #[serde(default)]
    pub sat: VecDeque<Sat>,
}

impl Custom {
    pub fn is_empty(&self) -> bool {
        self.quiet.is_empty() && self.sat.is_empty()
    }
}

/// "since yesterday evening": when a minute was, seen from a later one.
/// The minutes between two moments that fall in the hours people call on one another.
fn waking(from: Minute, to: Minute) -> Minute {
    (from / 1440..=to / 1440)
        .map(|day| {
            let (open, shut) = (day * 1440 + 8 * 60, day * 1440 + 21 * 60);
            to.min(shut).saturating_sub(from.max(open))
        })
        .sum()
}

fn since(then: Minute, now: Minute) -> String {
    let days = now / 1440 - then / 1440;
    let ago = |part: &str| match days {
        0 => format!("this {part}"),
        1 => format!("yesterday {part}"),
        n => format!("the {part} {n} days ago"),
    };
    match then % 1440 / 60 {
        0..5 if days == 0 => "the small hours".into(),
        0..5 if days == 1 => "the small hours of yesterday".into(),
        0..5 => format!("the small hours {days} days ago"),
        5..12 => ago("morning"),
        12..17 => ago("afternoon"),
        17..22 => ago("evening"),
        _ if days <= 1 => "late last night".into(),
        _ => format!("late at night {days} days ago"),
    }
}

/// What is said when somebody sits down beside this Icon: the caller's
/// line, then the Icon's.
fn words(icon: &str, caller_is_icon: bool, pick: u64, overnight: bool) -> (&'static str, &'static str) {
    let turn = (pick / 3 % 2) as usize;
    if caller_is_icon {
        return match icon {
            "Tanny" => ("You dropped off the net. I came to look.", "How tiresome of me. Stay a moment, would you?"),
            "Jetty" => ("You dropped off the net. I came to look.", "You came all this way! I was only counting gulls. Twice."),
            _ => ("You dropped off the net. I came to look.", "Thank you for looking."),
        };
    }
    let caller = [
        "You've been quiet. I didn't bring anything. I just came to sit.",
        if overnight {
            "Nobody's had a word from you since yesterday. Mind if I sit?"
        } else {
            "Nobody's had a word out of you all day. Mind if I sit?"
        },
        "My gran said you never leave one of you sitting alone. So here I am.",
    ][(pick % 3) as usize];
    // Two answers to each opening, so a second visit is not the first again.
    let answer = match icon {
        "Tanny" => [
            ["That is rather the best thing you could have brought.", "Nothing is precisely what I was short of. Do sit."],
            ["I should like that very much. Mind the kale.", "Please. I have been composing a letter to nobody."],
            ["Your grandmother sat exactly there. Do sit down.", "Sensible woman. She brought a flask, mind you."],
        ],
        "Jetty" => [
            ["You came! Sit, sit. Tell me everything. Start with breakfast.", "Sitting! Yes. I am very good at sitting. Watch."],
            ["I counted every gull twice. Please say something that isn't a gull.", "Was I quiet? I thought I was being loud on the inside."],
            ["She was right! She was right. Sit here, it's out of the wind.", "I remember her! She threw the ball further than you will."],
        ],
        "Spindle" => [
            ["There is a turnstone on the third pile. You may watch it with me.", "Then sit. The tide will not mind the company either."],
            ["You may. I had lost count of the tide.", "If you must. No. That came out wrong. Please."],
            ["Then sit. I will try to remember how talking goes.", "She was a poor judge of birds and a good judge of this."],
        ],
        "Mica" => [
            ["Then sit, and I'll say you the one about the lamp.", "Good. Things brought have to be put somewhere."],
            ["Please. The relays never ask how I am.", "Sit. I have a line that wants a second ear."],
            ["It was a good rule. I wrote it down once and lost it.", "I have her voice on a reel somewhere. Sit, I'll find it."],
        ],
        _ => [["I would like that."; 2], ["Please do."; 2], ["Then sit. Thank you."; 2]],
    }[(pick % 3) as usize][turn];
    (caller, answer)
}

impl Sim {
    /// The Icons that have stood down, with since when.
    pub fn quiet_icons(&self) -> impl Iterator<Item = (Id, &Quiet)> {
        self.s.custom.quiet.iter().map(|(&i, q)| (i, q))
    }

    /// This Icon has stood down for want of company.
    pub fn icon_quiet(&self, i: Id) -> Option<&Quiet> {
        self.s.custom.quiet.get(&i)
    }

    /// The sittings the island remembers, oldest first.
    pub fn sittings(&self) -> impl Iterator<Item = &Sat> {
        self.s.custom.sat.iter()
    }

    /// Every pass: an Icon too long without a word stands down, and one
    /// that has had a word since is itself again.
    pub(super) fn update_custom(&mut self) {
        let now = self.s.clock.now;
        if now % 10 != 0 {
            return;
        }
        let ended: Vec<Id> = self
            .s
            .custom
            .quiet
            .iter()
            .filter(|&(&i, q)| self.get(i).last_chat > q.last_word || self.active_resident(i).is_none())
            .map(|(&i, _)| i)
            .collect();
        for i in ended {
            self.s.custom.quiet.remove(&i);
        }
        for i in 0..self.agents.len() {
            let Some(p) = self.active_resident(i) else { continue };
            if p.machine.is_none() || self.s.custom.quiet.contains_key(&i) {
                continue;
            }
            let a = self.get(i);
            let last_word = a.last_chat;
            let d = &self.s.data;
            // An Icon away across the water has its own reasons for silence.
            if now < last_word + QUIET
                || d.district(a.room) != d.district(p.home)
            {
                continue;
            }
            let (name, home) = (p.name.clone(), d.rooms[p.home].spoken());
            let detail = format!(
                "{name} had not had a word with anyone since {} and stood down at {home}.",
                since(last_word, now)
            );
            let event = self.log(i, "social", "gone-quiet", None, detail, Payload::IconCompany { icon: i, last_word }, vec![]);
            self.s.custom.quiet.insert(i, Quiet { last_word, noticed: now, event });
        }
    }

    /// The quiet Icon this resident would go and sit with now, its dock and
    /// the walk there.
    pub(crate) fn quiet_icon_for(&self, i: Id) -> Option<(Id, Id, Minute, i32)> {
        let now = self.s.clock.now;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let d = &self.s.data;
        let caller_is_icon = p.machine.is_some();
        if !caller_is_icon && (self.on_shift(i) || p.born_at.is_some() || i >= ISLAND) {
            return None;
        }
        self.s
            .custom
            .quiet
            .iter()
            .filter_map(|(&icon, q)| {
                if icon == i || self.s.custom.quiet.contains_key(&i) {
                    return None;
                }
                let home = self.active_resident(icon)?.home;
                let waited = now.saturating_sub(q.noticed);
                let bond = a.bonds.get(&icon);
                if bond.is_some_and(|b| b.rift.is_some() || b.trust < 0) {
                    return None;
                }
                let known = bond.is_some_and(|b| b.familiar >= 1);
                if caller_is_icon {
                    // Neighbours first: the night nobody could have come in does not count.
                    if waking(q.noticed, now) < SEARCH {
                        return None;
                    }
                } else {
                    if !known && p.community < 75 {
                        return None;
                    }
                    // At first only a few feel it is theirs to go.
                    if waited < FIRST_CALL && draw(self.s.seed, i, q.noticed) % 4 != 0 {
                        return None;
                    }
                }
                // It has to be at its dock, in this settlement, and alone.
                if self.get(icon).room != home
                    || d.district(home) != d.district(a.room)
                    || self.present[home].iter().any(|&j| j != icon && j != i)
                {
                    return None;
                }
                let walk = if a.room == home { 0 } else { self.walk_estimate(i, a.room, home)? };
                if walk > FAR {
                    return None;
                }
                let warmth = bond.map_or(0, |b| b.trust.clamp(0, 40) / 2);
                let score = 100 + p.community / 2 + warmth + ((waited / 60) as i32 * 5).min(40);
                Some((score - walk as i32 / 4, (icon, home, walk, score)))
            })
            .max_by_key(|&(key, (icon, ..))| (key, std::cmp::Reverse(icon)))
            .map(|(_, found)| found)
    }

    /// An Icon standing down at its dock, or somebody arriving to sit with
    /// one. Returns whether the plan was one of these.
    pub(super) fn finish_custom(&mut self, i: Id, plan: &Plan) -> bool {
        let Some(provider) = plan.why.as_ref().map(|why| why.provider.as_str()) else {
            return false;
        };
        let here = self.get(i).room;
        if provider == STAND_DOWN {
            self.start(i, Rest, here, 30);
            return true;
        }
        if provider != SIT {
            return false;
        }
        let now = self.s.clock.now;
        let Some(icon) = plan.peer.filter(|&j| self.get(j).room == here) else {
            self.start(i, Wait, here, 5);
            return true;
        };
        let Some(q) = self.s.custom.quiet.remove(&icon) else {
            // Somebody got here first: a few minutes with the two of them.
            self.start(i, Personal, here, 15);
            return true;
        };
        let (name, them) = (self.name(i), self.name(icon));
        let caller_is_icon = self.s.data.people[i].machine.is_some();
        // Each Icon works through its openings before one comes round again.
        let before = self.s.custom.sat.iter().filter(|s| s.icon == icon).count() as u64;
        let pick = draw(self.s.seed, icon, 77) % 6 + before;
        let (ask, answer) = words(&them, caller_is_icon, pick, now / 1440 > q.last_word / 1440);
        let place = self.s.data.rooms[here].spoken();
        let detail = format!(
            "{name} went over to {place} and sat with {them}, who had not had a word with anyone since {}. “{ask}” “{answer}”",
            since(q.last_word, now)
        );
        let said = vec![
            Line { who: i, text: ask.into() },
            Line { who: icon, text: answer.into() },
        ];
        let event = self.log(
            i,
            "social",
            "sat-with",
            Some(icon),
            detail,
            Payload::IconCompany { icon, last_word: q.last_word },
            vec![q.event],
        );
        if let Some(e) = self.s.event_mut(event) {
            e.said = said.clone();
        }
        self.bond_over(i, icon, 3);
        self.remember(i, event, format!("I sat with {them} when they had gone quiet."));
        self.remember(icon, event, format!("{name} came and sat with me when I had gone quiet."));
        for (x, lift) in [(i, 4), (icon, 12)] {
            let a = self.edit(x);
            a.last_chat = now;
            a.mood = (a.mood + lift).min(100);
        }
        self.start(icon, Personal, here, SITTING);
        self.start(i, Personal, here, SITTING);
        let sat = &mut self.s.custom.sat;
        sat.push_back(Sat {
            icon,
            who: i,
            at: now,
            room: here,
            last_word: q.last_word,
            noticed: q.event,
            event,
            said,
        });
        while sat.len() > KEPT {
            sat.pop_front();
        }
        true
    }

    /// The Chronicle's account of each time the custom was kept.
    pub fn custom_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.s
            .custom
            .sat
            .iter()
            .filter_map(|s| {
                let (who, icon) = (d.people[s.who].name.as_str(), d.people[s.icon].name.as_str());
                let first = who.split(' ').next().unwrap_or(who);
                let hours = (s.at - s.last_word) / 60;
                let headline = if d.people[s.who].machine.is_some() {
                    format!("{first} went looking for {icon}")
                } else {
                    format!("{first} went and sat with {icon}")
                };
                let mut story = format!(
                    "{icon} had gone {hours} hours without a word with anyone and stood down at {}. ",
                    d.rooms[s.room].spoken()
                );
                if d.people[s.who].machine.is_some() {
                    write!(story, "Nobody came, so {who} did.").unwrap();
                } else {
                    write!(story, "Nobody asked {who} to go. It is just what is done here.").unwrap();
                }
                for line in &s.said {
                    write!(story, " “{}”", line.text).unwrap();
                }
                if !needle.is_empty()
                    && !story.to_lowercase().contains(needle)
                    && !headline.to_lowercase().contains(needle)
                {
                    return None;
                }
                Some(Told {
                    opening: s.noticed,
                    last: s.event,
                    day: s.at / 1440,
                    category: "Icons",
                    headline,
                    story,
                    cited: vec![s.noticed, s.event],
                    people: vec![s.who, s.icon],
                    rooms: vec![s.room],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over three weeks every quiet ends in company, mostly a neighbour's,
    /// and nobody on shift walked off the job for it. (How many quiets
    /// there are in a given fortnight moves with everything else people
    /// do, so the window is long enough not to hang on one.)
    #[test]
    fn nobody_leaves_an_icon_sitting_alone() {
        let mut sim = Sim::new(42, ISLAND);
        let mut longest = 0;
        for step in 1..=(21 * 48) {
            sim.advance(step * 30);
            let now = sim.s.clock.now;
            for (_, q) in sim.quiet_icons() {
                longest = longest.max(now - q.noticed);
            }
        }
        let sat: Vec<&Sat> = sim.sittings().collect();
        // How many Icons go quiet in a fortnight moves with everything else
        // people find to talk about; that each quiet ends in company does not.
        assert!(sat.len() >= 2, "only {} sittings", sat.len());
        assert!(longest <= 20 * 60, "an Icon sat alone for {} hours", longest / 60);
        let neighbours = sat.iter().filter(|s| sim.s.data.people[s.who].machine.is_none()).count();
        assert!(neighbours * 2 > sat.len(), "{neighbours} of {} were neighbours", sat.len());
        for s in &sat {
            assert!(s.at >= s.last_word + QUIET);
            assert_eq!(s.said.len(), 2);
        }
        let told = sim.custom_told("");
        assert_eq!(told.len(), sat.len());
        assert!(told.iter().all(|t| t.category == "Icons" && t.cited.len() == 2));
        // And the Chronicle tells them with everything else.
        let all = crate::stories::Stories::default().told(&sim, None, 10);
        assert!(all.iter().any(|t| t.category == "Icons"));
    }

    /// A reading aid: `cargo test --release -p sim_core custom::tests::roll_call -- --ignored --nocapture`.
    #[test]
    #[ignore = "reading aid, 50 s: who went quiet over a fortnight and who came"]
    fn roll_call() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut seen = 0;
        for step in 1..=(14 * 48) {
            sim.advance(step * 30);
            for e in sim.s.events.iter().filter(|e| e.id > seen && matches!(e.payload, Payload::IconCompany { .. })) {
                println!("d{} {:02}:{:02} {}", e.time / 1440 + 1, e.time % 1440 / 60, e.time % 60, e.detail);
            }
            seen = sim.s.events.back().map_or(seen, |e| e.id);
        }
        for t in sim.custom_told("") {
            println!("\n{}", t.line());
        }
    }

    #[test]
    fn since_reads_like_speech() {
        assert_eq!(since(18 * 60, 1440 + 9 * 60), "yesterday evening");
        assert_eq!(since(8 * 60, 20 * 60), "this morning");
        assert_eq!(since(2 * 60, 1440 + 9 * 60), "the small hours of yesterday");
        assert_eq!(since(23 * 60, 1440 + 20 * 60), "late last night");
    }
}
