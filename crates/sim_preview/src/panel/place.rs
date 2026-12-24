//! Place inspection in the reading dock.
use super::*;

pub(super) fn show(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch, j: usize) {
    let d = &feed.data;
    let r = &d.rooms[j];
    ui.heading(&r.name);
    watch_toggle(ui, watch, finder::Target::Place(j));
    if r.key == sim_core::power::SITE {
        crate::spirit::entry(ui, v, feed, watch, crate::spirit::Subject::Generator);
        if v.embodiment.as_ref().is_some_and(|active| active.subject == crate::spirit::Subject::Generator) {
            crate::spirit::generator(ui, v, feed, watch);
            feeder_record(ui, v, feed, watch, j);
            return;
        }
    }
    if let Some((hall, annexes)) = room_cutaway::divided_home(d, j) {
        ui.horizontal_wrapped(|ui| {
            for room in std::iter::once(hall).chain(annexes) {
                let name = if room == hall { "Hall" } else { d.inner_room_name(room) };
                if ui.add_enabled(room != j, egui::Button::new(name)).clicked() {
                    open_room(v, feed, room, Some(45.));
                }
            }
        });
    }

    here_now(ui, v, feed, j);
    offerings(ui, v, feed, watch, j);
    egui::CollapsingHeader::new("Upkeep and supply")
        .id_salt(("upkeep", j))
        .show(ui, |ui| upkeep(ui, v, feed, watch, j));
}

fn here_now(ui: &mut egui::Ui, v: &mut View, feed: &Feed, j: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let moments = live_room_moments(d, f, j);
    ui.strong("Here now");
    if moments.is_empty() {
        ui.weak("Nobody is here right now.");
    }
    let suffix = format!(" at {}", d.rooms[j].name);
    let mut activities: Vec<(String, Vec<usize>)> = Vec::new();
    let mut person = |ui: &mut egui::Ui, i: usize| {
        if ui.link(&d.people[i].name).clicked() {
            select(v, feed, i);
        }
    };
    for (i, pair) in moments {
        if let Some((verb, other)) = pair {
            ui.horizontal_wrapped(|ui| {
                person(ui, i);
                ui.label(verb);
                person(ui, other);
            });
            continue;
        }
        let pose = &f.poses[i];
        let activity = if let Some(role) = pose.clinic {
            role.caption().to_owned()
        } else if let Some(duty) = pose.duty {
            d.duties[duty].name.clone()
        } else {
            let line = observer::news::doing(d, f, i);
            let local = line.strip_suffix(&suffix).unwrap_or(&line);
            local.strip_prefix("is ").unwrap_or(local).to_owned()
        };
        if let Some((_, people)) = activities.iter_mut().find(|(label, _)| *label == activity) {
            people.push(i);
        } else {
            activities.push((activity, vec![i]));
        }
    }
    for (activity, people) in activities {
        ui.horizontal_wrapped(|ui| {
            for i in people {
                person(ui, i);
            }
            ui.label(format!("· {activity}"));
        });
    }
    for p in d.active_residents().filter(|p| p.home == j) {
        if p.is_tourist() {
            ui.weak(format!("Inn guest: {}, visiting from the mainland", p.name));
        } else {
            ui.weak(format!("Home of {}", p.name));
            // A host's door leads to the neighbours they have fed.
            let guests = f.welcomes.iter().filter(|w| w.host == p.id && !w.supper_note.is_empty()).count();
            if guests > 0 && ui.link(format!("Who {} has had to supper", p.name)).clicked() {
                select(v, feed, p.id);
            }
        }
    }
    ui.separator();
}

