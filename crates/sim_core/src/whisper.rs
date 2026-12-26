//! A whisper can put a conversation on the resident's agenda. Both people
//! can refuse. Told keeps the outcome after the events leave the log.
use super::*;
use crate::dialogue::Line;

/// The provider name a whispered plan carries on its reason.
pub const WHISPER: &str = "a whisper";
/// A thought not acted on in this long fades.
const KEEP: Minute = 6 * 60;
/// How long a resident is left alone after a whisper.
const REST: Minute = 3 * 60;
/// How many times a resident goes looking before giving up.
const TRIES: u8 = 3;
/// How many whispers the island remembers.
const KEPT: usize = 24;
/// Hunger from which someone could do with a meal brought to them.
const PECKISH: i32 = 200;

/// What the whispered thought asks of the resident.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Nudge {
    /// Go and find them, and talk.
    Visit,
    /// Go and take a share of their work.
    Help,
    /// Go and make up the quarrel.
    Amends,
    /// Take them the spare meal in hand.
    Feed,
    /// Let them have the bowl this one is in line for (`last_bowl.rs`).
    Yield,
}

/// The thought a resident is carrying.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Whisper {
    pub nudge: Nudge,
    pub peer: Id,
    pub at: Minute,
    /// The `spirit/whisper` event in which the thought arrived.
    pub event: u64,
    pub serial: u32,
    /// Times they went looking and did not find the other free.
    pub tries: u8,
    /// Times they stood by while the other finished what they were at.
    #[serde(default)]
    pub waits: u8,
}

/// One thing the observer could whisper to a resident now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub nudge: Nudge,
    pub peer: Id,
    /// "Make it up with Bea Orr"
    pub label: String,
    /// Why the thought fits: "They quarrelled two days ago."
    pub hint: String,
}

/// One whisper and what came of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    pub serial: u32,
    pub at: Minute,
    pub who: Id,
    pub peer: Id,
    pub nudge: Nudge,
    pub heeded: bool,
    /// Still being carried; nothing has come of it yet.
    pub open: bool,
    /// What happened, in order, in plain sentences.
    pub steps: Vec<(Minute, String)>,
    /// The words of the conversation it led to, if it led to one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Line>,
}

/// Every whisper the island still remembers, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Whispers {
    #[serde(default)]
    pub told: VecDeque<Told>,
    #[serde(default)]
    pub count: u32,
    /// How many were taken up, and how many of those reached a conversation.
    #[serde(default)]
    pub heeded: u32,
    #[serde(default)]
    pub talked: u32,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn article(noun: &str) -> String {
    let vowel = noun.chars().next().is_some_and(|c| "aeiou".contains(c));
    format!("{} {noun}", if vowel { "an" } else { "a" })
}

fn ago(now: Minute, then: Minute) -> String {
    match now.saturating_sub(then) / 1440 {
        0 => "earlier today".into(),
        1 => "yesterday".into(),
        n => format!("{n} days ago"),
    }
}

impl Plan {
    pub fn is_whisper(&self) -> bool {
        self.act == Act::Talk
            && self
                .why
                .as_ref()
                .is_some_and(|why| why.provider == WHISPER)
    }
}

impl Sim {
    /// Every whisper still remembered, oldest first.
    pub fn whispers(&self) -> &VecDeque<Told> {
        &self.s.whispers.told
    }

    /// Why this resident cannot be whispered to just now, if they cannot.
    pub fn whisper_block(&self, i: Id) -> Option<String> {
        let now = self.s.clock.now;
        let p = self.s.data.people.get(i)?;
        let me = first(&p.name);
        if self.active_resident(i).is_none() {
            return Some(format!("{me} is away from the island."));
        }
        if p.machine.is_some() {
            return Some(format!("{me} is an Icon, and listens to the radio, not to whispers."));
        }
        if p.age < 16 {
            return Some(format!("{me} is too young to be sent on errands."));
        }
        if let Some(w) = self.get(i).whisper {
            return Some(format!(
                "{me} is already carrying a thought of {}.",
                self.name(w.peer)
            ));
        }
        if let Some(last) = self
            .s
            .whispers
            .told
            .iter()
            .rev()
            .find(|t| t.who == i)
            .filter(|t| now < t.at + REST)
        {
            let free = last.at + REST;
            return Some(format!(
                "{me} has only just had a whisper. Let it settle until {:02}:{:02}.",
                free % 1440 / 60,
                free % 60
            ));
        }
        None
    }

