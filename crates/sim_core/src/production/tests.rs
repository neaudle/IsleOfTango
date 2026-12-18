use super::*;
use crate::tests::relocate;
fn clear_stored_tools(sim: &mut Sim) {
    for container in 0..sim.s.data.containers.len() {
        if sim.s.data.containers[container].category != "storage" {
            continue;
        }
        for item in 0..sim.s.data.items.len() {
            if sim.s.data.items[item].category == "tool" {
                sim.s.container_inventory[container][item] = ItemStack::default();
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
            sim.edit(0).inventory[item].count = 0;
            sim.edit(0).inventory[item].uses = 0;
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
    assert_eq!(sim.s.resources[water].gathered, 20);
    assert_eq!(sim.s.resources[water].stored, 0);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Harvest {
            destination: Some(destination),
            ..
        } if *destination == water_room
    ));
    assert!(sim.s.events.back().unwrap().detail.contains("bay-market"));

    sim.s.resources[water].gathered = 0;
    sim.s.resources[water].stored = sim.s.data.resources[water].storage_capacity.unwrap() - 5;
    sim.harvest(0, water_work);
    assert_eq!(
        sim.s.resources[water].stored + sim.s.resources[water].gathered,
        sim.s.data.resources[water].storage_capacity.unwrap()
    );
    let full_store = sim.s.resources[water].stored;
    let remaining_source = sim.s.resources[water].source;
    let event_count = sim.s.events.len();
    sim.harvest(0, water_work);
    assert_eq!(sim.s.resources[water].stored, full_store);
    assert_eq!(sim.s.resources[water].gathered, 5);
    assert_eq!(sim.s.resources[water].source, remaining_source);
    assert_eq!(sim.s.events.len(), event_count);
    let (state, agents) = sim.snapshot();
    let restored = Sim::restore(state, agents).unwrap();
    assert_eq!(restored.s.resources[water].stored, full_store);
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
    sim.s
        .data
        .recipes
        .retain(|recipe| recipe.output_item == net);
    let worker = sim
        .s
        .data
        .people
        .iter()
        .find(|person| person.job == work && sim.may_make(person.id, &sim.s.data.recipes[0]))
        .unwrap()
        .id;
    assert_eq!(sim.get(worker).inventory[net].count, 0);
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
        sim.s.resources[input.resource_id].stored = input
            .kg
            .saturating_add(sim.s.data.resources[input.resource_id].daily_use);
    }
    assert!(sim.craft_at(worker, work));
    let tool_uses = sim.s.data.items[net].uses;
    let bonus = sim.s.data.items[net].harvest_bonus;
    let base = sim.s.data.resources[fish].take;
    sim.s.container_inventory[cabinet][net].uses = 1;
    if let Some(field_kit) = sim
        .s
        .data
        .items
        .iter()
        .position(|item| item.key == "field-kit")
    {
        sim.edit(worker).inventory[field_kit].count = 0;
        sim.edit(worker).inventory[field_kit].uses = 0;
    }

    let service = sim.s.data.resources[fish].service.unwrap();
    let before = sim.s.stock[service];
    sim.harvest(worker, work);
    assert_eq!(sim.s.stock[service], before + base + bonus);
    assert_eq!(sim.container_item_count(cabinet, net), Some(0));
    assert_eq!(sim.s.container_inventory[cabinet][net].uses, 0);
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
    assert_eq!(restored.s.container_inventory[cabinet][net].uses, 0);
    let before = sim.s.stock[service];
    sim.harvest(worker, work);
    assert_eq!(sim.s.stock[service], before + base);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Harvest { tool: None, .. }
    ));
    assert_eq!(sim.s.data.items[net].uses, tool_uses);

    for input in &recipe.inputs {
        sim.s.resources[input.resource_id].stored = input
            .kg
            .saturating_add(sim.s.data.resources[input.resource_id].daily_use);
    }
    assert!(sim.craft_at(worker, work));
    assert_eq!(sim.container_item_count(cabinet, net), Some(1));
    assert_eq!(sim.s.container_inventory[cabinet][net].uses, tool_uses);
    let before = sim.s.stock[service];
    sim.harvest(worker, work);
    assert_eq!(sim.s.stock[service], before + base + bonus);
    assert_eq!(sim.s.container_inventory[cabinet][net].uses, tool_uses - 1);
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
            assert!(sim.s.resources[resource].gathered > 0);
        }
        assert!(sim.s.stats.harvested[resource] > 0);
    }
    let (state, agents) = sim.snapshot();
    let restored = Sim::restore(state, agents).unwrap();
    assert_eq!(restored.s.resources, sim.s.resources);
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
        sim.s.resources[input.resource_id].stored = input
            .kg
            .saturating_add(resource.daily_use)
            .saturating_add(5);
    }

    let inputs_before = sim.s.resources.clone();
    let input = &recipe.inputs[0];
    sim.s.resources[input.resource_id].stored = input
        .kg
        .saturating_add(sim.s.data.resources[input.resource_id].daily_use)
        .saturating_sub(1);
    let insufficient = sim.s.resources.clone();
    assert!(!sim.recipe_ready(&recipe));
    assert!(!sim.craft_at(worker, workplace));
    assert_eq!(sim.s.resources, insufficient);
    sim.s.resources = inputs_before.clone();

    sim.s.data.containers[container].capacity = 0;
    assert!(!sim.recipe_ready(&recipe));
    assert!(!sim.craft_at(worker, workplace));
    assert_eq!(sim.s.resources, inputs_before);
    sim.s.data.containers[container].capacity = 12;

    relocate(&mut sim, worker, workplace);
    sim.run_plan(
        worker,
        Plan {
            packed: None,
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
            sim.s.resources[input.resource_id].stored,
            inputs_before[input.resource_id].stored - input.kg
        );
    }
    assert_eq!(
        sim.s.container_inventory[container][item].uses,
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

    let inventory_after_crafting = sim.s.resources.clone();
    assert!(!sim.craft_at(worker, workplace));
    assert_eq!(sim.s.resources, inventory_after_crafting);
    assert_eq!(sim.s.stats.crafted, 1);

    let fish = sim
        .s
        .data
        .resources
        .iter()
        .position(|resource| resource.work == workplace)
        .unwrap();
    sim.s.container_inventory[container][item].uses = 1;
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
    assert_eq!(sim.s.container_inventory[container][item].count, 0);
    assert_eq!(sim.s.container_inventory[container][item].uses, 0);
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
        restored.s.container_inventory[container][item].uses,
        sim.s.container_inventory[container][item].uses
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
    sim.s.resources[water].stored = 100;
    sim.s.resources[water].source = 0;
    sim.s.data.resources[water].renew = 0;
    sim.s.data.resources[water].daily_use = 20;
    sim.s.clock.now = 1439;
    sim.s.clock.queue.clear();
    sim.advance(4319);
    assert_eq!(sim.s.resources[water].stored, 60);
}