fn offerings(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch, j: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let r = &d.rooms[j];
    crate::hydroponics::crops(ui, feed, j);
    shelter(ui, feed, j);
    place_service(ui, feed, j);
    place_kitchen(ui, feed, j);
    weather_station(ui, feed, j);
    ferry_service(ui, feed, j);
    if let Some(clinic) = f.clinic.as_ref().filter(|clinic| clinic.room == j) {
        match clinic.available {
            Ok(()) => ui.colored_label(MINT, "Open for drop-ins"),
            Err(reason) => ui.colored_label(GOLD, format!("No new visits · {reason}")),
        };
        ui.label("Morning shift · 08:00–12:00");
        if clinic.staffed {
            ui.label(format!("{} is on duty", d.people[clinic.nurse].name));
        }
        ui.label(format!(
            "{} of {} waiting places in use · {} fresh linens",
            clinic.waiting.len(), sim_core::CLINIC_WAITING_PLACES, clinic.linens,
        ));
        if let Some(latest) = &clinic.latest {
            ui.label(latest);
        }
    }
    if let Some(owner) = d.specialty_proprietor(j)
        && let Some((_, open)) = f.specialty_shops.iter().find(|&&(room, _)| room == j)
    {
        ui.label(format!("Run by {}", d.people[owner].name));
        ui.strong(if *open { "Open" } else { "Closed" });
        match r.key.as_str() {
            "bay-bakery" => {
                if let Some((counter, service)) = d.objects.iter().enumerate().find(|(_, o)| o.room == j) {
                    ui.label(format!("{} portions ready", f.stock[counter]));
                    for &item in &service.resolved_meals {
                        ui.label(&d.items[item].name);
                    }
                }
            }
            "bay-market" => {
                ui.label("Self-service till · 7 am to 7 pm");
            }
            "bay-forge" => {
                ui.label("Sharpens worn kelp knives while the forge is staffed.");
                if let Some(resource) = d.resources.iter().position(|r| r.key == "reclaimed-steel") {
                    let available = f.resources[resource].stored.saturating_sub(d.resources[resource].daily_use);
                    ui.label(format!("{available} kg of steel available for repairs"));
                }
            }
            _ => {}
        }
    }
    if let Some((room, count, status)) = f.meadow_hunt
        && room == j
    {
        ui.label(format!("{count} meadow hares · {status}"));
    }
    for &(site, visibility) in &f.wildlife {
        if site.room == j {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} · {}", site.fauna.display_name(), visibility.caption()));
                if ui.link("View habitat").clicked() {
                    focus(v, crate::wildlife::center(site), 32.);
                }
            });
        }
    }
    if r.key == crate::furniture::SMOKEHOUSE {
        use crate::furniture::{SMOKE_LOADED, SMOKE_SHELVED, SMOKE_UNLOAD};
        if let Some((worker, progress)) = f.poses.iter().enumerate().find_map(|(i, pose)| {
            (pose.room == j).then_some(pose.smokehouse_progress).flatten().map(|p| (i, p))
        }) {
            let bay = if progress < SMOKE_LOADED {
                "Intake and salting"
            } else if progress < SMOKE_UNLOAD {
                "Smoking cabinet"
            } else if progress < SMOKE_SHELVED {
                "Unloading the cabinet"
            } else {
                "Finished stock and dispatch"
            };
            ui.label(format!("{bay} · {}", d.people[worker].name));
        } else {
            ui.label("No batch in progress");
        }
    }

    if matches!(r.key.as_str(), "kitt-boatshed" | "bay-needle-cove-shed") {
        if r.key == "kitt-boatshed" {
            ui.strong("Roller bay");
            ui.label("Cradle empty");
        }
        ui.strong("Net frame");
        if let Some(worker) = f.poses.iter().position(|pose| {
            pose.room == j && pose.bench == Some(crate::workbenches::Trade::ShedNet)
        }) {
            ui.label(format!("{} is mending a net", d.people[worker].name));
        } else {
            ui.label("Frame idle");
        }
    }
    if let Some(bench) = f.workbenches.iter().find(|bench| bench.room == j) {
        let (title, status) = crate::workbenches::caption(d, bench);
        ui.strong(title);
        ui.colored_label(if status.starts_with("Frame stopped") || status.starts_with("Stand stopped") {
            GOLD
        } else {
            C::WHITE
        }, status);
    }
    if let Some(counter) = f.salt_counter.filter(|counter| counter.room == j) {
        let ink = if counter.bags == 0 { GOLD } else { MINT };
        ui.colored_label(ink, salt_status(d, f, counter));
        if let Some(miss) = f.missed_freight.as_ref().filter(|miss| miss.delivery.is_none()) {
            ui.label(format!("{} {}", d.people[miss.delay.actor].name, miss.delay.detail));
        }
    }
    let moored: Vec<_> = f.vessels.iter().filter(|boat| boat.place == sim_core::Place::Room(j) && boat.user.is_none()).collect();
    if !moored.is_empty() {
        ui.strong("Moored vessels");
        for boat in moored {
            object_history_link(ui, v, feed, watch, boat.serial, format!("{} · {}", boat.name, vessel_condition(d, boat)));
        }
    }
    if ui.link("Place history").clicked() {
        crate::navigation::go(
            v, feed, watch,
            crate::navigation::Destination::Chronicle(crate::chronicle::Page::Place(j)),
            crate::navigation::Source::Scene,
        );
    }
    let trail = d.settlements.iter().any(|town| town.trail.as_ref() == Some(&r.key));
    if ui.button(if trail { "Frame trail stop" } else { "Frame room" }).clicked() {
        finder::apply(v, feed, watch, finder::Target::Place(j), finder::Action::Locate);
    }
    if trail {
        let approach = &d.rooms[r.parent];
        let distance = d.leg(r.parent, j).points().windows(2)
            .map(|pts| world(pts[0]).distance(world(pts[1])))
            .sum::<f32>();
        ui.label(format!("Sheltered bench · {distance:.0} m from {}", approach.name));
        if ui.link(format!("Go to {}", approach.name)).clicked() {
            open_room(v, feed, r.parent, Some(52.));
        }
        for (i, patch) in d.resources.iter().enumerate().filter(|(_, patch)| patch.work == j) {
            if let Some(stock) = f.resources.get(i) {
                ui.label(format!("{}: {} kg available", patch.name, stock.source));
            }
        }
    }
}