    /// Whether `j` is somewhere `i` could walk to and find them.
    pub(super) fn within_reach(&self, i: Id, j: Id) -> bool {
        let d = &self.s.data;
        let Some(q) = self.active_resident(j) else {
            return false;
        };
        let (here, there) = (self.get(i).room, self.get(j).room);
        i != j
            && q.age >= 13
            && d.district(here) == d.district(there)
            && !matches!(d.rooms[there].portal, Portal::Sea)
    }

    /// The meal in hand that is not the one set aside for their own next meal.
    fn spare_meal(&self, i: Id) -> Option<Id> {
        let item = self.carried_meal(i)?;
        let count = self.get(i).inventory[item].count;
        (count > 0 && !(self.get(i).packed == Some(item) && count == 1)).then_some(item)
    }

    /// What the observer could whisper to this resident now, most telling
    /// first. Every hint is something true of the two at this minute.
    pub fn whisper_choices(&self, i: Id) -> Vec<Choice> {
        if self.whisper_block(i).is_some() {
            return vec![];
        }
        let now = self.s.clock.now;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let me = first(&p.name).to_string();
        let mut known: Vec<Id> = a.bonds.keys().copied().collect();
        for &j in self.occupants(a.room) {
            if !known.contains(&j) {
                known.push(j);
            }
        }
        known.retain(|&j| self.within_reach(i, j));
        let mut out: Vec<Choice> = vec![];
        let add = |out: &mut Vec<Choice>, nudge, peer: Id, label: String, hint: String| {
            let there = self.get(peer).room;
            if !out.iter().any(|c: &Choice| c.peer == peer)
                && out.len() < 4
                && (there == a.room || self.walk_estimate(i, a.room, there).is_some())
            {
                out.push(Choice {
                    nudge,
                    peer,
                    label,
                    hint,
                });
            }
        };
        // At a table with fewer bowls left than people waiting, and in line
        // for one of them: the bowl could go to someone who would miss out.
        if let Some((dish, unit)) = self.bowl_in_line(i) {
            let place = self.s.data.rooms[a.room].spoken();
            for (j, left, waiting) in self.could_yield_to(i).into_iter().take(2) {
                let you = self.name(j);
                let bowls = match left {
                    1 => format!("One {unit} of {dish} is left"),
                    n => format!("{n} {unit}s of {dish} are left"),
                };
                out.push(Choice {
                    nudge: Nudge::Yield,
                    peer: j,
                    label: format!("Let {you} have your {unit}"),
                    hint: format!(
                        "{bowls} at {place} and {waiting} are waiting. {me} will get one. {} will not.",
                        first(&you)
                    ),
                });
            }
        }
        // A quarrel not yet put down.
        for &j in &known {
            if let Some(rift) = a.bonds.get(&j).and_then(|b| b.rift) {
                let you = self.name(j);
                let sore = if self.ready(i, j) {
                    format!("{me} has cooled down since.")
                } else {
                    format!("{me} is still sore about it.")
                };
                add(
                    &mut out,
                    Nudge::Amends,
                    j,
                    format!("Make it up with {you}"),
                    format!("They quarrelled {} and have not made it up. {sore}", ago(now, rift.since)),
                );
            }
        }
        // A spare meal in hand, and someone who has gone without.
        if let Some(item) = self.spare_meal(i) {
            let dish = self.s.data.items[item].name.to_lowercase();
            let hungriest = known
                .iter()
                .copied()
                .filter(|&j| {
                    let b = self.get(j);
                    self.s.data.people[j].machine.is_none()
                        && b.hunger >= PECKISH
                        && !matches!(b.act, Sleep | Travel | Eat)
                        && b.inventory[item].count < self.s.data.items[item].stack
                        && a.bonds.get(&j).is_none_or(|bond| bond.rift.is_none())
                })
                .max_by_key(|&j| (self.get(j).hunger, std::cmp::Reverse(j)));
            if let Some(j) = hungriest {
                let you = self.name(j);
                let state = if self.get(j).hunger >= 300 {
                    "has gone a long time without a meal"
                } else {
                    "is getting hungry"
                };
                add(
                    &mut out,
                    Nudge::Feed,
                    j,
                    format!("Take {you} something to eat"),
                    format!("{me} is carrying {} to spare, and {} {state}.", article(&dish), first(&you)),
                );
            }
        }
        // Nothing in hand, but a pot on a table nearby and someone who has
        // gone without: fetch a bowl and carry it over (`carried.rs`).
        if self.spare_meal(i).is_none()
            && let Some((serial, room, _)) = self.pot_within_reach(i)
            && let Some(pot) = self.s.kitchen.pot(serial)
        {
            let d = &self.s.data;
            let hungriest = known
                .iter()
                .copied()
                .filter(|&j| self.could_use_a_bowl(i, j) && self.can_interrupt_routine(j))
                .max_by_key(|&j| (self.get(j).hunger, std::cmp::Reverse(j)));
            if let Some(j) = hungriest {
                let you = self.name(j);
                let unit = crate::carried::unit_of(d, pot.dish);
                let dish = crate::kitchen::dish_name(d, pot.dish);
                let whose = if pot.cook == i {
                    "their own".to_string()
                } else {
                    format!("{}'s", d.people[pot.cook].name)
                };
                let state = if self.get(j).hunger >= 300 {
                    "has gone a long time without a meal"
                } else {
                    "is getting hungry"
                };
                let place = &d.rooms[room].name;
                let on_table = if room == a.room {
                    format!("There is {whose} {dish} on the table here at {place}.")
                } else {
                    format!("There is {whose} {dish} on the table at {place}.")
                };
                add(
                    &mut out,
                    Nudge::Feed,
                    j,
                    format!("Take {you} a {unit} of {dish}"),
                    format!("{} {state}. {on_table}", first(&you)),
                );
            }
        }
        // A favor still owed.
        for &j in &known {
            let Some(b) = a.bonds.get(&j) else { continue };
            if b.owed > 0 && b.rift.is_none() {
                let you = self.name(j);
                add(
                    &mut out,
                    Nudge::Visit,
                    j,
                    format!("Remember what you owe {you}"),
                    format!(
                        "{} did {me} a good turn {}. It has not been returned.",
                        first(&you),
                        ago(now, b.owed_at)
                    ),
                );
            }
        }
        // Either friend can make the first move after a missed birthday.
        for &j in &known {
            if self.belated_index(i, j).is_some()
                && a.bonds.get(&j).is_some_and(|b| b.rift.is_none() && b.owed == 0)
            {
                let you = self.name(j);
                add(
                    &mut out,
                    Nudge::Visit,
                    j,
                    format!("Have a belated birthday with {you}"),
                    format!("{me} and {} missed each other at the birthday supper.", first(&you)),
                );
            }
        }
        // Someone worn down by their work.
        let mut worn: Vec<Id> = known
            .iter()
            .copied()
            .filter(|&j| {
                self.get(j).strain >= 120
                    && self.get(j).act == Work
                    && a.bonds.get(&j).is_none_or(|b| b.rift.is_none())
            })
            .collect();
        worn.sort_by_key(|&j| (std::cmp::Reverse(self.get(j).strain), j));
        for j in worn.into_iter().take(2) {
            let you = self.name(j);
            add(
                &mut out,
                Nudge::Help,
                j,
                format!("Lend {you} a hand"),
                format!(
                    "{} is at work at {} and feeling the strain of it.",
                    first(&you),
                    self.s.data.rooms[self.get(j).room].name
                ),
            );
        }
        // Someone they know laid up with a cold.
        for &j in &known {
            if self.get(j).ill_until > now && a.bonds.get(&j).is_some_and(|b| b.rift.is_none()) {
                let you = self.name(j);
                add(
                    &mut out,
                    Nudge::Visit,
                    j,
                    format!("Look in on {you}"),
                    format!("{} is laid up with a cold.", first(&you)),
                );
            }
        }
        // Friends, the one longest unseen first.
        let mut friends: Vec<(Id, u64)> = known
            .iter()
            .filter_map(|&j| {
                let b = a.bonds.get(&j)?;
                (b.rift.is_none() && (b.friends.is_some() || p.friend == j)).then_some((j, b.cause))
            })
            .collect();
        friends.sort_by_key(|&(j, last)| (last, j));
        for (j, _) in friends.into_iter().take(2) {
            let you = self.name(j);
            let hint = if p.friend == j {
                format!("{} is {me}'s oldest friend.", first(&you))
            } else {
                format!("{me} and {} count each other friends.", first(&you))
            };
            add(&mut out, Nudge::Visit, j, format!("Look in on {you}"), hint);
        }
        // Someone in the same room they have never spoken to.
        let strangers: Vec<Id> = self
            .occupants(a.room)
            .iter()
            .copied()
            .filter(|&j| {
                known.contains(&j)
                    && a.bonds.get(&j).is_none_or(|b| b.familiar == 0 && b.rift.is_none())
                    && self.s.data.people[j].home != p.home
            })
            .take(2)
            .collect();
        for j in strangers {
            let you = self.name(j);
            add(
                &mut out,
                Nudge::Visit,
                j,
                format!("Say hello to {you}"),
                format!(
                    "{} is here at {} too. The two have never spoken.",
                    first(&you),
                    self.s.data.rooms[a.room].name
                ),
            );
        }
        out.truncate(4);
        out
    }

