//! A corner made over for someone.
//!
//! Every settlement has ground nobody looks at: the far end of the strand,
//! the back of a point, the edge of a meadow gone to bramble. Now and then
//! someone decides one of those corners should be somewhere to sit, for one
//! particular person, and says nothing about it. Over a few dry days they
//! cut the growth back, bed flat stones, set a plank across two more (no
//! back: there are tails to think of), and last of all add the one thing
//! that says who it is for, which comes from what that person really does
//! with their free hours: a forked stick to rest a rod in, a lidded box
//! that keeps a book dry, a streamer on a pole to read the wind by.
//!
//! Then they tell the other only to go and look. What happens next is not
//! decided here. Some take to the seat and are out there every fair
//! afternoon; some say it is kind and never go back, and the one who built
//! it ends up sitting on it. Someone who takes to it leaves a small thing
//! on the plank one day, where the builder would sit.
//!
//! What must stay true:
//! - Nothing is announced. Each turn of work is a walk there by someone
//!   with the time for it, in daylight and dry weather, and can be watched.
//! - The corner is chosen by where the other is actually seen out of doors
//!   (`haunts`), when they are seen anywhere; and the last thing added is
//!   chosen by their own pastime. Nothing else is claimed about why.
//! - The other finds it on their own feet, and whether they sit is theirs.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

/// The system its events are written under: begun, worked, told, found,
/// answered, left, seen.
pub const SYSTEM: &str = "corner";
/// The provider name of a turn of work on a corner.
pub const WORK: &str = "see to a corner";
/// The provider name of the walk to go and look, once told.
pub const LOOK: &str = "go and look at a corner";
/// The provider name of an hour on the seat.
pub const SIT: &str = "sit out at the corner";

/// How long one turn of work takes.
pub const TURN: Minute = 55;
/// How long anyone sits.
const SITTING: Minute = 45;
/// How long someone stands and looks the first time.
const LOOKING: Minute = 30;
/// Corners in the making or made in one settlement.
const PER_TOWN: usize = 4;
/// After one is begun in a settlement, nobody else there begins for this long.
const APART: Minute = 12 * 1440;
/// How long after finishing one before the same hands start another.
const AGAIN: Minute = 45 * 1440;
/// Minutes out of doors in one place before it counts as somewhere they go.
const HABIT: u16 = 6;
/// Sittings before someone who has taken to it leaves something there.
const LEAVES_AT: u16 = 3;
/// The longest walk anyone takes for it.
const FAR: Minute = 50;

/// What a turn of work did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Step {
    /// The growth cut back and stacked to one side.
    Cleared,
    /// Flat stones bedded for a floor.
    Levelled,
    /// A plank set across two stones.
    Seated,
    /// The one thing that says who it is for.
    Finished,
}

impl Step {
    pub const ALL: [Step; 4] = [Step::Cleared, Step::Levelled, Step::Seated, Step::Finished];
}

/// The last thing added, from the other's own pastime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Token {
    /// A forked stick driven in to rest a rod.
    RodRest,
    /// A seed tin nailed to a post.
    SeedTin,
    /// A strip of cloth on a pole, to read the wind by.
    Streamer,
    /// A tub of earth with something planted in it.
    Tub,
    /// A lidded box that keeps a book dry.
    BookBox,
    /// A peg to hang a work bag on, out of the wet.
    BagPeg,
    /// A flat slab at elbow height, to put work down on.
    Slab,
    /// A second, lower seat, for whoever listens.
    SecondSeat,
    /// A wire run up a pole for a set to hear by.
    Aerial,
    /// An upturned drum with a flat top, for a board.
    Board,
    /// A low wall of turf and stones on the weather side.
    Windbreak,
}

impl Token {
    /// From what the other likes to do.
    pub fn of(likes: &str) -> Self {
        match likes {
            "fishing" => Token::RodRest,
            "birding" => Token::SeedTin,
            "kites" | "flying" | "sailing" => Token::Streamer,
            "gardening" => Token::Tub,
            "comics" | "poetry" | "calligraphy" | "sketching" | "painting" | "printing" => Token::BookBox,
            "knitting" | "crochet" | "sewing" | "weaving" => Token::BagPeg,
            "carving" | "sculpture" | "pottery" | "mosaics" => Token::Slab,
            "drumming" | "drums" | "fiddling" | "jazz" | "singing" | "tango" | "dancing" | "theater" => Token::SecondSeat,
            "radio" => Token::Aerial,
            "chess" | "scrabble" | "puzzles" | "billiards" => Token::Board,
            _ => Token::Windbreak,
        }
    }

