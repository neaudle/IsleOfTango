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
    /// The tool the work in this room is done with, lying in the room's own
    /// cabinet: content pairs the two, a tool naming the room it is a tool for
    /// and a cabinet the room it stands in. A tool wears out and the island
    /// makes no new ones, so there is one of each, and the work waits on it.
    pub(super) fn room_tool(&self, i: Id, room: Id) -> Option<(Id, Id)> {
        (0..self.s.data.containers.len()).find_map(|container| {
            self.s
                .data
                .items
                .iter()
                .enumerate()
                .find_map(|(item, tool)| {
                    (tool.category == "tool"
                        && tool.work_room == Some(room)
                        && self.s.data.containers[container].category == "storage"
                        && self.s.data.containers[container].room == Some(room)
                        && self.s.container_inventory[container][item] > 0
                        && self.s.container_uses[container][item] > 0
                        && self.get(i).inventory[item] == 0)
                        .then_some((item, container))
                })
        })
    }
    /// The work takes its tool with it.
    pub(super) fn take_up_the_tool(&mut self, i: Id, room: Id) {
        if let Some((item, container)) = self.room_tool(i, room) {
            self.take_item_from_container(i, item, container);
        }
    }
    /// and leaves it behind when the work is done: the tool is the room's, not
    /// the resident's, and the next pair of hands at that work needs it.
    pub(super) fn leave_the_tool(&mut self, i: Id, room: Id) {
        let tools: Vec<Id> = self
            .s
            .data
            .items
            .iter()
            .enumerate()
            .filter(|(_, tool)| tool.category == "tool" && tool.work_room == Some(room))
            .filter(|&(item, _)| self.get(i).inventory[item] > 0 && self.get(i).item_uses[item] > 0)
            .map(|(item, _)| item)
            .collect();
        for item in tools {
            let cabinet = (0..self.s.data.containers.len()).find(|&container| {
                self.s.data.containers[container].category == "storage"
                    && self.s.data.containers[container].room == Some(room)
            });
            if let Some(cabinet) = cabinet {
                self.place_item(i, item, cabinet);
            }
        }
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
    /// One resident passing a tool to another who stands where the work is.
    /// The tool is the giver's own, it has work left in it, and it is a tool
    /// for the work the receiver is written into, who has none: a tool that
    /// lies in a bag where nobody works is a tool that does nothing, and the
    /// island makes no new ones. The wear travels with the tool, because it is
    /// the same tool and not a new one.
    pub(super) fn hand_over(&mut self, from: Id, to: Id) -> Option<Id> {
        let (room, job) = (self.get(to).room, self.s.data.people[to].job);
        if self.get(from).room != room || !self.s.data.can_enter(to, room) {
            return None;
        }
        let (item, quantity) =
            self.s
                .data
                .items
                .iter()
                .enumerate()
                .find_map(|(item, item_data)| {
                    (item_data.category == "tool"
                        && item_data.work_room == Some(job)
                        && self.get(from).inventory[item] > 0
                        && self.get(from).item_uses[item] > 0
                        && self.get(to).inventory[item] < item_data.stack
                        && self
                            .s
                            .data
                            .items
                            .iter()
                            .enumerate()
                            .all(|(other, other_data)| {
                                !(other_data.category == "tool"
                                    && other_data.work_room == Some(job)
                                    && self.get(to).inventory[other] > 0
                                    && self.get(to).item_uses[other] > 0)
                            }))
                    .then_some((item, self.get(to).inventory[item]))
                })?;
        let name = self.s.data.items[item].name.clone();
        let giver = self.s.data.people[from].name.clone();
        let uses = self.get(from).item_uses[item];
        let mut from_agent = self.edit(from);
        from_agent.inventory[item] -= 1;
        from_agent.item_uses[item] = 0;
        let mut to_agent = self.edit(to);
        to_agent.inventory[item] += 1;
        to_agent.item_uses[item] = uses;
        self.s.stats.item_taken += 1;
        self.log(
            to,
            "items",
            "handover",
            Some(from),
            format!("{giver}: handed over {name}"),
            vec![],
        );
        self.s.events.back_mut().unwrap().payload = Payload::Item {
            item,
            container: None,
            quantity: quantity + 1,
            used: false,
        };
        Some(item)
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
    }

    fn total_uses(sim: &Sim, item: Id) -> usize {
        sim.s
            .data
            .people
            .iter()
            .map(|p| sim.get(p.id).item_uses[item])
            .sum::<usize>()
            + sim
                .s
                .container_uses
                .iter()
                .map(|stock| stock[item])
                .sum::<usize>()
    }

    #[test]
    fn monthly_tool_transfers_and_wear_reconcile() {
        for seed in [42, 5, 777] {
            let mut sim = Sim::new(seed, VILLAGE);
            let tools: Vec<_> = sim
                .s
                .data
                .items
                .iter()
                .enumerate()
                .filter(|(_, t)| t.category == "tool" && t.work_room.is_some())
                .map(|(id, _)| id)
                .collect();
            let mut budget: Vec<_> = (0..sim.s.data.items.len())
                .map(|i| total_uses(&sim, i))
                .collect();
            let (mut takes, mut returns, mut hands, mut assisted) = (0, 0, 0, 0);
            // Inspect each batch before the bounded event ring evicts any of it.
            while sim.s.clock.now < 30 * 1440 {
                let last = sim.s.stats.events;
                let next = sim.s.clock.queue.first().unwrap().0;
                sim.advance(next.min(30 * 1440));
                for e in sim.s.events.iter().rev().take_while(|e| e.id > last) {
                    match e.payload {
                        Payload::Craft { item, .. } => budget[item] += sim.s.data.items[item].uses,
                        Payload::Harvest { tool: Some(_), .. } => assisted += 1,
                        Payload::Item { item, .. } if tools.contains(&item) => {
                            let a = sim.get(e.actor);
                            match e.kind.as_str() {
                                "take" | "place" => {
                                    assert_eq!(a.room, e.room);
                                    assert_eq!(Some(e.room), sim.s.data.items[item].work_room);
                                    if e.kind == "take" {
                                        takes += 1
                                    } else {
                                        returns += 1
                                    }
                                }
                                "handover" => {
                                    let giver = sim.get(e.peer.unwrap());
                                    assert_eq!((a.room, giver.room), (e.room, e.room));
                                    assert_eq!(
                                        Some(sim.s.data.people[e.actor].job),
                                        sim.s.data.items[item].work_room
                                    );
                                    assert!(a.inventory[item] > 0 && a.item_uses[item] > 0);
                                    assert_eq!(giver.inventory[item], 0);
                                    hands += 1;
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
            }
            assert!(takes > 0 && returns > 0 && assisted > 0);
            assert_eq!(hands, sim.s.stats.help_items);
            if seed == 42 {
                assert!(hands > 0);
            }
            for &item in &tools {
                assert!(total_uses(&sim, item) <= budget[item]);
            }
            assert!(
                tools
                    .iter()
                    .any(|&item| total_uses(&sim, item) < budget[item])
            );
            sim.check();
        }
    }
}
