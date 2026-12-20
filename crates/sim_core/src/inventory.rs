use super::*;

/// The count of one kind of good in one place, such as meals on a shelf.
/// Keep a particular tool or boat in `objects.rs` instead. Don't count it here
/// too: it would take up space twice and could be moved as two separate things.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStack {
    pub count: usize,
}

impl ItemStack {
    pub(super) fn of(count: usize) -> Self {
        Self { count }
    }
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
            .filter(|(item, _)| self.s.data.items[*item].category != "trinket")
            .map(|(_, slot)| slot.count)
            .sum::<usize>()
            + self.bags(i).map(|k| self.container_load(k)).sum::<usize>()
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
            || self.s.container_inventory[container][item].count == 0
        {
            return false;
        }
        self.s.container_inventory[container][item].count -= 1;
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
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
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
    use crate::tests::{hang, relocate, room, stored_count, stored_uses, things_of};

    fn item(sim: &Sim, key: &str) -> Id {
        sim.s.data.items.iter().position(|t| t.key == key).unwrap()
    }
    fn container(sim: &Sim, key: &str) -> Id {
        sim.s
            .data
            .containers
            .iter()
            .position(|c| c.key == key)
            .unwrap()
    }

    #[test]
    fn a_worn_tool_loses_a_component_ability_and_the_wear_survives_restore() {
        let mut sim = Sim::new(42, VILLAGE);
        let net = item(&sim, "groundfish-net");
        let cabinet = container(&sim, "reach-fishery-cabinet");
        assert_eq!(
            sim.s.data.items[net].ability(ItemAbilityKind::Harvest, 21),
            3
        );
        let tool = hang(&mut sim, cabinet, net, 20);
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.thing(tool).unwrap().left, 20);
        assert_eq!(restored.tool_ability(tool, ItemAbilityKind::Harvest), 1);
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
        let bread = item(&sim, "pantry-bread");
        let pantry = container(&sim, "reach-pantry");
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
        let pantry = container(&sim, "reach-pantry");
        let backpack = container(&sim, "eva-backpack");
        let bread = item(&sim, "pantry-bread");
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

        // A tool is an object: it moves between hands and the bag with its wear.
        let field_kit = item(&sim, "field-kit");
        for t in things_of(&sim, field_kit) {
            sim.things.remove(t);
        }
        let kit = sim.spawn_object(field_kit, Owner::Person(0), Place::Carried(0));
        sim.things
            .set::<crate::things::Durability>(kit, |d| d.0 = 17);
        assert!(sim.put_thing(0, kit, backpack));
        assert_eq!(stored_uses(&sim, backpack, field_kit), 17);
        assert!(sim.take_thing(0, kit, backpack));
        assert_eq!(sim.thing(kit).unwrap().place, Place::Carried(0));
        assert_eq!(sim.thing(kit).unwrap().left, 17);

        sim.edit(0).hunger = 300;
        assert!(sim.use_item(0, bread));
        assert!(sim.get(0).hunger < 300);
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.container_item_count(pantry, bread), Some(5));
        assert_eq!(restored.thing(kit).unwrap().place, Place::Carried(0));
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

    /// Remaining uses of every tool of this item kind, wherever it is.
    fn total_uses(sim: &Sim, item: Id) -> i32 {
        things_of(sim, item)
            .into_iter()
            .map(|t| sim.thing(t).unwrap().left)
            .sum()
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
                .map(|i| total_uses(&sim, i) as usize)
                .collect();
            let (mut takes, mut returns, mut hands, mut assisted) = (0, 0, 0, 0);
            let mut workplace_takes = 0;
            // Inspect each batch before the bounded event ring evicts any of it.
            while sim.s.clock.now < 30 * 1440 {
                let last = sim.s.stats.events;
                let next = sim.s.clock.queue.first().unwrap().0;
                sim.advance(next.min(30 * 1440));
                for e in sim.s.events.iter().rev().take_while(|e| e.id > last) {
                    match &e.payload {
                        Payload::Craft { item, .. } if sim.s.data.items[*item].is_individual() => {
                            budget[*item] += sim.s.data.items[*item].uses
                        }
                        Payload::Harvest { tool: Some(_), .. } => assisted += 1,
                        Payload::Object {
                            item: Some(item),
                            from,
                            to,
                            act,
                            ..
                        } if tools.contains(item) => {
                            let a = sim.get(e.actor);
                            match (e.kind.as_str(), act) {
                                ("take", _) => {
                                    assert_eq!(a.room, e.room);
                                    match from {
                                        Place::Room(room) => assert_eq!(*room, e.room),
                                        Place::Stored(container) => {
                                            let source = &sim.s.data.containers[*container];
                                            if source.category == "storage" {
                                                assert_eq!(source.room, Some(e.room));
                                                workplace_takes += usize::from(
                                                    source.room
                                                        == sim.s.data.items[*item].work_room,
                                                );
                                            } else {
                                                assert!(matches!(
                                                    source.category.as_str(),
                                                    "bag" | "backpack"
                                                ));
                                                assert_eq!(source.owner, Some(e.actor));
                                            }
                                        }
                                        Place::Carried(_) => {
                                            panic!("take must have a physical source")
                                        }
                                    }
                                    assert_eq!(*to, Place::Carried(e.actor));
                                    takes += 1
                                }
                                ("place", _) => {
                                    assert_eq!(a.room, e.room);
                                    returns += 1
                                }
                                ("lend", _) | ("handover", _) => {
                                    let giver = sim.get(e.peer.unwrap());
                                    assert_eq!((a.room, giver.room), (e.room, e.room));
                                    hands += 1;
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
            }
            assert!(takes > 0 && workplace_takes > 0 && returns > 0 && assisted > 0);
            assert_eq!(hands as u64, sim.s.stats.help_items);
            if seed == 42 {
                assert!(hands > 0);
            }
            let mut spent = 0;
            for &item in &tools {
                let available =
                    budget[item] as i32 + sim.things.uses_restored.get(&item).copied().unwrap_or(0);
                let remaining = total_uses(&sim, item);
                assert!(remaining <= available, "unaccounted uses for item {item}");
                spent += available - remaining;
            }
            assert!(spent > 0);
            // Every tool is somewhere real and loans have their borrower.
            sim.check();
            let _ = (stored_count(&sim, 0, tools[0]),);
        }
    }
}
