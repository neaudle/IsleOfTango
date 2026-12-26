//! Small things people want, and the day the island gives them one.
//!
//! A wish is not an ambition. "Own a trawler" stays on the resident card
//! for years; "land a fish too big for the pan" can come true on a Tuesday.
//! Nobody here is handed a wish the island cannot grant: each kind is tied
//! to something that really happens (a catch, a game won, a pot praised, a
//! quarrel made up, a night out on the hill) and is granted by the event
//! itself, never by a timer.
//!
//! Wishes come from a life. Someone who already holds a rod wants the big
//! fish; someone who holds a grudge wants it mended. And a setback makes
//! one: lose a fish, lose at the game table to a friend, scorch a pot, fall
//! out with someone, and that can become the thing they are after. Every
//! outing, table or pot since is counted, so when it comes true the island
//! can say how long it took, and the observer who took the rod or the cup
//! for them had a hand in it.
use super::*;
use crate::dialogue::Line;
use crate::pursuits::Pursuit;
use crate::stories::Told;

/// Days nobody wants anything new after getting what they wanted.
const REST: Minute = 2 * 1440;
/// A wish never once acted on in this long is quietly let go.
const IDLE: Minute = 8 * 1440;
/// How many granted wishes the island remembers.
const KEPT: usize = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Want {
    BigFish,
    Cups,
    Board,
    Range,
    Praise,
    Goal,
    MakeUp,
    Convert,
    Friend,
    Gift,
    NightOut,
    Seals,
    Harvest,
    Learn,
}

impl Want {
    /// What the observer can take a hand in to help it along.
    pub fn pursuit(self) -> Option<Pursuit> {
        Some(match self {
            Want::BigFish => Pursuit::Fishing,
            Want::Cups => Pursuit::Cups,
            Want::Board => Pursuit::BoardGame,
            Want::Range => Pursuit::Range,
            Want::Praise => Pursuit::Cooking,
            Want::Goal => Pursuit::FieldGame,
            _ => return None,
        })
    }

    /// One try, counted: "outing", "table".
    fn attempt(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Want::BigFish => ("outing", "outings"),
            Want::Cups => ("night at the cups", "nights at the cups"),
            Want::Board => ("game", "games"),
            Want::Range => ("round", "rounds"),
            Want::Praise => ("pot", "pots"),
            Want::Goal => ("match", "matches"),
            Want::MakeUp => ("talk", "talks"),
            Want::Convert => ("try", "tries"),
            Want::NightOut => ("plan", "plans"),
            Want::Harvest => ("sowing", "sowings"),
            _ => return None,
        })
    }
}

/// What one resident is after now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wish {
    pub want: Want,
    /// The other person in it: the rival, or whoever it is to be mended with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Id>,
    pub since: Minute,
    /// Times they have gone at it since.
    #[serde(default)]
    pub tries: u16,
    #[serde(default)]
    pub tried_at: Minute,
    /// What set them wanting it, when something did, in the island's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<(Minute, String)>,
    /// The observer has taken the rod, the cup, the bow or the spoon for
    /// them at some point while they wanted it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub helped: bool,
}

/// A wish that came true, kept past the event ring.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Granted {
    pub who: Id,
    pub wish: Wish,
    pub at: Minute,
    pub room: Id,
    /// The event that granted it and the `wish/came true` written for it.
    pub by: u64,
    pub event: u64,
    /// The granting event in its own words.
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer: Option<Id>,
    /// The observer was lending a steady hand that day.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub helped: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Wishes {
    /// By resident. `None` between wishes and for those who have none.
    #[serde(default)]
    now: Vec<Option<Wish>>,
    /// Until when each is content with what they got.
    #[serde(default)]
    rest: Vec<Minute>,
    /// What each has taken part in, one bit a `Want`: a wish is only drawn
    /// from what a life has in it.
    #[serde(default)]
    done: Vec<u16>,
    /// How many wishes each has held, so the next draw differs.
    #[serde(default)]
    count: Vec<u16>,
    #[serde(default)]
    pub granted: VecDeque<Granted>,
    /// The last event read.
    #[serde(default)]
    seen: u64,
    #[serde(default)]
    day: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Try,
    Setback,
    Done,
}

