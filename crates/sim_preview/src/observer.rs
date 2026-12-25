//! Observer aids that read the published frame and never write to it: the
//! News feed, pinned residents and places, and the story tour's auto-camera.
use crate::{
    View,
    bridge::*,
    navigation::{self, Destination, Source},
};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use sim_core::Payload;

pub(crate) mod browse;
pub(crate) mod chronicle;
mod director;
mod exchange;
mod home_routine;
pub(crate) mod news;
pub(crate) mod power_story;
mod road_story;
mod salt_story;
mod shot;
mod travel_story;
pub(crate) mod watch_now;
pub(crate) mod watchlist;

#[derive(Resource, Default)]
pub struct Watch {
    pub news: bool,
    /// The island chronicle window, including its physical logbook.
    pub(crate) chronicle: chronicle::Chronicle,
    pub marks: Vec<usize>,
    pub rooms: Vec<usize>,
    pub auto: bool,
    /// Keep just the subject, subtitles and entry points into the live scene.
    pub(crate) cinema: bool,
    revealing: bool,
    pub pip: bool,
    director: director::Director,
    /// The headline the viewer last chose to see, and from which side, so the
    /// panel can say whether the camera shows then or now.
    shown: Option<std::sync::Arc<Shown>>,
    /// Whether bookmarks are read from and saved to `BOOKMARKS_FILE`. Off for
    /// capture runs, so a capture never depends on or changes the file.
    persist: bool,
    /// The file has been read (on the first frame), or never will be.
    loaded: bool,
    /// The bookmarks as last read or written, so the file is saved only when
    /// they change.
    saved: (Vec<usize>, Vec<usize>),
    /// The watchlist is expanded. Collapsed by default.
    pub(crate) list_open: bool,
    /// How each bookmark looked when the viewer last saw it.
    seen: LastSeen,
    saved_seen: LastSeen,
}

impl Watch {

    const DIRECTIONS: [KeyCode; 8] = [
        KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD,
        KeyCode::ArrowUp, KeyCode::ArrowLeft, KeyCode::ArrowDown, KeyCode::ArrowRight,
    ];

    /// Consume the whole first gesture, including held keys. Right arrow
    /// normally steps time and WASD would otherwise cut the current shot.
    pub(crate) fn reveal_controls(
        &mut self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>,
    ) -> bool {
        self.revealing &= keys.any_pressed(Self::DIRECTIONS);
        if self.cinema {
            self.revealing = keys.any_just_pressed(Self::DIRECTIONS);
            if self.revealing || !self.auto || mouse.just_pressed(MouseButton::Middle)
                || keys.any_just_pressed([
                    KeyCode::KeyF, KeyCode::KeyC, KeyCode::KeyM, KeyCode::KeyR,
                    KeyCode::Escape, KeyCode::Backspace,
                ])
            {
                self.cinema = false;
            }
        }
        self.revealing
    }

    pub(crate) fn without_directions(&self, keys: &ButtonInput<KeyCode>) -> ButtonInput<KeyCode> {
        let mut filtered = keys.clone();
        for key in Self::DIRECTIONS {
            filtered.reset(key);
        }
        filtered
    }

    pub(crate) fn keep_shot_zoom(&mut self) {
        if self.auto {
            self.director.keep_zoom();
        }
    }

    pub(crate) fn pan_away(&mut self, view: &mut View) {
        if self.auto {
            // Leave the camera in the room the player was looking into.
            let room = view.story_room;
            let cut = view.cut;
            self.stop_tour(view);
            view.room = room;
            view.cut = cut;
        }
    }

    pub(crate) fn stop_tour(&mut self, view: &mut View) {
        if self.auto {
            view.hold_camera();
            view.story_room = None;
            view.cut = false;
            self.auto = false;
            self.cinema = false;
        }
    }

    pub(crate) fn play_stories(&mut self, view: &mut View, feed: &Feed) {
        navigation::jump(view, self, |v, w| {
            v.embodiment = None;
            v.cut = true;
            v.quiet_ui = true;
            v.ferry = None;
            v.room = None;
            v.follow = false;
            v.inspect = false;
            v.peek = None;
            v.peek_ferry = None;
            v.atlas = false;
            v.finder.open = false;
            w.chronicle.open = false;
            w.news = false;
        });
        self.auto = true;
        self.director = director::Director::default();
        if feed.view.speed == 0 {
            let _ = feed.input.try_send(Cmd::Rate(10));
        }
    }

    pub(crate) fn next_story(&mut self) {
        self.director.next();
    }

    pub(crate) fn stay(&mut self, view: &mut View, feed: &Feed) -> bool {
        let Some(target) = self.director.target() else {
            return false;
        };
        navigation::go(
            view,
            feed,
            self,
            crate::finder::destination(target, crate::finder::Action::Follow),
            Source::WatchActivity,
        );
        self.auto = false;
        self.director = director::Director::default();
        true
    }

