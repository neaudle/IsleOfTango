//! One pinned News thread for the missed market load, using the same camera
//! and Log navigation as the other causal stories.
use super::{Watch, show_incident_target, story_time};
use crate::{View, bridge::Feed};
use bevy_egui::egui;
use preview_story::incidents::{Status, Target, salt_story};
use sim_core::{Event, MissedFreight};

pub(super) fn show(
    ui: &mut egui::Ui,
    feed: &Feed,
    view: &mut View,
    watch: &mut Watch,
    miss: &MissedFreight,
) {
    let (data, frame) = (&feed.data, &feed.view);
    let Some(salt) = salt_story(miss, &frame.freight, |who| frame.poses.get(who)?.order) else {
        return;
    };
    ui.push_id(("salt story", salt.story.id), |ui| {
        let shop = salt.shop;
        let depot = miss.delay.room;
        let counter = frame.salt_counter.filter(|counter| counter.room == shop);

        ui.strong("The Market’s missed salt delivery");
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button(&data.rooms[depot].name)
                .on_hover_text("Visit the depot now")
                .clicked()
            {
                show_incident_target(view, feed, watch, Target::Place(depot), 40.);
            }
            if ui
                .small_button("Salt counter")
                .on_hover_text("See the counter now")
                .clicked()
            {
                show_incident_target(
                    view,
                    feed,
                    watch,
                    salt.story
                        .target
                        .filter(|_| salt.story.status == Status::Resolved)
                        .unwrap_or(Target::Place(shop)),
                    35.,
                );
            }
        });

        // A single bag can cover the gap while the booked load is still out.
        if miss.delivery.is_none()
            && let Some(index) = frame.salt_stops.iter().position(|s| {
                s.station == shop && s.bags < s.low && s.space
                    && (s.available > 0 || frame.rover_loaded)
            })
            && ui.button("Bring a bag by delivery bot").clicked()
        {
            view.rover.requested = true;
            view.rover.requested_stop = Some(index);
        }

        let mut steps: Vec<_> = [
            Some(&miss.delay),
            miss.shift.as_ref(),
            miss.supper.as_ref(),
            miss.pickup.as_ref(),
            miss.delivery.as_ref(),
            miss.serving.as_ref(),
        ]
        .into_iter()
        .flatten()
        .collect();
        steps.sort_unstable_by_key(|event| event.id);
        for event in steps {
            step(ui, feed, view, watch, event);
        }

        ui.horizontal_wrapped(|ui| {
            if let Some(target @ Target::Resident(who)) = salt.story.target {
                let name = &data.people[who].name;
                if let Some(vehicle) = salt.vehicle {
                    ui.label(format!(
                        "The Market’s salt is aboard the {}.",
                        vehicle.name()
                    ));
                    if ui.link(format!("Follow {name}")).clicked() {
                        show_incident_target(view, feed, watch, target, 35.);
                    }
                } else {
                    let current = super::news::doing(data, frame, who);
                    if ui.link(format!("Follow the salt with {name}")).clicked() {
                        show_incident_target(view, feed, watch, target, 35.);
                    }
                    ui.label(format!("{name} {current}."));
                }
            } else if salt.story.status == Status::Waiting {
                if frame.minute < miss.retry_at {
                    ui.label(format!(
                        "Next collection is day {} at {}.",
                        miss.retry_at / 1440 + 1,
                        super::clock(miss.retry_at)
                    ));
                } else {
                    ui.label(
                    "The next collection window has opened. The scheduled load is still due.",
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
    });
}

fn step(ui: &mut egui::Ui, feed: &Feed, view: &mut View, watch: &mut Watch, event: &Event) {
    ui.horizontal_wrapped(|ui| {
        let name = &feed.data.people[event.actor].name;
        ui.weak(story_time(event.time, feed.view.minute));
        if ui
            .link(name)
            .on_hover_text("Follow this resident now")
            .clicked()
        {
            show_incident_target(view, feed, watch, Target::Resident(event.actor), 30.);
        }
        ui.label(&event.detail);
    });
}
