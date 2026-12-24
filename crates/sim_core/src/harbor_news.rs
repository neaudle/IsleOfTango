//! A grounded work skiff can become news to one friend of the sailor who saw it.
use super::*;

/// A skiff lying disabled at its moorings is still news the next day: a
/// sailor who rows in at dusk sleeps first and tells a friend once they are
/// both up. The crew holds off mending until then.
const FRESH_MINUTES: Minute = 1440;
/// How far a sailor will walk to find a friend out in a public place.
const STORY_WALK_MINUTES: Minute = 30;
/// How long the friend in the staged scene waits at the Harbor.
const WATCH_MINUTES: Minute = 600;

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
            let harbor = &self.s.data.rooms[account.harbor].name;
            let venue = &self.s.data.rooms[self.get(teller).room].name;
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

    /// The grounded-skiff story from a fixed start, independent of seed luck.
    /// Boat assists and harbor crews now clear most breakdowns before anyone
    /// tells a friend, so the story is rare in an ordinary run. On seed 42,
    /// Tess Pike sails a Reach work skiff to South Shoals, where a plank
    /// springs. She rows it home herself before anyone launches, so it lies
    /// disabled at the Harbor. Her old friend Ira Pike is at the Harbor when
    /// she gets in, and Tess, the sailor who rowed it in, tells her. Returns
    /// the sim just after that conversation and the report it logged. What
    /// Ira does next is the sim's own choice.
    pub fn harbor_news_scene() -> (Self, u64) {
        let (mut sim, tess, harbor, water, boat) =
            Self::tess_sails_to_the_shoals(|state, agents| {
                let tess = crate::boat_assist::find_resident(state, "Tess Pike");
                let ira = crate::boat_assist::find_resident(state, "Ira Pike");
                // Their authored friendship starts below the trust that counts
                // as friends at the outset. Start it as a settled one.
                for (x, y) in [(tess, ira), (ira, tess)] {
                    let bond = agents[x].bonds.entry(y).or_default();
                    bond.trust = bond.trust.max(20);
                    bond.friends = Some(0);
                }
                // Ira has come down to the Harbor to see Tess off and stays to
                // watch the water. Nobody draws her away before Tess is back.
                // She breakfasted before coming down, as Tess did: the seed's
                // opening hunger is a day-one value, and carried to 07:18 on
                // day three it sends her to eat before she weighs the repair,
                // which hides what the news itself changes.
                let now = state.clock.now;
                let a = &mut agents[ira];
                a.hunger = 0;
                a.room = state
                    .data
                    .rooms
                    .iter()
                    .find(|r| r.key == "sea-south-shoals")
                    .map(|r| r.parent)
                    .unwrap();
                a.target = a.room;
                a.act = Rest;
                a.seat = None;
                a.plan = None;
                a.start = now;
                a.end = now + WATCH_MINUTES;
                a.last_chat = now + WATCH_MINUTES - 100;
            });
        let ira = crate::boat_assist::find_resident(&sim.s, "Ira Pike");
        let fault = sim
            .kind_of(boat)
            .faults
            .iter()
            .position(|f| f.key == "sprung-plank" && f.disables)
            .expect("Tess sailed a work skiff that can spring a plank");
        if !sim.s.boat_assists.contains_key(&tess) {
            sim.record_boat_fault(tess, water, boat, fault);
        }
        let stopped = sim.s.boat_assists[&tess].stopped;
        // She sets off rowing at once. A boat already travelling is not one
        // shore launches for, so the skiff comes home still disabled.
        sim.row_home(tess, harbor, "started rowing home");
        let arrival = sim.get(tess).end;
        assert!(arrival < sim.get(ira).end, "Ira is still at the Harbor");
        assert_eq!((sim.get(ira).room, sim.get(ira).act), (harbor, Rest));
        // Keep her from passing the news to someone else in the minute she
        // lands. The staged conversation below resets this.
        sim.edit(tess).last_chat = arrival;
        sim.advance(arrival);
        let account = sim
            .get(tess)
            .harbor_account
            .expect("Tess saw her skiff fail");
        assert_eq!(sim.get(tess).room, harbor);
        assert!(!sim.s.boat_assists.contains_key(&tess));
        assert_eq!(
            (account.boat, account.at, account.grounded),
            (boat, stopped, arrival)
        );
        assert!(
            sim.grounded_skiff(account).is_some(),
            "the skiff lies disabled at the Harbor"
        );

        for p in [tess, ira] {
            sim.stage_at(p, harbor);
        }
        // `talk` runs for a speaker the clock has already popped: it takes
        // only the listener's entry off the queue and reschedules both. Pop
        // the witness the same way, or a help (30 minutes, like the staged
        // rest) schedules the same (minute, id) twice and a plain talk leaves
        // the witness queued twice.
        let end = sim.get(tess).end;
        assert!(sim.s.clock.queue.remove(&(end, tess)));
        sim.talk(tess, ira);
        let report = sim
            .get(ira)
            .harbor_account
            .filter(|a| a.witness == tess && a.boat == boat)
            .and_then(|a| a.report)
            .expect("Tess told Ira about the grounded skiff");
        sim.sync_things();
        (sim, report)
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