struct Deed {
    who: Id,
    want: Want,
    with: Option<Id>,
    step: Step,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

const NUMBER: [&str; 13] = [
    "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
];

fn counted(n: u16, (one, many): (&str, &str)) -> String {
    match n {
        1 => format!("one {one}"),
        n if (n as usize) < NUMBER.len() => format!("{} {many}", NUMBER[n as usize]),
        n => format!("{n} {many}"),
    }
}

/// The words of a wish, to follow "wants to".
pub fn words(d: &Content, i: Id, w: &Wish) -> String {
    {
        let other = w.with.map_or("someone", |j| first(&d.people[j].name));
        match w.want {
            Want::BigFish => "land a fish too big for the pan".into(),
            Want::Cups => "win a night of dice cups, just once".into(),
            Want::Board => format!("beat {other} at noughts and crosses, just once"),
            Want::Range => match w.with {
                Some(_) => format!("beat {other} at the target range"),
                None => "win a round at the target range".into(),
            },
            Want::Praise => "cook a pot somebody praises out loud".into(),
            Want::Goal => "score in a match up at Hill path".into(),
            Want::MakeUp => format!("make it up with {other}"),
            Want::Convert => format!("talk somebody into taking up {}", d.people[i].likes),
            Want::Friend => "make a friend outside the house".into(),
            Want::Gift => "be given something for no reason".into(),
            Want::NightOut => "sleep a night out, away from the home roof".into(),
            Want::Seals => "see the seals hauled out on the strand".into(),
            Want::Harvest => "bring in a crop sown by their own hand".into(),
            Want::Learn => "learn a trick of the trade from somebody who has it".into(),
        }
    }
}

/// How it has gone so far: "Four outings at it since day 3."
pub fn progress(w: &Wish) -> Option<String> {
    let day = w.since / 1440 + 1;
    let tries = w.want.attempt().filter(|_| w.tries > 0).map(|a| counted(w.tries, a));
    Some(match (tries, &w.origin) {
        (Some(t), Some(_)) => format!("{} at it since day {day}", capital(&t)),
        (Some(t), None) => format!("{} so far", capital(&t)),
        (None, Some(_)) => format!("Since day {day}"),
        (None, None) => return None,
    })
}

/// "landed the fish too big for the pan", to follow a name.
pub fn did(d: &Content, g: &Granted) -> String {
    let other = g.wish.with.or(g.peer).map_or("someone", |j| first(&d.people[j].name));
    match g.wish.want {
        Want::BigFish => "landed the fish too big for the pan".into(),
        Want::Cups => "won a night of dice cups at last".into(),
        Want::Board => format!("beat {other} at noughts and crosses, just once"),
        Want::Range => match g.wish.with {
            Some(_) => format!("beat {other} at the target range"),
            None => "won a round at the target range".into(),
        },
        Want::Praise => "cooked a pot somebody praised out loud".into(),
        Want::Goal => "scored up at Hill path".into(),
        Want::MakeUp => format!("made it up with {other}"),
        Want::Convert => format!("talked {other} into {}", d.people[g.who].likes),
        Want::Friend => format!("made a friend of {other}"),
        Want::Gift => "was given something for no reason".into(),
        Want::NightOut => "slept a night away from the home roof".into(),
        Want::Seals => "saw the seals hauled out on the strand".into(),
        Want::Harvest => "brought in a crop of their own sowing".into(),
        Want::Learn => format!("learned a trick of the trade from {other}"),
    }
}

impl Sim {
    fn wish_words(&self, i: Id, w: &Wish) -> String {
        words(&self.s.data, i, w)
    }

    /// What this resident is after now, if anything.
    pub fn wish(&self, i: Id) -> Option<&Wish> {
        self.s.wishes.now.get(i)?.as_ref()
    }

    /// "land a fish too big for the pan", to follow "wants to".
    pub fn wish_text(&self, i: Id) -> Option<String> {
        self.wish(i).map(|w| self.wish_words(i, w))
    }

    pub fn wish_progress(&self, i: Id) -> Option<String> {
        progress(self.wish(i)?)
    }

    /// What set them wanting it, when something did.
    pub fn wish_origin(&self, i: Id) -> Option<&str> {
        self.wish(i)?.origin.as_ref().map(|o| o.1.as_str())
    }

    /// The latest wish of theirs that came true.
    pub fn wish_granted(&self, i: Id) -> Option<&Granted> {
        self.s.wishes.granted.iter().rev().find(|g| g.who == i)
    }

    /// Every wish the island remembers coming true, oldest first.
    pub fn wishes_granted(&self) -> impl Iterator<Item = &Granted> {
        self.s.wishes.granted.iter()
    }

    pub fn granted_words(&self, g: &Granted) -> String {
        did(&self.s.data, g)
    }

    /// Everyone's wish, by resident.
    pub fn wishes(&self) -> &[Option<Wish>] {
        &self.s.wishes.now
    }

    /// Residents who are at the very thing they wish for right now, and
    /// what the observer could join to help: the best reason on the island
    /// to take a rod or a cup.
    pub fn wish_chances(&self) -> Vec<(Id, Pursuit)> {
        let mut out = vec![];
        for p in Pursuit::ALL {
            if !p.playable() {
                continue;
            }
            for i in self.pursuing(p) {
                if self.wish(i).is_some_and(|w| w.want.pursuit() == Some(p)) {
                    out.push((i, p));
                }
            }
        }
        out
    }

