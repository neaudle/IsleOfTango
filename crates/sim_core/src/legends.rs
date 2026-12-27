//! Things that earn a name.
//!
//! The island's things are individuals (`things.rs`). This is what people
//! come to say about one of them. Nothing here has any power: a thing only
//! happens to be there when something goes wrong or goes well, and somebody
//! who saw it lays that at the thing's door. Enough of that and it has a
//! name.
//!
//! Two kinds grow out of it. A resident's own thing that was on them for
//! three strokes of luck becomes their lucky one, in their own telling, and
//! they notice the day things go badly without it. And a thing lying about
//! that is blamed often enough stops being welcome: a wary person who
//! belongs to the room carries it off and leaves it somewhere public, "for
//! somebody braver"; someone who does not hold with any of it takes it home
//! to see what it does. Every move is an ordinary custody change
//! (`objects.rs`), so the thing really is where the story says.
//!
//! The island starts with one such thing already named: the Mug That Breaks
//! the World, an enamel mug at the Cafe. Nobody agrees why it is called
//! that ([`TALES`]). It is a mug.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

pub const MUG: &str = "world-mug";
pub const MUG_NAME: &str = "the Mug That Breaks the World";
/// Where it stands on the first morning.
const MUG_ROOM: &str = "reach-cafe";
/// Why it is called that, depending on whom you ask.
pub const TALES: [&str; 5] = [
    "It was on the relay desk the night the whole island's picture went out. Nobody has ever proved it wasn't the mug.",
    "Somebody set it down in the wrong place once and everything stopped. Everything. You had to be there.",
    "It came off the ferry in a crate nobody had ordered, the same week the pump house flooded. People drew conclusions.",
    "My grandmother said it was an ordinary mug until somebody named it, and it has been living up to the name since.",
    "It isn't called anything. It's a mug. People call it that because they like having something to blame.",
];

