use super::*;
use crate::tests::{
    hang, relocate, remove_tools, room, sail_to_fishing_ground, stored_count, stored_uses,
};
fn clear_stored_tools(sim: &mut Sim) {
    remove_tools(sim);
}

fn fish_offshore(sim: &mut Sim, crew: Id, resource: Id) -> Id {
    let (_, harbor) = sail_to_fishing_ground(sim, crew, resource);
    sim.harvest(crew, sim.s.data.resources[resource].work);
    harbor
}

fn dock_with_catch(sim: &mut Sim, crew: Id, harbor: Id) {
    relocate(sim, crew, harbor);
    sim.arrive_by_boat(crew, harbor, 1);
    sim.land_boat_catch(crew);
}

#[test]
fn harvest_is_routed_to_service_or_material_inventory() {
    let mut sim = Sim::new(42, VILLAGE);
    clear_stored_tools(&mut sim);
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
    assert_eq!(sim.s.stock[fish_service], before);
    let harbor = fish_offshore(&mut sim, 0, fish);
    assert_eq!(sim.s.stock[fish_service], before);
    let (state, agents) = sim.snapshot();
    let mut sim = Sim::restore(state, agents).unwrap();
    dock_with_catch(&mut sim, 0, harbor);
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
    assert_eq!(sim.s.events.back().unwrap().kind, "landed catch");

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
    assert_eq!(stored_count(&sim, cabinet, net), 0);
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
    hang(&mut sim, cabinet, net, 1);

    let service = sim.s.data.resources[fish].service.unwrap();
    let before = sim.s.stock[service];
    let harbor = fish_offshore(&mut sim, worker, fish);
    assert_eq!(sim.s.stock[service], before);
    assert_eq!(stored_count(&sim, cabinet, net), 0);
    assert_eq!(stored_uses(&sim, cabinet, net), 0);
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
    // The net's bonus rides home in the hold and counts only once landed.
    dock_with_catch(&mut sim, worker, harbor);
    assert_eq!(sim.s.stock[service], before + base + bonus);

    let (state, agents) = sim.snapshot();
    let restored = Sim::restore(state, agents).unwrap();
    assert_eq!(stored_count(&restored, cabinet, net), 0);
    assert_eq!(stored_uses(&restored, cabinet, net), 0);
    let before = sim.s.stock[service];
    let harbor = fish_offshore(&mut sim, worker, fish);
    assert_eq!(sim.s.stock[service], before);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Harvest { tool: None, .. }
    ));
    dock_with_catch(&mut sim, worker, harbor);
    assert_eq!(sim.s.stock[service], before + base);
    assert_eq!(sim.s.data.items[net].uses, tool_uses);

    for input in &recipe.inputs {
        sim.s.resources[input.resource_id].stored = input
            .kg
            .saturating_add(sim.s.data.resources[input.resource_id].daily_use);
    }
    assert!(sim.craft_at(worker, work));
    assert_eq!(stored_count(&sim, cabinet, net), 1);
    assert_eq!(stored_uses(&sim, cabinet, net), tool_uses as i32);
    let before = sim.s.stock[service];
    let harbor = fish_offshore(&mut sim, worker, fish);
    dock_with_catch(&mut sim, worker, harbor);
    assert_eq!(
        sim.s.stock[service],
        before + base + sim.s.data.items[net].ability(ItemAbilityKind::Harvest, tool_uses)
    );
    assert_eq!(stored_uses(&sim, cabinet, net), tool_uses as i32 - 1);
    assert_eq!(stored_count(&sim, cabinet, net), 1);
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
        if key == "shellfish" {
            let harbor = fish_offshore(&mut sim, 0, resource);
            dock_with_catch(&mut sim, 0, harbor);
        } else {
            sim.harvest(0, work);
        }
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
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Work,
            to: workplace,
            peer: None,
            score: 1,
        },
    );
    let work_end = sim.get(worker).end;
    sim.advance(work_end);
    assert_eq!(sim.s.stats.crafted, 1);
    assert_eq!(stored_count(&sim, container, item), 1);
    for input in &recipe.inputs {
        assert_eq!(
            sim.s.resources[input.resource_id].stored,
            inputs_before[input.resource_id].stored - input.kg
        );
    }
    assert_eq!(
        stored_uses(&sim, container, item),
        sim.s.data.items[item].uses as i32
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
    hang(&mut sim, container, item, 1);
    let service = sim.s.data.resources[fish].service.unwrap();
    let stock_before_harvest = sim.s.stock[service];
    let expected_harvest = sim.s.data.resources[fish]
        .take
        .saturating_add(sim.s.data.items[item].harvest_bonus);
    let harbor = fish_offshore(&mut sim, worker, fish);
    assert_eq!(sim.s.stock[service], stock_before_harvest);
    assert_eq!(stored_count(&sim, container, item), 0);
    assert_eq!(stored_uses(&sim, container, item), 0);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Harvest {
            tool: Some(used_item),
            uses_remaining: Some(0),
            ..
        } if *used_item == item
    ));
    dock_with_catch(&mut sim, worker, harbor);
    assert_eq!(
        sim.s.stock[service],
        stock_before_harvest + expected_harvest
    );
    assert!(sim.recipe_ready(&recipe));
    assert!(sim.craft_at(worker, workplace));
    assert_eq!(sim.s.stats.crafted, 2);
    assert_eq!(stored_count(&sim, container, item), 1);

    let (state, agents) = sim.snapshot();
    let restored = Sim::restore(state, agents).unwrap();
    assert_eq!(restored.s.stats.crafted, 2);
    assert_eq!(stored_count(&restored, container, item), 1);
    assert_eq!(
        stored_uses(&restored, container, item),
        stored_uses(&sim, container, item)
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
    remove_tools(&mut sim);
    // Without a cart, this pile is too small to justify a haul shift.
    sim.s.resources[j].gathered = 1;
    assert!(!sim.haul(worker, work));
    // By hand a trip is HAND_KG; the shift allows as many trips as the walk lets it.
    sim.s.resources[j].gathered = 5000;
    sim.s.resources[j].stored = 0;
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
    hang(&mut sim, cabinet, cart, 5);
    sim.s.resources[j].stored = 0;
    assert!(sim.haul(worker, work));
    assert!(sim.s.resources[j].stored > by_hand);
    assert_eq!(stored_uses(&sim, cabinet, cart), 4);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Haul { vehicle: Some(v), .. } if *v == cart
    ));

    // A small pile waits while the store still has basalt.
    sim.s.resources[j].gathered = 1;
    assert!(!sim.basalt_cart_ready(worker, work));
    assert!(!sim.haul(worker, work));
    assert_eq!(sim.s.resources[j].gathered, 1);

    // The same pile is worth collecting when the store runs dry.
    sim.s.resources[j].stored = 0;
    assert!(sim.basalt_cart_ready(worker, work));
    assert!(sim.haul(worker, work));
    assert_eq!(sim.s.resources[j].stored, 1);
    assert_eq!(sim.s.resources[j].gathered, 0);
    assert!(matches!(
        &sim.s.events.back().unwrap().payload,
        Payload::Haul { vehicle: Some(v), kg: 1, .. } if *v == cart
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
    // Keep the forge focused on the recipe whose material request is under test.
    // `clear_stored_tools` below empties every shelf on the island, not just
    // the forge's, so without this every bench that makes things from steel
    // or driftwood (the ferry yard's saw, the market's ladle, the infirmary's
    // lint basket and more) would want to restock at the same moment. Steel
    // and driftwood are one shared store, so whichever of those shifts ended
    // first after the smith's delivery took the 7 kg. The tongs then waited
    // past midnight, when the day's use left the store short again. Which
    // shift won depended on schedule details far from the forge, which is why
    // this scenario failed and passed as unrelated routines changed.
    let tongs_inputs: Vec<Id> = sim
        .s
        .data
        .recipes
        .iter()
        .find(|recipe| recipe.key == "tongs")
        .map(|recipe| recipe.inputs.iter().map(|i| i.resource_id).collect())
        .unwrap();
    sim.s.data.recipes.retain(|recipe| {
        recipe.key == "tongs"
            || (recipe.work_room != forge
                && !recipe
                    .inputs
                    .iter()
                    .any(|input| tongs_inputs.contains(&input.resource_id)))
    });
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
pub(crate) fn a_shortage_at_the_bench_is_asked_for_by_name_and_carried_back_by_hand() {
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
    let (plan, trace, _, _) = sim.choose(smith);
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
    // The pile is finite: whoever lifted from it, the smith's seven and any
    // colleague's, came out of the eight that lay there.
    let lifted_kg: usize = sim
        .state()
        .events
        .iter()
        .filter(|e| e.kind == "fetch" && e.id > seen)
        .filter_map(|e| {
            e.detail
                .split(" kg lifted")
                .next()?
                .rsplit(' ')
                .next()?
                .parse::<usize>()
                .ok()
        })
        .sum();
    assert!(lifted_kg >= 7);
    assert_eq!(
        sim.s.resources[steel].gathered,
        8 - lifted_kg,
        "the pile is finite"
    );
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
    assert_eq!(sim.s.resources[steel].stored, lifted_kg);
    assert_eq!(sim.state().stats.fetched - brought, lifted_kg as u64);
    let delivered = logged(&sim, "deliver", smith, seen);
    assert!(
        delivered.iter().any(|d| d.contains("7 kg carried")),
        "{delivered:?}"
    );
    let (recipe, tongs, cabinet) = the_tongs(&sim);
    assert_eq!(stored_count(&sim, cabinet, tongs), 0);
    let delivered_at = sim.state().clock.now;
    let after_delivery = sim.state().stats.events;
    // Give the next full workday a chance, without forcing a shift or adding stock.
    let deadline = (delivered_at / 1440 + 2) * 1440;
    let mut maker = None;
    while sim.state().clock.now < deadline && maker.is_none() {
        sim.advance((sim.state().clock.now + 10).min(deadline));
        maker = sim
            .state()
            .events
            .iter()
            .find(|e| {
                e.id > after_delivery
                    && e.room == forge
                    && matches!(&e.payload, Payload::Craft {recipe: id, item, container, inputs}
                        if *id == recipe && *item == tongs && *container == cabinet
                            && inputs.contains(&(steel, 5)))
            })
            .map(|e| e.actor);
    }
    let maker =
        maker.expect("the forge must finish the requested tongs by the end of the next workday");
    // The shift that makes the tongs ends with its worker taking the room's
    // tool from the cabinet (`borrow_tool`), so the new pair either still
    // hangs there or is already in the hands of whoever made it. Either way
    // it is the one pair on the island, and it belongs to the forge.
    let made: Vec<_> = crate::tests::things_of(&sim, tongs)
        .into_iter()
        .filter_map(|t| sim.thing(t))
        .collect();
    assert_eq!(made.len(), 1, "one pair of tongs was made");
    assert_eq!(made[0].owner, Owner::Workplace(forge));
    assert!(
        made[0].place == Place::Stored(cabinet) || made[0].place == Place::Carried(maker),
        "the new tongs hang in the forge cabinet or are in their maker's hands: {:?}",
        made[0].place
    );
}

#[test]
fn a_stocked_store_keeps_the_smith_at_the_bench() {
    let (mut sim, smith, [_, _, _]) = forge(7, 8, true);
    let seen = sim.state().stats.events;
    assert!(
        sim.material_request(smith).is_none(),
        "the store already holds what the tongs need"
    );
    let (_, trace, _, _) = sim.choose(smith);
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
    let (_, trace, _, _) = sim.choose(smith);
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

#[test]
fn food_counter_ledger() {
    let mut sim = Sim::new(42, VILLAGE);
    clear_stored_tools(&mut sim);
    let fish = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.key == "groundfish")
        .unwrap();
    let resource = &sim.s.data.resources[fish];
    let k = resource.service.unwrap();
    let cafe = resource.destination_room.unwrap();
    assert_eq!(sim.s.data.objects[k].key, "reach-main");
    sim.s.stock[k] = 0;
    let before = sim.s.resources[fish].source;
    let harbor = fish_offshore(&mut sim, 0, fish);
    dock_with_catch(&mut sim, 0, harbor);
    let landed = before - sim.s.resources[fish].source;
    assert!(landed > 1);
    assert_eq!(sim.s.stock[k], landed);
    let delivery = sim.s.events.back().unwrap().detail.clone();
    assert!(delivery.contains("groundfish") && delivery.contains(&sim.s.data.rooms[cafe].name));

    sim.refresh_supplies(1);
    assert_eq!(sim.s.stock[k], landed);
    let (state, agents) = sim.snapshot();
    let mut mixed = Sim::restore(state, agents).unwrap();
    let harbor = fish_offshore(&mut mixed, 0, fish);
    dock_with_catch(&mut mixed, 0, harbor);
    let fresh = mixed.s.stock[k] - landed;
    assert!(fresh > 0);
    mixed.take_serving(k);
    mixed.refresh_supplies(2);
    assert_eq!(mixed.s.stock[k], fresh);

    let meal = Plan {
        act: Eat,
        to: cafe,
        peer: None,
        score: 1,
        packed: None,
        errand: None,
        chore: None,
        visit: None,
        why: None,
    };
    relocate(&mut sim, 0, cafe);
    sim.run_plan(0, meal.clone());
    assert_eq!(sim.get(0).act, Eat);
    assert_eq!(sim.s.stock[k], landed - 1);
    sim.s.clock.now = sim.get(0).end;
    sim.finish(0);
    let ate = &sim
        .s
        .events
        .iter()
        .rev()
        .find(|e| e.kind == "ate")
        .unwrap()
        .detail;
    let spoiled = sim.s.reach_aged;
    assert_eq!(landed, 1 + spoiled);
    println!("{delivery} | {ate} | {spoiled} spoiled at second dawn");
    sim.refresh_supplies(2);
    assert_eq!(sim.s.stock[k], 0);
    relocate(&mut sim, 1, cafe);
    sim.run_plan(1, meal);
    assert_eq!(sim.get(1).act, Wait);
    assert_eq!(sim.seats[k], 0);
}

#[test]
fn lin_visits_the_bakery_only_when_staffed_and_stocked() {
    let mut sim = Sim::new(42, VILLAGE);
    let counter = sim
        .s
        .data
        .objects
        .iter()
        .position(|o| o.key == "bay-main")
        .unwrap();
    let bakery = sim.s.data.objects[counter].room;
    let market = sim
        .s
        .data
        .rooms
        .iter()
        .position(|r| r.key == "bay-market")
        .unwrap();
    let lin = sim.s.data.specialty_proprietor(market).unwrap();
    let mona = sim.s.data.specialty_proprietor(bakery).unwrap();
    let loaf = sim.s.data.item_id("berry-kelp-loaf").unwrap();
    sim.s.clock.now = 540;
    relocate(&mut sim, lin, market);
    relocate(&mut sim, mona, bakery);
    sim.edit(lin).inventory.fill(ItemStack::default());
    sim.edit(lin).hunger = 430;
    sim.edit(lin).fatigue = 0;
    sim.edit(mona).act = Work;
    sim.s.stock[counter] = 1;

    let stocked = sim.choose(lin).0;
    assert_eq!((stocked.act, stocked.to), (Eat, bakery));
    assert_eq!(sim.counter_dish(lin, counter), Some(loaf));

    sim.edit(mona).act = Rest;
    let shut = sim.choose(lin).0;
    assert_eq!((shut.act, shut.to), (Eat, market));
    assert_eq!(
        shut.why.unwrap().counter_fallback,
        Some(CounterFallback::Shut(counter))
    );

    sim.edit(mona).act = Work;
    sim.take_serving(counter);
    let sold_out = sim.choose(lin).0;
    assert_eq!((sold_out.act, sold_out.to), (Eat, market));
    assert_eq!(
        sold_out.why.unwrap().counter_fallback,
        Some(CounterFallback::SoldOut(counter))
    );
    sim.refresh_supplies(1);
    assert_eq!(sim.s.stock[counter], 0);

    let berries = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.key == "wild-berries")
        .unwrap();
    let meadow = sim.s.data.resources[berries].work;
    let picker = sim
        .s
        .data
        .people
        .iter()
        .position(|p| p.job == meadow)
        .unwrap();
    relocate(&mut sim, picker, meadow);
    let before = sim.s.resources[berries].source;
    sim.harvest(picker, meadow);
    let landed = before - sim.s.resources[berries].source;
    assert!(landed > 0);
    assert_eq!(sim.s.stock[counter], landed);
    assert_eq!(sim.choose(lin).0.to, bakery);
}

#[test]
fn bay_specialty_shops_ordinary_week() {
    let mut sim = Sim::new(42, VILLAGE);
    let lin = sim
        .s
        .data
        .people
        .iter()
        .position(|p| p.name == "Lin Oka")
        .unwrap();
    let mut bakery_visit = None;
    let mut market_sale = None;
    let mut forge_repair = None;
    for hour in 1..=7 * 24 {
        sim.advance(hour * 60);
        for event in &sim.s.events {
            if bakery_visit.is_none()
                && event.actor == lin
                && event.detail == "Ate berry and kelp loaf at Bakery"
            {
                bakery_visit = Some(event.time);
            }
            if market_sale.is_none()
                && event.kind == "bought"
                && sim.s.data.rooms[event.room].key == "bay-market"
            {
                market_sale = Some((
                    event.time,
                    sim.s.data.people[event.actor].name.as_str().to_owned(),
                ));
            }
            if forge_repair.is_none()
                && event.kind == "mended"
                && event.detail.contains("at the repair counter")
            {
                forge_repair = Some((
                    event.time,
                    sim.s.data.people[event.actor].name.as_str().to_owned(),
                ));
            }
        }
        if bakery_visit.is_some() && market_sale.is_some() && forge_repair.is_some() {
            break;
        }
    }
    eprintln!(
        "Lin's bakery meal: {bakery_visit:?}, market sale: {market_sale:?}, forge repair: {forge_repair:?}"
    );
    assert!(bakery_visit.is_some());
    assert!(market_sale.is_some());
    assert!(forge_repair.is_some());
}

#[test]
fn bay_pantry_rejects_a_batch_that_overshoots_its_stock_limit() {
    let mut sim = Sim::new(42, VILLAGE);
    let recipe = sim
        .s
        .data
        .recipes
        .iter()
        .find(|recipe| recipe.key == "tarred-twine-bay")
        .unwrap()
        .clone();
    let container = recipe.output_container;
    let item = recipe.output_item;
    for slot in &mut sim.s.container_inventory[container] {
        slot.count = 0;
    }
    assert!(sim.output_vacant(&recipe));

    // Even one leftover unit would take the next full batch over the limit.
    sim.s.container_inventory[container][item].count = 1;
    assert!(sim.container_room_for(container, Some(item)) >= recipe.count);
    assert!(!sim.output_vacant(&recipe));
}

#[test]
fn relay_yard_drum_is_in_hand_until_it_reaches_the_cooperative() {
    let mut sim = Sim::new(42, ISLAND);
    let resource = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.key == CABLE)
        .unwrap();
    let yard = sim.s.data.resources[resource].work;
    let loft = sim.s.data.resources[resource].destination_room.unwrap();
    let staff: Vec<_> = sim
        .s
        .data
        .people
        .iter()
        .filter(|p| p.job == yard)
        .map(|p| p.id)
        .collect();

    let mut lifted = None;
    while sim.s.clock.now < 6 * 1440 {
        let before = sim.s.resources[resource].clone();
        let now = sim.s.clock.now + 1;
        sim.advance(now);
        if let Some((i, load)) = lifted {
            if sim.get(i).carried.is_none() {
                let delivered = sim
                    .s
                    .events
                    .iter()
                    .rev()
                    .take_while(|e| e.time == now)
                    .any(|e| {
                        e.actor == i
                            && matches!(e.payload, Payload::Haul {
                        resource: r, kg, trips: 1, destination, vehicle: None,
                    } if r == resource && kg == load && destination == loft)
                    });
                if delivered {
                    assert_eq!(sim.get(i).room, loft);
                    assert!(sim.s.resources[resource].stored > before.stored);
                    eprintln!(
                        "seed 42: {} delivered at minute {now}",
                        sim.s.data.people[i].name
                    );
                    return;
                }
                lifted = None;
            }
        } else if let Some((i, load)) = staff.iter().find_map(|&i| {
            let load = sim.get(i).carried?;
            (load.recipe.is_none()
                && load.lifted == now
                && sim.get(i).act == Travel
                && sim.s.resources[resource].gathered < before.gathered
                && sim.s.resources[resource].stored <= before.stored)
                .then_some((i, load.kg))
        }) {
            assert_eq!(sim.get(i).room, yard);
            eprintln!(
                "seed 42: {} departed at minute {now}",
                sim.s.data.people[i].name
            );
            lifted = Some((i, load));
        }
    }
    panic!("no complete drum delivery in the first six days");
}