fn upkeep(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch, j: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let r = &d.rooms[j];
    crate::hydroponics::supplies(ui, feed, j);
    if let Some(site) = f.construction.filter(|site| site.room == j) {
        let [a, b] = site.crew.map(|i| d.people[i].name.as_str());
        ui.label(format!("Shelter crew · {a} and {b}"));
        if site.staged_kg != [0; 2] {
            ui.label(format!("On site · {} kg timber, {} kg sailcloth", site.staged_kg[0], site.staged_kg[1]));
        }
        for (kg, name) in site.missing_kg.into_iter().zip(["timber","sailcloth"]) {
            if kg > 0 {
                ui.label(format!("Still needs {kg} kg of {name}"));
            }
        }
    }
    if let Some(heat) = f.room_heat[j] {
        let direction = match heat.celsius.cmp(&heat.target) {
            std::cmp::Ordering::Less => " · warming",
            std::cmp::Ordering::Greater => " · cooling",
            std::cmp::Ordering::Equal => "",
        };
        ui.label(format!("{}°C here{direction} · {}°C outside", heat.celsius, f.weather.celsius));
        if let Some((cook, near)) = heat.stove {
            ui.label(format!("{near}°C by the stove while {} cooks.", d.people[cook].name));
        } else if heat.off_grid_stove {
            ui.label("Wood stove · idle");
        }
    }
    if r.key == sim_core::power::SITE {
        let grams = f.reach_power.road_fuel_grams();
        ui.label(if grams == 0 {
            "Road fuel · Awaiting the next morning delivery".into()
        } else {
            format!("Road fuel · {:.2} kg of petrol on hand", grams as f64 / 1_000.)
        });
        // The one shared dispenser: who is at it now, and the latest fill it gave.
        for ride in &f.road_rides {
            if let Some(i) = ride.rider
                && ride.refueling
                && let Some((sim_core::RidePhase::Fueling, _)) = crate::road_rides::rider_phase(feed, i)
            {
                let custody = if ride.owner == Some(i) { "their" } else { "the shared" };
                ui.colored_label(GOLD, format!(
                    "At the pump · {} cranking petrol into {custody} {} · {:.2} of {:.2} kg in the tank",
                    d.people[i].name,
                    ride.kind.name(),
                    ride.fuel_grams as f64 / 1_000.,
                    ride.fuel_capacity() as f64 / 1_000.,
                ));
            }
        }
        if let Some((ride, fill)) = f
            .road_rides
            .iter()
            .filter_map(|ride| Some((ride, ride.last_fill?)))
            .max_by_key(|(_, fill)| fill.at)
        {
            ui.label(format!(
                "Last top-up · {} · {} · {:.2} kg into the {}",
                crate::chronicle::clock(fill.at),
                d.people[fill.rider].name,
                fill.grams as f64 / 1_000.,
                ride.kind.name(),
            ));
        }
    }
    for ride in f.road_rides.iter().filter(|ride| ride.parked == j && ride.rider.is_none()) {
        let owner = ride.owner.map_or("Shared", |owner| d.people[owner].name.as_str());
        ui.label(format!("{} · {owner} · {:.2} kg of petrol", ride.kind.name(), ride.fuel_grams as f64 / 1_000.));
    }
    if f.cold_stores[j].is_some() {
        let cafe = r.key == sim_core::power::CAFE;
        let (supply, cold) = f.reach_power.cold_store(cafe);
        let temperature = if cold { "cold" } else { "warm" };
        let name = if cafe { "Cold store" } else { "Fridge" };
        if ui.link(format!("{name} · {temperature} · {supply}")).on_hover_text("Inspect cooling and contents").clicked() {
            navigation::change_camera(v, |v| v.fridge = Some(j));
        }

    }
    if r.key == sim_core::power::WORKSHOP && f.reach_power.cold_store(false).0 == "unpowered" {
        ui.collapsing("Affected fridges", |ui| {
            for room in map_labels::affected_fridges(feed, d.district(j)) {
                if ui.link(&d.rooms[room].name).clicked() {
                    open_room(v, feed, room, Some(52.));
                }
            }
            if !f.reach_power.room_powered(sim_core::power::CAFE)
                && let Some(cafe) = d.rooms.iter().position(|room| room.key == sim_core::power::CAFE)
                && ui.link("Café cold store").clicked()
            {
                open_room(v, feed, cafe, Some(52.));
            }
        });
    }
    // The sim's own reading of each appliance: the same feeder state that lights
    // the windows and keeps the fridge cold, never a separate Preview flag.
    if let Some(home) = f.home_appliances.get(d.household_room(j)).and_then(Option::as_ref) {
        let load: u32 = home.iter().map(|r| r.watts).sum();
        ui.label(format!(
            "Home supply · {} · drawing {load} W",
            f.reach_power.home_service().label()
        ));
        for r in home {
            if d.household_room(j) != j && matches!(r.appliance, sim_core::power::Appliance::Heater | sim_core::power::Appliance::Stove) {
                continue;
            }
            let line = format!("{} · {} · {}", r.appliance.label(), r.running.label(), r.why);
            match r.running {
                sim_core::power::Running::Disconnected | sim_core::power::Running::LoadShed => {
                    ui.colored_label(GOLD, line);
                }
                sim_core::power::Running::Operating => {
                    ui.colored_label(MINT, line);
                }
                sim_core::power::Running::Idle => {
                    ui.label(line);
                }
            }
        }
    }
    let repair = crate::power::repair(f);
    if let Some(state) = crate::power::room_state(feed, j, repair.is_some()) {
        let status = crate::power::room_label(feed, j, state);
        ui.colored_label(
            if state.interrupted() { GOLD } else { MINT },
            format!("{} · {status}", sim_core::power::NAME),
        );
        if state == crate::power::ServiceState::Recovering
            && let Some((worker, activity)) = repair
        {
            ui.label(format!("{} · {activity}", d.people[worker].name));
        }
    } else if r.key == sim_core::power::SITE
        && let Some((worker, activity)) = repair
    {
        ui.label(format!("{} · {activity}", d.people[worker].name));
    }
    observations::power(ui, feed, j);
    feeder_record(ui, v, feed, watch, j);
    place_account(ui, feed, j, v.selected);
    if let Some(order) = f.cart_freight.as_ref().filter(|c|
        [c.supplier, c.depot, c.workshop, c.bench].contains(&j)) {
        ui.label(&order.status);
    }
    if f.cart_freight.is_none() && r.key == "reach-repair-room" && let Some(shortage) = f.cart_shortage {
        ui.colored_label(GOLD, shortage);
    }
    if matches!(r.key.as_str(), "reach-workshop" | "reach-repair-room" | "reach-prep-room")
        && let Some(method) = f.events.iter().find(|event| event.system == "cart-method") {
        ui.label(&method.detail);
    }
    for (_, line, _) in f.stripped.iter().filter(|(room, ..)| *room == j) {
        ui.colored_label(GOLD, line);
    }
    for (_, line, _) in f.storm_mended.iter().filter(|(room, ..)| *room == j) {
        ui.colored_label(MINT, line);
    }
    if let Some((_, lines)) = f.care.as_ref().filter(|(room, _)| *room == j) {
        for (fault, line) in lines {
            ui.colored_label(if *fault { GOLD } else { MINT }, line);
        }
    }
    for line in services::room_lines(d, f, j) {
        ui.label(line);
    }
    for note in services::notes_for(f, None).filter(|n| n.destination == j).take(3) {
        ui.colored_label(GOLD, &note.detail);
    }
    for route in f.freight_routes.iter().filter(|route| route.shop == j && !f.cart_freight.as_ref().is_some_and(|c| c.workshop == j)) {
        let line = freight::route_status(d, f, route);
        ui.colored_label(if route.waiting() { GOLD } else { MINT }, line);
    }
    coat_rail(ui, v, watch, feed, j);
    let objects = f.storied_objects.iter().filter(|thing| match thing.place {
        sim_core::Place::Room(room) => room == j,
        sim_core::Place::Stored(container) => d.containers.get(container).is_some_and(|c| c.room == Some(j)),
        sim_core::Place::Carried(_) | sim_core::Place::Worn(_) => false,
    });
    let mut objects = objects.peekable();
    if objects.peek().is_some() {
        ui.collapsing("Individual objects", |ui| {
            for thing in objects {
                let label = match thing.place {
                    sim_core::Place::Stored(container) => format!("{} #{} · {}", thing.name, thing.serial, d.containers[container].name),
                    _ => format!("{} #{}", thing.name, thing.serial),
                };
                object_history_link(ui, v, feed, watch, thing.serial, label);
            }
        });
    }
}

