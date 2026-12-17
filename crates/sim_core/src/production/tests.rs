use super::*;
use crate::tests::relocate;
fn clear_stored_tools(sim: &mut Sim) {
    for container in 0..sim.s.data.containers.len() {
        if sim.s.data.containers[container].category != "storage" {
            continue;
        }
        for item in 0..sim.s.data.items.len() {
            if sim.s.data.items[item].category == "tool" {
                sim.s.container_inventory[container][item] = 0;
                sim.s.container_uses[container][item] = 0;
            }
        }
    }
}

#[test]
fn harvest_is_routed_to_service_or_material_inventory() {
    let mut sim = Sim::new(42, VILLAGE);
    clear_stored_tools(&mut sim);
    for item in 0..sim.s.data.items.len() {
        if sim.s.data.items[item].category == "tool" {
            sim.edit(0).inventory[item] = 0;
            sim.edit(0).item_uses[item] = 0;
        }
    }
    for container in 0..sim.s.data.containers.len() {
        for item in 0..sim.s.data.items.len() {
            if sim.s.data.items[item].category == "tool" {
                sim.s.container_inventory[container][item] = 0;
                sim.s.container_uses[container][item] = 0;
            }
        }
    }
    let fish = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.name == "groundfish")
        .unwrap();
    let fish_work = sim.s.data.resources[fish].work;
    let fish_service = sim.s.data.resources[fish].service.unwrap();
    let fish_room = sim.s.data.resources[fish].destination_room.unwrap();
    let before = sim.s.stock[fish_service];
    sim.harvest(0, fish_work);
    assert_eq!(
        sim.s.stock[fish_service],
        before + sim.s.data.resources[fish].take
    );
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Harvest {
            destination: Some(destination),
            ..
        } if *destination == fish_room
    ));
    assert!(sim.s.events.back().unwrap().detail.contains("reach-cafe"));

    let water = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.name == "spring water")
        .unwrap();
    let water_work = sim.s.data.resources[water].work;
    let water_room = sim.s.data.resources[water].destination_room.unwrap();
    sim.harvest(0, water_work);
    assert_eq!(sim.s.field[water], 20);
    assert_eq!(sim.s.inventory[water], 0);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Harvest {
            destination: Some(destination),
            ..
        } if *destination == water_room
    ));
    assert!(sim.s.events.back().unwrap().detail.contains("bay-market"));

    sim.s.field[water] = 0;
    sim.s.inventory[water] = sim.s.data.resources[water].storage_capacity.unwrap() - 5;
    sim.harvest(0, water_work);
    assert_eq!(
        sim.s.inventory[water] + sim.s.field[water],
        sim.s.data.resources[water].storage_capacity.unwrap()
    );
    let full_store = sim.s.inventory[water];
    let remaining_source = sim.s.data.resources[water].kg;
    let event_count = sim.s.events.len();
    sim.harvest(0, water_work);
    assert_eq!(sim.s.inventory[water], full_store);
    assert_eq!(sim.s.field[water], 5);
    assert_eq!(sim.s.data.resources[water].kg, remaining_source);
    assert_eq!(sim.s.events.len(), event_count);
    let (state, agents) = sim.snapshot();
    let restored = Sim::restore(state, agents).unwrap();
    assert_eq!(restored.s.inventory[water], full_store);
}

