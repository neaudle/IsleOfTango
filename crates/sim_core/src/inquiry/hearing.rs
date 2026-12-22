//! Hearings: what the island decides once a taking is proven, and the rare
//! case of a resident sent away on the mainland boat.
//!
//! A hearing is held only on a proven report (`Report::proven`): the
//! investigator saw the thing in a resident's hands, and someone who was in
//! the room saw that same resident pick it up. The owner's word alone never
//! gets this far. The investigator puts the evidence to the resident in
//! person - a real conversation, wherever they meet, with anyone else in the
//! room there to hear it - and the resident gives the thing up.
//!
//! The decision is bounded and reads only the record: a first proven taking
//! is a warning, kept on the island's record for a year. A second proven
//! taking by a resident already warned is the island's one serious case, and
//! the ruling is that they leave on the next mainland boat. Two things stop
//! that: a child at home in their care, or no boat that calls. Then the
//! warning stands instead.
//!
//! An order to leave is not a departure. The resident goes on with their days
//! until a mainland boat is actually booked to land; then they walk to the
//! harbour and wait for it. A boat turned back by the weather leaves them on
//! the island, waiting for the next. Only boarding a boat that came in takes
//! them off the roster: their slot and history stay, their home, workplace
//! and the people closest to them are told, and what changed is written down.
use super::*;

/// How long a proven case waits for its hearing before nothing is decided.
pub(super) const HEARING_WAIT: Minute = 4 * 1440;
/// How long a hearing's warning stays on the island's record.
const WARNING_KEEPS: Minute = 365 * 1440;
/// How soon before a booked boat the resident sets out for the harbour.
const SET_OUT_BEFORE: Minute = 180;
/// How long a boat that came in waits at the harbour.
const BOAT_WAITS: Minute = 120;
/// How well a resident must know someone to count among their close ties.
const CLOSE_TIE: u32 = 8;

/// What a hearing decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ruling {
    /// A first proven taking: the thing goes back, and a warning is recorded.
    Warned,
    /// A second, but the island would not send them away (a child in their
    /// care, or no boat); the first warning stands.
    WarnedAgain,
    /// A second proven taking after a warning: leave on the next boat.
    Exiled,
}

impl Ruling {
    pub fn label(self) -> &'static str {
        match self {
            Ruling::Warned => "Warned",
            Ruling::WarnedAgain => "Warned again",
            Ruling::Exiled => "Ordered to leave the island",
        }
    }
}

/// A resident a hearing ordered off the island, waiting or gone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exile {
    pub person: Id,
    pub case: u32,
    /// The case's thread root, so every step reads as one story.
    pub origin: u64,
    pub ruled_at: Minute,
    /// The ruling event.
    pub ruling: u64,
    /// The landing minute of the boat they have set out for, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_out_for: Option<Minute>,
    /// The latest set-out event.
    #[serde(default)]
    pub set_out: u64,
    /// Boats they set out for that did not come in.
    #[serde(default)]
    pub missed: u32,
    /// When they left the island, once they have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_at: Option<Minute>,
    /// The departure event.
    #[serde(default)]
    pub departure: u64,
    /// The harbour they left from.
    #[serde(default)]
    pub harbor: Id,
}

impl Sim {
    /// Everyone a hearing has ordered off the island, in ruling order.
    pub fn exiles(&self) -> impl Iterator<Item = &Exile> {
        self.s.inquiry.exiles.iter()
    }

    /// Whether this resident is under an order to leave they have not yet
    /// carried out.
    pub(super) fn ordered_away(&self, j: Id) -> bool {
        self.s
            .inquiry
            .exiles
            .iter()
            .any(|e| e.person == j && e.left_at.is_none())
    }

    /// A child in this resident's care, still living on the island.
    fn child_in_their_care(&self, who: Id) -> Option<Id> {
        self.s
            .data
            .people
            .iter()
            .find(|p| {
                p.is_active()
                    && p.born_at.is_some()
                    && p.age < 18
                    && (p.family.caregivers.contains(&who) || p.family.parents.contains(&who))
            })
            .map(|p| p.id)
    }

    /// Log an outcome step under its case, whether the case is still open
    /// (the owner not yet told) or already closed.
    #[allow(clippy::too_many_arguments)]
    fn log_outcome(
        &mut self,
        case: u32,
        origin: u64,
        actor: Id,
        peer: Option<Id>,
        step: Step,
        note: String,
        causes: Vec<Cause>,
    ) -> u64 {
        let id = self.inquiry_log(actor, peer, case, origin, step, note.clone(), causes);
        let at = self.s.clock.now;
        let room = self.get(actor).room;
        if let Some(c) = self.s.inquiry.closed.iter_mut().find(|c| c.id == case) {
            c.steps.push(CaseStep {
                event: id,
                at,
                actor,
                room,
                step,
                note,
            });
        }
        id
    }

