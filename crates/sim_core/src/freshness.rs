//! Food in a home larder ages, and goes off.
//!
//! The larder's counts in `container_inventory` stay the one truth of what is
//! there. Beside them, `State::larder_lots` remembers when each batch of a
//! perishable good or returned ingredient came in. Cooked dishes
//! keep two days; smoked fish keeps six; dry staples (flour, kelp, preserve,
//! salt) and household stores keep. Whoever takes from the larder takes the
//! oldest safe batch first, and a household eats up the portion nearest to
//! turning before a favourite. Food past its life is not eaten, cooked with or
//! counted as stock: it waits on the shelf until someone at home clears it out
//! (the `discard` chore), and the empty kitchen it leaves behind is what sends
//! someone to the shop.
//!
//! Lots are reconciled with the counts hourly and whenever goods are stowed,
//! so code that takes a portion straight off the larder needs no bookkeeping:
//! a missing unit is taken from the oldest batch still safe to eat.

use super::*;

/// How long a cooked dish keeps in a home larder.
pub(crate) const MEAL_LIFE: Minute = 2 * 1440;
/// How long smoked fish keeps once it is home.
pub(crate) const FISH_LIFE: Minute = 6 * 1440;
/// A dish this old is eaten before a favourite.
pub(crate) const EAT_FIRST_AGE: Minute = 1440;

/// One batch in household stores. Untagged staples only need lots while a gift of that item remains.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lot {
    pub item: Id,
    pub made: Minute,
    pub count: usize,
    #[serde(default)]
    warm_age: Minute,
    /// The pot these portions came from, for a cooked lot that was traced
    /// (`plate.rs`). Opening stock, gifts and older saves have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch: Option<crate::plate::Batch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) favor: Option<causes::Cause>,
}

/// What a home's larder holds by freshness, for inspectors and News.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LarderFreshness {
    /// Portions and units still safe to use.
    pub fresh: usize,
    /// Safe units old enough to be used first.
    pub use_first: usize,
    /// Units past their life, waiting to be thrown out.
    pub spoiled: usize,
    /// The oldest safe perishable: item and minutes since it came in.
    pub oldest: Option<(Id, Minute)>,
}

impl Lot {
    fn age(self, now: Minute) -> Minute {
        now.saturating_sub(self.made) + self.warm_age
    }

    pub(crate) fn age_at(self, now: Minute) -> Minute {
        self.age(now)
    }
}

impl Sim {
    pub(super) fn warm_reach_lots(&mut self, minutes: Minute) {
        for (&container, lots) in &mut self.s.larder_lots {
            let room = self.s.data.containers[container].room;
            if room.is_some_and(|room| self.s.data.rooms[room].town == "reach") {
                for lot in lots {
                    lot.warm_age += 3 * minutes;
                }
            }
        }
    }

    pub fn has_cold_store(&self, room: Id) -> bool {
        let place = &self.s.data.rooms[room];
        place.key == power::CAFE || (place.town == "reach" && self.larder(room).is_some())
    }

    /// How long a good keeps in a home larder; `None` for what keeps.
    pub fn shelf_life(&self, item: Id) -> Option<Minute> {
        let item = self.s.data.items.get(item)?;
        if item.category == "meal" {
            Some(MEAL_LIFE)
        } else if item.key == "smoked-fish" {
            Some(FISH_LIFE)
        } else {
            None
        }
    }

    fn larder_container(&self, container: Id) -> bool {
        self.s
            .data
            .containers
            .get(container)
            .is_some_and(|c| c.key.ends_with("-larder"))
    }

    /// Bring a larder's lots in line with its counts at `at`. A unit gone
    /// since the last look left from the oldest safe batch; a unit that
    /// appeared without a stow came in now.
    pub(crate) fn sync_lots(&mut self, container: Id, at: Minute) -> Vec<causes::Cause> {
        self.reconcile_lots(container, at, None)
    }

    pub(super) fn record_favor_lot(
        &mut self,
        container: Id,
        item: Id,
        count: usize,
        source: causes::Cause,
    ) {
        self.reconcile_lots(container, self.s.clock.now, Some((item, count, source)));
    }

