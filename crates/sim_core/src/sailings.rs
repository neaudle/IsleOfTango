//! The ferries keep a timetable.
//!
//! A launch casts off from each side of a crossing every half
//! hour, the far side half an interval after the near one. Whoever
//! reaches the terminal between sailings waits there with whoever else
//! is waiting, and they all go aboard together and come ashore together:
//! the crossing takes the boat's time, not the time each pair of legs
//! would have needed. Before this every rider cast off alone, a minute
//! after the last, in a boat of their own.
//!
//! What must stay true:
//! - Nobody on foot starts a ferry leg at any minute but a sailing.
//! - Everyone who leaves one side at one sailing lands at the same minute.
use super::*;

/// Minutes between sailings from one side.
pub const EVERY: Minute = 30;

impl Sim {
    /// A late arrival can bring lunch or an appetite. Look in both directions
    /// once, when they join the queue, leaving time to eat before boarding.
    pub(super) fn ferry_lunch(&mut self, i: Id, next: Id) {
        let a = self.get(i);
        let room = a.room;
        let sails = a.end;
        if sails < self.s.clock.now + 6 || self.ferry_sailing_at(room, next) != Some(sails) {
            return;
        }
        let waiting = |who| {
            let p = self.get(who);
            p.act == Wait && p.end == sails
                && p.crowd_wait.is_some_and(|w| w.next == next)
                && p.plan.as_ref().is_some_and(|plan| plan.packed.is_none() && plan.act != Eat)
                && self.s.data.people[who].machine.is_none()
        };
        if !waiting(i) {
            return;
        }
        let lunch = self.carried_meal(i);
        let pair = self.occupants(room).iter().copied()
            .filter(|&j| j != i && waiting(j))
            .filter_map(|j| {
                let (giver, guest, item) = match (lunch, self.carried_meal(j)) {
                    (Some(item), None) => (i, j, item),
                    (None, Some(item)) => (j, i, item),
                    _ => return None,
                };
                let half = self.s.data.items[item].hunger / 2;
                if self.get(giver).hunger < half || self.get(guest).hunger < half
                    || self.feuding(i, j) || self.feuding(j, i)
                    || self.regard(i, j) < 0 || self.regard(j, i) < 0 {
                    return None;
                }
                Some((giver, guest, item))
            })
            .max_by_key(|&(giver, guest, _)| {
                (self.friends(giver, guest), self.get(guest).hunger, self.regard(guest, giver))
            });
        let Some((giver, guest, item)) = pair else { return };
        let Some(relief) = self.split_serving(giver, guest, item) else { return };
        self.bond_over(giver, guest, 1);
        self.appreciate_help(guest, giver, 2);

        let dish = &self.s.data.items[item].name;
        let place = self.s.data.rooms[room].spoken();
        let told = format!(
            "{} and {} split a packed lunch of {dish} while waiting for the ferry at {place}.",
            self.name(giver), self.name(guest),
        );
        let (offer, reply) = if self.favorite_meal(guest) == Some(item) {
            (format!("You like {dish}, right?"), "I was hoping you'd ask.")
        } else if self.get(giver).start < self.get(guest).start {
            ("Good timing. I just opened this.".into(), "I'll hold the lid.")
        } else {
            (format!("Half my {dish}?"), "Go on, then. You pick the bigger half.")
        };
        let id = self.log(
            giver,
            "meal",
            "shared",
            Some(guest),
            told.clone(),
            Payload::FerryLunch { item, relief },
            vec![],
        );
        if let Some(e) = self.s.event_mut(id) {
            use crate::dialogue::Line;
            e.said = vec![
                Line { who: giver, text: offer },
                Line { who: guest, text: reply.into() },
            ];
        }
        self.remember(giver, id, told.clone());
        self.remember(guest, id, told);
    }