#[test]
fn switchback_fetches_driftbank_wood_for_the_fuel_shelf() {
    let mut sim = Sim::new(42, VILLAGE);
    let d = &sim.s.data;
    let source = room(d, "drift-sorting-shed");
    let fuel_shed = room(d, "switch-fuel-shed");
    let drift_landing = room(d, "drift-landing");
    let switch_yard = room(d, "switch-yard");
    let sela = d.people.iter().find(|p| p.name == "Sela Tarn").unwrap().id;
    let oren = d.people.iter().find(|p| p.name == "Oren Plank").unwrap().id;
    let wood = resource(&sim, "sorted-driftwood");
    let fuel = d.item_id("stove-wood").unwrap();
    let shelf = sim.shelf(fuel_shed).unwrap();
    let route = d.route_for(sela, fuel_shed, source).unwrap();
    for hub in [switch_yard, drift_landing] {
        assert!(route.contains(&hub));
        assert!(d.rooms[hub].trail.len() > 2, "expected a regional road");
    }
    assert_ne!(d.district(source), d.district(fuel_shed));
    assert!(sim.material_request(sela).is_none(), "empty pickup stack");

    let mut last = sim.s.stats.events;
    let mut harvested = false;
    let mut pickups = 0;
    let mut deliveries = 0;
    let mut batches = 0;
    let mut checked_empty_stack = false;
    for now in (5..=7 * 1440).step_by(5) {
        sim.advance(now);
        for event in sim.s.events.iter().filter(|event| event.id > last) {
            match event.payload {
                Payload::Harvest {
                    resource: Some(id), ..
                } if id == wood && event.actor == oren && event.room == source => {
                    harvested = true;
                }
                Payload::Fetch {
                    resource, from, to, ..
                } if resource == wood
                    && from == source
                    && to == fuel_shed
                    && event.actor == sela =>
                {
                    pickups += 1;
                }
                Payload::Deliver {
                    resource, from, to, ..
                } if resource == wood
                    && from == source
                    && to == fuel_shed
                    && event.actor == sela =>
                {
                    deliveries += 1;
                }
                Payload::Craft {
                    ref inputs,
                    item,
                    container,
                    ..
                } if event.actor == sela && item == fuel && container == shelf => {
                    assert_eq!(inputs, &[(wood, 2)]);
                    batches += 1;
                }
                _ => {}
            }
        }
        last = sim.s.stats.events;

        if !checked_empty_stack && sim.material_request(sela).is_some() {
            let gathered = std::mem::take(&mut sim.s.resources[wood].gathered);
            assert!(sim.material_request(sela).is_none());
            sim.s.resources[wood].gathered = gathered;
            checked_empty_stack = true;
        }
        if harvested && checked_empty_stack && deliveries >= 2 && batches >= 2 {
            break;
        }
    }
    assert!(harvested, "Oren never stocked the sorting shed");
    assert!(checked_empty_stack, "Sela never had a feasible request");
    assert!(
        pickups >= 2 && deliveries >= 2,
        "pickups {pickups}, deliveries {deliveries}"
    );
    assert!(
        batches >= 2,
        "only {batches} batches reached the fuel shelf"
    );
}