#[test]
fn workplace_tools_boost_harvest_wear_and_restore() {
    let mut sim = Sim::new(42, VILLAGE);
    clear_stored_tools(&mut sim);
    let fish = sim
        .s
        .data
        .resources
        .iter()
        .position(|resource| resource.name == "groundfish")
        .unwrap();
    let work = sim.s.data.resources[fish].work;
    let net = sim
        .s
        .data
        .items
        .iter()
        .position(|item| item.key == "groundfish-net")
        .unwrap();
    let cabinet = sim
        .s
        .data
        .recipes
        .iter()
        .find(|recipe| recipe.output_item == net)
        .unwrap()
        .output_container;
    sim.s.data.recipes.retain(|recipe| recipe.output_item == net);
    let worker = sim
        .s
        .data
        .people
        .iter()
        .find(|person| person.job == work && sim.may_make(person.id, &sim.s.data.recipes[0]))
        .unwrap()
        .id;
    assert_eq!(sim.get(worker).inventory[net], 0);
    assert_eq!(sim.container_item_count(cabinet, net), Some(0));
    let recipe = sim
        .s
        .data
        .recipes
        .iter()
        .find(|recipe| recipe.output_item == net)
        .unwrap()
        .clone();
    for input in &recipe.inputs {
        sim.s.inventory[input.resource_id] = input
            .kg
            .saturating_add(sim.s.data.resources[input.resource_id].daily_use);
    }
    assert!(sim.craft_at(worker, work));
    let tool_uses = sim.s.data.items[net].uses;
    let bonus = sim.s.data.items[net].harvest_bonus;
    let base = sim.s.data.resources[fish].take;
    sim.s.container_uses[cabinet][net] = 1;
    if let Some(field_kit) = sim
        .s
        .data
        .items
        .iter()
        .position(|item| item.key == "field-kit")
    {
        sim.edit(worker).inventory[field_kit] = 0;
        sim.edit(worker).item_uses[field_kit] = 0;
    }

    let service = sim.s.data.resources[fish].service.unwrap();
    let before = sim.s.stock[service];
    sim.harvest(worker, work);
    assert_eq!(sim.s.stock[service], before + base + bonus);
    assert_eq!(sim.container_item_count(cabinet, net), Some(0));
    assert_eq!(sim.s.container_uses[cabinet][net], 0);
    assert_eq!(sim.s.stats.item_used, 1);
    assert!(
        sim.s
            .events
            .back()
            .unwrap()
            .detail
            .contains("groundfish net")
    );
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Harvest {
            tool: Some(item),
            uses_remaining: Some(0),
            tool_container: Some(source),
            ..
        } if *item == net && *source == cabinet
    ));

    let (state, agents) = sim.snapshot();
    let restored = Sim::restore(state, agents).unwrap();
    assert_eq!(restored.container_item_count(cabinet, net), Some(0));
    assert_eq!(restored.s.container_uses[cabinet][net], 0);
    let before = sim.s.stock[service];
    sim.harvest(worker, work);
    assert_eq!(sim.s.stock[service], before + base);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Harvest { tool: None, .. }
    ));
    assert_eq!(sim.s.data.items[net].uses, tool_uses);

    for input in &recipe.inputs {
        sim.s.inventory[input.resource_id] = input
            .kg
            .saturating_add(sim.s.data.resources[input.resource_id].daily_use);
    }
    assert!(sim.craft_at(worker, work));
    assert_eq!(sim.container_item_count(cabinet, net), Some(1));
    assert_eq!(sim.s.container_uses[cabinet][net], tool_uses);
    let before = sim.s.stock[service];
    sim.harvest(worker, work);
    assert_eq!(sim.s.stock[service], before + base + bonus);
    assert_eq!(sim.s.container_uses[cabinet][net], tool_uses - 1);
    assert_eq!(sim.container_item_count(cabinet, net), Some(1));
}

#[test]
fn additional_resource_harvest_and_totals_persist() {
    let mut sim = Sim::new(42, VILLAGE);
    assert_eq!(sim.s.stats.harvested.len(), sim.s.data.resources.len());
    for (key, origin, edible) in [
        ("shellfish", ResourceOrigin::Natural, true),
        ("wild-berries", ResourceOrigin::Natural, true),
        ("radio-spares", ResourceOrigin::Manufactured, false),
        ("salvaged-cable", ResourceOrigin::Manufactured, false),
        ("reclaimed-steel", ResourceOrigin::Manufactured, false),
    ] {
        let resource = sim
            .s
            .data
            .resources
            .iter()
            .position(|resource| resource.key == key)
            .unwrap();
        let (work, service, resource_origin, resource_edible) = {
            let resource = &sim.s.data.resources[resource];
            (
                resource.work,
                resource.service,
                resource.origin,
                resource.edible,
            )
        };
        assert_eq!(resource_origin, origin);
        assert_eq!(resource_edible, edible);
        let stock_before = service.map(|service| sim.s.stock[service]);
        sim.harvest(0, work);
        if let Some(service) = service {
            assert!(sim.s.stock[service] > stock_before.unwrap());
        } else {
            assert!(sim.s.field[resource] > 0);
        }
        assert!(sim.s.stats.harvested[resource] > 0);
    }
    let (state, agents) = sim.snapshot();
    let restored = Sim::restore(state, agents).unwrap();
    assert_eq!(restored.s.inventory, sim.s.inventory);
    assert_eq!(restored.s.stats.harvested, sim.s.stats.harvested);
    assert_eq!(
        restored
            .s
            .data
            .resources
            .iter()
            .map(|resource| resource.origin)
            .collect::<Vec<_>>(),
        sim.s
            .data
            .resources
            .iter()
            .map(|resource| resource.origin)
            .collect::<Vec<_>>()
    );
}

