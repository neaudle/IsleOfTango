use super::*;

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
    fn personal_item_count(&self, i: Id) -> usize {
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
