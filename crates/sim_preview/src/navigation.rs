//! Bounded history of explicit jumps through the live Preview.
use crate::{
    View,
    bridge::{Cmd, Feed},
    chronicle::Page,
    ferry::Crossing,
    finder::{Finder, Target},
    observer::{PanelContext, Shown, Watch},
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
    peek: Option<crate::finder::Target>,
    peek_ferry: Option<Crossing>,
    ferry: Option<Crossing>,
    follow: bool,
    inspect: bool,
    history: bool,
    atlas: bool,
    floor: usize,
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
            peek: v.peek,
            peek_ferry: v.peek_ferry,
            ferry: v.ferry,
            follow: v.follow,
            inspect: v.inspect,
            history: v.history,
            atlas: v.atlas,
            floor: v.floor,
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
        v.history = self.history;
        v.aim = self.aim;
        v.focus = self.focus;
        v.zoom = self.zoom;
        v.span = self.span;
        v.yaw = self.yaw;
        v.tilt = self.tilt;
        v.floor = self.floor;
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
    let mut origin = Stop::read(v);
    origin.panels = Some(watch.panel_context());
    watch.stop_tour(v);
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
    v.floor = 1;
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
    News(Shown),
    IslandLife,
    WatchActivity,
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
    let auto = watch.auto;
    jump(v, watch, |v, watch| {
        let watching = matches!(source, Source::WatchActivity);
        let mut headline = None;
        match source {
            Source::Scene => {}
            Source::Find => {
                v.finder.open = false;
                v.quiet_ui = false;
            }
            Source::News(story) => headline = Some(story),
            Source::IslandLife => {
                watch.island_life.open = false;
                v.quiet_ui = false;
            }
            Source::WatchActivity => watch.island_life.open = false,
            Source::Chart => v.atlas = false,
        }
        show(v, feed, watch, target);
        if let Some(headline) = headline {
            headline.frame_site(v, feed);
            watch.show_headline(headline);
        }
        if watching {
            v.inspect = false;
            v.atlas = false;
        }
    });
    if inspect {
        watch.auto = auto;
    }
}

pub(crate) fn inspect_target(v: &mut View, feed: &Feed, target: Target) {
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
    let mut before = Stop::read(v);
    before.panels = Some(watch.panel_context());
    apply(v, watch);
    relinquish_if_reframed(v, &before);
    let mut after = Stop::read(v);
    after.panels = Some(watch.panel_context());
    if before != after {
        push(&mut v.navigation, before);
        watch.auto = false;
    }
}