    fn can_wish(&self, i: Id) -> bool {
        let p = &self.s.data.people[i];
        p.machine.is_none() && !p.inactive && p.age >= 8
    }

    /// Give everyone who can have one a first wish. Old saves get theirs here.
    pub(super) fn seed_wishes(&mut self) {
        let n = self.s.data.people.len();
        let w = &mut self.s.wishes;
        if w.now.len() >= n {
            return;
        }
        let fresh = w.now.is_empty();
        w.now.resize(n, None);
        w.rest.resize(n, 0);
        w.done.resize(n, 0);
        w.count.resize(n, 0);
        if fresh {
            self.s.wishes.seen = self.s.stats.events;
            for i in 0..n {
                // A third start out between wishes, so they do not all
                // come due in the same week.
                if draw(self.s.seed, i, 88_001) % 3 == 0 {
                    self.s.wishes.rest[i] = self.s.clock.now + draw(self.s.seed, i, 88_003) % (6 * 1440);
                } else {
                    self.draw_wish(i);
                }
            }
        }
    }

    /// Settle on something new to want, from what this life has in it.
    fn draw_wish(&mut self, i: Id) {
        if !self.can_wish(i) {
            return;
        }
        let d = &self.s.data;
        let p = &d.people[i];
        let did = self.s.wishes.done[i];
        let has = |w: Want| did & (1 << w as u16) != 0;
        let grown = p.age >= 16;
        let mut options: Vec<(u64, Want, Option<Id>)> = vec![];
        // A grudge kept from before the story starts, or a bond gone sour.
        let friend = (p.friend != i && d.people[p.friend].machine.is_none()).then_some(p.friend);
        if let Some(f) = friend.filter(|_| lives::holds_it_against(p)) {
            options.push((12, Want::MakeUp, Some(f)));
        } else if let Some((&j, _)) = self
            .get(i)
            .bonds
            .iter()
            .filter(|(j, b)| b.feud.is_some() && d.people[**j].machine.is_none())
            .min_by_key(|(j, _)| **j)
        {
            options.push((8, Want::MakeUp, Some(j)));
        }
        if p.likes == "fishing" || has(Want::BigFish) {
            options.push((6, Want::BigFish, None));
        }
        if matches!(p.likes.as_str(), "cooking" | "baking") || has(Want::Praise) {
            options.push((5, Want::Praise, None));
        }
        if p.likes == "gardening" || has(Want::Harvest) {
            options.push((4, Want::Harvest, None));
        }
        if has(Want::Cups) && grown {
            options.push((5, Want::Cups, None));
        }
        if has(Want::Range) {
            options.push((5, Want::Range, None));
        }
        if has(Want::Goal) {
            options.push((5, Want::Goal, None));
        }
        if grown && !p.likes.is_empty() && d.hobbies.contains_key(p.likes.as_str()) {
            options.push((1, Want::Convert, None));
        }
        options.push((1, Want::Friend, None));
        options.push((1, Want::Gift, None));
        if grown {
            options.push((if matches!(p.likes.as_str(), "hiking" | "birding") { 4 } else { 1 }, Want::NightOut, None));
            options.push((1, Want::Learn, None));
        }
        options.push((if p.likes == "birding" { 4 } else { 1 }, Want::Seals, None));
        // Never the one just had.
        let last = self.s.wishes.granted.iter().rev().find(|g| g.who == i).map(|g| g.wish.want);
        options.retain(|o| Some(o.1) != last);
        let total: u64 = options.iter().map(|o| o.0).sum();
        let turn = self.s.wishes.count[i] as u64;
        let mut roll = draw(self.s.seed, i, 88_100 + turn * 13) % total.max(1);
        let Some(&(_, want, with)) = options.iter().find(|o| {
            if roll < o.0 {
                true
            } else {
                roll -= o.0;
                false
            }
        }) else {
            return;
        };
        self.take_wish(i, want, with, None);
    }

    fn take_wish(&mut self, i: Id, want: Want, with: Option<Id>, origin: Option<(Minute, String)>) {
        let now = self.s.clock.now;
        let w = &mut self.s.wishes;
        w.count[i] = w.count[i].saturating_add(1);
        w.now[i] = Some(Wish { want, with, since: now, tries: 0, tried_at: now, origin, helped: false });
    }

