use super::*;
use crate::tests::{relocate, room};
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
            resource: Some(resource),
            destination: Some(destination),
            ..
        } if *resource == fish && *destination == fish_room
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
    assert_eq!(
        sim.s.stock[service],
        before + base + sim.s.data.items[net].ability(ItemAbilityKind::Harvest, tool_uses)
    );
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
            errand: None,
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

/// The forge, its steel and the hands that work it. The tongs on the forge's
/// list need 5 kg of reclaimed steel and the day's use 2 kg more; the forge's
/// own store holds `stock` kg of it and `pile` kg lies at the market, which is
/// where the forge's own hauling leaves it. `open` says whether the market
/// admits the smith. The body's own needs are levelled so these scenarios
/// measure the material, not the appetite.
fn forge(stock: usize, pile: usize, open: bool) -> (Sim, Id, [Id; 3]) {
    let mut sim = Sim::new(42, VILLAGE);
    let (forge, market) = (
        room(&sim.s.data, "bay-forge"),
        room(&sim.s.data, "bay-market"),
    );
    let steel = resource(&sim, "reclaimed-steel");
    let driftwood = resource(&sim, "driftwood");
    let smith = sim
        .s
        .data
        .people
        .iter()
        .find(|p| p.job == forge)
        .unwrap()
        .id;
    sim.advance(540);
    // A forge with a shelf full of finished tools has no deferred job to ask
    // after, so the scenario's shelf starts empty.
    clear_stored_tools(&mut sim);
    sim.s.resources[steel].stored = stock;
    sim.s.resources[steel].gathered = pile;
    sim.s.resources[driftwood].stored = sim.s.data.resources[driftwood].daily_use + 2;
    sim.s.data.rooms[market].entry = Some(if open { Entry::Public } else { Entry::Staff });
    relocate(&mut sim, smith, forge);
    let body = sim.edit(smith);
    (body.hunger, body.fatigue, body.strain, body.cold, body.mood) = (0, 0, 0, 0, 0);
    (sim, smith, [forge, market, steel])
}

fn resource(sim: &Sim, key: &str) -> Id {
    sim.s
        .data
        .resources
        .iter()
        .position(|r| r.key == key)
        .unwrap()
}

/// The details the island logged for one resident under one kind of event,
/// after a scenario began.
fn logged(sim: &Sim, kind: &str, actor: Id, since: u64) -> Vec<String> {
    sim.state()
        .events
        .iter()
        .filter(|e| e.kind == kind && e.actor == actor && e.id > since)
        .map(|e| e.detail.clone())
        .collect()
}

/// Walk one resident along the island's own routes until they stand in `room`,
/// minute by minute through the kernel's own scheduler.
fn walk_to(sim: &mut Sim, i: Id, room: Id, minutes: u64) -> bool {
    let stop = sim.state().clock.now + minutes;
    while sim.get(i).room != room && sim.state().clock.now < stop {
        let next = sim.get(i).end.max(sim.state().clock.now + 1).min(stop);
        sim.advance(next);
    }
    sim.get(i).room == room
}

/// The forge's one deferred job for these scenarios: the tongs recipe, the
/// tool it makes, and the shelf the finished tool hangs on.
fn the_tongs(sim: &Sim) -> (Id, Id, Id) {
    let (id, recipe) = sim
        .s
        .data
        .recipes
        .iter()
        .enumerate()
        .find(|(_, recipe)| recipe.key == "tongs")
        .unwrap();
    (id, recipe.output_item, recipe.output_container)
}

