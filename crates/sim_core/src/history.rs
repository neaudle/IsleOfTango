//! The island's own memory. Every logged event passes through [`History::note`];
//! the significant ones become [`Moment`]s that settle on the place they
//! happened, the people involved and the island chronicle. Places earn a
//! standing (and in time a nickname) from what happens there, and that
//! standing feeds back into decisions through the `history` bias in `decide`.
//!
//! Everything here is derived from the event's structured fields (system,
//! kind, outcome), never its wording, and only from the event stream, so it is
//! deterministic and replays identically.
use super::*;

/// Minutes in an island week and season, for the chronicle's headings.
pub const WEEK: Minute = 7 * 1440;
pub const SEASON: Minute = 28 * 1440;
/// A place's standing fades by half over this long.
const FADE: Minute = 5 * 1440;
/// The same thing at the same place is one moment until this long has passed.
const ECHO: Minute = 1440;
const CHRONICLE_CAP: usize = 1024;
const KEEP: usize = 16;

/// What sort of moment it was. The sign of [`Mark::weight`] says how the place remembers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Mark {
    /// The first time this ever happened here.
    First,
    Quarrel,
    Mended,
    Friendship,
    Gift,
    Festival,
    Birthday,
    Stranded,
    Storm,
    Breakdown,
    Mishap,
    Refusal,
    Voyage,
    Find,
    Tale,
}
impl Mark {
    pub fn weight(self) -> i32 {
        match self {
            Mark::Festival => 8,
            Mark::Friendship => 6,
            Mark::Mended | Mark::Birthday => 5,
            Mark::Gift | Mark::Find => 3,
            Mark::First | Mark::Voyage | Mark::Tale => 2,
            Mark::Refusal => -2,
            Mark::Mishap => -3,
            Mark::Breakdown | Mark::Storm => -4,
            Mark::Stranded => -6,
            Mark::Quarrel => -7,
        }
    }
    /// The mark an event earns, if it is worth remembering at all.
    pub fn of(e: &Event) -> Option<Mark> {
        Some(match (e.system.as_str(), e.kind.as_str()) {
            ("social", "quarrel") => Mark::Quarrel,
            ("social", "mend" | "amends") => Mark::Mended,
            ("social", "friends") => Mark::Friendship,
            ("social", "gift") => Mark::Gift,
            (_, "festival") => Mark::Festival,
            (_, "birthday") => Mark::Birthday,
            (_, "stranded") => Mark::Stranded,
            ("resources", "rough_seas") | ("weather", "heed") => Mark::Storm,
            ("vessel", "fault") | ("chore", "broken") => Mark::Breakdown,
            (_, "voyage") => Mark::Voyage,
            (_, "find") => Mark::Find,
            (_, "tale") => Mark::Tale,
            _ => match e.outcome {
                Outcome::Fine => return None,
                Outcome::Refused => Mark::Refusal,
                Outcome::Hindered => Mark::Storm,
                Outcome::Failed => Mark::Mishap,
            },
        })
    }
    /// The nickname a place earns when this is what it is known for.
    fn epithet(self) -> &'static str {
        match self {
            Mark::Quarrel | Mark::Refusal => "Quarrel Corner",
            Mark::Mended => "the Mending Place",
            Mark::Friendship => "Friends' Meeting",
            Mark::Gift => "the Giving Spot",
            Mark::Festival | Mark::Birthday => "the Merry Ground",
            Mark::Stranded => "Strandwait",
            Mark::Storm => "Stormwatch",
            Mark::Breakdown | Mark::Mishap => "Hard Luck Yard",
            Mark::Voyage => "Farewell Steps",
            Mark::Find => "Finders' Nook",
            Mark::Tale => "the Telling Place",
            Mark::First => "the Old Start",
        }
    }
}

/// One remembered moment: a pointer back at its event plus who, where and what.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub time: Minute,
    pub event: u64,
    pub mark: Mark,
    pub room: Id,
    pub actor: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer: Option<Id>,
    /// The event's system and kind, so a `First` says a first of what.
    pub what: String,
    /// The event's own wording, kept for stories.
    pub detail: String,
}
impl Moment {
    pub fn week(&self) -> u64 {
        self.time / WEEK
    }
    pub fn season(&self) -> u64 {
        self.time / SEASON
    }
    pub fn weight(&self) -> i32 {
        self.mark.weight()
    }
}

/// What a place has seen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlaceMemory {
    /// Fading standing: positive where good things happened, negative where bad.
    pub mood: i32,
    pub touched: Minute,
    /// How many moments of each mark, ever.
    #[serde(default)]
    pub tally: BTreeMap<Mark, u32>,
    /// Things that have happened here at least once, and when last.
    #[serde(default)]
    pub seen: BTreeMap<String, Minute>,
    /// The latest moments here, oldest first.
    #[serde(default)]
    pub moments: VecDeque<Moment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nickname: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_at: Option<Minute>,
}
impl PlaceMemory {
    /// The standing as felt now: it halves every `FADE`.
    pub fn standing(&self, now: Minute) -> i32 {
        let halvings = (now.saturating_sub(self.touched) / FADE).min(30) as u32;
        self.mood / (1i32 << halvings)
    }
    /// What the place is known for: its commonest mark, ties to the earlier-declared.
    pub fn known_for(&self) -> Option<Mark> {
        self.tally
            .iter()
            .filter(|(m, _)| **m != Mark::First)
            .max_by_key(|&(m, n)| (*n, std::cmp::Reverse(*m)))
            .map(|(m, _)| *m)
    }
    /// One word for how the island speaks of the place.
    pub fn reputation(&self, now: Minute) -> &'static str {
        match self.standing(now) {
            i32::MIN..=-12 => "ill-starred",
            -11..=-4 => "uneasy",
            -3..=3 => "ordinary",
            4..=11 => "well-liked",
            _ => "beloved",
        }
    }
}

