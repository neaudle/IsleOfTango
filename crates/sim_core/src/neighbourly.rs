//! An Icon's neighbourly call: Tanny, Jetty and the other Icons talk with
//! residents all day, so they hear when a kitchen is going without. On a
//! free turn an Icon may walk to that household's door and introduce a
//! neighbour it also knows who has the missing good spare and could use
//! something the household has spare. The household then makes the swap
//! itself through its ordinary "swap" chore (`chores/barter.rs`), or the
//! member at the door politely declines.
//!
//! What must stay true:
//! - The Icon brings no goods or cash of its own; it only spends its time
//!   and what it knows. Everything that changes hands later comes out of
//!   the two households' own stores.
//! - The call is in person: the Icon walks to the door and the member must
//!   be home. One call a day per Icon, and a door that turned it away is
//!   left alone for three days.
//! - Nothing names the household as poor. The event says what the kitchen
//!   wanted and who had it spare, nothing about the purse.

use super::*;

/// The provider name of the walk to the household's door.
pub const NEIGHBOURLY_CALL: &str = "call on a neighbour in need";

/// An Icon makes at most one call a day: its free turns are short.
const CALL_GAP: Minute = 1440;
/// A household that declined is not called on again for this long.
const DECLINED_GAP: Minute = 3 * 1440;

/// One introduction an Icon could make at one household's door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Introduction {
    /// The household member the Icon knows, at home.
    pub member: Id,
    pub doorstep: Id,
    /// A neighbour the Icon also knows, who has `take` spare.
    pub neighbour: Id,
    /// What the household would give from its own spare stores.
    pub give: Id,
    /// What the household's kitchen is short of.
    pub take: Id,
}

impl Sim {
    /// The introduction this Icon could make to one resident it knows, if
    /// that resident's household is short of a kept good, cannot pay for
    /// its list and knows nobody to swap with, and the Icon knows someone
    /// in the same settlement who would make the swap.
    pub(crate) fn introduction_to(&self, icon: Id, j: Id) -> Option<Introduction> {
        let q = self.active_resident(j)?;
        if q.machine.is_some() {
            return None;
        }
        let home = q.home;
        let local = self.s.data.district(home);
        let now = self.s.clock.now;
        let a = self.get(icon);
        if self.s.data.district(a.room) != local
            || self.get(j).room != home
            || self.larder(home).is_none()
            || a.neighbourly_call
                .is_some_and(|(h, at)| h == home && now < at + DECLINED_GAP)
            || !self.cash_tight(j)
            || self.swap_for(j).is_some()
        {
            return None;
        }
        let theirs = &self.get(j).bonds;
        a.bonds
            .iter()
            .filter(|&(&n, b)| n != j && b.familiar >= 1 && b.trust >= 0 && b.rift.is_none())
            .filter_map(|(&n, b)| {
                let p = self.active_resident(n)?;
                // Neither side would turn the other away at the door.
                if p.machine.is_some()
                    || theirs.get(&n).is_some_and(|b| b.trust < 0)
                    || self.get(n).bonds.get(&j).is_some_and(|b| b.trust < 0)
                    || p.home == home
                    || self.s.data.district(p.home) != local
                    || self.larder(p.home).is_none()
                {
                    return None;
                }
                let (give, take) = self.swap_with(j, p.home, true)?;
                let door = self.s.data.rooms[p.home].parent;
                self.s.data.route_for(j, home, door)?;
                Some((
                    (b.trust, std::cmp::Reverse(n)),
                    Introduction {
                        member: j,
                        doorstep: self.s.data.rooms[home].parent,
                        neighbour: n,
                        give,
                        take,
                    },
                ))
            })
            .max_by_key(|&(key, _)| key)
            .map(|(_, intro)| intro)
    }

    /// The best call this Icon could make now, and the walk to it: the
    /// resident it trusts most among those it knows whose household could
    /// use an introduction.
    pub(crate) fn neighbourly_call_for(&self, icon: Id) -> Option<(Introduction, Minute)> {
        self.candidate_neighbourly_call(icon)
            .filter(|(intro, walk)| self.icon_can_call(icon, intro.doorstep, *walk))
    }