    /// The next minute a launch casts off from `here` for `next`, this
    /// minute included; `None` when no ferry joins the two.
    pub fn ferry_sailing_at(&self, here: Id, next: Id) -> Option<Minute> {
        let ferry = self.s.data.ferry_between(here, next)?;
        let phase = if here == ferry { 0 } else { EVERY / 2 };
        let now = self.s.clock.now;
        Some(now + (phase + EVERY - now % EVERY) % EVERY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test -p sim_core --release sailings::tests::who_sails -- --ignored --nocapture`
    /// lists each sailing with more than one aboard, for pointing a capture.
    #[test]
    #[ignore]
    fn who_sails() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut sizes: BTreeMap<usize, u32> = BTreeMap::new();
        for minute in 0..4 * 1440 {
            sim.advance(minute);
            let d = &sim.state().data;
            let mut boats: BTreeMap<(Id, Id, Minute), Vec<Id>> = BTreeMap::new();
            for i in 0..sim.agents.len() {
                let a = sim.get(i);
                if a.act == Travel && a.start == minute && d.ferry_between(a.room, a.target).is_some() {
                    boats.entry((a.room, a.target, a.end)).or_default().push(i);
                }
            }
            for ((from, to, end), riders) in boats {
                *sizes.entry(riders.len()).or_default() += 1;
                if riders.len() >= 3 {
                    println!(
                        "day {} {:02}:{:02} {} -> {} lands {:02}:{:02}: {}",
                        minute / 1440,
                        minute % 1440 / 60,
                        minute % 60,
                        d.rooms[from].key,
                        d.rooms[to].key,
                        end % 1440 / 60,
                        end % 60,
                        riders.iter().map(|&i| d.people[i].name.as_str()).collect::<Vec<_>>().join(", "),
                    );
                }
            }
        }
        println!("sailings by riders aboard: {sizes:?}");
    }

    #[test]
    fn splitting_costs_one_serving_and_never_takes_a_reserved_meal() {
        let mut sim = Sim::new(42, EVERYONE);
        let item = sim.s.data.meals()[0];
        let half = sim.s.data.items[item].hunger / 2;
        sim.edit(0).inventory[item].count = 1;
        sim.edit(0).hunger = half + 5;
        sim.edit(1).hunger = half - 1;
        assert_eq!(sim.split_serving(0, 1, item), None);
        sim.edit(1).hunger = half;
        sim.edit(0).packed = Some(item);
        assert_eq!(sim.split_serving(0, 1, item), None);
        sim.edit(0).packed = None;
        assert_eq!(sim.split_serving(0, 1, item), Some(half));
        assert_eq!(sim.get(0).inventory[item].count, 0);
        assert_eq!((sim.get(0).hunger, sim.get(1).hunger), (5, 0));
    }

    #[test]
    fn lunch_in_the_queue_survives_reload_and_both_can_board() {
        let mut sim = Sim::new(42, EVERYONE);
        for minute in 0..1440 {
            sim.advance(minute);
            let Some(e) = sim.s.events.iter().rev().take_while(|e| e.time == minute)
                .find(|e| matches!(e.payload, Payload::FerryLunch { .. })) else { continue };
            let (giver, guest) = (e.actor, e.peer.unwrap());
            let sails = sim.get(giver).end;
            let next = sim.get(giver).crowd_wait.unwrap().next;
            assert_eq!(e.said.len(), 2);
            assert_eq!(sim.get(guest).end, sails);
            assert!(sim.get(guest).bonds[&giver].familiar > 0);
            let (state, agents) = sim.snapshot();
            let mut resumed = Sim::restore(state, agents).unwrap();
            resumed.advance(sails);
            for who in [giver, guest] {
                let a = resumed.get(who);
                assert_eq!((a.act, a.target, a.start), (Travel, next, sails));
            }
            return;
        }
        panic!("no lunch shared at a sailing");
    }

    #[test]
    fn riders_share_a_sailing() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut shared = 0;
        for minute in 0..2 * 1440 {
            sim.advance(minute);
            let d = &sim.state().data;
            let mut lands: BTreeMap<(Id, Id), BTreeSet<Minute>> = BTreeMap::new();
            let mut aboard: BTreeMap<(Id, Id), u32> = BTreeMap::new();
            for i in 0..sim.agents.len() {
                let a = sim.get(i);
                let foot = sim.travel_mode(i, a.room, a.target) == Mode::Foot;
                if a.act != Travel || a.start != minute || !foot {
                    continue;
                }
                let Some(ferry) = d.ferry_between(a.room, a.target) else { continue };
                let phase = if a.room == ferry { 0 } else { EVERY / 2 };
                assert_eq!(minute % EVERY, phase, "{} cast off between sailings", d.people[i].name);
                lands.entry((a.room, a.target)).or_default().insert(a.end);
                *aboard.entry((a.room, a.target)).or_default() += 1;
            }
            for (side, ends) in lands {
                assert_eq!(ends.len(), 1, "one sailing landed at two times");
                shared += u32::from(aboard[&side] > 1);
            }
        }
        assert!(shared > 0, "nobody shared a boat in two days");
    }
}