#[test]
fn forecast_diverts_surplus_landed_catch_into_existing_recipes() {
    for (resource_key, recipe_key) in [
        ("groundfish", "smoked-fish-reach"),
        ("kelp", "dried-kelp-bay"),
    ] {
        for forecast in [false, true] {
            let mut sim = Sim::new(42, VILLAGE);
            let gale = storms::spell_in(42, 0).unwrap();
            assert_eq!(gale.kind, storms::SpellKind::Gale);
            sim.s.clock.now = if forecast { gale.starts - 60 } else { 0 };
            let resource = sim
                .s
                .data
                .resources
                .iter()
                .position(|r| r.key == resource_key)
                .unwrap();
            let r = &sim.s.data.resources[resource];
            let crew = sim
                .s
                .data
                .people
                .iter()
                .find(|p| p.job == r.work)
                .unwrap()
                .id;
            let counter = r.service.unwrap();
            let take = r.take;
            let recipe = sim
                .s
                .data
                .recipes
                .iter()
                .find(|r| r.key == recipe_key)
                .unwrap();
            let shelf = recipe.output_container;
            let item = recipe.output_item;
            let batch = recipe.count;
            let diverted = if forecast { recipe.inputs[0].kg } else { 0 };
            sim.s.container_inventory[shelf][item].count = 0;
            sim.s.stock[counter] = 2 * take - 1;
            assert!(sim.surplus_preservation(crew, resource, take).is_none());
            sim.s.stock[counter] += 1;
            let source = sim.s.resources[resource].source;
            sim.edit(crew).boat_catch.push(crate::voyage::BoatCatch {
                resource,
                kg: take,
                event: 0,
            });
            sim.land_boat_catch(crew);
            assert_eq!(sim.s.resources[resource].source, source);
            assert_eq!(sim.s.stock[counter], 3 * take - diverted);
            assert_eq!(
                sim.s.container_inventory[shelf][item].count,
                if forecast { batch } else { 0 }
            );
            if resource_key == "groundfish" {
                sim.refresh_supplies(3);
                assert_eq!(sim.s.reach_aged, 3 * take - diverted);
                sim.refresh_supplies(4);
                assert_eq!(sim.s.stock[counter], 0);
                assert_eq!(
                    sim.s.container_inventory[shelf][item].count,
                    if forecast { batch } else { 0 }
                );
            }
        }
    }
}

