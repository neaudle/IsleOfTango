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
const FADE: Minute = 3 * 1440;
/// The same thing at the same place is one moment until this long has passed.
const ECHO: Minute = 1440;
const CHRONICLE_CAP: usize = 1024;
const KEEP: usize = 16;
/// The lowest standing routine trouble (quarrels, refusals, mishaps) can push a place to.
const ROUTINE_FLOOR: i32 = -8;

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
    /// Care given, a favour accepted, something shared.
    Kindness,
}
impl Mark {
    pub fn weight(self) -> i32 {
        match self {
            Mark::Festival => 6,
            Mark::Friendship => 5,
            Mark::Mended | Mark::Birthday => 5,
            Mark::Gift => 4,
            Mark::Find | Mark::Kindness => 3,
            Mark::First | Mark::Voyage | Mark::Tale => 2,
            // Everyday trouble is common; it should colour a place, not damn it.
            Mark::Refusal | Mark::Mishap | Mark::Storm => -1,
            // A quarrel is routine on a small island: it stings, it does not curse.
            Mark::Breakdown | Mark::Quarrel => -2,
            Mark::Stranded => -3,
        }
    }
    /// Everyday trouble: it can sour a place only so far (see [`ROUTINE_FLOOR`]).
    pub fn routine(self) -> bool {
        matches!(self, Mark::Quarrel | Mark::Refusal | Mark::Mishap | Mark::Storm | Mark::Breakdown)
    }
    /// The mark an event earns, if it is worth remembering at all.
    pub fn of(e: &Event) -> Option<Mark> {
        Some(match (e.system.as_str(), e.kind.as_str()) {
            ("social", "quarrel" | "feud") => Mark::Quarrel,
            // Looking in on a neighbour, taking them in, pulling together in a storm.
            (_, "check_on" | "shelter" | "mutual_aid") => Mark::Kindness,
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
            ("social", "care" | "share" | "accepted") => Mark::Kindness,
            _ => match e.outcome {
                Outcome::Fine => return None,
                Outcome::Refused => Mark::Refusal,
                Outcome::Hindered => Mark::Storm,
                Outcome::Failed => Mark::Mishap,
            },
        })
    }
    /// What a season is called when this is what filled it.
    fn era(self) -> &'static str {
        match self {
            Mark::Quarrel | Mark::Refusal => "the Season of Hard Words",
            Mark::Mended => "the Season of Amends",
            Mark::Friendship => "the Season of New Friends",
            Mark::Gift => "the Generous Season",
            Mark::Festival | Mark::Birthday => "the Merry Season",
            Mark::Stranded => "the Season the Ferry Failed",
            Mark::Storm => "the Season of Storms",
            Mark::Breakdown | Mark::Mishap => "the Season of Broken Things",
            Mark::Voyage => "the Season of Sails",
            Mark::Find => "the Season of Finds",
            Mark::Tale => "the Season of Tales",
            Mark::Kindness => "the Kind Season",
            Mark::First => "the Season of Beginnings",
        }
    }
    /// How the chronicle words a moment of this mark; `{a}`, `{b}` and `{at}` are filled in.
    fn phrase(self) -> &'static str {
        match self {
            Mark::First => "{a} did something new at {at}",
            Mark::Quarrel => "{a} and {b} quarrelled at {at}",
            Mark::Mended => "{a} and {b} made it up at {at}",
            Mark::Friendship => "{a} and {b} became friends at {at}",
            Mark::Gift => "{a} gave {b} a gift at {at}",
            Mark::Festival => "{a} kept the festival at {at}",
            Mark::Birthday => "{a} marked a birthday at {at}",
            Mark::Stranded => "{a} was stranded at {at}",
            Mark::Storm => "the weather stopped {a} at {at}",
            Mark::Breakdown => "something broke on {a} at {at}",
            Mark::Mishap => "{a}'s work came to nothing at {at}",
            Mark::Refusal => "{a} was turned down by {b} at {at}",
            Mark::Voyage => "{a} set out from {at}",
            Mark::Find => "{a} found something at {at}",
            Mark::Tale => "{a} told {b} a tale at {at}",
            Mark::Kindness => "{a} did {b} a kindness at {at}",
        }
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
            Mark::Kindness => "Good Neighbours' Corner",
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
            -3..=5 => "ordinary",
            6..=23 => "well-liked",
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
    /// How each resident personally feels about each place, from what befell
    /// them there. Does not fade: a person remembers their own quarrel.
    #[serde(default)]
    pub felt: BTreeMap<Id, BTreeMap<Id, i32>>,
    /// What each pair of residents has been through together, by mark.
    #[serde(default)]
    pub pairs: BTreeMap<Id, BTreeMap<Id, BTreeMap<Mark, u32>>>,
    /// The name each finished season earned, by season number.
    #[serde(default)]
    pub eras: BTreeMap<u64, String>,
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
        self.close_seasons(e.time);
        if let Payload::Postcard { thing, .. } | Payload::Workshop { thing, .. } = &e.payload {
            let mark = Mark::of(e);
            if mark.is_some() || !self.objects.contains_key(thing) {
                let m = Moment { time: e.time, event: e.id, mark: mark.unwrap_or(Mark::First), room: e.room, actor: e.actor, peer: e.peer, what: what.clone(), detail: e.detail.clone() };
                self.note_object(*thing, m);
            }
        }
        let place = self.places.entry(e.room).or_default();
        let mark = match Mark::of(e) {
            Some(m) => m,
            // An unremarkable thing is still a moment the first time a place sees it.
            None if !place.seen.contains_key(&what) && matches!(e.system.as_str(), "chore" | "community" | "errand" | "vessel" | "road" | "repair" | "social") => Mark::First,
            None => return,
        };
        // The same thing again within a day deepens the feeling but is not a new moment.
        let echo = place.seen.get(&what).is_some_and(|&t| e.time < t + ECHO);
        let was = place.standing(e.time);
        let mut now = was + if echo { 0 } else { mark.weight() };
        // Routine trouble cannot by itself drag a place past "uneasy".
        if mark.routine() && now < was {
            now = now.max(was.min(ROUTINE_FLOOR));
        }
        place.mood = now;
        place.mood = place.mood.clamp(-60, 60);
        place.touched = e.time;
        place.seen.insert(what.clone(), e.time);
        if echo {
            return;
        }
        *place.tally.entry(mark).or_default() += 1;
        let m = Moment { time: e.time, event: e.id, mark, room: e.room, actor: e.actor, peer: e.peer, what, detail: e.detail.clone() };
        keep(&mut place.moments, m.clone());
        // A place gets a name once it is plainly known for something (everyday
        // trouble has to pile up far higher), and no two places share a name.
        if let Some(k) = place.known_for() {
            let n = place.tally[&k];
            let need = if matches!(k, Mark::Refusal | Mark::Mishap | Mark::Storm) { 20 } else { 3 };
            let unnamed = place.nickname.is_none();
            if n >= need && unnamed && !self.places.values().any(|p| p.nickname.as_deref() == Some(k.epithet())) {
                let place = self.places.get_mut(&e.room).unwrap();
                place.nickname = Some(k.epithet().to_string());
                place.named_at = Some(e.time);
            }
        }
        keep(self.people.entry(e.actor).or_default(), m.clone());
        let feel = |felt: &mut BTreeMap<Id, BTreeMap<Id, i32>>, who: Id| {
            let f = felt.entry(who).or_default().entry(e.room).or_default();
            let was = *f;
            let mut now = was + mark.weight();
            if mark.routine() && now < was {
                now = now.max(was.min(ROUTINE_FLOOR));
            }
            *f = now.clamp(-40, 40);
        };
        feel(&mut self.felt, e.actor);
        if let Some(p) = e.peer {
            keep(self.people.entry(p).or_default(), m.clone());
            feel(&mut self.felt, p);
            *self.pairs.entry(e.actor.min(p)).or_default().entry(e.actor.max(p)).or_default().entry(mark).or_default() += 1;
        }
        self.total += 1;
        self.chronicle.push_back(m);
        if self.chronicle.len() > CHRONICLE_CAP {
            self.chronicle.pop_front();
        }
    }
    /// Name every season that has ended before `now` and is not yet named.
    fn close_seasons(&mut self, now: Minute) {
        let current = now / SEASON;
        let Some(first) = self.chronicle.front().map(|m| m.season()) else { return };
        for season in first..current {
            if self.eras.contains_key(&season) {
                continue;
            }
            let mut tally: BTreeMap<Mark, u32> = BTreeMap::new();
            for m in self.season(season) {
                if m.mark != Mark::First {
                    *tally.entry(m.mark).or_default() += 1;
                }
            }
            let name = match tally.iter().max_by_key(|&(m, n)| (*n, std::cmp::Reverse(*m))) {
                Some((m, _)) => m.era(),
                None => "the Quiet Season",
            };
            self.eras.insert(season, name.to_string());
        }
    }
    /// How one resident feels about one place, from their own moments there.
    pub fn feeling(&self, who: Id, room: Id) -> i32 {
        self.felt.get(&who).and_then(|f| f.get(&room)).copied().unwrap_or(0)
    }
    /// What two residents have been through together.
    pub fn between(&self, a: Id, b: Id) -> Option<&BTreeMap<Mark, u32>> {
        self.pairs.get(&a.min(b)).and_then(|m| m.get(&a.max(b)))
    }
    pub fn of_object(&self, serial: u32) -> impl Iterator<Item = &Moment> {
        self.objects.get(&serial).into_iter().flatten()
    }
    pub fn era(&self, season: u64) -> Option<&str> {
        self.eras.get(&season).map(String::as_str)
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
        let all: Vec<&Moment> = self.week(week).collect();
        let mut count: BTreeMap<Mark, usize> = BTreeMap::new();
        for m in &all {
            *count.entry(m.mark).or_default() += 1;
        }
        // Good moments and rare ones outrank the week's routine trouble.
        let score = |m: &Moment| {
            let w = m.weight();
            let rare = match count[&m.mark] {
                1 => 3,
                2..=3 => 1,
                _ => 0,
            };
            w.abs() + if w > 0 { 1 } else { 0 } + rare
        };
        let mut v = all;
        v.sort_by_key(|m| (std::cmp::Reverse(score(m)), m.time, m.event));
        // One of a kind first; only widen when the week has nothing else to say.
        let mut out: Vec<&Moment> = Vec::new();
        let mut cap = 1;
        while out.len() < n.min(v.len()) && cap <= v.len() {
            let mut used: BTreeMap<Mark, usize> = BTreeMap::new();
            out.clear();
            for m in &v {
                let u = used.entry(m.mark).or_default();
                if *u < cap && out.len() < n {
                    *u += 1;
                    out.push(m);
                }
            }
            cap += 1;
        }
        // A week that had a quarrel owns up to one, in the last slot.
        if n > 1 && out.len() == n && !out.iter().any(|m| m.mark == Mark::Quarrel) {
            if let Some(q) = v.iter().find(|m| m.mark == Mark::Quarrel) {
                out.pop();
                out.push(q);
            }
        }
        out
    }
    /// Places with a name or a strong standing, strongest feeling first.
    pub fn storied_places(&self, now: Minute) -> Vec<(Id, &PlaceMemory)> {
        let mut v: Vec<_> = self.places.iter().filter(|(_, p)| p.nickname.is_some() || p.standing(now).abs() >= 4).map(|(r, p)| (*r, p)).collect();
        v.sort_by_key(|(r, p)| (std::cmp::Reverse(p.standing(now).abs()), *r));
        v
    }
}