/// The island's memory: the chronicle, and what each place, person and object has seen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    /// Every notable moment, oldest first, capped.
    #[serde(default)]
    pub chronicle: VecDeque<Moment>,
    #[serde(default)]
    pub places: BTreeMap<Id, PlaceMemory>,
    /// The latest moments each resident was part of (as actor or peer).
    #[serde(default)]
    pub people: BTreeMap<Id, VecDeque<Moment>>,
    /// Moments that befell made things, by thing serial.
    #[serde(default)]
    pub objects: BTreeMap<u32, VecDeque<Moment>>,
    /// Moments ever recorded, including those the cap has dropped.
    #[serde(default)]
    pub total: u64,
}

fn keep(q: &mut VecDeque<Moment>, m: Moment) {
    q.push_back(m);
    if q.len() > KEEP {
        q.pop_front();
    }
}

impl History {
    pub fn is_empty(&self) -> bool {
        self.total == 0
    }
    /// Weigh one freshly logged event and remember it if it matters.
    pub fn note(&mut self, e: &Event) {
        let what = format!("{}/{}", e.system, e.kind);
        let place = self.places.entry(e.room).or_default();
        let mark = match Mark::of(e) {
            Some(m) => m,
            // An unremarkable thing is still a moment the first time a place sees it.
            None if !place.seen.contains_key(&what) && matches!(e.system.as_str(), "chore" | "community" | "errand" | "vessel" | "road" | "repair" | "social") => Mark::First,
            None => return,
        };
        // The same thing again within a day deepens the feeling but is not a new moment.
        let echo = place.seen.get(&what).is_some_and(|&t| e.time < t + ECHO);
        place.mood = place.standing(e.time) + if echo { mark.weight().signum() } else { mark.weight() };
        place.mood = place.mood.clamp(-60, 60);
        place.touched = e.time;
        place.seen.insert(what.clone(), e.time);
        if echo {
            return;
        }
        *place.tally.entry(mark).or_default() += 1;
        let m = Moment { time: e.time, event: e.id, mark, room: e.room, actor: e.actor, peer: e.peer, what, detail: e.detail.clone() };
        keep(&mut place.moments, m.clone());
        // Three of a kind and a place gets a name; a name once given sticks
        // until something else has plainly overtaken it.
        if let Some(k) = place.known_for() {
            let n = place.tally[&k];
            let named = place.nickname.as_deref();
            if n >= 3 && named != Some(k.epithet()) && (named.is_none() || n >= 6) {
                place.nickname = Some(k.epithet().to_string());
                place.named_at = Some(e.time);
            }
        }
        keep(self.people.entry(e.actor).or_default(), m.clone());
        if let Some(p) = e.peer {
            keep(self.people.entry(p).or_default(), m.clone());
        }
        self.total += 1;
        self.chronicle.push_back(m);
        if self.chronicle.len() > CHRONICLE_CAP {
            self.chronicle.pop_front();
        }
    }
    /// Remember a moment against a made thing (its first mending, the day it broke).
    pub fn note_object(&mut self, serial: u32, m: Moment) {
        keep(self.objects.entry(serial).or_default(), m);
    }
    pub fn place(&self, room: Id) -> Option<&PlaceMemory> {
        self.places.get(&room)
    }
    pub fn standing(&self, room: Id, now: Minute) -> i32 {
        self.places.get(&room).map_or(0, |p| p.standing(now))
    }
    pub fn nickname(&self, room: Id) -> Option<&str> {
        self.places.get(&room).and_then(|p| p.nickname.as_deref())
    }
    pub fn of_person(&self, who: Id) -> impl Iterator<Item = &Moment> {
        self.people.get(&who).into_iter().flatten()
    }
    /// The chronicle's moments in one island week, oldest first.
    pub fn week(&self, week: u64) -> impl Iterator<Item = &Moment> {
        self.chronicle.iter().filter(move |m| m.week() == week)
    }
    pub fn season(&self, season: u64) -> impl Iterator<Item = &Moment> {
        self.chronicle.iter().filter(move |m| m.season() == season)
    }
    /// The few moments that most define a week: heaviest first, earliest on ties.
    pub fn notable(&self, week: u64, n: usize) -> Vec<&Moment> {
        let mut v: Vec<&Moment> = self.week(week).collect();
        v.sort_by_key(|m| (std::cmp::Reverse(m.weight().abs()), m.time, m.event));
        v.truncate(n);
        v
    }
    /// Places with a name or a strong standing, strongest feeling first.
    pub fn storied_places(&self, now: Minute) -> Vec<(Id, &PlaceMemory)> {
        let mut v: Vec<_> = self.places.iter().filter(|(_, p)| p.nickname.is_some() || p.standing(now).abs() >= 4).map(|(r, p)| (*r, p)).collect();
        v.sort_by_key(|(r, p)| (std::cmp::Reverse(p.standing(now).abs()), *r));
        v
    }
}

impl Sim {
    /// The island's memory, for stories, the narrative layer and viewers.
    pub fn history(&self) -> &History {
        &self.s.history
    }
}
