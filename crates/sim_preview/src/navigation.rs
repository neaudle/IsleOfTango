//! Bounded history of explicit jumps through the live Preview.
use crate::{
    View,
    bridge::{Cmd, Feed},
    chronicle::Page,
    ferry::Crossing,
    finder::{Finder, Target},
    observer::{PanelContext, Watch},
    panel,
};
use bevy::prelude::Vec3;
use std::{collections::VecDeque, sync::Arc};

const LIMIT: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stop {
    aim: Vec3,
    focus: Vec3,
    zoom: f32,
    span: f32,
    yaw: f32,
    tilt: f32,
    selected: usize,
    room: Option<usize>,
    fridge: Option<usize>,
    peek: Option<crate::finder::Target>,
    peek_ferry: Option<Crossing>,
    ferry: Option<Crossing>,
    follow: bool,
    inspect: bool,
    atlas: bool,
    show_upper: bool,
    roofs: bool,
    cut: bool,
    quiet_ui: bool,
    finder: Finder,
    panels: Option<PanelContext>,
    embodiment: Option<Embodiment>,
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
            fridge: v.fridge,
            peek: v.peek,
            peek_ferry: v.peek_ferry,
            ferry: v.ferry,
            follow: v.follow,
            inspect: v.inspect,
            atlas: v.atlas,
            show_upper: v.show_upper,
            roofs: v.roofs,
            cut: v.cut,
            quiet_ui: v.quiet_ui,
            finder: v.finder.clone(),
            panels: None,
            embodiment: v.embodiment.clone(),
        }
    }

    fn restore(self, v: &mut View, people: usize, rooms: usize, live: impl Fn(Crossing) -> bool) {
        let has_resident = self.selected < people;
        v.selected = if has_resident { self.selected } else { 0 };
        v.fridge = self.fridge.filter(|&id| id < rooms);
        v.room = self.room.filter(|&id| id < rooms);
        v.peek = self.peek.filter(|target| match *target {
            crate::finder::Target::Resident(id) => id < people,
            crate::finder::Target::Place(id) => id < rooms,
        });
        v.ferry = self.ferry.filter(|&trip| live(trip));
        v.peek_ferry = self.peek_ferry.filter(|&trip| live(trip));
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
        v.story_room = None;
        v.show_upper = self.show_upper;
        v.roofs = self.roofs;
        v.cut = self.cut;
        v.quiet_ui = self.quiet_ui;
        v.finder = self.finder;
        v.embodiment = self.embodiment;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Embodiment {
    pub subject: crate::spirit::Subject,
    // Keep the entry view even if an extended visit fills Back's bounded history.
    origin: Arc<Stop>,
}

pub(crate) fn embody(
    v: &mut View,
    feed: &Feed,
    watch: &mut Watch,
    subject: crate::spirit::Subject,
) -> bool {
    if v.embodiment.is_some() {
        return false;
    }
    let Some(at) = subject.anchor(feed) else {
        return false;
    };
    v.forward.clear();
    let origin = snapshot(v, watch);
    watch.stop_tour(v);
    v.fridge = None;
    v.embodiment = Some(Embodiment {
        subject,
        origin: Arc::new(origin),
    });
    v.follow = false;
    v.room = None;
    v.ferry = None;
    v.atlas = false;
    v.finder.open = false;
    v.quiet_ui = false;
    v.show_upper = true;
    v.cut = true;
    v.aim = at;
    v.focus = at;
    (v.yaw, v.tilt, v.zoom) = subject.opening(feed);
    v.span = v.zoom;
    inspect_target(v, feed, subject.inspector(feed));
    true
}

pub(crate) fn leave(v: &mut View, feed: &Feed, watch: &mut Watch) -> bool {
    let Some(embodiment) = v.embodiment.take() else {
        return false;
    };
    v.forward.clear();
    v.navigation.retain(|stop| {
        stop.embodiment
            .as_ref()
            .is_none_or(|prior| !Arc::ptr_eq(&prior.origin, &embodiment.origin))
    });
    restore((*embodiment.origin).clone(), v, feed, watch);
    true
}

fn relinquish_if_reframed(v: &mut View, before: &Stop) {
    if before.embodiment.is_some()
        && (v.aim != before.aim
            || v.focus != before.focus
            || v.zoom != before.zoom
            || v.yaw != before.yaw
            || v.tilt != before.tilt
            || v.room != before.room
            || v.follow != before.follow
            || v.ferry != before.ferry
            || v.atlas != before.atlas)
    {
        v.embodiment = None;
    }
}

pub(crate) enum Source {
    Scene,
    Find,
    WatchActivity,
    Chronicle,
    Chart,
}

pub(crate) enum Destination {
    Inspect(Target),
    InspectFerry(Crossing),
    LocateResident(usize),
    Follow(usize, Option<f32>),
    Room(usize, f32),
    Waterfall(crate::falls::Site),
    Chronicle(Page),
    ChronicleSearch(String),
}

pub(crate) fn go(
    v: &mut View,
    feed: &Feed,
    watch: &mut Watch,
    target: Destination,
    source: Source,
) {
    let people = feed.data.people.len().min(feed.view.poses.len());
    let subject = match &target {
        Destination::Inspect(target) => Some(*target),
        Destination::LocateResident(id) | Destination::Follow(id, _) => Some(Target::Resident(*id)),
        Destination::Room(id, _) => Some(Target::Place(*id)),
        Destination::InspectFerry(_)
        | Destination::Waterfall(_)
        | Destination::Chronicle(_)
        | Destination::ChronicleSearch(_) => None,
    };
    if subject.is_some_and(|subject| match subject {
        Target::Resident(id) => id >= people,
        Target::Place(id) => id >= feed.data.rooms.len(),
    }) {
        return;
    }

    let inspect = matches!(
        target,
        Destination::Inspect(_) | Destination::InspectFerry(_)
    );
    // Changing the subject in an open inspector is still the same visit.
    if inspect && matches!(source, Source::Scene) && v.inspect && v.fridge.is_none() {
        show(v, feed, watch, target);
        v.forward.clear();
        return;
    }
    let auto = watch.auto;
    jump(v, watch, |v, watch| {
        v.fridge = None;
        let watching = match source {
            Source::Find => {
                v.finder.open = false;
                v.quiet_ui = false;
                matches!(
                    target,
                    Destination::LocateResident(_) | Destination::Room(..)
                    | Destination::Waterfall(_) | Destination::Follow(..)
                )
            }
            Source::WatchActivity => true,
            Source::Chronicle => {
                watch.chronicle.open = false;
                true
            }
            Source::Chart => {
                v.atlas = false;
                false
            }
            _ => false,
        };
        if watching {
            watch.stop_tour(v);
        }
        let followed = match &target {
            Destination::Follow(id, _) => Some(*id),
            _ => None,
        };
        show(v, feed, watch, target);
        if watching {
            v.inspect = false;
            v.atlas = false;
        }
        // "Watch now" is a story shot, not a map pin: stand where a film
        // would, close on the person and what they are doing.
        if matches!(source, Source::WatchActivity)
            && let Some(id) = followed
            && v.follow
            && feed.view.poses[id].voyage.is_none()
            && feed.fleet.passenger(id).is_none()
        {
            crate::observer::lens::person(feed, id, 0).cut(v, true);
            // Following keeps its own aim on the person; only the angle and
            // distance are the film's.
            let mut at = crate::location(feed, id);
            at.y += if feed.data.people[id].machine.is_some() { 5.6 } else { 1. };
            v.aim = at;
            v.focus = at;
            open_interior(v, &feed.data, feed.view.poses[id].room);
        }
    });
    if inspect {
        watch.auto = auto;
    }
}

/// Stand where a film would for `id` in the frame on screen, without
/// adding a stop to Back: the next scene of a story being shown again.
pub(crate) fn film(v: &mut View, feed: &Feed, id: usize) {
    film_beat(v, feed, id, 0);
}

/// The opening shot of a scene between `id` and `other`: across the two
/// when they are within a few steps of each other, else `id` alone.
pub(crate) fn film_pair(v: &mut View, feed: &Feed, id: usize, other: Option<usize>) {
    film(v, feed, id);
    let people = feed.view.poses.len().min(feed.data.people.len());
    let Some(other) = other.filter(|&other| other < people && id < people && other != id) else { return };
    let (a, b) = (&feed.view.poses[id], &feed.view.poses[other]);
    let near = a.room == b.room && crate::location(feed, id).distance(crate::location(feed, other)) < 9.;
    if near
        && a.voyage.is_none()
        && feed.fleet.passenger(id).is_none()
        && let Some(shot) = crate::observer::lens::pair(feed, id, other)
    {
        let aim = v.aim;
        shot.cut(v, true);
        // Following keeps its own aim on the person.
        v.aim = aim;
        v.focus = aim;
    }
}

/// Close on `id` as they speak or listen to `other`, from the side their
/// face is turned to.
pub(crate) fn film_face(v: &mut View, feed: &Feed, id: usize, other: Option<usize>) {
    film_beat(v, feed, id, 1);
    let people = feed.view.poses.len().min(feed.data.people.len());
    if id < people
        && feed.view.poses[id].voyage.is_none()
        && feed.fleet.passenger(id).is_none()
        && let Some(shot) = other
            .filter(|&other| other < people && other != id)
            .and_then(|other| crate::observer::lens::toward(feed, id, other))
    {
        let aim = v.aim;
        shot.cut(v, false);
        v.aim = aim;
        v.focus = aim;
    }
}

/// The same, for a later shot of the scene: an odd `beat` comes in close
/// on the face, as a film cuts to whoever is speaking or listening. Only
/// the first shot of a scene opens wide on the place.
pub(crate) fn film_beat(v: &mut View, feed: &Feed, id: usize, beat: u8) {
    if id >= feed.view.poses.len().min(feed.data.people.len()) {
        return;
    }
    panel::select_resident(v, feed, id);
    v.follow = true;
    v.inspect = false;
    v.atlas = false;
    v.fridge = None;
    if feed.view.poses[id].voyage.is_none() && feed.fleet.passenger(id).is_none() {
        crate::observer::lens::person(feed, id, beat).cut(v, beat == 0);
        let mut at = crate::location(feed, id);
        at.y += if feed.data.people[id].machine.is_some() { 5.6 } else { 1. };
        v.aim = at;
        v.focus = at;
        open_interior(v, &feed.data, feed.view.poses[id].room);
    }
}

pub(crate) fn open_interior(v: &mut View, data: &sim_core::Content, room: usize) {
    let r = &data.rooms[room];
    if !r.outdoor && r.building != "outside" {
        v.cut = true;
        if r.z > 0. {
            v.show_upper = true;
        } else if data.rooms.iter().any(|other| other.z > 0.
            && other.town == r.town && other.building == r.building) {
            v.show_upper = false;
        }
    }
}

pub(crate) fn inspect_target(v: &mut View, feed: &Feed, target: Target) {
    let room = match target {
        Target::Place(j) => Some(j),
        Target::Resident(i) => feed.view.poses.get(i).map(|p| p.room),
    };
    if let Some(j) = room {
        open_interior(v, &feed.data, j);
    }
    v.peek = Some(target);
    v.peek_ferry = None;
    v.inspect = true;
    if let Target::Resident(id) = target {
        if !v.follow && v.embodiment.is_none() {
            v.selected = id;
        }
        let _ = feed.input.try_send(Cmd::Select(id));
    }
}

fn show(v: &mut View, feed: &Feed, watch: &mut Watch, target: Destination) {
    match target {
        Destination::Inspect(target) => inspect_target(v, feed, target),
        Destination::InspectFerry(id) => {
            v.peek = None;
            v.peek_ferry = Some(id);
            v.inspect = true;
        }
        Destination::LocateResident(id) => {
            panel::select_resident(v, feed, id);
            panel::focus(v, crate::location(feed, id), 32.);
        }
        Destination::Follow(id, zoom) => {
            panel::select_resident(v, feed, id);
            v.follow = feed.data.people[id].is_active();
            if v.follow {
                v.zoom = zoom.unwrap_or_else(|| v.zoom.min(38.));
            }
        }
        Destination::Room(id, zoom) => panel::show_room(v, feed, id, Some(zoom)),
        Destination::Waterfall(site) => {
            v.follow = false;
            v.ferry = None;
            v.room = None;
            v.peek = None;
            v.inspect = false;
            v.atlas = false;
            site.frame(v, 60.);
        }
        Destination::ChronicleSearch(text) => {
            v.quiet_ui = false;
            watch.chronicle.open_search(&text);
        }
        Destination::Chronicle(page) => {
            v.quiet_ui = false;
            watch.chronicle.open_page(page);
        }
    }
}

pub(crate) fn jump(v: &mut View, watch: &mut Watch, apply: impl FnOnce(&mut View, &mut Watch)) {
    let before = snapshot(v, watch);
    apply(v, watch);
    relinquish_if_reframed(v, &before);
    if before != snapshot(v, watch) {
        v.forward.clear();
        push(&mut v.navigation, before);
        watch.auto = false;
    }
}

pub(crate) fn change_camera(v: &mut View, apply: impl FnOnce(&mut View)) {
    let before = Stop::read(v);
    apply(v);
    relinquish_if_reframed(v, &before);
    if before != Stop::read(v) {
        v.forward.clear();
        push(&mut v.navigation, before);
    }
}

/// Keep the view and the open pages as they are now for Back, whatever
/// comes next.
pub(crate) fn mark(v: &mut View, watch: &Watch) {
    v.forward.clear();
    let stop = snapshot(v, watch);
    push(&mut v.navigation, stop);
}

pub(crate) fn remember(v: &mut View) {
    v.forward.clear();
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
    if let Some(active) = &v.embodiment
        && !v
            .navigation
            .back()
            .and_then(|stop| stop.embodiment.as_ref())
            .is_some_and(|prior| Arc::ptr_eq(&prior.origin, &active.origin))
    {
        // Entry has a dedicated origin outside the bounded history. At
        // this boundary there are no more stops within the visit to undo.
        let origin = (*active.origin).clone();
        let current = snapshot(v, watch);
        push(&mut v.forward, current);
        restore(origin, v, feed, watch);
        return true;
    }
    let Some(stop) = v.navigation.pop_back() else {
        return false;
    };
    let current = snapshot(v, watch);
    push(&mut v.forward, current);
    restore(stop, v, feed, watch);
    true
}

fn snapshot(v: &View, watch: &Watch) -> Stop {
    let mut stop = Stop::read(v);
    stop.panels = Some(watch.panel_context());
    stop
}

pub(crate) fn forward(v: &mut View, feed: &Feed, watch: &mut Watch) -> bool {
    while let Some(stop) = v.forward.pop_back() {
        if let Some(active) = &stop.embodiment
            && active.subject.anchor(feed).is_none()
        {
            continue;
        }
        // Re-entering a visit already carries its origin. Pushing it
        // again would leave a duplicate stop after exiting the visit.
        if stop.embodiment.is_none() || v.embodiment.is_some() {
            let current = snapshot(v, watch);
            push(&mut v.navigation, current);
        }
        restore(stop, v, feed, watch);
        return true;
    }
    false
}

fn restore(mut stop: Stop, v: &mut View, feed: &Feed, watch: &mut Watch) {
    if let Some(context) = stop.panels.take() {
        watch.restore_panels(context);
    }
    stop.restore(
        v,
        feed.view.poses.len().min(feed.data.people.len()),
        feed.data.rooms.len(),
        |trip| feed.fleet.live.contains_key(&trip),
    );
    if let Some(active) = &v.embodiment
        && active.subject.anchor(feed).is_none()
    {
        leave(v, feed, watch);
        return;
    }
    watch.auto = false; // do not immediately replace the requested view with a News cut
    if !feed.view.poses.is_empty() {
        let id = v
            .peek
            .and_then(crate::finder::Target::resident)
            .unwrap_or(v.selected);
        let _ = feed.input.try_send(Cmd::Select(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> (View, Feed, Watch) {
        let sim = sim_core::Sim::reach_power_scene(1, false);
        let feed = Feed::from_sim(1, sim, sim_core::power::SCENE_MINUTE);
        (View::default(), feed, Watch::default())
    }

    #[test]
    fn tour_opens_the_filmed_room_and_back_restores_the_inspection() {
        let (mut v, feed, mut watch) = scene();
        let d = &feed.data;
        let house = d.rooms.iter().position(|r| r.key == "light-cottage").unwrap();
        let selected = feed.view.poses.iter().position(|p| p.room != house).unwrap();
        v.selected = selected;
        v.cut = true;
        let framed = |v: &View| crate::room_cutaway::framed_room(d, v, &feed.view.poses);
        let before = framed(&v);
        watch.play_stories(&mut v, &feed);
        v.story_room = Some(house);
        v.aim = crate::scene::center(&d.rooms[house]);
        assert_eq!(framed(&v), Some(house));
        v.cut = false;
        assert_eq!(framed(&v), None);
        assert!(back(&mut v, &feed, &mut watch));
        assert_eq!(framed(&v), before);
    }

    #[test]
    fn clicking_a_house_opens_it_and_back_replaces_the_roof() {
        use bevy::prelude::{Dir3, Ray3d, Vec3};
        let (mut v, feed, mut watch) = scene();
        let d = &feed.data;
        let j = d.rooms.iter().position(|r| r.key == "light-cottage").unwrap();
        let ray = Ray3d::new(crate::scene::center(&d.rooms[j]) + Vec3::Y * 50., Dir3::NEG_Y);
        assert_eq!(crate::scene_pick::room(d, ray, v.show_upper, true, None).map(|hit| hit.0), Some(j));
        go(&mut v, &feed, &mut watch, Destination::Inspect(Target::Place(j)), Source::Scene);
        let open = crate::room_cutaway::framed_room(d, &v, &feed.view.poses);
        assert_eq!(open, Some(j));
        for annex in d.home_annexes(j) {
            assert!(crate::roof_cutaway::same_building(d, open, annex));
            let at = crate::scene::center(&d.rooms[annex]) + Vec3::Y * 50.;
            assert_eq!(crate::scene_pick::room(d, Ray3d::new(at, Dir3::NEG_Y), v.show_upper, true, open).map(|hit| hit.0), Some(annex));
        }
        for target in [Target::Resident(0), Target::Place(j), Target::Resident(1)] {
            go(&mut v, &feed, &mut watch, Destination::Inspect(target), Source::Scene);
        }
        assert_eq!(v.navigation.len(), 1);
        assert!(back(&mut v, &feed, &mut watch));
        assert!(!v.inspect);
        assert!(!v.cut);
        assert!(forward(&mut v, &feed, &mut watch));
        assert_eq!(v.peek, Some(Target::Resident(1)));
        assert!(v.cut);
    }

    #[test]
    fn retrace_shelves_inspector_and_chronicle() {
        let (mut v, feed, mut watch) = scene();
        let room = feed
            .view
            .cold_stores
            .iter()
            .position(Option::is_some)
            .unwrap();
        change_camera(&mut v, |v| v.fridge = Some(room));
        let shelves = snapshot(&v, &watch);
        go(
            &mut v,
            &feed,
            &mut watch,
            Destination::Inspect(Target::Resident(0)),
            Source::Scene,
        );
        assert_eq!(v.fridge, None);
        let inspector = snapshot(&v, &watch);
        go(
            &mut v,
            &feed,
            &mut watch,
            Destination::ChronicleSearch("fish".into()),
            Source::Scene,
        );
        let search = snapshot(&v, &watch);
        assert!(back(&mut v, &feed, &mut watch));
        assert_eq!(snapshot(&v, &watch), inspector);
        assert!(back(&mut v, &feed, &mut watch));
        assert_eq!(snapshot(&v, &watch), shelves);
        assert!(forward(&mut v, &feed, &mut watch));
        assert_eq!(snapshot(&v, &watch), inspector);
        assert!(forward(&mut v, &feed, &mut watch));
        assert_eq!(snapshot(&v, &watch), search);
        assert!(!forward(&mut v, &feed, &mut watch));
    }

    #[test]
    fn only_a_new_jump_discards_the_return_route() {
        let (mut v, feed, mut watch) = scene();
        for _ in 0..LIMIT + 3 {
            change_camera(&mut v, |v| v.yaw += 0.1);
        }
        assert_eq!(v.navigation.len(), LIMIT);
        assert!(back(&mut v, &feed, &mut watch));
        jump(&mut v, &mut watch, |_, _| {});
        assert!(forward(&mut v, &feed, &mut watch));
        assert!(back(&mut v, &feed, &mut watch));
        jump(&mut v, &mut watch, |v, _| v.atlas = !v.atlas);
        assert!(!forward(&mut v, &feed, &mut watch));
        assert!(back(&mut v, &feed, &mut watch));
        change_camera(&mut v, |v| v.zoom += 1.);
        assert!(!forward(&mut v, &feed, &mut watch));
    }

    #[test]
    fn revisiting_a_spirit_keeps_one_origin() {
        let (mut v, feed, mut watch) = scene();
        let origin = snapshot(&v, &watch);
        assert!(embody(
            &mut v,
            &feed,
            &mut watch,
            crate::spirit::Subject::Generator
        ));
        let visit = snapshot(&v, &watch);
        change_camera(&mut v, |v| v.inspect = false);
        assert!(back(&mut v, &feed, &mut watch));
        assert!(back(&mut v, &feed, &mut watch));
        assert_eq!(snapshot(&v, &watch), origin);
        assert!(forward(&mut v, &feed, &mut watch));
        assert_eq!(snapshot(&v, &watch), visit);
        assert!(forward(&mut v, &feed, &mut watch));
        assert!(!v.inspect);
        assert!(leave(&mut v, &feed, &mut watch));
        assert_eq!(snapshot(&v, &watch), origin);
        assert!(!back(&mut v, &feed, &mut watch));
    }
}