    /// How likely the resident is to take the thought up, out of 100, and
    /// what weighs most against it.
    fn heed(&self, i: Id, nudge: Nudge, peer: Id) -> (i32, Option<&'static str>) {
        let now = self.s.clock.now;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let trust = a.bonds.get(&peer).map_or(0, |b| b.trust);
        let mut score = 72 + p.community / 5 + a.mood / 3 + trust / 3;
        let mut worst: (i32, Option<&'static str>) = (0, None);
        let mut against = |cost: i32, why: &'static str| {
            score -= cost;
            if cost > worst.0 {
                worst = (cost, Some(why));
            }
        };
        if a.ill_until > now {
            against(45, "ill");
        }
        if a.hunger >= 300 {
            against(25, "hungry");
        }
        if a.fatigue >= 850 {
            against(25, "tired");
        }
        if nudge == Nudge::Amends && !self.ready(i, peer) {
            against(35, "angry");
        }
        if self.on_shift(i) && a.act == Work {
            against((p.duty / 8).clamp(0, 15), "work");
        }
        let lately = self
            .s
            .whispers
            .told
            .iter()
            .filter(|t| t.who == i && now < t.at + 1440)
            .count() as i32;
        if lately > 0 {
            against(lately * 15, "nagged");
        }
        (score.clamp(8, 96), worst.1)
    }

