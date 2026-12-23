use bevy::prelude::*;
use std::collections::HashSet;

use crate::{bridge::Feed, gait, scene};

#[derive(Clone, Copy)]
pub(super) enum Cue {
    Earth = 1,
    Floor,
    Door,
    Bench,
    Skiff,
}

struct Source {
    cue: Cue,
    at: Vec3,
    room: Option<usize>,
}

#[derive(Default, Clone, Copy)]
struct Resident {
    foot: Option<bool>,
    bench: Option<(crate::workbenches::Trade, f32)>,
    underway: bool,
}

#[derive(Default, Resource)]
pub(crate) struct Actions {
    enabled: bool,
    residents: Vec<Resident>,
    doors: HashSet<usize>,
    previous_doors: HashSet<usize>,
    sources: Vec<Source>,
}

impl Actions {
    pub(crate) fn begin(&mut self, enabled: bool, count: usize) {
        self.enabled = enabled;
        self.sources.clear();
        std::mem::swap(&mut self.doors, &mut self.previous_doors);
        self.doors.clear();
        if enabled {
            self.residents.resize(count, Resident::default());
        } else {
            self.residents.clear();
        }
    }

    pub(crate) fn door(&mut self, room: usize, at: Vec3) {
        if self.enabled && self.doors.insert(room) && !self.previous_doors.contains(&room) {
            self.sources.push(Source {
                cue: Cue::Door,
                at,
                room: None,
            });
        }
    }

    pub(crate) fn resident(
        &mut self,
        feed: &Feed,
        index: usize,
        at: Vec3,
        walking: bool,
        visibility: Visibility,
        stride: gait::Frame,
    ) {
        if !self.enabled {
            return;
        }
        let pose = &feed.view.poses[index];
        let underway = pose.voyage.is_some_and(|voyage| voyage.underway());
        let on_foot = walking
            && visibility != Visibility::Hidden
            && pose.swim.is_none()
            && pose.voyage.is_none()
            && feed.fleet.passenger(index).is_none()
            && feed.data.people[index].machine.is_none();
        let foot = on_foot.then_some(stride.phase >= 0.5);
        let bench = pose
            .bench
            .filter(|_| !walking && visibility != Visibility::Hidden)
            .map(|trade| {
                (
                    trade,
                    crate::workbenches::arm(trade, 1., feed.view.visual_time() as f32),
                )
            });
        let previous = std::mem::replace(
            &mut self.residents[index],
            Resident {
                foot,
                bench,
                underway,
            },
        );
        let cue = if underway && !previous.underway {
            Cue::Skiff
        } else if bench
            .zip(previous.bench)
            .is_some_and(|((trade, angle), (last_trade, last))| {
                let contact = match trade {
                    crate::workbenches::Trade::NetLoft | crate::workbenches::Trade::ShedNet => {
                        -2.05
                    }
                    crate::workbenches::Trade::CableStand => -1.2,
                };
                trade == last_trade && last < contact && angle >= contact
            })
        {
            Cue::Bench
        } else if foot
            .zip(previous.foot)
            .is_some_and(|(foot, last)| foot != last)
        {
            Cue::Earth
        } else {
            return;
        };
        let room = [pose.room, pose.target].into_iter().find(|&id| {
            let r = &feed.data.rooms[id];
            let local = scene::facing(&feed.data, id).inverse() * (at - scene::center(r));
            !r.outdoor
                && local.x.abs() < r.width as f32 / 2.
                && local.z.abs() < r.depth as f32 / 2.
                && local.y.abs() < 2.
        });
        let cue = if matches!(cue, Cue::Earth) && room.is_some() {
            Cue::Floor
        } else {
            cue
        };
        self.sources.push(Source { cue, at, room });
    }

    pub(super) fn strongest(&self, listener: Vec3, room: Option<usize>) -> Option<(Cue, f32)> {
        self.sources
            .iter()
            .filter_map(|source| {
                let gain = level(listener.distance(source.at), room, source.room);
                (gain > 0.).then_some((source.cue, gain))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }
}

fn level(distance: f32, listener: Option<usize>, source: Option<usize>) -> f32 {
    let shelter = if listener == source { 1. } else { 0.23 };
    shelter * (1. - distance / 22.).clamp(0., 1.).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_door_cue_per_crossing_and_quiet_across_walls() {
        let mut actions = Actions::default();
        actions.begin(true, 0);
        actions.door(1, Vec3::ZERO);
        actions.door(1, Vec3::ZERO);
        assert_eq!(actions.sources.len(), 1);
        let (_, outside) = actions.strongest(Vec3::ZERO, None).unwrap();
        let (_, inside) = actions.strongest(Vec3::ZERO, Some(1)).unwrap();
        assert!(inside < outside / 4.);
        assert!(actions.strongest(Vec3::X * 22., None).is_none());
        actions.begin(true, 0);
        actions.door(1, Vec3::ZERO);
        assert!(actions.sources.is_empty());
        actions.begin(true, 0);
        actions.begin(true, 0);
        actions.door(1, Vec3::ZERO);
        assert_eq!(actions.sources.len(), 1);
    }
}
