//! A grounded work skiff can become news to one friend of the sailor who saw it.
use super::*;

/// A skiff lying disabled at its moorings is still news the next day: a
/// sailor who rows in at dusk sleeps first and tells a friend once they are
/// both up. The crew holds off mending until then.
const FRESH_MINUTES: Minute = 1440;
/// How far a sailor will walk to find a friend out in a public place.
const STORY_WALK_MINUTES: Minute = 30;

impl Sim {
    fn grounded_skiff(&self, account: HarborAccount) -> Option<ThingRecord> {
        self.things.record(account.boat).filter(|boat| {
            boat.place == Place::Room(account.harbor)
                && boat.user.is_none()
                && boat.defects.contains(&(account.fault, account.at))
        })
    }

    fn harbor_account_is_fresh(&self, account: HarborAccount) -> bool {
        self.s.clock.now < account.at.max(account.grounded) + FRESH_MINUTES
            && self.grounded_skiff(account).is_some()
    }

    fn fresh_harbor_account(&self, i: Id) -> Option<HarborAccount> {
        self.get(i)
            .harbor_account
            .filter(|&account| self.harbor_account_is_fresh(account))
    }

    /// Any public place will do for telling: the walk limit keeps it near the
    /// sailor, and the listener walks to the harbor to mend. Requiring the
    /// harbor's own district left almost every rowed-in skiff untold.
    fn harbor_story_venue(&self, room: Id) -> bool {
        let venue = &self.s.data.rooms[room];
        venue.rule() == Entry::Public && !venue.private
    }

    fn harbor_story_listener(&self, i: Id, j: Id) -> bool {
        i != j
            && self.s.data.people[j].machine.is_none()
            && self.friends(i, j)
            && self.fresh_harbor_account(j).is_none()
    }

    pub(super) fn harbor_story_partner(&self, i: Id) -> Option<(Id, Id, Minute)> {
        let a = self.get(i);
        let now = self.s.clock.now;
        let account = self.fresh_harbor_account(i)?;
        if account.witness != i || account.report.is_some() || now < a.last_chat + 115 {
            return None;
        }
        a.bonds
            .keys()
            .filter_map(|&peer| {
                if !self.available(peer) || !self.harbor_story_listener(i, peer) {
                    return None;
                }
                let friend = self.get(peer);
                let room = friend.room;
                if !self.harbor_story_venue(room) {
                    return None;
                }
                let walk = if room == a.room {
                    0
                } else {
                    // Only a sailor who rowed home goes looking for a friend.
                    if account.grounded <= account.at {
                        return None;
                    }
                    self.walk_estimate(i, a.room, room)?
                };
                (walk <= STORY_WALK_MINUTES
                    && now + walk < friend.end
                    && now + walk < account.at.max(account.grounded) + FRESH_MINUTES)
                    .then_some((peer, room, walk))
            })
            .min_by_key(|&(peer, _, walk)| (walk, peer))
    }

    pub(super) fn has_untold_harbor_account(&self, room: Id, boat: u32) -> bool {
        self.agents.iter().any(|a| {
            a.harbor_account.is_some_and(|account| {
                account.boat == boat
                    && account.harbor == room
                    && account.report.is_none()
                    && self.harbor_account_is_fresh(account)
            })
        })
    }

    pub(super) fn share_harbor_account(&mut self, i: Id, j: Id, conversation: u64) {
        for (teller, listener) in [(i, j), (j, i)] {
            let Some(account) = self.fresh_harbor_account(teller) else {
                continue;
            };
            if account.witness != teller
                || account.report.is_some()
                || self.get(teller).room != self.get(listener).room
                || !self.harbor_story_venue(self.get(teller).room)
                || !self.harbor_story_listener(teller, listener)
            {
                continue;
            }
            let who = &self.s.data.people[teller].name;
            let whom = &self.s.data.people[listener].name;
            let boat = self.things.name(account.boat);
            let fault = &self.kind_of(account.boat).faults[account.fault].name;
            let harbor = self.s.data.rooms[account.harbor].spoken();
            let venue = self.s.data.rooms[self.get(teller).room].spoken();
            let note = format!(
                "{who} told {whom} at {venue} that {boat} was grounded at {harbor} by {fault}"
            );
            let report = self.log_caused(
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
                vec![
                    Cause::new(account.incident, Why::Witnessed)
                        .who(teller)
                        .place(account.harbor)
                        .thing(account.boat),
                    Cause::new(conversation, Why::Talk)
                        .who(listener)
                        .place(self.get(teller).room),
                ],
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