    /// What an event was, for anyone's wish: a try, a setback or the thing itself.
    fn deeds(&self, e: &Event) -> Vec<Deed> {
        let a = e.actor;
        let deed = |who, want, with, step| Deed { who, want, with, step };
        let mut out = vec![];
        match (e.system.as_str(), e.kind.as_str()) {
            ("fishing", "went fishing") => out.push(deed(a, Want::BigFish, None, Step::Try)),
            ("fishing", "lost a fish") => out.push(deed(a, Want::BigFish, None, Step::Setback)),
            // A first fish is notable too, but it need not be a big one.
            ("fishing", "landed a big one") if !e.detail.contains("the first fish") => {
                out.push(deed(a, Want::BigFish, None, Step::Done))
            }
            ("dice cups", "joined" | "set out") => out.push(deed(a, Want::Cups, None, Step::Try)),
            ("dice cups", "won") => {
                out.push(deed(a, Want::Cups, None, Step::Done));
                if let Some(j) = e.peer {
                    out.push(deed(j, Want::Cups, None, Step::Setback));
                }
            }
            ("noughts and crosses", "started") => {
                if let Some(j) = e.peer {
                    out.push(deed(a, Want::Board, Some(j), Step::Try));
                    out.push(deed(j, Want::Board, Some(a), Step::Try));
                }
            }
            ("noughts and crosses", "won") => {
                if let Some(j) = e.peer {
                    out.push(deed(a, Want::Board, Some(j), Step::Done));
                    out.push(deed(j, Want::Board, Some(a), Step::Setback));
                }
            }
            ("target range", "started") => {
                if let Some(j) = e.peer {
                    out.push(deed(a, Want::Range, Some(j), Step::Try));
                    out.push(deed(j, Want::Range, Some(a), Step::Try));
                }
            }
            ("target range", "finished") => {
                if let Some(j) = e.peer {
                    let won = |i: Id| e.detail.contains(&format!("{} won it", self.s.data.people[i].name));
                    for (x, y) in [(a, j), (j, a)] {
                        if won(x) {
                            out.push(deed(x, Want::Range, Some(y), Step::Done));
                            out.push(deed(y, Want::Range, Some(x), Step::Setback));
                        }
                    }
                }
            }
            ("kitchen", "pot on") => out.push(deed(a, Want::Praise, None, Step::Try)),
            ("kitchen", "pot caught" | "pot salty") => out.push(deed(a, Want::Praise, None, Step::Setback)),
            ("kitchen", "praised the pot") => {
                if let Some(cook) = e.peer {
                    out.push(deed(cook, Want::Praise, Some(a), Step::Done));
                }
            }
            ("field football", "joined") => out.push(deed(a, Want::Goal, None, Step::Try)),
            ("field football", "kickoff") => {
                if let Some(g) = self.field_game() {
                    for i in g.players.into_iter().flatten() {
                        out.push(deed(i, Want::Goal, None, Step::Try));
                    }
                }
            }
            ("field football", "goal") if !e.detail.contains("own net") => {
                out.push(deed(a, Want::Goal, None, Step::Done))
            }
            ("social", "amends") => {
                if let Some(j) = e.peer {
                    out.push(deed(a, Want::MakeUp, Some(j), Step::Done));
                    out.push(deed(j, Want::MakeUp, Some(a), Step::Done));
                }
            }
            ("social", "quarrel") => {
                if let Some(j) = e.peer {
                    out.push(deed(a, Want::MakeUp, Some(j), Step::Setback));
                    out.push(deed(j, Want::MakeUp, Some(a), Step::Setback));
                }
            }
            ("social", "accepted") => {
                if let Some(j) = e.peer {
                    out.push(deed(a, Want::MakeUp, Some(j), Step::Try));
                    out.push(deed(j, Want::MakeUp, Some(a), Step::Try));
                }
            }
            ("social", "friends") => {
                if let Some(j) = e.peer {
                    out.push(deed(a, Want::Friend, Some(j), Step::Done));
                    out.push(deed(j, Want::Friend, Some(a), Step::Done));
                }
            }
            ("social", "gift") => {
                if let Payload::Gift { giver, receiver, .. } = e.payload {
                    out.push(deed(receiver, Want::Gift, Some(giver), Step::Done));
                }
            }
            ("pastime", kind) => {
                if let Payload::Pastime { trial, .. } = &e.payload
                    && trial.source != a
                {
                    match kind {
                        "suggested" => out.push(deed(trial.source, Want::Convert, Some(a), Step::Try)),
                        "adopted" => out.push(deed(trial.source, Want::Convert, Some(a), Step::Done)),
                        _ => {}
                    }
                }
            }
            ("journey", "idea" | "joined") => out.push(deed(a, Want::NightOut, None, Step::Try)),
            ("journey", "night") => {
                if let Payload::Journey { serial } = e.payload
                    && let Some(t) = self.s.treks.made.iter().find(|t| t.serial == serial)
                {
                    for &i in &t.party {
                        out.push(deed(i, Want::NightOut, None, Step::Done));
                    }
                }
            }
            ("nature", "observed") if matches!(e.payload, Payload::Wildlife { species: 1, .. }) => {
                out.push(deed(a, Want::Seals, None, Step::Done))
            }
            ("greenhouse", "sown") => out.push(deed(a, Want::Harvest, None, Step::Try)),
            ("greenhouse", "wilted") => out.push(deed(a, Want::Harvest, None, Step::Setback)),
            ("greenhouse", "harvested") => out.push(deed(a, Want::Harvest, None, Step::Done)),
            ("skills", "learned") => out.push(deed(a, Want::Learn, e.peer, Step::Done)),
            _ => {}
        }
        out
    }

