use super::*;

/// The count of one kind of good in one place, such as meals on a shelf.
/// Keep a particular tool or boat in `objects.rs` instead. Don't count it here
/// too: it would take up space twice and could be moved as two separate things.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStack {
    pub count: usize,
}

impl State {
    pub(super) fn validate_inventories(&self, agents: &[Agent]) -> Result<(), String> {
        let valid = |stock: &[ItemStack], carried: bool| {
            stock.len() == self.data.items.len()
                && stock.iter().zip(&self.data.items).all(|(slot, item)| {
                    if item.is_individual() {
                        slot.count == 0
                    } else {
                        !carried || slot.count <= item.stack
                    }
                })
        };
        if self.container_inventory.len() != self.data.containers.len() {
            return Err("wrong container count".into());
        }
        // A container has one space limit, even though stacks and individually
        // tracked objects are saved in different lists.
        let mut remaining: Vec<_> = self.data.containers.iter().map(|c| c.capacity).collect();
        for thing in &self.things {
            if let Place::Stored(id) = thing.place {
                let room = remaining
                    .get_mut(id)
                    .ok_or_else(|| format!("object #{} has no container {id}", thing.serial))?;
                *room = room
                    .checked_sub(1)
                    .ok_or_else(|| format!("container {id} exceeds capacity"))?;
            }
        }
        for (id, stock) in self.container_inventory.iter().enumerate() {
            if !valid(stock, false)
                || stock
                    .iter()
                    .try_fold(remaining[id], |room, slot| room.checked_sub(slot.count))
                    .is_none()
            {
                return Err(format!(
                    "invalid inventory in container {id} ({})",
                    self.data.containers[id].key
                ));
            }
        }
        for (i, a) in agents.iter().enumerate() {
            if !valid(&a.inventory, true) {
                return Err(format!("invalid inventory for resident {i}"));
            }
        }
        Ok(())
    }
}

impl Sim {
    pub(super) fn bags(&self, i: Id) -> impl Iterator<Item = Id> + '_ {
        self.s.data.bags_of(i).into_iter()
    }
    pub(super) fn bag_pockets(&self, i: Id) -> impl Iterator<Item = Id> + '_ {
        self.bags(i).flat_map(move |bag| {
            std::iter::once(bag).chain(self.s.data.pockets_of(bag))
        })
    }
    pub(super) fn bag_with(&self, i: Id, item: Id) -> Option<Id> {
        self.bag_pockets(i)
            .find(|&k| self.s.container_inventory[k][item].count > 0)
    }
    pub(super) fn carried_meal(&self, i: Id) -> Option<Id> {
        let meals = self.s.data.meals();
        let first = |stock: &[ItemStack]| {
            meals.iter().copied().find(|&item| stock[item].count > 0)
        };
        first(&self.get(i).inventory).or_else(|| {
            self.bag_pockets(i).find_map(|k| first(&self.s.container_inventory[k]))
        })
    }

    /// Spend one packed serving only if both diners can use their half.
    pub(super) fn split_serving(&mut self, i: Id, j: Id, item: Id) -> Option<i32> {
        let relief = (self.s.data.items[item].hunger / 2).max(1);
        if self.get(i).hunger < relief || self.get(j).hunger < relief {
            return None;
        }
        let held = self.get(i).inventory[item].count;
        if self.get(i).packed == Some(item) && held <= 1 {
            return None;
        }
        if held > 0 {
            self.edit(i).inventory[item].count -= 1;
        } else {
            let bag = self.bag_with(i, item)?;
            self.s.container_inventory[bag][item].count -= 1;
        }
        self.s.stats.item_used += 1;
        self.s.stats.shared += 1;
        self.edit(i).hunger -= relief;
        self.edit(j).hunger -= relief;
        Some(relief)
    }

    pub fn container_item_count(&self, container: Id, item: Id) -> Option<usize> {
        self.s
            .container_inventory
            .get(container)?
            .get(item)
            .map(|slot| slot.count)
    }
    pub fn carried_capacity(&self, i: Id) -> usize {
        self.bags(i).map(|k| self.s.data.containers[k].capacity).sum()
    }
    pub(super) fn personal_item_count(&self, i: Id) -> usize {
        self.get(i)
            .inventory
            .iter()
            .enumerate()
            .filter(|(item, _)| self.s.data.items[*item].category != "trinket")
            .map(|(_, slot)| slot.count)
            .sum::<usize>()
            + self
                .bag_pockets(i)
                .map(|k| self.container_load(k))
                .sum::<usize>()
    }
    pub fn take_item_from_container(&mut self, i: Id, item: Id, container: Id) -> bool {
        if i >= self.agents.len() || item >= self.s.data.items.len() {
            return false;
        }
        // A household's own larder is opened for a meal without a bag; a
        // shop or pantry shelf only gives what the buyer can carry.
        let Some(storage) = self.s.data.containers.get(container) else {
            return false;
        };
        let own_larder = storage.key.ends_with("-larder");
        if !self.can_reach_container(i, container)
            || (storage.category == "storage"
                && !own_larder
                && self.personal_item_count(i) >= self.carried_capacity(i))
            || self.get(i).inventory[item].count >= self.s.data.items[item].stack
            || self.fresh_in(container, item) == 0
        {
            return false;
        }
        self.sync_lots(container, self.s.clock.now);
        self.s.container_inventory[container][item].count -= 1;
        self.sync_lots(container, self.s.clock.now);
        self.agents[i].inventory[item].count += 1;
        self.s.stats.item_taken += 1;
        self.log(
            i,
            "items",
            "take",
            None,
            format!(
                "{}: taken {}",
                self.s.data.containers[container].name, self.s.data.items[item].name
            ),
            Payload::Item {
                item,
                container: Some(container),
                quantity: 1,
                used: false,
            },
            vec![],
        );
        true
    }
    pub(super) fn appreciate_meal(&mut self, i: Id, item: Id) {
        let dish = &self.s.data.items[item];
        let hunger = self.get(i).hunger;
        // Count a meal that took the edge off a real appetite.
        if hunger.min(dish.hunger) < 100
            || self.s.data.people[i].machine.is_some()
            || self.favorite_meal(i).is_some()
        {
            return;
        }
        let day = self.s.clock.now / 1440;
        let a = self.edit(i);
        let (count, last_day) = a.meal_appreciation.entry(item).or_insert((0, day));
        if *count == 0 || *last_day != day {
            *count += 1;
            *last_day = day;
            if *count >= 3 {
                a.learned_favorite = Some(item);
                a.meal_appreciation.clear();
            }
        }
    }

    pub(super) fn consume_meal(&mut self, i: Id, item: Id) -> Option<i32> {
        let definition = self.s.data.items.get(item)?;
        if definition.category != "meal"
            || self.agents.get(i)?.inventory[item].count == 0
            || self.s.data.people[i].machine.is_some()
        {
            return None;
        }
        let name = definition.name.clone();
        let hunger = definition.hunger;
        let detail = if self.favorite_meal(i) == Some(item) {
            format!("consumed {name} (favorite dish)")
        } else {
            format!("consumed {name}")
        };
        {
            let agent = self.edit(i);
            if agent.packed == Some(item) {
                agent.packed = None;
            }
            agent.inventory[item].count -= 1;
        }
        self.s.stats.item_used += 1;
        self.log(
            i,
            "items",
            "use",
            None,
            detail,
            Payload::Item {
                item,
                container: None,
                quantity: 1,
                used: true,
            },
            vec![],
        );
        Some(hunger)
    }
}
