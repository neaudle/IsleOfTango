//! Lost and found: one ordinary thing of a resident's own, left on a public
//! table, found by someone else and brought back to them.
//!
//! The owner sets the thing down at a counter's table while they eat; the
//! residents in the room see them do it. A witness who is still at a
//! neighbouring table when the owner leaves can call out to remind them.
//! Otherwise it is left lying there, and nobody - not even the owner - knows
//! where it is (the thing's `handler` is cleared). The next resident with a
//! hand free who stops in that room picks it up. The finder does not read the
//! owner off the thing: they ask the people they talk to, and only someone who
//! saw it set down (or the owner, who set it down) can name whose it is. The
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
//! recorded. Whether anyone ever finds out is up to the inquiry (`inquiry.rs`).
use super::*;
use crate::things::Handled;

/// Chance in a hundred that an owner sitting down at a busy table sets their
/// own thing down beside them.
const SET_DOWN_PCT: u64 = 12;
/// How long the finder carries a named owner's thing hoping to meet them
/// before they leave it at a counter.
const HOLD_FOR_OWNER: Minute = 240;
/// How long the finder asks around before leaving an unnamed thing at a
/// counter for whoever lost it.
const ASK_AROUND: Minute = 2 * 1440;
/// Quiet after a story closes, before another thing can be set down.
const QUIET: Minute = 1440;
/// A finder whose `duty` and `community` add up to less than this keeps an
/// unclaimed find rather than leaving it at a counter. Read from temperament,
/// never from who the resident is.
pub(super) const KEEPS_BELOW: i32 = 60;
/// A one-shot visit around the return's time and place. It is courtesy, not a debt.
pub(super) const THANK_FINDER: &str = "thank a finder";
const THANKS_EXPIRES: Minute = 3 * 1440;
const THANKS_WINDOW: Minute = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct ThanksVisit {
    owner: Id,
    finder: Id,
    room: Id,
    at: Minute,
    origin: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thing: Option<u32>,
    set_out: bool,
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
    /// The minute the story ended.
    pub closed_at: Minute,
    /// The event in which the owner was named: the witness's evidence the
    /// hand-back stands on. Zero in older saves and before anyone named them.
    #[serde(default)]
    pub named_event: u64,
    /// Residents in the room when the finder picked it up: the people who
    /// can later say who has it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picked_up_seen: Vec<Id>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct LostAndFound {
    /// The story in progress, if any.
    open: Option<LostFind>,
    /// The story that ended most recently.
    last: Option<LostFind>,
    /// No new thing is set down before this minute.
    quiet_until: Minute,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thanks: Option<ThanksVisit>,
}

impl LostAndFound {
    pub(super) fn is_empty(&self) -> bool {
        self.open.is_none() && self.last.is_none() && self.quiet_until == 0 && self.thanks.is_none()
    }

    /// The find still being asked about, if any.
    pub(super) fn open_find(&self) -> Option<&LostFind> {
        self.open.as_ref()
    }
}

impl Sim {
    /// The lost thing being followed now, or else the last one whose story ended.
    pub fn lost_find(&self) -> Option<&LostFind> {
        self.s.lost.open.as_ref().or(self.s.lost.last.as_ref())
    }

    pub(super) fn expire_lost_thanks(&mut self) {
        if self
            .s
            .lost
            .thanks
            .is_some_and(|visit| self.s.clock.now.saturating_sub(visit.at) >= THANKS_EXPIRES)
        {
            self.s.lost.thanks = None;
        }
    }

