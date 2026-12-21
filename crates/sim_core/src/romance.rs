//! Invitations and evenings together use the same room and paired activity as conversation.

use super::*;

pub(super) const PROVIDER: &str = "time together";
const DAY: Minute = 1440;
const EVENING_MINUTES: Minute = 45;

impl Sim {
    pub(super) fn free_for_romance(&self, i: Id) -> bool {
        let now = self.s.clock.now;
        let hour = now % DAY / 60;
        let a = self.get(i);
        let Some(p) = self.active_resident(i) else {
            return false;
        };
        p.age >= 18
            && p.born_at.is_none()
            && p.machine.is_none()
            && (17..21).contains(&hour)
            && !self.on_shift(i)
            && a.hunger < 185
            && a.fatigue < 720
            && a.ill_until <= now
    }

    fn interested(&self, i: Id, j: Id) -> bool {
        // A stable, directional preference leaves room for a one-sided interest.
        draw(self.s.seed ^ 0x524f_4d41_4e43_4501, i, j as u64) % 100 < 65
    }

    pub(super) fn close_family(&self, i: Id, j: Id) -> bool {
        let a = &self.s.data.people[i].family;
        let b = &self.s.data.people[j].family;
        a.parents.contains(&j)
            || b.parents.contains(&i)
            || a.caregivers.contains(&j)
            || b.caregivers.contains(&i)
            || a.parents.iter().any(|p| b.parents.contains(p))
    }

    fn has_partner(&self, i: Id) -> bool {
        self.get(i)
            .bonds
            .iter()
            .any(|(&j, b)| b.romance.is_some_and(|r| r.mutual) && self.active_resident(j).is_some())
    }

    pub(super) fn romance_opportunity(&self, i: Id, j: Id) -> Option<(Id, Minute, bool)> {
        let now = self.s.clock.now;
        if i == j || !self.free_for_romance(i) || !self.free_for_romance(j) || !self.available(j) {
            return None;
        }
        let (a, b) = (self.get(i), self.get(j));
        if now < a.last_chat + 115 || !matches!(b.act, Personal | Rest) {
            return None;
        }
        let (left, right) = (a.bonds.get(&j)?, b.bonds.get(&i)?);
        if [left, right].iter().any(|bond| {
            bond.friends.is_none()
                || bond.familiar < 12
                || bond.rift.is_some()
                || bond.feud.is_some()
        }) {
            return None;
        }
        let mutual = match (left.romance, right.romance) {
            (Some(l), Some(r)) if l.mutual && r.mutual => {
                if now / DAY <= l.evening.unwrap_or(l.invited) / DAY {
                    return None;
                }
                true
            }
            (None, None)
                if !self.close_family(i, j) && self.interested(i, j) && !self.has_partner(i) =>
            {
                false
            }
            _ => return None,
        };

        let room = b.room;
        let data = &self.s.data;
        let place = &data.rooms[room];
        let shared_home = room == data.people[i].home && room == data.people[j].home;
        // A household can gather in its own common room. An invitation never
        // grants access to another person's home or moves them out of a bedroom.
        if place.outdoor || (!shared_home && (place.private || place.rule() != Entry::Public)) {
            return None;
        }
        let walk = if a.room == room {
            0
        } else {
            if !mutual || !shared_home || data.household_room(a.room) != room {
                return None;
            }
            let walk = self.walk_estimate(i, a.room, room)?;
            if now + walk >= b.end {
                return None;
            }
            walk
        };
        Some((room, walk, mutual))
    }

