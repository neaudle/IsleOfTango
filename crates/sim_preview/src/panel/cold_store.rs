//! Live cabinet inspection. Keep this window open to watch a feeder recover.
use super::*;
use sim_core::power::{Appliance, CAFE, WORKSHOP};

fn duration(minutes: u64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

fn cooling(ui: &mut egui::Ui, feed: &Feed, room: usize, cafe: bool) {
    let f = &feed.view;
    let grid = &f.reach_power;
    let (supply, cold) = grid.cold_store(cafe);
    let powered = grid.room_powered(if cafe { CAFE } else { WORKSHOP });
    let (reserve, recovery) = grid.cooling_times(cafe);
    let temperature = if cold { "Cold" } else { "Warm" };
    ui.colored_label(
        if powered && cold { MINT } else { GOLD },
        format!("{temperature} · {supply}"),
    );
    if let Some(reading) = f.home_appliances[room]
        .as_ref()
        .and_then(|home| home.iter().find(|r| r.appliance == Appliance::Fridge))
    {
        ui.label(format!("{} W · {}", reading.watts, reading.why));
    }
    if !powered && cold {
        ui.label(format!(
            "The insulation will hold for another {} without power.",
            duration(reserve)
        ));
    } else if powered && recovery > 0 {
        ui.label(format!(
            "Full cooling in {} if the power holds.",
            duration(recovery)
        ));
    }
    if !cold && !cafe {
        ui.colored_label(
            GOLD,
            "Food ages four times as fast while the fridge is warm.",
        );
    }
}

fn person(ui: &mut egui::Ui, feed: &Feed, id: usize, jump: &mut Option<finder::Target>) {
    if ui.link(&feed.data.people[id].name).clicked() {
        *jump = Some(finder::Target::Resident(id));
    }
}

pub(super) fn show(ctx: &egui::Context, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let Some(room) = v.fridge else { return };
    let Some(Some(store)) = feed.view.cold_stores.get(room) else {
        v.fridge = None;
        return;
    };
    let place = &feed.data.rooms[room];
    let cafe = place.key == CAFE;
    let mut open = true;
    let mut jump = None;
    egui::Window::new(if cafe { "Café cold store" } else { "Fridge" })
        .id(egui::Id::new("cold_store"))
        .open(&mut open)
        .default_width(315.)
        .default_height(375.)
        .vscroll(true)
        .show(ctx, |ui| {
            if ui.link(&place.name).clicked() {
                jump = Some(finder::Target::Place(room));
            }
            cooling(ui, feed, room, cafe);
            ui.separator();
            if store.stock.is_empty() {
                ui.label("No perishable stock");
            }
            for line in &store.stock {
                ui.label(line);
            }
            for (lot, left) in &store.lots {
                ui.separator();
                ui.strong(format!(
                    "{} × {}",
                    lot.count, feed.data.items[lot.item].name
                ));
                ui.small(format!("Stored {}", chronicle::clock(lot.made)));
                if *left == 0 {
                    ui.colored_label(GOLD, "Spoiled · awaiting disposal");
                } else {
                    ui.colored_label(MINT, format!("{} of cold storage left", duration(*left)));
                }
                if let Some(batch) = lot.batch {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Cooked by");
                        person(ui, feed, batch.cook, &mut jump);
                        if let Some(helper) = batch.helper {
                            ui.label("with");
                            person(ui, feed, helper, &mut jump);
                        }
                    });
                    if let Some(favourite) = batch.favorite_of {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("A favourite of");
                            person(ui, feed, favourite, &mut jump);
                        });
                    }
                    if *left > 0 {
                        ui.label(sim_core::plate::taste(&feed.data, lot.item, &batch));
                    }
                }
            }
        });
    if !open || jump.is_some() {
        v.fridge = None;
    }
    if let Some(target) = jump {
        navigation::go(
            v,
            feed,
            watch,
            navigation::Destination::Inspect(target),
            navigation::Source::Scene,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspect_home_and_cafe_during_blackout() {
        let sim = sim_core::Sim::reach_power_scene(1, false);
        let feed = Feed::from_sim(1, sim, sim_core::power::SCENE_MINUTE);
        let grid = &feed.view.reach_power;
        let ctx = egui::Context::default();
        let mut v = View::default();
        let mut watch = observer::Watch::default();
        for cafe in [false, true] {
            let room = feed
                .view
                .cold_stores
                .iter()
                .enumerate()
                .position(|(i, store)| store.is_some() && (feed.data.rooms[i].key == CAFE) == cafe)
                .unwrap();
            assert_eq!(grid.cold_store(cafe), ("unpowered", true));
            let (reserve, recovery) = grid.cooling_times(cafe);
            assert!(reserve > 0 && recovery > 0);
            v.fridge = Some(room);
            let _ = ctx.run(Default::default(), |ctx| {
                show(ctx, &mut v, &feed, &mut watch)
            });
            assert_eq!(v.fridge, Some(room));
        }
    }

    #[test]
    fn shelves_match_the_larder() {
        let mut sim = sim_core::Sim::new(1, sim_core::VILLAGE);
        sim.advance(60);
        let mut portions = 0;
        for room in 0..sim.state().data.rooms.len() {
            let Some(store) = bridge::ColdStore::read(&sim, room) else {
                continue;
            };
            let Some(larder) = sim.larder(room) else {
                continue;
            };
            for (lot, left) in &store.lots {
                portions += lot.count;
                assert_eq!(
                    *left,
                    sim.shelf_life(lot.item)
                        .unwrap()
                        .saturating_sub(lot.age_at(sim.state().clock.now))
                );
                assert_eq!(
                    store
                        .lots
                        .iter()
                        .filter(|(other, _)| other.item == lot.item)
                        .map(|(other, _)| other.count)
                        .sum::<usize>(),
                    sim.fresh_in(larder, lot.item) + sim.spoiled_in(larder, lot.item)
                );
            }
        }
        assert!(portions > 0);
    }
}