fn shelter(ui: &mut egui::Ui, feed: &Feed, room: usize) {
    let Some(site) = feed.view.construction.filter(|site| site.room == room) else { return };
    let name = |i: usize| feed.data.people[i].name.as_str();
    if site.stage == sim_core::BuildStage::Open {
        ui.strong("Yard shelter open");
    } else {
        ui.strong(format!("Yard shelter · {}", site.stage.label()));
    }
    if let Some(i) = site.requester {
        ui.label(format!("{} asked for cover after a wet visit.", name(i)));
    }
    if let Some(i) = site.unloading {
        ui.label(format!("{} is unloading materials.", name(i)));
    } else if let Some(i) = site.worker {
        ui.label(format!("{} is working on the shelter.", name(i)));
    } else if site.missing_kg != [0; 2] {
        ui.colored_label(GOLD, "Waiting for materials");
    } else if site.stage == sim_core::BuildStage::Open && feed.view.weather.precip {
        let visitors = (0..feed.view.poses.len()).filter(|&i| crate::construction::visitor(feed, i).is_some()).map(name).collect::<Vec<_>>();
        if !visitors.is_empty() {
            ui.label(format!("Out of the rain · {}", visitors.join(", ")));
        }
    }
}

/// The pots on this room's table: one line each, the whole story on demand.
fn place_kitchen(ui: &mut egui::Ui, feed: &Feed, room: usize) {
    let f = &feed.view;
    let Some((_, cards)) = f.kitchen.tables.iter().find(|(r, _)| *r == room) else {
        return;
    };
    ui.strong("On the table");
    for card in cards {
        let ink = if card.live { MINT } else { GOLD };
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(ink, &card.title);
            ui.label(format!("· {}", card.status));
        });
        if let Some(origin) = &card.origin {
            ui.weak(format!("Made with {origin}."));
        }
        egui::CollapsingHeader::new("How it got here")
            .id_salt(("pot", card.event))
            .show(ui, |ui| {
                for line in &card.story {
                    ui.label(line);
                }
            });
    }
}

