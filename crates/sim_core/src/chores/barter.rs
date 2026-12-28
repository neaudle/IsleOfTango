//! Swapping kept stores between households: a household short of one good
//! and holding more than it needs of another takes the spare to a
//! neighbour who has the opposite problem. Split from `chores.rs`; the
//! chore mechanism calls in.
//!
//! Nothing marks a household as poor. The errand runner's own purse decides
//! how much a swap is worth to them: one who cannot replace missing reserves
//! will part with any spare, while one who can pay offers only a real
//! surplus and would usually rather shop. Goods are only moved, never made,
//! so a swap cannot feed a runaway or starve anyone.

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

/// The stackable goods every household keeps a reserve of
/// and can swap when it has more than the reserve.
const KEPT_STORES: [&str; 11] = [
    "smoked-fish",
    "dried-kelp",
    "berry-preserve",
    "potato-flour",
    "stove-wood",
    "lye-soap",
    "tarred-twine",
    "tool-oil",
    "coarse-salt",
    crate::freighter::RICE,
    crate::freighter::TINNED,
];

impl Sim {
    /// How many of a kept good the household wants in hand. A larger
    /// household keeps two of each cooking staple, so a pot cooked tonight
    /// does not leave tomorrow's kitchen bare. Every household keeps two
    /// sticks of stove wood, since every cooked meal burns one.
    fn reserve_of(&self, home: Id, key: &str) -> usize {
        match key {
            "stove-wood" => 2,
            "smoked-fish" | "dried-kelp" | "berry-preserve" | "potato-flour" | "rice"
                if self.s.data.household_size(home) >= 3 =>
            {
                2
            }
            _ => 1,
        }
    }

    /// Units of a kept good beyond what the household keeps in reserve.
    fn spare_stores(&self, home: Id, key: &str) -> usize {
        self.s.data.item_id(key).map_or(0, |k| {
            self.stores_of(home, k)
                .saturating_sub(self.reserve_of(home, key))
        })
    }

    /// Barter considers the cost of replacing the household's reserves.
    pub(crate) fn cash_tight(&self, i: Id) -> bool {
        let home = self.s.data.people[i].home;
        let cost: u64 = KEPT_STORES
            .iter()
            .filter_map(|key| {
                let k = self.s.data.item_id(key)?;
                (self.stores_of(home, k) + self.carried_count(i, k) < self.reserve_of(home, key))
                    .then(|| self.s.data.items[k].price.max(1))
            })
            .sum();
        self.get(i).money < cost
    }

    /// The swap this resident's household could make with one neighbouring
    /// household, if both sides want what the other has spare.
    pub(crate) fn swap_with(&self, i: Id, their_home: Id, cash_tight: bool) -> Option<(Id, Id)> {
        self.swap_match(i, &self.swap_wants(i, cash_tight), their_home)
    }

    /// The kept goods this resident's household is short of, and those it
    /// could part with, in the order the stores are kept. One who can pay
    /// gives only a real surplus, never the last spare.
    fn swap_wants(&self, i: Id, cash_tight: bool) -> (Vec<(&'static str, Id)>, Vec<(&'static str, Id)>) {
        let home = self.s.data.people[i].home;
        let enough = if cash_tight { 1 } else { 2 };
        let (mut short, mut spare) = (vec![], vec![]);
        for key in KEPT_STORES {
            let Some(k) = self.s.data.item_id(key) else { continue };
            if self.stores_of(home, k) + self.carried_count(i, k) < self.reserve_of(home, key) {
                short.push((key, k));
            }
            if self.spare_stores(home, key) >= enough {
                spare.push((key, k));
            }
        }
        (short, spare)
    }

    /// What would change hands with one other household, given what this
    /// one wants and can spare.
    fn swap_match(
        &self,
        i: Id,
        (short, spare): &(Vec<(&'static str, Id)>, Vec<(&'static str, Id)>),
        their_home: Id,
    ) -> Option<(Id, Id)> {
        if their_home == self.s.data.people[i].home {
            return None;
        }
        let &(_, take) = short.iter().find(|&&(key, _)| self.spare_stores(their_home, key) >= 1)?;
        let &(_, give) = spare
            .iter()
            .find(|&&(key, k)| k != take && self.stores_of(their_home, k) < self.reserve_of(their_home, key))?;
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
        // Most households want for nothing or have nothing over: no door to try.
        let wants = self.swap_wants(i, cash_tight);
        if wants.0.is_empty() || wants.1.is_empty() {
            return None;
        }
        a.bonds
            .iter()
            .filter(|&(&j, b)| {
                b.trust >= 1
                    && self.s.data.people[j].machine.is_none()
                    && self.s.data.district(self.s.data.people[j].home) == local
            })
            .filter_map(|(&j, b)| {
                let home = self.s.data.people[j].home;
                let (give, take) = self.swap_match(i, &wants, home)?;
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