    /// "with ...": what stands beside the seat.
    pub fn phrase(self) -> &'static str {
        match self {
            Token::RodRest => "a forked stick driven in beside it to rest a rod in",
            Token::SeedTin => "a seed tin nailed to a post beside it",
            Token::Streamer => "a strip of red cloth on a pole to read the wind by",
            Token::Tub => "a tub of earth beside it with nothing in it yet",
            Token::BookBox => "a lidded box under it that would keep a book dry",
            Token::BagPeg => "a peg on a post to hang a work bag out of the wet",
            Token::Slab => "a flat slab at elbow height to put work down on",
            Token::SecondSeat => "a second, lower seat facing it, for whoever listens",
            Token::Aerial => "a wire run up a pole for a set to hear by",
            Token::Board => "an upturned drum in front of it, flat enough for a board",
            Token::Windbreak => "a low wall of turf and stones on the weather side",
        }
    }

    /// What the builder did on the last turn.
    fn deed(self) -> &'static str {
        match self {
            Token::RodRest => "drove a forked stick in beside the seat",
            Token::SeedTin => "nailed a seed tin to a post beside the seat",
            Token::Streamer => "put up a pole with a strip of red cloth on it",
            Token::Tub => "set a tub of earth beside the seat and left it empty",
            Token::BookBox => "fixed a lidded box under the seat",
            Token::BagPeg => "set a post with a peg in it beside the seat",
            Token::Slab => "raised a flat slab to elbow height beside the seat",
            Token::SecondSeat => "set a second, lower seat facing the first",
            Token::Aerial => "ran a wire up a pole beside the seat",
            Token::Board => "rolled an old drum up in front of the seat and stood it on end",
            Token::Windbreak => "built a low wall of turf and stones on the weather side",
        }
    }

    /// What it is for, as the one it was made for would say it.
    fn knew(self) -> &'static str {
        match self {
            Token::RodRest => "fish",
            Token::SeedTin => "watch the birds",
            Token::Streamer => "watch the wind",
            Token::Tub => "can't leave earth alone",
            Token::BookBox => "always have paper on me",
            Token::BagPeg => "never go anywhere without the bag",
            Token::Slab => "need somewhere to put it down",
            Token::SecondSeat => "like someone listening",
            Token::Aerial => "would bring the set",
            Token::Board => "would bring the board",
            Token::Windbreak => "feel the wind on that side",
        }
    }
}

/// What lies between the two, as far as the island knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tie {
    /// They share a home as a couple.
    Partner,
    /// Parent and grown child, either way round.
    Family,
    /// Friends since a day the island recorded.
    Friends,
    /// Friends from before anyone was writing it down.
    OldFriends,
}

/// Small things left on a plank.
pub const LEFT: [&str; 5] = [
    "a white shell",
    "a grey stone with a hole through it",
    "a gull's feather stuck in a crack of the plank",
    "a knot of blue cord",
    "a green glass float no bigger than a plum",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub at: Minute,
    pub step: Step,
    pub event: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub at: Minute,
    pub event: u64,
    /// Whether they sat down on it.
    pub took: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    pub at: Minute,
    pub event: u64,
    /// Index into [`LEFT`].
    pub what: u8,
    /// When the builder came on it, and the event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<(Minute, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nook {
    pub serial: u32,
    /// The outdoor room whose far end it is.
    pub room: Id,
    /// Which of that room's corners.
    pub slot: u8,
    pub by: Id,
    pub whom: Id,
    pub tie: Tie,
    /// The event the tie goes back to, when one was recorded.
    #[serde(default)]
    pub tie_event: u64,
    pub token: Token,
    /// Whether the room was chosen because the other is seen there.
    #[serde(default)]
    pub habit: bool,
    pub begun: Minute,
    pub begun_event: u64,
    #[serde(default)]
    pub turns: Vec<Turn>,
    /// When the builder told the other to go and look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told: Option<(Minute, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<Found>,
    /// The first word between them after it was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered: Option<(Minute, u64)>,
    /// Hours sat there by the one it was made for, and by its builder.
    #[serde(default)]
    pub sat: [u16; 2],
    /// The day each of them last sat there.
    #[serde(default)]
    pub sat_day: [u64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<Left>,
    /// The last event written about it.
    #[serde(default)]
    pub last_event: u64,
}

impl Nook {
    /// The next turn of work, if any is left.
    pub fn next(&self) -> Option<Step> {
        Step::ALL.get(self.turns.len()).copied()
    }

    pub fn done(&self) -> bool {
        self.turns.len() == Step::ALL.len()
    }

    /// How far along it is at a moment, in turns: 2.5 is half way through
    /// the third. A turn in hand grows as it is worked.
    pub fn built(&self, now: f64) -> f32 {
        self.turns
            .iter()
            .map(|t| ((now - t.at as f64) / TURN as f64).clamp(0., 1.) as f32)
            .sum()
    }

    /// The turn being worked at this minute.
    pub fn working(&self, now: Minute) -> Option<Step> {
        self.turns.last().filter(|t| now < t.at + TURN).map(|t| t.step)
    }

    /// Whose seat it has turned out to be.
    pub fn sitter(&self) -> Option<Id> {
        self.found.map(|f| if f.took { self.whom } else { self.by })
    }
}

/// What someone is doing at a corner right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Working(Step),
    Looking,
    Sitting,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Nooks {
    #[serde(default)]
    pub all: Vec<Nook>,
    /// Ten-minute counts of each resident out of doors in a public place.
    #[serde(default)]
    haunts: BTreeMap<Id, BTreeMap<Id, u16>>,
    #[serde(default)]
    next: u32,
}

impl Nooks {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.haunts.is_empty()
    }
}

/// "the far end of North point": where in a room a corner is.
pub fn whereabouts(slot: u8) -> &'static str {
    ["the far end of", "the back of", "the near corner of"][slot as usize % 3]
}

impl Sim {
    /// Every corner anyone has begun, oldest first.
    pub fn nooks(&self) -> &[Nook] {
        &self.s.nooks.all
    }

    /// "the far end of North point".
    pub fn nook_place(&self, n: &Nook) -> String {
        format!("{} {}", whereabouts(n.slot), self.s.data.rooms[n.room].spoken())
    }