#[test]
fn workplace_recipe_consumes_materials_and_stores_a_durable_tool() {
    let mut sim = Sim::new(42, VILLAGE);
    clear_stored_tools(&mut sim);
    let recipe_id = sim
        .s
        .data
        .recipes
        .iter()
        .position(|recipe| recipe.key == "groundfish-net")
        .unwrap();
    let recipe = sim.s.data.recipes[recipe_id].clone();
    // Other tools are made in the same room; isolate this recipe.
    sim.s.data.recipes = vec![recipe.clone()];
    let recipe_id = 0;
    let workplace = recipe.work_room;
    let worker = sim
        .s
        .data
        .people
        .iter()
        .find(|person| person.job == workplace && sim.may_make(person.id, &recipe))
        .unwrap()
        .id;
    let container = recipe.output_container;
    let item = recipe.output_item;
    assert_eq!(sim.container_item_count(container, item), Some(0));
    for input in &recipe.inputs {
        let resource = &sim.s.data.resources[input.resource_id];
        sim.s.inventory[input.resource_id] = input
            .kg
            .saturating_add(resource.daily_use)
            .saturating_add(5);
    }

    let inputs_before = sim.s.inventory.clone();
    let input = &recipe.inputs[0];
    sim.s.inventory[input.resource_id] = input
        .kg
        .saturating_add(sim.s.data.resources[input.resource_id].daily_use)
        .saturating_sub(1);
    let insufficient = sim.s.inventory.clone();
    assert!(!sim.recipe_ready(&recipe));
    assert!(!sim.craft_at(worker, workplace));
    assert_eq!(sim.s.inventory, insufficient);
    sim.s.inventory = inputs_before.clone();

    sim.s.data.containers[container].capacity = 0;
    assert!(!sim.recipe_ready(&recipe));
    assert!(!sim.craft_at(worker, workplace));
    assert_eq!(sim.s.inventory, inputs_before);
    sim.s.data.containers[container].capacity = 12;

    relocate(&mut sim, worker, workplace);
    sim.run_plan(
        worker,
        Plan {
            act: Work,
            to: workplace,
            peer: None,
            score: 1,
        },
    );
    let work_end = sim.get(worker).end;
    sim.advance(work_end);
    assert_eq!(sim.s.stats.crafted, 1);
    assert_eq!(sim.container_item_count(container, item), Some(1));
    for input in &recipe.inputs {
        assert_eq!(
            sim.s.inventory[input.resource_id],
            inputs_before[input.resource_id] - input.kg
        );
    }
    assert_eq!(
        sim.s.container_uses[container][item],
        sim.s.data.items[item].uses
    );
    assert!(matches!(
        &sim
            .s
            .events
            .iter()
            .find(|event| event.kind == "crafted")
            .unwrap()
            .payload,
        Payload::Craft {
            recipe: crafted_recipe,
            item: crafted_item,
            container: crafted_container,
            ..
        } if *crafted_recipe == recipe_id
            && *crafted_item == item
            && *crafted_container == container
    ));

    let inventory_after_crafting = sim.s.inventory.clone();
    assert!(!sim.craft_at(worker, workplace));
    assert_eq!(sim.s.inventory, inventory_after_crafting);
    assert_eq!(sim.s.stats.crafted, 1);

    let fish = sim
        .s
        .data
        .resources
        .iter()
        .position(|resource| resource.work == workplace)
        .unwrap();
    sim.s.container_uses[container][item] = 1;
    let service = sim.s.data.resources[fish].service.unwrap();
    let stock_before_harvest = sim.s.stock[service];
    let expected_harvest = sim.s.data.resources[fish]
        .take
        .saturating_add(sim.s.data.items[item].harvest_bonus);
    sim.harvest(worker, workplace);
    assert_eq!(
        sim.s.stock[service],
        stock_before_harvest + expected_harvest
    );
    assert_eq!(sim.s.container_inventory[container][item], 0);
    assert_eq!(sim.s.container_uses[container][item], 0);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Harvest {
            tool: Some(used_item),
            uses_remaining: Some(0),
            ..
        } if *used_item == item
    ));
    assert!(sim.recipe_ready(&recipe));
    assert!(sim.craft_at(worker, workplace));
    assert_eq!(sim.s.stats.crafted, 2);
    assert_eq!(sim.container_item_count(container, item), Some(1));

    let (state, agents) = sim.snapshot();
    let restored = Sim::restore(state, agents).unwrap();
    assert_eq!(restored.s.stats.crafted, 2);
    assert_eq!(restored.container_item_count(container, item), Some(1));
    assert_eq!(
        restored.s.container_uses[container][item],
        sim.s.container_uses[container][item]
    );
}