    pub(crate) fn on_air(&self, feed: &Feed) -> Option<serde_json::Value> {
        if !self.auto {
            return None;
        }
        let (headline, subject) = self.director.compact(feed)?;
        let target = match self.director.target()? {
            crate::finder::Target::Resident(i) => format!("resident:{i}"),
            crate::finder::Target::Place(i) => format!("place:{i}"),
        };
        Some(serde_json::json!({
            "subject": subject, "target": target, "headline": headline,
            "event": self.director.status().map(|(id, _)| id),
            "phase": self.director.phase(), "previous": self.director.previous(),
        }))
    }

    pub(crate) fn has_dialogue_scene(&self) -> bool {
        self.auto && self.director.has_dialogue_scene()
    }

    pub(crate) fn subtitle(&self) -> Option<(&sim_core::Event, usize)> {
        if !self.auto { return None; }
        if let Some(event) = self.director.farewell() {
            return Some((event, 0));
        }
        let scene = self.director.exchange.as_ref()?;
        Some((&scene.event, scene.line))
    }

    /// A missed meeting's caption: who is on screen, a title that says who
    /// waited for whom, and in the second shot what the other was doing.
    pub(crate) fn missed_note(&self, feed: &Feed) -> Option<(usize, String, Option<String>)> {
        self.auto.then(|| self.director.missed_note(feed))?
    }

    pub(crate) fn story_person(&self) -> Option<usize> {
        self.auto.then(|| self.director.target())??.resident()
    }