    /// A short name for it once it is somebody's: "Liv's seat".
    pub fn nook_name(&self, n: &Nook) -> String {
        let first = |i: Id| self.s.data.people[i].name.split(' ').next().unwrap_or("").to_string();
        match n.found {
            Some(f) if f.took => format!("{}'s seat", first(n.whom)),
            Some(_) => format!("the seat {} built", first(n.by)),
            None if n.done() => format!("a seat at {}", self.nook_place(n)),
            None => format!("a cleared corner at {}", self.nook_place(n)),
        }
    }

    /// What this resident is doing at a corner this minute, and which.
    pub fn nook_part(&self, i: Id) -> Option<(&Nook, Part)> {
        let a = self.get(i);
        if a.act != Personal {
            return None;
        }
        let reason = &a.activity_reason.as_ref()?.reason;
        let now = self.s.clock.now;
        let here = |n: &&Nook| n.room == a.room && (n.by == i || n.whom == i);
        match reason.provider.as_str() {
            WORK => self.s.nooks.all.iter().filter(here).find_map(|n| {
                (n.by == i).then(|| n.working(now)).flatten().map(|step| (n, Part::Working(step)))
            }),
            LOOK => self.s.nooks.all.iter().filter(here).find(|n| n.whom == i).map(|n| (n, Part::Looking)),
            SIT => self.s.nooks.all.iter().filter(here).find(|n| n.done()).map(|n| (n, Part::Sitting)),
            _ => None,
        }
    }

    /// Whether an outdoor room has a corner nobody uses: open ground that
    /// is nobody's workplace and not the middle of town.
    fn has_corner(&self, room: Id) -> bool {
        let d = &self.s.data;
        let r = &d.rooms[room];
        r.outdoor
            && !r.private
            && r.building == "outside"
            && r.ferry.is_none()
            && r.width >= 28.
            && matches!(r.portal, Portal::Path | Portal::Trail)
            && d.center(d.district(room)) != room
            && !d.people.iter().any(|p| p.is_active() && p.job == room)
            && !d.settlements.iter().any(|t| t.harbor.as_deref() == Some(r.key.as_str()))
    }

    /// Whom this resident would do such a thing for: a partner, a parent or
    /// grown child, or the closest friend they have, living in the same
    /// settlement and on good terms.
    fn nook_whom(&self, i: Id) -> Option<(Id, Tie, u64)> {
        let d = &self.s.data;
        let p = &d.people[i];
        let a = self.get(i);
        let grown = |j: Id| {
            self.active_resident(j)
                .is_some_and(|q| q.machine.is_none() && q.born_at.is_none() && q.age >= 16)
                && j < self.agents.len()
        };
        let near = |j: Id| d.district(d.people[j].home) == d.district(p.home);
        let warm = |j: Id| a.bonds.get(&j).is_none_or(|b| b.rift.is_none() && b.feud.is_none() && b.trust >= 0);
        let taken = |j: Id| self.s.nooks.all.iter().any(|n| n.whom == j || (n.by == j && n.whom == i));
        let ok = |j: Id| j != i && grown(j) && near(j) && warm(j) && !taken(j);
        if let Some(j) = a.bonds.iter().find_map(|(&j, b)| {
            b.romance.is_some_and(|r| r.mutual).then_some(j)
        }).filter(|&j| ok(j)) {
            return Some((j, Tie::Partner, 0));
        }
        if let Some(&j) = p.family.parents.iter().find(|&&j| ok(j)) {
            return Some((j, Tie::Family, 0));
        }
        if let Some(j) = (0..self.agents.len()).find(|&j| ok(j) && d.people[j].family.parents.contains(&i)) {
            return Some((j, Tie::Family, 0));
        }
        let made = a
            .bonds
            .iter()
            .filter(|&(&j, b)| b.friends.is_some() && ok(j))
            .max_by_key(|&(&j, b)| (b.trust, std::cmp::Reverse(j)))
            .map(|(&j, b)| (j, Tie::Friends, b.friends.unwrap_or(0)));
        if made.is_some() {
            return made;
        }
        Some(p.friend).filter(|&j| ok(j)).map(|j| (j, Tie::OldFriends, 0))
    }

    /// The corner this resident would pick for that person: where the other
    /// is most seen out of doors, or else the open ground nearest their door.
    fn nook_ground(&self, i: Id, whom: Id) -> Option<(Id, u8, bool)> {
        let d = &self.s.data;
        let town = d.district(d.people[whom].home);
        let free = |room: Id| {
            let used: Vec<u8> = self.s.nooks.all.iter().filter(|n| n.room == room).map(|n| n.slot).collect();
            (0..3u8).find(|s| !used.contains(s))
        };
        let reachable = |room: Id| {
            self.walk_estimate(i, d.people[i].home, room).is_some_and(|w| w <= FAR)
                && self.walk_estimate(whom, d.people[whom].home, room).is_some_and(|w| w <= FAR)
        };
        let rooms: Vec<Id> = (0..d.rooms.len())
            .filter(|&r| d.district(r) == town && self.has_corner(r) && reachable(r))
            .collect();
        if let Some(seen) = self.s.nooks.haunts.get(&whom)
            && let Some((&room, _)) = seen
                .iter()
                .filter(|&(r, &n)| n >= HABIT && rooms.contains(r) && free(*r).is_some())
                .max_by_key(|&(&r, &n)| (n, std::cmp::Reverse(r)))
        {
            return free(room).map(|slot| (room, slot, true));
        }
        rooms
            .into_iter()
            .filter(|&r| free(r).is_some())
            .min_by_key(|&r| (self.walk_estimate(whom, d.people[whom].home, r).unwrap_or(Minute::MAX), r))
            .and_then(|room| free(room).map(|slot| (room, slot, false)))
    }