    /// Read what has happened since the last look, and once a day let go of
    /// wishes nobody is acting on and find new ones for those who are ready.
    pub(super) fn update_wishes(&mut self) {
        let last = self.s.stats.events;
        if self.s.wishes.now.is_empty() {
            return;
        }
        // Whoever the observer is playing for just now is being helped.
        for (hand, pursuit) in [
            (self.rod_hand, Pursuit::Fishing),
            (self.cup_hand, Pursuit::Cups),
            (self.range_hand, Pursuit::Range),
            (self.stove_hand, Pursuit::Cooking),
        ] {
            if let Some(w) = hand.and_then(|i| self.s.wishes.now.get_mut(i)?.as_mut())
                && w.want.pursuit() == Some(pursuit)
            {
                w.helped = true;
            }
        }
        if last > self.s.wishes.seen {
            let new = (last - self.s.wishes.seen) as usize;
            let len = self.s.events.len();
            let fresh: Vec<Event> = self
                .s
                .events
                .iter()
                .skip(len.saturating_sub(new))
                .filter(|e| {
                    matches!(
                        e.system.as_str(),
                        "fishing" | "dice cups" | "noughts and crosses" | "target range" | "kitchen"
                            | "field football" | "social" | "pastime" | "journey" | "nature"
                            | "greenhouse" | "skills"
                    ) && !(e.system == "social" && matches!(e.kind.as_str(), "share" | "told" | "declined" | "revisit" | "gossip"))
                })
                .cloned()
                .collect();
            for e in &fresh {
                for deed in self.deeds(e) {
                    self.wish_deed(e, deed);
                }
            }
            // The wishes written here are events too; they are not read back.
            self.s.wishes.seen = self.s.stats.events;
        }
        let day = self.s.clock.now / 1440;
        if day != self.s.wishes.day {
            self.s.wishes.day = day;
            let now = self.s.clock.now;
            for i in 0..self.s.wishes.now.len() {
                match &self.s.wishes.now[i] {
                    Some(w) if w.tried_at + IDLE < now && w.want != Want::MakeUp => {
                        self.s.wishes.now[i] = None;
                        self.draw_wish(i);
                    }
                    None if self.s.wishes.rest[i] <= now => self.draw_wish(i),
                    _ => {}
                }
            }
        }
    }

    fn wish_deed(&mut self, e: &Event, deed: Deed) {
        let Deed { who: i, want, with, step } = deed;
        if i >= self.s.wishes.now.len() || !self.can_wish(i) {
            return;
        }
        // Talking is not a pastime; everything else is part of a life now.
        if want != Want::MakeUp {
            self.s.wishes.done[i] |= 1 << want as u16;
        }
        let now = self.s.clock.now;
        let fits = |w: &Wish| w.want == want && (w.with.is_none() || with.is_none() || w.with == with);
        let mine = self.s.wishes.now[i].as_ref().is_some_and(fits);
        match step {
            Step::Try if mine => {
                let w = self.s.wishes.now[i].as_mut().unwrap();
                // The talk that mends it is the mending, not one more try.
                if w.tried_at != now || w.tries == 0 {
                    w.tries = w.tries.saturating_add(1);
                }
                w.tried_at = now;
            }
            Step::Setback if mine => {
                self.s.wishes.now[i].as_mut().unwrap().tried_at = now;
            }
            // A setback can become the thing they are after, when nothing
            // else has hold of them.
            Step::Setback => {
                let free = match &self.s.wishes.now[i] {
                    None => self.s.wishes.rest[i] <= now,
                    Some(w) => w.tries == 0 && w.want != Want::MakeUp && w.origin.is_none(),
                };
                let grown = self.s.data.people[i].age >= 16;
                let apt = match want {
                    Want::Cups => grown,
                    // Only a quarrel with someone they were close to rankles.
                    Want::MakeUp => with.is_some_and(|j| {
                        self.s.data.people[i].friend == j
                            || self.s.data.people[i].home == self.s.data.people[j].home
                            || self.get(i).bonds.get(&j).is_some_and(|b| b.familiar >= 6)
                    }),
                    _ => true,
                };
                if free && apt && draw(self.s.seed, i, 88_200 + e.id) % 2 == 0 {
                    let with = with.filter(|_| matches!(want, Want::Board | Want::Range | Want::MakeUp));
                    self.take_wish(i, want, with, Some((now, e.detail.clone())));
                }
            }
            Step::Done if mine => self.grant(i, e, with),
            _ => {}
        }
    }