    pub(crate) fn story_controls(&mut self, ui: &mut egui::Ui, view: &mut View, feed: &Feed) {
        if !self.auto {
            return;
        }
        if self.director.trip.is_some() && let Some(j) = &feed.view.journey {
            use sim_core::trek::{Advice, Stage};
            let t = &j.trip;
            if let Some(reason) = &j.refusal { ui.label(reason); }
            ui.horizontal_wrapped(|ui| {
                if t.end.is_none() && ui.button("Next on this trip").clicked() {
                    let _ = feed.input.try_send(Cmd::Promise(Promise::Trip(Some((t.serial, t.steps.len())))));
                }
                if !j.others.is_empty() {
                    ui.menu_button("Other parties", |ui| {
                        for (id, title) in &j.others {
                            if ui.button(title).clicked() {
                                let _ = feed.input.try_send(Cmd::Promise(Promise::Trip(Some((*id, 0)))));
                                ui.close();
                            }
                        }
                    });
                }
                ui.menu_button("Trip journal", |ui| {
                    ui.set_max_width(380.);
                    egui::ScrollArea::vertical().max_height(280.).stick_to_bottom(true).show(ui, |ui| {
                        for (at, line) in &t.steps {
                            ui.weak(format!("Day {} · {}", at / 1440 + 1, clock(*at)));
                            ui.label(line);
                        }
                    });
                });
                if t.end.is_none() {
                    ui.menu_button(if t.packed { "In the pack" } else { "Suggest gear" }, |ui| {
                        if t.packed {
                            ui.label(format!("{} meals left for the party", t.meals));
                        } else {
                            ui.label("Suggest a change · heavy packs leave less room for finds");
                        }
                        for &(gear, taking) in &j.gear {
                            if t.packed && !taking { continue; }
                            let advice = if taking { Advice::Leave(gear) } else { Advice::Bring(gear) };
                            let locked = t.packed || t.must.contains(&gear) || t.advice.iter().any(|(_, a, _)| matches!(a, Advice::Bring(g) | Advice::Leave(g) if *g == gear));
                            if locked {
                                let status = if t.must.contains(&gear) { "Promised" } else if taking { "Taking" } else { "Leaving" };
                                ui.label(format!("{status} · {}", gear.label())).on_hover_text(gear.purpose());
                                continue;
                            }
                            let label = format!("{} · {}", if taking { "Leave behind" } else { "Bring along" }, gear.label());
                            if ui.button(label)
                                .on_hover_text(format!("Suggest they {} · {}", advice.words(), gear.purpose())).clicked() {
                                let _ = feed.input.try_send(Cmd::AdviseTrip(t.serial, advice));
                                ui.close();
                            }
                        }
                    });
                }
                if matches!(t.stage, Stage::Out | Stage::There | Stage::Night) {
                    ui.menu_button("If trouble comes…", |ui| {
                        for advice in [Advice::SitTight, Advice::WalkOut, Advice::FetchHelp] {
                            if ui.button(advice.words()).clicked() {
                                let _ = feed.input.try_send(Cmd::AdviseTrip(t.serial, advice));
                                ui.close();
                            }
                        }
                    });
                }
                if ui.button("Back to stories").clicked() { self.next_story(); }
            });
            return;
        }
        if let Some(previous) = self.director.previous() {
            ui.weak(format!("Previously · {previous}"));
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(
                self.director
                    .phase()
                    .unwrap_or_else(|| "Between stories".into()),
            );
            if let Some(target) = self.director.target() {
                let label = match target {
                    crate::finder::Target::Resident(_) => "Follow this resident",
                    crate::finder::Target::Place(_) => "Stay here",
                };
                if ui.button(label).clicked() {
                    self.stay(view, feed);
                }
            }
            if feed.view.seek.is_some() {
                if ui.button("Stop searching").clicked() {
                    let _ = feed.input.try_send(Cmd::Rate(0));
                }
            } else if ui.button("Skip to next talk")
                .on_hover_text("Run the island forward to a new conversation and watch from the first line")
                .clicked()
            {
                view.join = false;
                view.conversation_cues = true;
                let _ = feed.input.try_send(Cmd::Seek(sim_core::pursuits::Pursuit::Conversation));
            }
            if feed.view.seek.is_none() {
                // A naturally filmed conversation can make a promise too.
                let live = self.director.exchange.as_ref().and_then(|scene| {
                    feed.view.plans.mine.iter().find(|m| {
                        m.made == scene.event.time && m.end.is_none()
                            && [m.who, m.with].contains(&scene.event.actor)
                            && [m.who, m.with].contains(&scene.other)
                    })
                });
                let pending = feed.view.filmed_plan.as_ref().filter(|m| m.end.is_none());
                let first = |id: usize| feed.data.people[id].name.split_whitespace().next().unwrap_or("");
                let (action, label, hint) = if let Some(m) = live.or(pending) {
                    (
                        Promise::Outcome(m.serial),
                        format!("Will {} and {} meet?", first(m.who), first(m.with)),
                        format!("Skip ahead to see what happens at {} · day {} at {}",
                            feed.data.rooms[m.room].name, m.at / 1440 + 1, clock(m.at)),
                    )
                } else if let Some(m) = &feed.view.filmed_plan
                        && let Some((absent, _)) = m.absent
                        && !m.mended && m.end.is_some_and(|(at, _)| feed.view.minute < at + 2 * 1440)
                {
                    (
                        Promise::Apology(m.serial),
                        format!("Will {} apologize?", first(absent)),
                        "Follow these two for up to two days to see if they talk it over.".into(),
                    )
                } else {
                    (
                        Promise::Invitation, "Watch a promise".into(),
                        "Skip to two residents making plans. You can then skip to see if they keep them.".into(),
                    )
                };
                let mut chosen = ui.button(label).on_hover_text(hint).clicked().then_some(action);
                if action == Promise::Invitation && ui.button("Left waiting")
                    .on_hover_text("Skip to someone giving up on a meeting. You can follow the pair to see if they make up.")
                    .clicked()
                {
                    chosen = Some(Promise::LeftWaiting);
                }
                if ui.button("Night away").on_hover_text("Join an outing or run the island forward up to two weeks to find one.").clicked() {
                    chosen = Some(Promise::Trip(None));
                }
                if let Some(action) = chosen {
                    view.join = false;
                    view.conversation_cues = true;
                    let _ = feed.input.try_send(Cmd::Promise(action));
                }
            }
            if feed.view.seek.is_none() && ui.button("Next story").clicked() {
                self.next_story();
            }
            if feed.view.seek.is_none() && !view.join && view.reading_width == 0.
                && view.menu.is_none() && ui.link("Hide controls").clicked()
            {
                self.cinema = true;
            }
        });
    }

    pub fn direct(&mut self, now: f64, feed: &Feed, view: &mut View) {
        let previous = view.story_room.take();
        // Text focus gates shortcuts. Typing over a shot must not tear down
        // its dialogue, cutaway or reading clock.
        let blocked = view.follow
            || view.embodiment.is_some()
            || view.room.is_some()
            || view.atlas
            || view.finder.open
            || self.chronicle.open;
        if !self.auto || blocked {
            self.director = director::Director::default();
        } else if view.quiet_ui && feed.view.seek.is_some() {
            // Keep the camera still through the search instead of touring
            // unrelated scenes while the island runs at maximum speed.
            self.director.next();
            view.story_room = previous;
        } else {
            self.director.frame(now, feed, view);
            if view.story_room != previous && view.cut && let Some(room) = view.story_room {
                navigation::open_interior(view, &feed.data, room);
            }
            if view.quiet_ui
                && let Some(who) = self.story_person()
                && who != view.selected
                && view.peek.is_none()
                && view.peek_ferry.is_none()
            {
                // Keep Follow on the filmed resident without opening an inspector.
                view.selected = who;
                let _ = feed.input.try_send(Cmd::Select(who));
            }
        }
    }

    fn broadcast_caption(&self, ctx: &egui::Context, feed: &Feed, v: &View) {
        let Some(phase) = self.director.phase() else {
            return;
        };
        egui::Area::new(egui::Id::new("island-broadcast-caption"))
            .anchor(
                egui::Align2::RIGHT_BOTTOM,
                [-12. - ctx.content_rect().width() * v.reading_width, -14.],
            )
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(280.);
                    ui.strong(phase);
                    if let Some((headline, _)) = self.director.compact(feed)
                    {
                        ui.label(headline);
                    }
                });
            });
    }


    pub(crate) fn compact_story(&self, feed: &Feed, view: &View) -> (String, Option<String>) {
        if self.auto && view.quiet_ui {
            if let Some(search) = feed.view.seek {
                let message = match search.promise {
                    Some(Promise::Trip(None)) => "Looking for a party planning a night away…".into(),
                    Some(Promise::Trip(Some(_))) => "Following the party to the next turn of events…".into(),
                    Some(Promise::Invitation) => "Looking for two people making plans…".into(),
                    Some(Promise::LeftWaiting) => "Looking for someone left waiting…".into(),
                    Some(Promise::Apology(_)) => "Waiting to see if they talk it over…".into(),
                    Some(Promise::Outcome(_)) => "Skipping ahead to see if they meet…".into(),
                    None => format!("Searching · {}", search.pursuit.name()),
                };
                let now = feed.view.minute;
                return (message, Some(format!("Day {} · {}", now / 1440 + 1, clock(now))));
            }
            return self
                .director
                .compact(feed)
                .map(|(headline, subject)| (headline, Some(subject)))
                .unwrap_or_else(|| {
                    (
                        "Looking for activity on the island…".into(),
                        Some("Island".into()),
                    )
                });
        }
        if view.follow
            && view.ferry.is_none()
            && let Some(person) = feed.data.people.get(view.selected)
        {
            let who = view.selected;
            let f = &feed.view;
            if f.focus.0 == who
                && let Some(reason) = crate::why::decision_reason(&feed.data, who, &f.focus.1)
            {
                return (reason, None);
            }
            return (
                format!("{} {}", person.name, news::doing(&feed.data, f, who)),
                None,
            );
        }
        (String::new(), None)
    }

    /// A watch that keeps its bookmarks in `BOOKMARKS_FILE` when `persist`.
    pub fn new(persist: bool) -> Self {
        Self {
            persist,
            ..default()
        }
    }
}