#[test]
fn nonedible_inventory_consumes_at_each_day_boundary() {
    let mut sim = Sim::new(42, VILLAGE);
    let water = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.name == "spring water")
        .unwrap();
    sim.s.inventory[water] = 100;
    sim.s.data.resources[water].kg = 0;
    sim.s.data.resources[water].renew = 0;
    sim.s.data.resources[water].daily_use = 20;
    sim.s.clock.now = 1439;
    sim.s.day = 0;
    sim.s.clock.queue.clear();
    sim.advance(4319);
    assert_eq!(sim.s.inventory[water], 60);
}

#[test]
fn legacy_state_without_material_inventory_restores_empty_stores() {
    let (state, agents) = Sim::new(42, VILLAGE).snapshot();
    let mut legacy: toml::Value = toml::from_str(&toml::to_string(&state).unwrap()).unwrap();
    legacy.as_table_mut().unwrap().remove("inventory");
    let state: State = legacy.try_into().unwrap();
    let restored = Sim::restore(state.clone(), agents.clone()).unwrap();
    assert_eq!(
        restored.s.inventory,
        vec![0; restored.s.data.resources.len()]
    );
    let mut malformed = state;
    malformed.inventory = vec![0];
    assert!(
        Sim::restore(malformed, agents)
            .err()
            .unwrap()
            .contains("incompatible state")
    );
}

#[test]
fn a_haul_moves_the_field_stock_and_a_vehicle_moves_more() {
    let mut sim = Sim::new(42, VILLAGE);
    let j = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.key == "basalt")
        .unwrap();
    let work = sim.s.data.resources[j].work;
    let worker = sim.s.data.people.iter().find(|p| p.job == work).unwrap().id;
    // Too little lying at the source to be worth a shift.
    sim.s.field[j] = 1;
    assert!(!sim.haul(worker, work));
    // By hand a trip is HAND_KG; the shift allows as many trips as the walk lets it.
    sim.s.field[j] = 5000;
    sim.s.inventory[j] = 0;
    for container in 0..sim.s.data.containers.len() {
        for item in 0..sim.s.data.items.len() {
            if sim.s.data.items[item].carry_kg > 0 {
                sim.s.container_inventory[container][item] = 0;
            }
        }
    }
    assert!(sim.haul(worker, work));
    let by_hand = sim.s.inventory[j];
    assert!(by_hand >= HAND_KG && by_hand % HAND_KG == 0);
    assert_eq!(sim.s.field[j] + by_hand, 5000);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Haul { vehicle: None, kg, .. } if *kg == by_hand
    ));
    assert_eq!(sim.s.stats.hauled, by_hand as u64);
    // A cart in the room's cabinet carries more and wears.
    let cart = sim
        .s
        .data
        .items
        .iter()
        .position(|i| i.key == "hand-cart")
        .unwrap();
    assert_eq!(sim.s.data.items[cart].work_room, Some(work));
    let cabinet = sim
        .s
        .data
        .containers
        .iter()
        .position(|c| c.category == "storage" && c.room == Some(work))
        .unwrap();
    sim.s.container_inventory[cabinet][cart] = 1;
    sim.s.container_uses[cabinet][cart] = 5;
    sim.s.inventory[j] = 0;
    assert!(sim.haul(worker, work));
    assert!(sim.s.inventory[j] > by_hand);
    assert_eq!(sim.s.container_uses[cabinet][cart], 4);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Haul { vehicle: Some(v), .. } if *v == cart
    ));
}