    /// The owner knows the public place and time of the hand-back, not where
    /// the finder is now. A real later need could offer a useful follow-up here;
    /// a thank-you alone never becomes an outstanding favor or a forced meetup.
    pub(super) fn lost_thanks_offer(&self, i: Id) -> Option<(Id, Id)> {
        let visit = self.s.lost.thanks?;
        let a = self.get(i);
        let now = self.s.clock.now;
        let age = now.saturating_sub(visit.at);
        if visit.owner != i
            || visit.set_out
            || !(1440..THANKS_EXPIRES).contains(&age)
            || a.room == visit.room
            || self.s.data.district(a.room) != self.s.data.district(visit.room)
            || a.hunger >= 180
            || a.fatigue >= 750
            || a.ill_until > now
            || self.on_shift(i)
            || self.s.data.route_for(i, a.room, visit.room).is_none()
        {
            return None;
        }
        let arrival = now + self.travel_minutes(i, a.room, visit.room);
        let gap = (arrival % 1440).abs_diff(visit.at % 1440);
        (gap.min(1440 - gap) <= THANKS_WINDOW).then_some((visit.room, visit.finder))
    }

    fn thanks_matches(visit: ThanksVisit, i: Id, plan: &Plan) -> bool {
        plan.why
            .as_ref()
            .is_some_and(|why| why.provider == THANK_FINDER)
            && visit.owner == i
            && plan.peer == Some(visit.finder)
            && plan.to == visit.room
    }

    pub(super) fn lost_thanks_reason(&self, i: Id, plan: &Plan) -> Option<Cause> {
        self.s
            .lost
            .thanks
            .filter(|&visit| Self::thanks_matches(visit, i, plan))
            .map(|visit| {
                let thing = visit
                    .thing
                    .or_else(|| match &self.find(visit.origin)?.payload {
                        Payload::LostFound { thing, .. } => Some(*thing),
                        _ => None,
                    });
                Cause::new(visit.origin, Why::Answers)
                    .who(visit.finder)
                    .place(visit.room)
                    .thing(thing)
            })
    }

    pub(super) fn begin_lost_thanks(&mut self, i: Id, plan: &Plan) {
        if let Some(visit) = self.s.lost.thanks.as_mut()
            && Self::thanks_matches(*visit, i, plan)
        {
            visit.set_out = true;
        }
    }

    pub(super) fn finish_lost_thanks(&mut self, i: Id, plan: &Plan) -> bool {
        if !plan
            .why
            .as_ref()
            .is_some_and(|why| why.provider == THANK_FINDER)
        {
            return false;
        }
        let room = self.get(i).room;
        let Some(visit) = self
            .s
            .lost
            .thanks
            .filter(|&visit| Self::thanks_matches(visit, i, plan))
        else {
            self.start(i, Wait, room, 5);
            return true;
        };
        self.s.lost.thanks = None;
        let finder = visit.finder;
        let thanked = self.present[room].contains(&finder)
            && matches!(self.get(finder).act, Rest | Personal)
            && self.available(finder);
        let (kind, note) = if thanked {
            (
                "thanked",
                format!(
                    "{} came back to thank {} for returning their lost belongings",
                    self.who(i),
                    self.who(finder)
                ),
            )
        } else {
            (
                "missed thanks",
                format!(
                    "{} came back to thank {}, but couldn't find them free",
                    self.who(i),
                    self.who(finder)
                ),
            )
        };
        let mut answers = Cause::new(visit.origin, Why::Answers)
            .who(finder)
            .place(visit.room);
        answers.at = Some(visit.at);
        let event = self.log_caused(
            i,
            "lost",
            kind,
            Some(finder),
            note.clone(),
            Payload::ReturnThanks {
                origin: visit.origin,
                thanked,
            },
            vec![answers],
        );
        self.remember(i, event, note);
        // A passing thank-you doesn't end or interrupt the other resident's plan.
        self.start(i, Personal, room, 12);
        true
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
        let witness = f.named_by.filter(|&w| w != f.owner && Some(w) != f.finder);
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
        if let Some(c) = custody {
            causes.push(match moment {
                FindMoment::Named | FindMoment::Asked => Cause::new(c, Why::Talk).who(peer),
                _ => Cause::new(c, Why::Custody).thing(f.thing).who(actor),
            });
        }
        if moment == FindMoment::Returned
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
        if moment == FindMoment::Named {
            open.named_event = id;
        }
        id
    }

