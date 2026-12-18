use super::*;

/// One item kind in one holder. Tools are singletons and carry their own wear.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStack {
    pub count: usize,
    pub uses: usize,
}

impl ItemStack {
    pub(super) fn one(item: &Item) -> Self {
        Self {
            count: 1,
            uses: item.uses,
        }
    }
    fn move_one(&mut self, target: &mut Self) {
        if self.uses > 0 {
            assert_eq!(target.count, 0);
            *target = std::mem::take(self);
        } else {
            self.count -= 1;
            target.count += 1;
        }
    }
}

impl State {
    pub(super) fn validate_inventories(&self, agents: &[Agent]) -> Result<(), String> {
        let valid = |stock: &[ItemStack], carried: bool| {
            stock.len() == self.data.items.len()
                && stock.iter().zip(&self.data.items).all(|(slot, item)| {
                    if item.category == "tool" {
                        slot.count <= 1
                            && (slot.count == 1) == (slot.uses > 0)
                            && slot.uses <= item.uses
                    } else {
                        slot.uses == 0 && (!carried || slot.count <= item.stack)
                    }
                })
        };
        if self.container_inventory.len() != self.data.containers.len() {
            return Err("wrong container count".into());
        }
        for (id, stock) in self.container_inventory.iter().enumerate() {
            if !valid(stock, false)
                || stock.iter().map(|s| s.count).sum::<usize>() > self.data.containers[id].capacity
            {
                return Err(format!("invalid inventory in container {id}"));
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
    fn bags(&self, i: Id) -> impl Iterator<Item = Id> + '_ {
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
    pub(super) fn bag_with(&self, i: Id, item: Id) -> Option<Id> {
        self.bags(i)
            .find(|&k| self.s.container_inventory[k][item].count > 0)
    }
    pub(super) fn carried_meal(&self, i: Id) -> Option<Id> {
        self.get(i)
            .inventory
            .iter()
            .zip(&self.s.data.items)
            .position(|(slot, item)| slot.count > 0 && item.category == "meal")
            .or_else(|| {
                self.bags(i).find_map(|k| {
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
            .filter(|(item, _)| {
                !matches!(
                    self.s.data.items[*item].category.as_str(),
                    "tool" | "trinket"
                )
            })
            .map(|(_, slot)| slot.count)
            .chain(
                self.bags(i)
                    .flat_map(|k| self.s.container_inventory[k].iter().map(|s| s.count)),
            )
            .sum()
    }
    /// Storage in content order. A tool stays in exactly one holder during use.
    fn cabinets(&self, room: Id) -> impl Iterator<Item = Id> + '_ {
        self.s
            .data
            .containers
            .iter()
            .enumerate()
            .filter_map(move |(id, c)| {
                (c.category == "storage" && c.room == Some(room)).then_some(id)
            })
    }

    pub(super) fn best_tool(
        &self,
        i: Id,
        room: Id,
        kind: ItemAbilityKind,
    ) -> Option<(Id, Option<Id>)> {
        self.s
            .data
            .items
            .iter()
            .enumerate()
            .filter(|(_, t)| t.category == "tool" && t.work_room.is_none_or(|r| r == room))
            .flat_map(|(item, t)| {
                let held = self.get(i).inventory[item].uses;
                let mut candidates = Vec::new();
                if held > 0 {
                    candidates.push((None, held));
                }
                candidates.extend(self.cabinets(room).filter_map(|c| {
                    let uses = self.s.container_inventory[c][item].uses;
                    (uses > 0).then_some((Some(c), uses))
                }));
                candidates.into_iter().filter_map(move |(holder, uses)| {
                    let benefit = t.ability(kind, uses);
                    (benefit > 0).then_some(((item, holder), benefit))
                })
            })
            .max_by_key(|(_, benefit)| *benefit)
            .map(|(tool, _)| tool)
    }

    pub(super) fn tool_ability(
        &self,
        i: Id,
        item: Id,
        cabinet: Option<Id>,
        kind: ItemAbilityKind,
    ) -> usize {
        let uses = match cabinet {
            Some(c) => self.s.container_inventory[c][item].uses,
            None => self.get(i).inventory[item].uses,
        };
        self.s.data.items[item].ability(kind, uses)
    }

    pub(super) fn wear_tool(&mut self, i: Id, item: Id, cabinet: Option<Id>) -> usize {
        let slot = match cabinet {
            Some(c) => &mut self.s.container_inventory[c][item],
            None => &mut self.agents[i].inventory[item],
        };
        assert_eq!(slot.count, 1);
        slot.uses -= 1;
        if slot.uses == 0 {
            slot.count = 0;
        }
        self.s.stats.item_used += 1;
        slot.uses
    }

    pub(super) fn borrow_tool(&mut self, i: Id, room: Id) {
        let found = self.cabinets(room).find_map(|c| {
            self.s.data.items.iter().enumerate().find_map(|(item, t)| {
                (t.work_room == Some(room)
                    && self.s.container_inventory[c][item].uses > 0
                    && self.get(i).inventory[item].count == 0)
                    .then_some((item, c))
            })
        });
        if let Some((item, c)) = found {
            self.take_item_from_container(i, item, c);
        }
    }

    pub(super) fn return_tools(&mut self, i: Id, room: Id) {
        for item in 0..self.s.data.items.len() {
            if self.get(i).inventory[item].uses == 0
                || self.s.data.items[item].work_room != Some(room)
            {
                continue;
            }
            let available = self.cabinets(room).find(|&c| {
                self.s.container_inventory[c][item].count == 0
                    && self.s.container_inventory[c]
                        .iter()
                        .map(|slot| slot.count)
                        .sum::<usize>()
                        < self.s.data.containers[c].capacity
            });
            if let Some(c) = available {
                self.place_item(i, item, c);
            }
        }
    }

    pub fn take_item_from_container(&mut self, i: Id, item: Id, container: Id) -> bool {
        if i >= self.agents.len() || item >= self.s.data.items.len() {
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
            || (container_data.category == "storage"
                && !is_tool
                && self.personal_item_count(i) >= self.carried_capacity(i))
            || self.get(i).inventory[item].count >= self.s.data.items[item].stack
            || self.s.container_inventory[container][item].count == 0
        {
            return false;
        }
        self.s.container_inventory[container][item].move_one(&mut self.agents[i].inventory[item]);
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
        let container_data = match self.s.data.containers.get(container) {
            Some(container) => container,
            None => return false,
        };
        let stored = match container_data.category.as_str() {
            "storage" => container_data.room == Some(self.get(i).room),
            "backpack" | "bag" => container_data.owner == Some(i),
            _ => false,
        };
        if !stored || self.get(i).inventory[item].count == 0 || self.get(i).packed == Some(item) {
            return false;
        }
        let container_capacity = container_data.capacity;
        let container_name = container_data.name.clone();
        let item_name = self.s.data.items[item].name.clone();
        let is_tool = self.s.data.items[item].category == "tool";
        let total: usize = self.s.container_inventory[container]
            .iter()
            .map(|slot| slot.count)
            .sum();
        if total >= container_capacity
            || (is_tool && self.s.container_inventory[container][item].count > 0)
        {
            return false;
        }
        self.agents[i].inventory[item].move_one(&mut self.s.container_inventory[container][item]);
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
    /// One resident passing a tool to another who stands where the work is.
    /// Accepted help transfers remaining wear along with the tool.
    pub(super) fn hand_over(&mut self, from: Id, to: Id) -> Option<Id> {
        let (room, job) = (self.get(to).room, self.s.data.people[to].job);
        if self.get(from).room != room || !self.s.data.can_enter(to, room) {
            return None;
        }
        let held = |i: Id| {
            self.s.data.items.iter().enumerate().position(|(item, t)| {
                t.work_room == Some(job) && self.get(i).inventory[item].uses > 0
            })
        };
        if held(to).is_some() {
            return None;
        }
        let item = held(from)?;
        if self.get(to).inventory[item].count != 0 {
            return None;
        }
        let name = self.s.data.items[item].name.clone();
        let giver = self.s.data.people[from].name.clone();
        let tool = std::mem::take(&mut self.edit(from).inventory[item]);
        self.edit(to).inventory[item] = tool;
        self.s.stats.item_taken += 1;
        self.log(
            to,
            "items",
            "handover",
            Some(from),
            format!("{giver}: handed over {name}"),
            Payload::Item {
                item,
                container: None,
                quantity: 1,
                used: false,
            },
            vec![],
        );
        Some(item)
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
            format!("consumed {name}"),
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

#[test]
fn home_meal_after_equipment_is_consumed_once_across_restore() {
    let mut sim = Sim::new(42, VILLAGE);
    let item = |key| sim.s.data.items.iter().position(|x| x.key == key).unwrap();
    let cape = item("rain-cape");
    let stew = item("shellfish-stew");
    assert!(cape < stew);
    let relief = sim.s.data.items[stew].hunger;
    sim.edit(0).inventory[cape].count = 1;
    sim.edit(0).inventory[stew].count = 1;
    sim.edit(0).hunger = 300;
    let home = sim.s.data.people[0].home;
    sim.run_plan(
        0,
        Plan {
            packed: None,
            errand: None,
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
        assert_eq!(run.get(0).inventory[cape].count, 1);
        assert_eq!(run.get(0).inventory[stew].count, 0);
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
    fn damaged_component_changes_tool_ability_after_restore() {
        let mut sim = Sim::new(42, VILLAGE);
        let item = sim
            .s
            .data
            .items
            .iter()
            .position(|t| t.key == "groundfish-net")
            .unwrap();
        let cabinet = sim
            .s
            .container_inventory
            .iter()
            .position(|stock| stock[item].count == 1)
            .unwrap();
        assert_eq!(
            sim.s.data.items[item].ability(ItemAbilityKind::Harvest, 21),
            3
        );
        sim.s.container_inventory[cabinet][item].uses = 20;
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(
            restored.tool_ability(0, item, Some(cabinet), ItemAbilityKind::Harvest),
            1
        );
    }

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
        assert_eq!(sim.get(0).inventory[bread].count, 1);
        sim.edit(0).hunger = 300;
        assert!(sim.use_item(0, bread));
        assert_eq!(sim.get(0).inventory[bread].count, 0);
        assert_eq!(sim.get(0).hunger, 120);
        assert_eq!(sim.s.stats.item_taken, 1);
        assert_eq!(sim.s.stats.item_used, 1);

        let (state, mut agents) = sim.snapshot();
        let restored = Sim::restore(state, agents.clone()).unwrap();
        assert_eq!(restored.get(0).inventory, sim.get(0).inventory);
        agents[1].inventory.clear();
        let (state, _) = sim.snapshot();
        assert!(Sim::restore(state, agents).is_err());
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
        assert_eq!(sim.get(0).inventory[bread].count, 1);
        assert!(sim.place_item(0, bread, backpack));
        assert_eq!(sim.get(0).inventory[bread].count, 0);
        assert_eq!(sim.container_item_count(backpack, bread), Some(1));
        assert!(sim.take_item_from_container(0, bread, backpack));
        assert_eq!(sim.container_item_count(backpack, bread), Some(0));
        assert_eq!(sim.get(0).inventory[bread].count, 1);

        let field_kit = sim
            .s
            .data
            .items
            .iter()
            .position(|item| item.key == "field-kit")
            .unwrap();
        sim.edit(0).inventory[field_kit] = ItemStack { count: 1, uses: 17 };
        assert!(sim.place_item(0, field_kit, backpack));
        assert_eq!(sim.s.container_inventory[backpack][field_kit].uses, 17);
        assert!(sim.take_item_from_container(0, field_kit, backpack));
        assert_eq!(sim.get(0).inventory[field_kit].uses, 17);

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
            .map(|p| sim.get(p.id).inventory[item].uses)
            .sum::<usize>()
            + sim
                .s
                .container_inventory
                .iter()
                .map(|stock| stock[item].uses)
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
                                    assert!(
                                        a.inventory[item].count > 0 && a.inventory[item].uses > 0
                                    );
                                    assert_eq!(giver.inventory[item].count, 0);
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
