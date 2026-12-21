//! One available bedroom above Bay Council. The accepted offer holds the
//! vacancy while its new resident goes back for a personal belonging.

use super::*;

pub(super) const BEDROOM: &str = "bay-council-bedroom";
const ADVICE_MINUTES: Minute = 10;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct RoomClaim {
    resident: Id,
    friend: Id,
    from: Id,
    to: Id,
    thing: u32,
    decision: u64,
}

impl State {
    pub(super) fn validate_room_claim(&self, agents: &[Agent]) -> Result<(), String> {
        let Some(c) = self.room_claim else {
            return Ok(());
        };
        let d = &self.data;
        let valid = d.people.get(c.resident).is_some_and(|p| {
            (p.home == c.from || p.home == c.to)
                && d.people
                    .iter()
                    .all(|q| q.id == c.resident || q.home != c.to)
        }) && d.people.get(c.friend).is_some_and(|p| {
            c.friend != c.resident
                && d.rooms
                    .get(c.to)
                    .is_some_and(|r| r.key == BEDROOM && r.parent == p.job)
        }) && d.rooms.get(c.from).is_some()
            && c.from != c.to
            && agents.get(c.resident).is_some()
            && self
                .things
                .iter()
                .any(|t| t.serial == c.thing && t.owner == Owner::Person(c.resident))
            && c.decision > 0
            && c.decision <= self.stats.events;
        valid
            .then_some(())
            .ok_or_else(|| "invalid bedroom reservation".into())
    }
}

impl Sim {
    pub(super) fn consider_room_move(&mut self, i: Id) -> bool {
        if let Some(claim) = self.s.room_claim.filter(|c| c.resident == i) {
            self.continue_room_move(claim);
            return true;
        }
        let a = self.get(i);
        let d = &self.s.data;
        let p = &d.people[i];
        let j = p.friend;
        let Some(friend) = self.active_resident(j) else {
            return false;
        };
        if p.dislikes != "noise"
            || p.machine.is_some()
            || self.child_in_care(i).is_some()
            || self.s.room_move_decided.contains(&i)
            || a.hunger >= 220
            || a.fatigue >= 700
            || a.ill_until > self.s.clock.now
            || !self.friends(i, j)
            || !self.friends(j, i)
            || !a
                .bonds
                .get(&j)
                .is_some_and(|b| b.trust >= 10 && b.rift.is_none())
            || self.get(j).bonds[&i].rift.is_some()
        {
            return false;
        }
        let b = self.get(j);
        let venue = friend.job;
        if b.room != venue
            || !matches!(b.act, Work | Rest | Personal)
            || b.errand.is_some()
            || b.chore_run.is_some()
        {
            return false;
        }
        let Some(to) = d
            .rooms
            .iter()
            .position(|r| r.key == BEDROOM && r.parent == venue)
        else {
            return false;
        };
        let from = p.home;
        if d.district(from) != d.district(to)
            || self.household(from).len() < 2
            || !d.can_enter_new_home(i, to)
        {
            return false;
        }
        let Some(minutes) = self.walk_estimate(i, a.room, venue) else {
            return false;
        };
        if b.end < self.s.clock.now + minutes + ADVICE_MINUTES {
            return false;
        }
        let Some(thing) = self
            .things_at(Place::Room(from))
            .into_iter()
            .find(|&serial| {
                self.thing(serial).is_some_and(|t| {
                    t.owner == Owner::Person(i) && t.loan.is_none() && t.user.is_none()
                })
            })
        else {
            return false;
        };
        if a.room != venue {
            if self.s.room_claim.is_some() || !self.household(to).is_empty() {
                return false;
            }
            self.walk_for_room_move(i, venue);
            return true;
        }

        // Teo knows the building from working downstairs. The resident
        // weighs a quieter room against the walk and the people left behind.
        let old_walk = self.travel_minutes(i, from, p.job);
        let new_walk = self.paced_minutes(i, self.leg_minutes(to, venue))
            + self.travel_minutes(i, venue, p.job);
        let extra = new_walk.saturating_sub(old_walk);
        let recommends = extra <= 18;
        let attachment = self
            .household(from)
            .into_iter()
            .filter(|&k| k != i)
            .filter_map(|k| a.bonds.get(&k).map(|b| b.trust))
            .max()
            .unwrap_or(0)
            .max(0);
        let detail = format!(
            "{} asked {} about moving out of {} because of the noise. {} said the upstairs room would be theirs alone. The walk to work would take about {new_walk} minutes instead of {old_walk}. {} {} the move.",
            p.name,
            friend.name,
            d.rooms[from].name,
            friend.name,
            friend.name,
            if recommends {
                "recommended"
            } else {
                "advised against"
            }
        );
        let mut claim = RoomClaim {
            resident: i,
            friend: j,
            from,
            to,
            thing,
            decision: 0,
        };
        let advice = self.room_move_event(claim, "advice", detail, vec![]);
        let vacant = self.s.room_claim.is_none()
            && self.household(to).is_empty()
            && self.present[to].is_empty()
            && self.reserved[to] == 0;
        let accepts = extra + attachment as u64 <= if recommends { 32 } else { 20 };
        let (kind, decision) = if !vacant {
            ("taken", "found the upstairs bedroom already spoken for.")
        } else if !accepts {
            (
                "stayed",
                "decided to stay with the household. A room alone wasn't worth the trade.",
            )
        } else {
            (
                "reserved",
                "reserved the upstairs bedroom for a quieter place to sleep.",
            )
        };
        let detail = format!("{} {decision}", self.s.data.people[i].name);
        claim.decision = self.room_move_event(claim, kind, detail, vec![advice]);
        self.s.room_move_decided.insert(i);
        if vacant && accepts {
            self.s.room_claim = Some(claim);
        }
        self.start_room_conversation(i, j, venue);
        true
    }