fn vessel_condition(d: &sim_core::Content, boat: &sim_core::ThingRecord) -> String {
    let kind = &d.thing_kinds[boat.kind];
    let mut details: Vec<_> = boat
        .defects
        .iter()
        .filter_map(|&(fault, _)| kind.faults.get(fault))
        .map(|fault| fault.name.as_str())
        .collect();
    if boat.left <= 0 {
        details.insert(0, "Spent");
    }
    if details.is_empty() {
        return format!(
            "{}% condition",
            (100 * boat.left / kind.durability.max(1)).clamp(0, 100)
        );
    }
    details.join(", ")
}


/// Show a shared moment once, rather than putting two identical actions in a roster.
fn live_room_moments(
    data: &sim_core::Content,
    frame: &bridge::Frame,
    room: usize,
) -> Vec<(usize, Option<(&'static str, usize)>)> {
    let mut moments = Vec::new();
    for person in data.active_residents() {
        let i = person.id;
        let pose = &frame.poses[i];
        if pose.room != room || pose.act == Act::Travel {
            continue;
        }
        if let Some(child) = pose.family_care {
            let verb = if frame.poses[child].act == Act::Personal {
                "is playing with"
            } else {
                "is caring for"
            };
            moments.push((i, Some((verb, child))));
        } else if let Some((_, peer)) = social_partner(frame, i) {
            if i < peer {
                let verb = if pose.act == Act::Talk {
                    "is talking with"
                } else {
                    "is helping"
                };
                moments.push((i, Some((verb, peer))));
            }
        } else {
            moments.push((i, None));
        }
    }
    moments.sort_by_key(|(i, peer)| {
        let priority = match (peer.is_some(), frame.poses[*i].act) {
            (true, _) => 0,
            (_, Act::Talk | Act::Assist | Act::Work | Act::Eat | Act::Service) => 1,
            (_, Act::Sleep | Act::Wait) => 3,
            _ => 2,
        };
        (priority, *i)
    });
    moments
}


fn place_service(ui: &mut egui::Ui, feed: &Feed, room: usize) {
    use sim_core::{AirDisruption, Availability, CounterFallback, Payload, ServiceReason};
    let d = &feed.data;
    let f = &feed.view;
    if d.rooms[room].key == "outpost-old-airstrip"
        && let Some((flight, stock)) = f.air_service
    {
        ui.label("Mainland freight shuttle · daily at 10:00");
        ui.label(format!("Rye flour at the pickup shelf · {stock} sacks"));
        if let Some(start) = flight.dispatched {
            let elapsed = f.minute.saturating_sub(start);
            let status = match flight.disruption() {
                AirDisruption::Delayed
                    if f.minute / 1440 == start / 1440
                        && f.minute % 1440 < sim_core::AirService::RETRY_MINUTE =>
                {
                    "Delayed · waiting at the mainland depot until 14:59".into()
                }
                AirDisruption::Delayed => {
                    "Delayed · the flour stayed at the mainland depot today".into()
                }
                AirDisruption::Diverted => {
                    "Diverted · the shuttle turned back with the flour".into()
                }
                AirDisruption::Incident if flight.responding() => {
                    "Accident · the strip crew reached the runway".into()
                }
                AirDisruption::Incident => {
                    "Accident · runway closed and the strip crew called".into()
                }
                AirDisruption::None => match elapsed {
                    0..=9 => "The freight plane is arriving".into(),
                    10..=11 => "The freight plane is parked for unloading".into(),
                    12..=24 => format!("Unloaded {} sacks of rye flour", flight.unloaded),
                    25..=49 => format!(
                        "Returning to the mainland depot with {} sacks",
                        sim_core::AirService::LOAD - flight.unloaded
                    ),
                    _ => format!(
                        "The return flight reached the mainland depot with {} sacks",
                        flight.returned
                    ),
                },
            };
            ui.label(status);
        }
        for &(who, trip) in &f.air_trips {
            use sim_core::TripStage;
            let name = &d.people[who].name;
            let line = match trip.stage {
                TripStage::Booked => format!("{name} · booked on the next shuttle out"),
                TripStage::Waiting => format!("{name} · waiting to board"),
                TripStage::Away => format!("{name} · on the mainland, due back by shuttle"),
                TripStage::Stranded => format!("{name} · aboard the accident, waiting for help"),
            };
            ui.colored_label(
                if trip.stage == TripStage::Stranded {
                    GOLD
                } else {
                    MINT
                },
                line,
            );
        }
    }
    let meals = f.meal_availability.iter().map(|entry| (true, entry));
    let ferries = f.ferry_availability.iter().map(|entry| (false, entry));
    for (meal, &(id, answer)) in meals.chain(ferries) {
        if id != room {
            continue;
        }
        let (ink, line) = match answer {
            Availability::Available if meal => (MINT, "Serving meals".into()),
            Availability::Available => (MINT, "Ferry crossing available".into()),
            Availability::Queueable { retry } => (
                GOLD,
                format!(
                    "Ferry full · next chance to board at {}",
                    crate::chronicle::clock(retry)
                ),
            ),
            Availability::Unavailable(reason) => (GOLD, reason.describe(d)),
            Availability::Unknown => (GOLD, "Service status unknown".into()),
        };
        ui.colored_label(ink, line);
        if meal
            && let Availability::Unavailable(ServiceReason::NoStaff | ServiceReason::NoStock) =
                answer
            && let Some((actor, destination)) = f.events.iter().find_map(|event| {
                if f.minute.saturating_sub(event.time) > 60 {
                    return None;
                }
                let Payload::Decision(plan) = &event.payload else {
                    return None;
                };
                let counter = match plan.why.as_ref()?.counter_fallback? {
                    CounterFallback::Shut(k)
                        if answer == Availability::Unavailable(ServiceReason::NoStaff) =>
                    {
                        k
                    }
                    CounterFallback::SoldOut(k)
                        if answer == Availability::Unavailable(ServiceReason::NoStock) =>
                    {
                        k
                    }
                    _ => return None,
                };
                (plan.act == Act::Eat && d.objects[counter].room == room)
                    .then_some((event.actor, plan.to))
            })
        {
            ui.label(format!(
                "{} chose {} for a meal instead.",
                d.people[actor].name, d.rooms[destination].name
            ));
        }
    }
}

/// The plain word for a wind on the hut's dial.
fn wind_word(kmh: u64) -> &'static str {
    match kmh {
        0..=5 => "calm",
        6..=19 => "light wind",
        20..=38 => "fresh wind",
        39..=61 => "strong wind",
        _ => "gale",
    }
}