type LastSeen = std::collections::HashMap<crate::finder::Target, watchlist::Seen>;

impl Watch {
    fn bookmark_text(&self, names: &[&str], keys: &[&str]) -> String {
        let mut text = bookmarks_text(&self.marks, &self.rooms, names, keys);
        for pin in self.pins() {
            if let (Some(label), Some(seen)) =
                (bookmark_label(pin, names, keys), self.seen.get(&pin))
            {
                text += &format!("seen {}\t{}\n", label, seen.encode(names, keys));
            }
        }
        text
    }

    fn restore_bookmarks(&mut self, text: &str, names: &[&str], keys: &[&str]) {
        (self.marks, self.rooms) = bookmarks_parse(text, names, keys);
        let records: std::collections::HashMap<_, _> = text
            .lines()
            .filter_map(|line| line.strip_prefix("seen ")?.split_once('\t'))
            .collect();
        self.seen = self
            .pins()
            .into_iter()
            .filter_map(|pin| {
                let label = bookmark_label(pin, names, keys)?;
                let record = records.get(label.as_str())?;
                Some((pin, watchlist::Seen::decode(record, names, keys)?))
            })
            .collect();
    }
}

fn bookmark_label(pin: crate::finder::Target, names: &[&str], keys: &[&str]) -> Option<String> {
    match pin {
        crate::finder::Target::Resident(i) => Some(format!("resident {}", names.get(i)?)),
        crate::finder::Target::Place(j) => Some(format!("room {}", keys.get(j)?)),
    }
}

/// Where the preview keeps bookmarks between runs.
pub const BOOKMARKS_FILE: &str = "target/preview-bookmarks.txt";

/// Bookmarks as plain text, one per line: `resident NAME` or `room KEY`.
/// Names and keys rather than indices, so the file survives content changes.
fn bookmarks_text(marks: &[usize], rooms: &[usize], names: &[&str], keys: &[&str]) -> String {
    let mut out = String::new();
    for n in marks.iter().filter_map(|&i| names.get(i)) {
        out += &format!("resident {n}\n");
    }
    for k in rooms.iter().filter_map(|&j| keys.get(j)) {
        out += &format!("room {k}\n");
    }
    out
}

