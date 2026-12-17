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

    /// The island's ledger of what happened keeps only its last hours, so a
    /// month is read a day at a time. These are the times a tool changed
    /// hands: taken up out of a cabinet, put back into one, or passed from one
    /// resident to another.
    fn tool_moves(
        seed: u64,
        days: u64,
    ) -> (
        Sim,
        Vec<Id>,
        Vec<(String, u64, Id, Id, Id, Option<Id>)>,
    ) {
        let mut sim = Sim::new(seed, VILLAGE);
        let tools: Vec<Id> = sim
            .s
            .data
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.category == "tool" && item.work_room.is_some())
            .map(|(item, _)| item)
            .collect();
        let mut moved = Vec::new();
        for day in 1..=days {
            sim.advance(day * 1440);
            for e in sim.s.events.iter().filter(|e| e.time / 1440 + 1 == day) {
                if !matches!(e.kind.as_str(), "take" | "place" | "handover") {
                    continue;
                }
                if let Payload::Item { item, .. } = &e.payload {
                    if tools.contains(item) {
                        moved.push((
                            e.kind.clone(),
                            e.time,
                            e.actor,
                            *item,
                            e.room,
                            e.peer,
                        ));
                    }
                }
            }
        }
        (sim, tools, moved)
    }

    /// The island's work is done with the island's tools: the work takes the
    /// tool out of the cabinet of the room it belongs to, and leaves it back
    /// in that cabinet when the resident walks away, because the tool is the
    /// room's and the next pair of hands at that work needs it.
    #[test]
    fn the_work_takes_its_tool_and_leaves_it_behind() {
        for seed in [42u64, 5, 777] {
            let (sim, tools, moved) = Self::tool_moves(seed, 30);
            assert!(
                moved.iter().any(|(kind, ..)| kind == "take"),
                "seed {seed}: a month of work and no tool was ever taken up"
            );
            assert!(
                moved.iter().any(|(kind, ..)| kind == "place"),
                "seed {seed}: a tool was taken up and never left behind"
            );
            for (kind, time, actor, item, room, _) in &moved {
                if kind == "handover" {
                    continue;
                }
                let mut replay = Sim::new(seed, VILLAGE);
                replay.advance(time + 1);
                assert_eq!(
                    replay.get(*actor).room,
                    *room,
                    "seed {seed}: a tool was {kind} at minute {time} by a resident standing elsewhere"
                );
                if kind == "take" {
                    assert_eq!(
                        Some(*room),
                        replay.s.data.items[*item].work_room,
                        "seed {seed}: a tool was taken up away from the work it is a tool for"
                    );
                }
                assert!(
                    tools.contains(item),
                    "seed {seed}: {kind} tracked a tool that is not one"
                );
            }
            sim.check();
        }
    }

    /// A tool is the only thing that makes the work faster, and it wears out
    /// as it is used. A shop that makes tools can make more of them, so the
    /// island's whole stock of a tool can grow; what it cannot do is spend a
    /// tool's last use twice, so no copy of a tool is ever worth more than the
    /// tool the content describes.
    #[test]
    fn a_tool_wears_out_in_the_hands_that_use_it() {
        let (sim, tools, _) = Self::tool_moves(42, 30);
        let whole = |sim: &Sim, item: Id| -> usize {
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
        };
        let made = |sim: &Sim, item: Id| -> usize {
            sim.s
                .events
                .iter()
                .filter(|e| e.kind == "craft")
                .filter(|e| matches!(&e.payload, Payload::Craft { item: made, .. } if *made == item))
                .count()
        };
        let fresh = Sim::new(42, VILLAGE);
        for &item in &tools {
            let name = sim.s.data.items[item].name.clone();
            let life = sim.s.data.items[item].uses;
            for p in sim.s.data.people.iter() {
                assert!(
                    sim.get(p.id).item_uses[item] <= life,
                    "{name} in the hands of {} was worth {} uses of {}",
                    sim.s.data.people[p.id].name,
                    sim.get(p.id).item_uses[item],
                    life
                );
            }
            assert!(
                sim.s.container_uses.iter().all(|stock| stock[item] <= life),
                "{name} in a cabinet was worth more uses than the tool can hold"
            );
            assert!(
                whole(&sim, item) <= whole(&fresh, item) + made(&sim, item) * life,
                "{name}: a month spent {} uses and the island made {} new tools of {}",
                life - whole(&sim, item).min(life),
                made(&sim, item),
                life
            );
        }
        sim.check();
    }
    // (handover test follows)
}
    /// A tool is the only thing that makes the work faster, it wears out as it
    /// is used, and the island only makes new ones where the work to make them
    /// is set up: what a month of work spends is gone until it does.
    #[test]
    fn a_tool_wears_out_in_the_hands_that_use_it() {
        let mut sim = Sim::new(42, VILLAGE);
        let tools: Vec<Id> = sim
            .s
            .data
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.category == "tool" && item.work_room.is_some())
            .map(|(item, _)| item)
            .collect();
        let whole = |sim: &Sim, item: Id| -> usize {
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
        };
        let before: Vec<usize> = tools.iter().map(|&item| whole(&sim, item)).collect();
        sim.advance(30 * 1440);
        for (index, &item) in tools.iter().enumerate() {
            let name = sim.s.data.items[item].name.clone();
            let life = sim.s.data.items[item].uses;
            assert!(
                whole(&sim, item) <= before[index],
                "{name} mended itself: {} uses at the start, {} after a month",
                before[index],
                whole(&sim, item)
            );
            assert!(
                sim.s
                    .data
                    .people
                    .iter()
                    .all(|p| sim.get(p.id).item_uses[item] <= life)
                    && sim
                        .s
                        .container_uses
                        .iter()
                        .all(|stock| stock[item] <= life),
                "{name} was used more often than it can be"
            );
        }
        assert!(
            tools
                .iter()
                .enumerate()
                .any(|(index, &item)| whole(&sim, item) < before[index]),
            "a month of work spent no tool at all"
        );
        sim.check();
    }
    /// The observable difference a help makes. When the work at a room is done
    /// with a tool, the harvest records the tool behind it; when the tool is
    /// not in the hands that are working, the same work is done with hands
    /// alone. A help that hands the tool over is what turns one into the
    /// other, and the island's own ledger is the witness.
    #[test]
    fn a_help_hands_the_tool_to_the_work_that_needs_it() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.advance(30 * 1440);
        let handed: Vec<_> = sim
            .s
            .events
            .iter()
            .filter(|e| e.kind == "handover")
            .map(|e| match &e.payload {
                Payload::Item { item, .. } => (e.time, e.actor, e.peer.unwrap(), e.room, *item),
                payload => panic!("a handover carried {payload:?}"),
            })
            .collect();
        assert!(
            !handed.is_empty(),
            "a month of the island and it never passed a tool by hand"
        );
        for (time, recipient, giver, room, item) in &handed {
            let mut replay = Sim::new(42, VILLAGE);
            replay.advance(time + 1);
            assert_eq!(
                (replay.get(*recipient).room, replay.get(*giver).room),
                (*room, *room),
                "the pair was not standing together at minute {time}"
            );
            assert_eq!(
                replay.s.data.items[*item].work_room,
                Some(replay.s.data.people[*recipient].job),
                "a tool was handed to a resident who does not work where it is a tool for"
            );
            assert!(
                replay.get(*recipient).inventory[*item] > 0
                    && replay.get(*recipient).item_uses[*item] > 0,
                "the tool did not reach the hands that needed it at minute {time}"
            );
            assert_eq!(
                replay.get(*giver).inventory[*item], 0,
                "the tool did not leave the hands that gave it at minute {time}"
            );
        }
        let counted = |with_tool: bool| {
            sim.s
                .events
                .iter()
                .filter_map(|e| match &e.payload {
                    Payload::Harvest { tool, .. } => Some(tool.is_some() == with_tool),
                    _ => None,
                })
                .filter(|&matched| matched)
                .count()
        };
        let (with_tool, by_hand) = (counted(true), counted(false));
        assert!(
            with_tool > 0,
            "a month of work drew on no tool at all: {by_hand} harvests by hand alone"
        );
        sim.check();
    }
}