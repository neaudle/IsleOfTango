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