/// Reads bookmark text back into resident and room indices. Names or keys
/// that no longer exist, unknown kinds of line and repeats are skipped.
fn bookmarks_parse(text: &str, names: &[&str], keys: &[&str]) -> (Vec<usize>, Vec<usize>) {
    let (mut marks, mut rooms) = (Vec::new(), Vec::new());
    for line in text.lines() {
        let line = line.trim();
        let (list, found) = if let Some(n) = line.strip_prefix("resident ") {
            (&mut marks, names.iter().position(|x| *x == n.trim()))
        } else if let Some(k) = line.strip_prefix("room ") {
            (&mut rooms, keys.iter().position(|x| *x == k.trim()))
        } else {
            continue;
        };
        if let Some(i) = found
            && !list.contains(&i)
        {
            list.push(i);
        }
    }
    (marks, rooms)
}


/// Saves the bookmarks to `path`, making its folder if needed.
fn write_bookmarks(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir)?;
    }
    let pending = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = std::fs::write(&pending, text).and_then(|()| std::fs::rename(&pending, path));
    if result.is_err() {
        let _ = std::fs::remove_file(pending);
    }
    result
}

fn clock(minute: u64) -> String {
    format!("{:02}:{:02}", minute % 1440 / 60, minute % 60)
}

/// Use calendar days, not elapsed hours: at midnight 23:59 is yesterday.
fn story_time(minute: u64, now: u64) -> String {
    let time = clock(minute);
    match (now / 1440).checked_sub(minute / 1440) {
        Some(0) => time,
        Some(1) => format!("yesterday at {time}"),
        Some(days) => format!("{days} days ago at {time}"),
        None => format!("day {}, {time}", minute / 1440 + 1),
    }
}

