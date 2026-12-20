//! A small stack of explicit camera jumps. This is not simulation history.
use crate::{
    View,
    bridge::{Cmd, Feed},
    ferry::Crossing,
    observer::Watch,
};
use bevy::prelude::Vec3;
use std::collections::VecDeque;

const LIMIT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stop {
    aim: Vec3,
    focus: Vec3,
    zoom: f32,
    span: f32,
    yaw: f32,
    tilt: f32,
    selected: usize,
    room: Option<usize>,
    peek: Option<crate::finder::Target>,
    ferry: Option<Crossing>,
    follow: bool,
    inspect: bool,
    atlas: bool,
    floor: usize,
    roofs: bool,
    cut: bool,
}

impl Stop {
    fn read(v: &View) -> Self {
        Self {
            aim: v.aim,
            focus: v.focus,
            zoom: v.zoom,
            span: v.span,
            yaw: v.yaw,
            tilt: v.tilt,
            selected: v.selected,
            room: v.room,
            peek: v.peek,
            ferry: v.ferry,
            follow: v.follow,
            inspect: v.inspect,
            atlas: v.atlas,
            floor: v.floor,
            roofs: v.roofs,
            cut: v.cut,
        }
    }

    fn restore(self, v: &mut View, people: usize, rooms: usize, live: impl Fn(Crossing) -> bool) {
        let has_resident = self.selected < people;
        v.selected = if has_resident { self.selected } else { 0 };
        v.room = self.room.filter(|&id| id < rooms);
        v.peek = self.peek.filter(|target| match *target {
            crate::finder::Target::Resident(id) => id < people,
            crate::finder::Target::Place(id) => id < rooms,
        });
        v.ferry = self.ferry.filter(|&trip| live(trip));
        // An ended sailing falls back to its saved resident. A deleted room or
        // unavailable resident leaves a free camera at the saved location.
        v.follow = self.follow && (v.ferry.is_some() || has_resident);
        v.inspect = self.inspect
            && (v.room.is_some() || (self.room.is_none() && (has_resident || v.ferry.is_some())));
        v.atlas = self.atlas;
        v.aim = self.aim;
        v.focus = self.focus;
        v.zoom = self.zoom;
        v.span = self.span;
        v.yaw = self.yaw;
        v.tilt = self.tilt;
        v.floor = self.floor;
        v.roofs = self.roofs;
        v.cut = self.cut;
    }
}

pub(crate) fn remember(v: &mut View) {
    let stop = Stop::read(v);
    push(&mut v.navigation, stop);
}

fn push(stops: &mut VecDeque<Stop>, stop: Stop) {
    if stops.back() == Some(&stop) {
        return;
    }
    if stops.len() == LIMIT {
        stops.pop_front();
    }
    stops.push_back(stop);
}

pub(crate) fn back(v: &mut View, feed: &Feed, watch: &mut Watch) -> bool {
    let Some(stop) = v.navigation.pop_back() else {
        return false;
    };
    stop.restore(
        v,
        feed.view.poses.len().min(feed.data.people.len()),
        feed.data.rooms.len(),
        |trip| feed.fleet.live.contains_key(&trip),
    );
    watch.auto = false; // do not immediately replace the requested view with a News cut
    if !feed.view.poses.is_empty() && v.inspect {
        let id = v
            .peek
            .and_then(crate::finder::Target::resident)
            .unwrap_or(v.selected);
        let _ = feed.input.try_send(Cmd::Select(id));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_back_restores_camera_and_manual_follow_not_news_or_layout() {
        let mut v = View {
            selected: 7,
            follow: true,
            inspect: true,
            floor: 0,
            roofs: false,
            aim: Vec3::new(10., 2., 1.),
            zoom: 25.,
            yaw: 1.2,
            ..View::default()
        };
        let before = Stop::read(&v);
        remember(&mut v);
        v.room = Some(3);
        v.follow = false;
        v.aim = Vec3::ZERO;
        v.quiet_ui = true;
        v.event = Some(42);
        v.navigation
            .pop_back()
            .unwrap()
            .restore(&mut v, 9, 4, |_| false);
        assert_eq!(Stop::read(&v), before);
        assert!(v.quiet_ui);
        assert_eq!(v.event, Some(42));
        assert!(v.navigation.is_empty());
    }

    #[test]
    fn view_back_is_bounded_and_missing_targets_leave_the_saved_camera() {
        let mut v = View::default();
        for i in 0..=LIMIT + 2 {
            v.aim.x = i as f32;
            remember(&mut v);
        }
        remember(&mut v);
        assert_eq!(v.navigation.len(), LIMIT);
        assert_eq!(v.navigation.front().unwrap().aim.x, 3.);
        v.selected = 200;
        v.room = Some(100);
        v.inspect = true;
        let missing = Stop::read(&v);
        missing.restore(&mut v, 4, 10, |_| false);
        assert_eq!(v.aim, missing.aim);
        assert_eq!(v.room, None);
        assert!(!v.inspect);
        assert!(!v.follow);
    }

    #[test]
    fn view_back_to_an_ended_ferry_follows_the_saved_rider() {
        let mut v = View {
            selected: 4,
            follow: true,
            inspect: true,
            ferry: Some(Crossing {
                service: 0,
                from: 2,
                to: 3,
                start: 100,
                end: 103,
            }),
            ..View::default()
        };
        Stop::read(&v).restore(&mut v, 8, 10, |_| false);
        assert!(v.ferry.is_none());
        assert!(v.follow && v.inspect);
        assert_eq!(v.selected, 4);
    }
}
