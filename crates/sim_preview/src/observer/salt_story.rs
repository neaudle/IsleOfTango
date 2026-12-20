//! One pinned News thread for the missed market load, using the same camera
//! and Log navigation as the other causal stories.
use super::{go, story_time};
use crate::{View, bridge::Feed, freight::salt_pickup, panel::open_room};
use bevy_egui::egui;
use sim_core::{Event, MissedFreight, Payload};

pub(super) fn show(ui: &mut egui::Ui, feed: &Feed, view: &mut View, miss: &MissedFreight) {
    let (data, frame) = (&feed.data, &feed.view);
    let Payload::Freight { to: shop, .. } = miss.delay.payload else {
        return;
    };
    let depot = miss.delay.room;
    let carrier = salt_pickup(frame, miss);
    let counter = frame.salt_counter.filter(|counter| counter.room == shop);

    ui.strong("The Market’s missed salt delivery");
    ui.horizontal_wrapped(|ui| {
        if ui
            .small_button(&data.rooms[depot].name)
            .on_hover_text("Visit the depot now")
            .clicked()
        {
            open_room(view, feed, depot, Some(40.));
        }
        if ui
            .small_button("Salt counter")
            .on_hover_text("See the counter now")
            .clicked()
        {
            open_room(view, feed, shop, Some(35.));
        }
    });

    let mut steps: Vec<_> = [
        Some(&miss.delay),
        miss.shift.as_ref(),
        miss.pickup.as_ref(),
        miss.delivery.as_ref(),
        miss.serving.as_ref(),
    ]
    .into_iter()
    .flatten()
    .collect();
    steps.sort_unstable_by_key(|event| event.id);
    for event in steps {
        step(ui, feed, view, event);
    }

    ui.horizontal_wrapped(|ui| {
        if let Some(carrier) = carrier {
            let who = carrier.actor;
            let current = super::news::doing(data, frame, who);
            let name = &data.people[who].name;
            if ui.link(format!("Follow the salt with {name}")).clicked() {
                go(view, feed, who);
            }
            ui.label(format!("{name} {current}."));
        } else if miss.delivery.is_none()
            && let Some((truck, who)) = frame.freight.iter().find_map(|truck| {
                let has_load = (truck.order == Some(miss.order) && truck.units > 0)
                    || truck
                        .then
                        .is_some_and(|drop| drop.order == miss.order && drop.units > 0);
                has_load.then_some(truck).zip(truck.driver)
            })
        {
            let name = &data.people[who].name;
            ui.label(format!(
                "The Market’s salt is aboard the {}.",
                truck.vehicle.name()
            ));
            if ui.link(format!("Follow {name}")).clicked() {
                go(view, feed, who);
            }
        } else if miss.delivery.is_none() {
            if frame.minute < miss.retry_at {
                ui.label(format!(
                    "Next collection is day {} at {}.",
                    miss.retry_at / 1440 + 1,
                    super::clock(miss.retry_at)
                ));
            } else {
                ui.label(
                    "The next collection window has opened. The salt has yet to reach the counter.",
                );
            }
        } else if miss.serving.is_none() {
            ui.label("The load reached the shelf. A serving shift has yet to be recorded.");
        }
    });
    if let Some(counter) = counter {
        ui.weak(format!(
            "Now · {}",
            crate::panel::salt_status(data, frame, counter)
        ));
    }
}

fn step(ui: &mut egui::Ui, feed: &Feed, view: &mut View, event: &Event) {
    ui.horizontal_wrapped(|ui| {
        let name = &feed.data.people[event.actor].name;
        ui.weak(story_time(event.time, feed.view.minute));
        if ui
            .link(name)
            .on_hover_text("Follow this resident now")
            .clicked()
        {
            go(view, feed, event.actor);
        }
        ui.label(&event.detail);
        if ui
            .small_button("Log")
            .on_hover_text("See this event’s causes and effects")
            .clicked()
        {
            view.history = true;
            view.visit_event(event.id);
        }
    });
}
