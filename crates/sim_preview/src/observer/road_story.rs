use super::{Watch, show_incident_target};
use crate::{View, bridge::Feed};
use bevy_egui::egui;
use preview_story::incidents::{Status, Target, road_story};

pub(super) fn show(ui: &mut egui::Ui, feed: &Feed, view: &mut View, watch: &mut Watch) -> bool {
    let beats = &feed.view.road_beats;
    let Some(road) = road_story(&feed.view.freight, beats) else {
        return false;
    };
    let data = &feed.data;
    ui.push_id(("road recovery", road.story.id), |ui| {
        if let Some((truck, stop)) = road
            .stalled
            .and_then(|truck| truck.recovery.map(|stop| (truck, stop)))
        {
            ui.strong("Depot truck breakdown");
            ui.label(format!(
                "The {} is waiting for {} {} on the road to {}.",
                data.rooms[truck.market].name, truck.units, truck.cargo, data.rooms[stop.stop].name
            ));
            ui.horizontal_wrapped(|ui| {
                if let Some(target) = road.story.target
                    && ui
                        .link(format!(
                            "Follow the truck with {}",
                            data.people[stop.driver].name
                        ))
                        .clicked()
                {
                    show_incident_target(view, feed, watch, target, 70.);
                }
                if stop.replacement
                    && stop.arrived
                    && let Some(helper) = stop.responder
                {
                    ui.label(format!(
                        "{} and {} are moving the crates into the utility cart.",
                        data.people[stop.driver].name, data.people[helper].name
                    ));
                }
                if let Some(helper) = stop.responder
                    && ui
                        .link(format!("Follow {}", data.people[helper].name))
                        .clicked()
                {
                    show_incident_target(view, feed, watch, Target::Resident(helper), 70.);
                }
            });
        } else if let Some(outcome) = road.outcome {
            ui.strong(
                if matches!(
                    outcome.payload,
                    sim_core::Payload::Supply {
                        stage: sim_core::Supply::Delivered,
                        ..
                    }
                ) {
                    if beats.events().iter().any(|beat| beat.kind == "spoiled") {
                        "Shop received a later delivery"
                    } else {
                        "Delivery reached its destination"
                    }
                } else if outcome.kind == "transfer" {
                    "Crates moved to the utility cart"
                } else if outcome.kind == "spoiled" {
                    "Stranded lot spoiled on the road"
                } else {
                    "Depot truck recovered"
                },
            );
            ui.label(format!(
                "{} {}",
                data.people[outcome.actor].name, outcome.detail
            ));
            if !beats.events().iter().any(|beat| beat.kind == "breakdown") {
                ui.label("The breakdown has aged out of the available history.");
            }
            if road.story.status == Status::Waiting {
                ui.label("Delivery has yet to be confirmed in the record.");
            }
            if let Some(target) = road.story.target {
                let label = match target {
                    Target::Resident(who) => {
                        let vehicle = if outcome.kind == "transfer" {
                            "utility cart"
                        } else {
                            "truck"
                        };
                        format!("Follow the {vehicle} with {}", data.people[who].name)
                    }
                    Target::Place(room) => format!("Visit {}", data.rooms[room].name),
                };
                if ui.link(label).clicked() {
                    show_incident_target(view, feed, watch, target, 70.);
                }
            }
        }
        for beat in beats.events() {
            if road.outcome.is_some_and(|outcome| beat.id == outcome.id) {
                continue;
            }
            ui.label(format!(
                "Earlier · {} {}",
                data.people[beat.actor].name, beat.detail
            ));
        }
    });
    ui.separator();
    true
}
