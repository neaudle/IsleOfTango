//! Recent readings from published Preview frames, shared across panels.
use super::*;
use std::collections::{HashMap, VecDeque};

const WINDOW: u64 = 1440;
const INTERVAL: u64 = 15;

struct Sample {
    minute: u64,
    traveling: Vec<Option<bool>>,
    service: [sim_core::power::Service; sim_core::power::FEEDERS.len()],
    riders: HashMap<usize, usize>,
}

#[derive(Default)]
pub(crate) struct History(VecDeque<Sample>);

impl History {
    pub(crate) fn observe(
        &mut self,
        d: &sim_core::Content,
        frame: &bridge::Frame,
        fleet: &ferry::Fleet,
    ) {
        let minute = frame.minute;
        if self.0.back().is_some_and(|last| minute < last.minute) {
            self.0.clear();
        }
        if self
            .0
            .back()
            .is_some_and(|last| minute - last.minute < INTERVAL)
        {
            return;
        }
        self.0.retain(|sample| minute - sample.minute <= WINDOW);
        let mut riders = HashMap::new();
        for sailing in fleet.live.values() {
            *riders.entry(sailing.id.service).or_default() += sailing.riders.len();
        }
        self.0.push_back(Sample {
            minute,
            traveling: d
                .people
                .iter()
                .zip(&frame.poses)
                .map(|(person, pose)| person.is_active().then_some(pose.act == Act::Travel))
                .collect(),
            service: sim_core::power::FEEDERS.map(|(key, _)| frame.reach_power.room_service(key)),
            riders,
        });
    }
}

/// Draw observations as points. Intervening changes can happen between frames.
pub(crate) fn chart(
    ui: &mut egui::Ui,
    now: u64,
    current: &str,
    unit: &str,
    points: impl Iterator<Item = (u64, usize)>,
) {
    ui.label(current);
    ui.weak("Preview observations · last 24 island hours · at least 15 min apart");
    let start = now.saturating_sub(WINDOW);
    let points: Vec<_> = points
        .filter(|&(minute, _)| (start..=now).contains(&minute))
        .collect();
    let Some(&(_, peak)) = points.iter().max_by_key(|(_, value)| *value) else {
        ui.weak("No observations for this subject yet.");
        return;
    };
    if points.len() == 1 {
        ui.weak("One observation so far. Let the island run to see changes.");
    }
    let top = peak.max(1);
    ui.weak(format!("0–{top} {unit}"));
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.), egui::Sense::hover());
    let plot = rect.shrink(4.);
    let painter = ui.painter_at(rect);
    for (minute, value) in points {
        let x = (minute - start) as f32 / (now - start).max(1) as f32;
        let y = value as f32 / top as f32;
        painter.circle_filled(
            pos2(
                plot.left() + x * plot.width(),
                plot.bottom() - y * plot.height(),
            ),
            2.5,
            MINT,
        );
    }
    ui.horizontal_wrapped(|ui| {
        for minute in [start, now] {
            ui.weak(format!("Day {} {}", minute / 1440 + 1, time_of_day(minute)));
        }
    });
}

pub(super) fn resident(ui: &mut egui::Ui, feed: &Feed, id: usize) {
    let Some(pose) = feed.view.poses.get(id) else {
        return;
    };
    ui.collapsing("Resident travel", |ui| {
        chart(
            ui,
            feed.view.minute,
            if pose.act == Act::Travel {
                "Now · Traveling"
            } else {
                "Now · Not traveling"
            },
            "travel state (0 other activity, 1 traveling)",
            feed.observations.0.iter().filter_map(|sample| {
                Some((sample.minute, usize::from((*sample.traveling.get(id)?)?)))
            }),
        );
    });
}

pub(crate) fn power(ui: &mut egui::Ui, feed: &Feed, room: usize) {
    let place = &feed.data.rooms[room];
    let Some(index) = sim_core::power::FEEDERS
        .iter()
        .position(|&(key, _)| key == place.key)
    else {
        return;
    };
    ui.push_id(room, |ui| {
        ui.collapsing(format!("{} feeder power", place.name), |ui| {
            chart(
                ui,
                feed.view.minute,
                &format!(
                    "Now · {}",
                    feed.view.reach_power.room_service(&place.key).label()
                ),
                "Feeder service (0 blackout, 1 brownout, 2 normal)",
                feed.observations.0.iter().map(|sample| {
                    use sim_core::power::Service;
                    let level = match sample.service[index] {
                        Service::Unavailable => 0,
                        Service::Reduced => 1,
                        Service::Normal => 2,
                    };
                    (sample.minute, level)
                }),
            );
        });
    });
}

pub(super) fn ferry(ui: &mut egui::Ui, feed: &Feed, service: usize, aboard: usize) {
    ui.push_id(service, |ui| {
        ui.collapsing("Route passenger history", |ui| {
            chart(
                ui,
                feed.view.minute,
                &format!("Now · {aboard} passengers crossing"),
                "passengers crossing",
                feed.observations.0.iter().map(|sample| {
                    (
                        sample.minute,
                        sample.riders.get(&service).copied().unwrap_or(0),
                    )
                }),
            );
        });
    });
}