    pub(super) fn start_romance(&mut self, i: Id, j: Id) {
        let Some((room, 0, mutual)) = self.romance_opportunity(i, j) else {
            return self.fail(i, "no longer a good time to talk");
        };
        let now = self.s.clock.now;
        let (name, peer) = (self.name(i), self.name(j));
        let prior = self.get(j).cause;
        let previous_evening = self.get(i).bonds[&j]
            .romance
            .and_then(|romance| romance.evening);
        let (kind, detail, romance, duration, parent) = if mutual {
            let mut romance = self.get(i).bonds[&j].romance.unwrap();
            romance.evening = Some(now);
            (
                "evening together",
                format!("{name} and {peer} chose to spend part of the evening together."),
                romance,
                EVENING_MINUTES,
                prior,
            )
        } else {
            let invite = self.log(
                i,
                "romance",
                "invited",
                Some(j),
                format!("{name} asked {peer} if they would like to be more than friends."),
                Payload::Romance,
                vec![prior],
            );
            let accepts = self.interested(j, i) && !self.has_partner(j);
            let romance = Romance {
                invited: now,
                mutual: accepts,
                evening: None,
            };
            let (kind, detail) = if accepts {
                (
                    "mutual interest",
                    format!("{peer} told {name} they felt the same way."),
                )
            } else {
                (
                    "declined",
                    format!("{peer} told {name} they would rather stay friends."),
                )
            };
            // A refusal remains a short conversation and leaves trust alone.
            (kind, detail, romance, 16, invite)
        };
        let event = self.log(
            i,
            "romance",
            kind,
            Some(j),
            detail.clone(),
            Payload::Romance,
            vec![parent],
        );
        self.record_romance(i, j, romance, event, &detail);
        if mutual && self.plan_family_at_home(i, j, room, event, previous_evening) {
            return;
        }
        self.start_romance_chat(i, j, room, event, duration);
    }

    fn record_romance(&mut self, i: Id, j: Id, romance: Romance, event: u64, detail: &str) {
        for (resident, peer) in [(i, j), (j, i)] {
            self.edit(resident).bonds.get_mut(&peer).unwrap().romance = Some(romance);
            self.remember(resident, event, detail.to_owned());
        }
    }

    fn start_romance_chat(&mut self, i: Id, j: Id, room: Id, event: u64, duration: Minute) {
        let now = self.s.clock.now;
        self.account_for_interrupted_chat(j, now);
        self.s.stats.interrupted += 1;
        self.s.stats.social += 1;
        for (resident, peer) in [(i, j), (j, i)] {
            self.start(resident, Talk, room, duration);
            let a = self.edit(resident);
            a.last_chat = now;
            a.partner = Some(peer);
            a.started_talk = resident == i;
            a.cause = event;
        }
    }
}

#[test]
fn mutual_interest_leads_to_a_later_evening_together() {
    let mut sim = Sim::new(42, ISLAND);
    let (i, j, room) = sim
        .active_residents()
        .find_map(|a| {
            sim.active_residents()
                .find(|b| {
                    a.id != b.id
                        && a.home == b.home
                        && a.age >= 18
                        && b.age >= 18
                        && a.machine.is_none()
                        && b.machine.is_none()
                        && !sim.close_family(a.id, b.id)
                        && sim.interested(a.id, b.id)
                        && sim.interested(b.id, a.id)
                })
                .map(|b| (a.id, b.id, a.home))
        })
        .expect("two adults with reciprocal interest in a shared home");
    let evening = 5 * DAY + 18 * 60;
    let settle = |sim: &mut Sim, now| {
        sim.s.clock.now = now;
        for resident in [i, j] {
            let a = sim.edit(resident);
            a.room = room;
            a.act = Rest;
            a.hunger = 0;
            a.fatigue = 0;
            a.start = now - 15;
            a.end = now + 30;
        }
    };
    settle(&mut sim, evening);
    assert!(sim.romance_opportunity(i, j).is_none());
    for (resident, peer) in [(i, j), (j, i)] {
        let bond = sim.edit(resident).bonds.entry(peer).or_default();
        bond.friends = Some(0);
        bond.familiar = 12;
    }
    assert_eq!(sim.romance_opportunity(i, j), Some((room, 0, false)));
    sim.start_romance(i, j);
    assert!(sim.get(i).bonds[&j].romance.unwrap().mutual);
    settle(&mut sim, evening + 120);
    assert!(sim.romance_opportunity(i, j).is_none());

    let later = evening + DAY;
    settle(&mut sim, later);
    assert_eq!(sim.romance_opportunity(i, j), Some((room, 0, true)));
    sim.edit(j).hunger = 200;
    assert!(sim.romance_opportunity(i, j).is_none());
    sim.edit(j).hunger = 0;
    sim.start_romance(i, j);
    for (resident, peer) in [(i, j), (j, i)] {
        let a = sim.get(resident);
        assert_eq!(a.act, Talk);
        assert_eq!(a.partner, Some(peer));
        assert_eq!(a.end, later + EVENING_MINUTES);
        assert_eq!(a.bonds[&peer].romance.unwrap().evening, Some(later));
    }
}
