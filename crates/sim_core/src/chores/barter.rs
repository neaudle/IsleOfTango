//! Swapping kept stores between households: a household short of one good
//! and holding more than it needs of another takes the spare to a
//! neighbour who has the opposite problem. Split from `chores.rs`; the
//! chore mechanism calls in.
//!
//! Nothing marks a household as poor. The errand runner's own purse decides
//! how much a swap is worth to them: one who cannot cover the shopping list
//! will part with any spare, while one who can pay offers only a real
//! surplus and would usually rather shop. Goods are only moved, never made,
//! so a swap cannot feed a runaway or starve anyone.

use super::shopping::KEPT_STORES;
use super::*;

/// A swap both households would take: who to call on, at which door, and
/// which good goes each way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Swap {
    pub neighbour: Id,
    pub doorstep: Id,
    /// From the errand runner's stores to the neighbour's.
    pub give: Id,
    /// From the neighbour's stores into the errand runner's hands.
    pub take: Id,
    /// The errand runner cannot pay for everything the household is short of.
    pub cash_tight: bool,
}

impl Sim {
    /// Units of a kept good beyond what the household keeps in reserve.
    fn spare_stores(&self, home: Id, key: &str) -> usize {
        self.s.data.item_id(key).map_or(0, |k| {
            self.stores_of(home, k)
                .saturating_sub(self.reserve_of(home, key))
        })
    }

    /// Whether the resident's purse falls short of the goods on the
    /// household's shopping list.
    pub(crate) fn cash_tight(&self, i: Id) -> bool {
        let cost: u64 = self
            .shopping_list(i)
            .iter()
            .filter(|w| matches!(w, Wanted::Item(_)))
            .map(|w| self.price_of(w))
            .sum();
        cost > 0 && self.get(i).money < cost
    }

    /// The swap this resident's household could make with one neighbouring
    /// household, if both sides want what the other has spare.
    pub(crate) fn swap_with(&self, i: Id, their_home: Id, cash_tight: bool) -> Option<(Id, Id)> {
        let home = self.s.data.people[i].home;
        if their_home == home {
            return None;
        }
        // One who can pay gives only a real surplus, never the last spare.
        let enough = if cash_tight { 1 } else { 2 };
        let item = |key: &str| self.s.data.item_id(key);
        let take = KEPT_STORES.iter().find_map(|&key| {
            let k = item(key)?;
            (self.stores_of(home, k) + self.carried_count(i, k) < self.reserve_of(home, key)
                && self.spare_stores(their_home, key) >= 1)
                .then_some(k)
        })?;
        let give = KEPT_STORES.iter().find_map(|&key| {
            let k = item(key)?;
            (k != take
                && self.spare_stores(home, key) >= enough
                && self.stores_of(their_home, k) < self.reserve_of(their_home, key))
            .then_some(k)
        })?;
        Some((give, take))
    }

    // Residents can answer from a room inside their home, as with supper guests.
    pub(crate) fn swap_host(&self, i: Id, home: Id) -> Option<Id> {
        self.household(home).into_iter().find(|&member| {
            let host = self.get(member);
            (host.room == home || self.s.data.household_room(host.room) == home)
                && host.act != Sleep
                && host.bonds.get(&i).is_none_or(|bond| bond.trust >= 0)
        })
    }