/// What the observer on "Taking the tide" has read off the staff. The water
/// on the board is the kernel's tide at the moment they reached the staff
/// (`landmark::staff_reading`); before they get there nothing is read yet.
fn tide_reading(ui: &mut egui::Ui, feed: &Feed, pose: &crate::bridge::Pose) {
    use crate::landmark::{ROUND_WALK, round_progress, staff_reading};
    if round_progress(feed, pose) < ROUND_WALK {
        ui.weak("Walking down to the staff; nothing read yet");
        return;
    }
    let span = pose.end.saturating_sub(pose.start) as f64;
    let at = pose.start + (span * ROUND_WALK).round() as u64;
    let level = staff_reading(at);
    let trend = if staff_reading(at + 5) >= level {
        "rising"
    } else {
        "falling"
    };
    let mean = level - crate::landmark::STAFF_DATUM;
    let side = if mean >= 0. { "above" } else { "below" };
    ui.label(format!(
        "Read off the staff at {}: water at {level:.2} m on the board, {trend} ({:.2} m {side} mean sea)",
        crate::chronicle::clock(at),
        mean.abs()
    ));
}

/// The Kittiwake weather hut as an observation station: which part of the
/// hut is which, what the observer is doing in it now, what the gauges read
/// and the reading the observer last posted for the ferry. Every value comes
/// from the frame the simulation wrote; nothing here works out weather.
fn weather_station(ui: &mut egui::Ui, feed: &Feed, room: usize) {
    use crate::furniture::WEATHER_HUT;
    let (d, f) = (&feed.data, &feed.view);
    if d.rooms[room].key != WEATHER_HUT {
        return;
    }
    ui.label("Observation room · recording console, log desk and chart board");
    ui.weak("Instrument bay · service bench and spares shelf behind the partition");
    let observer = d.people.iter().find(|person| person.job == room);
    let on_duty = observer.and_then(|person| {
        let pose = f.poses.get(person.id)?;
        (pose.room == room && pose.act == Act::Work).then_some((person, pose.duty?))
    });
    match on_duty {
        Some((person, duty)) => {
            let duty = &d.duties[duty];
            let place = match duty.key.as_str() {
                "kitt-weather-hut-glass" => "at the recording console",
                "kitt-weather-hut-radio" => "at the log desk",
                "kitt-weather-hut-instruments" => "in the instrument bay",
                "kitt-weather-hut-mast" => "out at the windsock mast",
                "kitt-weather-hut-tide" => "at the tide staff on Kittiwake strand",
                _ => "in the hut",
            };
            ui.colored_label(
                MINT,
                format!(
                    "Now: {} · {} {place}",
                    person.name,
                    duty.name.to_lowercase()
                ),
            );
            if duty.key == crate::landmark::TIDE_DUTY
                && let Some(pose) = f.poses.get(person.id)
            {
                tide_reading(ui, feed, pose);
            }
        }
        None => {
            let name = observer.map_or("The observer", |person| person.name.as_str());
            ui.label(format!(
                "Now: {name} is not on watch; the gauges run unread"
            ));
        }
    }
    let w = &f.weather;
    let mut sky = vec![format!("{}°C", w.celsius)];
    if w.precip {
        sky.push("precipitation".into());
    }
    if w.fog {
        sky.push("fog".into());
    }
    ui.label(format!(
        "Gauges: {} km/h, {} · {}",
        w.wind_kmh,
        wind_word(w.wind_kmh),
        sky.join(", ")
    ));
    let limit = d
        .rooms
        .iter()
        .find(|r| r.key == "kitt-ferry")
        .and_then(|r| r.ferry.as_ref())
        .map(|service| service.max_wind_kmh);
    match (f.kittiwake_outlook_kmh, f.kittiwake_outlook_post) {
        (Some(wind), Some((who, at))) => {
            let verdict = match limit {
                Some(limit) if wind > limit => {
                    format!("over the ferry's {limit} km/h limit: passengers wait ashore")
                }
                Some(limit) => format!("within the ferry's {limit} km/h limit"),
                None => String::new(),
            };
            ui.colored_label(
                if limit.is_some_and(|limit| wind > limit) {
                    GOLD
                } else {
                    MINT
                },
                format!(
                    "Logged {}: {} posted {wind} km/h ({}) · {verdict}",
                    crate::chronicle::clock(at),
                    d.people[who].name,
                    wind_word(wind)
                ),
            );
        }
        (Some(wind), None) => {
            ui.label(format!("Posted ferry outlook · {wind} km/h"));
        }
        (None, _) => {
            ui.colored_label(
                GOLD,
                "No reading posted for this bulletin yet · ferry passengers go by the sky",
            );
        }
    }
}