    fn grant(&mut self, i: Id, e: &Event, with: Option<Id>) {
        let Some(wish) = self.s.wishes.now[i].take() else { return };
        let helped = wish.helped || (self.steady_hand() && wish.want.pursuit().is_some());
        let now = self.s.clock.now;
        let name = self.name(i);
        let me = first(&name).to_string();
        let peer = with.or(e.peer.filter(|&j| j != i)).or(Some(e.actor).filter(|&j| j != i));
        let held = (now.saturating_sub(wish.since)) / 1440;
        let waited = match held {
            0 => "since this morning".to_string(),
            1 => "since yesterday".to_string(),
            n => format!("for {} days", if (n as usize) < NUMBER.len() { NUMBER[n as usize].to_string() } else { n.to_string() }),
        };
        let took = wish
            .want
            .attempt()
            .filter(|_| wish.tries > 1)
            .map_or(String::new(), |a| format!(" It took {}.", counted(wish.tries, a)));
        let detail = format!(
            "{name} had wanted to {} {waited}.{took} Today it happened.",
            self.wish_words(i, &wish)
        );
        // The wish is the resident's own; it must not become the cause of
        // whatever they do next.
        let cause = self.get(i).cause;
        let event = self.log(i, "wish", "came true", peer, detail, Payload::Wish, vec![e.id]);
        self.edit(i).cause = cause;
        let roll = |salt: u64, n: usize| (draw(self.s.seed, i, 88_300 + salt + e.id) % n as u64) as usize;
        let you = peer.map(|j| first(&self.s.data.people[j].name).to_string()).unwrap_or_default();
        let tries = wish.want.attempt().filter(|_| wish.tries > 1).map(|a| counted(wish.tries, a));
        let mine = match (wish.want, &tries) {
            (Want::BigFish, Some(t)) => format!("{}. That's what it took.", capital(t)),
            (Want::BigFish, None) => "That one is not going in the pan. It's going on the wall.".into(),
            (Want::Cups, _) => ["Nobody move. I want to remember the table like this.", "I've waited a long time to be insufferable."][roll(1, 2)].into(),
            (Want::Board, _) | (Want::Range, Some(_)) if !you.is_empty() => {
                format!("Just once, I said, {you}. That was it. I may want twice.")
            }
            (Want::Board | Want::Range, _) => "Just once, I said. I may want twice.".into(),
            (Want::Praise, _) => ["Say that again. Slower.", "I'm writing that on the wall by the stove."][roll(1, 2)].into(),
            (Want::Goal, _) => "Did everybody see that? Somebody tell me somebody saw that.".into(),
            (Want::MakeUp, _) => "I've been meaning to do that for longer than I'd like to say.".into(),
            (Want::Convert, _) if !you.is_empty() => format!("I knew it would take, {you}. I never doubted it. Much."),
            (Want::Friend, _) => [
                "I'd hoped it might go like this.",
                "Come by the house. I mean it. People say that and don't mean it.",
                "I don't do this often. You may have noticed.",
            ][roll(1, 3)]
            .into(),
            (Want::Gift, _) => "For me? There's no occasion. I checked.".into(),
            (Want::NightOut, _) => [
                "No roof. I'd forgotten what the dark sounds like.",
                "I've wanted this since the first thaw. My back will have opinions.",
            ][roll(1, 2)]
            .into(),
            (Want::Seals, _) => [
                "There they are. Fat as bolsters, the lot of them.",
                "Look at them. Not one of them has anywhere to be.",
                "I counted them twice and got two answers.",
            ][roll(1, 3)]
            .into(),
            (Want::Harvest, _) => [
                "Mine. Sown, watered and worried over.",
                "It's small. It's green. I grew it.",
            ][roll(1, 2)]
            .into(),
            (Want::Learn, _) => "So that's how it's done. All these years.".into(),
            _ => "Well. That's one thing done.".into(),
        };
        let mut said = vec![Line { who: i, text: mine }];
        // Whoever was there gets the last word, if they are a person.
        if let Some(j) = peer.filter(|&j| self.can_wish(j) && self.get(j).room == self.get(i).room) {
            let reply = match wish.want {
                Want::Board | Want::Range | Want::Cups => {
                    ["Don't get used to it.", "Once. I counted.", "I let you have that one. Nobody will believe me."][roll(2, 3)].to_string()
                }
                Want::MakeUp => "So have I.".to_string(),
                Want::Praise => format!("It was good, {me}. Don't make me say it a third time."),
                Want::Gift => "That's the reason.".to_string(),
                Want::Friend => ["I'll bring something. Don't cook.", "I had noticed.", "So had I."][roll(2, 3)].to_string(),
                Want::NightOut => ["Go to sleep.", "You've said that twice now.", "Mind the guy rope."][roll(2, 3)].to_string(),
                Want::Seals => ["They've counted us too.", "Keep your voice down."][roll(2, 2)].to_string(),
                Want::Convert => "You doubted it constantly.".to_string(),
                _ => [format!("About time, {me}."), format!("You've earned that, {me}."), "I'll never hear the end of this, will I.".to_string()][roll(2, 3)].clone(),
            };
            said.push(Line { who: j, text: reply });
            // Being there for it counts for something between two people.
            for (x, y) in [(i, j), (j, i)] {
                let bond = self.edit(x).bonds.entry(y).or_default();
                bond.familiar += 1;
                bond.trust = (bond.trust + 2).min(40);
                if bond.cause == 0 {
                    bond.cause = event;
                }
            }
        }
        if let Some(ev) = self.s.event_mut(event) {
            ev.said = said;
        }
        let a = self.edit(i);
        a.emotion = (a.emotion + 60).clamp(-1000, 1000);
        let granted = Granted {
            who: i,
            at: now,
            room: e.room,
            by: e.id,
            event,
            detail: match (wish.want, peer) {
                (Want::Convert, Some(j)) => format!(
                    "{} took up {}, and says it was {me}'s doing.",
                    self.s.data.people[j].name,
                    self.s.data.people[i].likes
                ),
                _ => e.detail.clone(),
            },
            wish,
            peer,
            helped,
        };
        let did = self.granted_words(&granted);
        self.remember(i, event, format!("I {}.", first_person(&did)));
        let w = &mut self.s.wishes;
        w.rest[i] = now + REST;
        w.granted.push_back(granted);
        if w.granted.len() > KEPT {
            w.granted.pop_front();
        }
    }

