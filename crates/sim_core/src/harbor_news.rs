//! A grounded work skiff can become news to one friend of the sailor who saw it.
use super::*;

const FRESH_MINUTES: Minute = 720;

impl Sim {
    fn grounded_skiff(&self, account: HarborAccount) -> Option<ThingRecord> {
        self.things.record(account.boat).filter(|boat| {
            boat.place == Place::Room(account.harbor)
                && boat.user.is_none()
                && boat.defects.contains(&(account.fault, account.at))
        })
    }

    fn fresh_harbor_account(&self, i: Id) -> Option<HarborAccount> {
        self.get(i).harbor_account.filter(|a| {
            self.s.clock.now < a.at.max(a.grounded) + FRESH_MINUTES
                && self.grounded_skiff(*a).is_some()
        })
    }

    fn can_tell_harbor_account(&self, i: Id, j: Id, account: HarborAccount) -> bool {
        let room = self.get(i).room;
        let venue = &self.s.data.rooms[room];
        self.get(j).room == room
            && venue.rule() == Entry::Public
            && !venue.private
            && (venue.outdoor || self.s.data.index.counters[room].is_some())
            && self.s.data.district(room) == self.s.data.district(account.harbor)
            && self.s.data.people[j].machine.is_none()
            && self.friends(i, j)
            && self.fresh_harbor_account(j).is_none()
    }

    pub(super) fn harbor_story_partner(&self, i: Id) -> Option<Id> {
        let a = self.get(i);
        let account = self.fresh_harbor_account(i)?;
        if account.witness != i || account.report.is_some() || self.s.clock.now < a.last_chat + 115
        {
            return None;
        }
        self.present[a.room]
            .iter()
            .copied()
            .find(|&j| i != j && self.available(j) && self.can_tell_harbor_account(i, j, account))
    }

    pub(super) fn share_harbor_account(&mut self, i: Id, j: Id, conversation: u64) {
        for (teller, listener) in [(i, j), (j, i)] {
            let Some(account) = self.fresh_harbor_account(teller) else {
                continue;
            };
            if account.witness != teller
                || account.report.is_some()
                || !self.can_tell_harbor_account(teller, listener, account)
            {
                continue;
            }
            let who = &self.s.data.people[teller].name;
            let whom = &self.s.data.people[listener].name;
            let boat = self.things.name(account.boat);
            let fault = &self.kind_of(account.boat).faults[account.fault].name;
            let harbor = &self.s.data.rooms[account.harbor].name;
            let venue = &self.s.data.rooms[self.get(teller).room].name;
            let note = format!(
                "{who} told {whom} at {venue} that {boat} was grounded at {harbor} by {fault}"
            );
            let report = self.log(
                teller,
                "social",
                "harbor account",
                Some(listener),
                note.clone(),
                Payload::HarborAccount {
                    boat: account.boat,
                    fault: account.fault,
                    harbor: account.harbor,
                    incident: account.incident,
                    conversation,
                },
                vec![account.incident, conversation],
            );
            let shared = Some(HarborAccount {
                report: Some(report),
                ..account
            });
            self.edit(teller).harbor_account = shared;
            self.edit(listener).harbor_account = shared;
            self.remember(listener, report, note);
            break;
        }
    }