/// A headline the viewer asked to see. `event` is kept, when the story came
/// from the log, so liveness is read again from every new frame.
#[derive(Clone, Debug)]
pub(crate) struct Shown {
    event: Option<sim_core::Event>,
    time: u64,
    then: Option<usize>,
    people: Vec<usize>,
    angle: Angle,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Angle {
    Then(usize),
    Now(usize),
}

impl PartialEq for Shown {
    fn eq(&self, other: &Self) -> bool {
        self.event.as_ref().map(|e| e.id) == other.event.as_ref().map(|e| e.id)
            && self.time == other.time
            && self.angle == other.angle
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PanelContext {
    news: bool,
    list_open: bool,
    shown: Option<std::sync::Arc<Shown>>,
    chronicle_open: bool,
    chronicle_trail: browse::Trail<crate::chronicle::Page>,
    chronicle_query: crate::chronicle::search::Query,
    chronicle_result: Option<u64>,
}

impl Watch {
    pub(crate) fn panel_context(&self) -> PanelContext {
        PanelContext {
            news: self.news,
            list_open: self.list_open,
            shown: self.shown.clone(),
            chronicle_open: self.chronicle.open,
            chronicle_trail: self.chronicle.trail.clone(),
            chronicle_query: self.chronicle.query(),
            chronicle_result: self.chronicle.search.opened,
        }
    }

    pub(crate) fn restore_panels(&mut self, context: PanelContext) {
        self.news = context.news;
        self.list_open = context.list_open;
        self.shown = context.shown;
        self.chronicle.open = context.chronicle_open;
        self.chronicle.trail = context.chronicle_trail;
        self.chronicle.search.query = context.chronicle_query;
        self.chronicle.search.opened = context.chronicle_result;
    }

    pub(crate) fn show_headline(&mut self, headline: Shown) {
        self.shown = Some(std::sync::Arc::new(headline));
    }
}

impl Shown {
    pub(crate) fn frame_site(&self, view: &mut View, feed: &Feed) {
        if let Some(event) = &self.event {
            travel_story::focus(view, feed, event, self.angle);
        }
    }

    fn destination(&self) -> crate::navigation::Destination {
        if let Some(destination) = self
            .event
            .as_ref()
            .and_then(|event| travel_story::destination(event, self.angle))
        {
            return destination;
        }
        use crate::navigation::Destination;
        match self.angle {
            Angle::Then(room) => Destination::Room(room, 70.),
            Angle::Now(who) => Destination::Follow(who, Some(30.)),
        }
    }

    fn of(d: &sim_core::Content, frame: &Frame, e: &sim_core::Event, angle: Angle) -> Self {
        let a = news::angles(d, frame, e);
        Self {
            event: Some(e.clone()),
            time: e.time,
            then: a.then,
            people: [a.now, a.other].into_iter().flatten().collect(),
            angle,
        }
    }

    /// Whether the camera is still where this choice put it.
    fn holds(&self, v: &View) -> bool {
        match self.angle {
            Angle::Then(room) => v.room == Some(room) && !v.follow,
            Angle::Now(who) => v.follow && v.ferry.is_none() && v.selected == who,
        }
    }

    /// What the camera shows, in plain words: the recorded place as it is now,
    /// the live action (and whether it has moved away from where it began),
    /// or a resident's present activity, set apart from the story's time.
    fn lines(&self, d: &sim_core::Content, frame: &Frame) -> (String, Vec<String>) {
        let at = story_time(self.time, frame.minute);
        let room = |r: usize| d.rooms.get(r).map_or("an unrecorded place", |r| &r.name);
        let name = |i: usize| d.people.get(i).map_or("Someone", |p| &p.name);
        match self.angle {
            Angle::Then(place) => {
                let here: Vec<&str> = self
                    .people
                    .iter()
                    .filter(|&&i| frame.poses.get(i).is_some_and(|p| p.room == place))
                    .map(|&i| name(i))
                    .collect();
                (
                    if self
                        .event
                        .as_ref()
                        .is_some_and(|e| matches!(e.payload, Payload::Decision(_)))
                    {
                        format!("Destination · trip chosen {at}")
                    } else {
                        format!("Then · where it happened: {at}")
                    },
                    vec![
                        format!(
                            "{} as it is now, {}. Nothing is replayed.",
                            room(place),
                            clock(frame.minute)
                        ),
                        if here.is_empty() {
                            "No one from this story is here now.".into()
                        } else {
                            format!("Still here from the story: {}.", here.join(", "))
                        },
                    ],
                )
            }
            Angle::Now(who) => {
                let live = self
                    .event
                    .as_ref()
                    .map(|e| news::angles(d, frame, e))
                    .is_some_and(|a| a.live && a.now == Some(who));
                let doing = format!("{} {}", name(who), news::doing(d, frame, who));
                let origin = self
                    .then
                    .map_or("an unrecorded place".into(), |r| room(r).to_string());
                if live {
                    let away = frame
                        .poses
                        .get(who)
                        .is_some_and(|p| Some(p.room) != self.then);
                    (
                        format!("Live · {doing}"),
                        vec![if away {
                            format!(
                                "Showing the response, away from {origin} where it began: {at}."
                            )
                        } else {
                            format!("Still under way where it began: {at}.")
                        }],
                    )
                } else {
                    (
                        format!("Now, {} · {doing}", clock(frame.minute)),
                        vec![format!(
                            "Not the story itself: that happened at {origin} ({at})."
                        )],
                    )
                }
            }
        }
    }
}

/// Links between recorded steps of a visit or care story.
fn story_link_buttons<'a>(
    ui: &mut egui::Ui,
    d: &sim_core::Content,
    frame: &'a Frame,
    e: &sim_core::Event,
) -> Option<(&'a sim_core::Event, Angle)> {
    let (cause, answer) = if e.system == "clinic" {
        news::clinic_links(&frame.events, e)
    } else {
        news::visit_links(&frame.events, e)
    };
    let mut picked = None;
    for (label, linked) in [("Because", cause), ("Answered by", answer)] {
        let Some(linked) = linked else { continue };
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!(
                "{label} ({}): {}",
                story_time(linked.time, frame.minute),
                news::sentence(d, linked, &frame.vessels)
            ));
            let room = news::place(linked);
            let button = if e.system == "clinic" {
                format!(
                    "{} · {}",
                    if linked.kind == "rider call" {
                        "Incident"
                    } else {
                        "Care update"
                    },
                    d.rooms[room].name
                )
            } else if linked.kind == "welcomed" && cause.is_some_and(|c| c.id == linked.id) {
                format!("First visit · {}", d.rooms[room].name)
            } else if linked.kind == "welcomed" {
                format!("Return visit · {}", d.rooms[room].name)
            } else {
                format!("Invitation · {}", d.rooms[room].name)
            };
            if ui
                .small_button(button)
                .on_hover_text("Go to the room where this happened.")
                .clicked()
            {
                picked = Some((linked, Angle::Then(room)));
            }
        });
    }
    // Follow the invitation's recorded cause so the return headline can
    // open the first welcome without making the viewer find a second card.
    if e.kind == "welcomed"
        && let Some(invite) = cause.filter(|event| event.kind == "invited")
        && let (Some(first), _) = news::visit_links(&frame.events, invite)
        && first.kind == "welcomed"
    {
        let room = news::place(first);
        if ui
            .small_button(format!("First visit · {}", d.rooms[room].name))
            .on_hover_text("Go to the room where the first welcome happened.")
            .clicked()
        {
            picked = Some((first, Angle::Then(room)));
        }
    }
    picked
}