    /// The best swap the resident knows of: a neighbour they get on with,
    /// whose kitchen they know, in the same district. The good goes from the
    /// home's stores, so the resident sets out from home.
    pub(crate) fn swap_for(&self, i: Id) -> Option<Swap> {
        let a = self.get(i);
        let mine = self.s.data.people[i].home;
        if (a.room != mine && self.s.data.household_room(a.room) != mine)
            || self.personal_item_count(i) >= self.carried_capacity(i).max(4)
        {
            return None;
        }
        let local = self.s.data.district(mine);
        let cash_tight = self.cash_tight(i);
        a.bonds
            .iter()
            .filter(|&(&j, b)| {
                b.trust >= 1
                    && self.s.data.people[j].machine.is_none()
                    && self.s.data.district(self.s.data.people[j].home) == local
            })
            .filter_map(|(&j, b)| {
                let home = self.s.data.people[j].home;
                let (give, take) = self.swap_with(i, home, cash_tight)?;
                let doorstep = self.s.data.rooms[home].parent;
                self.s.data.route_for(i, a.room, doorstep)?;
                // An occupied door is a better bet than a closer friend who is out.
                Some((
                    self.swap_host(i, home).is_some(),
                    b.trust,
                    j,
                    Swap {
                        neighbour: j,
                        doorstep,
                        give,
                        take,
                        cash_tight,
                    },
                ))
            })
            .max_by_key(|&(can_answer, trust, j, _)| (can_answer, trust, std::cmp::Reverse(j)))
            .map(|(.., swap)| swap)
    }