    /// The Chronicle's account of each wish that came true: at most two a
    /// day, the longest waited for first.
    pub fn wish_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        let mut out = vec![];
        let mut days: BTreeMap<u64, Vec<&Granted>> = BTreeMap::new();
        for g in &self.s.wishes.granted {
            days.entry(g.at / 1440).or_default().push(g);
        }
        for (day, mut all) in days {
            all.sort_by_key(|g| {
                std::cmp::Reverse((g.helped, g.wish.origin.is_some(), g.wish.tries, g.at - g.wish.since, g.event))
            });
            if needle.is_empty() {
                // One of a kind a day, and two in all.
                let mut kinds = vec![];
                all.retain(|g| {
                    let new = !kinds.contains(&g.wish.want);
                    kinds.push(g.wish.want);
                    new
                });
                all.truncate(2);
            }
            for g in all {
                let name = d.people[g.who].name.as_str();
                let me = first(name);
                let did = self.granted_words(g);
                let headline = match g.wish.want {
                    Want::Gift | Want::Praise | Want::Seals | Want::NightOut => format!("{me} {did}"),
                    _ if g.wish.tries > 2 => format!("{me} {did}, at the {} go", ordinal(g.wish.tries)),
                    _ => format!("{me} {did}"),
                };
                let mut story = String::new();
                let since = g.wish.since / 1440 + 1;
                match &g.wish.origin {
                    Some((at, what)) => {
                        let what = if what.ends_with(['.', '!', '?']) { what.clone() } else { format!("{what}.") };
                        write!(story, "On day {}: {} After that {name} wanted to {}.", at / 1440 + 1, what, self.wish_words(g.who, &g.wish)).unwrap()
                    }
                    None => write!(story, "{name} had wanted to {} since day {since}.", self.wish_words(g.who, &g.wish)).unwrap(),
                }
                if let Some(a) = g.wish.want.attempt().filter(|_| g.wish.tries > 1) {
                    write!(story, " It took {}.", counted(g.wish.tries, a)).unwrap();
                }
                write!(story, " Day {}: {}", day + 1, g.detail).unwrap();
                if !story.ends_with(['.', '!', '?']) {
                    story.push('.');
                }
                if g.helped {
                    story.push_str(" Somebody unseen had lent a hand.");
                }
                if !needle.is_empty()
                    && !story.to_lowercase().contains(needle)
                    && !headline.to_lowercase().contains(needle)
                {
                    continue;
                }
                let mut people = vec![g.who];
                people.extend(g.peer.into_iter().chain(g.wish.with).filter(|&j| j != g.who));
                people.dedup();
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                out.push(Told {
                    opening: g.event,
                    last: g.event,
                    day,
                    category: "Wishes",
                    headline,
                    story: crate::stories::brief(&story, &names),
                    cited: vec![g.by, g.event],
                    people,
                    rooms: vec![g.room],
                });
            }
        }
        out
    }
}

