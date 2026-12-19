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
    // by the crew before anyone tells a friend, so a told grounding is rare.
    // Seed 13 has one on day 25 (seed 2's moved past day 60 with boat assists).
    let mut heard = Sim::new(13, VILLAGE);
    let report = loop {
        let now = heard.s.clock.now;
        assert!(now < 40 * 1440, "no grounded-skiff report by day 40");
        heard.advance(now + 1);
        if let Some(report) = heard
            .s
            .events
            .iter()
            .rev()
            .take_while(|e| e.time > now)
            .find(|e| matches!(e.payload, Payload::HarborAccount { .. }))
        {
            break report;
        }
    };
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

    // Replay the same resident with the report withheld. Preserve the social
    // exchange and the physical fault so only the knowledge differs.
    let (state, mut agents) = heard.snapshot();
    agents[listener].harbor_account = None;
    let mut unheard = Sim::restore(state, agents).unwrap();
    let deadline = heard.s.clock.now + FRESH_MINUTES;
    let choice = loop {
        let now = heard.s.clock.now;
        assert!(
            now < deadline,
            "listener never chose to mend the grounded skiff"
        );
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
            break choice;
        }
    };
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
