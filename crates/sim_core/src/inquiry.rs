//! Inquiries: when belongings go missing more than once, a resident looks into it.
//!
//! The incidents are the island's own lost things (`lost_found.rs`): an owner
//! leaves something on a counter table with nobody left to call after them,
//! and some hours later, still without it, they say it has gone missing. That
//! report is a claim - the owner's word - and nothing more.
//!
//! A second report within a week opens a case only when the recorded history
//! gives a reason to connect the two: both went missing at the same venue, or
//! the same resident sat at both tables (a person to ask, never a suspect).
//! Two reports with nothing in common are logged as a weak lead that nobody
//! acts on.
//!
//! The case goes to the resident of that district who cares most about the
//! community and has no part in either report. They walk to each venue and
//! look for the thing themselves, and question the residents who were at the
//! table when it was set down. What they find is kept in three tiers that the
//! Preview shows apart: the owner's claim, a witness's statement, and what the
//! investigator saw with their own eyes. A report with a statement or a
//! sighting is explained as mislaid; the case is ruled out once every report
//! is explained. A report with only the owner's word after three days leaves
//! the case open, and nobody is blamed. No rule here reads wealth, species,
//! popularity or a hidden culprit; there is no culprit to read.
//!
//! What it changes: the investigator's own day (real walks to the venues and
//! talks with witnesses), the thing coming back when the investigator finds it
//! lying where it was left (the ordinary lost-and-found picks it up from
//! there), and an owner told that a witness saw them set it down keeps their
//! things in hand at the tables for a week.
use super::*;

/// How long an owner goes without their thing before saying it is missing.
const NOTICE: Minute = 6 * 60;
/// How far apart two reports can be and still be looked at together.
const WINDOW: Minute = 7 * 1440;
/// How long a case runs before what is still unexplained is left open.
const CASE_DAYS: Minute = 3 * 1440;
/// Quiet after a case closes before another can open.
const QUIET: Minute = 10 * 1440;
/// How long an owner told they set their thing down keeps hold of things.
const CAREFUL: Minute = 7 * 1440;
/// Cases kept for the Preview after they close.
const KEEP_CLOSED: usize = 4;
/// The provider name on the investigator's choices.
pub const INQUIRY: &str = "inquiry";

/// What kind of knowledge a step of a case stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Evidence {
    /// Someone's word that something happened, not checked by anyone.
    Claim,
    /// A resident who was there says what they saw.
    Statement,
    /// The investigator saw it for themselves.
    Seen,
    /// What the investigator concluded from the steps before.
    Conclusion,
    /// Neither: the investigator's own movements.
    Visit,
}

impl Evidence {
    pub fn label(self) -> &'static str {
        match self {
            Evidence::Claim => "Claim",
            Evidence::Statement => "Witness",
            Evidence::Seen => "Seen",
            Evidence::Conclusion => "Conclusion",
            Evidence::Visit => "Inquiry",
        }
    }
}

/// One step of an inquiry, for events.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    /// An owner said their thing had gone missing.
    Reported,
    /// Two reports had nothing in recorded history in common.
    WeakLead,
    Opened,
    Visited,
    Statement,
    Seen,
    /// The investigator told an owner what was found.
    Told,
    RuledOut,
    LeftOpen,
}

impl Step {
    pub fn kind(self) -> &'static str {
        match self {
            Step::Reported => "reported missing",
            Step::WeakLead => "weak lead",
            Step::Opened => "opened",
            Step::Visited => "visited",
            Step::Statement => "statement",
            Step::Seen => "seen",
            Step::Told => "told",
            Step::RuledOut => "ruled out",
            Step::LeftOpen => "left open",
        }
    }
    pub fn evidence(self) -> Evidence {
        match self {
            Step::Reported | Step::WeakLead => Evidence::Claim,
            Step::Statement => Evidence::Statement,
            Step::Seen => Evidence::Seen,
            Step::Visited | Step::Told => Evidence::Visit,
            Step::Opened | Step::RuledOut | Step::LeftOpen => Evidence::Conclusion,
        }
    }
}