    /// Test fixture for the grounded-skiff story. Boat assists and harbor
    /// crews now clear most breakdowns before anyone tells a friend, so the
    /// story cannot be found by waiting on a seed. This stages the `nth` setup
    /// it can: a docked working boat takes a real disabling fault in front of a
    /// resident, who is put beside a friend at a public venue in the harbor's
    /// district and has an ordinary conversation with them. Returns the report
    /// that conversation logged; what the listener does next is the sim's own.
    #[doc(hidden)]
    pub fn stage_harbor_account(&mut self, nth: usize) -> Option<u64> {
        let d = &self.s.data;
        let free = |i: Id| {
            if self.active_resident(i).is_none() {
                return false;
            }
            let a = self.get(i);
            d.people[i].machine.is_none()
                && a.boat.is_none()
                && a.errand.is_none()
                && a.partner.is_none()
                && a.carried.is_none()
                && a.harbor_account.is_none()
                && matches!(a.act, Rest | Personal | Work | Wait)
        };
        let mut setups = vec![];
        for boat in self.things.serials() {
            let r = self.things.record(boat).unwrap();
            let kind = self.kind_of(boat);
            let Place::Room(harbor) = r.place else {
                continue;
            };
            let Some(fault) = kind.faults.iter().position(|f| f.disables) else {
                continue;
            };
            if kind.class != "vessel"
                || !kind.traits.iter().any(|t| t == "working")
                || r.user.is_some()
                || !r.defects.is_empty()
                || matches!(d.rooms[harbor].portal, Portal::Sea)
            {
                continue;
            }
            let Some(venue) = (0..d.rooms.len()).find(|&v| {
                let room = &d.rooms[v];
                room.rule() == Entry::Public
                    && !room.private
                    && (room.outdoor || d.index.counters[v].is_some())
                    && d.district(v) == d.district(harbor)
            }) else {
                continue;
            };
            for w in (0..self.agents.len()).filter(|&w| free(w)) {
                for l in (0..self.agents.len()).filter(|&l| l != w && free(l)) {
                    if self.friends(w, l) {
                        setups.push((boat, fault, harbor, venue, w, l));
                    }
                }
            }
        }
        let (boat, fault, harbor, venue, w, l) = *setups.get(nth)?;
        self.record_boat_fault(w, harbor, boat, fault);
        for p in [w, l] {
            self.stage_at(p, venue);
        }
        // `talk` runs for a speaker the clock has already popped: it takes
        // only the listener's entry off the queue and reschedules both. Pop
        // the witness the same way, or a help (30 minutes, like the staged
        // rest) schedules the same (minute, id) twice and a plain talk leaves
        // the witness queued twice.
        let end = self.get(w).end;
        assert!(self.s.clock.queue.remove(&(end, w)));
        self.talk(w, l);
        self.get(l)
            .harbor_account
            .filter(|a| a.witness == w && a.boat == boat)
            .and_then(|a| a.report)
    }

    /// Put a resident at rest in `room`, free to talk, for a staged scene.
    fn stage_at(&mut self, p: Id, room: Id) {
        let now = self.s.clock.now;
        // Leave whatever they were doing as an interruption would: a chore
        // keeps what was done, and a packed meal not yet eaten stays in the
        // bag (a resting resident holding `packed` is not a valid save).
        self.break_off(p);
        self.edit(p).packed = None;
        let (old, end, seated) = {
            let a = self.get(p);
            (a.room, a.end, a.seat.is_some())
        };
        self.s.clock.queue.remove(&(end, p));
        self.s.clock.queue.insert((now + 30, p));
        if seated {
            let counter = self.s.data.counter(old);
            self.seats[counter] -= 1;
        }
        self.present[old].remove(&p);
        self.present[room].insert(p);
        let a = self.edit(p);
        a.room = room;
        a.act = Rest;
        a.start = now.saturating_sub(10);
        a.end = now + 30;
        a.target = room;
        a.plan = None;
        a.seat = None;
        a.last_chat = now.saturating_sub(200);
    }

    pub(super) fn harbor_repair_offer(&self, i: Id) -> Option<HarborAccount> {
        self.fresh_harbor_account(i)
            .filter(|a| a.witness != i && a.report.is_some())
    }

    pub(super) fn start_harbor_repair(&mut self, i: Id) {
        let Some(account) = self
            .harbor_repair_offer(i)
            .filter(|a| a.harbor == self.get(i).room)
        else {
            return self.fail(i, "the reported skiff no longer needs that repair");
        };
        let who = &self.s.data.people[i].name;
        let source = &self.s.data.people[account.witness].name;
        let boat = self.things.name(account.boat);
        let minutes = self.kind_of(account.boat).faults[account.fault]
            .repair_minutes
            .max(1);
        self.log(
            i,
            "vessel",
            "repair begun",
            Some(account.witness),
            format!("{who} started mending {boat} after hearing from {source}"),
            Payload::Activity {
                act: MendBoat,
                object: None,
                hobby: None,
                precip: self.weather().precip,
            },
            vec![account.report.unwrap()],
        );
        self.start(i, MendBoat, account.harbor, minutes.into());
    }