    /// Dry, light and calm enough to work or sit there, with no snow lying.
    fn nook_weather(&self, room: Id) -> bool {
        self.sitting_sky() && self.snow_cm(self.s.data.rooms[room].z) < 2.
    }

    /// Every ten minutes: who is out of doors where; whether anybody takes
    /// it into their head to begin; and the words that pass once one is done.
    pub(super) fn update_nooks(&mut self) {
        let now = self.s.clock.now;
        if now % 10 != 0 {
            return;
        }
        let d = &self.s.data;
        // Where people are actually seen out of doors, at their ease.
        let mut seen = vec![];
        for i in 0..self.agents.len() {
            let a = self.get(i);
            if matches!(a.act, Personal | Rest | Talk | Eat)
                && d.rooms[a.room].outdoor
                && !d.rooms[a.room].private
                && d.people[i].is_active()
                && d.people[i].machine.is_none()
            {
                seen.push((i, a.room));
            }
        }
        for (i, room) in seen {
            let n = self.s.nooks.haunts.entry(i).or_default().entry(room).or_default();
            *n = n.saturating_add(1);
        }
        self.nook_words();
        // Once a day, mid-morning, a few people look at the weather and at
        // somebody they are fond of.
        if now % 1440 != 10 * 60 {
            return;
        }
        let day = now / 1440;
        for i in 0..self.agents.len().min(ISLAND) {
            let Some(p) = self.active_resident(i) else { continue };
            if p.machine.is_some() || p.born_at.is_some() || p.age < 16 {
                continue;
            }
            // Not everyone is the sort, and nobody is the sort every week:
            // the dutiful and the fond think of it sooner.
            let lean = 40 + (p.duty + p.community).clamp(0, 160) as u64 / 4;
            if draw(self.s.seed, 5200 + i, day) % 1000 >= lean {
                continue;
            }
            let all = &self.s.nooks.all;
            if all.iter().any(|n| n.by == i && (!n.done() || n.turns.last().is_some_and(|t| now < t.at + AGAIN))) {
                continue;
            }
            let town = self.s.data.district(p.home);
            let d = &self.s.data;
            let here = all.iter().filter(|n| d.district(n.room) == town);
            if here.clone().count() >= PER_TOWN || here.clone().any(|n| now < n.begun + APART) {
                continue;
            }
            let Some((whom, tie, tie_event)) = self.nook_whom(i) else { continue };
            let Some((room, slot, habit)) = self.nook_ground(i, whom) else { continue };
            let token = Token::of(&self.s.data.people[whom].likes);
            let serial = self.s.nooks.next;
            self.s.nooks.next += 1;
            let mut nook = Nook {
                serial,
                room,
                slot,
                by: i,
                whom,
                tie,
                tie_event,
                token,
                habit,
                begun: now,
                begun_event: 0,
                turns: vec![],
                told: None,
                found: None,
                answered: None,
                sat: [0; 2],
                sat_day: [u64::MAX; 2],
                left: None,
                last_event: 0,
            };
            let name = self.name(i);
            let detail = format!(
                "{name} had been looking at {} and made up their mind about it. Nobody was told.",
                self.nook_place(&nook)
            );
            let event = self.log_caused(
                i,
                SYSTEM,
                "begun",
                None,
                detail,
                Payload::Nook { serial },
                vec![Cause::recorded(tie_event)],
            );
            nook.begun_event = event;
            nook.last_event = event;
            self.s.nooks.all.push(nook);
        }
    }

    /// The few words that pass: "go and look", and what is said after.
    fn nook_words(&mut self) {
        let now = self.s.clock.now;
        let awake = |sim: &Sim, i: Id| !matches!(sim.get(i).act, Sleep | Travel | Work | Wake);
        for k in 0..self.s.nooks.all.len() {
            let n = &self.s.nooks.all[k];
            let (by, whom, serial) = (n.by, n.whom, n.serial);
            let together = self.get(by).room == self.get(whom).room && awake(self, by) && awake(self, whom);
            let finished = n.turns.last().is_some_and(|t| n.done() && now >= t.at + TURN);
            if !together || !finished || self.active_resident(by).is_none() || self.active_resident(whom).is_none() {
                continue;
            }
            // Not at the corner itself, where there is nothing left to tell.
            let place = self.nook_place(n);
            let (maker, them) = (self.name(by), self.name(whom));
            if n.told.is_none() && self.get(by).room != n.room {
                let pick = draw(self.s.seed, serial as Id, 31) % 3;
                let (ask, answer) = [
                    (format!("When it's dry, go and look at {place}. That's all I'm saying."), "What have you done?"),
                    (format!("There's something at {place} wants looking at. Not urgent. Go by yourself."), "You're being strange. All right."),
                    (format!("Walk out to {place} when you've a minute. You'll see."), "That sounds like work."),
                ][pick as usize]
                    .clone();
                let detail = format!("{maker} told {them} to go and look at {place}, and would not say why. “{ask}” “{answer}”");
                let cause = n.last_event;
                let event = self.log(by, SYSTEM, "told", Some(whom), detail, Payload::Nook { serial }, vec![cause]);
                if let Some(e) = self.s.event_mut(event) {
                    e.said = vec![Line { who: by, text: ask }, Line { who: whom, text: answer.into() }];
                }
                let n = &mut self.s.nooks.all[k];
                n.told = Some((now, event));
                n.last_event = event;
                for x in [by, whom] {
                    self.edit(x).last_chat = now;
                }
                continue;
            }
            let Some(found) = n.found else { continue };
            if n.answered.is_some() || now < found.at + 60 {
                continue;
            }
            let knew = n.token.knew();
            let (said, back) = if found.took {
                [
                    (format!("It's the right height for a tail. How did you know I {knew}?"), "You talk about it enough."),
                    (format!("I sat there till my feet went. Who told you I {knew}?"), "Nobody had to."),
                    ("You never said a word. All those days.".to_string(), "It wouldn't have been the same."),
                ][(draw(self.s.seed, serial as Id, 47) % 3) as usize]
                    .clone()
            } else {
                [
                    ("It's a good seat. I'm just not one for sitting out there.".to_string(), "Then I'll sit on it."),
                    ("I went. It's well made. It's a long way from anybody.".to_string(), "That was the idea. Never mind."),
                ][(draw(self.s.seed, serial as Id, 47) % 2) as usize]
                    .clone()
            };
            let detail = format!("{them} said something to {maker} about the seat at {place}. “{said}” “{back}”");
            let event = self.log(whom, SYSTEM, "answered", Some(by), detail, Payload::Nook { serial }, vec![found.event]);
            if let Some(e) = self.s.event_mut(event) {
                e.said = vec![Line { who: whom, text: said }, Line { who: by, text: back.into() }];
            }
            self.bond_over(whom, by, if found.took { 4 } else { 1 });
            let n = &mut self.s.nooks.all[k];
            n.answered = Some((now, event));
            n.last_event = event;
            for x in [by, whom] {
                self.edit(x).last_chat = now;
            }
        }
    }