    /// Whisper a thought of `peer` to resident `i`. `Ok(true)` when they
    /// take it up, `Ok(false)` when they let it go, and `Err` with the
    /// reason when the whisper cannot be made at all.
    pub fn whisper(&mut self, i: Id, nudge: Nudge, peer: Id) -> Result<bool, String> {
        if let Some(block) = self.whisper_block(i) {
            return Err(block);
        }
        if !self
            .whisper_choices(i)
            .iter()
            .any(|c| c.nudge == nudge && c.peer == peer)
        {
            return Err("That thought no longer fits the moment.".into());
        }
        let now = self.s.clock.now;
        let (name, other) = (self.name(i), self.name(peer));
        let (me, you) = (first(&name).to_string(), first(&other).to_string());
        let (chance, against) = self.heed(i, nudge, peer);
        let roll = (draw(self.s.seed, i, now + 77) % 100) as i32;
        let heeded = roll < chance;
        let asleep = self.get(i).act == Sleep;
        let p = &self.s.data.people[i];
        let bond = self.get(i).bonds.get(&peer);
        let strangers = p.friend != peer && bond.is_none_or(|b| b.familiar == 0 && b.friends.is_none());
        // More sociable residents lean toward the second reading.
        let outgoing = (draw(self.s.seed, i * 311 + peer, now + 501) % 100) < p.social as u64;
        let say = |quiet: &str, chatty: &str| {
            (if outgoing { chatty } else { quiet }).replace("{you}", &you)
        };
        let thought = if heeded {
            match nudge {
                Nudge::Visit if bond.is_some_and(|b| b.owed > 0) => say(
                    "I still owe {you}. Best go see what I can do.",
                    "{you} did me a good turn. Time I paid it back.",
                ),
                Nudge::Visit if self.belated_index(i, peer).is_some() => say(
                    "I still want that moment with {you}.",
                    "Who says we can't have that birthday today?",
                ),
                Nudge::Visit if self.get(peer).ill_until > now => say(
                    "I'll check on {you}. Just a quick word at the door.",
                    "Poor {you}. I'll go see if that cold's any better.",
                ),
                Nudge::Visit if p.friend == peer => say(
                    "I could use a bit of quiet with {you}.",
                    "I want a good long gossip with {you}.",
                ),
                Nudge::Visit if strangers => say(
                    "Just say hello to {you}. I can manage that.",
                    "How have I never said a word to {you}? Here goes.",
                ),
                Nudge::Visit => say(
                    "I wonder how {you} is getting on. I'll go see.",
                    "{you}! I could do with a chat.",
                ),
                Nudge::Help => say(
                    "I'll see if {you} needs an extra pair of hands.",
                    "I'll see if I can talk {you} into taking a break.",
                ),
                Nudge::Amends => say(
                    "If I wait till I know what to say to {you}, we'll be old.",
                    "I miss {you}. All right, I'll go first.",
                ),
                Nudge::Yield => say(
                    "I'll let {you} go ahead. Quietly.",
                    "There's room for {you} if I step out of line.",
                ),
                Nudge::Feed => {
                    if let Some(k) = self.spare_meal(i) {
                        let dish = self.s.data.items[k].name.to_lowercase();
                        format!("I'll save this {dish} for {you}.")
                    } else {
                        say(
                            "I'll fetch {you} a helping before it's all gone.",
                            "Bet {you} could eat. I'll bring some over.",
                        )
                    }
                }
            }
        } else {
            match against {
                Some("ill") if nudge == Nudge::Yield => "With this cold? I need mine.".into(),
                Some("ill") => say(
                    "I've got a cold. Best keep my distance.",
                    "What, and give {you} my cold for company?",
                ),
                Some("hungry") if nudge == Nudge::Yield => say(
                    "I'm hungry too. I'm keeping my place.",
                    "I like to think I'm generous. Then I smell the food.",
                ),
                Some("hungry") => say(
                    "Let me eat first.",
                    "All I can hear is my stomach.",
                ),
                Some("tired") if nudge == Nudge::Yield => "I'm worn out. I've earned this one.".into(),
                Some("tired") => say(
                    "Tomorrow, maybe. I'm dead on my feet.",
                    "If I close my eyes for a second, will this idea go away?",
                ),
                Some("angry") => say(
                    "{you} can come to me first.",
                    "Oh, I've got a few words for {you}. Best keep them to myself.",
                ),
                Some("work") if !p.task.is_empty() => format!("Who's going to {} if I go?", p.task),
                Some("work") => "I've work to finish.".into(),
                Some("nagged") => say(
                    "I'd like a minute alone in my own head.",
                    "You again? Go whisper in somebody else's ear.",
                ),
                _ => match nudge {
                    Nudge::Visit if strangers => say(
                        "What would I even say to {you}?",
                        "If {you} says hello first, I'll say it back.",
                    ),
                    Nudge::Visit => say("I'd sooner be on my own.", "{you} can come find me."),
                    Nudge::Amends => "I've rehearsed my bit. I don't like how it ends.".into(),
                    Nudge::Help => format!("{you} can manage without me."),
                    Nudge::Feed => "Let somebody else play waiter.".into(),
                    Nudge::Yield => "I'm keeping my place.".into(),
                },
            }
        };
        let reason = match against {
            Some("ill") if nudge == Nudge::Yield => "too ill to go without",
            Some("ill") => "too ill to go anywhere",
            Some("hungry") => "too hungry to think of anything but food",
            Some("tired") => "too tired",
            Some("angry") => "still too angry",
            Some("work") => "not willing to leave work half done",
            Some("nagged") => "tired of sudden thoughts for one day",
            _ => "not in the mood",
        };
        let detail = match (heeded, asleep) {
            (true, true) => format!("{name} stirred in their sleep with a thought of {other}."),
            (true, false) => format!("{name} stopped as if someone had spoken, and thought of {other}."),
            (false, _) => format!("{name} thought of {other} and let the thought go: {reason}."),
        };
        let event = self.log(
            i,
            "spirit",
            if heeded { "whisper" } else { "shrugged" },
            Some(peer),
            detail.clone(),
            Payload::Whisper,
            vec![],
        );
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line {
                who: i,
                text: thought.clone(),
            }];
        }
        self.s.whispers.count += 1;
        let serial = self.s.whispers.count;
        let step = if asleep && !heeded {
            format!("{me} slept through it.")
        } else if !heeded {
            format!("{me} shrugged. \"{thought}\"")
        } else if asleep {
            format!("{me} stirred in their sleep. The thought of {you} will be there on waking.")
        } else {
            format!("{me} paused. \"{thought}\"")
        };
        self.s.whispers.told.push_back(Told {
            serial,
            at: now,
            who: i,
            peer,
            nudge,
            heeded,
            open: heeded,
            steps: vec![(now, step)],
            said: vec![],
        });
        while self.s.whispers.told.len() > KEPT {
            self.s.whispers.told.pop_front();
        }
        if heeded {
            self.s.whispers.heeded += 1;
            self.edit(i).whisper = Some(Whisper {
                nudge,
                peer,
                at: now,
                event,
                serial,
                tries: 0,
                waits: 0,
            });
            self.remember(i, event, format!("A thought of {other} came to me from nowhere."));
            if nudge == Nudge::Feed && self.spare_meal(i).is_none() {
                self.begin_whispered_carry(i, peer, serial, event);
            }
            // Someone at an ordinary task looks up from it at once; anyone
            // else comes to the thought when what they are doing is done.
            if self.can_interrupt_routine(i) && self.whisper_goal(i).is_some() {
                let last = self.get(i).last_chat;
                self.account_for_interrupted_chat(i, now);
                self.edit(i).last_chat = last;
                let room = self.get(i).room;
                self.start(i, Wait, room, 2);
                self.sync_things();
            }
        }
        Ok(heeded)
    }

    /// Where the thought would take the resident right now, and the walk:
    /// the room the other is in, when they are near and free to be found.
    pub(crate) fn whisper_goal(&self, i: Id) -> Option<(Id, Minute)> {
        let a = self.get(i);
        let w = a.whisper?;
        // Nothing to walk to: the thought is acted on when they are served.
        if w.nudge == Nudge::Yield {
            return None;
        }
        if a.carrying.is_some() {
            return self.carry_goal(i);
        }
        if !self.within_reach(i, w.peer) {
            return None;
        }
        let b = self.get(w.peer);
        // Nobody is woken or chased down the road; someone at a meal or
        // in talk will be done by the time the walk is.
        if matches!(b.act, Sleep | Travel) {
            return None;
        }
        if b.room == a.room {
            return Some((b.room, 0));
        }
        self.walk_estimate(i, a.room, b.room).map(|walk| (b.room, walk))
    }

    pub(super) fn told_step(&mut self, serial: u32, text: String) {
        let now = self.s.clock.now;
        if let Some(t) = self.s.whispers.told.iter_mut().find(|t| t.serial == serial) {
            t.steps.push((now, text));
        }
    }

    pub(super) fn close_whisper(&mut self, i: Id, serial: u32) {
        self.edit(i).whisper = None;
        if let Some(t) = self.s.whispers.told.iter_mut().find(|t| t.serial == serial) {
            t.open = false;
        }
    }

    /// Thoughts nobody acted on fade.
    pub(super) fn update_whispers(&mut self) {
        let now = self.s.clock.now;
        let stale: Vec<(Id, u32, Id)> = self
            .s
            .whispers
            .told
            .iter()
            .filter(|t| t.open && now >= t.at + KEEP)
            .map(|t| (t.who, t.serial, t.peer))
            .collect();
        for (i, serial, peer) in stale {
            if self.get(i).whisper.is_some_and(|w| w.serial == serial) {
                // A walk already under way is finished, not forgotten.
                if self.get(i).plan.as_ref().is_some_and(Plan::is_whisper) {
                    continue;
                }
                let (me, you) = (self.name(i), self.name(peer));
                self.told_step(
                    serial,
                    format!(
                        "The thought of {} faded before {} found a moment to act on it.",
                        first(&you),
                        first(&me)
                    ),
                );
            }
            self.close_whisper(i, serial);
        }
    }

    /// The end of a whispered walk: the resident stands where they expected
    /// to find the other. What happens next is the two of them.
    pub(super) fn keep_whisper(&mut self, i: Id, peer: Id) {
        let here = self.get(i).room;
        let Some(w) = self.get(i).whisper.filter(|w| w.peer == peer) else {
            return self.fail(i, "the thought had gone");
        };
        let (name, other) = (self.name(i), self.name(peer));
        let (me, you) = (first(&name).to_string(), first(&other).to_string());
        let place = self.s.data.rooms[here].name.clone();
        let there = self.get(peer).room == here;
        let free = if w.nudge == Nudge::Feed {
            !matches!(self.get(peer).act, Sleep | Travel)
        } else {
            self.can_interrupt_routine(peer)
        };
        // Found, but at a meal or deep in talk: stand by a few minutes.
        if there && !free && w.waits < 6 && self.get(peer).act != Sleep {
            if w.waits == 0 {
                self.told_step(
                    w.serial,
                    format!("{me} found {you} at {place} and waited for a free moment."),
                );
            }
            if let Some(mine) = &mut self.edit(i).whisper {
                mine.waits += 1;
            }
            return self.start(i, Wait, here, 5);
        }
        if !there || !free {
            let missed = if there {
                format!("{you} was too busy to stop, and {me} did not press.")
            } else {
                format!("{me} went to {place} for {you}, but {you} had already gone.")
            };
            self.told_step(w.serial, missed);
            if there || w.tries + 1 >= TRIES {
                if !there {
                    self.told_step(w.serial, format!("{me} gave up looking."));
                }
                self.close_whisper(i, w.serial);
            } else if let Some(mine) = &mut self.edit(i).whisper {
                mine.tries += 1;
            }
            return self.fail(i, "could not find them");
        }
        let before = self.s.stats.events;
        let mut steps = vec![];
        if w.nudge == Nudge::Feed {
            if let Some(line) = self.whispered_meal(i, peer, &w) {
                steps.push(line);
            }
        }
        if self.can_interrupt_routine(peer) {
            self.talk(i, peer);
        } else {
            self.start(i, Wait, here, 3);
        }
        // Read back what the two of them made of it.
        let mut turns = vec![];
        let mut talk = None;
        for e in self.s.events.iter().rev().take_while(|e| e.id > before) {
            if e.system != "social" {
                continue;
            }
            match e.kind.as_str() {
                "accepted" | "declined" if e.actor == i && e.peer == Some(peer) => talk = Some(e.clone()),
                "friends" | "quarrel" | "amends" | "mend" => turns.push(e.kind.clone()),
                _ => {}
            }
        }
        let mut said = vec![];
        match talk {
            Some(e) if e.kind == "declined" => {
                steps.push(if w.nudge == Nudge::Amends {
                    format!("{me} found {you} at {place} and tried to make peace. {you} was not ready to hear it.")
                } else {
                    format!("{me} found {you} at {place}, but {you} had no time for {me} just then.")
                });
                said = e.said;
            }
            Some(e) => {
                let (aid, delta, intent) = match &e.payload {
                    Payload::Exchange {
                        aid,
                        trust_delta,
                        intent,
                    } => (aid.clone(), *trust_delta, intent.clone()),
                    _ => (None, [0, 0], String::new()),
                };
                let mut line = match aid {
                    Some(aid) if intent == "make amends" => {
                        let terms = if aid.repayment { "returning the favor" } else { "asking nothing in return" };
                        format!("{me} apologized to {you} at {place} and shared the work for half an hour, {terms}.")
                    }
                    Some(aid) if aid.repayment && aid.helper == i => format!(
                        "{me} found {you} at {place} and worked alongside for half an hour, returning the favor owed."
                    ),
                    Some(aid) if aid.helper == i => format!(
                        "{me} found {you} at {place} and took a share of the work for half an hour. {you} owes {me} a favor now."
                    ),
                    Some(_) => format!("{me} found {you} at {place}, and it was {you} who ended up helping {me}."),
                    None if intent == "belated birthday" => {
                        format!("{me} and {you} had a birthday celebration of their own at {place}.")
                    }
                    None if intent == "make amends" => {
                        format!("{me} found {you} at {place} and said sorry. {you} took it well.")
                    }
                    None => format!("{me} found {you} at {place} and the two talked."),
                };
                if turns.iter().any(|k| k == "amends" || k == "mend") {
                    line.push_str(" The quarrel between them is over.");
                }
                if turns.iter().any(|k| k == "friends") {
                    line.push_str(" They count each other friends now.");
                }
                if turns.iter().any(|k| k == "quarrel") {
                    line.push_str(" It turned into a quarrel.");
                } else {
                    line.push_str(&match (delta[0].signum(), delta[1].signum()) {
                        (1, 1) => " Each came away thinking better of the other.".to_string(),
                        (1, _) => format!(" {me} came away thinking better of {you}."),
                        (_, 1) => format!(" {you} came away thinking better of {me}."),
                        (-1, _) => format!(" {me} came away less sure of {you}."),
                        (_, -1) => format!(" {you} came away less sure of {me}."),
                        _ => String::new(),
                    });
                }
                steps.push(line);
                // A plan made over the work belongs after the help in the
                // player's account, even when the recipient did the asking.
                if w.nudge == Nudge::Help
                    && let Some(plan) = self.s.events.iter().rev().take_while(|p| p.id > e.id)
                        .find(|p| p.system == "meetup" && p.parents.contains(&e.id))
                {
                    steps.push(plan.detail.clone());
                }
                said = e.said;
            }
            None if steps.is_empty() => {
                steps.push(format!("{me} found {you} at {place}, but the moment had passed."))
            }
            None => {}
        }
        for line in steps {
            self.told_step(w.serial, line);
        }
        if let Some(t) = self
            .s
            .whispers
            .told
            .iter_mut()
            .find(|t| t.serial == w.serial)
        {
            t.said.extend(said);
        }
        self.close_whisper(i, w.serial);
    }

    /// Hand over the spare meal. Returns the sentence for the record.
    fn whispered_meal(&mut self, i: Id, peer: Id, w: &Whisper) -> Option<String> {
        let (name, other) = (self.name(i), self.name(peer));
        let (me, you) = (first(&name).to_string(), first(&other).to_string());
        let hungry = self.get(peer).hunger;
        let item = self.spare_meal(i)?;
        if self.transfer_spare_meal(i, peer) != Some(item) {
            return None;
        }
        let dish = self.s.data.items[item].name.to_lowercase();
        let gift = self.log(
            i,
            "spirit",
            "meal",
            Some(peer),
            format!("{name} brought {other} {}, unasked.", article(&dish)),
            Payload::Whisper,
            vec![w.event],
        );
        let thanks = if hungry >= 300 {
            format!("I've had nothing for hours. Thank you, {me}.")
        } else if hungry >= PECKISH {
            format!("I was just thinking about food. That's kind, {me}.")
        } else {
            format!("For me? I'll keep it for later. Thank you, {me}.")
        };
        let said = vec![
            Line {
                who: i,
                text: format!("I brought you {}, {you}. Something told me you'd not eaten.", article(&dish)),
            },
            Line {
                who: peer,
                text: thanks,
            },
        ];
        if let Some(e) = self.s.event_mut(gift) {
            e.said = said.clone();
        }
        for (x, y, gain) in [(i, peer, 2), (peer, i, 4)] {
            let a = self.edit(x);
            let bond = a.bonds.entry(y).or_default();
            bond.trust = (bond.trust + gain).min(40);
            bond.cause = gift;
            a.emotion = (a.emotion + 15).min(1000);
            self.s.stats.changes += 1;
        }
        self.remember(i, gift, format!("I took {other} {}.", article(&dish)));
        self.remember(peer, gift, format!("{name} brought me {} when I had not eaten.", article(&dish)));
        if let Some(t) = self
            .s
            .whispers
            .told
            .iter_mut()
            .find(|t| t.serial == w.serial)
        {
            t.said.extend(said);
        }
        Some(format!("{me} handed {you} {}.", article(&dish)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whisper to everyone who will listen, three times a day for some days,
    /// and print what came of each. A reading aid and the proof that a
    /// whispered thought ends in a real conversation.
    fn run(seed: u64, days: u64, show: bool) -> (usize, usize, usize) {
        let mut sim = Sim::new(seed, ISLAND);
        let mut made = 0;
        for day in 0..days {
            for hour in [10, 14, 18] {
                sim.advance(day * 1440 + hour * 60);
                let people = sim.s.data.people.len();
                let mut k = 0;
                for i in (0..people).skip((day as usize * 7 + hour as usize) % 5).step_by(5) {
                    let choices = sim.whisper_choices(i);
                    if choices.is_empty() {
                        continue;
                    }
                    let c = &choices[k % choices.len()];
                    k += 1;
                    if show {
                        println!("ASK {} -> {} | {}", sim.name(i), c.label, c.hint);
                    }
                    sim.whisper(i, c.nudge, c.peer).unwrap();
                    made += 1;
                    if made % 9 == 0 {
                        assert!(sim.audit().is_empty(), "{:?}", sim.audit());
                    }
                }
                if show {
                    let last = day + 1 == days && hour == 18;
                    sim.advance(day * 1440 + hour * 60 + if last { 50 } else { 239 });
                    for t in sim.whispers().iter().filter(|t| t.at == day * 1440 + hour * 60) {
                        println!("TOLD {:?} {} -> {} heeded {} open {}", t.nudge, sim.name(t.who), sim.name(t.peer), t.heeded, t.open);
                        for (at, step) in &t.steps {
                            println!("   {:02}:{:02} {step}", at % 1440 / 60, at % 60);
                        }
                        for line in &t.said {
                            println!("      {}: {}", first(&sim.name(line.who)), line.text);
                        }
                    }
                }
            }
        }
        if show {
            // The diaries of the last few who talked, as the player reads them.
            let last: Vec<(Id, Id)> = sim
                .whispers()
                .iter()
                .rev()
                .filter(|t| !t.said.is_empty())
                .take(3)
                .map(|t| (t.who, t.peer))
                .collect();
            for (who, peer) in last {
                for x in [who, peer] {
                    for line in crate::narrative::Follow::recent(&sim, x).lines() {
                        if !line.trim().is_empty() {
                            println!("DIARY {}: {line}", sim.name(x));
                        }
                    }
                }
            }
        }
        sim.advance(days * 1440 + 600);
        assert!(sim.audit().is_empty(), "{:?}", sim.audit());
        let talked = sim.s.whispers.talked as usize;
        let heeded = sim.s.whispers.heeded as usize;
        (made, heeded, talked)
    }

    #[test]
    #[ignore]
    fn whispered() {
        let (made, heeded, talked) = run(42, 4, true);
        println!("WHISPERS made {made} heeded {heeded} talked {talked}");
    }

    #[test]
    fn a_whispered_thought_ends_in_a_real_conversation() {
        let (made, heeded, talked) = run(7, 2, false);
        assert!(made >= 40, "only {made} whispers could be made");
        assert!(heeded * 2 > made, "{heeded} of {made} heeded");
        assert!(talked * 2 > heeded, "{talked} of {heeded} heeded whispers reached a talk");
    }
}