    pub(super) fn finish_harbor_repair(&mut self, i: Id) {
        let Some(account) = self.edit(i).harbor_account.take() else {
            return;
        };
        let Some(boat) = self.grounded_skiff(account) else {
            return;
        };
        self.mend_boat_fault(account.boat, account.fault, account.at);
        let who = &self.s.data.people[i].name;
        let fault = &self.kind_of(account.boat).faults[account.fault].name;
        self.log(
            i,
            "vessel",
            "mend",
            None,
            format!("{who} put {fault} right on {}", boat.name),
            Payload::Mend {
                thing: account.boat,
                fault: Some(account.fault),
                left: boat.left,
            },
            account.report.into_iter().collect(),
        );
    }
}

#[test]
fn hearing_about_the_grounded_skiff_changes_the_listeners_choice() {
    // Most offshore breakdowns are now mended at sea or rowed in and mended
    // by the crew before anyone tells a friend, so a told grounding is too
    // rare to wait for. Stage one on seed 13 instead: the fault, the
    // conversation and everything after it are the sim's own.
    let mut base = Sim::new(13, VILLAGE);
    base.advance(1440 + 9 * 60);
    let (base_state, base_agents) = base.snapshot();
    let staged = (0..24).find_map(|nth| {
        let mut heard = Sim::restore(base_state.clone(), base_agents.clone()).unwrap();
        let report_id = heard.stage_harbor_account(nth)?;
        let report = heard.s.events.iter().find(|e| e.id == report_id)?.clone();
        let listener = report.peer?;
        // Replay the same resident with the report withheld. Preserve the
        // social exchange and the physical fault so only the knowledge differs.
        let (state, mut agents) = heard.snapshot();
        agents[listener].harbor_account = None;
        let unheard = Sim::restore(state, agents).unwrap();
        let deadline = heard.s.clock.now + FRESH_MINUTES;
        while heard.s.clock.now < deadline {
            let now = heard.s.clock.now;
            heard.advance(now + 1);
            if let Some(choice) = heard
                .s
                .events
                .iter()
                .rev()
                .take_while(|e| e.time > now)
                .find(|e| {
                    e.actor == listener
                        && matches!(&e.payload, Payload::Decision(plan) if plan.act == MendBoat)
                })
            {
                let choice = choice.clone();
                return Some((heard, unheard, report, choice));
            }
        }
        None
    });
    let (mut heard, mut unheard, report, choice) =
        staged.expect("no staged listener chose to mend the grounded skiff");
    let Payload::HarborAccount {
        boat,
        fault,
        incident,
        conversation,
        ..
    } = report.payload
    else {
        panic!("expected the harbor account");
    };
    let report_id = report.id;
    let witness = report.actor;
    let listener = report.peer.unwrap();
    assert!(report.parents.contains(&incident) && report.parents.contains(&conversation));
    assert!(heard.s.events.iter().any(|e| {
        e.id == incident && e.actor == witness
            && matches!(e.payload, Payload::Fault { thing, fault: k, .. } if (thing, k) == (boat, fault))
    }));
    assert!(heard.s.events.iter().any(|e| {
        e.id == conversation
            && e.room == report.room
            && matches!(e.payload, Payload::Exchange { .. })
    }));
    assert_eq!(
        heard
            .agents
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                a.harbor_account
                    .filter(|a| a.incident == incident && i != witness)
                    .map(|_| i)
            })
            .collect::<Vec<_>>(),
        vec![listener]
    );
    assert_eq!(choice.actor, listener);
    assert!(choice.parents.contains(&report_id));
    let choice_time = choice.time;
    unheard.advance(choice_time);
    assert!(unheard.s.events.iter().any(|e| {
        e.actor == listener
            && e.time == choice_time
            && matches!(&e.payload, Payload::Decision(plan) if plan.act != MendBoat)
    }));

    heard.advance(choice_time + 119);
    assert!(heard.s.events.iter().any(|e| {
        e.actor == listener && e.parents.contains(&report_id)
            && matches!(e.payload, Payload::Mend { thing, fault: Some(k), .. } if (thing, k) == (boat, fault))
    }));
    assert!(
        !heard
            .things
            .record(boat)
            .unwrap()
            .defects
            .iter()
            .any(|&(k, _)| k == fault)
    );
}
