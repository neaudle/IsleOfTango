//! The spirit borrows a camera anchor and follows the same live records as the Inspector.
use crate::{View, bridge::Feed, finder::Target, navigation, observer::Watch};
use bevy::prelude::*;
use bevy_egui::egui;
use sim_core::power;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Subject {
    Resident(usize),
    Generator,
}

impl Subject {
    pub fn anchor(self, feed: &Feed) -> Option<Vec3> {
        match self {
            Self::Resident(id) => {
                let person = feed.data.people.get(id)?;
                feed.view.poses.get(id)?;
                if !person.is_active() {
                    return None;
                }
                let height = if person.machine.is_some() {
                    2.1
                } else if person.age < 13 {
                    0.95
                } else {
                    1.55
                };
                Some(crate::location(feed, id) + Vec3::Y * height)
            }
            Self::Generator => {
                crate::power::plant(feed).map(|base| base + Vec3::Y * crate::power::HOUSING_HEIGHT)
            }
        }
    }

    pub fn room(self, feed: &Feed) -> Option<usize> {
        match self {
            Self::Resident(id) => Some(feed.view.poses.get(id)?.room),
            Self::Generator => feed
                .data
                .rooms
                .iter()
                .position(|room| room.key == power::SITE),
        }
    }

    pub fn inspector(self, feed: &Feed) -> Target {
        match self {
            Self::Resident(id) => Target::Resident(id),
            Self::Generator => {
                Target::Place(self.room(feed).expect("a generator has a relay yard"))
            }
        }
    }

    pub fn opening(self, feed: &Feed) -> (f32, f32, f32) {
        match self {
            Self::Resident(id) => {
                let (_, heading, _) = crate::sample_pose(feed, id);
                let facing = heading.map_or(feed.data.yaw(feed.view.poses[id].room), |heading| {
                    std::f64::consts::FRAC_PI_2 - heading
                });
                (facing as f32 + std::f32::consts::PI + 0.35, 0.24, 2.8)
            }
            // The lamp and the grille share this side of the existing housing.
            Self::Generator => (0.35, 0.23, 7.),
        }
    }
}

pub(crate) fn entry(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut Watch,
    subject: Subject,
) {
    if v.embodiment.is_none()
        && subject.anchor(feed).is_some()
        && ui
            .button(match subject {
                Subject::Generator => "Inhabit generator",
                Subject::Resident(_) => "Inhabit resident",
            })
            .clicked()
    {
        navigation::embody(v, feed, watch, subject);
    }
}

pub(crate) fn toolbar(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut Watch) {
    let Some(active) = &v.embodiment else { return };
    let subject = active.subject;
    let name = match subject {
        Subject::Resident(id) => feed
            .data
            .people
            .get(id)
            .map_or("Resident", |person| person.name.as_str()),
        Subject::Generator => power::NAME,
    };
    use crate::icons::{self, Icon};
    if icons::rail(ui, Icon::Spiral, "Subject details", name, false).clicked() {
        navigation::go(
            v,
            feed,
            watch,
            navigation::Destination::Inspect(subject.inspector(feed)),
            navigation::Source::Scene,
        );
    }
    if icons::rail(
        ui,
        Icon::Spirit,
        "Leave embodiment",
        "Esc or C to leave. Q/E and Up/Down to orbit, scroll to zoom.",
        true,
    )
    .clicked()
    {
        navigation::leave(v, feed, watch);
    }
}

pub(crate) fn related(v: &mut View, feed: &Feed, watch: &mut Watch, target: Target) {
    navigation::go(
        v,
        feed,
        watch,
        navigation::Destination::Inspect(target),
        navigation::Source::Scene,
    );
}

pub(crate) fn generator(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut Watch) {
    let grid = &feed.view.reach_power;
    ui.strong(if grid.supply() == 0 {
        "Pilot lamp dark · generator stopped"
    } else if grid.workshop_isolated() {
        "Pilot lamp lit · Workshop feeder isolated"
    } else {
        "Pilot lamp lit · generator running"
    });
    for (key, _) in power::FEEDERS {
        if let Some(id) = feed.data.rooms.iter().position(|room| room.key == key) {
            ui.horizontal_wrapped(|ui| {
                if ui.link(&feed.data.rooms[id].name).clicked() {
                    related(v, feed, watch, Target::Place(id));
                }
                ui.label(grid.room_service(key).label());
            });
        }
    }
    if let Some((worker, activity)) = crate::power::repair(&feed.view) {
        ui.horizontal_wrapped(|ui| {
            if ui.link(&feed.data.people[worker].name).clicked() {
                related(v, feed, watch, Target::Resident(worker));
            }
            ui.label(activity);
        });
    }
}