use std::fmt::Write;

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// "made it up with Aki" stays; "their own" becomes "my own".
fn first_person(did: &str) -> String {
    did.replace("their own", "my own")
}

fn ordinal(n: u16) -> String {
    const WORDS: [&str; 11] = [
        "", "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth",
    ];
    match WORDS.get(n as usize) {
        Some(w) => w.to_string(),
        None => format!("{n}th"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nobody wishes for what their life has no way to give them, and a
    /// fortnight grants a fair number of them from real events.
    #[test]
    fn wishes_come_true_from_what_happens() {
        let mut sim = Sim::new(42, ISLAND);
        let wishing = (0..ISLAND).filter(|&i| sim.wish(i).is_some()).count();
        assert!(wishing * 2 > ISLAND, "{wishing} wishing at the start");
        for i in 0..ISLAND {
            let p = &sim.s.data.people[i];
            if let Some(w) = sim.wish(i) {
                assert!(p.machine.is_none() && p.age >= 8, "{} wishes", p.name);
                assert!(w.with != Some(i));
                let text = sim.wish_text(i).unwrap();
                assert!(text.starts_with(|c: char| c.is_lowercase()) && !text.contains("someone"), "{text}");
            }
        }
        sim.advance(10 * 1440);
        let granted: Vec<_> = sim.wishes_granted().cloned().collect();
        assert!(granted.len() >= 8, "{} wishes came true in ten days", granted.len());
        let kinds: std::collections::BTreeSet<Want> = granted.iter().map(|g| g.wish.want).collect();
        assert!(kinds.len() >= 4, "only {kinds:?} came true");
        for g in &granted {
            // Each stands on the event that granted it, and nobody is left
            // wanting what they have just had.
            assert!(g.by < g.event && g.at >= g.wish.since);
            assert!(sim.wish(g.who).is_none_or(|w| w.want != g.wish.want || w.since > g.at));
        }
        // Some wishes were born of something going wrong.
        let born = (0..ISLAND).filter(|&i| sim.wish_origin(i).is_some()).count()
            + granted.iter().filter(|g| g.wish.origin.is_some()).count();
        assert!(born > 0, "no setback became a wish");
        let told = sim.wish_told("");
        assert!(!told.is_empty() && told.iter().all(|t| t.category == "Wishes" && t.cited.len() == 2));
        let mut per_day = BTreeMap::<u64, usize>::new();
        for t in &told {
            *per_day.entry(t.day).or_default() += 1;
        }
        assert!(per_day.values().all(|&n| n <= 2), "{per_day:?}");
    }

    /// A reading aid: `cargo test --release -p sim_core wishes::tests::roll_call -- --ignored --nocapture`.
    #[test]
    #[ignore = "reading aid, 40 s: what the island wants after a fortnight and what it got"]
    fn roll_call() {
        let mut sim = Sim::new(42, ISLAND);
        sim.advance(14 * 1440);
        let mut kinds = BTreeMap::<Want, (usize, usize, usize)>::new();
        for i in 0..ISLAND {
            if let Some(w) = sim.wish(i) {
                let k = kinds.entry(w.want).or_default();
                k.0 += 1;
                k.1 += usize::from(w.origin.is_some());
                if w.origin.is_some() || w.tries > 1 {
                    println!(
                        "{} wants to {} [{}] <- {}",
                        sim.name(i),
                        sim.wish_text(i).unwrap(),
                        sim.wish_progress(i).unwrap_or_default(),
                        sim.wish_origin(i).unwrap_or("")
                    );
                }
            }
        }
        for g in sim.wishes_granted() {
            kinds.entry(g.wish.want).or_default().2 += 1;
        }
        println!("{kinds:#?}");
        for t in sim.wish_told("") {
            println!("\n{}", t.line());
        }
    }

    /// The same island wishes the same wishes whoever is counting.
    #[test]
    fn wishes_are_the_islands_own() {
        let run = |parallel| {
            let mut sim = Sim::new(7, VILLAGE);
            sim.parallel = parallel;
            sim.advance(4 * 1440);
            (
                (0..VILLAGE).map(|i| sim.wish(i).cloned()).collect::<Vec<_>>(),
                sim.wishes_granted().cloned().collect::<Vec<_>>(),
            )
        };
        assert_eq!(run(false), run(true));
    }
}