    /// What this resident might walk out to a corner for now: the room,
    /// which of the three reasons, the walk and what it is worth.
    pub(crate) fn nook_offers(&self, i: Id) -> Vec<(Id, &'static str, Minute, i32)> {
        let now = self.s.clock.now;
        let day = now / 1440;
        let a = self.get(i);
        let d = &self.s.data;
        let mut out = vec![];
        for n in &self.s.nooks.all {
            if (n.by != i && n.whom != i) || d.district(n.room) != d.district(a.room) || !self.nook_weather(n.room) {
                continue;
            }
            let walk = |sim: &Sim| if a.room == n.room { Some(0) } else { sim.walk_estimate(i, a.room, n.room) };
            let trust = a.bonds.get(&if n.by == i { n.whom } else { n.by }).map_or(0, |b| b.trust.clamp(0, 40));
            if n.by == i && !n.done() {
                // One turn a day, and not two days running unless it is nearly done.
                if n.turns.last().is_some_and(|t| t.at / 1440 == day) || n.begun / 1440 == day && now % 1440 < 12 * 60 {
                    continue;
                }
                let Some(w) = walk(self).filter(|&w| w <= FAR) else { continue };
                out.push((n.room, WORK, w, 112 + trust / 2));
                continue;
            }
            if n.whom == i && n.found.is_none() {
                if let Some((told, _)) = n.told
                    && now >= told + 30
                    && let Some(w) = walk(self).filter(|&w| w <= FAR)
                {
                    out.push((n.room, LOOK, w, 116 + trust / 2));
                }
                continue;
            }
            let Some(found) = n.found else { continue };
            let side = usize::from(n.by == i);
            if n.sat_day[side] == day || !self.hardy_enough(i) || found.at / 1440 == day {
                continue;
            }
            // Whoever it turned out to suit is there most fair days; the
            // other comes by now and then.
            let theirs = n.sitter() == Some(i);
            if !theirs && !found.took {
                continue;
            }
            let often = if theirs { 2 } else { 5 };
            if draw(self.s.seed, 6100 + i, day) % often != 0 {
                continue;
            }
            let Some(w) = walk(self).filter(|&w| w <= FAR) else { continue };
            out.push((n.room, SIT, w, if theirs { 96 } else { 84 }));
        }
        out
    }