fn angle_buttons(
    ui: &mut egui::Ui,
    d: &sim_core::Content,
    frame: &Frame,
    e: &sim_core::Event,
) -> Option<Angle> {
    let a = news::angles(d, frame, e);
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        match a.then {
            Some(room) => {
                if ui
                    .add(egui::Button::new(format!("Go to {}", d.rooms[room].name)).small().wrap())
                    .on_hover_text("The place as it is now; nothing is replayed.")
                    .clicked()
                {
                    picked = Some(Angle::Then(room));
                }
            }
            None => {}
        }
        match a.now {
            Some(who) => {
                let name = &d.people[who].name;
                if ui
                    .add(egui::Button::new(format!("Follow {name}")).small().wrap())
                    .on_hover_text(format!("{name} {}", news::doing(d, frame, who)))
                    .clicked()
                {
                    picked = Some(Angle::Now(who));
                }
                if let Some(other) = a.other
                    && ui
                        .add(egui::Button::new(format!("Follow {}", d.people[other].name)).small().wrap())
                        .on_hover_text(format!(
                            "{} {}",
                            d.people[other].name,
                            news::doing(d, frame, other)
                        ))
                        .clicked()
                {
                    picked = Some(Angle::Now(other));
                }
            }
            None => {}
        }
    });
    picked
}

pub(crate) fn show_news_story(
    v: &mut View,
    feed: &Feed,
    watch: &mut Watch,
    event: &sim_core::Event,
    angle: Angle,
) {
    let headline = Shown::of(&feed.data, &feed.view, event, angle);
    navigation::go(
        v,
        feed,
        watch,
        headline.destination(),
        Source::News(headline),
    );
}

fn show_incident_target(
    v: &mut View,
    feed: &Feed,
    watch: &mut Watch,
    target: preview_story::incidents::Target,
    zoom: f32,
) {
    use preview_story::incidents::Target;
    let destination = match target {
        Target::Resident(who) => Destination::Follow(who, Some(30.)),
        Target::Place(room) => Destination::Room(room, zoom),
    };
    navigation::go(v, feed, watch, destination, Source::Scene);
}

fn locate_object(v: &mut View, feed: &Feed, serial: u32) {
    use crate::{chronicle::storied::current_target, finder::Target};
    let Some(thing) = feed.view.story_object(serial) else {
        return;
    };
    match current_target(&feed.data, thing.place, thing.user) {
        Some(Target::Place(room)) => crate::panel::open_room(v, feed, room, Some(40.)),
        Some(Target::Resident(who)) => {
            crate::navigation::change_camera(v, |v| crate::panel::select_resident(v, feed, who));
            v.follow = true;
            v.zoom = 30.;
        }
        _ => {}
    }
}

pub fn ui(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    mut view: ResMut<View>,
    mut watch: ResMut<Watch>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::pip::MainCam>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let (d, f) = (&feed.data, &feed.view);
    let v = &mut *view;
    let names: Vec<&str> = d.people.iter().map(|p| p.name.as_str()).collect();
    let keys: Vec<&str> = d.rooms.iter().map(|r| r.key.as_str()).collect();
    let file = std::path::Path::new(BOOKMARKS_FILE);
    if !watch.loaded {
        watch.loaded = true;
        if watch.persist {
            let text = std::fs::read_to_string(file).unwrap_or_default();
            watch.restore_bookmarks(&text, &names, &keys);
            watch.saved_seen = watch.seen.clone();
        }
        watch.saved = (watch.marks.clone(), watch.rooms.clone());
    }

    if v.quiet_ui {
        return Ok(());
    }
    watch.broadcast_caption(ctx, &feed, v);
    if !v.atlas
        && let Some(shown) = &watch.shown
        && shown.holds(v)
        && let Some(event) = &shown.event
    {
        travel_story::marker(ctx, *camera, &feed, event, shown.angle);
    }
    if watch.persist {
        // Pin controls can change the list after the watchlist has drawn.
        watch.refresh_seen(d, f, v);
    }
    if watch.persist
        && ((&watch.marks, &watch.rooms) != (&watch.saved.0, &watch.saved.1)
            || watch.seen != watch.saved_seen)
    {
        if let Err(e) = write_bookmarks(file, &watch.bookmark_text(&names, &keys)) {
            eprintln!("Could not save bookmarks to {BOOKMARKS_FILE}: {e}");
        }
        // Remembered even after a failed write, so it is not retried every frame.
        watch.saved_seen = watch.seen.clone();
        watch.saved = (watch.marks.clone(), watch.rooms.clone());
    }
    Ok(())
}