#[test]
fn kittiwake_ordinary_shifts_land_catch_and_rough_water_blocks_harvest() {
    use crate::voyage::{Catch, Stage};

    let mut sim = Sim::new(42, crate::ISLAND);
    let resource = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.key == "kitt-groundfish")
        .unwrap();
    let r = &sim.s.data.resources[resource];
    let (site, work, water, service, store) = (
        r.site,
        r.work,
        r.field.unwrap(),
        r.service.unwrap(),
        r.destination_room.unwrap(),
    );
    let harbor = sim.s.data.rooms[water].parent;
    assert_eq!(sim.s.data.rooms[harbor].key, "kitt-landing");
    assert_eq!(sim.s.data.rooms[store].key, "kitt-store");

    let mut last_event = None;
    let mut stages = std::collections::BTreeMap::new();
    let mut catches = std::collections::BTreeMap::new();
    let mut landings = 0;
    for minute in 1..=10 * 1440 {
        sim.advance(minute);
        for (i, person) in sim
            .s
            .data
            .people
            .iter()
            .enumerate()
            .filter(|(_, p)| p.job == work)
        {
            if let Some(voyage) = sim.voyage(i).filter(|v| v.water == water) {
                let seen = stages.entry(i).or_insert_with(Vec::new);
                if voyage.stage == Stage::Outbound
                    && !seen
                        .last()
                        .is_some_and(|&(stage, _)| stage == Stage::Outbound)
                {
                    seen.clear();
                }
                if !seen.last().is_some_and(|&(stage, _)| stage == voyage.stage) {
                    seen.push((voyage.stage, minute));
                }
                assert_eq!(
                    sim.thing(voyage.boat).unwrap().user,
                    Some(i),
                    "{}",
                    person.name
                );
            }
        }
        let fresh: Vec<_> = sim
            .s
            .events
            .iter()
            .rev()
            .take_while(|e| last_event.is_none_or(|id| e.id > id))
            .collect();
        for event in fresh.into_iter().rev() {
            if let Some(catch) = Catch::of(&sim.s.data, event).filter(|c| c.resource == resource) {
                catches.insert(catch.event, catch);
            }
            if event.kind != "landed catch" {
                continue;
            }
            let Some(catch) = event.parents.iter().find_map(|id| catches.remove(id)) else {
                continue;
            };
            let seen = &stages[&catch.crew];
            assert_eq!(seen.first().map(|&(stage, _)| stage), Some(Stage::Outbound));
            assert!(seen.iter().any(|&(stage, _)| stage == Stage::Working));
            assert!(seen.iter().any(|&(stage, _)| stage == Stage::Returning));
            assert_eq!((event.actor, event.room), (catch.crew, harbor));
            assert!(matches!(event.payload, Payload::Harvest {
                kg, destination: Some(to), ..
            } if kg == catch.kg && to == store));
            assert!(sim.get(event.actor).boat_catch.is_empty());
            eprintln!(
                "Kittiwake voyage stages {seen:?}, landing at minute {minute}: {}",
                event.detail
            );
            landings += 1;
        }
        last_event = sim.s.events.back().map(|e| e.id);
        if landings >= 2 {
            break;
        }
    }
    assert!(landings >= 2, "expected two ordinary Kittiwake trips");

    let mut control = Sim::new(42, crate::ISLAND);
    let i = control
        .s
        .data
        .people
        .iter()
        .position(|p| p.job == work)
        .unwrap();
    let (_, harbor) = sail_to_fishing_ground(&mut control, i, resource);
    let before = control.s.stock[service];
    control.harvest(i, work);
    let kg: usize = control.get(i).boat_catch.iter().map(|load| load.kg).sum();
    assert!(kg > 0);
    assert_eq!(control.s.stock[service], before);
    dock_with_catch(&mut control, i, harbor);
    assert_eq!(control.s.stock[service], before + kg);

    sail_to_fishing_ground(&mut control, i, resource);
    let closing = (0..30 * 1440)
        .step_by(180)
        .find(|&minute| {
            control.s.clock.now = minute;
            control.sea(site).is_some_and(|sea| sea.closed)
        })
        .expect("a closed weather window at Outer Water");
    let source = control.s.resources[resource].source;
    control.harvest(i, work);
    assert_eq!(control.s.events.back().unwrap().kind, "rough_seas");
    assert_eq!(control.s.resources[resource].source, source);
    dock_with_catch(&mut control, i, harbor);
    assert_eq!(control.s.stock[service], before + kg);
    assert_eq!(control.get(i).boat, None);
    assert_eq!(control.get(i).room, harbor);
    assert!(control.get(i).boat_catch.is_empty());
    assert_eq!(
        control.field_trip(i, work),
        None,
        "closed water at minute {closing}"
    );
}