    /// Test-only reading of why `swap_for` offers this resident nothing
    /// right now. It mirrors `swap_for`'s early returns in order, so a
    /// failing ordinary run can say which gate held the swaps back.
    #[cfg(test)]
    pub(crate) fn swap_blocker(&self, i: Id) -> &'static str {
        if self.swap_for(i).is_some() {
            return "swap on offer";
        }
        let a = self.get(i);
        let mine = self.s.data.people[i].home;
        if a.room != mine && self.s.data.household_room(a.room) != mine {
            return "away from home";
        }
        if self.personal_item_count(i) >= self.carried_capacity(i).max(4) {
            return "hands full";
        }
        let local = self.s.data.district(mine);
        let friends: Vec<Id> = a
            .bonds
            .iter()
            .filter(|&(&j, b)| {
                b.trust >= 1
                    && self.s.data.people[j].machine.is_none()
                    && self.s.data.district(self.s.data.people[j].home) == local
            })
            .map(|(&j, _)| j)
            .collect();
        if friends.is_empty() {
            return "no trusted neighbour in the district";
        }
        let short = KEPT_STORES.iter().any(|&key| {
            self.s.data.item_id(key).is_some_and(|k| {
                self.stores_of(mine, k) + self.carried_count(i, k) < self.reserve_of(mine, key)
            })
        });
        if !short {
            return "kitchen short of nothing kept";
        }
        let cash_tight = self.cash_tight(i);
        let enough = if cash_tight { 1 } else { 2 };
        let spare = KEPT_STORES
            .iter()
            .any(|&key| self.spare_stores(mine, key) >= enough);
        if !spare {
            return "no spare at home to give";
        }
        if friends.iter().all(|&j| {
            self.swap_with(i, self.s.data.people[j].home, cash_tight)
                .is_none()
        }) {
            return "no friend's kitchen fits both ways";
        }
        "no route to a fitting friend's door"
    }

    /// Test-only census: for every cash-tight resident with a kitchen, count
    /// the gate that holds their swap back at this moment.
    #[cfg(test)]
    pub(crate) fn tally_cash_tight_blockers(
        &self,
        tally: &mut std::collections::BTreeMap<&'static str, usize>,
        tight_residents: &mut std::collections::BTreeSet<Id>,
    ) {
        let d = &self.s.data;
        for p in d.active_residents() {
            if p.machine.is_some() || d.index.larders[p.home].is_none() || !self.cash_tight(p.id) {
                continue;
            }
            tight_residents.insert(p.id);
            *tally.entry(self.swap_blocker(p.id)).or_default() += 1;
        }
    }

    /// At the neighbour's door with a spare from home: if someone is in and
    /// the swap still suits both kitchens, the goods change hands.
    pub(crate) fn swap_at_door(&mut self, i: Id, k: Id, peer: Option<Id>) {
        let here = self.get(i).room;
        let now = self.s.clock.now;
        let me = self.s.data.people[i].name.clone();
        let Some(j) = peer else {
            return self.fail_chore(i, k, "nobody to swap with", None);
        };
        let their_home = self.s.data.people[j].home;
        if self.s.data.rooms[their_home].parent != here {
            return self.fail_chore(i, k, "not at the right door", None);
        }
        let Some(m) = self.swap_host(i, their_home) else {
            let note = format!(
                "{me} called at {} with a spare to swap and nobody could answer",
                self.s.data.rooms[their_home].name
            );
            self.log_chore(i, k, ChoreStage::Failed, 0, Some(j), note);
            self.edit(i).chores.entry(k).or_insert((0, 0)).1 = now;
            return self.start(i, Wait, here, 15);
        };
        let cash_tight = self.cash_tight(i);
        let Some((give, take)) = self.swap_with(i, their_home, cash_tight) else {
            return self.fail_chore(
                i,
                k,
                "neither kitchen had a spare the other still wanted",
                None,
            );
        };
        if self.personal_item_count(i) >= self.carried_capacity(i).max(4)
            || self.get(i).inventory[take].count >= self.s.data.items[take].stack
        {
            return self.fail_chore(i, k, "the swap was turned down", None);
        }
        // The spare left home in the resident's hands; it goes into the
        // neighbour's stores, and their spare comes back in the same hands
        // for the household's "store" chore to put away.
        let mine = self.s.data.people[i].home;
        assert!(self.use_stores(mine, give, 1));
        if self.stow_stores(their_home, give, 1) > 0 {
            self.stow_stores(mine, give, 1);
            return self.fail_chore(i, k, "their stores had no room for it", None);
        }
        assert!(self.use_stores(their_home, take, 1));
        self.edit(i).inventory[take].count += 1;
        let (gave, got) = (
            self.s.data.items[give].name.to_lowercase(),
            self.s.data.items[take].name.to_lowercase(),
        );
        let money = self.get(i).money;
        let why = if cash_tight {
            format!("short of cash with {money} in hand")
        } else {
            format!("with {money} in hand, clearing a surplus")
        };
        // An Icon's introduction to this household is the swap's cause
        // (`neighbourly.rs`); the resident remembers it.
        let introduced = self.get(i).memories.iter().rev().find_map(|&(id, _)| {
            let e = self.s.event(id)?;
            matches!(e.payload, Payload::NeighbourlyCall { neighbour: Some(n), accepted: true, .. }
                if self.s.data.people[n].home == their_home)
            .then_some((id, e.actor))
        });
        let mut note = format!(
            "{me}, {why}, swapped a spare {gave} for {}'s {got} at {}",
            self.s.data.people[m].name, self.s.data.rooms[their_home].name
        );
        if let Some((_, icon)) = introduced {
            note += &format!(", as {} had suggested", self.s.data.people[icon].name);
        }
        let id = self.log(
            i,
            "economy",
            "barter",
            Some(m),
            note.clone(),
            Payload::Barter {
                first: i,
                second: m,
                first_item: give,
                second_item: take,
            },
            introduced.map(|(id, _)| id).into_iter().collect(),
        );
        self.remember(i, id, note.clone());
        self.remember(m, id, note);
        self.bond_over(i, m, 1);
        if matches!(&self.get(i).lacks, Some((Lack::Item(x), _)) if *x == take) {
            self.edit(i).lacks = None;
        }
        let entry = self.edit(i).chores.entry(k).or_insert((0, 0));
        *entry = (entry.0 + 1, now);
        self.s.stats.chores_done += 1;
        self.start(i, Talk, here, 6);
        self.edit(i).partner = Some(m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two neighbouring homes in one district with a bond between a
    /// resident of each, and every kept store emptied to the reserve.
    fn neighbours(sim: &mut Sim) -> (Id, Id) {
        let data = &sim.s.data;
        let pair = data
            .people
            .iter()
            .filter(|p| p.machine.is_none() && data.index.larders[p.home].is_some())
            .flat_map(|p| {
                data.people.iter().filter_map(move |q| {
                    (q.home != p.home
                        && q.machine.is_none()
                        && data.district(q.home) == data.district(p.home)
                        && data.index.larders[q.home].is_some()
                        && data
                            .route_for(p.id, p.home, data.rooms[q.home].parent)
                            .is_some())
                    .then_some((p.id, q.id))
                })
            })
            .next()
            .expect("two neighbouring households");
        let (a, b) = pair;
        for (x, y) in [(a, b), (b, a)] {
            sim.edit(x).bonds.entry(y).or_default().trust = 10;
        }
        for x in [a, b] {
            let home = sim.s.data.people[x].home;
            for key in KEPT_STORES {
                let k = sim.s.data.item_id(key).unwrap();
                let reserve = sim.reserve_of(home, key);
                for c in [sim.larder(home), sim.cupboard(home)].into_iter().flatten() {
                    sim.s.container_inventory[c][k].count = 0;
                }
                sim.stow_stores(home, k, reserve);
            }
            sim.edit(x).inventory.fill(ItemStack::default());
        }
        (a, b)
    }

    fn set(sim: &mut Sim, home: Id, key: &str, n: usize) -> Id {
        let k = sim.s.data.item_id(key).unwrap();
        for c in [sim.larder(home), sim.cupboard(home)].into_iter().flatten() {
            sim.s.container_inventory[c][k].count = 0;
        }
        sim.stow_stores(home, k, n);
        k
    }

    /// Matched households: the same stores on both sides of the door, and
    /// only the errand runner's purse differs. Short of cash, any spare is
    /// worth swapping; able to pay, only a real surplus is.
    #[test]
    fn a_short_purse_swaps_a_spare_that_a_full_one_keeps() {
        let mut sim = Sim::new(42, VILLAGE);
        let (a, b) = neighbours(&mut sim);
        let (home_a, home_b) = (sim.s.data.people[a].home, sim.s.data.people[b].home);
        let flour = set(&mut sim, home_a, "rye-flour", 0);
        let keep = sim.reserve_of(home_a, "berry-preserve");
        let preserve = set(&mut sim, home_a, "berry-preserve", keep + 1);
        let flour_b = sim.reserve_of(home_b, "rye-flour") + 2;
        set(&mut sim, home_b, "rye-flour", flour_b);
        set(&mut sim, home_b, "berry-preserve", 0);
        crate::tests::relocate(&mut sim, a, home_a);

        sim.edit(a).money = 0;
        assert!(sim.cash_tight(a));
        let swap = sim
            .swap_for(a)
            .expect("a cash-tight household swaps its one spare");
        assert_eq!((swap.give, swap.take, swap.neighbour), (preserve, flour, b));
        assert!(swap.cash_tight);

        sim.edit(a).money = 50;
        assert!(!sim.cash_tight(a));
        assert_eq!(
            sim.swap_for(a),
            None,
            "one who can pay keeps the last spare"
        );

        // A real surplus is worth swapping even with cash in hand.
        set(&mut sim, home_a, "berry-preserve", keep + 2);
        let swap = sim.swap_for(a).expect("a surplus is swapped by anyone");
        assert!(!swap.cash_tight);

        // Away from home there is nothing to carry over.
        let doorstep = swap.doorstep;
        crate::tests::relocate(&mut sim, a, doorstep);
        assert_eq!(sim.swap_for(a), None);
    }

    /// At the door the goods change hands, nothing is made or lost, and the
    /// household now holds what it was short of.
    #[test]
    fn a_swap_at_the_door_moves_one_good_each_way() {
        let mut sim = Sim::new(42, VILLAGE);
        let (a, b) = neighbours(&mut sim);
        let (home_a, home_b) = (sim.s.data.people[a].home, sim.s.data.people[b].home);
        let flour = set(&mut sim, home_a, "rye-flour", 0);
        let keep = sim.reserve_of(home_a, "berry-preserve");
        let preserve = set(&mut sim, home_a, "berry-preserve", keep + 1);
        let flour_b = sim.reserve_of(home_b, "rye-flour") + 1;
        set(&mut sim, home_b, "rye-flour", flour_b);
        set(&mut sim, home_b, "berry-preserve", 0);
        sim.edit(a).money = 0;
        crate::tests::relocate(&mut sim, a, home_a);
        let swap = sim.swap_for(a).unwrap();
        crate::tests::relocate(&mut sim, a, swap.doorstep);
        for m in sim.household(home_b) {
            if sim.get(m).room != home_b {
                crate::tests::relocate(&mut sim, m, home_b);
            }
        }
        let total = |sim: &Sim, k| {
            sim.stores_of(home_a, k) + sim.stores_of(home_b, k) + sim.carried_count(a, k)
        };
        let before = (total(&sim, flour), total(&sim, preserve));
        let k = sim
            .s
            .data
            .chores
            .iter()
            .position(|c| c.kind == "swap")
            .unwrap();
        sim.swap_at_door(a, k, Some(b));
        assert_eq!((total(&sim, flour), total(&sim, preserve)), before);
        assert_eq!(sim.carried_count(a, flour), 1);
        assert_eq!(sim.stores_of(home_a, preserve), keep);
        assert_eq!(sim.stores_of(home_b, preserve), 1);
        let e = sim.s.events.back().unwrap();
        assert!(
            matches!(e.payload, Payload::Barter { first, first_item, second_item, .. }
                if first == a && first_item == preserve && second_item == flour),
            "{}",
            e.detail
        );
        assert!(e.detail.contains("short of cash"), "{}", e.detail);
        assert!(!sim.shopping_list(a).contains(&Wanted::Item(flour)));
    }

    /// The ordinary island, unforced: over the first days residents who
    /// cannot pay for their list swap with neighbours more often than those
    /// who can. Long; Validation runs it on the pushed commit.
    #[test]
    fn cash_tight_households_swap_more_in_an_ordinary_run() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.event_capture = Some(crate::events::EventCapture {
            filter: |e| {
                matches!(e.payload, Payload::Barter { .. })
                    || matches!(
                        e.payload,
                        Payload::Chore {
                            stage: ChoreStage::Failed,
                            ..
                        }
                    ) && (e.detail.contains("Swap stores with a neighbour")
                        || e.detail.contains("with a spare to swap"))
            },
            captured: Vec::new(),
            last: sim.s.stats.events,
        });
        // Stepped on the hour, which `advance` already stops at, so the run
        // is the same one; each hour records what held cash-tight swaps back.
        let mut blockers = std::collections::BTreeMap::new();
        let swap_chore = sim
            .s
            .data
            .chores
            .iter()
            .position(|c| c.kind == "swap")
            .unwrap();
        let mut eligible = 0;
        let mut tight_residents = std::collections::BTreeSet::new();
        for hour in 1..=4 * 24 {
            sim.advance(hour * 60);
            sim.tally_cash_tight_blockers(&mut blockers, &mut tight_residents);
            eligible += (0..sim.s.data.people.len())
                .filter(|&i| {
                    sim.swap_for(i).is_some_and(|swap| swap.cash_tight)
                        && sim
                            .chore_offers(i)
                            .iter()
                            .any(|offer| offer.chore == swap_chore)
                })
                .count();
        }
        let swaps: Vec<_> = sim
            .event_capture
            .as_ref()
            .unwrap()
            .captured
            .iter()
            .filter(|e| e.detail.contains(" swapped a spare "))
            .map(|e| e.detail.clone())
            .collect();
        let tight = swaps.iter().filter(|d| d.contains("short of cash")).count();
        let paying = swaps.len() - tight;
        eprintln!("{tight} cash-tight swaps, {paying} by residents able to pay");
        for d in &swaps {
            eprintln!("  {d}");
        }
        let failures: Vec<_> = sim
            .event_capture
            .as_ref()
            .unwrap()
            .captured
            .iter()
            .filter(|e| !matches!(e.payload, Payload::Barter { .. }))
            .map(|e| e.detail.as_str())
            .collect();
        let why = format!(
            "{} cash-tight residents; hourly swap gates {blockers:?}; {eligible} eligible chore readings; failed attempts {failures:?}",
            tight_residents.len()
        );
        assert!(
            tight > 0,
            "no cash-tight household swapped in four days; {why}"
        );
        assert!(tight > paying, "{tight} tight vs {paying} paying; {why}");
    }
}