    /// The investigator's next move on a proven case: put it to the
    /// resident if they are here, or walk to where they are working.
    pub(super) fn hearing_offer(&self, i: Id, case: &Case) -> Option<(Act, Id, i32, Option<Id>)> {
        let (_, who) = case.awaiting_hearing()?;
        let a = self.get(i);
        let now = self.s.clock.now;
        let room = a.room;
        let p = &self.s.data.people[i];
        if self.present[room].contains(&who) {
            return (now >= a.last_chat + 30 && self.available(who)).then_some((
                Talk,
                room,
                140 + p.community / 4,
                Some(who),
            ));
        }
        // Where someone works is common knowledge; where they are otherwise is not.
        let job = self.active_resident(who)?.job;
        let venue = &self.s.data.rooms[job];
        if !self.on_shift(who) || job == room || venue.private || venue.rule() != Entry::Public {
            return None;
        }
        let walk = self.walk_estimate(i, room, job)?;
        (walk <= 90).then_some((Personal, job, 112 + p.community / 4 - walk as i32 / 6, None))
    }

    /// The hearing: the investigator, in conversation with the resident the
    /// evidence points to, puts it to them, takes the thing back, and decides.
    pub(super) fn hold_hearing(&mut self, k: usize, conversation: u64) {
        let Some(case) = self.s.inquiry.open.clone() else {
            return;
        };
        let r = case.reports[k].clone();
        let Some(who) = r.proven() else {
            return;
        };
        let (Some((_, seen_ev)), Some((witness, _, said_ev))) = (r.in_hands, r.pickup) else {
            return;
        };
        let inv = case.investigator;
        let now = self.s.clock.now;
        let room = self.get(inv).room;
        let audience: Vec<Id> = self.present[room]
            .iter()
            .copied()
            .filter(|&j| {
                j != inv
                    && j != who
                    && self
                        .active_resident(j)
                        .is_some_and(|p| p.machine.is_none() && !p.is_tourist())
            })
            .take(4)
            .collect();
        // The thing changes hands first: the investigator takes it back for its owner.
        let mut custody = None;
        if self
            .thing(r.thing)
            .is_some_and(|t| t.place == Place::Carried(who))
            && self.can_hold(inv, r.thing)
        {
            self.set_place(r.thing, Place::Carried(inv));
            self.handle(r.thing, inv);
            let note = format!(
                "{} handed {}'s {} over to {}",
                self.who_is(who),
                self.who_is(r.owner),
                r.what,
                self.who_is(inv)
            );
            custody = Some(self.log_object(
                who,
                Some(inv),
                "give",
                r.thing,
                Place::Carried(who),
                ObjectAct::Gave,
                note,
            ));
        }
        let warned = self
            .s
            .inquiry
            .warnings
            .get(&who)
            .copied()
            .filter(|&(at, _)| now < at + WARNING_KEEPS);
        let child = self.child_in_their_care(who);
        let boat = self.tourist_ferry().is_some();
        let ruling = match (warned, child, boat) {
            (None, _, _) => Ruling::Warned,
            (Some(_), None, true) => Ruling::Exiled,
            (Some(_), _, _) => Ruling::WarnedAgain,
        };
        let names = |ids: &[Id]| {
            ids.iter()
                .map(|&j| self.who_is(j))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let heard = if audience.is_empty() {
            format!(
                "{} put the evidence to {} at the {}",
                self.who_is(inv),
                self.who_is(who),
                self.s.data.rooms[room].name
            )
        } else {
            format!(
                "{} put the evidence to {} at the {}, with {} there to hear it",
                self.who_is(inv),
                self.who_is(who),
                self.s.data.rooms[room].name,
                names(&audience)
            )
        };
        let evidence = format!(
            "{} had seen {} pick up {}'s {}, and {} had seen it in their hands",
            self.who_is(witness),
            self.who_is(who),
            self.who_is(r.owner),
            r.what,
            self.who_is(inv)
        );
        let handed = if custody.is_some() {
            format!("; {} gave the {} up", self.who_is(who), r.what)
        } else {
            String::new()
        };
        let since = warned.map_or(0, |(at, _)| at / 1440);
        let decided = match ruling {
            Ruling::Warned => format!(
                "It was decided that {} had kept it, and they were warned that a second proven taking would mean leaving the island",
                self.who_is(who)
            ),
            Ruling::WarnedAgain => {
                let because = match child {
                    Some(c) => format!("{} cares for {} at home", self.who_is(who), self.who_is(c)),
                    None => "no boat calls to take anyone away".to_string(),
                };
                format!(
                    "It was {}'s second proven taking since the warning on day {since}, but {because}, so the island did not send them away and the warning stood",
                    self.who_is(who)
                )
            }
            Ruling::Exiled => format!(
                "It was {}'s second proven taking since the warning on day {since}, so it was decided that {} must leave the island on the next mainland boat",
                self.who_is(who),
                self.who_is(who)
            ),
        };
        let note = format!("{heard}: {evidence}{handed}. {decided}");
        let mut causes = vec![
            Cause::new(seen_ev, Why::Follows).who(inv),
            Cause::new(said_ev, Why::Witnessed).who(witness),
            Cause::new(conversation, Why::Talk).who(who),
        ];
        if let Some(c) = custody {
            causes.push(Cause::new(c, Why::Custody).thing(r.thing).who(who));
        }
        if let Some((_, w)) = warned {
            causes.push(Cause::new(w, Why::Recorded).who(who));
        }
        let ev = self.inquiry_log(
            inv,
            Some(who),
            case.id,
            case.origin(),
            Step::Ruling,
            note.clone(),
            causes,
        );
        for j in [inv, who].into_iter().chain(audience.iter().copied()) {
            self.remember(j, ev, note.clone());
        }
        // The resident who was heard trusts the investigator less after it.
        let bond = self.edit(who).bonds.entry(inv).or_default();
        bond.trust = (bond.trust - 6).max(-100);
        bond.cause = ev;
        {
            let open = self.s.inquiry.open.as_mut().unwrap();
            open.reports[k].ruled = Some(ev);
            open.end = Some(CaseEnd::Heard(ruling));
            open.until = now + CASE_DAYS;
        }
        match ruling {
            Ruling::Warned => {
                self.s.inquiry.warnings.insert(who, (now, ev));
            }
            Ruling::WarnedAgain => {}
            Ruling::Exiled => self.s.inquiry.exiles.push(Exile {
                person: who,
                case: case.id,
                origin: case.origin(),
                ruled_at: now,
                ruling: ev,
                set_out_for: None,
                set_out: 0,
                missed: 0,
                left_at: None,
                departure: 0,
                harbor: 0,
            }),
        }
        if self.present[room].contains(&r.owner) {
            self.tell_owner_ruling(k, ev, conversation);
        }
        self.settle_case();
    }

    /// The investigator tells the owner what the hearing found, and gives the
    /// thing back if they have it and the owner has a hand free.
    pub(super) fn tell_owner_ruling(&mut self, k: usize, ruling: u64, conversation: u64) {
        let Some(case) = self.s.inquiry.open.clone() else {
            return;
        };
        let r = case.reports[k].clone();
        if r.told {
            return;
        }
        let inv = case.investigator;
        let owner = r.owner;
        let Some((who, _)) = r.in_hands else {
            return;
        };
        let mut custody = None;
        if self
            .thing(r.thing)
            .is_some_and(|t| t.place == Place::Carried(inv))
            && self.get(owner).room == self.get(inv).room
            && self.can_hold(owner, r.thing)
        {
            self.set_place(r.thing, Place::Carried(owner));
            self.handle(r.thing, owner);
            let note = format!(
                "{} gave {} back their {}",
                self.who_is(inv),
                self.who_is(owner),
                r.what
            );
            custody = Some(self.log_object(
                inv,
                Some(owner),
                "return",
                r.thing,
                Place::Carried(inv),
                ObjectAct::Returned,
                note,
            ));
        }
        let note = if custody.is_some() {
            format!(
                "{} gave {} back their {}; the hearing had found {} kept it",
                self.who_is(inv),
                self.who_is(owner),
                r.what,
                self.who_is(who)
            )
        } else {
            format!(
                "{} told {} the hearing had found {} kept their {}",
                self.who_is(inv),
                self.who_is(owner),
                self.who_is(who),
                r.what
            )
        };
        let mut causes = vec![
            Cause::new(ruling, Why::Follows).who(inv),
            Cause::new(conversation, Why::Talk).who(owner),
        ];
        if let Some(c) = custody {
            causes.push(Cause::new(c, Why::Custody).thing(r.thing).who(owner));
        }
        let ev = self.inquiry_log(
            inv,
            Some(owner),
            case.id,
            case.origin(),
            Step::Told,
            note.clone(),
            causes,
        );
        self.remember(owner, ev, note);
        // The owner trusts the one who kept it less from now on.
        let bond = self.edit(owner).bonds.entry(who).or_default();
        bond.trust = (bond.trust - 8).max(-100);
        bond.cause = ev;
        self.s.inquiry.open.as_mut().unwrap().reports[k].told = true;
        if custody.is_some() {
            self.lost_thing_home(r.thing);
        }
    }

    /// The mainland boat came in to the harbour this minute.
    pub(crate) fn note_boat_in(&mut self) {
        self.s.inquiry.boat_in = Some(self.s.clock.now);
    }

    /// A resident under an order to leave: on a day a mainland boat is booked
    /// they walk to the harbour and wait; they board only if it comes in.
    /// Any other turn is their own. Returns whether this turn was taken.
    pub(crate) fn continue_exile(&mut self, i: Id) -> bool {
        let Some(n) = self
            .s
            .inquiry
            .exiles
            .iter()
            .position(|e| e.person == i && e.left_at.is_none())
        else {
            return false;
        };
        if self.active_resident(i).is_none() {
            return false;
        }
        let Some((_, harbor)) = self.tourist_ferry() else {
            return false;
        };
        let e = self.s.inquiry.exiles[n].clone();
        let now = self.s.clock.now;
        let here = self.get(i).room;
        if let Some(t) = e.set_out_for
            && now >= t
        {
            let came = self.s.inquiry.boat_in.filter(|&b| b >= t);
            if here == harbor && came.is_some_and(|b| now <= b + BOAT_WAITS) {
                self.depart_exile(n, harbor);
                return true;
            }
            if came.is_none_or(|b| now > b + BOAT_WAITS) {
                let reason = match came {
                    Some(_) => "it had already gone".to_string(),
                    None => self
                        .s
                        .tourists
                        .refused
                        .filter(|&(at, _)| at == t)
                        .map_or("it did not come".to_string(), |(_, r)| {
                            r.reason().to_string()
                        }),
                };
                let note = format!(
                    "The boat {} set out for at the {} did not take them: {reason}. They went back to wait for the next one",
                    self.who_is(i),
                    self.s.data.rooms[harbor].name
                );
                self.log_outcome(
                    e.case,
                    e.origin,
                    i,
                    None,
                    Step::BoatMissed,
                    note,
                    vec![Cause::new(e.set_out, Why::Follows).place(harbor)],
                );
                let x = &mut self.s.inquiry.exiles[n];
                x.set_out_for = None;
                x.missed += 1;
                return false;
            }
        }
        if e.set_out_for.is_none() {
            let Some(due) = self.s.tourists.due.filter(|d| now < d.at) else {
                return false;
            };
            let walk = if here == harbor {
                0
            } else {
                // No way to the harbour today means no leaving today.
                let Some(walk) = self.walk_estimate(i, here, harbor) else {
                    return false;
                };
                walk
            };
            if now + walk + SET_OUT_BEFORE < due.at {
                return false;
            }
            // After a missed boat they went back to wait for the next one:
            // the case keeps its one set-out and they simply head down again.
            if e.missed > 0 {
                self.s.inquiry.exiles[n].set_out_for = Some(due.at);
            } else {
                self.log_set_out(i, n, &e, harbor, due.at);
            }
        }
        let Some(t) = self.s.inquiry.exiles[n].set_out_for else {
            return false;
        };
        if here != harbor {
            self.inn_walk(i, harbor);
            return true;
        }
        if now < t {
            self.edit(i).plan = None;
            self.start(i, Rest, harbor, t - now);
            return true;
        }
        // At the harbour, the boat in and still waiting: handled above.
        false
    }

    /// The exile's one set-out for the boat, logged under the case.
    fn log_set_out(&mut self, i: Id, n: usize, e: &Exile, harbor: Id, boat: Minute) {
        let note = format!(
            "{} set out for the {} to take the mainland boat, as the hearing on day {} had decided",
            self.who_is(i),
            self.s.data.rooms[harbor].name,
            e.ruled_at / 1440
        );
        let ev = self.log_outcome(
            e.case,
            e.origin,
            i,
            None,
            Step::SetOut,
            note.clone(),
            vec![Cause::new(e.ruling, Why::Follows).who(i)],
        );
        self.remember(i, ev, note);
        let x = &mut self.s.inquiry.exiles[n];
        x.set_out_for = Some(boat);
        x.set_out = ev;
    }

    /// Boarding: the resident leaves the roster for good. Their home, their
    /// workplace and the people who knew them best are told, and the event
    /// says what each lost.
    fn depart_exile(&mut self, n: usize, harbor: Id) {
        let e = self.s.inquiry.exiles[n].clone();
        let i = e.person;
        let now = self.s.clock.now;
        let p = self.s.data.people[i].clone();
        let living = |j: Id, me: &Self| {
            j != i
                && me
                    .active_resident(j)
                    .is_some_and(|q| !q.is_tourist() && q.machine.is_none())
        };
        let housemates: Vec<Id> = (0..self.s.data.people.len())
            .filter(|&j| living(j, self) && self.s.data.people[j].home == p.home)
            .collect();
        let workmates: Vec<Id> = (0..self.s.data.people.len())
            .filter(|&j| living(j, self) && p.job != p.home && self.s.data.people[j].job == p.job)
            .take(3)
            .collect();
        let mut ties: Vec<(u32, Id)> = self
            .get(i)
            .bonds
            .iter()
            .filter(|&(&j, b)| {
                b.familiar >= CLOSE_TIE && living(j, self) && !housemates.contains(&j)
            })
            .map(|(&j, b)| (b.familiar, j))
            .collect();
        ties.sort_by_key(|&(f, j)| (std::cmp::Reverse(f), j));
        let ties: Vec<Id> = ties.into_iter().take(3).map(|(_, j)| j).collect();
        let proprietor = self.s.data.specialty_proprietor(p.job) == Some(i);
        let name = p.name.clone();
        let note = format!(
            "{name} left the island on the mainland boat from the {}, as the hearing on day {} had decided",
            self.s.data.rooms[harbor].name,
            e.ruled_at / 1440
        );
        let ev = self.log_outcome(
            e.case,
            e.origin,
            i,
            None,
            Step::Departed,
            note.clone(),
            vec![
                Cause::new(e.set_out, Why::Follows).place(harbor),
                Cause::new(e.ruling, Why::Recorded).who(i),
            ],
        );
        let names = |ids: &[Id], me: &Self| {
            ids.iter()
                .map(|&j| me.who_is(j))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut parts = vec![];
        let home = self.s.data.rooms[p.home].name.clone();
        parts.push(if housemates.is_empty() {
            format!("{name}'s bed in {home} was left empty, with nobody else living there")
        } else {
            format!(
                "{} went on living in {home} without {name}",
                names(&housemates, self)
            )
        });
        if p.job != p.home {
            let job = self.s.data.rooms[p.job].name.clone();
            parts.push(match (workmates.is_empty(), proprietor) {
                (_, true) => format!("nobody kept the counter at the {job} that {name} had kept"),
                (true, false) => format!("the {job} lost the one person who worked there"),
                (false, false) => format!(
                    "{} worked on at the {job} a hand short",
                    names(&workmates, self)
                ),
            });
        }
        if !ties.is_empty() {
            parts.push(format!(
                "{} lost someone they knew well",
                names(&ties, self)
            ));
        }
        let after = parts.join("; ");
        let told: Vec<Id> = housemates
            .iter()
            .chain(&workmates)
            .chain(&ties)
            .copied()
            .collect();
        let aftermath = self.log_outcome(
            e.case,
            e.origin,
            i,
            None,
            Step::Aftermath,
            after.clone(),
            vec![Cause::new(ev, Why::Follows).who(i)],
        );
        let mut seen = vec![];
        for j in told {
            if seen.contains(&j) {
                continue;
            }
            seen.push(j);
            self.remember(j, aftermath, format!("{note}; {after}"));
            if let Some(b) = self.edit(j).bonds.get_mut(&i) {
                b.cause = ev;
            }
        }
        // Nothing still waiting on them carries on as if they were here.
        self.leave_lost_story(i);
        let q = &mut self.s.inquiry;
        q.pending.retain(|x| x.owner != i);
        q.reports.retain(|x| x.owner != i);
        q.careful.remove(&i);
        // Off the roster the way a visitor leaves it: the slot and history stay.
        let here = self.get(i).room;
        self.present[here].remove(&i);
        let a = self.edit(i);
        a.act = Wake;
        a.start = 0;
        a.end = 0;
        a.target = here;
        a.seat = None;
        a.partner = None;
        a.counter_wait = None;
        a.crowd_wait = None;
        a.plan = None;
        a.packed = None;
        self.s.data.people[i].inactive = true;
        let x = &mut self.s.inquiry.exiles[n];
        x.left_at = Some(now);
        x.departure = ev;
        x.harbor = harbor;
    }
}
