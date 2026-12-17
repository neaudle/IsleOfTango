use super::*;

impl Content {
    /// Used for new inventories and saves that predate persisted tool wear.
    pub(super) fn initial_tool_uses(&self, stock: &[usize]) -> Vec<usize> {
        self.items
            .iter()
            .zip(stock)
            .map(|(item, &count)| {
                if count > 0 && item.category == "tool" {
                    item.uses
                } else {
                    0
                }
            })
            .collect()
    }
}

impl Sim {
    pub(super) fn carried_meal(&self, i: Id) -> Option<Id> {
        self.get(i)
            .inventory
            .iter()
            .zip(&self.s.data.items)
            .position(|(&count, item)| count > 0 && item.category == "meal")
    }

    pub fn container_item_count(&self, container: Id, item: Id) -> Option<usize> {
        self.s
            .container_inventory
            .get(container)?
            .get(item)
            .copied()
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
            .filter(|(item, _)| self.s.data.items[*item].category != "tool")
            .map(|(_, count)| count)
            .sum()
    }
    pub fn take_item_from_container(&mut self, i: Id, item: Id, container: Id) -> bool {
        if item >= self.s.data.items.len() || container >= self.s.data.containers.len() {
            return false;
        }
        let container_data = match self.s.data.containers.get(container) {
            Some(container) => container,
            None => return false,
        };
        let accessible = match container_data.category.as_str() {
            "storage" => {
                container_data.room == Some(self.get(i).room)
                    && self.s.data.can_enter(i, self.get(i).room)
            }
            "backpack" | "bag" => container_data.owner == Some(i),
            _ => false,
        };
        let is_tool = self.s.data.items[item].category == "tool";
        if !accessible
            || (!is_tool && self.personal_item_count(i) >= self.carried_capacity(i))
            || self.get(i).inventory[item] >= self.s.data.items[item].stack
            || self.s.container_inventory[container][item] == 0
        {
            return false;
        }
        let uses = if is_tool {
            self.s.container_uses[container][item]
        } else {
            0
        };
        self.s.container_inventory[container][item] -= 1;
        self.edit(i).inventory[item] += 1;
        if is_tool {
            self.s.container_uses[container][item] = 0;
            self.edit(i).item_uses[item] = uses;
        }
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
            vec![],
        );
        self.s.events.back_mut().unwrap().payload = Payload::Item {
            item,
            container: Some(container),
            quantity: 1,
            used: false,
        };
        true
    }
    pub fn place_item(&mut self, i: Id, item: Id, container: Id) -> bool {
        if item >= self.s.data.items.len() || container >= self.s.data.containers.len() {
            return false;
        }
        let container_data = match self.s.data.containers.get(container) {
            Some(container) => container,
            None => return false,
        };
        let stored = match container_data.category.as_str() {
            "storage" => container_data.room == Some(self.get(i).room),
            "backpack" | "bag" => container_data.owner == Some(i),
            _ => false,
        };
        if !stored || self.get(i).inventory.get(item).copied().unwrap_or_default() == 0 {
            return false;
        }
        let container_capacity = container_data.capacity;
        let container_name = container_data.name.clone();
        let item_name = self.s.data.items[item].name.clone();
        let is_tool = self.s.data.items[item].category == "tool";
        let total: usize = self.s.container_inventory[container].iter().sum();
        if total >= container_capacity
            || (is_tool && self.s.container_inventory[container][item] > 0)
        {
            return false;
        }
        let uses = if is_tool {
            self.get(i).item_uses[item]
        } else {
            0
        };
        self.s.container_inventory[container][item] += 1;
        self.edit(i).inventory[item] -= 1;
        if is_tool {
            self.edit(i).item_uses[item] = 0;
            self.s.container_uses[container][item] = uses;
        }
        self.s.stats.item_taken += 1;
        self.log(
            i,
            "items",
            "place",
            None,
            format!("{container_name}: placed {item_name}"),
            vec![],
        );
        self.s.events.back_mut().unwrap().payload = Payload::Item {
            item,
            container: Some(container),
            quantity: 1,
            used: false,
        };
        true
    }
    pub fn use_item(&mut self, i: Id, item: Id) -> bool {
        if i >= self.ids.len() {
            return false;
        }
        let Some(definition) = self.s.data.items.get(item) else {
            return false;
        };
        if definition.category != "meal" || self.get(i).inventory[item] == 0 {
            return false;
        }
        let name = definition.name.clone();
        let hunger = definition.hunger;
        {
            let mut agent = self.edit(i);
            agent.inventory[item] -= 1;
            agent.hunger = agent.hunger.saturating_sub(hunger).max(0);
        }
        self.s.stats.item_used += 1;
        self.log(i, "items", "use", None, format!("consumed {name}"), vec![]);
        self.s.events.back_mut().unwrap().payload = Payload::Item {
            item,
            container: None,
            quantity: 1,
            used: true,
        };
        true
    }
}