pub(crate) fn change_camera(v: &mut View, apply: impl FnOnce(&mut View)) {
    let before = Stop::read(v);
    apply(v);
    relinquish_if_reframed(v, &before);
    if before != Stop::read(v) {
        push(&mut v.navigation, before);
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
    if let Some(active) = &v.embodiment
        && !v
            .navigation
            .back()
            .and_then(|stop| stop.embodiment.as_ref())
            .is_some_and(|prior| Arc::ptr_eq(&prior.origin, &active.origin))
    {
        return leave(v, feed, watch);
    }
    let Some(stop) = v.navigation.pop_back() else {
        return false;
    };
    restore(stop, v, feed, watch);
    true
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

    #[test]
    fn embodiment_keeps_its_subject_while_discovering_connected_places() {
        use crate::spirit::{self, Subject};

        let feed = Feed::at(42, 0);
        let mut watch = Watch::default();
        let mut view = View::default();
        let generator = Subject::Generator;
        let yard = generator.inspector(&feed);
        let workshop = feed
            .data
            .rooms
            .iter()
            .position(|room| room.key == sim_core::power::WORKSHOP)
            .unwrap();
        let resident = Subject::Resident(feed.data.active_residents().next().unwrap().id);
        let speed = feed.view.speed;

        go(
            &mut view,
            &feed,
            &mut watch,
            Destination::Inspect(yard),
            Source::Scene,
        );
        assert!(view.embodiment.is_none());
        let origin = Stop::read(&view);
        assert!(!embody(
            &mut view,
            &feed,
            &mut watch,
            Subject::Resident(usize::MAX)
        ));
        assert!(embody(&mut view, &feed, &mut watch, generator));
        let generator_view = Stop::read(&view);
        assert_eq!(view.focus, generator.anchor(&feed).unwrap());
        assert!(!embody(&mut view, &feed, &mut watch, resident));

        spirit::related(&mut view, &feed, &mut watch, Target::Place(workshop));
        assert_eq!(view.peek, Some(Target::Place(workshop)));
        assert_eq!(view.focus, generator_view.focus);
        assert_eq!(view.embodiment.as_ref().unwrap().subject, generator);
        assert!(back(&mut view, &feed, &mut watch));
        assert_eq!(Stop::read(&view), generator_view);
        assert!(back(&mut view, &feed, &mut watch));
        assert_eq!(Stop::read(&view), origin);

        assert!(embody(&mut view, &feed, &mut watch, resident));
        let resident_view = Stop::read(&view);
        assert_eq!(view.focus, resident.anchor(&feed).unwrap());
        assert_eq!(view.peek, Some(resident.inspector(&feed)));
        go(
            &mut view,
            &feed,
            &mut watch,
            Destination::Room(workshop, 52.),
            Source::Scene,
        );
        assert!(view.embodiment.is_none());
        assert!(back(&mut view, &feed, &mut watch));
        assert_eq!(Stop::read(&view), resident_view);
        assert!(leave(&mut view, &feed, &mut watch));
        assert_eq!(Stop::read(&view), origin);
        // Entering from the ordinary launch's free flight preserves its own
        // lens and pose while embodiment uses the overhead camera controls.
        let mut lens = crate::scene::main_projection();
        let mut flight = crate::free_camera::Flight::default();
        flight.enter(&mut view, &feed, &mut lens);
        let frame = |flight: &mut crate::free_camera::Flight,
                     view: &mut View,
                     lens: &mut bevy::prelude::Projection| {
            flight
                .frame(
                    view,
                    &feed,
                    lens,
                    crate::free_camera::Controls::default(),
                    0.,
                )
                .unwrap()
        };
        let flight_pose = frame(&mut flight, &mut view, &mut lens);
        assert!(embody(&mut view, &feed, &mut watch, generator));
        lens = crate::scene::main_projection();
        assert!(leave(&mut view, &feed, &mut watch));
        assert_eq!(frame(&mut flight, &mut view, &mut lens), flight_pose);
        assert!(matches!(lens, bevy::prelude::Projection::Perspective(p) if p.far == 30_000.));
        assert_eq!(feed.view.speed, speed);

        assert!(embody(&mut view, &feed, &mut watch, generator));
        view.reset_camera();
        assert!(view.embodiment.is_none());
    }

    #[test]
    fn inspection_preserves_camera_ownership_and_cutaway_scope() {
        use crate::{free_camera, roof_cutaway, room_cutaway};
        let feed = Feed::at(42, 0);
        let mut residents = feed.data.active_residents();
        let owner = residents.next().unwrap().id;
        let other = residents.next().unwrap().id;
        let room = feed
            .data
            .rooms
            .iter()
            .position(|r| !r.outdoor && r.z == 0.)
            .unwrap();
        let neighbor = feed
            .data
            .rooms
            .iter()
            .position(|r| !r.outdoor && r.z == 0. && r.building != feed.data.rooms[room].building)
            .unwrap();
        let mut v = View {
            selected: owner,
            follow: true,
            zoom: 38.,
            span: 38.,
            ..View::default()
        };
        let mut watch = Watch::default();
        let camera = (v.aim, v.focus, v.yaw, v.tilt, v.zoom, v.span);
        go(
            &mut v,
            &feed,
            &mut watch,
            Destination::Inspect(Target::Resident(other)),
            Source::Scene,
        );
        go(
            &mut v,
            &feed,
            &mut watch,
            Destination::Inspect(Target::Place(room)),
            Source::Scene,
        );
        assert!(v.inspect && v.follow);
        assert_eq!(v.selected, owner);
        assert_eq!(camera, (v.aim, v.focus, v.yaw, v.tilt, v.zoom, v.span));

        let mut flight = free_camera::Flight::default();
        let mut lens = crate::scene::main_projection();
        flight.enter(&mut v, &feed, &mut lens);
        go(
            &mut v,
            &feed,
            &mut watch,
            Destination::Inspect(Target::Place(neighbor)),
            Source::Scene,
        );
        assert!(
            flight
                .frame(
                    &mut v,
                    &feed,
                    &mut lens,
                    free_camera::Controls::default(),
                    0.
                )
                .is_some()
        );
        v.floor = 0;
        flight.leave(&mut v, &feed, &mut lens);
        assert_eq!(camera, (v.aim, v.focus, v.yaw, v.tilt, v.zoom, v.span));
        assert_eq!(v.peek, Some(Target::Place(neighbor)));
        assert!(v.follow && v.selected == owner);
        assert_eq!(v.floor, 0);
        v.release_follow();
        assert_eq!((v.aim, v.zoom), (v.focus, v.span));

        for span in [7., 38., 316.] {
            v.span = span;
            v.cut = false;
            let cutaway = room_cutaway::framed_room(&feed.data, &v, &feed.view.poses);
            assert_eq!(cutaway, None);
            assert!(!roof_cutaway::roof_hidden(
                false, true, true, v.roofs, false
            ));
            assert!(roof_cutaway::roof_hidden(true, true, false, v.roofs, false));
            assert!(!roof_cutaway::roof_hidden(
                true, false, true, v.roofs, false
            ));
            v.cut = true;
            let cutaway = room_cutaway::framed_room(&feed.data, &v, &feed.view.poses);
            let hidden_at = |room| {
                roof_cutaway::roof_hidden(
                    false,
                    true,
                    true,
                    v.roofs,
                    roof_cutaway::same_building(&feed.data, cutaway, room),
                )
            };
            assert!(hidden_at(neighbor));
            assert!(!hidden_at(room));
        }

        assert_eq!(crate::wheel_span(7., 100.), 7.);
        assert_eq!(crate::wheel_span(45_000., -100.), 45_000.);
        let span = crate::wheel_span(crate::wheel_span(38., 1.), -1.);
        assert!((span - 38.).abs() < 0.001);
    }

    #[test]
    fn routes_restore_source_panels_and_skip_no_ops() {
        let feed = Feed::at(42, 0);
        let resident = feed.data.active_residents().next().unwrap().id;
        let room = feed.view.poses[resident].room;
        let mut watch = Watch::default();
        let mut v = View {
            quiet_ui: true,
            floor: 0,
            cut: true,
            roofs: false,
            selected: resident,
            ..View::default()
        };
        crate::finder::open(&mut v);
        v.finder.query = feed.data.people[resident].name.clone();
        let origin = Stop::read(&v);
        go(
            &mut v,
            &feed,
            &mut watch,
            Destination::Follow(resident, None),
            Source::Find,
        );
        assert!(!v.finder.open && v.follow && !v.quiet_ui);
        assert_eq!(v.navigation.len(), 1);
        go(
            &mut v,
            &feed,
            &mut watch,
            Destination::Follow(resident, None),
            Source::Scene,
        );
        go(
            &mut v,
            &feed,
            &mut watch,
            Destination::Room(usize::MAX, 72.),
            Source::Chart,
        );
        assert_eq!(v.navigation.len(), 1);

        assert!(back(&mut v, &feed, &mut watch));
        assert_eq!(Stop::read(&v), origin);
        assert!(!back(&mut v, &feed, &mut watch));

        v.finder.open = false;
        v.quiet_ui = false;
        watch.news = true;
        watch.show_local_news();
        let news_origin = Stop::read(&v);
        let news_panels = watch.panel_context();
        let headline = sim_core::Event {
            id: 42,
            time: feed.view.minute,
            actor: resident,
            room,
            peer: None,
            parents: Vec::new(),
            links: Vec::new(),
            system: String::new(),
            kind: String::new(),
            outcome: sim_core::Outcome::Fine,
            detail: String::new(),
            payload: sim_core::Payload::Failure,
        };
        use crate::observer::{Angle, show_news_story};
        show_news_story(&mut v, &feed, &mut watch, &headline, Angle::Then(room));
        assert_eq!(v.room, Some(room));
        let story_view = Stop::read(&v);
        let story_panels = watch.panel_context();
        show_news_story(&mut v, &feed, &mut watch, &headline, Angle::Now(resident));
        assert!(v.follow);
        watch.news = false;
        assert!(back(&mut v, &feed, &mut watch));
        assert_eq!(Stop::read(&v), story_view);
        assert_eq!(watch.panel_context(), story_panels);
        assert!(back(&mut v, &feed, &mut watch));
        assert_eq!(Stop::read(&v), news_origin);
        assert_eq!(watch.panel_context(), news_panels);

        v.quiet_ui = true;
        watch
            .island_life
            .open(crate::observer::island_life::IslandSection::Work);
        watch.chronicle.open_page(Page::Places);
        let panels = watch.panel_context();
        go(
            &mut v,
            &feed,
            &mut watch,
            Destination::Chronicle(Page::Event(42)),
            Source::IslandLife,
        );
        assert!(!watch.island_life.open);
        assert_eq!(watch.chronicle.page(), Page::Event(42));

        v.atlas = true;
        let chart = Stop::read(&v);
        go(
            &mut v,
            &feed,
            &mut watch,
            Destination::Room(room, 72.),
            Source::Chart,
        );
        assert!(!v.atlas);
        assert_eq!(v.room, Some(room));
        // The normal camera controls update these fields without visiting a route.
        for _ in 0..100 {
            v.aim.x += 1.;
            v.zoom += 1.;
        }
        assert_eq!(v.navigation.len(), 2);
        assert!(back(&mut v, &feed, &mut watch));
        assert_eq!(Stop::read(&v), chart);
        assert_eq!(watch.chronicle.page(), Page::Event(42));
        assert!(back(&mut v, &feed, &mut watch));
        assert_eq!(watch.panel_context(), panels);
        assert!(v.quiet_ui);
        assert!(v.navigation.is_empty());

        for step in 0..=LIMIT {
            go(
                &mut v,
                &feed,
                &mut watch,
                Destination::Room(room, 72. + step as f32),
                Source::Scene,
            );
        }
        assert_eq!(v.navigation.len(), LIMIT);
        assert_eq!(v.navigation.front().unwrap().zoom, 72.);
    }

    #[test]
    fn view_back_restores_camera_and_layout_without_rewinding_the_log() {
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
        assert!(!v.quiet_ui);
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
        let saved_aim = missing.aim;
        missing.restore(&mut v, 4, 10, |_| false);
        assert_eq!(v.aim, saved_aim);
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