pub(crate) fn read_news(ui: &mut egui::Ui, feed: &Feed, v: &mut View, watch: &mut Watch) {
    let (d, f) = (&feed.data, &feed.view);
    // Forget the choice once the viewer moves the camera elsewhere.
    if watch.shown.as_ref().is_some_and(|shown| !shown.holds(v)) {
        watch.shown = None;
    }
    if let Some(shown) = watch.shown.clone() {
        let (title, lines) = shown.lines(d, f);
        ui.colored_label(crate::theme::LAMP, title);
        for line in lines {
            ui.weak(line);
        }
        if let Some(event) = &shown.event
            && let Some((event, angle)) = travel_story::history(ui, d, f, event)
        {
            show_news_story(v, feed, watch, event, angle);
        }
    }
    use news::Section;
    if let Some(event) = f
        .lost_story_events
        .iter()
        .find(|e| news::witnessed_return(e))
        && ui.link(news::sentence(d, event, &f.vessels)).clicked()
    {
        navigation::go(
            v,
            feed,
            watch,
            Destination::Chronicle(crate::chronicle::Page::Event(event.id)),
            Source::Scene,
        );
    }
    // What residents have said they will do: something to go and watch.
    if !f.plans.soon.is_empty() {
        ui.label(
            egui::RichText::new("Coming up")
                .strong()
                .color(crate::theme::LAMP),
        );
        let mut go = None;
        for (at, room, who, _, text) in f.plans.soon.iter().take(4) {
            let day = match (at / 1440).saturating_sub(f.minute / 1440) {
                0 => "",
                1 => "tomorrow ",
                _ => "later ",
            };
            ui.horizontal_wrapped(|ui| {
                ui.weak(format!("{day}{}", clock(*at)));
                ui.label(text);
                let first = d.people[*who].name.split(' ').next().unwrap_or("them");
                if ui.link(format!("Follow {first}")).clicked() {
                    go = Some(Destination::Follow(*who, None));
                }
                if ui.link(format!("Go to {}", d.rooms[*room].name)).clicked() {
                    go = Some(Destination::Room(*room, 40.));
                }
            });
        }
        if let Some(destination) = go {
            navigation::go(v, feed, watch, destination, Source::Scene);
        }
        ui.separator();
    }
    let mut incident_shown = road_story::show(ui, feed, v, watch);
    incident_shown |= power_story::show(ui, feed, v, watch);
    if let Some(miss) = &f.missed_freight {
        salt_story::show(ui, feed, v, watch, miss);
        ui.separator();
        incident_shown = true;
    }
    let mut previous = None;
    // Rows the outage card already tells, under its own steps.
    let power = power_story::read(feed);
    let mut stories: Vec<_> = news::filter_stories(&f.events, None, |event| {
        preview_story::incidents::salt_owns_event(f.missed_freight.as_ref(), event)
            || power.as_ref().is_some_and(|p| p.owns(event))
            || (incident_shown && f.road_beats.owns(event))
    })
    .collect();
    stories.sort_by_cached_key(|(section, event)| {
        let (cue, _) = director::story_subject(feed, event);
        (*section, std::cmp::Reverse(director::rank(cue)))
    });
    for (section, e) in stories.into_iter().take(40) {
        if previous != Some(section) {
            if previous.is_some() {
                ui.separator();
            }
            ui.strong(match section {
                Section::Highlights => "Top stories",
                Section::Arrivals => "Recent arrivals",
                Section::Local => "Around town",
            });
            previous = Some(section);
        }
        let place = news::place(e);
        let headline = news::headline(d, &f.events, e, &f.vessels);
        use crate::chronicle::Page;
        let account = f.tales.about_event(e);
        let destination = account.map_or(Page::Event(e.id), |story| Page::Story {
            category: story.category,
            opening: story.opening,
        });
        let mut text = if section == Section::Arrivals {
            egui::RichText::new(format!("{}   {headline}", story_time(e.time, f.minute)))
        } else {
            ui.label(
                egui::RichText::new(format!(
                    "{}   ·   {}",
                    story_time(e.time, f.minute),
                    d.rooms[place].name
                ))
                .size(12.),
            );
            egui::RichText::new(headline.as_str())
        };
        if section == Section::Highlights {
            text = text.size(15.).color(crate::theme::LAMP);
        }
        if ui.link(text).clicked() {
            navigation::go(
                v,
                feed,
                watch,
                Destination::Chronicle(destination),
                Source::Scene,
            );
        }
        if section == Section::Highlights {
            news::show_words(ui, d, &e.said);
            if let Some(old) = news::lead_in(&f.events, e) {
                ui.weak(format!("Earlier · {}", news::sentence(d, old, &f.vessels)));
            }
            if let Some(angle) = angle_buttons(ui, d, f, e) {
                show_news_story(v, feed, watch, e, angle);
            }
            if let Some(origin) = news::favor_origin(&f.events, e)
                && let Payload::Exchange { aid: Some(aid), .. } = &origin.payload
                && ui
                    .link(crate::why::favor_caption(d, origin, aid.helper))
                    .clicked()
            {
                navigation::go(
                    v,
                    feed,
                    watch,
                    Destination::Chronicle(crate::chronicle::Page::Event(origin.id)),
                    Source::Scene,
                );
            }
            if let Some((linked, angle)) = story_link_buttons(ui, d, f, e) {
                show_news_story(v, feed, watch, linked, angle);
            }
        }
        ui.add_space(3.);
    }
    if previous.is_none() && !incident_shown {
        ui.weak("All quiet for now.");
    }
}