#[test]
fn resource_state_is_separate_from_content_and_validated() {
    let mut sim = Sim::new(42, VILLAGE);
    let initial = sim.s.data.resources[0].initial_kg;
    sim.advance(1440);
    assert_eq!(sim.s.data.resources[0].initial_kg, initial);
    let (mut state, agents) = sim.snapshot();
    state.resources[0].source = state.data.resources[0].limit + 1;
    assert!(Sim::restore(state.clone(), agents.clone()).is_err());
    state.resources.clear();
    assert!(Sim::restore(state, agents).is_err());
}

#[test]
fn harvest_due_matches_complete_work() {
    // The planner's read-only "this shift is a harvest" must agree with what a
    // shift at the bench actually does, for every resource and in the states
    // that switch the shift to something else.
    let mut sim = Sim::new(42, VILLAGE);
    let mut agreed = [0; 2];
    for j in 0..sim.s.data.resources.len() {
        let work = sim.s.data.resources[j].work;
        // Compare a field resource as the bench would have cut it.
        let field = sim.s.data.resources[j].field_room.take();
        let worker = (0..VILLAGE)
            .find(|&i| sim.s.data.people[i].job == work)
            .unwrap_or(0);
        for case in 0..5 {
            let saved = (
                sim.s.resources.clone(),
                sim.s.container_inventory.clone(),
                sim.s.surfaces.clone(),
                sim.s.stock.clone(),
                sim.get(worker).inventory.clone(),
            );
            let r = sim.s.data.resources[j].clone();
            match case {
                1 => sim.s.resources[j].gathered = r.take * HAUL_AT,
                2 => sim.s.resources[j].source = 0,
                3 => {
                    if let Some(c) = r.storage_capacity {
                        sim.s.resources[j].stored = c
                    }
                }
                4 => {
                    sim.s.resources[j].stored = 40;
                    for s in &mut sim.s.surfaces {
                        s.wear = 80
                    }
                }
                _ => {}
            }
            let due = sim.harvest_due(worker, work) == Some(j);
            let before = sim.s.stats.harvested[j];
            sim.complete_work(worker, work);
            let harvested = sim.s.stats.harvested[j] > before;
            assert_eq!(due, harvested, "{} case {case}", r.key);
            agreed[usize::from(due)] += 1;
            sim.s.resources = saved.0;
            sim.s.container_inventory = saved.1;
            sim.s.surfaces = saved.2;
            sim.s.stock = saved.3;
            sim.edit(worker).inventory = saved.4;
        }
        sim.s.data.resources[j].field_room = field;
    }
    // Both answers occur, so the comparison means something.
    assert!(agreed[0] > 0 && agreed[1] > 0, "{agreed:?}");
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
    sim.s.resources[j].gathered = 1;
    assert!(!sim.haul(worker, work));
    // By hand a trip is HAND_KG; the shift allows as many trips as the walk lets it.
    sim.s.resources[j].gathered = 5000;
    sim.s.resources[j].stored = 0;
    for container in 0..sim.s.data.containers.len() {
        for item in 0..sim.s.data.items.len() {
            if sim.s.data.items[item].carry_kg > 0 {
                sim.s.container_inventory[container][item] = ItemStack::default();
            }
        }
    }
    assert!(sim.haul(worker, work));
    let by_hand = sim.s.resources[j].stored;
    assert!(by_hand >= HAND_KG && by_hand % HAND_KG == 0);
    assert_eq!(sim.s.resources[j].gathered + by_hand, 5000);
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
    sim.s.container_inventory[cabinet][cart].count = 1;
    sim.s.container_inventory[cabinet][cart].uses = 5;
    sim.s.resources[j].stored = 0;
    assert!(sim.haul(worker, work));
    assert!(sim.s.resources[j].stored > by_hand);
    assert_eq!(sim.s.container_inventory[cabinet][cart].uses, 4);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Haul { vehicle: Some(v), .. } if *v == cart
    ));
}
