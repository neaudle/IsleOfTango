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
    pub(crate) warm_age: Minute,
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

    /// Effective storage age, including accelerated ageing during outages.
    pub fn age_at(self, now: Minute) -> Minute {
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
        let is_larder = self.larder_container(container);
        let mut used = Vec::new();
        if !is_larder && !self.s.larder_lots.contains_key(&container) {
            return used;
        }
        let Some(stock) = self.s.container_inventory.get(container) else {
            self.s.larder_lots.remove(&container);
            return used;
        };
        // Empty slots still matter when the last portion just left. Start
        // with those tracked lots, including gifts, then add new perishables.
        // Process in catalog order so consumed favors stay ordered.
        let mut items: Vec<_> = self.s.larder_lots.get(&container)
            .into_iter()
            .flatten()
            .map(|lot| lot.item)
            .filter(|&item| item < stock.len())
            .collect();
        if is_larder {
            items.extend(stock.iter().enumerate().filter_map(|(k, slot)| {
                (slot.count > 0 && self.shelf_life(k).is_some()).then_some(k)
            }));
        }
        items.sort_unstable();
        items.dedup();
        if items.is_empty() {
            self.s.larder_lots.remove(&container);
            return used;
        }
        let life = |item| is_larder.then(|| self.shelf_life(item)).flatten();
        let items: Vec<_> = items.into_iter()
            .map(|item| (item, life(item).unwrap_or(Minute::MAX)))
            .collect();
        let lots = self.s.larder_lots.entry(container).or_default();
        for &(item, life) in &items {
            let have = stock[item].count;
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
        match self.s.container_inventory[container][item].count {
            0 => 0,
            count => count.saturating_sub(self.spoiled_in(container, item)),
        }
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
            let mut note = format!(
                "{} threw out {what} that had gone off in the {}",
                self.s.data.people[i].name, self.s.data.containers[l].name
            );
            if self.s.data.rooms[home].town == "reach"
                && self.s.power.works.scraps(Some(i), now, n)
            {
                note.push_str(". The fuel works took scraps for biodiesel");
            }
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

#[test]
fn larder_uses_the_last_safe_gift_before_removing_spoiled_stock() {
    let mut sim = Sim::new(42, EVERYONE);
    let larder = *sim.s.data.index.larders.iter().flatten().next().unwrap();
    let meal = sim.s.data.meals()[0];
    let gift = causes::Cause::recorded(123);
    sim.s.larder_lots.remove(&larder);
    sim.s.container_inventory[larder].fill(ItemStack::default());
    sim.s.container_inventory[larder][meal].count = 1;
    sim.sync_lots(larder, 0);
    sim.s.container_inventory[larder][meal].count = 2;
    sim.sync_lots(larder, MEAL_LIFE);
    sim.s.larder_lots.get_mut(&larder).unwrap()[1].favor = Some(gift);

    sim.s.container_inventory[larder][meal].count = 1;
    assert_eq!(sim.sync_lots(larder, MEAL_LIFE), [gift]);
    assert_eq!(sim.s.larder_lots[&larder][0].made, 0);
    sim.s.container_inventory[larder][meal].count = 0;
    assert!(sim.sync_lots(larder, MEAL_LIFE).is_empty());
    assert!(!sim.s.larder_lots.contains_key(&larder));
}