/// Relay Yard and the Workshop as the feeder record left them. The live grid
/// says what is true now; the recorded outage says what happened, and its link
/// opens the Chronicle through navigation, so Back returns here.
fn feeder_record(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut observer::Watch,
    room: usize,
) {
    use crate::chronicle::clock;
    let Some(story) = observer::power_story::read(feed) else {
        return;
    };
    if room != story.site && room != story.workshop {
        return;
    }
    let workshop = &feed.data.rooms[story.workshop].name;
    if story.powered_now {
        ui.colored_label(MINT, format!("Now: the {workshop} feeder is live"));
    } else {
        ui.colored_label(GOLD, format!("Now: the {workshop} feeder is out"));
    }
    let outage = story.outage();
    let latest = story.latest();
    ui.weak(format!(
        "Then, {}: the feeder failed. Recorded since: {} step{}, latest {} ({}). {} shift{} changed because of it.",
        clock(outage.time),
        story.steps.len(),
        if story.steps.len() == 1 { "" } else { "s" },
        latest.kind,
        clock(latest.time),
        story.shifts.len(),
        if story.shifts.len() == 1 { "" } else { "s" },
    ));
    if ui
        .link("Trace the outage")
        .on_hover_text("Open the latest step with what led to it, back to the outage.")
        .clicked()
    {
        crate::navigation::go(
            v,
            feed,
            watch,
            crate::navigation::Destination::Chronicle(crate::chronicle::Page::Event(latest.id)),
            crate::navigation::Source::Scene,
        );
    }
}