    fn walk_for_room_move(&mut self, i: Id, to: Id) {
        self.edit(i).plan = None;
        self.run_activity_plan(
            i,
            Plan {
                visit: None,
                packed: None,
                act: Wait,
                to,
                peer: None,
                score: 0,
                errand: None,
                chore: None,
                why: None,
            },
        );
        // Recheck the claim or the advice meeting after each leg.
        self.edit(i).plan = None;
    }

    fn continue_room_move(&mut self, c: RoomClaim) {
        let i = c.resident;
        let here = self.get(i).room;
        let assigned = self.s.data.people[i].home == c.to;
        if assigned && here == c.to && self.set_down(i, c.thing) {
            self.s.room_claim = None;
            let detail = format!(
                "{} moved from {} to the {} and set down their {}.",
                self.s.data.people[i].name,
                self.s.data.rooms[c.from].name,
                self.s.data.rooms[c.to].name,
                self.things.name(c.thing)
            );
            self.room_move_event(c, "moved", detail, vec![c.decision]);
            self.edit(i).plan = None;
            self.start(i, Wait, here, 5);
            return;
        }

        match self.thing(c.thing).map(|t| (t.place, t.owner, t.loan)) {
            Some((Place::Room(room), Owner::Person(owner), None))
                if room == c.from && owner == i =>
            {
                if here != c.from {
                    return self.walk_for_room_move(i, c.from);
                }
                if !self.pick_up(i, c.thing) {
                    self.s.room_claim = None;
                    self.edit(i).plan = None;
                    return self.fail(i, "couldn't pick up the belonging for the move");
                }
            }
            Some((Place::Carried(carrier), Owner::Person(owner), None))
                if carrier == i && owner == i => {}
            _ => {
                self.s.room_claim = None;
                self.edit(i).plan = None;
                return self.fail(i, "the belonging for the move was missing");
            }
        }

        let door = self.s.data.rooms[c.to].parent;
        if here != door {
            return self.walk_for_room_move(i, door);
        }
        // Switch the household credential at the threshold. The claim still
        // covers the room until the ordinary stair leg finishes.
        if !assigned {
            if !self.present[c.to].is_empty()
                || self.reserved[c.to] != 0
                || !self.household(c.to).is_empty()
            {
                self.s.room_claim = None;
                self.edit(i).plan = None;
                return self.fail(i, "the reserved bedroom became occupied");
            }
            let d = &mut self.s.data;
            d.people[i].home = c.to;
            d.index.beds = d
                .build_beds(&d.index.walks)
                .expect("one resident in a vacant bedroom");
        }
        self.walk_for_room_move(i, c.to);
    }

    fn start_room_conversation(&mut self, i: Id, j: Id, venue: Id) {
        let now = self.s.clock.now;
        let friend = self.get(j);
        let elapsed = (now - friend.start) as i32;
        let end = friend.end;
        assert!(self.s.clock.queue.remove(&(end, j)));
        let friend = self.edit(j);
        friend.hunger += elapsed;
        friend.fatigue = Self::fatigue_after(friend.fatigue, friend.act, elapsed);
        if friend.act == Work {
            friend.strain += elapsed;
        }
        for (resident, peer) in [(i, j), (j, i)] {
            self.edit(resident).plan = None;
            self.start(resident, Talk, venue, ADVICE_MINUTES);
            let a = self.edit(resident);
            a.partner = Some(peer);
            a.last_chat = now;
        }
    }

    fn room_move_event(
        &mut self,
        c: RoomClaim,
        kind: &str,
        detail: String,
        parents: Vec<u64>,
    ) -> u64 {
        self.log(
            c.resident,
            "housing",
            kind,
            Some(c.friend),
            detail,
            Payload::RoomMove {
                from: c.from,
                to: c.to,
                thing: c.thing,
            },
            parents,
        )
    }
}
