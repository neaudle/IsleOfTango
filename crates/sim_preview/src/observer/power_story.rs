//! The News card for the Relay Yard feeder outage. Every control goes
//! through `navigation::go`, so Back returns to the camera, resident and
//! panels the viewer had before.
use super::{Angle, Watch, clock, show_news_story, story_time};
use crate::{
    View,
    bridge::Feed,
    chronicle::Page,
    navigation::{self, Destination, Source},
};
use bevy_egui::egui;
use preview_story::incidents::{PowerStory, Status, power_story};

const GOLD: egui::Color32 = egui::Color32::from_rgb(255, 208, 114);
const MINT: egui::Color32 = egui::Color32::from_rgb(150, 226, 180);

/// The story as the frame has it: the record, the grid's present answer and
/// whoever is doing repair work right now.
pub(crate) fn read(feed: &Feed) -> Option<PowerStory<'_>> {
    let f = &feed.view;
    let worker = (0..f.poses.len()).find(|&i| f.reach_power.repair_activity(i).is_some());
    power_story(
        &f.events,
        f.reach_power.room_powered(sim_core::power::WORKSHOP),
        worker,
        f.minute,
    )
}

fn label(kind: &str) -> String {
    let mut c = kind.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

pub(super) fn show(ui: &mut egui::Ui, feed: &Feed, v: &mut View, watch: &mut Watch) -> bool {
    let Some(story) = read(feed) else {
        return false;
    };
    let (d, f) = (&feed.data, &feed.view);
    let outage = story.outage();
    let latest = story.latest();
    let site = &d.rooms[story.site].name;
    let workshop = &d.rooms[story.workshop].name;
    ui.push_id(("feeder outage", story.story.id), |ui| {
        ui.strong(match story.story.status {
            Status::Live => "Workshop feeder outage · repair under way",
            Status::Waiting => "Workshop feeder outage · waiting",
            Status::Resolved => "Workshop power restored",
        });
        // What the record says happened, kept apart from what is true now.
        ui.label(format!(
            "Then · {} at {site}: {}",
            story_time(outage.time, f.minute),
            outage.detail.split(". ").next().unwrap_or(&outage.detail)
        ));
        ui.horizontal_wrapped(|ui| {
            ui.weak("Steps:");
            for step in &story.steps {
                let who = d.people.get(step.actor).map_or("Someone", |p| &p.name);
                if ui
                    .small_button(format!("{} {}", label(&step.kind), clock(step.time)))
                    .on_hover_text(format!(
                        "{who}: {}\nOpen this step in the Log with what led to it and what came of it.",
                        step.detail
                    ))
                    .clicked()
                {
                    navigation::go(
                        v,
                        feed,
                        watch,
                        Destination::Chronicle(Page::Event(step.id)),
                        Source::Scene,
                    );
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for shift in &story.shifts {
                let who = d.people.get(shift.actor).map_or("Someone", |p| &p.name);
                if ui.link(format!("{who} changed shift")).clicked() {
                    navigation::go(v, feed, watch, Destination::Chronicle(Page::Event(shift.id)), Source::Scene);
                }
            }
        });
        if story.powered_now {
            ui.colored_label(
                MINT,
                format!("Now, {} · the {workshop} has power.", clock(f.minute)),
            );
        } else {
            ui.colored_label(
                GOLD,
                format!(
                    "Now, {} · the {workshop} is still dark. Latest: {}.",
                    clock(f.minute),
                    latest.kind
                ),
            );
        }
        crate::panel::observations::power(ui, feed, story.workshop);
        ui.horizontal_wrapped(|ui| {
            let mut picked = None;
            if ui
                .small_button(format!("Then · {site}"))
                .on_hover_text("Open the place where the feeder failed, as it is now. Nothing is replayed.")
                .clicked()
            {
                picked = Some((outage, Angle::Then(story.site)));
            }
            if ui
                .small_button(format!("Now · {workshop}"))
                .on_hover_text("Open the room that lost power, as it is now.")
                .clicked()
            {
                picked = Some((latest, Angle::Then(story.workshop)));
            }
            if let (Status::Live, Some(preview_story::incidents::Target::Resident(who))) =
                (story.story.status, story.story.target)
                && ui
                    .small_button(format!("Live · follow {}", d.people[who].name))
                    .clicked()
            {
                picked = Some((latest, Angle::Now(who)));
            }
            if let Some((event, angle)) = picked {
                show_news_story(v, feed, watch, event, angle);
            }
            if ui
                .small_button("Trace the cause in the Log")
                .on_hover_text("Open the latest step in the Log and follow its causes back to the outage.")
                .clicked()
            {
                navigation::go(
                    v,
                    feed,
                    watch,
                    Destination::Chronicle(Page::Event(latest.id)),
                    Source::Scene,
                );
            }
        });
    });
    ui.separator();
    true
}

#[cfg(test)]
mod tests {
    use crate::{
        bridge::Frame,
        chronicle::search::{Link, Record, because},
    };
    use sim_core::{Sim, causes::Why, power};

    #[test]
    fn changed_shift_opens_the_same_typed_chronicle_trace_after_save() {
        let mut sim = Sim::reach_repair_scene(42, true);
        sim.advance(power::REPAIR_SCENE_MINUTE);
        let trace = |sim: &Sim| {
            let frame = Frame::read(sim, 0);
            let story = super::power_story(&frame.events, true, None, frame.minute).unwrap();
            let shift = story.shifts.first().expect("a changed shift");
            let record = Record::new(&frame.chronicle, &frame.events);
            assert!(record.hit(shift.id).is_some());
            let causes = record.causes(shift.id).unwrap();
            let outage = story.outage().id;
            let cause = causes
                .iter()
                .find_map(|link| match link {
                    Link::Kept(hit, cause)
                        if hit.event == outage && cause.why == Why::Disrupted =>
                    {
                        Some(cause)
                    }
                    _ => None,
                })
                .expect("the changed shift links to the kept outage");
            assert_eq!(
                because(&sim.state().data, cause).as_deref(),
                Some("A service stopped, at the Workshop")
            );
            (shift.id, outage)
        };
        let before = trace(&sim);
        let bytes = serde_json::to_vec(&sim.save_view()).unwrap();
        let (state, agents) = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(trace(&Sim::restore(state, agents).unwrap()), before);
    }
}
