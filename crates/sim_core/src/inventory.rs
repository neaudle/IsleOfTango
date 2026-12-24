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
        self.s
            .data
            .containers
            .iter()
            .enumerate()
            .filter_map(move |(k, c)| {
                (c.owner == Some(i) && matches!(c.category.as_str(), "bag" | "backpack"))
                    .then_some(k)
            })
    }
    pub(super) fn bag_pockets(&self, i: Id) -> impl Iterator<Item = Id> + '_ {
        self.bags(i).flat_map(move |bag| {
            std::iter::once(bag).chain(self.s.data.containers.iter().enumerate().filter_map(
                move |(id, c)| (c.pocket.and_then(PocketMount::bag) == Some(bag)).then_some(id),
            ))
        })
    }
    pub(super) fn bag_with(&self, i: Id, item: Id) -> Option<Id> {
        self.bag_pockets(i)
            .find(|&k| self.s.container_inventory[k][item].count > 0)
    }
    pub(super) fn carried_meal(&self, i: Id) -> Option<Id> {
        self.get(i)
            .inventory
            .iter()
            .zip(&self.s.data.items)
            .position(|(slot, item)| slot.count > 0 && item.category == "meal")
            .or_else(|| {
                self.bag_pockets(i).find_map(|k| {
                    self.s.container_inventory[k]
                        .iter()
                        .zip(&self.s.data.items)
                        .position(|(slot, item)| slot.count > 0 && item.category == "meal")
                })
            })
    }

    pub fn container_item_count(&self, container: Id, item: Id) -> Option<usize> {
        self.s
            .container_inventory
            .get(container)?
            .get(item)
            .map(|slot| slot.count)
    }
    pub fn carried_capacity(&self, i: Id) -> usize {
        self.s
            .data
            .containers
            .iter()
            .filter(|container| {
                container.owner == Some(i)
                    && matches!(container.category.as_str(), "backpack" | "bag")
            })
            .map(|container| container.capacity)
            .sum()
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
    pub fn place_item(&mut self, i: Id, item: Id, container: Id) -> bool {
        if i >= self.agents.len() || item >= self.s.data.items.len() {
            return false;
        }
        if !self.can_stow_in(i, container)
            || self.get(i).inventory[item].count == 0
            || self.get(i).packed == Some(item)
            || self.container_room_for(container, Some(item)) == 0
        {
            return false;
        }
        let container_name = self.s.data.containers[container].name.clone();
        let item_name = self.s.data.items[item].name.clone();
        self.agents[i].inventory[item].count -= 1;
        self.sync_lots(container, self.s.clock.now);
        self.s.container_inventory[container][item].count += 1;
        self.s.stats.item_taken += 1;
        self.log(
            i,
            "items",
            "place",
            None,
            format!("{container_name}: placed {item_name}"),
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

    pub fn use_item(&mut self, i: Id, item: Id) -> bool {
        let Some(relief) = self.consume_meal(i, item) else {
            return false;
        };
        let a = self.edit(i);
        a.hunger = (a.hunger - relief).max(0);
        true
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