/// Strokes of luck with the same thing on them before someone calls it lucky.
const LUCKY_AT: usize = 3;
/// Things laid at a loose thing's door in one room before it is unwelcome there.
const ENOUGH: u8 = 2;
/// It is given this long to settle before anyone moves it again.
const SETTLE: Minute = 5 * 60;
/// Left lying this long in one place, someone who lives or works there has
/// had enough of looking at it.
const STALE: Minute = 3 * 1440;
/// Nobody carries it about for longer than this.
const CARRY: Minute = 10 * 60;
/// One blaming of a thing in this long: more is a chorus.
const APART: Minute = 150;
const KEPT: usize = 48;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub at: Minute,
    pub room: Id,
    /// Whom it happened to.
    pub who: Id,
    /// Who laid it at the thing's door.
    pub by: Id,
    pub ill: bool,
    /// What happened, in the words of the event itself.
    pub what: String,
    /// The event that happened and the `legend` event written about it
    /// (0 for a stroke of luck nobody has remarked on yet).
    pub cause: u64,
    pub event: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Errand {
    /// Getting it out of the house, to leave somewhere public.
    Rid,
    /// Taking it home to see what it does.
    Dare,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pass {
    pub at: Minute,
    pub who: Id,
    pub room: Id,
    pub errand: Errand,
    /// Picked up here, or set down here.
    pub took: bool,
    pub event: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Legend {
    pub thing: u32,
    /// What it is called, once it is called anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub named_at: Minute,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_by: Option<Id>,
    /// A thing people are wary of, rather than one somebody swears by.
    #[serde(default)]
    pub ill: bool,
    #[serde(default)]
    pub marks: VecDeque<Mark>,
    #[serde(default)]
    pub passes: VecDeque<Pass>,
    /// Since when it has been where it is, and what has been blamed on it there.
    #[serde(default)]
    pub here_since: Minute,
    #[serde(default)]
    pub here_marks: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub errand: Option<(Id, Errand, Id)>,
    /// How many times it has been blamed or thanked in all.
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    missed_day: u64,
}

impl Legend {
    fn new(thing: u32) -> Self {
        Self {
            thing,
            name: None,
            named_at: 0,
            named_by: None,
            ill: false,
            marks: VecDeque::new(),
            passes: VecDeque::new(),
            here_since: 0,
            here_marks: 0,
            errand: None,
            count: 0,
            missed_day: u64::MAX,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Legends {
    #[serde(default)]
    pub all: Vec<Legend>,
    #[serde(default)]
    seen: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mug: Option<u32>,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// The first clause of an event's own account, without its full stop.
fn clause(detail: &str) -> String {
    let end = detail
        .char_indices()
        .find(|&(at, c)| {
            (c == ':' || c == '.')
                && detail[at + c.len_utf8()..].chars().next().is_none_or(|n| n == ' ')
        })
        .map_or(detail.len(), |(at, _)| at);
    let mut out = detail[..end].trim().to_string();
    // "(sharp words)": an aside is not part of what happened.
    while let (Some(a), Some(b)) = (out.find(" ("), out.find(')')) {
        if b < a {
            break;
        }
        out.replace_range(a..=b, "");
    }
    out
}

/// "spectacles" are; a "field roll" is.
fn plural(item: &str) -> bool {
    item.ends_with('s') && !item.ends_with("ss")
}

/// What a legend is called when it is spoken of, capital and all.
fn title(name: &str) -> String {
    let mut c = name.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// Whether an event is a mishap or a stroke of luck, and whose.
fn sign(e: &Event) -> Option<(bool, Id)> {
    let a = e.actor;
    Some(match (e.system.as_str(), e.kind.as_str()) {
        ("kitchen", "pot caught" | "pot salty" | "bot spilled a bowl") => (true, a),
        ("fishing", "lost a fish") => (true, a),
        ("dice cups", "caught bluffing" | "called wrong") => (true, a),
        ("field football", "knock") => (true, e.peer.unwrap_or(a)),
        ("power", "outage") => (true, a),
        ("household", "trip") => (true, a),
        ("meetup", "stood up" | "waited in vain") => (true, a),
        ("social", "quarrel") => (true, a),
        ("lost", "left behind") => (true, a),
        ("chore", "abandoned") => (true, a),
        ("items", "scorched meal") => (true, a),
        ("romance", "declined") => (true, a),
        ("fishing", "landed a big one") => (false, a),
        ("dice cups" | "noughts and crosses", "won") => (false, a),
        ("kitchen", "pot fine") => (false, a),
        ("kitchen", "praised the pot") => (false, e.peer.unwrap_or(a)),
        ("social", "amends" | "friends") => (false, a),
        ("field football", "goal") if !e.detail.contains("own net") => (false, a),
        ("romance", "mutual interest") => (false, a),
        _ => return None,
    })
}

impl Sim {
    pub fn legends(&self) -> &[Legend] {
        &self.s.legends.all
    }

    pub fn legend(&self, thing: u32) -> Option<&Legend> {
        self.s.legends.all.iter().find(|l| l.thing == thing)
    }

    /// The mug's serial.
    pub fn world_mug(&self) -> Option<u32> {
        self.s.legends.mug
    }

    /// How readily a resident lays things at a mug's door, 0 to 99.
    pub fn wary(&self, i: Id) -> u64 {
        draw(self.s.seed, i, 91_000) % 100
    }

    fn believes(&self, i: Id) -> bool {
        self.minds(i) && self.wary(i) >= 50
    }

    fn scoffs(&self, i: Id) -> bool {
        self.minds(i) && self.wary(i) < 18
    }

    /// Someone who could have a view on a mug.
    fn minds(&self, i: Id) -> bool {
        self.s.data.people.get(i).is_some_and(|p| p.machine.is_none() && p.age >= 10 && p.is_active())
    }

    /// The room a thing is in, wherever in it: lying, in a cupboard or in someone's hands.
    pub fn legend_room(&self, thing: u32) -> Option<Id> {
        match self.thing(thing)?.place {
            Place::Room(room) => Some(room),
            Place::Carried(i) | Place::Worn(i) => Some(self.get(i).room),
            Place::Stored(c) => self.s.data.containers[c].room,
        }
    }

    /// Why the mug is called what it is, as this resident tells it.
    pub fn mug_tale(&self, i: Id) -> &'static str {
        if self.scoffs(i) {
            return TALES[4];
        }
        TALES[(draw(self.s.seed, i, 91_100) % 4) as usize]
    }

    pub(super) fn seed_legends(&mut self) {
        if self.s.legends.mug.is_some() {
            return;
        }
        let d = &self.s.data;
        let (Some(item), Some(room)) = (d.item_id(MUG), d.rooms.iter().position(|r| r.key == MUG_ROOM)) else {
            return;
        };
        let serial = self.spawn_object(item, Owner::Nobody, Place::Room(room));
        let mut mug = Legend::new(serial);
        mug.name = Some(MUG_NAME.into());
        mug.ill = true;
        mug.here_since = self.s.clock.now;
        // Its name has been at the Cafe longer than it has.
        mug.here_marks = ENOUGH;
        self.s.legends.mug = Some(serial);
        self.s.legends.all.push(mug);
        self.sync_things();
    }

    fn legend_mut(&mut self, thing: u32) -> &mut Legend {
        let all = &mut self.s.legends.all;
        let at = match all.iter().position(|l| l.thing == thing) {
            Some(at) => at,
            None => {
                all.push(Legend::new(thing));
                all.len() - 1
            }
        };
        &mut all[at]
    }

    fn legend_name(&self, thing: u32) -> String {
        self.legend(thing)
            .and_then(|l| l.name.clone())
            .unwrap_or_else(|| self.things.name(thing))
    }

    /// The short name people use across a table.
    fn legend_short(&self, thing: u32) -> String {
        if Some(thing) == self.s.legends.mug {
            return "the Mug".into();
        }
        self.legend_name(thing)
    }

    fn say_legend(&mut self, event: u64, said: Vec<Line>) {
        if let Some(ev) = self.s.event_mut(event) {
            ev.said = said;
        }
    }

    pub(super) fn update_legends(&mut self) {
        let last = self.s.stats.events;
        if last <= self.s.legends.seen {
            return;
        }
        let new = (last - self.s.legends.seen) as usize;
        let len = self.s.events.len();
        let fresh: Vec<Event> = self
            .s
            .events
            .iter()
            .skip(len.saturating_sub(new))
            .filter(|e| sign(e).is_some())
            .cloned()
            .collect();
        for e in &fresh {
            let (ill, who) = sign(e).unwrap();
            if ill {
                self.blame(e, who);
                self.missed_charm(e, who);
            } else {
                self.charm(e, who);
            }
        }
        // What is written here is not read back.
        self.s.legends.seen = self.s.stats.events;
    }

    /// A mishap in a room where a wary thing is: someone says so.
    fn blame(&mut self, e: &Event, who: Id) {
        let now = self.s.clock.now;
        let things: Vec<u32> = self
            .s
            .legends
            .all
            .iter()
            .filter(|l| l.ill && l.name.is_some() && l.marks.back().is_none_or(|m| m.at + APART <= now))
            .map(|l| l.thing)
            .collect();
        for thing in things {
            if self.legend_room(thing) != Some(e.room) {
                continue;
            }
            let Some(place) = self.thing(thing).map(|r| r.place) else { continue };
            // The wariest person there says it. Nobody wary, nobody says it.
            let Some(by) = self
                .occupants(e.room)
                .iter()
                .copied()
                .chain([who])
                .filter(|&i| self.believes(i) && self.get(i).room == e.room)
                .max_by_key(|&i| (self.wary(i), std::cmp::Reverse(i)))
            else {
                continue;
            };
            let what = clause(&e.detail);
            let short = self.legend_short(thing);
            let room = self.s.data.rooms[e.room].spoken();
            let whose = match place {
                Place::Carried(k) => format!("in {}'s hands", self.name(k)),
                Place::Stored(_) => "in the cupboard".to_string(),
                _ => "on the table".to_string(),
            };
            let total = self.legend(thing).map_or(0, |l| l.count) + 1;
            let detail = format!(
                "{} put it down to {}, which was {whose} at {room} when it happened: {what}.",
                self.name(by),
                self.legend_name(thing)
            );
            let event = self.log(by, "legend", "blamed", Some(who).filter(|&j| j != by), detail, Payload::Legend { thing }, vec![e.id]);
            let roll = |salt: u64, n: usize| (draw(self.s.seed, by, 91_200 + salt + e.id) % n as u64) as usize;
            let mine = match (by == who, roll(1, 4)) {
                (true, 0) => format!("I am not saying it was {short}. I'm saying look where {short} is."),
                (true, 1) => format!("Who put {short} out? Somebody put {short} out."),
                (true, _) => "That's what I get for sitting down next to it.".to_string(),
                (false, 0) => format!("And {short} right there the whole time. I'm only saying."),
                (false, 1) => format!("That's {} now. I've been counting.", NUMBER.get(total as usize).copied().unwrap_or("more than I can count")),
                (false, 2) => format!("Nobody look at {short}. Don't look at it."),
                (false, _) => format!("It's {short}. It is always {short}."),
            };
            let mut said = vec![Line { who: by, text: mine }];
            // Someone there who does not hold with it answers; failing that, whoever it happened to.
            let answer = self
                .occupants(e.room)
                .iter()
                .copied()
                .filter(|&j| j != by && self.scoffs(j))
                .min()
                .or(Some(who).filter(|&j| j != by && self.minds(j) && self.get(j).room == e.room));
            if let Some(j) = answer {
                let me = first(&self.s.data.people[by].name).to_string();
                let reply = if self.scoffs(j) {
                    [
                        format!("It's a mug, {me}."),
                        format!("Then you move it, {me}."),
                        "I'll drink my tea out of it tomorrow and we'll see who's standing.".to_string(),
                    ][roll(2, 3)]
                    .clone()
                } else if j == who {
                    [
                        "I did that myself. I didn't need help.".to_string(),
                        format!("Don't, {me}. I'd nearly stopped thinking about it."),
                        "...It was nearer me than you.".to_string(),
                    ][roll(2, 3)]
                    .clone()
                } else {
                    "Don't.".to_string()
                };
                said.push(Line { who: j, text: reply });
            }
            self.say_legend(event, said);
            let l = self.legend_mut(thing);
            l.count += 1;
            l.here_marks = l.here_marks.saturating_add(1);
            l.marks.push_back(Mark { at: now, room: e.room, who, by, ill: true, what, cause: e.id, event });
            while l.marks.len() > KEPT {
                l.marks.pop_front();
            }
        }
    }

    /// A stroke of luck for someone with a thing of their own on them.
    fn charm(&mut self, e: &Event, who: Id) {
        if !self.minds(who) {
            return;
        }
        let now = self.s.clock.now;
        // Their own, in the hand or the pocket; never the coat on their back.
        let Some(thing) = self.carried_things(who).into_iter().find(|&t| {
            self.thing(t).is_some_and(|r| r.owner == Owner::Person(who) && r.loan.is_none())
                && self.legend(t).is_none_or(|l| !l.ill)
        }) else {
            return;
        };
        let what = clause(&e.detail);
        let l = self.legend_mut(thing);
        if l.marks.back().is_some_and(|m| m.at + APART > now) {
            return;
        }
        l.count += 1;
        l.marks.push_back(Mark { at: now, room: e.room, who, by: who, ill: false, what, cause: e.id, event: 0 });
        while l.marks.len() > KEPT {
            l.marks.pop_front();
        }
        let lucky = l.marks.iter().filter(|m| !m.ill && m.who == who).count();
        if l.name.is_some() || lucky < LUCKY_AT || self.wary(who) < 30 {
            return;
        }
        // The third time, they say it out loud.
        let item = self.things.name(thing);
        let me = first(&self.s.data.people[who].name).to_string();
        let name = format!("{me}'s lucky {}", item.to_lowercase());
        let cited: Vec<u64> = self.legend(thing).unwrap().marks.iter().filter(|m| !m.ill).map(|m| m.cause).collect();
        let detail = format!(
            "{} had the {} on them for the {} good thing running, and has started calling {} lucky.",
            self.name(who),
            item.to_lowercase(),
            ordinal(lucky),
            if plural(&item) { "them" } else { "it" }
        );
        let cause = self.get(who).cause;
        let event = self.log(who, "legend", "named", e.peer.filter(|&j| j != who), detail, Payload::Legend { thing }, cited);
        self.edit(who).cause = cause;
        let roll = |salt: u64, n: usize| (draw(self.s.seed, who, 91_300 + salt + e.id) % n as u64) as usize;
        let short = item.to_lowercase();
        let mut said = vec![Line {
            who,
            text: [
                format!("That's three with the {short} on me. {} staying on me.", if plural(&short) { "They're" } else { "It's" }),
                format!("Nobody touch the {short}. I mean it. Three in a row."),
                format!("I'm not saying it's the {short}. I'm saying I'm not putting {} down.", if plural(&short) { "them" } else { "it" }),
            ][roll(1, 3)]
            .clone(),
        }];
        if let Some(j) = e.peer.filter(|&j| j != who && self.minds(j) && self.get(j).room == self.get(who).room) {
            said.push(Line {
                who: j,
                text: if self.scoffs(j) {
                    format!("It's {}{short}, {me}.", if plural(&short) { "" } else { "a " })
                } else {
                    ["Then don't lend it to me.", "Can I hold it? Just for a minute.", "I'd wash it less, if I were you."][roll(2, 3)].to_string()
                },
            });
        }
        self.say_legend(event, said);
        let l = self.legend_mut(thing);
        l.name = Some(name);
        l.named_at = now;
        l.named_by = Some(who);
        if let Some(m) = l.marks.back_mut() {
            m.event = event;
        }
    }

    /// Something went wrong for someone whose lucky thing was not on them.
    fn missed_charm(&mut self, e: &Event, who: Id) {
        let now = self.s.clock.now;
        let day = now / 1440;
        let Some(thing) = self
            .s
            .legends
            .all
            .iter()
            .find(|l| !l.ill && l.named_by == Some(who) && l.missed_day != day && l.named_at + 60 < now)
            .map(|l| l.thing)
        else {
            return;
        };
        if self.thing(thing).is_none_or(|r| r.place == Place::Carried(who)) {
            return;
        }
        let what = clause(&e.detail);
        let name = self.legend_name(thing);
        let short = self.things.name(thing).to_lowercase();
        let detail = format!("{what}, and {} did not have the {short} on them. They noticed.", self.name(who));
        let cause = self.get(who).cause;
        let event = self.log(who, "legend", "without it", None, detail, Payload::Legend { thing }, vec![e.id]);
        self.edit(who).cause = cause;
        self.say_legend(
            event,
            vec![Line { who, text: format!("And where is {name}? Not on me. There you are, then.").replace(&format!("{}'s", first(&self.s.data.people[who].name)), "my") }],
        );
        let room = e.room;
        let l = self.legend_mut(thing);
        l.missed_day = day;
        l.marks.push_back(Mark { at: now, room, who, by: who, ill: true, what, cause: e.id, event });
    }

    /// Whether a room is this resident's own: where they live or work.
    fn belongs(&self, i: Id, room: Id) -> bool {
        let d = &self.s.data;
        let p = &d.people[i];
        room == p.job || d.household_room(room) == d.household_room(p.home)
    }

    /// A resident has just arrived somewhere: a wary thing lying there may
    /// be carried off, and one being carried may be set down.
    pub(super) fn legend_here(&mut self, i: Id) {
        if self.s.legends.all.iter().all(|l| !l.ill) || !self.minds(i) {
            return;
        }
        let now = self.s.clock.now;
        let room = self.get(i).room;
        let things: Vec<u32> = self.s.legends.all.iter().filter(|l| l.ill && l.name.is_some()).map(|l| l.thing).collect();
        for thing in things {
            let Some(r) = self.thing(thing) else { continue };
            // Nearly every arrival has nothing to do with it.
            if r.place != Place::Carried(i) && r.place != Place::Room(room) {
                continue;
            }
            let l = self.legend(thing).unwrap().clone();
            let short = self.legend_short(thing);
            let name = self.legend_name(thing);
            let spoken = self.s.data.rooms[room].spoken();
            let me = self.name(i);
            match r.place {
                Place::Carried(k) if k == i => {
                    let Some((_, errand, from)) = l.errand.filter(|e| e.0 == i) else {
                        // In their hands some other way (a find, a gift): leave it be.
                        continue;
                    };
                    let home = self.s.data.household_room(room) == self.s.data.household_room(self.s.data.people[i].home);
                    let public = !self.s.data.rooms[room].private && !self.s.data.rooms[room].outdoor;
                    let tired = l.here_since + CARRY <= now;
                    let here = match errand {
                        Errand::Dare => home || (tired && public),
                        Errand::Rid => (public && room != from) || (tired && public),
                    };
                    if !here || !self.set_down(i, thing) {
                        continue;
                    }
                    let detail = match errand {
                        Errand::Dare => format!("{me} stood {name} on the table at {spoken}, to see what it would do."),
                        Errand::Rid => format!("{me} left {name} on a table at {spoken}, for somebody braver."),
                    };
                    let event = self.log(i, "legend", "left", None, detail, Payload::Legend { thing }, l.passes.back().map(|p| p.event).into_iter().collect());
                    let line = match errand {
                        Errand::Dare => ["There. Do your worst.".to_string(), "It can watch me eat my supper.".to_string()],
                        Errand::Rid => ["I'm just going to leave this here.".to_string(), format!("Not mine. Never was. Somebody else can have {short}.")],
                    }[(draw(self.s.seed, i, 91_400 + now) % 2) as usize]
                        .clone();
                    self.say_legend(event, vec![Line { who: i, text: line }]);
                    let l = self.legend_mut(thing);
                    l.errand = None;
                    l.here_since = now;
                    l.here_marks = 0;
                    l.passes.push_back(Pass { at: now, who: i, room, errand, took: false, event });
                }
                Place::Room(at) if at == room => {
                    if l.here_since + SETTLE > now {
                        continue;
                    }
                    let stale = l.here_since + STALE <= now;
                    let errand = if self.scoffs(i) && !self.belongs(i, room) && l.here_marks >= ENOUGH {
                        Errand::Dare
                    } else if self.believes(i) && self.belongs(i, room) && (l.here_marks >= ENOUGH || stale) {
                        Errand::Rid
                    } else {
                        continue;
                    };
                    if !self.can_hold(i, thing) || !self.pick_up(i, thing) {
                        continue;
                    }
                    let n = l.here_marks as usize;
                    let blamed = match n {
                        0 => "nothing had gone wrong around it there, but it had been looked at long enough".to_string(),
                        1 => "one thing had been put down to it there".to_string(),
                        n => format!("{} things had been put down to it there", NUMBER.get(n).copied().unwrap_or("a great many")),
                    };
                    let detail = match errand {
                        Errand::Dare => format!("{me} took {name} from {spoken}: {blamed}, and {me} does not hold with any of it."),
                        Errand::Rid => format!("{me} carried {name} out of {spoken}: {blamed}."),
                    };
                    let cited: Vec<u64> = l.marks.iter().rev().take(n).map(|m| m.event).collect();
                    let event = self.log(i, "legend", "taken", None, detail, Payload::Legend { thing }, cited);
                    let roll = (draw(self.s.seed, i, 91_500 + now) % 3) as usize;
                    let mut said = vec![Line {
                        who: i,
                        text: match errand {
                            Errand::Dare => ["Give it here. I'll have my tea out of it.", "I'll take it. It's a mug. Watch.", "Somebody has to. It may as well be somebody sensible."][roll].to_string(),
                            Errand::Rid => ["Right. That's enough of that.", "I'm not having it in here another night.", "Out. Not thrown out. Just out."][roll].to_string(),
                        },
                    }];
                    if let Some(j) = self.occupants(room).iter().copied().find(|&j| j != i && self.minds(j)) {
                        let you = first(&self.s.data.people[i].name).to_string();
                        said.push(Line {
                            who: j,
                            text: if self.believes(j) {
                                [format!("Rather you than me, {you}."), "Hold it away from the stove.".to_string(), "Don't tell me where you leave it.".to_string()][roll].clone()
                            } else {
                                [format!("Mind how you go, {you}."), "It's only a mug. Still. Mind how you go.".to_string(), "Bring it back if it's any good.".to_string()][roll].clone()
                            },
                        });
                    }
                    self.say_legend(event, said);
                    let l = self.legend_mut(thing);
                    l.errand = Some((i, errand, room));
                    l.here_since = now;
                    l.passes.push_back(Pass { at: now, who: i, room, errand, took: true, event });
                    while l.passes.len() > KEPT {
                        l.passes.pop_front();
                    }
                }
                _ => {}
            }
        }
    }

    /// Something the two could say about a storied thing just now: `i`
    /// asks, `j` answers. `None` when `j` has nothing to do with one.
    pub(crate) fn legend_talk(&self, i: Id, j: Id, now: Minute, roll: u64) -> Option<(String, String)> {
        if !self.minds(i) || !self.minds(j) {
            return None;
        }
        let d = &self.s.data;
        let you = first(&d.people[j].name);
        let me = first(&d.people[i].name);
        for l in &self.s.legends.all {
            let Some(name) = &l.name else { continue };
            let Some(r) = self.thing(l.thing) else { continue };
            if !l.ill {
                // Somebody's lucky thing, lately named.
                if l.named_by == Some(j) && l.named_at + 3 * 1440 > now && l.named_at < now {
                    let short = self.things.name(l.thing).to_lowercase();
                    return Some((
                        [
                            format!("{} the lucky {short}, {you}?", if plural(&short) { "Are those" } else { "Is that" }),
                            format!("I hear the {short} {} lucky now.", if plural(&short) { "are" } else { "is" }),
                        ][(roll % 2) as usize]
                            .clone(),
                        ["Yes, and no, you can't have a go.", "Three in a row. I don't make the rules.", "Laugh if you like. I'm keeping to what works."][(roll / 2 % 3) as usize].to_string(),
                    ));
                }
                continue;
            }
            let short = self.legend_short(l.thing);
            let at_home = matches!(r.place, Place::Room(room) if d.household_room(room) == d.household_room(d.people[j].home));
            if r.place == Place::Carried(j) || at_home {
                let ask = [format!("Is it true you've got {short} at yours, {you}?"), format!("{you}. Tell me that isn't {short}.")][(roll % 2) as usize].clone();
                let reply = if self.scoffs(j) {
                    ["On the table. Nothing has happened. I'm almost disappointed.", "It's a mug. It holds tea. I've checked.", "I have, and I'm still here, as you see."][(roll / 2 % 3) as usize].to_string()
                } else if self.believes(j) {
                    [format!("Don't, {me}. I didn't bring it in and I'm not touching it."), "Not for long, if I have any say.".to_string()][(roll / 2 % 2) as usize].clone()
                } else {
                    "It's there. I try not to look at it.".to_string()
                };
                return Some((ask, reply));
            }
            if let Some(m) = l.marks.iter().rev().find(|m| m.ill && m.at + 2 * 1440 > now && (m.who == j || m.by == j)) {
                let _ = name;
                return Some(if m.by == j && m.who != j {
                    (
                        format!("I heard you blamed {short} again, {you}."),
                        ["I didn't blame it. I mentioned it.", "You weren't there. You didn't see where it was sitting."][(roll % 2) as usize].to_string(),
                    )
                } else {
                    (
                        format!("I heard {short} was in the room, {you}."),
                        ["It was. I'm not saying it was the mug. I'm saying it was there.", "Don't. I've only just stopped thinking about it.", "It was. I did it myself, mind. But it was."][(roll % 3) as usize].to_string(),
                    )
                });
            }
            // Otherwise, now and then, the old question, to anyone who was near it lately.
            if Some(l.thing) == self.s.legends.mug && roll % 5 == 0 && self.legend_room(l.thing) == Some(self.get(j).room) {
                return Some(("Why do they call it that, anyway?".to_string(), self.mug_tale(j).to_string()));
            }
        }
        None
    }

    /// The day's account of each storied thing, for the Chronicle.
    pub fn legend_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        let mut out = vec![];
        for l in &self.s.legends.all {
            let Some(name) = &l.name else { continue };
            let short = self.legend_short(l.thing);
            let mut days: BTreeMap<u64, (Vec<&Mark>, Vec<&Pass>)> = BTreeMap::new();
            for m in l.marks.iter().filter(|m| m.event > 0) {
                days.entry(m.at / 1440).or_default().0.push(m);
            }
            for p in &l.passes {
                days.entry(p.at / 1440).or_default().1.push(p);
            }
            for (day, (marks, passes)) in days {
                let mut story = String::new();
                let mut cited = vec![];
                let mut people = vec![];
                let mut rooms = vec![];
                let add = |who: Id, room: Id, people: &mut Vec<Id>, rooms: &mut Vec<Id>| {
                    if !people.contains(&who) {
                        people.push(who);
                    }
                    if !rooms.contains(&room) {
                        rooms.push(room);
                    }
                };
                let headline;
                if l.ill {
                    // In the order it happened.
                    let mut beats: Vec<(Minute, String, u64)> = vec![];
                    for m in &marks {
                        add(m.by, m.room, &mut people, &mut rooms);
                        add(m.who, m.room, &mut people, &mut rooms);
                        let whose = if m.by == m.who { format!("{} put it down to", d.people[m.by].name) } else { format!("{} said it was", d.people[m.by].name) };
                        beats.push((m.at, format!("{}. {whose} {short}, which was in the room.", m.what), m.event));
                        cited.push(m.cause);
                    }
                    for p in &passes {
                        add(p.who, p.room, &mut people, &mut rooms);
                        let who = &d.people[p.who].name;
                        let room = d.rooms[p.room].spoken();
                        beats.push((
                            p.at,
                            match (p.took, p.errand) {
                                (true, Errand::Dare) => format!("{who} took it from {room} to see what it would do."),
                                (true, Errand::Rid) => format!("{who} had had enough and carried it out of {room}."),
                                (false, Errand::Dare) => format!("It is on the table at {room} now."),
                                (false, Errand::Rid) => format!("{who} left it on a table at {room}, for somebody braver."),
                            },
                            p.event,
                        ));
                    }
                    beats.sort_by_key(|b| b.0);
                    for (_, text, event) in &beats {
                        if !story.is_empty() {
                            story.push(' ');
                        }
                        story.push_str(text);
                        cited.push(*event);
                    }
                    let so_far = l.marks.iter().filter(|m| m.ill && m.at / 1440 <= day).count();
                    if so_far > marks.len() && !marks.is_empty() {
                        write!(story, " That makes {} things laid at its door.", NUMBER.get(so_far).copied().unwrap_or("more than a dozen")).unwrap();
                    }
                    if Some(l.thing) == self.s.legends.mug {
                        story.push_str(" It is a mug.");
                    }
                    let took = passes.iter().rev().find(|p| p.took);
                    headline = match (took, marks.last()) {
                        (Some(p), _) if p.errand == Errand::Dare => format!("{} took {short} home to see what it would do", first(&d.people[p.who].name)),
                        (Some(p), _) => format!("{} wanted {short} out of {}", first(&d.people[p.who].name), d.rooms[p.room].spoken()),
                        (None, Some(m)) if m.by == m.who => format!("{} blames {short}", first(&d.people[m.who].name)),
                        (None, Some(m)) => format!("{} says {short} did for {}", first(&d.people[m.by].name), first(&d.people[m.who].name)),
                        (None, None) => match passes.last() {
                            Some(p) => format!("{} is at {} now", title(&short), d.rooms[p.room].spoken()),
                            None => continue,
                        },
                    };
                } else {
                    let who = l.named_by.unwrap_or(0);
                    let me = first(&d.people[who].name);
                    let item = self.things.name(l.thing).to_lowercase();
                    if day == l.named_at / 1440 {
                        let good: Vec<&Mark> = l.marks.iter().filter(|m| !m.ill && m.at <= l.named_at).collect();
                        for m in &good {
                            add(m.who, m.room, &mut people, &mut rooms);
                            write!(story, "Day {}: {}. ", m.at / 1440 + 1, m.what).unwrap();
                            cited.push(m.cause);
                        }
                        let (was, it, a) = if plural(&item) { ("were", "them", "") } else { ("was", "it", "a ") };
                        write!(story, "The {item} {was} on {me} each time, and {me} has started calling {it} lucky.").unwrap();
                        headline = format!("{me} has {a}lucky {item} now");
                    } else {
                        let Some(m) = marks.iter().find(|m| m.ill) else { continue };
                        add(m.who, m.room, &mut people, &mut rooms);
                        write!(story, "{}. The lucky {item} {} not on {me} at the time, and {me} noticed.", m.what, if plural(&item) { "were" } else { "was" }).unwrap();
                        cited.push(m.cause);
                        headline = format!("{me} went without the lucky {item}");
                    }
                    cited.extend(marks.iter().map(|m| m.event));
                }
                if !needle.is_empty()
                    && !story.to_lowercase().contains(needle)
                    && !headline.to_lowercase().contains(needle)
                    && !name.to_lowercase().contains(needle)
                {
                    continue;
                }
                cited.sort_unstable();
                cited.dedup();
                let last = cited.last().copied().unwrap_or(0);
                let opening = marks.iter().map(|m| m.event).chain(passes.iter().map(|p| p.event)).min().unwrap_or(last);
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                out.push(Told {
                    opening,
                    last,
                    day,
                    category: "Legends",
                    headline,
                    story: crate::stories::brief(&story, &names),
                    cited,
                    people,
                    rooms,
                });
            }
        }
        out
    }
}

const NUMBER: [&str; 13] = [
    "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
];

fn ordinal(n: usize) -> String {
    match n {
        1 => "first".into(),
        2 => "second".into(),
        3 => "third".into(),
        4 => "fourth".into(),
        5 => "fifth".into(),
        n => format!("{n}th"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mug is one real thing; what is said of it stands on what happened
    /// in the room it was in, and it only moves in somebody's hands.
    #[test]
    fn the_mug_gets_the_blame_and_gets_about() {
        let mut sim = Sim::new(42, ISLAND);
        let mug = sim.world_mug().expect("a mug");
        let cafe = sim.legend_room(mug).unwrap();
        assert_eq!(sim.s.data.rooms[cafe].key, MUG_ROOM);
        assert_eq!(sim.legend(mug).unwrap().name.as_deref(), Some(MUG_NAME));
        // Which day it first happens moves with everything else the island
        // does, so look for the day rather than name it.
        for day in 10..=30 {
            sim.advance(day * 1440);
            let l = sim.legend(mug).unwrap();
            if !l.marks.is_empty() && l.passes.len() >= 2 {
                break;
            }
        }
        let l = sim.legend(mug).unwrap().clone();
        assert!(!l.marks.is_empty(), "nothing was ever blamed on the mug");
        assert!(l.passes.len() >= 2, "the mug never left the Cafe");
        for m in &l.marks {
            assert!(m.ill && m.cause < m.event && sim.believes(m.by));
        }
        // Taken and left alternate, and each leaving is by whoever took it.
        for pair in l.passes.iter().collect::<Vec<_>>().chunks(2) {
            assert!(pair[0].took);
            if let Some(left) = pair.get(1) {
                assert!(!left.took && left.who == pair[0].who && left.errand == pair[0].errand);
            }
        }
        assert!(sim.thing(mug).is_some());
        let told = sim.legend_told("");
        assert!(told.iter().any(|t| t.headline.contains("the Mug")), "{told:?}");
        assert!(told.iter().all(|t| t.category == "Legends" && !t.cited.is_empty() && !t.people.is_empty()));
    }

    /// A reading aid: where the mug stands each day, in island metres, for a capture.
    #[test]
    #[ignore = "reading aid, 20 s"]
    fn whereabouts() {
        let mut sim = Sim::new(42, ISLAND);
        let mug = sim.world_mug().unwrap();
        for step in 0..(5 * 24) {
            sim.advance(step * 60 + 20);
            let r = sim.thing(mug).unwrap();
            let room = sim.legend_room(mug).unwrap();
            let home = sim.s.data.household_room(room);
            let at = &sim.s.data.rooms[home];
            println!(
                "minute {} {:?} {} x {:.1} y {:.1} z {:.1} {}x{} yaw {:.2}",
                step * 60 + 20, r.place, at.name, at.x, at.y, at.z, at.width, at.depth, sim.s.data.yaw(home)
            );
        }
    }

    /// A reading aid: `cargo test --release -p sim_core legends::tests::roll_call -- --ignored --nocapture`.
    #[test]
    #[ignore = "reading aid, 60 s: what the island says about its things after a fortnight"]
    fn roll_call() {
        let mut sim = Sim::new(42, ISLAND);
        sim.advance(14 * 1440);
        for l in sim.legends() {
            if l.name.is_none() && l.marks.len() < 2 {
                continue;
            }
            println!("== {} (#{}) count {} at {:?}", sim.legend_name(l.thing), l.thing, l.count, sim.thing(l.thing).map(|r| sim.place_name(r.place)));
            for m in &l.marks {
                println!("  day {} {:02}:{:02} {} {} [{}]", m.at / 1440 + 1, m.at % 1440 / 60, m.at % 60, if m.ill { "ILL " } else { "luck" }, m.what, sim.name(m.by));
            }
            for p in &l.passes {
                println!("  day {} {:02}:{:02} {} {:?} {} at {}", p.at / 1440 + 1, p.at % 1440 / 60, p.at % 60, if p.took { "took" } else { "left" }, p.errand, sim.name(p.who), sim.s.data.rooms[p.room].name);
            }
        }
        for t in sim.legend_told("") {
            println!("\nDay {} · {}\n  {}", t.day + 1, t.headline, t.story);
        }
        for e in sim.s.events.iter().filter(|e| e.system == "legend") {
            println!("{} / {}: {}", e.kind, e.detail, e.said.iter().map(|l| format!("“{}”", l.text)).collect::<Vec<_>>().join(" "));
        }
    }
}