    pub(crate) fn candidate_neighbourly_call(&self, icon: Id) -> Option<(Introduction, Minute)> {
        if self.s.data.people[icon].machine.is_none() {
            return None;
        }
        let a = self.get(icon);
        let now = self.s.clock.now;
        if a.neighbourly_call
            .is_some_and(|(_, at)| now < at + CALL_GAP)
        {
            return None;
        }
        a.bonds
            .iter()
            .filter(|(_, b)| b.familiar >= 1 && b.trust >= 0 && b.rift.is_none())
            .filter_map(|(&j, b)| {
                let intro = self.introduction_to(icon, j)?;
                let walk = self.walk_estimate(icon, a.room, intro.doorstep)?;
                Some(((b.trust, std::cmp::Reverse(j)), intro, walk))
            })
            .max_by_key(|&(key, ..)| key)
            .map(|(_, intro, walk)| (intro, walk))
    }

    /// At the household's door. Whatever happens, the call is spent: the
    /// Icon has had its walk for the day.
    pub(super) fn finish_neighbourly_call(&mut self, i: Id, plan: &Plan) -> bool {
        if !plan
            .why
            .as_ref()
            .is_some_and(|why| why.provider == NEIGHBOURLY_CALL)
        {
            return false;
        }
        let here = self.get(i).room;
        let now = self.s.clock.now;
        let Some(j) = plan.peer else {
            self.start(i, Wait, here, 5);
            return true;
        };
        let home = self.s.data.people[j].home;
        let intro = (self.s.data.rooms[home].parent == here)
            .then(|| self.introduction_to(i, j))
            .flatten();
        self.edit(i).neighbourly_call = Some((home, now));
        let icon = self.s.data.people[i].name.clone();
        let member = self.s.data.people[j].name.clone();
        let place = self.s.data.rooms[home].name.clone();
        let Some(intro) = intro else {
            let note = if self.get(j).room == home {
                format!("{icon} called at {place} for {member}; the kitchen had what it needed")
            } else {
                format!("{icon} called at {place} for {member} and nobody was in")
            };
            self.log(
                i,
                "social",
                "neighbourly-call",
                Some(j),
                note,
                Payload::NeighbourlyCall {
                    member: j,
                    neighbour: None,
                    give: None,
                    take: None,
                    accepted: false,
                },
                vec![],
            );
            self.start(i, Wait, here, 5);
            return true;
        };
        let n = intro.neighbour;
        let neighbour = self.s.data.people[n].name.clone();
        let their_place = self.s.data.rooms[self.s.data.people[n].home].name.clone();
        let (give, take) = (
            self.s.data.items[intro.give].name.to_lowercase(),
            self.s.data.items[intro.take].name.to_lowercase(),
        );
        // A self-reliant resident, or one who does not get on with the
        // Icon, may thank it and say the household will manage.
        let reliance = self.s.data.people[j].trust;
        let declined = self.get(j).bonds.get(&i).is_some_and(|b| b.trust < 0)
            || (draw(self.s.seed, j, now) % 100) < (40 - reliance / 2).clamp(5, 30) as u64;
        let (kind, note) = if declined {
            (
                "help-declined",
                format!(
                    "{icon} called at {place} to tell {member} that {neighbour} at {their_place} had {take} spare; {member} thanked {icon} and said the household would manage"
                ),
            )
        } else {
            for (x, y) in [(j, n), (n, j)] {
                let b = self.edit(x).bonds.entry(y).or_default();
                b.trust = b.trust.max(1);
                b.familiar += 1;
            }
            self.bond_over(i, j, 1);
            (
                "introduction",
                format!(
                    "{icon} called at {place} and put {member} in touch with {neighbour} at {their_place}, who has {take} spare and could use {give}"
                ),
            )
        };
        let id = self.log(
            i,
            "social",
            kind,
            Some(j),
            note.clone(),
            Payload::NeighbourlyCall {
                member: j,
                neighbour: Some(n),
                give: Some(intro.give),
                take: Some(intro.take),
                accepted: !declined,
            },
            vec![],
        );
        self.remember(i, id, note.clone());
        self.remember(j, id, note.clone());
        if !declined {
            self.remember(n, id, note);
        }
        // A few minutes at the door, then the Icon goes back to its day.
        self.start(i, Personal, here, 10);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chores::KEPT_STORES;

    fn set(sim: &mut Sim, home: Id, key: &str, n: usize) -> Id {
        let k = sim.s.data.item_id(key).unwrap();
        for c in [sim.larder(home), sim.cupboard(home)].into_iter().flatten() {
            sim.s.container_inventory[c][k].count = 0;
        }
        sim.stow_stores(home, k, n);
        k
    }

    /// Two residents of different households in Tanny's settlement who do
    /// not know each other, both known to Tanny, every kept store at its
    /// reserve, and nobody carrying anything.
    fn strangers(sim: &mut Sim) -> (Id, Id, Id) {
        let data = &sim.s.data;
        let icon = data
            .people
            .iter()
            .find(|p| p.name == "Tanny")
            .expect("Tanny")
            .id;
        let local = data.district(data.people[icon].home);
        let locals: Vec<Id> = data
            .people
            .iter()
            .filter(|p| {
                p.machine.is_none()
                    && p.is_active()
                    && data.district(p.home) == local
                    && data.index.larders[p.home].is_some()
            })
            .map(|p| p.id)
            .collect();
        let (a, b) = locals
            .iter()
            .flat_map(|&a| locals.iter().map(move |&b| (a, b)))
            .find(|&(a, b)| {
                data.people[a].home != data.people[b].home
                    && data
                        .route_for(
                            a,
                            data.people[a].home,
                            data.rooms[data.people[b].home].parent,
                        )
                        .is_some()
            })
            .expect("two households in Tanny's settlement");
        for x in [a, b] {
            let home = sim.s.data.people[x].home;
            // Nobody else in either household has a bond that could find
            // the swap on their own.
            for m in sim.household(home) {
                crate::tests::relocate(sim, m, home);
            }
            for key in KEPT_STORES {
                let reserve = sim.reserve_of(home, key);
                set(sim, home, key, reserve);
            }
            sim.edit(x).inventory.fill(ItemStack::default());
        }
        sim.edit(a).bonds.clear();
        sim.edit(b).bonds.remove(&a);
        // Tanny knows only these two, so nobody else is the better match.
        sim.edit(icon).bonds.clear();
        for x in [a, b] {
            let bond = sim.edit(icon).bonds.entry(x).or_default();
            bond.familiar = 3;
            bond.trust = 5;
        }
        let tanny_home = sim.s.data.people[icon].home;
        crate::tests::relocate(sim, icon, tanny_home);
        sim.edit(icon).neighbourly_call = None;
        (icon, a, b)
    }

    /// The flour-for-preserve case from `barter.rs`, but the two kitchens
    /// have never met: only Tanny knows both.
    fn short_of_flour(sim: &mut Sim, a: Id, b: Id) -> (Id, Id) {
        let (home_a, home_b) = (sim.s.data.people[a].home, sim.s.data.people[b].home);
        let flour = set(sim, home_a, "rye-flour", 0);
        let keep = sim.reserve_of(home_a, "berry-preserve");
        let preserve = set(sim, home_a, "berry-preserve", keep + 1);
        let spare = sim.reserve_of(home_b, "rye-flour") + 2;
        set(sim, home_b, "rye-flour", spare);
        set(sim, home_b, "berry-preserve", 0);
        (flour, preserve)
    }

    /// The newest call event at a door.
    fn last_call(sim: &Sim) -> &Event {
        sim.s
            .events
            .iter()
            .rev()
            .find(|e| matches!(e.payload, Payload::NeighbourlyCall { .. }))
            .expect("a call was logged")
    }

    fn call(sim: &mut Sim, icon: Id, intro: Introduction) -> Plan {
        crate::tests::relocate(sim, icon, intro.doorstep);
        Plan {
            visit: None,
            packed: None,
            act: Personal,
            to: intro.doorstep,
            peer: Some(intro.member),
            score: 100,
            errand: None,
            chore: None,
            why: Some(Reason {
                provider: NEIGHBOURLY_CALL.into(),
                ..Reason::default()
            }),
        }
    }

    /// A household that can't pay and knows nobody with a spare gets a
    /// call; the introduction opens the swap the household then makes
    /// itself. The matched household with cash in hand gets no call.
    #[test]
    fn an_icon_introduces_a_swap_the_household_then_makes() {
        let mut sim = Sim::new(42, VILLAGE);
        let (icon, a, b) = strangers(&mut sim);
        let (flour, preserve) = short_of_flour(&mut sim, a, b);

        // Contrast: the same kitchens, but the member can pay for the list.
        sim.edit(a).money = 50;
        assert!(!sim.cash_tight(a));
        assert_eq!(sim.introduction_to(icon, a), None, "a full purse shops");

        sim.edit(a).money = 0;
        assert!(sim.cash_tight(a));
        assert_eq!(sim.swap_for(a), None, "they know nobody with a spare");
        let intro = sim
            .introduction_to(icon, a)
            .expect("Tanny knows who has flour spare");
        assert_eq!(
            (intro.neighbour, intro.give, intro.take),
            (b, preserve, flour)
        );
        assert!(sim.neighbourly_call_for(icon).is_some());

        // Nothing changes hands at the door: no stores, no cash.
        let stores = |sim: &Sim| {
            [a, b].map(|x| {
                let h = sim.s.data.people[x].home;
                (sim.stores_of(h, flour), sim.stores_of(h, preserve))
            })
        };
        let (before, cash) = (stores(&sim), sim.get(a).money);
        sim.s.seed = (0..1000)
            .find(|&s| {
                let r = sim.s.data.people[a].trust;
                draw(s, a, sim.s.clock.now) % 100 >= (40 - r / 2).clamp(5, 30) as u64
            })
            .unwrap();
        let plan = call(&mut sim, icon, intro);
        assert!(sim.finish_neighbourly_call(icon, &plan));
        assert_eq!((stores(&sim), sim.get(a).money), (before, cash));
        let e = last_call(&sim);
        assert_eq!(e.kind, "introduction", "{}", e.detail);
        assert!(e.detail.starts_with("Tanny called at"), "{}", e.detail);
        for word in ["poor", "cash", "money", "afford"] {
            assert!(!e.detail.contains(word), "{}", e.detail);
        }

        // The household's own plan changes: the swap is now theirs to make.
        let swap = sim.swap_for(a).expect("the introduction opens a swap");
        assert_eq!((swap.neighbour, swap.give, swap.take), (b, preserve, flour));
        // And Tanny's walk for the day is spent.
        assert_eq!(sim.neighbourly_call_for(icon), None);

        // At the neighbour's door the household's own goods change hands,
        // and the swap names Tanny's introduction as its cause.
        let introduction = last_call(&sim).id;
        crate::tests::relocate(&mut sim, a, swap.doorstep);
        let k = sim
            .s
            .data
            .chores
            .iter()
            .position(|c| c.kind == "swap")
            .unwrap();
        sim.swap_at_door(a, k, Some(b));
        let e = sim.s.events.back().unwrap();
        assert_eq!(e.kind, "barter", "{}", e.detail);
        assert!(e.parents.contains(&introduction), "{:?}", e.parents);
        assert!(e.detail.ends_with("as Tanny had suggested"), "{}", e.detail);
        assert_eq!(sim.carried_count(a, flour), 1);
    }

    /// The member at the door can say no: nothing changes but the Icon
    /// leaves that door alone for a while.
    #[test]
    fn a_household_can_decline_the_introduction() {
        let mut sim = Sim::new(42, VILLAGE);
        let (icon, a, b) = strangers(&mut sim);
        short_of_flour(&mut sim, a, b);
        sim.edit(a).money = 0;
        let intro = sim.introduction_to(icon, a).unwrap();
        sim.edit(a).bonds.entry(icon).or_default().trust = -5;
        let plan = call(&mut sim, icon, intro);
        assert!(sim.finish_neighbourly_call(icon, &plan));
        assert_eq!(last_call(&sim).kind, "help-declined");
        assert_eq!(sim.swap_for(a), None, "no introduction was made");
        sim.s.clock.now += CALL_GAP;
        assert_eq!(
            sim.introduction_to(icon, a),
            None,
            "that door is left alone"
        );
    }

    #[test]
    fn tanny_defers_a_call_until_the_dock_can_charge() {
        let mut sim = Sim::new(42, VILLAGE);
        let (icon, a, b) = strangers(&mut sim);
        short_of_flour(&mut sim, a, b);
        sim.edit(a).money = 0;
        let (intro, walk) = sim
            .neighbourly_call_for(icon)
            .expect("charged Icon can call");
        sim.edit(icon).icon_battery.charge = icon_power::RESERVE;
        assert!(sim.neighbourly_call_for(icon).is_none());
        assert!(sim.continue_icon_charge(icon));
        assert!(
            sim.s
                .events
                .iter()
                .any(|e| e.actor == icon && e.kind == "call delayed")
        );

        sim.s.power.set_test_fuel(0);
        let previous = sim.s.clock.now;
        sim.s.clock.now += 10;
        assert_eq!(sim.settle_icons(previous), 0);
        assert_eq!(sim.get(icon).icon_battery.charge, icon_power::RESERVE);

        sim.s.power.set_test_fuel(2_000);
        sim.s.clock.now += 80;
        assert_eq!(sim.settle_icons(previous + 10), 80);
        sim.s.clock.now = previous;
        assert!(!sim.continue_icon_charge(icon));
        assert!(sim.icon_can_call(icon, intro.doorstep, walk));
        assert_eq!(sim.neighbourly_call_for(icon), Some((intro, walk)));
    }

    /// The ordinary island, unforced: over five days Icons call at the
    /// doors of households they know are going without, and an accepted
    /// introduction is followed by that household's own swap. Long;
    /// Validation runs it on the pushed commit and reads the printed lines.
    #[test]
    fn icons_call_on_households_in_an_ordinary_run() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.event_capture = Some(crate::events::EventCapture {
            filter: |e| {
                matches!(
                    e.payload,
                    Payload::NeighbourlyCall { .. } | Payload::IconCharge { .. }
                ) || (e.kind == "barter" && !e.parents.is_empty())
            },
            captured: Vec::new(),
            last: sim.s.stats.events,
        });
        sim.advance(5 * 1440);
        let events = &sim.event_capture.as_ref().unwrap().captured;
        for e in events {
            eprintln!(
                "day {} {:02}:{:02} {}: {}",
                e.time / 1440 + 1,
                e.time % 1440 / 60,
                e.time % 60,
                e.kind,
                e.detail
            );
        }
        let calls: Vec<_> = events
            .iter()
            .filter(|e| matches!(e.payload, Payload::NeighbourlyCall { .. }))
            .collect();
        assert!(!calls.is_empty(), "no Icon called at a door in five days");
        assert!(
            calls
                .iter()
                .all(|e| sim.s.data.people[e.actor].machine.is_some()),
            "only Icons make these calls"
        );
        let introduced = calls.iter().filter(|e| e.kind == "introduction").count();
        let followed = events
            .iter()
            .filter(|e| e.kind == "barter" && e.detail.contains("had suggested"))
            .count();
        eprintln!(
            "{} calls, {introduced} introductions, {followed} swaps after one",
            calls.len()
        );
    }
}