#[test]
fn home_meal_after_equipment_is_consumed_once_across_restore() {
    let mut sim = Sim::new(42, VILLAGE);
    let item = |key| sim.s.data.items.iter().position(|x| x.key == key).unwrap();
    let cape = item("rain-cape");
    let stew = item("shellfish-stew");
    assert!(cape < stew);
    let relief = sim.s.data.items[stew].hunger;
    sim.edit(0).inventory[cape] = 1;
    sim.edit(0).inventory[stew] = 1;
    sim.edit(0).hunger = 300;
    let home = sim.s.data.people[0].home;
    sim.run_plan(
        0,
        Plan {
            act: Eat,
            to: home,
            peer: None,
            score: 1,
        },
    );
    assert_eq!(sim.get(0).act, Eat);
    let end = sim.get(0).end;
    let (state, agents) = sim.snapshot();
    let mut restored = Sim::restore(state, agents).unwrap();
    // Direct use while eating must not grant a second meal at completion.
    assert!(sim.use_item(0, stew));
    for run in [&mut sim, &mut restored] {
        run.advance(end);
        assert_eq!(run.get(0).inventory[cape], 1);
        assert_eq!(run.get(0).inventory[stew], 0);
        assert_eq!(run.get(0).hunger, 300 + end as i32 - relief);
        assert_eq!(run.s.stats.item_used, 1);
        run.check();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{relocate, room};
    #[test]
    fn authored_meals_and_carried_items_persist_and_restore() {
        let mut sim = Sim::new(42, VILLAGE);
        for key in [
            "groundfish-chowder",
            "kelp-bowl",
            "pantry-bread",
            "shellfish-stew",
            "berry-bake",
        ] {
            assert!(
                sim.s
                    .data
                    .items
                    .iter()
                    .any(|item| item.key == key && item.category == "meal"),
                "{key} must be an authored meal"
            );
        }
        assert!(sim.s.data.objects.iter().all(|object| {
            object.resolved_meals.len() >= 2
                && object
                    .resolved_meals
                    .iter()
                    .all(|&item| sim.s.data.items[item].category == "meal")
        }));
        let bread = sim
            .s
            .data
            .items
            .iter()
            .position(|item| item.key == "pantry-bread")
            .unwrap();
        let pantry = sim
            .s
            .data
            .containers
            .iter()
            .position(|container| container.key == "reach-pantry")
            .unwrap();
        let shop = room(&sim.s.data, "reach-co-op-shop");
        relocate(&mut sim, 0, shop);
        assert!(sim.take_item_from_container(0, bread, pantry));
        assert_eq!(sim.get(0).inventory[bread], 1);
        sim.edit(0).hunger = 300;
        assert!(sim.use_item(0, bread));
        assert_eq!(sim.get(0).inventory[bread], 0);
        assert_eq!(sim.get(0).hunger, 120);
        assert_eq!(sim.s.stats.item_taken, 1);
        assert_eq!(sim.s.stats.item_used, 1);

        let (state, mut agents) = sim.snapshot();
        let restored = Sim::restore(state, agents.clone()).unwrap();
        assert_eq!(restored.get(0).inventory, sim.get(0).inventory);
        agents[1].inventory.clear();
        agents[1].item_uses.clear();
        let (state, _) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(
            restored.get(1).inventory,
            vec![0; restored.s.data.items.len()]
        );
    }

    #[test]
    fn storage_and_personal_containers_take_place_use_and_restore() {
        let mut sim = Sim::new(42, VILLAGE);
        let pantry = sim
            .s
            .data
            .containers
            .iter()
            .position(|container| container.key == "reach-pantry")
            .unwrap();
        let backpack = sim
            .s
            .data
            .containers
            .iter()
            .position(|container| container.key == "eva-backpack")
            .unwrap();
        let bread = sim
            .s
            .data
            .items
            .iter()
            .position(|item| item.key == "pantry-bread")
            .unwrap();
        let shop = room(&sim.s.data, "reach-co-op-shop");
        relocate(&mut sim, 0, shop);

        assert_eq!(sim.container_item_count(pantry, bread), Some(6));
        assert_eq!(sim.carried_capacity(0), 6);
        assert!(sim.take_item_from_container(0, bread, pantry));
        assert_eq!(sim.container_item_count(pantry, bread), Some(5));
        assert_eq!(sim.get(0).inventory[bread], 1);
        assert!(sim.place_item(0, bread, backpack));
        assert_eq!(sim.get(0).inventory[bread], 0);
        assert_eq!(sim.container_item_count(backpack, bread), Some(1));
        assert!(sim.take_item_from_container(0, bread, backpack));
        assert_eq!(sim.container_item_count(backpack, bread), Some(0));
        assert_eq!(sim.get(0).inventory[bread], 1);

        let field_kit = sim
            .s
            .data
            .items
            .iter()
            .position(|item| item.key == "field-kit")
            .unwrap();
        sim.edit(0).inventory[field_kit] = 0;
        sim.edit(0).item_uses[field_kit] = 0;
        sim.edit(0).inventory[field_kit] = 1;
        sim.edit(0).item_uses[field_kit] = 17;
        assert!(sim.place_item(0, field_kit, backpack));
        assert_eq!(sim.s.container_uses[backpack][field_kit], 17);
        assert!(sim.take_item_from_container(0, field_kit, backpack));
        assert_eq!(sim.get(0).item_uses[field_kit], 17);

        sim.edit(0).hunger = 300;
        assert!(sim.use_item(0, bread));
        assert!(sim.get(0).hunger < 300);
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.container_item_count(pantry, bread), Some(5));
    }

    #[test]
    fn invalid_container_placement_is_rejected() {
        let sim = Sim::new(42, VILLAGE);
        let mut data = sim.s.data.clone();
        data.containers.push(Container {
            key: "invalid-bag".into(),
            name: "Invalid bag".into(),
            category: "bag".into(),
            capacity: 2,
            location: Some("reach-cafe".into()),
            owner: Some(0),
            room: None,
        });
        assert!(data.resolve().is_err());

        let mut data = Sim::new(42, VILLAGE).s.data;
        data.containers.push(Container {
            key: "invalid-storage".into(),
            name: "Invalid storage".into(),
            category: "storage".into(),
            capacity: 2,
            location: None,
            owner: None,
            room: None,
        });
        assert!(data.resolve().is_err());
    }
}