impl Sim {
    /// A place as the island now speaks of it: its nickname if it has earned one.
    pub fn storied_name(&self, room: Id) -> String {
        let plain = self.s.data.rooms.get(room).map_or("somewhere", |r| r.name.as_str());
        match self.s.history.nickname(room) {
            Some(n) => format!("{plain} (\"{n}\")"),
            None => plain.to_string(),
        }
    }
    /// One moment in the chronicle's own words.
    pub fn tell(&self, m: &Moment) -> String {
        let who = |i: Id| self.s.data.people.get(i).map_or("someone", |p| p.name.as_str()).to_string();
        let b = m.peer.map_or("a neighbour".to_string(), who);
        let line = m.mark.phrase().replace("{a}", &who(m.actor)).replace("{b}", &b).replace("{at}", &self.storied_name(m.room));
        format!("day {} {:02}:{:02} — {line} [{}]", m.time / 1440, m.time % 1440 / 60, m.time % 60, m.what)
    }
    /// The island chronicle: each week's most notable moments, the seasons'
    /// names, and the places that have earned a name or a standing.
    pub fn island_chronicle(&self, per_week: usize) -> String {
        use std::fmt::Write;
        let h = &self.s.history;
        let now = self.s.clock.now;
        let mut out = String::new();
        let _ = writeln!(out, "island chronicle: {} moments remembered, {} places storied", h.total, h.storied_places(now).len());
        let (Some(first), Some(last)) = (h.chronicle.front(), h.chronicle.back()) else { return out };
        let mut season = u64::MAX;
        for week in first.week()..=last.week() {
            let s = week * WEEK / SEASON;
            if s != season {
                season = s;
                let _ = writeln!(out, "season {} — {}", s + 1, h.era(s).unwrap_or("the season still unfolding"));
            }
            let notable = h.notable(week, per_week);
            if notable.is_empty() {
                continue;
            }
            let _ = writeln!(out, "  week {}:", week + 1);
            for m in notable {
                let _ = writeln!(out, "    {}", self.tell(m));
            }
        }
        for (room, p) in h.storied_places(now) {
            let known = p.known_for().map_or(String::new(), |k| format!(", known for {k:?} x{}", p.tally[&k]));
            let _ = writeln!(out, "  place: {} — {} (standing {}){known}", self.storied_name(room), p.reputation(now), p.standing(now));
        }
        out
    }
    /// The island's memory, for stories, the narrative layer and viewers.
    pub fn history(&self) -> &History {
        &self.s.history
    }
}