    fn reconcile_lots(
        &mut self,
        container: Id,
        at: Minute,
        incoming: Option<(Id, usize, causes::Cause)>,
    ) -> Vec<causes::Cause> {
        let is_larder = self.larder_container(container);
        let mut used = Vec::new();
        if !is_larder && incoming.is_none() && !self.s.larder_lots.contains_key(&container) {
            return used;
        }
        let items: Vec<(Id, Minute)> = self
            .s
            .container_inventory
            .get(container)
            .map(|stock| {
                stock
                    .iter()
                    .enumerate()
                    .filter_map(|(k, slot)| {
                        let tracked = self
                            .s
                            .larder_lots
                            .get(&container)
                            .is_some_and(|lots| lots.iter().any(|l| l.item == k));
                        let life = is_larder.then(|| self.shelf_life(k)).flatten();
                        (tracked
                            || incoming.is_some_and(|(item, _, _)| item == k)
                            || (slot.count > 0 && life.is_some()))
                        .then_some((k, life.unwrap_or(Minute::MAX)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        if items.is_empty() {
            self.s.larder_lots.remove(&container);
            return used;
        }
        let have: Vec<usize> = items
            .iter()
            .map(|&(k, _)| {
                let added = incoming
                    .filter(|&(item, _, _)| item == k)
                    .map_or(0, |(_, n, _)| n);
                self.s.container_inventory[container][k].count - added
            })
            .collect();
        let lots = self.s.larder_lots.entry(container).or_default();
        for (&(item, life), &have) in items.iter().zip(&have) {
            let held: usize = lots
                .iter()
                .filter(|l| l.item == item)
                .map(|l| l.count)
                .sum();
            if have > held {
                lots.push(Lot {
                    item,
                    made: at,
                    count: have - held,
                    warm_age: 0,
                    batch: None,
                    favor: None,
                });
            } else if have < held {
                let mut gone = held - have;
                // Safe batches oldest first, then whatever had already turned.
                let mut order: Vec<usize> =
                    (0..lots.len()).filter(|&n| lots[n].item == item).collect();
                order.sort_by_key(|&n| (lots[n].age(at) >= life, lots[n].made));
                for n in order {
                    let take = lots[n].count.min(gone);
                    if take > 0
                        && let Some(source) = lots[n].favor
                    {
                        used.push(source);
                    }
                    lots[n].count -= take;
                    gone -= take;
                    if gone == 0 {
                        break;
                    }
                }
            }
        }
        if let Some((item, count, source)) = incoming {
            lots.push(Lot {
                item,
                made: at,
                count,
                warm_age: 0,
                batch: None,
                favor: Some(source),
            });
        }
        let gifts: BTreeSet<_> = lots
            .iter()
            .filter(|lot| lot.count > 0 && lot.favor.is_some())
            .map(|lot| lot.item)
            .collect();
        lots.retain(|l| {
            l.count > 0
                && (gifts.contains(&l.item)
                    || items
                        .iter()
                        .any(|&(item, life)| item == l.item && life != Minute::MAX))
        });
        lots.sort_by_key(|l| (l.made, l.item));
        if lots.is_empty() {
            self.s.larder_lots.remove(&container);
        }
        used
    }

    /// Reconcile at the clock's hourly deadline so a new lot starts aging
    /// at the same minute even when an advance ends between resident turns.
    pub(crate) fn age_larders(&mut self) {
        let hour = self.s.clock.now;
        let larders: Vec<Id> = self
            .s
            .data
            .index
            .larders
            .iter()
            .flatten()
            .copied()
            .collect();
        for c in larders {
            self.sync_lots(c, hour);
        }
    }

    /// Units of this good in the container that have gone off.
    pub fn spoiled_in(&self, container: Id, item: Id) -> usize {
        if !self.larder_container(container) {
            return 0;
        }
        let (Some(life), Some(lots)) = (self.shelf_life(item), self.s.larder_lots.get(&container))
        else {
            return 0;
        };
        let now = self.s.clock.now;
        let spoiled: usize = lots
            .iter()
            .filter(|l| l.item == item && l.age(now) >= life)
            .map(|l| l.count)
            .sum();
        spoiled.min(self.s.container_inventory[container][item].count)
    }

    /// Units of this good in the container still fit to use.
    pub fn fresh_in(&self, container: Id, item: Id) -> usize {
        self.s.container_inventory[container][item]
            .count
            .saturating_sub(self.spoiled_in(container, item))
    }

    /// Minutes since the oldest safe unit of this good came in.
    pub(crate) fn oldest_safe_age(&self, container: Id, item: Id) -> Option<Minute> {
        let life = self.shelf_life(item)?;
        let now = self.s.clock.now;
        self.s
            .larder_lots
            .get(&container)?
            .iter()
            .filter(|l| l.item == item && l.age(now) < life)
            .map(|l| l.age(now))
            .max()
    }

    /// The freshness of everything perishable in a home's larder.
    pub fn larder_freshness(&self, home: Id) -> LarderFreshness {
        let mut out = LarderFreshness::default();
        let Some(l) = self.larder(home) else {
            return out;
        };
        for item in 0..self.s.data.items.len() {
            let Some(life) = self.shelf_life(item) else {
                continue;
            };
            if self.s.container_inventory[l][item].count == 0 {
                continue;
            }
            out.fresh += self.fresh_in(l, item);
            out.spoiled += self.spoiled_in(l, item);
            if let Some(age) = self.oldest_safe_age(l, item) {
                let first = if self.s.data.items[item].category == "meal" {
                    EAT_FIRST_AGE
                } else {
                    life - EAT_FIRST_AGE
                };
                if age >= first {
                    out.use_first += self.fresh_in(l, item);
                }
                if out.oldest.is_none_or(|(_, a)| age > a) {
                    out.oldest = Some((item, age));
                }
            }
        }
        out
    }

    /// Whether a dish in this larder has sat long enough to eat before a favourite.
    pub(crate) fn eat_first(&self, container: Id, item: Id) -> bool {
        self.s.data.items[item].category == "meal"
            && self
                .oldest_safe_age(container, item)
                .is_some_and(|age| age >= EAT_FIRST_AGE)
    }

    /// Clear spoiled food out of the household's larder. Returns what the
    /// chronicle says, and logs one event per good thrown out.
    pub(crate) fn discard_spoiled(&mut self, i: Id) -> String {
        let home = self.s.data.people[i].home;
        let Some(l) = self.larder(home) else {
            return "found no larder to clear".into();
        };
        let now = self.s.clock.now;
        self.sync_lots(l, now);
        let mut thrown = vec![];
        for item in 0..self.s.data.items.len() {
            let n = self.spoiled_in(l, item);
            if n == 0 {
                continue;
            }
            let life = self.shelf_life(item).unwrap_or(MEAL_LIFE);
            self.s.container_inventory[l][item].count -= n;
            if let Some(lots) = self.s.larder_lots.get_mut(&l) {
                lots.retain(|lot| lot.item != item || lot.age(now) < life);
            }
            let name = self.s.data.items[item].name.to_lowercase();
            let what = if self.s.data.items[item].category == "meal" {
                format!("{n} portion{} of {name}", if n == 1 { "" } else { "s" })
            } else {
                format!("{n} × {name}")
            };
            let note = format!(
                "{} threw out {what} that had gone off in the {}",
                self.s.data.people[i].name, self.s.data.containers[l].name
            );
            self.log(
                i,
                "items",
                "spoiled",
                None,
                note,
                Payload::Item {
                    item,
                    container: Some(l),
                    quantity: n,
                    used: true,
                },
                vec![],
            );
            thrown.push(what);
        }
        if self
            .s
            .larder_lots
            .get(&l)
            .is_some_and(|lots| lots.is_empty())
        {
            self.s.larder_lots.remove(&l);
        }
        if thrown.is_empty() {
            "found nothing in the larder had turned".into()
        } else {
            format!("threw out {} that had gone off", thrown.join(" and "))
        }
    }

    /// A resident at home ate a portion that had sat a day, before it turned:
    /// said plainly, and named as a swap when their favourite was there too.
    pub(crate) fn note_older_portion(&mut self, i: Id, item: Id, larder: Id) {
        let name = self.s.data.items[item].name.to_lowercase();
        let favorite = self
            .favorite_meal(i)
            .filter(|&f| f != item && self.fresh_in(larder, f) > 0)
            .map(|f| self.s.data.items[f].name.to_lowercase());
        let who = &self.s.data.people[i].name;
        let note = match favorite {
            Some(f) => format!(
                "{who} ate up yesterday's {name} before it turned, leaving the {f} for later"
            ),
            None => format!("{who} ate up yesterday's {name} before it turned"),
        };
        self.log(
            i,
            "items",
            "ate older",
            None,
            note,
            Payload::Item {
                item,
                container: Some(larder),
                quantity: 1,
                used: true,
            },
            vec![],
        );
    }

    /// Whether no home dish can be cooked from the household's safe stores.
    pub fn kitchen_short(&self, home: Id) -> bool {
        let cooks: Vec<&Chore> = self
            .s
            .data
            .chores
            .iter()
            .filter(|c| c.kind == "cook" && !c.assigned_only)
            .collect();
        !cooks.is_empty() && !cooks.iter().any(|c| self.can_supply(home, c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home_with_larder(sim: &Sim) -> (Id, Id, Id) {
        let i = (0..sim.agents.len())
            .find(|&i| {
                sim.s.data.people[i].machine.is_none()
                    && sim.larder(sim.s.data.people[i].home).is_some()
            })
            .expect("a resident with a larder");
        let home = sim.s.data.people[i].home;
        (i, home, sim.larder(home).unwrap())
    }

    /// Cooked food ages out after two days while dry staples keep; the
    /// household eats from the oldest safe batch, and only a resident's own
    /// clear-out takes the spoiled portions off the shelf.
    #[test]
    fn cooked_food_spoils_staples_keep_and_a_resident_clears_it_out() {
        let mut sim = Sim::new(42, 15);
        let (i, home, l) = home_with_larder(&sim);
        let porridge = sim.s.data.item_id("fish-porridge").unwrap();
        let flour = sim.s.data.item_id("rye-flour").unwrap();
        let fish = sim.s.data.item_id("smoked-fish").unwrap();
        assert_eq!(sim.shelf_life(flour), None, "flour is a staple");
        assert!(sim.shelf_life(fish).unwrap() > sim.shelf_life(porridge).unwrap());
        for k in 0..sim.s.data.items.len() {
            if sim.s.data.items[k].category == "meal" {
                sim.s.container_inventory[l][k].count = 0;
            }
        }
        sim.s.larder_lots.remove(&l);
        let flour_before = sim.s.container_inventory[l][flour].count;
        // An old pot and a new pot of the same dish.
        sim.s.clock.now = 10 * 60;
        sim.stow_stores(home, porridge, 2);
        sim.s.clock.now = 34 * 60;
        sim.stow_stores(home, porridge, 3);
        assert_eq!(sim.meals_ready(home), 5);
        // A portion eaten straight off the shelf leaves the older pot.
        sim.s.container_inventory[l][porridge].count -= 1;
        sim.sync_lots(l, 35 * 60);
        let lots = sim.s.larder_lots[&l].clone();
        assert_eq!(
            lots.iter()
                .filter(|lot| lot.item == porridge)
                .map(|lot| (lot.made, lot.count))
                .collect::<Vec<_>>(),
            vec![(10 * 60, 1), (34 * 60, 3)]
        );
        assert!(
            sim.eat_first(l, porridge),
            "a day-old portion is eaten first"
        );
        // Past two days the old portion is no longer food.
        sim.s.clock.now = 10 * 60 + MEAL_LIFE;
        assert_eq!(sim.spoiled_in(l, porridge), 1);
        assert_eq!(sim.meals_ready(home), 3);
        let f = sim.larder_freshness(home);
        assert_eq!(f.spoiled, 1);
        // Eating now takes from the safe pot, never the spoiled one.
        sim.s.container_inventory[l][porridge].count -= 1;
        sim.sync_lots(l, sim.s.clock.now);
        assert_eq!(sim.spoiled_in(l, porridge), 1);
        assert_eq!(sim.meals_ready(home), 2);
        // The clear-out is a resident's act with its own event.
        let before = sim.s.events.len();
        let said = sim.discard_spoiled(i);
        let dish = sim.s.data.items[porridge].name.to_lowercase();
        assert!(said.contains(&format!("1 portion of {dish}")), "{said}");
        assert_eq!(sim.s.container_inventory[l][porridge].count, 2);
        assert_eq!(sim.spoiled_in(l, porridge), 0);
        assert!(
            sim.s
                .events
                .iter()
                .skip(before)
                .any(|e| e.kind == "spoiled" && e.actor == i)
        );
        // The dry staple never aged.
        assert_eq!(sim.s.container_inventory[l][flour].count, flour_before);
    }

    /// Spoiled fish is not stock: the household counts it short, its cooking
    /// turns to another dish, and with nothing cookable the kitchen is short.
    #[test]
    fn spoiled_fish_leaves_the_household_short() {
        let mut sim = Sim::new(42, 15);
        let (_, home, l) = home_with_larder(&sim);
        let fish = sim.s.data.item_id("smoked-fish").unwrap();
        sim.s.container_inventory[l][fish].count = 2;
        sim.s.larder_lots.remove(&l);
        sim.sync_lots(l, 0);
        assert_eq!(sim.stores_of(home, fish), 2);
        sim.s.clock.now = FISH_LIFE + 1;
        assert_eq!(sim.stores_of(home, fish), 0);
        for key in ["dried-kelp", "berry-preserve", "rye-flour"] {
            let k = sim.s.data.item_id(key).unwrap();
            sim.s.container_inventory[l][k].count = 0;
        }
        assert!(sim.kitchen_short(home));
    }
}