/// What tied two reports together, read from recorded history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Link {
    /// Both were left at this venue.
    SameVenue(Id),
    /// This resident was at both tables when the things were set down.
    SharedWitness(Id),
}

/// A thing its owner has gone without since leaving it behind, not yet said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Pending {
    thing: u32,
    owner: Id,
    site: Id,
    since: Minute,
    origin: u64,
    seen: Vec<Id>,
}

/// One owner's report of a missing thing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub thing: u32,
    /// The thing's name when it was reported; it may be gone since.
    pub what: String,
    pub owner: Id,
    /// The venue the owner last had it at.
    pub site: Id,
    pub at: Minute,
    /// The owner's report event.
    pub claim: u64,
    /// The left-behind event in the lost-and-found story.
    pub origin: u64,
    /// Residents recorded at the table when it was set down. These are the
    /// people to ask; the Preview names one only once they have spoken.
    pub witnesses: Vec<Id>,
    /// Statements given: (witness, event).
    pub statements: Vec<(Id, u64)>,
    /// The investigator's own sighting of the thing, if any.
    pub seen: Option<u64>,
    /// Whether the owner has been told what was found.
    pub told: bool,
}

impl Report {
    /// Whether anything beyond the owner's word explains it.
    pub fn explained(&self) -> bool {
        !self.statements.is_empty() || self.seen.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaseEnd {
    /// Every report had an ordinary explanation; the link is ruled out.
    RuledOut,
    /// Something is still unexplained; nobody is blamed.
    LeftOpen,
}

/// One recorded step, kept with the case so it outlives the event ring.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseStep {
    pub event: u64,
    pub at: Minute,
    pub actor: Id,
    pub room: Id,
    pub step: Step,
    pub note: String,
}

/// One inquiry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Case {
    pub id: u32,
    pub investigator: Id,
    pub reports: Vec<Report>,
    pub link: Link,
    pub opened_at: Minute,
    /// Venues the investigator has been to.
    pub visited: Vec<Id>,
    pub steps: Vec<CaseStep>,
    pub end: Option<CaseEnd>,
    pub closed_at: Minute,
}