/// The matched pair: the same forge, the same smith, the same steel lying at
/// the market. Only the forge's own store differs, and only the shortage sends
/// anybody walking.
#[test]
fn a_shortage_at_the_bench_is_asked_for_by_name_and_carried_back_by_hand() {
    let (mut sim, smith, [forge, market, steel]) = forge(0, 8, true);
    let (seen, brought) = (sim.state().stats.events, sim.state().stats.fetched);
    // The bench is short by exactly what the tongs and the day's use need, and
    // the steel that would cover it lies at the market.
    let asked = sim
        .material_request(smith)
        .expect("the forge asks for its steel");
    assert_eq!(
        (asked.resource, asked.kg, asked.from, asked.to),
        (steel, 7, market, forge),
        "the ask names the material, the amount, the source and the job"
    );
    let (plan, trace) = sim.choose(smith);
    assert_eq!((plan.act, plan.to), (Act::Fetch, market), "{trace}");
    sim.run_plan(smith, plan);
    assert_eq!(sim.get(smith).act, Travel);
    assert_eq!(
        sim.get(smith).carried.map(|load| load.kg),
        Some(7),
        "the ask is written down the moment they set out"
    );
    // The walk to the market, and the load lifted there.
    assert!(walk_to(&mut sim, smith, market, 600));
    assert_eq!(sim.s.resources[steel].gathered, 1, "the pile is finite");
    let lifted = logged(&sim, "fetch", smith, seen);
    assert!(
        lifted.iter().any(|d| d.contains("7 kg lifted")),
        "{lifted:?}"
    );
    // A load in hand survives a save and a restore.
    let (state, agents) = sim.snapshot();
    let mut sim = Sim::restore(state, agents).unwrap();
    assert_eq!(sim.get(smith).carried.map(|load| load.kg), Some(7));
    // The walk back, the delivery, and the job that could not be worked.
    assert!(walk_to(&mut sim, smith, forge, 600));
    assert_eq!(sim.get(smith).carried, None);
    assert_eq!(sim.s.resources[steel].stored, 7);
    assert_eq!(sim.state().stats.fetched - brought, 7);
    let delivered = logged(&sim, "deliver", smith, seen);
    assert!(
        delivered.iter().any(|d| d.contains("7 kg carried")),
        "{delivered:?}"
    );
    let (_, tongs, cabinet) = the_tongs(&sim);
    assert_eq!(sim.container_item_count(cabinet, tongs), Some(0));
    let crafted = sim.state().stats.crafted;
    // The job is worked by whoever next works the bench: the steel only opens
    // the door, it does not do the work.
    let mut made = vec![];
    for _ in 0..144 {
        sim.advance(sim.state().clock.now + 10);
        if sim.container_item_count(cabinet, tongs) == Some(1) {
            made = sim
                .state()
                .events
                .iter()
                .filter(|e| e.kind == "crafted" && e.detail.contains("tongs"))
                .map(|e| e.detail.clone())
                .collect();
            break;
        }
    }
    assert!(
        sim.state().stats.crafted > crafted,
        "the forge works something after the steel arrives"
    );
    assert_eq!(
        sim.container_item_count(cabinet, tongs),
        Some(1),
        "the tongs the steel was fetched for are made"
    );
    assert!(!made.is_empty(), "the deferred job is worked by the forge");
}

#[test]
fn a_stocked_store_keeps_the_smith_at_the_bench() {
    let (mut sim, smith, [_, _, _]) = forge(7, 8, true);
    let seen = sim.state().stats.events;
    assert!(
        sim.material_request(smith).is_none(),
        "the store already holds what the tongs need"
    );
    let (_, trace) = sim.choose(smith);
    assert!(!trace.contains("act: Fetch"), "{trace}");
    sim.advance(sim.state().clock.now + 1440);
    for kind in ["fetch", "deliver"] {
        let trips = logged(&sim, kind, smith, seen);
        assert!(
            trips.is_empty(),
            "a stocked store sends nobody walking: {trips:?}"
        );
    }
}

#[test]
fn a_stock_behind_a_locked_door_is_left_where_it_lies() {
    let (mut sim, smith, [_, _, steel]) = forge(0, 8, false);
    let seen = sim.state().stats.events;
    assert_eq!(sim.s.resources[steel].stored, 0, "the bench is short");
    assert!(
        sim.material_request(smith).is_none(),
        "the smith may not walk into the market"
    );
    let (_, trace) = sim.choose(smith);
    assert!(!trace.contains("act: Fetch"), "{trace}");
    sim.advance(sim.state().clock.now + 1440);
    for kind in ["fetch", "deliver"] {
        let trips = logged(&sim, kind, smith, seen);
        assert!(
            trips.is_empty(),
            "a stock the smith may not enter is left there: {trips:?}"
        );
    }
}

#[test]
fn a_source_that_came_empty_is_a_trip_spent() {
    let (mut sim, smith, [_, market, steel]) = forge(0, 8, true);
    let (seen, brought) = (sim.state().stats.events, sim.state().stats.fetched);
    let plan = sim.choose(smith).0;
    assert_eq!(plan.act, Act::Fetch);
    sim.run_plan(smith, plan);
    // The last of the pile is hauled away while the smith is walking.
    sim.s.resources[steel].gathered = 0;
    let stored = sim.s.resources[steel].stored;
    assert!(walk_to(&mut sim, smith, market, 600));
    assert_eq!(sim.get(smith).carried, None, "nothing was lifted");
    assert_eq!(sim.state().stats.fetched - brought, 0);
    assert_eq!(sim.s.resources[steel].stored, stored);
    let failed = logged(&sim, "failed", smith, seen);
    assert!(
        failed.iter().any(|d| d.contains("nothing lying at the")),
        "{failed:?}"
    );
}