    /// Someone has arrived at a corner to work, to look, or to sit.
    pub(super) fn finish_nook(&mut self, i: Id, plan: &Plan) -> bool {
        let Some(provider) = plan.why.as_ref().map(|why| why.provider.clone()) else {
            return false;
        };
        if ![WORK, LOOK, SIT].contains(&provider.as_str()) {
            return false;
        }
        let here = self.get(i).room;
        let now = self.s.clock.now;
        let day = now / 1440;
        let found = self.s.nooks.all.iter().position(|n| {
            n.room == here
                && match provider.as_str() {
                    WORK => n.by == i && !n.done() && n.turns.last().is_none_or(|t| t.at / 1440 != day),
                    LOOK => n.whom == i && n.found.is_none() && n.done(),
                    _ => (n.by == i || n.whom == i) && n.found.is_some(),
                }
        });
        let Some(k) = found.filter(|_| self.nook_weather(here)) else {
            // The weather turned on the way, or there was nothing to do after all.
            self.start(i, Wait, here, 5);
            return true;
        };
        let minutes = match provider.as_str() {
            WORK => TURN,
            LOOK => LOOKING,
            _ => SITTING,
        };
        self.start(i, Personal, here, minutes);
        let agent = self.edit(i);
        agent.session = None;
        agent.activity_reason = plan.why.clone().map(|reason| ActivityReason {
            hall_chair: None,
            act: Personal,
            start: agent.start,
            reason,
        });
        let n = self.s.nooks.all[k].clone();
        let place = self.nook_place(&n);
        let name = self.name(i);
        let serial = n.serial;
        match provider.as_str() {
            WORK => {
                let step = n.next().unwrap_or(Step::Finished);
                let nth = n.turns.len();
                let again = ["", "went back to", "was out again at", "went out once more to"][nth.min(3)];
                let detail = match step {
                    Step::Cleared => format!("{name} went out to {place} with a hook and cut the growth back to the ground, and stacked it to one side."),
                    Step::Levelled => format!("{name} {again} {place} and bedded flat stones where the growth had been, until they did not rock."),
                    Step::Seated => format!("{name} {again} {place} with a plank and set it across two stones. No back to it."),
                    Step::Finished => format!("{name} {again} {place} and {}. Then {name} sat on the plank for a minute to try it.", n.token.deed()),
                };
                let event = self.log(i, SYSTEM, "worked", None, detail, Payload::Nook { serial }, vec![n.last_event]);
                let n = &mut self.s.nooks.all[k];
                n.turns.push(Turn { at: now, step, event });
                n.last_event = event;
                let a = self.edit(i);
                a.mood = (a.mood + 3).min(100);
            }
            LOOK => {
                let whom = &self.s.data.people[i];
                let seen = self.s.nooks.haunts.get(&i).and_then(|h| h.get(&here)).copied().unwrap_or(0);
                let trust = self.get(i).bonds.get(&n.by).map_or(0, |b| b.trust.clamp(-10, 40));
                // A sociable soul finds it a long way from anybody; someone
                // who is out there anyway, or who thinks the world of the
                // builder, sits down.
                let pull = trust / 2 + i32::from(seen.min(30)) + (draw(self.s.seed, i, 7700 + serial as u64) % 30) as i32;
                let took = pull + 55 >= whom.social;
                let maker = self.name(n.by);
                let detail = if took {
                    format!(
                        "{name} walked out to {place} and found a plank seat on bedded stones, with {}. {name} sat down on it and stayed.",
                        n.token.phrase()
                    )
                } else {
                    format!(
                        "{name} walked out to {place} and found a plank seat on bedded stones, with {}. {name} looked at it for some time, did not sit, and went back to where the people were.",
                        n.token.phrase()
                    )
                };
                let event = self.log(i, SYSTEM, "found", Some(n.by), detail, Payload::Nook { serial }, vec![n.last_event]);
                self.remember(i, event, format!("{maker} made me a seat at {place} and never said."));
                self.remember(n.by, event, if took {
                    format!("{name} sat down on the seat I made at {place}.")
                } else {
                    format!("{name} looked at the seat I made at {place} and did not sit.")
                });
                self.bond_over(i, n.by, if took { 5 } else { 2 });
                let a = self.edit(i);
                a.mood = (a.mood + if took { 12 } else { 4 }).min(100);
                let n = &mut self.s.nooks.all[k];
                n.found = Some(Found { at: now, event, took });
                n.last_event = event;
            }
            _ => {
                let side = usize::from(n.by == i);
                {
                    let n = &mut self.s.nooks.all[k];
                    n.sat[side] = n.sat[side].saturating_add(1);
                    n.sat_day[side] = day;
                }
                let a = self.edit(i);
                a.mood = (a.mood + 4).min(100);
                let took = n.found.is_some_and(|f| f.took);
                // Someone who has taken to it leaves a small thing where
                // the builder would sit.
                if side == 0 && took && n.left.is_none() && n.sat[0] + 1 >= LEAVES_AT {
                    let what = (draw(self.s.seed, serial as Id, 91) % LEFT.len() as u64) as u8;
                    let maker = self.name(n.by);
                    let detail = format!(
                        "{name} left {} on the plank at {place}, at the end {maker} would sit.",
                        LEFT[what as usize]
                    );
                    let event = self.log(i, SYSTEM, "left", Some(n.by), detail, Payload::Nook { serial }, vec![n.last_event]);
                    let n = &mut self.s.nooks.all[k];
                    n.left = Some(Left { at: now, event, what, seen: None });
                    n.last_event = event;
                } else if side == 1 && let Some(left) = n.left.filter(|l| l.seen.is_none()) {
                    let them = self.name(n.whom);
                    let detail = format!(
                        "{name} came out to {place} and found {} on the plank. {name} knew who sits there. It was left where it lay.",
                        LEFT[left.what as usize]
                    );
                    let event = self.log(i, SYSTEM, "seen", Some(n.whom), detail, Payload::Nook { serial }, vec![left.event]);
                    self.remember(i, event, format!("{them} left me {} on the seat.", LEFT[left.what as usize]));
                    self.bond_over(i, n.whom, 3);
                    let n = &mut self.s.nooks.all[k];
                    if let Some(l) = &mut n.left {
                        l.seen = Some((now, event));
                    }
                    n.last_event = event;
                }
            }
        }
        true
    }