impl Case {
    /// The first event the case stands on: its thread's root.
    pub fn origin(&self) -> u64 {
        self.reports.first().map_or(0, |r| r.claim)
    }
    /// Venues still to visit, in report order.
    pub fn sites_left(&self) -> impl Iterator<Item = Id> + '_ {
        let mut seen = vec![];
        self.reports
            .iter()
            .filter(|r| !r.explained())
            .map(|r| r.site)
            .filter(move |s| {
                let fresh = !seen.contains(s);
                seen.push(*s);
                fresh
            })
            .filter(|s| !self.visited.contains(s))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Inquiries {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pending: Vec<Pending>,
    /// Reports not yet in a case, newest last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reports: Vec<Report>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    open: Option<Case>,
    #[serde(default, skip_serializing_if = "VecDeque::is_empty")]
    closed: VecDeque<Case>,
    #[serde(default)]
    quiet_until: Minute,
    #[serde(default)]
    next: u32,
    /// Owners keeping their things in hand at tables, until this minute.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    careful: BTreeMap<Id, Minute>,
}

impl Inquiries {
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl Sim {
    /// The case under way, or else the latest one closed.
    pub fn inquiry(&self) -> Option<&Case> {
        self.s
            .inquiry
            .open
            .as_ref()
            .or(self.s.inquiry.closed.back())
    }

    /// Every case still kept, oldest first, the open one last.
    pub fn inquiries(&self) -> impl Iterator<Item = &Case> {
        self.s
            .inquiry
            .closed
            .iter()
            .chain(self.s.inquiry.open.iter())
    }

    /// Whether this owner is keeping their things in hand after being told.
    pub(super) fn keeps_hold(&self, i: Id) -> bool {
        self.s
            .inquiry
            .careful
            .get(&i)
            .is_some_and(|&until| self.s.clock.now < until)
    }

    /// The owner walked off without their thing: start counting.
    pub(super) fn note_left_behind(&mut self, thing: u32, owner: Id, site: Id, origin: u64) {
        let seen = self
            .lost_find()
            .filter(|f| f.thing == thing)
            .map_or_else(Vec::new, |f| f.seen.clone());
        let q = &mut self.s.inquiry;
        if q.pending
            .iter()
            .any(|p| p.thing == thing && p.origin == origin)
        {
            return;
        }
        q.pending.push(Pending {
            thing,
            owner,
            site,
            since: self.s.clock.now,
            origin,
            seen,
        });
    }

    /// The lost-and-found story ended with the thing back with its owner.
    pub(super) fn lost_thing_home(&mut self, thing: u32) {
        self.s.inquiry.pending.retain(|p| p.thing != thing);
    }

    fn has_back(&self, owner: Id, thing: u32) -> bool {
        self.thing(thing)
            .is_some_and(|r| matches!(r.place, Place::Carried(j) | Place::Worn(j) if j == owner))
    }

    #[allow(clippy::too_many_arguments)]
    fn inquiry_log(
        &mut self,
        actor: Id,
        peer: Option<Id>,
        case: u32,
        origin: u64,
        step: Step,
        note: String,
        causes: Vec<Cause>,
    ) -> u64 {
        let id = self.log_caused(
            actor,
            "inquiry",
            step.kind(),
            peer,
            note.clone(),
            Payload::Inquiry { case, origin, step },
            causes,
        );
        let room = self.get(actor).room;
        if let Some(c) = self.s.inquiry.open.as_mut().filter(|c| c.id == case) {
            c.steps.push(CaseStep {
                event: id,
                at: self.s.clock.now,
                actor,
                room,
                step,
                note,
            });
        }
        id
    }

    /// After any action: an owner noticing their thing is gone, a case
    /// opening on two related reports, and the investigator's own look round
    /// a venue they have walked to.
    pub(super) fn inquiry_here(&mut self, i: Id) {
        if self.s.data.people[i].machine.is_some() {
            return;
        }
        self.notice_missing(i);
        self.investigate_here(i);
    }

    fn notice_missing(&mut self, i: Id) {
        let now = self.s.clock.now;
        let Some(k) = self.s.inquiry.pending.iter().position(|p| p.owner == i) else {
            return;
        };
        let p = self.s.inquiry.pending[k].clone();
        if self.has_back(i, p.thing) {
            self.s.inquiry.pending.remove(k);
            return;
        }
        if now < p.since + NOTICE {
            return;
        }
        self.s.inquiry.pending.remove(k);
        let what = self.things.name(p.thing);
        let what = if what.is_empty() {
            "belongings".to_string()
        } else {
            what
        };
        let note = format!(
            "{} said their {what} had gone missing; they last had it at the {}",
            self.who_is(i),
            self.s.data.rooms[p.site].name
        );
        let claim = self.inquiry_log(
            i,
            None,
            0,
            0,
            Step::Reported,
            note.clone(),
            vec![
                Cause::new(p.origin, Why::Follows)
                    .thing(p.thing)
                    .place(p.site),
            ],
        );
        self.remember(i, claim, note);
        self.s.inquiry.reports.retain(|r| now < r.at + WINDOW);
        self.s.inquiry.reports.push(Report {
            thing: p.thing,
            what,
            owner: i,
            site: p.site,
            at: now,
            claim,
            origin: p.origin,
            witnesses: p.seen,
            statements: vec![],
            seen: None,
            told: false,
        });
        self.maybe_open_case(i);
    }

    /// What recorded history ties the newest report to an earlier one.
    fn link_of(a: &Report, b: &Report) -> Option<Link> {
        if a.site == b.site {
            return Some(Link::SameVenue(a.site));
        }
        a.witnesses
            .iter()
            .copied()
            .find(|w| b.witnesses.contains(w) && *w != a.owner && *w != b.owner)
            .map(Link::SharedWitness)
    }

    fn maybe_open_case(&mut self, reporter: Id) {
        let now = self.s.clock.now;
        let q = &self.s.inquiry;
        if q.open.is_some() || now < q.quiet_until || q.reports.len() < 2 {
            return;
        }
        let newest = q.reports.last().unwrap().clone();
        let earlier = q.reports[..q.reports.len() - 1]
            .iter()
            .rev()
            .find_map(|r| Self::link_of(r, &newest).map(|l| (r.clone(), l)));
        let Some((first, link)) = earlier else {
            // Two things missing with nothing recorded in common: a weak lead,
            // written down so it can be found later, and nobody acts on it.
            let prior = &q.reports[q.reports.len() - 2];
            if prior.owner == newest.owner && prior.thing == newest.thing {
                return;
            }
            let note = format!(
                "{}'s {} at the {} and {}'s {} at the {} went missing days apart, but no table, venue or witness was shared; nobody looked into it further",
                self.who_is(prior.owner),
                prior.what,
                self.s.data.rooms[prior.site].name,
                self.who_is(newest.owner),
                newest.what,
                self.s.data.rooms[newest.site].name,
            );
            let causes = vec![
                Cause::new(prior.claim, Why::Recorded),
                Cause::new(newest.claim, Why::Recorded),
            ];
            self.inquiry_log(reporter, None, 0, 0, Step::WeakLead, note, causes);
            return;
        };
        let Some(investigator) = self.choose_investigator(&[&first, &newest]) else {
            return;
        };
        self.s
            .inquiry
            .reports
            .retain(|r| r.claim != first.claim && r.claim != newest.claim);
        let q = &mut self.s.inquiry;
        q.next += 1;
        let id = q.next;
        q.open = Some(Case {
            id,
            investigator,
            reports: vec![first.clone(), newest.clone()],
            link,
            opened_at: now,
            visited: vec![],
            steps: vec![],
            end: None,
            closed_at: 0,
        });
        let because = match link {
            Link::SameVenue(room) => {
                format!("both were last had at the {}", self.s.data.rooms[room].name)
            }
            Link::SharedWitness(w) => {
                format!("{} had been at both tables", self.who_is(w))
            }
        };
        let note = format!(
            "{} began looking into two missing things - {}'s {} and {}'s {} - because {because}",
            self.who_is(investigator),
            self.who_is(first.owner),
            first.what,
            self.who_is(newest.owner),
            newest.what,
        );
        let causes = vec![
            Cause::new(first.claim, Why::Recorded).who(first.owner),
            Cause::new(newest.claim, Why::Recorded).who(newest.owner),
        ];
        let origin = first.claim;
        let ev = self.inquiry_log(
            investigator,
            None,
            id,
            origin,
            Step::Opened,
            note.clone(),
            causes,
        );
        self.remember(investigator, ev, note);
    }

    /// The district resident who cares most about the community and has no
    /// part in any report: not an owner, not a witness to ask.
    fn choose_investigator(&self, reports: &[&Report]) -> Option<Id> {
        let district = self.s.data.district(reports.last()?.site);
        let involved = |j: Id| {
            reports
                .iter()
                .any(|r| r.owner == j || r.witnesses.contains(&j))
        };
        self.s
            .data
            .people
            .iter()
            .enumerate()
            .filter(|(j, p)| {
                p.is_active()
                    && !p.is_tourist()
                    && p.machine.is_none()
                    && p.age >= 18
                    && self.s.data.district(p.home) == district
                    && !involved(*j)
            })
            .max_by_key(|(j, p)| (p.community, std::cmp::Reverse(*j)))
            .map(|(j, _)| j)
    }

    /// Where the thing is now, if the investigator can see it from here.
    fn sighting(&self, i: Id, r: &Report) -> Option<String> {
        let room = self.get(i).room;
        if room != r.site {
            return None;
        }
        let place = self.thing(r.thing)?.place;
        let venue = &self.s.data.rooms[room].name;
        match place {
            Place::Room(x) if x == room => Some(format!("still lying on a table at the {venue}")),
            // The ordinary lost-and-found had the investigator pick it up on arrival.
            Place::Carried(j) if j == i => Some(format!(
                "still lying where it had been left at the {venue}, and picked it up"
            )),
            Place::Stored(c) if self.s.data.containers[c].room == Some(room) => Some(format!(
                "waiting for its owner in the {}",
                self.s.data.containers[c].name
            )),
            _ => None,
        }
    }

    fn investigate_here(&mut self, i: Id) {
        if self
            .s
            .inquiry
            .open
            .as_ref()
            .is_none_or(|c| c.investigator != i)
        {
            return;
        }
        let case = self.s.inquiry.open.clone().unwrap();
        let room = self.get(i).room;
        if !case.visited.contains(&room) && case.reports.iter().any(|r| r.site == room) {
            let mut sightings = vec![];
            for (k, r) in case.reports.iter().enumerate() {
                if r.site == room
                    && r.seen.is_none()
                    && let Some(where_) = self.sighting(i, r)
                {
                    sightings.push((k, where_));
                }
            }
            let note = if sightings.is_empty() {
                format!(
                    "{} went to the {} to look for the missing things and found no sign of them",
                    self.who_is(i),
                    self.s.data.rooms[room].name
                )
            } else {
                format!(
                    "{} went to the {} to look for the missing things",
                    self.who_is(i),
                    self.s.data.rooms[room].name
                )
            };
            let visit = self.inquiry_log(
                i,
                None,
                case.id,
                case.origin(),
                Step::Visited,
                note,
                vec![Cause::new(
                    case.steps.last().map_or(0, |s| s.event),
                    Why::Follows,
                )],
            );
            self.s.inquiry.open.as_mut().unwrap().visited.push(room);
            for (k, where_) in sightings {
                let r = &case.reports[k];
                let note = format!(
                    "{} found {}'s {} {where_}",
                    self.who_is(i),
                    self.who_is(r.owner),
                    r.what
                );
                let ev = self.inquiry_log(
                    i,
                    None,
                    case.id,
                    case.origin(),
                    Step::Seen,
                    note,
                    vec![
                        Cause::new(visit, Why::Follows).place(room),
                        Cause::new(r.origin, Why::Custody)
                            .thing(r.thing)
                            .place(room),
                    ],
                );
                self.s.inquiry.open.as_mut().unwrap().reports[k].seen = Some(ev);
            }
            self.settle_case();
        }
    }

    /// What a conversation does for the case: a witness tells the
    /// investigator what they saw, and an owner hears what was found.
    pub(super) fn inquiry_talk(&mut self, i: Id, j: Id, conversation: u64) {
        if self
            .s
            .inquiry
            .open
            .as_ref()
            .is_none_or(|c| c.investigator != i && c.investigator != j)
        {
            return;
        }
        let case = self.s.inquiry.open.clone().unwrap();
        let other = if i == case.investigator {
            j
        } else if j == case.investigator {
            i
        } else {
            return;
        };
        let inv = case.investigator;
        for (k, r) in case.reports.iter().enumerate() {
            if r.witnesses.contains(&other) && !r.statements.iter().any(|(w, _)| *w == other) {
                let note = format!(
                    "{} told {} they had seen {} set the {} down at the {} table and get up without it",
                    self.who_is(other),
                    self.who_is(inv),
                    self.who_is(r.owner),
                    r.what,
                    self.s.data.rooms[r.site].name
                );
                let ev = self.inquiry_log(
                    other,
                    Some(inv),
                    case.id,
                    case.origin(),
                    Step::Statement,
                    note.clone(),
                    vec![
                        Cause::new(conversation, Why::Talk).who(inv),
                        Cause::new(self.case_last(), Why::Follows),
                        Cause::new(r.origin, Why::Witnessed)
                            .who(other)
                            .place(r.site)
                            .thing(r.thing),
                    ],
                );
                self.remember(inv, ev, note);
                self.s.inquiry.open.as_mut().unwrap().reports[k]
                    .statements
                    .push((other, ev));
            }
        }
        let case = self.s.inquiry.open.clone().unwrap();
        for (k, r) in case.reports.iter().enumerate() {
            if r.owner == other && r.seen.is_none() && self.has_back(other, r.thing) {
                // The investigator sees it back in the owner's hands: the
                // ordinary lost-and-found already brought it home.
                let note = format!(
                    "{} saw {}'s {} back in their hands; it had only been mislaid",
                    self.who_is(inv),
                    self.who_is(other),
                    r.what
                );
                let ev = self.inquiry_log(
                    inv,
                    Some(other),
                    case.id,
                    case.origin(),
                    Step::Seen,
                    note,
                    vec![
                        Cause::new(conversation, Why::Talk).who(other),
                        Cause::new(self.case_last(), Why::Follows),
                    ],
                );
                let open = self.s.inquiry.open.as_mut().unwrap();
                open.reports[k].seen = Some(ev);
                open.reports[k].told = true;
            }
        }
        let case = self.s.inquiry.open.clone().unwrap();
        for (k, r) in case.reports.iter().enumerate() {
            if r.owner != other || r.told || !r.explained() {
                continue;
            }
            let (because, cause) = match (r.statements.first(), r.seen) {
                (Some(&(w, ev)), _) => (
                    format!("{} had seen them set it down and leave it", self.who_is(w)),
                    Cause::new(ev, Why::Witnessed).who(w).place(r.site),
                ),
                (None, Some(ev)) => (
                    format!(
                        "{} had seen it at the {}",
                        self.who_is(inv),
                        self.s.data.rooms[r.site].name
                    ),
                    Cause::new(ev, Why::Follows).place(r.site),
                ),
                (None, None) => unreachable!("explained"),
            };
            let careful = !r.statements.is_empty();
            let mut note = format!(
                "{} told {} their {} had been left behind, not taken: {because}",
                self.who_is(inv),
                self.who_is(other),
                r.what
            );
            if careful {
                note.push_str(&format!(
                    "; {} kept their things in hand at the tables after that",
                    self.who_is(other)
                ));
            }
            let ev = self.inquiry_log(
                inv,
                Some(other),
                case.id,
                case.origin(),
                Step::Told,
                note.clone(),
                vec![cause, Cause::new(conversation, Why::Talk).who(other)],
            );
            self.remember(other, ev, note);
            self.s.inquiry.open.as_mut().unwrap().reports[k].told = true;
            if careful {
                let until = self.s.clock.now + CAREFUL;
                self.s.inquiry.careful.insert(other, until);
            }
        }
        self.settle_case();
    }

    /// What the case asks of a resident's next choice: the investigator
    /// questions a witness or tells an owner in the same room, or walks to
    /// a venue they have not yet looked at. Returns (act, room, score, peer).
    pub(super) fn inquiry_offer(&self, i: Id) -> Option<(Act, Id, i32, Option<Id>)> {
        let case = self.s.inquiry.open.as_ref()?;
        if case.investigator != i || self.on_shift(i) {
            return None;
        }
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let now = self.s.clock.now;
        if a.fatigue >= 800 || a.hunger >= 200 || a.ill_until > now {
            return None;
        }
        let room = a.room;
        if now >= a.last_chat + 30 {
            let here = |j: &Id| *j != i && self.present[room].contains(j) && self.available(*j);
            let witness = case.reports.iter().find_map(|r| {
                r.witnesses
                    .iter()
                    .find(|w| here(w) && !r.statements.iter().any(|(s, _)| s == *w))
                    .copied()
            });
            if let Some(w) = witness {
                return Some((Talk, room, 130 + p.community / 4, Some(w)));
            }
            let owner = case
                .reports
                .iter()
                .find(|r| r.explained() && !r.told && here(&r.owner))
                .map(|r| r.owner);
            if let Some(o) = owner {
                return Some((Talk, room, 125 + p.community / 4, Some(o)));
            }
        }
        let site = case.sites_left().next()?;
        let walk = self.walk_estimate(i, room, site)?;
        (walk <= 90).then_some((
            Personal,
            site,
            104 + p.community / 4 - walk as i32 / 6,
            None,
        ))
    }

    /// Rule the link out once every report is explained. The case stays
    /// in hand until the investigator has told each owner (or its time runs
    /// out), so the telling can still change what the owners do.
    fn settle_case(&mut self) {
        let Some(case) = self.s.inquiry.open.clone() else {
            return;
        };
        if case.end.is_some() {
            if case.reports.iter().all(|r| r.told) {
                self.close_case(CaseEnd::RuledOut);
            }
            return;
        }
        if !case.reports.iter().all(Report::explained) {
            return;
        }
        let causes = case
            .reports
            .iter()
            .filter_map(|r| r.statements.first().map(|s| s.1).or(r.seen))
            .map(|e| Cause::new(e, Why::Follows))
            .collect();
        let note = format!(
            "{} found nothing linking the two: each had been left behind by its owner, and nobody had taken anything",
            self.who_is(case.investigator)
        );
        self.inquiry_log(
            case.investigator,
            None,
            case.id,
            case.origin(),
            Step::RuledOut,
            note,
            causes,
        );
        self.s.inquiry.open.as_mut().unwrap().end = Some(CaseEnd::RuledOut);
        if case.reports.iter().all(|r| r.told) {
            self.close_case(CaseEnd::RuledOut);
        }
    }

    /// Each tick: a case past its time is left open with what is unexplained.
    pub(super) fn inquiry_deadline(&mut self) {
        let now = self.s.clock.now;
        if self
            .s
            .inquiry
            .open
            .as_ref()
            .is_none_or(|c| now < c.opened_at + CASE_DAYS)
        {
            return;
        }
        let case = self.s.inquiry.open.clone().unwrap();
        if let Some(end) = case.end {
            // Ruled out already; owners not met in time are simply not told.
            return self.close_case(end);
        }
        let open: Vec<String> = case
            .reports
            .iter()
            .filter(|r| !r.explained())
            .map(|r| format!("{}'s {}", self.who_is(r.owner), r.what))
            .collect();
        let note = format!(
            "{} could not account for {}: there was only the owner's word that it went missing, so nobody was blamed and the case stayed open",
            self.who_is(case.investigator),
            open.join(" or ")
        );
        let last = case.steps.last().map_or(0, |s| s.event);
        self.inquiry_log(
            case.investigator,
            None,
            case.id,
            case.origin(),
            Step::LeftOpen,
            note,
            vec![Cause::new(last, Why::Follows)],
        );
        self.close_case(CaseEnd::LeftOpen);
    }

    fn close_case(&mut self, end: CaseEnd) {
        let now = self.s.clock.now;
        let q = &mut self.s.inquiry;
        if let Some(mut c) = q.open.take() {
            c.end.get_or_insert(end);
            c.closed_at = now;
            q.closed.push_back(c);
            while q.closed.len() > KEEP_CLOSED {
                q.closed.pop_front();
            }
        }
        q.quiet_until = now + QUIET;
    }

    /// The open case's latest step: the next step's parent.
    fn case_last(&self) -> u64 {
        self.s
            .inquiry
            .open
            .as_ref()
            .and_then(|c| c.steps.last())
            .map_or(0, |s| s.event)
    }

    fn who_is(&self, i: Id) -> String {
        self.s.data.people[i].name.clone()
    }
}

#[cfg(test)]
mod tests;
