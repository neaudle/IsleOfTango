//! Lost and found: one ordinary thing of a resident's own, left on a public
//! table, found by someone else and brought back to them.
//!
//! The owner sets the thing down at a counter's table while they eat; the
//! residents in the room see them do it. A diner who knows the owner
//! can call out a reminder when they see them leave.
//! Otherwise it is left lying there, and nobody - not even the owner - knows
//! where it is (the thing's `handler` is cleared). The next resident with a
//! hand free who stops in that room picks it up. The finder does not read the
//! owner off the thing: they ask the people they talk to, and only someone who
//! saw it set down or the owner can name whose it is. The owner can also
//! go back and leave word at the counter for a finder who returns. The
//! finder gives it to the named owner in conversation, or, when the owner is
//! not met in time, leaves it on the shelf at a counter for them. Only the
//! named owner can have it from the finder or take it off that shelf.
//!
//! The thing keeps its serial throughout; every move is an ordinary custody
//! change (`objects.rs`) with its own object event, and each stage of the
//! story is a `lost` event whose parents are the stage before and the move.
//!
//! A finder nobody could tell whose the thing was usually leaves it at a
//! counter. A finder with little sense of duty to the island (`duty` and
//! `community` together below `KEEPS_BELOW`) keeps it instead. That is the
//! island's one real taking: the thing stays in their hands, still owned by
//! the person who lost it, and the residents who saw them pick it up are
//! recorded.
use super::*;
use crate::things::Handled;

/// Chance in a hundred that an owner sitting down at a busy table sets their
/// own thing down beside them.
const SET_DOWN_PCT: u64 = 12;
/// Give a breakfast find a chance to outlast the finder's own shift
/// and come back in person, up to the next day's breakfast.
const HOLD_FOR_OWNER: Minute = 1440;
/// How long the finder asks around before leaving an unnamed thing at a
/// counter for whoever lost it.
const ASK_AROUND: Minute = 2 * 1440;
/// Quiet after a story closes, before another thing can be set down.
const QUIET: Minute = 1440;
/// A finder whose `duty` and `community` add up to less than this keeps an
/// unclaimed find rather than leaving it at a counter. Read from temperament,
/// never from who the resident is.
pub(super) const KEEPS_BELOW: i32 = 60;
/// Give the owner a full week of shifts and days off to meet either helper.
pub(super) const THANK_FINDER: &str = "thank a finder";
const THANKS_EXPIRES: Minute = 7 * 1440;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct PendingThanks {
    owner: Id,
    #[serde(rename = "finder")]
    helper: Id,
    #[serde(default)]
    witness: bool,
    room: Id,
    at: Minute,
    origin: u64,
    thing: u32,
}

/// Where the story of one lost thing has got to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindStage {
    /// Lying beside its owner at the table, in sight of others there.
    OnTable,
    /// Left behind: lying in the venue, and nobody knows it is there.
    Lost,
    /// In the finder's hands.
    Found,
    /// On a counter's shelf, kept for its owner.
    Shelved,
    /// Back with its owner, and how.
    Closed(FindEnd),
}

/// How a story ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindEnd {
    /// Someone who saw it called out before the owner left.
    Reminded,
    /// The owner came back and found it where they left it.
    Recovered,
    /// The finder handed it back.
    Returned,
    /// The owner took it off the counter's shelf.
    Collected,
    /// The thing went out of the story (worn out, moved by other hands).
    Gone,
    /// The finder kept it for themselves; the owner still goes without.
    Kept,
}

/// One stage of the story, for events.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindMoment {
    SetDown,
    Reminded,
    LeftBehind,
    Noticed,
    LeftWord,
    ReadNote,
    Asked,
    Named,
    Refused,
    Returned,
    Shelved,
    Collected,
    Recovered,
    Kept,
}

impl FindMoment {
    fn kind(self) -> &'static str {
        match self {
            FindMoment::SetDown => "set down",
            FindMoment::Reminded => "reminded",
            FindMoment::LeftBehind => "left behind",
            FindMoment::LeftWord => "left word",
            FindMoment::ReadNote => "read note",
            FindMoment::Noticed => "noticed",
            FindMoment::Asked => "asked",
            FindMoment::Named => "named",
            FindMoment::Refused => "refused",
            FindMoment::Returned => "returned",
            FindMoment::Shelved => "shelved",
            FindMoment::Collected => "collected",
            FindMoment::Recovered => "recovered",
            FindMoment::Kept => "kept",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum CounterNote {
    Posted(u64),
    Read,
}

/// One lost thing and everyone in its story.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LostFind {
    pub thing: u32,
    /// The owner: the thing's own `Owner::Person`, never told to the finder.
    pub owner: Id,
    /// The public room with a counter where it was set down.
    pub venue: Id,
    pub stage: FindStage,
    /// Residents who saw the owner with it on the table.
    pub seen: Vec<Id>,
    pub finder: Option<Id>,
    /// Residents the finder has asked who did not know.
    pub asked: Vec<Id>,
    /// Who named the owner to the finder (the finder themselves if they saw
    /// it set down, the owner if they recognised it).
    pub named_by: Option<Id>,
    /// The counter shelf it was left on, by container ordinal.
    pub shelf: Option<Id>,
    /// The minute the finder picked it up.
    pub found_at: Minute,
    /// The minute the owner was named.
    pub named_at: Minute,
    /// The latest stage's event: the next stage's parent.
    pub last: u64,
    /// Every stage's event, in order.
    pub events: Vec<u64>,
    /// The minute the finder was last back at the venue, asking.
    #[serde(default)]
    pub at_venue: Minute,
    /// When the owner walked away, regardless of when a finder arrived.
    #[serde(default)]
    pub left_at: Minute,
    /// A signed description left by the owner at the original counter.
    #[serde(default)]
    notice: Option<CounterNote>,
    /// The minute the story ended.
    pub closed_at: Minute,
    /// The event in which the owner was named: the witness's evidence the
    /// hand-back stands on. Zero in older saves and before anyone named them.
    #[serde(default)]
    pub named_event: u64,
}

impl LostFind {
    pub(super) fn read_notice(&self) -> bool {
        self.notice == Some(CounterNote::Read)
    }