fn place_account(ui: &mut egui::Ui, feed: &Feed, room: usize, selected: usize) {
    use crate::chronicle::clock;
    let accounts = &feed.view.chronicle.accounts;
    if let Some(account) = accounts.rooms.get(&room) {
        for line in account.summary() {
            ui.label(line);
        }
        if let Some(moment) = &account.naming_example {
            ui.strong("Behind the name");
            ui.label(format!("{} · {}", clock(moment.time), moment.sentence));
        }
        if !account.latest.is_empty() {
            ui.collapsing("Latest remembered moments", |ui| {
                for moment in &account.latest {
                    let text = if moment.mark == sim_core::Mark::First && !moment.detail.is_empty()
                    {
                        format!(
                            "{} · {}",
                            feed.data.people[moment.actor].name, moment.detail
                        )
                    } else {
                        moment.sentence.clone()
                    };
                    ui.label(format!("{} · {text}", clock(moment.time)));
                }
            });
        }
    } else {
        ui.weak("No place history recorded yet.");
    }
    if let Some(association) = accounts.association(&feed.data, selected, room) {
        ui.weak(association);
    }
}

/// Who a garment's size is cut for, from its authored fit.
fn garment_sizing(g: &sim_core::Garment) -> String {
    let any = |list: &[String], what: &str| {
        if list.is_empty() {
            format!("any {what}")
        } else {
            format!("{} {what}", list.join("/"))
        }
    };
    let tail = match g.tail.as_str() {
        "thick" => "room for a thick tail",
        "slender" => "a slender tail slit",
        _ => "no tail opening",
    };
    format!(
        "{}, {}, {tail}",
        any(&g.statures, "height"),
        any(&g.builds, "build")
    )
}

/// The outfitter's coat rail: what hangs there now by label and size, and
/// the last sales off it, each linked to its record. Empty rooms show nothing.
fn coat_rail(ui: &mut egui::Ui, v: &mut View, watch: &mut observer::Watch, feed: &Feed, j: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let on_rail: Vec<_> = f
        .storied_objects
        .iter()
        .filter(|thing| {
            matches!(thing.place, sim_core::Place::Stored(c) if d.containers[c].room == Some(j))
                && thing
                    .item
                    .is_some_and(|item| d.items[item].garment.is_some())
        })
        .collect();
    let sales: Vec<_> = f
        .events
        .iter()
        .rev()
        .filter(|e| e.room == j && e.kind == "sale")
        .filter_map(|e| match &e.payload {
            sim_core::Payload::Trade {
                buyer, item, price, ..
            } if d.items[*item].garment.is_some() => Some((e.id, e.time, *buyer, *item, *price)),
            _ => None,
        })
        .take(4)
        .collect();
    if on_rail.is_empty() && sales.is_empty() {
        return;
    }
    ui.strong(format!("Coat rail · {} on the rail", on_rail.len()));
    for thing in on_rail {
        let item = &d.items[thing.item.unwrap()];
        let g = item.garment.as_ref().unwrap();
        object_history_link(
            ui,
            v,
            feed,
            watch,
            thing.serial,
            format!(
                "{} · {} {} {} · {} · {}",
                item.name,
                g.colour,
                g.fabric,
                g.shelter,
                item.price.max(1),
                garment_sizing(g)
            ),
        );
    }
    for (_, time, buyer, item, price) in sales {
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!(
                "Sold {} · {price} ·",
                crate::chronicle::clock(time)
            ));
            if ui.link(&d.people[buyer].name).clicked() {
                select(v, feed, buyer);
            }
            ui.weak(format!("took the {}", d.items[item].name));
        });
    }
}