    /// The Chronicle's account of each corner, as far as it has got.
    pub fn nook_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        let first = |i: Id| d.people[i].name.split(' ').next().unwrap_or("").to_string();
        self.s
            .nooks
            .all
            .iter()
            .filter(|n| !n.turns.is_empty())
            .filter_map(|n| {
                let (by, whom) = (d.people[n.by].name.as_str(), d.people[n.whom].name.as_str());
                let place = self.nook_place(n);
                let mut cited = vec![n.begun_event];
                let days = n.turns.last().map_or(1, |t| t.at / 1440 - n.turns[0].at / 1440 + 1);
                let mut story = String::new();
                let who_for = match n.tie {
                    Tie::Partner => format!("{whom}, who shares the house"),
                    Tie::Family => format!("{whom}, who is family"),
                    Tie::Friends => format!("{whom}, a friend"),
                    Tie::OldFriends => format!("{whom}, a friend from long before"),
                };
                for t in &n.turns {
                    cited.push(t.event);
                }
                let headline;
                if !n.done() {
                    headline = format!("Somebody is clearing {place}");
                    write!(
                        story,
                        "{by} has been out at {place} {}, saying nothing to anyone. So far: {}.",
                        match n.turns.len() {
                            1 => "once".to_string(),
                            k => format!("{k} times"),
                        },
                        match n.turns.len() {
                            1 => "the growth cut back and stacked",
                            2 => "the growth cut back, and flat stones bedded where it was",
                            _ => "the growth cut back, stones bedded, and a plank set across two of them, with no back",
                        }
                    )
                    .unwrap();
                    if n.habit {
                        write!(story, " {whom} is out that way most fair days.").unwrap();
                    }
                } else {
                    write!(
                        story,
                        "Over {} {by} cut back the growth at {place}, bedded stones, set a plank across two of them and {}. It was for {who_for}.",
                        match days {
                            0 | 1 => "one day".to_string(),
                            k => format!("{k} days"),
                        },
                        n.token.deed()
                    )
                    .unwrap();
                    if n.habit {
                        write!(story, " {} is out that way most fair days.", first(n.whom)).unwrap();
                    }
                    headline = match (n.found, n.left) {
                        (None, _) => format!("{} built a seat and told nobody", first(n.by)),
                        (Some(f), None) if f.took => format!("{} has a seat at {}", first(n.whom), d.rooms[n.room].spoken()),
                        (Some(_), None) => format!("{} built a seat {} does not sit on", first(n.by), first(n.whom)),
                        (Some(_), Some(_)) => format!("Something was left on {}'s seat", first(n.whom)),
                    };
                }
                let said = |event: u64, story: &mut String| {
                    for line in self.s.event(event).map(|e| e.said.as_slice()).unwrap_or_default() {
                        write!(story, " “{}”", line.text).unwrap();
                    }
                };
                if let Some((_, event)) = n.told {
                    cited.push(event);
                    write!(story, " {} said only to go and look.", first(n.by)).unwrap();
                    said(event, &mut story);
                }
                if let Some(f) = n.found {
                    cited.push(f.event);
                    if f.took {
                        write!(story, " {} went, and sat down on it.", first(n.whom)).unwrap();
                    } else {
                        write!(story, " {} went, looked at it for some time, and did not sit.", first(n.whom)).unwrap();
                    }
                }
                if let Some((_, event)) = n.answered {
                    cited.push(event);
                    said(event, &mut story);
                }
                if n.found.is_some() {
                    let (theirs, makers) = (n.sat[0], n.sat[1]);
                    let times = |k: u16| match k {
                        1 => "once".to_string(),
                        k => format!("{k} times"),
                    };
                    match (theirs, makers) {
                        (0, 0) => {}
                        (t, 0) => write!(story, " {} has been out there {} since.", first(n.whom), times(t)).unwrap(),
                        (0, m) if !n.found.is_some_and(|f| f.took) => write!(story, " {} sits there instead: {} since.", first(n.by), times(m)).unwrap(),
                        (0, m) => write!(story, " {} has sat there {} since. {} has not been back.", first(n.by), times(m), first(n.whom)).unwrap(),
                        (t, m) => write!(story, " {} has been out there {} since, and {} {}.", first(n.whom), times(t), first(n.by), times(m)).unwrap(),
                    }
                }
                if let Some(l) = n.left {
                    cited.push(l.event);
                    write!(story, " One afternoon {} left {} on the plank, at the end {} would sit.", first(n.whom), LEFT[l.what as usize], first(n.by)).unwrap();
                    if let Some((_, event)) = l.seen {
                        cited.push(event);
                        write!(story, " {} found it and left it where it lay.", first(n.by)).unwrap();
                    }
                }
                if !needle.is_empty()
                    && !story.to_lowercase().contains(needle)
                    && !headline.to_lowercase().contains(needle)
                {
                    return None;
                }
                cited.retain(|&e| e > 0);
                let last = *cited.iter().max()?;
                let at = [
                    n.turns.last().map(|t| t.at),
                    n.told.map(|t| t.0),
                    n.found.map(|f| f.at),
                    n.answered.map(|t| t.0),
                    n.left.map(|l| l.at),
                    n.left.and_then(|l| l.seen).map(|s| s.0),
                ]
                .into_iter()
                .flatten()
                .max()
                .unwrap_or(n.begun);
                // Until it is found the Chronicle does not say who it is for,
                // unless the reader has worked it out: the builder is named.
                let people = if n.done() { vec![n.by, n.whom] } else { vec![n.by] };
                Some(Told {
                    opening: n.begun_event,
                    last,
                    day: at / 1440,
                    category: "Places",
                    headline,
                    story,
                    cited,
                    people,
                    rooms: vec![n.room],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_thing_added_comes_from_their_pastime() {
        assert_eq!(Token::of("fishing"), Token::RodRest);
        assert_eq!(Token::of("poetry"), Token::BookBox);
        assert_eq!(Token::of("static"), Token::Windbreak);
        for likes in ["fishing", "birding", "kites", "gardening", "comics", "knitting", "carving", "jazz", "radio", "chess", ""] {
            let t = Token::of(likes);
            assert!(!t.phrase().is_empty() && !t.deed().is_empty() && !t.knew().is_empty());
        }
    }

    #[test]
    fn a_corner_grows_a_turn_at_a_time() {
        let mut n = Nook {
            serial: 0,
            room: 0,
            slot: 0,
            by: 0,
            whom: 1,
            tie: Tie::Friends,
            tie_event: 0,
            token: Token::RodRest,
            habit: false,
            begun: 0,
            begun_event: 1,
            turns: vec![],
            told: None,
            found: None,
            answered: None,
            sat: [0; 2],
            sat_day: [u64::MAX; 2],
            left: None,
            last_event: 1,
        };
        assert_eq!(n.next(), Some(Step::Cleared));
        n.turns.push(Turn { at: 100, step: Step::Cleared, event: 2 });
        assert_eq!(n.working(120), Some(Step::Cleared));
        assert_eq!(n.working(100 + TURN), None);
        assert!((n.built(100. + TURN as f64 / 2.) - 0.5).abs() < 1e-3);
        for (k, step) in Step::ALL.into_iter().enumerate().skip(1) {
            n.turns.push(Turn { at: 100 + 1440 * k as u64, step, event: 2 + k as u64 });
        }
        assert!(n.done() && n.next().is_none());
        assert_eq!(n.sitter(), None);
        n.found = Some(Found { at: 9000, event: 9, took: false });
        assert_eq!(n.sitter(), Some(0));
    }

    /// The first fortnight on the big island: corners are begun, worked a
    /// turn at a time in daylight by people off shift, finished and found.
    #[test]
    fn corners_are_made_found_and_sat_on() {
        let mut sim = Sim::new(42, ISLAND);
        let start = 0;
        let (mut working, mut seen) = (0, 0);
        for step in 1..=(14 * 48) {
            sim.advance(start + step * 30);
            let now = sim.s.clock.now;
            // Whoever is on a turn of work can be seen at it.
            for n in sim.nooks() {
                if let Some(step) = n.working(now) {
                    working += 1;
                    if sim.nook_part(n.by).is_some_and(|(m, part)| m.serial == n.serial && part == Part::Working(step)) {
                        seen += 1;
                    }
                }
            }
        }
        assert!(working > 0 && seen * 10 >= working * 9, "{seen} of {working} turns could be watched");
        let all = sim.nooks();
        assert!(all.len() >= 3, "only {} corners begun", all.len());
        let done: Vec<&Nook> = all.iter().filter(|n| n.done()).collect();
        assert!(!done.is_empty(), "no corner was finished in a fortnight");
        for n in all {
            assert_ne!(n.by, n.whom);
            assert!(sim.has_corner(n.room));
            for pair in n.turns.windows(2) {
                assert!(pair[1].at / 1440 > pair[0].at / 1440, "two turns in one day");
                assert!(pair[1].step > pair[0].step);
            }
            for t in &n.turns {
                assert!((7 * 60..22 * 60).contains(&(t.at % 1440)), "worked in the dark");
            }
            if let Some(f) = n.found {
                assert!(n.told.is_some_and(|(at, _)| at < f.at));
            }
        }
        assert!(done.iter().any(|n| n.found.is_some()), "nobody went to look");
        let told = sim.nook_told("");
        assert!(told.iter().all(|t| t.category == "Places" && !t.cited.is_empty()));
        assert!(!told.is_empty());
    }

    /// A reading aid: `cargo test --release -p sim_core nook::tests::roll_call -- --ignored --nocapture`.
    #[test]
    #[ignore = "reading aid: every corner over six weeks from a chosen day"]
    fn roll_call() {
        let from: u64 = std::env::var("NOOK_FROM").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        let days: u64 = std::env::var("NOOK_DAYS").ok().and_then(|s| s.parse().ok()).unwrap_or(42);
        // The roster the game itself opens on.
        let mut sim = Sim::new(42, EVERYONE);
        let start = from * 1440;
        sim.s.clock.now = start;
        let mut seen = 0;
        let mut sitting: BTreeMap<Id, Minute> = BTreeMap::new();
        for step in 1..=(days * 144) {
            sim.advance(start + step * 10);
            for e in sim.s.events.iter().filter(|e| e.id > seen && matches!(e.payload, Payload::Nook { .. })) {
                println!("d{} {:02}:{:02} (minute {}) {}", e.time / 1440 + 1, e.time % 1440 / 60, e.time % 60, e.time, e.detail);
            }
            seen = sim.s.events.back().map_or(seen, |e| e.id);
            // Who is out on a seat, and since when: where to point a camera.
            let now = sim.s.clock.now;
            let out: Vec<Id> = sim
                .nooks()
                .iter()
                .flat_map(|n| [n.by, n.whom])
                .filter(|&i| matches!(sim.nook_part(i), Some((_, Part::Sitting))))
                .collect();
            for &i in &out {
                if sitting.insert(i, now).is_none() {
                    let room = sim.get(i).room;
                    println!(
                        "d{} {:02}:{:02} (minute {now}) {} is sitting out at {}",
                        now / 1440 + 1,
                        now % 1440 / 60,
                        now % 60,
                        sim.name(i),
                        sim.s.data.rooms[room].name
                    );
                }
            }
            sitting.retain(|i, _| out.contains(i));
        }
        for t in sim.nook_told("") {
            println!("\n[{}] {}\n{}", t.day + 1, t.headline, t.story);
        }
    }
}