    fn witness(&self) -> Option<Id> {
        self.named_by.filter(|&w| w != self.owner && Some(w) != self.finder)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct LostAndFound {
    /// The story in progress, if any.
    open: Option<LostFind>,
    /// The story that ended most recently.
    last: Option<LostFind>,
    /// No new thing is set down before this minute.
    quiet_until: Minute,
    // Thanks can outlive the search and overlap with later losses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pending_thanks: Vec<PendingThanks>,
}

impl LostAndFound {
    pub(super) fn is_empty(&self) -> bool {
        self.open.is_none() && self.last.is_none() && self.quiet_until == 0 && self.pending_thanks.is_empty()
    }
}

impl Sim {
    /// The lost thing being followed now, or else the last one whose story ended.
    pub fn lost_find(&self) -> Option<&LostFind> {
        self.s.lost.open.as_ref().or(self.s.lost.last.as_ref())
    }

    pub(super) fn expire_lost_thanks(&mut self) {
        let now = self.s.clock.now;
        self.s.lost.pending_thanks.retain(|v| now.saturating_sub(v.at) < THANKS_EXPIRES);
    }

    /// A name left at the counter gives no hint of where to find the person.
    /// Wait until they actually meet, and respect the usual limits on talk.
    pub(super) fn lost_thanks_offer(&self, i: Id) -> Option<(Id, Id)> {
        let a = self.get(i);
        self.s.lost.pending_thanks.iter().find(|v| {
            v.owner == i
                && self.s.clock.now >= a.last_chat + 60
                && self.present[a.room].contains(&v.helper)
                && self.available(v.helper)
        }).map(|v| (a.room, v.helper))
    }

    pub(super) fn lost_thanks_reason(&self, i: Id, plan: &Plan) -> Option<Cause> {
        if plan.why.as_ref()?.provider != THANK_FINDER {
            return None;
        }
        let visit = self.s.lost.pending_thanks.iter()
            .find(|v| v.owner == i && plan.peer == Some(v.helper))?;
        Some(Cause::new(visit.origin, Why::Answers)
            .who(visit.helper)
            .place(visit.room)
            .thing(visit.thing))
    }

    fn thank_helper(&mut self, i: Id, j: Id, conversation: u64) {
        let pending = &mut self.s.lost.pending_thanks;
        let Some(index) = pending.iter().position(|v| {
            (v.owner, v.helper) == (i, j) || (v.owner, v.helper) == (j, i)
        }) else {
            return;
        };
        let visit = pending.remove(index);
        let (owner, helper) = (visit.owner, visit.helper);
        let mut answers = Cause::new(visit.origin, Why::Answers)
            .who(helper)
            .place(visit.room)
            .thing(visit.thing);
        answers.at = Some(visit.at);
        let what = self.thing(visit.thing)
            .map_or_else(|| "belongings".into(), |r| r.name);
        let (kind, reason) = if visit.witness {
            ("thanked witness", format!("recognizing their {what}"))
        } else {
            ("thanked", format!("getting their {what} back to them"))
        };
        let note = format!("{} thanked {} for {reason}", self.who(owner), self.who(helper));
        let event = self.log_caused(
            owner,
            "lost",
            kind,
            Some(helper),
            note.clone(),
            Payload::ReturnThanks { origin: visit.origin, thanked: true },
            vec![answers, Cause::new(conversation, Why::Talk)],
        );
        self.remember(helper, event, note);
    }

    fn venue_ok(&self, room: Id) -> bool {
        let venue = &self.s.data.rooms[room];
        venue.rule() == Entry::Public
            && !venue.private
            && self.s.data.index.counters[room].is_some()
    }

    /// A shelf at a counter where a found thing can be left: a public room with
    /// meal service and a storage shelf with space. Pantries are for food.
    fn lost_shelf(&self, room: Id, item: Id) -> Option<Id> {
        if !self.venue_ok(room) {
            return None;
        }
        let mut shelves = self.cabinets(room);
        shelves.sort_by_key(|&c| self.s.data.containers[c].key.contains("pantry"));
        shelves
            .into_iter()
            .find(|&c| self.container_room_for(c, Some(item)) > 0)
    }

    /// The thing a resident might set down: their own, in their hands, bound
    /// to nothing else.
    fn own_loose_thing(&self, i: Id) -> Option<u32> {
        let a = self.get(i);
        self.carried_things(i).into_iter().find(|&t| {
            self.thing(t).is_some_and(|r| {
                r.owner == Owner::Person(i) && r.loan.is_none() && r.item.is_some() && r.left > 0
            }) && !self.spoken_for(t)
                && a.repair_ask.as_ref().is_none_or(|ask| ask.thing != t)
                && a.repair_job.is_none_or(|job| job.thing != t)
                && a.workshop_task.is_none_or(|task| task.thing != t)
        })
    }

    fn log_lost(
        &mut self,
        actor: Id,
        peer: Option<Id>,
        moment: FindMoment,
        detail: String,
        custody: Option<u64>,
    ) -> u64 {
        let f = self.s.lost.open.clone().expect("an open lost thing");
        let witness = f.witness();
        // Each stage stands on the one before it and on the move or the
        // conversation it happened in; a hand-back the owner was named for by
        // someone who saw the thing set down also stands on that naming.
        let mut causes = vec![];
        if f.last > 0 {
            causes.push(
                Cause::new(f.last, Why::Follows)
                    .thing(f.thing)
                    .place(f.venue),
            );
        }
        if moment == FindMoment::ReadNote
            && let Some(CounterNote::Posted(note)) = f.notice
            && note != f.last
        {
            causes.push(Cause::new(note, Why::Answers).who(f.owner).place(f.venue).thing(f.thing));
        }
        if let Some(c) = custody {
            causes.push(match moment {
                FindMoment::Named | FindMoment::Asked => Cause::new(c, Why::Talk).who(peer),
                _ => Cause::new(c, Why::Custody).thing(f.thing).who(actor),
            });
        }
        if matches!(moment, FindMoment::Returned | FindMoment::Collected)
            && let Some(w) = witness
            && f.named_event > 0
        {
            let seen = Cause::new(f.named_event, Why::Witnessed)
                .who(w)
                .place(f.venue)
                .thing(f.thing);
            match causes.iter_mut().find(|c| c.event == f.named_event) {
                Some(c) => *c = seen,
                None => causes.push(seen),
            }
        }
        let id = self.log_caused(
            actor,
            "lost",
            moment.kind(),
            peer,
            detail,
            Payload::LostFound {
                thing: f.thing,
                owner: f.owner,
                venue: f.venue,
                moment,
                finder: f.finder,
                witness,
                shelf: f.shelf,
            },
            causes,
        );
        let open = self.s.lost.open.as_mut().unwrap();
        open.last = id;
        open.events.push(id);
        if matches!(moment, FindMoment::Named | FindMoment::ReadNote) {
            open.named_event = id;
        }
        id
    }

    fn close_lost(&mut self, end: FindEnd) {
        let now = self.s.clock.now;
        if let Some(mut f) = self.s.lost.open.take() {
            f.stage = FindStage::Closed(end);
            f.closed_at = now;
            self.s.lost.last = Some(f);
        }
        self.s.lost.quiet_until = now + QUIET;
    }

    /// The last custody event logged: the object event a move just wrote.
    fn last_event(&self) -> Option<u64> {
        self.s.events.back().map(|e| e.id)
    }

    fn who(&self, i: Id) -> String {
        self.s.data.people[i].name.clone()
    }

    /// An owner sitting down to a counter meal may set their own thing down
    /// beside them, in sight of the others at the tables.
    pub(super) fn maybe_set_down(&mut self, i: Id, room: Id) {
        let now = self.s.clock.now;
        if self.s.lost.open.is_some()
            || now < self.s.lost.quiet_until
            || self.s.data.people[i].machine.is_some()
            || !self.venue_ok(room)
        {
            return;
        }
        let seen: Vec<Id> = self.present[room]
            .iter()
            .copied()
            .filter(|&j| j != i && self.can_see_table(j))
            .collect();
        if seen.is_empty() {
            return;
        }
        let Some(thing) = self.own_loose_thing(i) else {
            return;
        };
        if draw(self.s.seed, i, now * 3 + 41) % 100 >= SET_DOWN_PCT || !self.set_down(i, thing) {
            return;
        }
        let custody = self.last_event();
        self.s.lost.open = Some(LostFind {
            thing,
            owner: i,
            venue: room,
            stage: FindStage::OnTable,
            seen,
            finder: None,
            asked: vec![],
            named_by: None,
            shelf: None,
            found_at: 0,
            named_at: 0,
            last: 0,
            events: vec![],
            at_venue: 0,
            notice: None,
            left_at: 0,
            closed_at: 0,
            named_event: 0,
        });
        let note = format!(
            "{} set their {} down on a table at {}",
            self.who(i),
            self.things.name(thing),
            self.s.data.rooms[room].spoken()
        );
        self.log_lost(i, None, FindMoment::SetDown, note, custody);
    }

    // Travellers remain in their origin's occupancy set until
    // arrival. They cannot see a table in the room they have already left.
    fn can_see_table(&self, i: Id) -> bool {
        let a = self.get(i);
        self.s.data.people[i].machine.is_none()
            && a.act != Sleep
            && (a.act != Travel || a.room == a.target)
    }

    /// The owner is leaving. A witness still at the tables can call out.
    /// Otherwise the thing stays behind and its handler is cleared.
    pub(super) fn leaving_table(&mut self, i: Id, room: Id) {
        let Some(f) = self.s.lost.open.clone() else {
            return;
        };
        if f.owner != i || f.venue != room || f.stage != FindStage::OnTable {
            return;
        }
        if self.thing(f.thing).map(|r| r.place) != Some(Place::Room(room)) {
            return self.close_lost(FindEnd::Gone);
        }
        let caller = f.seen.iter().copied().find(|&j| {
            // A familiar face getting up catches a diner's attention.
            // Strangers can still recognise the owner if asked later.
            self.present[room].contains(&j)
                && self.can_see_table(j)
                && self.get(j).seat.is_some()
                && self.get(j).bonds.get(&i)
                    .is_some_and(|b| b.familiar > 0 && b.rift.is_none())
        });
        let what = self.things.name(f.thing);
        if let Some(j) = caller
            && self.pick_up(i, f.thing)
        {
            let custody = self.last_event();
            let note = format!(
                "{} called after {} to take the {what} they had left on the table",
                self.who(j),
                self.who(i)
            );
            self.log_lost(j, Some(i), FindMoment::Reminded, note, custody);
            return self.close_lost(FindEnd::Reminded);
        }
        self.things.set::<Handled>(f.thing, |h| h.0 = None);
        let open = self.s.lost.open.as_mut().unwrap();
        open.stage = FindStage::Lost;
        open.left_at = self.s.clock.now;
        let note = format!(
            "{} left the {what} behind at {} without noticing",
            self.who(i),
            self.s.data.rooms[room].spoken()
        );
        self.log_lost(i, None, FindMoment::LeftBehind, note, None);
    }

    /// After any action, what the resident standing here can see of the lost
    /// thing: the owner at the table with it, the thing lying forgotten, a
    /// counter where the finder can leave it, the shelf it waits on.
    pub(super) fn lost_found_here(&mut self, i: Id) {
        let Some(f) = self.s.lost.open.clone() else {
            return;
        };
        if self.s.data.people[i].machine.is_some() {
            return;
        }
        let Some(r) = self.thing(f.thing) else {
            return self.close_lost(FindEnd::Gone);
        };
        let room = self.get(i).room;
        let now = self.s.clock.now;
        let what = r.name.clone();
        match f.stage {
            FindStage::OnTable => {
                if r.place != Place::Room(f.venue) {
                    return self.close_lost(FindEnd::Gone);
                }
                // Someone arriving while the owner still sits with it sees it too.
                if room == f.venue
                    && i != f.owner
                    && self.can_see_table(i)
                    && !f.seen.contains(&i)
                    && self.present[room].contains(&f.owner)
                {
                    self.s.lost.open.as_mut().unwrap().seen.push(i);
                }
            }
            FindStage::Lost => {
                if r.place != Place::Room(f.venue) {
                    return self.close_lost(FindEnd::Gone);
                }
                if room != f.venue || !self.pick_up(i, f.thing) {
                    return;
                }
                let custody = self.last_event();
                let venue = self.s.data.rooms[room].spoken();
                if i == f.owner {
                    let note = format!(
                        "{} came back to find their {what} at {venue}",
                        self.who(i)
                    );
                    self.log_lost(i, None, FindMoment::Recovered, note, custody);
                    return self.close_lost(FindEnd::Recovered);
                }
                let saw = f.seen.contains(&i);
                {
                    let open = self.s.lost.open.as_mut().unwrap();
                    open.stage = FindStage::Found;
                    open.finder = Some(i);
                    open.found_at = now;
                    open.at_venue = now;
                    if saw {
                        open.named_by = Some(i);
                        open.named_at = now;
                    }
                }
                let note = if saw {
                    format!(
                        "{} found the {what} left at {venue}, and knew {} had set the {what} down there",
                        self.who(i),
                        self.who(f.owner)
                    )
                } else {
                    format!(
                        "{} found {what} left on a table at {venue}, with nobody there to say whose",
                        self.who(i)
                    )
                };
                self.log_lost(i, None, FindMoment::Noticed, note, custody);
            }
            FindStage::Found => {
                if r.place != Place::Carried(f.finder.unwrap()) {
                    return self.close_lost(FindEnd::Gone);
                }
                if room == f.venue && i == f.owner && f.notice.is_none() {
                    let note = format!(
                        "{} came back to {} and left a signed description of the missing {what} at the counter",
                        self.who(i), self.s.data.rooms[room].spoken()
                    );
                    let id = self.log_lost(i, None, FindMoment::LeftWord, note, None);
                    self.s.lost.open.as_mut().unwrap().notice = Some(CounterNote::Posted(id));
                }
                if Some(i) == f.finder && room == f.venue {
                    let open = self.s.lost.open.as_mut().unwrap();
                    open.at_venue = now;
                    if f.named_by.is_none() && f.notice.is_some() {
                        open.named_by = Some(f.owner);
                        open.named_at = now;
                        let note = format!(
                            "{} recognized the {what} from {}'s note at the counter",
                            self.who(i), self.who(f.owner)
                        );
                        let id = self.log_lost(i, Some(f.owner), FindMoment::ReadNote, note.clone(), None);
                        self.s.lost.open.as_mut().unwrap().notice = Some(CounterNote::Read);
                        self.remember(i, id, note);
                        // Give the finder time to try the newly identified owner.
                        return;
                    }
                }
                if Some(i) == f.finder && self.shelving_due(&f) {
                    if f.named_by.is_none() && self.keeps_finds(i) {
                        self.keep_find(i);
                    } else {
                        self.shelve_find(i, room);
                    }
                }
            }
            FindStage::Shelved => {
                let shelf = f.shelf.unwrap();
                if r.place != Place::Stored(shelf) {
                    return self.close_lost(FindEnd::Gone);
                }
                if i == f.owner && self.s.data.containers[shelf].room == Some(room) {
                    self.collect_find(i, shelf);
                }
            }
            FindStage::Closed(_) => {}
        }
    }

    fn shelving_due(&self, f: &LostFind) -> bool {
        let now = self.s.clock.now;
        if f.named_by.is_some() {
            now >= f.named_at + HOLD_FOR_OWNER
        } else {
            now >= f.found_at + ASK_AROUND
        }
    }

    /// Whether this finder keeps a find nobody has claimed: a grown resident
    /// with little sense of duty to the island.
    fn keeps_finds(&self, i: Id) -> bool {
        let p = &self.s.data.people[i];
        p.machine.is_none()
            && p.age >= 18
            && p.born_at.is_none()
            && p.duty + p.community < KEEPS_BELOW
    }

    /// The finder stops asking and keeps the thing. It stays in their hands
    /// and the owner's name stays on it; the story closes without it going
    /// home, so the owner's missing report still stands.
    fn keep_find(&mut self, i: Id) {
        let f = self.s.lost.open.clone().unwrap();
        let what = self.things.name(f.thing);
        let note = format!(
            "{} kept the {what} they had picked up at {} instead of leaving it at a counter",
            self.who(i),
            self.s.data.rooms[f.venue].spoken()
        );
        self.log_lost(i, None, FindMoment::Kept, note, None);
        self.close_lost(FindEnd::Kept);
    }

    // Leave it where someone retracing their steps could find it. A full
    // shelf or a long journey still leaves the local counters as a fallback.
    fn back_to_counter(&self, i: Id, f: &LostFind, item: Id) -> Option<Minute> {
        let room = self.get(i).room;
        if room == f.venue {
            return None;
        }
        self.lost_shelf(f.venue, item)?;
        self.walk_estimate(i, room, f.venue).filter(|&walk| walk <= 90)
    }

    fn shelve_find(&mut self, i: Id, room: Id) {
        let f = self.s.lost.open.clone().unwrap();
        let Some(item) = self.thing_item(f.thing) else {
            return;
        };
        let Some(c) = self.lost_shelf(room, item) else {
            return;
        };
        if self.back_to_counter(i, &f, item).is_some() || !self.put_thing(i, f.thing, c) {
            return;
        }
        let custody = self.last_event();
        {
            let open = self.s.lost.open.as_mut().unwrap();
            open.stage = FindStage::Shelved;
            open.shelf = Some(c);
        }
        let what = self.things.name(f.thing);
        let shelf = self.s.data.containers[c].name.clone();
        let mut note = match f.named_by {
            Some(_) => format!(
                "{} could not find {} and left the {what} in the {shelf} for them",
                self.who(i),
                self.who(f.owner)
            ),
            None => format!(
                "Nobody could say whose they were, so {} left the {what} in the {shelf}",
                self.who(i)
            ),
        };
        if let Some(w) = f.witness() {
            note.push_str(&format!(". They credited {} in a note", self.who(w)));
        }
        self.log_lost(i, None, FindMoment::Shelved, note, custody);
    }

    fn collect_find(&mut self, i: Id, shelf: Id) {
        let f = self.s.lost.open.clone().unwrap();
        if !self.take_thing(i, f.thing, shelf) {
            return;
        }
        let custody = self.last_event();
        let what = self.things.name(f.thing);
        let by = f.finder.map(|j| self.who(j)).unwrap_or_default();
        let mut note = format!(
            "{} found their {what} waiting in the {}, left there by {by}",
            self.who(i),
            self.s.data.containers[shelf].name
        );
        if let Some(w) = f.witness() {
            note.push_str(&format!(". The note also thanked {} for recognizing the {what}", self.who(w)));
        }
        let origin = self.log_lost(i, f.finder, FindMoment::Collected, note.clone(), custody);
        if let Some(finder) = f.finder {
            self.remember_return(i, finder, origin, note, &f);
        }
        self.close_lost(FindEnd::Collected);
    }

    // A signed return earns the same trust as an in-person hand-back.
    fn remember_return(&mut self, owner: Id, finder: Id, id: u64, note: String, f: &LostFind) {
        let bond = self.edit(owner).bonds.entry(finder).or_default();
        bond.trust = (bond.trust + 6).min(100);
        bond.familiar += 1;
        bond.cause = id;
        // The finder credits their source aloud or in the note at the counter.
        let room = self.get(owner).room;
        let thanks = |helper| PendingThanks {
            owner,
            helper,
            witness: helper != finder,
            room,
            at: self.s.clock.now,
            origin: id,
            thing: f.thing,
        };
        // In person the finder already hears thanks during the hand-back.
        if f.stage == FindStage::Shelved {
            self.s.lost.pending_thanks.push(thanks(finder));
        }
        if let Some(w) = f.witness() {
            self.s.lost.pending_thanks.push(thanks(w));
            let bond = self.edit(owner).bonds.entry(w).or_default();
            bond.trust = (bond.trust + 3).min(100);
            bond.cause = id;
        }
        self.remember(owner, id, note);
    }

    fn hand_back(&mut self, finder: Id) -> bool {
        let f = self.s.lost.open.clone().unwrap();
        let owner = f.owner;
        let Some(r) = self.thing(f.thing) else {
            return false;
        };
        if r.place != Place::Carried(finder)
            || self.get(owner).room != self.get(finder).room
            || !self.can_hold(owner, f.thing)
        {
            return false;
        }
        self.set_place(f.thing, Place::Carried(owner));
        self.handle(f.thing, owner);
        let what = self.things.name(f.thing);
        let note = format!(
            "{} gave {} back the {what} left at {}",
            self.who(finder),
            self.who(owner),
            self.s.data.rooms[f.venue].spoken()
        );
        let custody = self.log_object(
            finder,
            Some(owner),
            "return",
            f.thing,
            r.place,
            ObjectAct::Returned,
            note,
        );
        let witness = f.witness();
        let note = match witness {
            Some(w) => format!(
                "{} handed {} their {what}; {} had seen whose they were",
                self.who(finder),
                self.who(owner),
                self.who(w)
            ),
            None => format!(
                "{} handed {} their {what}",
                self.who(finder),
                self.who(owner)
            ),
        };
        let id = self.log_lost(
            finder,
            Some(owner),
            FindMoment::Returned,
            note.clone(),
            Some(custody),
        );
        self.remember_return(owner, finder, id, note, &f);
        self.close_lost(FindEnd::Returned);
        true
    }

    /// What a conversation does for the lost thing: the finder asks whether
    /// the other saw whose it is; a witness, or the owner, names the owner;
    /// and once named, the owner gets it back.
    pub(super) fn lost_found_talk(&mut self, i: Id, j: Id, conversation: u64) {
        self.thank_helper(i, j, conversation);
        let Some(f) = self.s.lost.open.clone() else {
            return;
        };
        let Some(finder) = f.finder.filter(|_| f.stage == FindStage::Found) else {
            return;
        };
        let other = if i == finder {
            j
        } else if j == finder {
            i
        } else {
            return;
        };
        let what = self.things.name(f.thing);
        let venue = self.s.data.rooms[f.venue].spoken();
        if f.named_by.is_none() {
            if other == f.owner || f.seen.contains(&other) {
                {
                    let open = self.s.lost.open.as_mut().unwrap();
                    open.named_by = Some(other);
                    open.named_at = self.s.clock.now;
                }
                let note = if other == f.owner {
                    format!(
                        "{} knew the {what} in {}'s hands for their own, left at {venue}",
                        self.who(other),
                        self.who(finder)
                    )
                } else {
                    format!(
                        "{} had seen {} set the {what} down at {venue}, and told {} whose they were",
                        self.who(other),
                        self.who(f.owner),
                        self.who(finder)
                    )
                };
                self.log_lost(
                    other,
                    Some(finder),
                    FindMoment::Named,
                    note.clone(),
                    Some(conversation),
                );
                self.remember(finder, self.s.lost.open.as_ref().unwrap().last, note);
            } else if !f.asked.contains(&other) {
                self.s.lost.open.as_mut().unwrap().asked.push(other);
                let note = format!(
                    "{} asked {} who had left the {what} at {venue}; they had not seen",
                    self.who(finder),
                    self.who(other)
                );
                self.log_lost(
                    finder,
                    Some(other),
                    FindMoment::Asked,
                    note,
                    Some(conversation),
                );
                return;
            }
        }
        if other == f.owner {
            self.hand_back(finder);
        }
    }

    // A finder with the item in hand can catch the owner between chats.
    // Keep the ordinary activity restrictions and give a refusal time to stand.
    pub(super) fn can_return_find(&self, i: Id, j: Id) -> bool {
        let Some(f) = &self.s.lost.open else { return false };
        f.stage == FindStage::Found
            && f.finder == Some(i)
            && f.named_by.is_some()
            && f.owner == j
            && self.get(i).room == self.get(j).room
            && self.s.clock.now >= self.get(i).last_chat + 60
            && self.can_interrupt_routine(j)
            && !self.stacking_alone(j)
            && self.can_hold(j, f.thing)
            && self.thing(f.thing).is_some_and(|r| r.place == Place::Carried(i))
    }

    /// What the lost thing asks of a resident's next choice, if anything.
    /// A witness who sees it in the finder's hands goes to say whose it is.
    /// The finder asks the people around them, goes back to where it lay to
    /// ask there, gives it back to the named owner in the room, or takes it
    /// to a counter shelf once holding it has gone on long enough.
    /// Returns (act, room, score, peer).
    pub(super) fn lost_find_offer(&self, i: Id) -> Option<(Act, Id, i32, Option<Id>)> {
        let f = self.s.lost.open.as_ref()?;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let room = a.room;
        let now = self.s.clock.now;
        // Retrace the owner's own steps, even if nobody has picked it up yet.
        // Seeing it in someone's hands takes precedence over the search.
        if i == f.owner && room != f.venue && !self.on_shift(i) && self.can_hold(i, f.thing) {
            let retrace = match f.stage {
                FindStage::Lost | FindStage::Found => {
                    f.notice.is_none()
                        && now >= f.left_at + 120
                        && !f.finder.is_some_and(|j| self.present[room].contains(&j))
                }
                // The owner remembers the table, not an arbitrary other shelf.
                FindStage::Shelved => self.s.data.containers[f.shelf?].room == Some(f.venue),
                _ => false,
            };
            if retrace {
                let walk = self.walk_estimate(i, room, f.venue)?;
                return (walk <= 90).then_some((Personal, f.venue, 112 - walk as i32 / 6, None));
            }
        }
        let finder = f.finder.filter(|_| f.stage == FindStage::Found)?;
        if i != finder {
            // Recognising the owner's thing in someone else's hands.
            let recognises = if i == f.owner {
                self.can_hold(i, f.thing)
            } else {
                f.named_by.is_none() && f.seen.contains(&i)
            };
            let sees = recognises
                && self.present[room].contains(&finder)
                && self.available(finder)
                && now >= a.last_chat + 60;
            return sees.then_some((Talk, room, 122 + p.community / 5, Some(finder)));
        }
        if f.named_by.is_some() {
            if self.get(f.owner).room == room && self.can_see_table(f.owner) {
                if self.can_return_find(i, f.owner) {
                    return Some((Talk, room, 150 + p.community / 5, Some(f.owner)));
                }
            } else if !self.on_shift(i)
                && now >= a.last_chat + 60
                && let Some((job, walk)) = self.walk_to_shift(i, f.owner)
                && now + walk < f.named_at + HOLD_FOR_OWNER
            {
                let score = 122 + p.community / 5 - walk as i32 / 4;
                return Some((Talk, job, score, Some(f.owner)));
            }
        } else if !self.shelving_due(f) && room != f.venue && !self.on_shift(i)
            && now >= f.at_venue + 480
            && let Some(walk) = self.walk_estimate(i, room, f.venue).filter(|&w| w <= 60)
        {
            // Check the counter between rounds of asking, even in a busy room.
            return Some((Personal, f.venue, 105 + p.social / 5 - walk as i32 / 6, None));
        } else if now >= a.last_chat + 60 {
            let ask = self.present[room].iter().copied().find(|&j| {
                j != i
                    && self.s.data.people[j].machine.is_none()
                    && !f.asked.contains(&j)
                    && self.available(j)
            });
            if let Some(j) = ask {
                return Some((Talk, room, 104 + p.social / 4, Some(j)));
            }
        }
        if !self.shelving_due(f) {
            return None;
        }
        let town = self.s.data.district(room);
        let item = self.thing_item(f.thing)?;
        if let Some(walk) = self.back_to_counter(i, f, item) {
            return Some((Personal, f.venue, 96 + p.community / 5 - walk as i32 / 6, None));
        }
        let counter = (0..self.s.data.rooms.len())
            .filter(|&r| {
                r != room && self.s.data.district(r) == town && self.lost_shelf(r, item).is_some()
            })
            .filter_map(|r| Some((self.walk_estimate(i, room, r)?, r)))
            .min()?;
        if counter.0 > 90 {
            return None;
        }
        Some((
            Personal,
            counter.1,
            96 + p.community / 5 - counter.0 as i32 / 6,
            None,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(sim: &mut Sim, i: Id, room: Id) {
        let old = sim.get(i).room;
        sim.present[old].remove(&i);
        sim.present[room].insert(i);
        let a = sim.edit(i);
        a.room = room;
        a.target = room;
        a.act = Personal;
    }

    #[test]
    fn a_witness_gets_credit_in_person_and_by_note() {
        check_witness(false);
        check_witness(true);
    }

    fn unidentified_find() -> (Sim, Id, Id, Id, Id, Id) {
        let mut sim = Sim::new(42, VILLAGE);
        let glasses = sim.s.data.item_id("reading-spectacles").unwrap();
        let owner = (0..sim.s.data.people.len())
            .find(|&i| sim.own_loose_thing(i).and_then(|t| sim.thing_item(t)) == Some(glasses))
            .unwrap();
        let mut others = (0..sim.s.data.people.len())
            .filter(|&i| i != owner && sim.s.data.people[i].machine.is_none());
        let finder = others.next().unwrap();
        let witness = others.next().unwrap();
        let venue = (0..sim.s.data.rooms.len())
            .find(|&r| sim.lost_shelf(r, glasses).is_some())
            .unwrap();
        let away = (venue + 1) % sim.s.data.rooms.len();
        place(&mut sim, owner, venue);
        place(&mut sim, witness, venue);
        place(&mut sim, finder, away);
        sim.s.clock.now = (1..1440)
            .find(|&t| draw(sim.s.seed, owner, t * 3 + 41) % 100 < SET_DOWN_PCT)
            .unwrap();
        sim.maybe_set_down(owner, venue);
        sim.leaving_table(owner, venue);
        place(&mut sim, owner, away);
        place(&mut sim, finder, venue);
        sim.lost_found_here(finder);
        assert_eq!(sim.lost_find().unwrap().named_by, None);
        (sim, owner, finder, witness, venue, away)
    }

    #[test]
    fn a_description_only_helps_when_the_finder_checks_the_counter() {
        check_description(false);
        check_description(true);
    }

    fn check_description(shelved: bool) {
        let (mut sim, owner, finder, witness, venue, away) = unidentified_find();
        let elsewhere = (away + 1) % sim.s.data.rooms.len();
        place(&mut sim, finder, elsewhere);
        place(&mut sim, owner, venue);
        sim.lost_found_here(owner);
        let notice = sim.lost_find().unwrap().last;
        sim.lost_found_here(owner);
        assert_eq!(sim.lost_find().unwrap().last, notice);
        place(&mut sim, owner, away);
        sim.lost_found_here(finder);
        assert_eq!(sim.lost_find().unwrap().named_by, None);
        assert_eq!(sim.lost_find_offer(owner), None);

        // Even on the last trip to put it on a shelf, try a personal return.
        sim.s.clock.now += ASK_AROUND;
        place(&mut sim, finder, venue);
        sim.lost_found_here(finder);
        let f = sim.lost_find().unwrap();
        assert_eq!(f.stage, FindStage::Found);
        assert_eq!(f.named_by, Some(owner));
        assert_eq!(f.witness(), None);
        assert!(sim.find(f.named_event).unwrap().parents.contains(&notice));
        assert!(!sim.shelving_due(f));
        if shelved {
            sim.s.clock.now += HOLD_FOR_OWNER;
            sim.lost_found_here(finder);
            place(&mut sim, owner, venue);
            sim.lost_found_here(owner);
            assert_eq!(sim.lost_find().unwrap().stage, FindStage::Closed(FindEnd::Collected));
        } else {
            place(&mut sim, owner, venue);
            sim.start(owner, Rest, venue, 80);
            sim.edit(owner).mood = 100;
            sim.edit(owner).hunger = 0;
            sim.talk(finder, owner);
            let talk = sim.s.events.iter().rev()
                .find(|e| e.system == "social" && e.kind == "accepted").unwrap();
            assert!(talk.said.iter().any(|line| line.who == finder && line.text.contains("your note")));
            assert_eq!(sim.lost_find().unwrap().stage, FindStage::Closed(FindEnd::Returned));
        }
        let mut stories = stories::Stories::default();
        for e in &sim.s.events {
            stories.observe(e);
        }
        let rows = stories.told(&sim, None, 10);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].story.contains("note at the counter"));
        assert_eq!(rows[0].story.contains("safekeeping"), shelved);
        assert!(rows[0].cited.contains(&notice));
        assert!(!rows[0].story.contains(&sim.who(witness)));
    }

    fn check_witness(by_note: bool) {
        let (mut sim, owner, finder, witness, venue, away) = unidentified_find();
        let before = sim.get(owner).bonds.get(&witness).map_or(0, |b| b.trust);
        let speak = |sim: &mut Sim, peer| {
            let id = sim.log(finder, "social", "accepted", Some(peer), String::new(),
                Payload::Exchange { intent: "question".into(), aid: None, trust_delta: [0, 0] }, vec![]);
            sim.lost_found_talk(finder, peer, id);
        };
        speak(&mut sim, witness);
        let named = sim.lost_find().unwrap().named_event;
        assert_ne!(named, 0);
        let outcome = if by_note {
            sim.s.clock.now += HOLD_FOR_OWNER;
            sim.lost_found_here(finder);
            place(&mut sim, owner, venue);
            sim.lost_found_here(owner);
            FindEnd::Collected
        } else {
            place(&mut sim, finder, away);
            // Catch the owner after a recent chat, even though an ordinary
            // social call would have to wait. Never wake them to do it.
            sim.s.clock.now += 120;
            sim.start(owner, Rest, away, 80);
            sim.edit(owner).last_chat = sim.s.clock.now;
            sim.edit(owner).mood = 100;
            sim.edit(owner).hunger = 0;
            sim.edit(owner).act = Sleep;
            assert!(!sim.can_return_find(finder, owner));
            sim.edit(owner).act = Rest;
            assert!(!sim.available(owner));
            assert_eq!(sim.lost_find_offer(finder).unwrap().3, Some(owner));
            sim.talk(finder, owner);
            let talk = sim.s.events.iter().rev()
                .find(|e| e.system == "social" && e.kind == "accepted").unwrap();
            assert!(talk.said.iter().any(|line| line.who == finder
                && line.text.contains(&sim.who(witness)) && line.text.contains("spectacles")));
            FindEnd::Returned
        };
        let end = sim.lost_find().unwrap();
        assert_eq!(end.stage, FindStage::Closed(outcome));
        let bond = &sim.get(owner).bonds[&witness];
        assert_eq!(bond.trust, (before + 3).min(100));
        assert_eq!(bond.cause, end.last);
        let mut stories = crate::stories::Stories::default();
        let mut gap = crate::stories::Stories::default();
        for e in &sim.s.events {
            stories.observe(e);
            if e.id != named {
                gap.observe(e);
            }
        }
        assert!(gap.told(&sim, None, 10).is_empty());
        let rows = stories.told(&sim, None, 10);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cited, end.events[1..]);
        assert!(rows[0].story.contains(&sim.who(witness)));
        assert!(rows[0].story.contains("reading spectacles"));

        // The witness hears the outcome from the owner, even if the finder
        // left a note. This continues the same story once, under its old key.
        let origin = end.last;
        let room = sim.get(owner).room;
        sim.s.clock.now += 1440;
        place(&mut sim, witness, room);
        sim.start(witness, Rest, room, 80);
        sim.s.clock.now += 20;
        sim.edit(witness).mood = 100;
        sim.edit(witness).hunger = 0;
        assert_eq!(sim.lost_thanks_offer(owner), Some((room, witness)));
        sim.talk(owner, witness);
        let thanks = sim.s.events.iter().rev().find(|e| e.kind == "thanked witness").unwrap();
        assert_eq!((thanks.actor, thanks.peer), (owner, Some(witness)));
        assert!(thanks.parents.contains(&origin));
        let talk = thanks.parents.iter().filter_map(|&id| sim.find(id))
            .find(|e| e.system == "social").unwrap();
        assert!(talk.said.iter().any(|line| line.who == owner
            && line.text.contains("reading spectacles")));
        assert_eq!(sim.s.lost.pending_thanks.len(), usize::from(by_note));
        stories.observe(thanks);
        gap.observe(thanks);
        assert!(gap.told(&sim, None, 10).is_empty());
        let updated = stories.told(&sim, None, 10);
        assert_eq!(updated.len(), 1);
        assert_eq!(updated[0].opening, rows[0].opening);
        assert_eq!(updated[0].last, thanks.id);
        assert!(updated[0].story.contains("for recognizing their reading spectacles"));
        if by_note {
            sim.s.clock.now += 1440;
            sim.start(finder, Rest, room, 80);
            sim.s.clock.now += 20;
            sim.edit(finder).mood = 100;
            sim.edit(finder).hunger = 0;
            assert_eq!(sim.lost_thanks_offer(owner), Some((room, finder)));
            sim.talk(owner, finder);
            let thanks = sim.s.events.iter().rev().find(|e| e.kind == "thanked").unwrap();
            stories.observe(thanks);
            let complete = stories.told(&sim, None, 10);
            assert_eq!(complete.len(), 1);
            assert_eq!(complete[0].opening, rows[0].opening);
            assert!(complete[0].cited.ends_with(&[updated[0].last, thanks.id]));
            assert!(sim.s.lost.pending_thanks.is_empty());
        }
    }

    #[test]
    fn an_unmet_owner_can_retrace_their_steps_to_the_same_counter() {
        let mut sim = Sim::new(42, VILLAGE);
        let glasses = sim.s.data.item_id("reading-spectacles").unwrap();
        let owner = (0..sim.s.data.people.len())
            .find(|&i| sim.own_loose_thing(i).and_then(|t| sim.thing_item(t)) == Some(glasses))
            .unwrap();
        let finder = (0..sim.s.data.people.len())
            .find(|&i| i != owner && sim.s.data.people[i].machine.is_none())
            .unwrap();
        let counters: Vec<_> = (0..sim.s.data.rooms.len())
            .filter(|&r| sim.lost_shelf(r, glasses).is_some())
            .collect();
        let venue = counters[0];
        let other = counters.iter().copied().find(|&r| {
            r != venue && [owner, finder].into_iter()
                .all(|i| sim.walk_estimate(i, r, venue).is_some_and(|walk| walk <= 90))
        }).unwrap();
        place(&mut sim, owner, venue);
        place(&mut sim, finder, venue);
        sim.s.clock.now = (1..1440)
            .find(|&t| draw(sim.s.seed, owner, t * 3 + 41) % 100 < SET_DOWN_PCT)
            .unwrap();
        sim.maybe_set_down(owner, venue);
        sim.leaving_table(owner, venue);
        place(&mut sim, owner, other);
        sim.lost_found_here(finder);
        let thing = sim.lost_find().unwrap().thing;
        assert_eq!(sim.lost_find().unwrap().named_by, Some(finder));

        place(&mut sim, finder, other);
        sim.s.clock.now += HOLD_FOR_OWNER;
        sim.lost_found_here(finder);
        assert_eq!(sim.lost_find().unwrap().stage, FindStage::Found);
        assert_eq!(sim.lost_find_offer(finder).unwrap().1, venue);
        place(&mut sim, finder, venue);
        sim.lost_found_here(finder);
        assert_eq!(sim.lost_find().unwrap().stage, FindStage::Shelved);
        for _ in 0..24 {
            if !sim.on_shift(owner) {
                break;
            }
            sim.s.clock.now += 60;
        }
        assert_eq!(sim.lost_find_offer(owner).unwrap().1, venue);
        place(&mut sim, owner, venue);
        let trust = sim.get(owner).bonds.get(&finder).map_or(0, |b| b.trust);
        sim.lost_found_here(owner);
        assert_eq!(sim.thing(thing).unwrap().place, Place::Carried(owner));
        assert_eq!(sim.lost_find().unwrap().stage, FindStage::Closed(FindEnd::Collected));
        let collected = sim.lost_find().unwrap().last;
        let bond = &sim.get(owner).bonds[&finder];
        assert_eq!(bond.trust, (trust + 6).min(100));
        assert_eq!(bond.cause, collected);

        // No special journey and no interrupting a busy finder.
        place(&mut sim, finder, other);
        assert_eq!(sim.lost_thanks_offer(owner), None);
        place(&mut sim, finder, venue);
        sim.edit(finder).act = Sleep;
        assert_eq!(sim.lost_thanks_offer(owner), None);
        sim.start(finder, Rest, venue, 80);
        sim.s.clock.now += 20;
        let a = sim.edit(finder);
        a.mood = 100;
        a.hunger = 0;
        assert_eq!(sim.lost_thanks_offer(owner), Some((venue, finder)));
        sim.talk(owner, finder);
        let thanks = sim.s.events.iter().rev()
            .find(|e| e.system == "lost" && e.kind == "thanked").unwrap();
        assert_eq!((thanks.actor, thanks.peer), (owner, Some(finder)));
        assert!(thanks.parents.contains(&collected));
        let talk = thanks.parents.iter().filter_map(|&id| sim.find(id))
            .find(|e| e.system == "social").unwrap();
        assert!(talk.said.iter().any(|line| line.who == owner
            && line.text.contains("reading spectacles")));
        assert!(sim.s.lost.pending_thanks.is_empty());
    }
}