    fn close_lost(&mut self, end: FindEnd) {
        let now = self.s.clock.now;
        if let Some(mut f) = self.s.lost.open.take() {
            if !matches!(end, FindEnd::Gone | FindEnd::Kept) {
                self.lost_thing_home(f.thing);
            }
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
            || self.keeps_hold(i)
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
            closed_at: 0,
            named_event: 0,
            picked_up_seen: vec![],
        });
        let note = format!(
            "{} set their {} down on a table at the {}",
            self.who(i),
            self.things.name(thing),
            self.s.data.rooms[room].name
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
            // Someone eating nearby is in a position to notice the owner
            // leaving. Other witnesses can still identify the find later.
            self.present[room].contains(&j) && self.can_see_table(j) && self.get(j).seat.is_some()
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
        self.s.lost.open.as_mut().unwrap().stage = FindStage::Lost;
        let note = format!(
            "{} left the {what} behind at the {} without noticing",
            self.who(i),
            self.s.data.rooms[room].name
        );
        let left = self.log_lost(i, None, FindMoment::LeftBehind, note, None);
        self.note_left_behind(f.thing, i, room, left);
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
                let venue = self.s.data.rooms[room].name.clone();
                if i == f.owner {
                    let note = format!(
                        "{} came back to find their {what} at the {venue}",
                        self.who(i)
                    );
                    self.log_lost(i, None, FindMoment::Recovered, note, custody);
                    return self.close_lost(FindEnd::Recovered);
                }
                let saw = f.seen.contains(&i);
                let watching: Vec<Id> = self.present[room]
                    .iter()
                    .copied()
                    .filter(|&j| j != i && j != f.owner && self.can_see_table(j))
                    .collect();
                {
                    let open = self.s.lost.open.as_mut().unwrap();
                    open.picked_up_seen = watching;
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
                        "{} found the {what} left at the {venue}, and knew {} had set the {what} down there",
                        self.who(i),
                        self.who(f.owner)
                    )
                } else {
                    format!(
                        "{} found {what} left on a table at the {venue}, with nobody there to say whose",
                        self.who(i)
                    )
                };
                self.log_lost(i, None, FindMoment::Noticed, note, custody);
            }
            FindStage::Found => {
                if r.place != Place::Carried(f.finder.unwrap()) {
                    return self.close_lost(FindEnd::Gone);
                }
                if Some(i) == f.finder && room == f.venue {
                    self.s.lost.open.as_mut().unwrap().at_venue = now;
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
            && !p.is_tourist()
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
            "{} kept the {what} they had picked up at the {} instead of leaving it at a counter",
            self.who(i),
            self.s.data.rooms[f.venue].name
        );
        let kept = self.log_lost(i, None, FindMoment::Kept, note, None);
        self.note_kept(f.thing, f.owner, i, f.venue, f.picked_up_seen.clone(), kept);
        self.close_lost(FindEnd::Kept);
    }

    /// A resident leaving the island takes no part in the open lost-thing
    /// story any more: a story waiting on them ends.
    pub(super) fn leave_lost_story(&mut self, k: Id) {
        if self
            .s
            .lost
            .open
            .as_ref()
            .is_some_and(|f| f.owner == k || f.finder == Some(k))
        {
            self.close_lost(FindEnd::Gone);
        }
        if self
            .s
            .lost
            .thanks
            .is_some_and(|t| t.owner == k || t.finder == k)
        {
            self.s.lost.thanks = None;
        }
    }

    fn shelve_find(&mut self, i: Id, room: Id) {
        let f = self.s.lost.open.clone().unwrap();
        let Some(item) = self.thing_item(f.thing) else {
            return;
        };
        let Some(c) = self.lost_shelf(room, item) else {
            return;
        };
        if !self.put_thing(i, f.thing, c) {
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
        let note = match f.named_by {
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
        let note = format!(
            "{} found their {what} waiting in the {}, left there by {by}",
            self.who(i),
            self.s.data.containers[shelf].name
        );
        self.log_lost(i, f.finder, FindMoment::Collected, note, custody);
        self.close_lost(FindEnd::Collected);
    }

    /// Someone in the finder's company asks to have the thing. The finder
    /// hands it over only to the person someone who saw it named; anyone else
    /// is told no, and the thing stays where it is. Returns whether it changed
    /// hands.
    pub fn claim_find(&mut self, claimant: Id) -> bool {
        let Some(f) = self.s.lost.open.clone() else {
            return false;
        };
        let Some(finder) = f.finder.filter(|_| f.stage == FindStage::Found) else {
            return false;
        };
        if claimant == finder || self.get(claimant).room != self.get(finder).room {
            return false;
        }
        if f.named_by.is_some() && claimant == f.owner {
            return self.hand_back(finder);
        }
        let what = self.things.name(f.thing);
        let why = match f.named_by {
            Some(w) => format!(
                "{} had seen {} set the {what} down",
                self.who(w),
                self.who(f.owner)
            ),
            None => "nobody who saw had said whose they were".into(),
        };
        let note = format!(
            "{} asked for the {what}; {} kept hold of them, because {why}",
            self.who(claimant),
            self.who(finder)
        );
        self.log_lost(finder, Some(claimant), FindMoment::Refused, note, None);
        false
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
            "{} gave {} back the {what} left at the {}",
            self.who(finder),
            self.who(owner),
            self.s.data.rooms[f.venue].name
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
        let witness = f.named_by.filter(|&w| w != owner && w != finder);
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
        // Getting a lost thing back warms the owner to the one who brought it.
        let bond = self.edit(owner).bonds.entry(finder).or_default();
        bond.trust = (bond.trust + 6).min(100);
        bond.familiar += 1;
        bond.cause = id;
        self.remember(owner, id, note);
        self.expire_lost_thanks();
        let room = self.get(owner).room;
        if witness.is_some()
            && self.s.lost.thanks.is_none()
            && self.s.data.rooms[room].rule() == Entry::Public
            && !self.s.data.rooms[room].private
        {
            self.s.lost.thanks = Some(ThanksVisit {
                owner,
                finder,
                room,
                at: self.s.clock.now,
                origin: id,
                thing: Some(f.thing),
                set_out: false,
            });
        }
        self.close_lost(FindEnd::Returned);
        true
    }

    /// What a conversation does for the lost thing: the finder asks whether
    /// the other saw whose it is; a witness, or the owner, names the owner;
    /// and once named, the owner gets it back.
    pub(super) fn lost_found_talk(&mut self, i: Id, j: Id, conversation: u64) {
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
        let venue = self.s.data.rooms[f.venue].name.clone();
        if f.named_by.is_none() {
            if other == f.owner || f.seen.contains(&other) {
                {
                    let open = self.s.lost.open.as_mut().unwrap();
                    open.named_by = Some(other);
                    open.named_at = self.s.clock.now;
                }
                let note = if other == f.owner {
                    format!(
                        "{} knew the {what} in {}'s hands for their own, left at the {venue}",
                        self.who(other),
                        self.who(finder)
                    )
                } else {
                    format!(
                        "{} had seen {} set the {what} down at the {venue}, and told {} whose they were",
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
                    "{} asked {} who had left the {what} at the {venue}; they had not seen",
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

    /// What the lost thing asks of a resident's next choice, if anything.
    /// A witness who sees it in the finder's hands goes to say whose it is.
    /// The finder asks the people around them, goes back to where it lay to
    /// ask there, gives it back to the named owner in the room, or takes it
    /// to a counter shelf once holding it has gone on long enough.
    /// Returns (act, room, score, peer).
    pub(super) fn lost_find_offer(&self, i: Id) -> Option<(Act, Id, i32, Option<Id>)> {
        let f = self.s.lost.open.as_ref()?;
        let finder = f.finder.filter(|_| f.stage == FindStage::Found)?;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let room = a.room;
        let now = self.s.clock.now;
        if i != finder {
            // Recognising the owner's thing in someone else's hands.
            let sees = f.named_by.is_none()
                && f.seen.contains(&i)
                && self.present[room].contains(&finder)
                && self.available(finder)
                && now >= a.last_chat + 60;
            return sees.then_some((Talk, room, 122 + p.community / 5, Some(finder)));
        }
        if f.named_by.is_some() {
            if self.present[room].contains(&f.owner) && self.available(f.owner) {
                return Some((Talk, room, 150 + p.community / 5, Some(f.owner)));
            }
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
            // Back to where it lay, to ask the people who sit there.
            if f.named_by.is_some() || room == f.venue || now < f.at_venue + 480 {
                return None;
            }
            let walk = self.walk_estimate(i, room, f.venue)?;
            return (walk <= 60).then_some((
                Personal,
                f.venue,
                92 + p.social / 5 - walk as i32 / 6,
                None,
            ));
        }
        let town = self.s.data.district(room);
        let item = self.thing_item(f.thing)?;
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

    /// Put one resident's own spectacles on a cafe table in front of a
    /// witness, then let the owner leave once the witness has gone.
    fn staged() -> (Sim, Id, Id, Id, u32) {
        let mut sim = Sim::new(42, VILLAGE);
        let d = sim.s.data.clone();
        let cafe = d.rooms.iter().position(|r| r.key == "reach-cafe").unwrap();
        let roll = d
            .items
            .iter()
            .position(|it| it.key == "reading-spectacles")
            .unwrap();
        let owner = (0..d.people.len())
            .find(|&i| {
                d.people[i].machine.is_none()
                    && sim
                        .carried_things(i)
                        .iter()
                        .any(|&t| sim.thing(t).unwrap().item == Some(roll))
            })
            .unwrap();
        let thing = sim
            .carried_things(owner)
            .into_iter()
            .find(|&t| sim.thing(t).unwrap().item == Some(roll))
            .unwrap();
        let mut others =
            (0..d.people.len()).filter(|&j| j != owner && d.people[j].machine.is_none());
        let (witness, finder) = (others.next().unwrap(), others.next().unwrap());
        for who in [owner, witness] {
            let from = sim.agents[who].room;
            sim.present[from].remove(&who);
            sim.present[cafe].insert(who);
            sim.agents[who].room = cafe;
        }
        sim.set_down(owner, thing);
        sim.s.lost.open = Some(LostFind {
            thing,
            owner,
            venue: cafe,
            stage: FindStage::OnTable,
            seen: vec![witness],
            finder: None,
            asked: vec![],
            named_by: None,
            shelf: None,
            found_at: 0,
            named_at: 0,
            last: 0,
            events: vec![],
            at_venue: 0,
            closed_at: 0,
            named_event: 0,
            picked_up_seen: vec![],
        });
        (sim, owner, witness, finder, thing)
    }

    fn move_to(sim: &mut Sim, who: Id, room: Id) {
        let from = sim.agents[who].room;
        sim.present[from].remove(&who);
        sim.present[room].insert(who);
        sim.agents[who].room = room;
    }

    #[test]
    fn a_witness_still_at_the_table_calls_the_owner_back() {
        let (mut sim, owner, witness, _, thing) = staged();
        sim.edit(witness).seat = Some(0);
        let cafe = sim.s.lost.open.as_ref().unwrap().venue;
        sim.leaving_table(owner, cafe);
        assert_eq!(sim.thing(thing).unwrap().place, Place::Carried(owner));
        assert_eq!(
            sim.s.lost.last.as_ref().unwrap().stage,
            FindStage::Closed(FindEnd::Reminded)
        );
    }

    #[test]
    fn only_the_owner_a_witness_named_gets_the_find() {
        let (mut sim, owner, witness, finder, thing) = staged();
        let cafe = sim.s.lost.open.as_ref().unwrap().venue;
        let home = sim.s.data.people[witness].home;
        move_to(&mut sim, witness, home);
        sim.leaving_table(owner, cafe);
        assert_eq!(
            sim.thing(thing).unwrap().handler,
            None,
            "nobody knows where it is"
        );
        move_to(&mut sim, owner, home);
        move_to(&mut sim, finder, cafe);
        sim.lost_found_here(finder);
        assert_eq!(sim.thing(thing).unwrap().place, Place::Carried(finder));
        // Before anyone who saw it names the owner, nobody can have it.
        let stranger = (0..sim.agents.len())
            .find(|&j| {
                ![owner, witness, finder].contains(&j) && sim.s.data.people[j].machine.is_none()
            })
            .unwrap();
        move_to(&mut sim, stranger, cafe);
        assert!(!sim.claim_find(stranger));
        move_to(&mut sim, witness, cafe);
        sim.lost_found_talk(finder, witness, 0);
        assert_eq!(sim.s.lost.open.as_ref().unwrap().named_by, Some(witness));
        // Named now - still not the stranger's.
        assert!(!sim.claim_find(stranger));
        assert_eq!(sim.thing(thing).unwrap().place, Place::Carried(finder));
        move_to(&mut sim, owner, cafe);
        assert!(sim.claim_find(owner));
        assert_eq!(sim.thing(thing).unwrap().place, Place::Carried(owner));
        assert_eq!(sim.thing(thing).unwrap().owner, Owner::Person(owner));
    }

    #[test]
    fn witnessed_return_changes_a_later_walk_without_creating_a_debt() {
        let (mut sim, owner, witness, finder, thing) = staged();
        let cafe = sim.s.lost.open.as_ref().unwrap().venue;
        let away = sim.s.data.people[witness].home;
        move_to(&mut sim, witness, away);
        sim.leaving_table(owner, cafe);
        move_to(&mut sim, owner, away);
        move_to(&mut sim, finder, cafe);
        sim.lost_found_here(finder);
        move_to(&mut sim, witness, cafe);
        sim.lost_found_talk(finder, witness, 0);
        move_to(&mut sim, owner, cafe);
        sim.s.clock.now = 4 * 1440 + 19 * 60; // Friday evening.
        let debt = sim.edit(owner).bonds.entry(finder).or_default();
        debt.owed = 1;
        debt.favor_event = Some(1);
        debt.revisit = None;
        assert!(sim.claim_find(owner));
        assert_eq!(sim.thing(thing).unwrap().place, Place::Carried(owner));
        let receipt = sim.s.lost.thanks.unwrap();
        let returned = sim
            .s
            .events
            .iter()
            .find(|e| e.id == receipt.origin)
            .unwrap();
        assert!(matches!(returned.payload, Payload::LostFound {
            moment: FindMoment::Returned, witness: Some(j), .. } if j == witness));
        // The hand-back stands on the witness's naming, by id, with who saw
        // it, where, which thing and when: typed evidence, not proximity.
        let named = sim.s.lost.last.as_ref().unwrap().named_event;
        let seen = returned.cause(named);
        assert_eq!(
            (seen.why, seen.who, seen.place, seen.thing),
            (Why::Witnessed, Some(witness), Some(cafe), Some(thing))
        );
        assert_eq!(seen.at, sim.s.event(named).map(|e| e.time));
        assert!(
            returned
                .causes()
                .iter()
                .any(|c| c.why == Why::Custody && c.thing == Some(thing))
        );
        assert_eq!(sim.get(owner).bonds[&finder].favor_event, Some(1));
        assert!(
            sim.lost_thanks_offer(owner).is_none(),
            "not a same-minute routine"
        );

        let nearby = (0..sim.s.data.rooms.len())
            .find(|&r| {
                r != cafe
                    && sim.s.data.district(r) == sim.s.data.district(cafe)
                    && sim
                        .s
                        .data
                        .route_for(owner, r, cafe)
                        .is_some_and(|route| route.len() == 1)
                    && sim.travel_minutes(owner, r, cafe) < 30
            })
            .expect("the public cafe has a nearby room reached on foot");
        move_to(&mut sim, owner, nearby);
        sim.s.clock.now += 1440; // Saturday, no interrupted shift.
        let later = sim.s.clock.now;
        let a = sim.edit(owner);
        a.hunger = 35;
        a.fatigue = 20;
        a.last_chat = 0;
        a.plan = None;
        a.intention = None;
        let a = sim.edit(finder);
        a.act = Rest;
        a.start = later - 30;
        a.end = later + 120;
        a.last_chat = 0;

        // Same return, warmth, ownership, clock and residents: remove only the
        // one intentional opportunity, never fake a different trust score.
        let record = sim.s.lost.thanks.take();
        let control = sim.choose(owner).0;
        assert!(
            !control
                .why
                .as_ref()
                .is_some_and(|w| w.provider == THANK_FINDER)
        );
        sim.s.lost.thanks = record;
        let (choice, explained, _, _) = sim.choose(owner);
        assert_eq!(
            choice.why.as_ref().unwrap().provider,
            THANK_FINDER,
            "{explained}"
        );
        assert_eq!(
            (choice.act, choice.to, choice.peer),
            (Personal, cafe, Some(finder))
        );
        assert_ne!(
            control.to, choice.to,
            "the return changed where the resident went"
        );
        assert_eq!(sim.reason(owner, &choice)[0].event, receipt.origin);

        sim.run_plan(owner, choice);
        assert_eq!(sim.get(owner).act, Travel);
        assert_eq!(sim.get(owner).target, cafe);
        assert!(
            sim.lost_thanks_offer(owner).is_none(),
            "no second outing was offered"
        );
        sim.s.clock.now = sim.get(owner).end;
        sim.finish(owner);
        let arrival = sim.get(owner).plan.clone().unwrap();
        sim.run_plan(owner, arrival);
        assert_eq!(
            sim.get(finder).act,
            Rest,
            "thanks did not interrupt the finder"
        );
        assert!(
            sim.s.lost.thanks.is_none(),
            "the return cannot restart this after arrival"
        );
        let thanks = sim.s.events.iter().rev().find(|e|
            matches!(e.payload, Payload::ReturnThanks { origin, thanked: true } if origin == receipt.origin)
        ).expect("owner's later visit had a visible outcome");
        assert_eq!(
            (thanks.actor, thanks.room, thanks.peer),
            (owner, cafe, Some(finder))
        );
        assert!(thanks.parents.contains(&receipt.origin));
        let answers = thanks.cause(receipt.origin);
        assert_eq!(
            (answers.why, answers.who, answers.place),
            (Why::Answers, Some(finder), Some(cafe))
        );
        // Following the thank-you back reaches the witness's naming.
        let (chain, _) = sim.chain(thanks.id);
        assert!(
            chain.contains(&receipt.origin) && chain.contains(&named),
            "{chain:?}"
        );
        assert!(
            sim.effects(named)
                .iter()
                .any(|(e, c)| *e == receipt.origin && c.why == Why::Witnessed)
        );
        assert_eq!(
            sim.get(owner).bonds[&finder].favor_event,
            Some(1),
            "existing debt was not changed"
        );
    }

    #[test]
    fn a_reminder_or_solo_recovery_does_not_create_a_thank_you_trip() {
        let (mut sim, owner, witness, _, _) = staged();
        sim.edit(witness).seat = Some(0);
        let cafe = sim.s.lost.open.as_ref().unwrap().venue;
        sim.leaving_table(owner, cafe);
        assert_eq!(
            sim.s.lost.last.as_ref().unwrap().stage,
            FindStage::Closed(FindEnd::Reminded)
        );
        assert!(sim.s.lost.thanks.is_none());
        let (mut sim, owner, witness, _, _) = staged();
        let cafe = sim.s.lost.open.as_ref().unwrap().venue;
        let away = sim.s.data.people[witness].home;
        move_to(&mut sim, witness, away);
        sim.leaving_table(owner, cafe);
        sim.lost_found_here(owner);
        assert_eq!(
            sim.s.lost.last.as_ref().unwrap().stage,
            FindStage::Closed(FindEnd::Recovered)
        );
        assert!(
            sim.s.lost.thanks.is_none(),
            "a recovery with no helper does not mint credit"
        );
    }
}
