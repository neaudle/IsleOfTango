//! Observer aids that read the kernel's published frame and never write to it:
//! a village news feed of notable events, a census of what everyone is doing
//! now, bookmarks for residents and rooms, and an auto-camera that goes to
//! whatever is most worth watching. Only the camera and selection change.
use crate::{
    View,
    bridge::*,
    navigation::{self, Destination, Source},
};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use sim_core::{Act, Payload};
use std::collections::BTreeMap;

pub(crate) mod browse;
pub(crate) mod chronicle;
mod director;
mod home_routine;
pub(crate) mod island_life;
pub(crate) mod news;
pub(crate) mod power_story;
mod road_story;
mod salt_story;
mod shot;
mod thread;
mod travel_story;
pub(crate) mod watch_now;
mod watchlist;

/// Open the same News action used by the Harbor story button.
pub(crate) fn open_mended_harbor_news(v: &mut View, f: &Frame) -> Option<u64> {
    use crate::harbor_story::{Step, find};
    let report = news::stories(&f.events)
        .into_iter()
        .find_map(|(section, e)| {
            (section == news::Section::Highlights
                && e.kind == "harbor account"
                && Step::ALL
                    .iter()
                    .all(|&step| find(&f.events, e.id, step).is_some()))
            .then_some(e.id)
        })?;
    crate::panel::open_harbor_story(v, f, report);
    find(&v.story_events, report, Step::Fault).map(|e| e.id)
}

/// The news feed's headlines for these events, as the panel words them.
#[cfg(test)]
pub(crate) fn news_lines(d: &sim_core::Content, events: &[sim_core::Event]) -> Vec<String> {
    news::stories(events)
        .into_iter()
        .map(|(_, e)| news::sentence(d, e, &[]))
        .collect()
}

#[derive(Resource, Default)]
pub struct Watch {
    pub news: bool,
    pub(crate) island_life: island_life::Overview,
    /// The island chronicle window, including its physical logbook.
    pub(crate) chronicle: chronicle::Chronicle,
    pub marks: Vec<usize>,
    pub rooms: Vec<usize>,
    pub auto: bool,
    pub pip: bool,
    pub(crate) broadcast_pip: bool,
    hide_log: bool,
    hide_captions: bool,
    pip_view: View,
    manual_until: f64,
    news_filter: Option<news::Section>,
    pub(crate) capture_visit: bool,
    story_thread: Option<thread::StoryThread>,
    show_thread_top: bool,
    thread_seen: u64,
    director: director::Director,
    last_headline: Option<(u64, String)>,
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
    list_open: bool,
    /// How each bookmark looked when the viewer last saw it.
    seen: LastSeen,
    saved_seen: LastSeen,
}

pub(crate) fn pia_return_welcome(d: &sim_core::Content, e: &sim_core::Event) -> bool {
    e.system == "visit"
        && e.kind == "welcomed"
        && e.detail.contains("returning the welcome")
        && d.people[e.actor].name == "Pia Vale"
        && e.peer.is_some_and(|peer| d.people[peer].name == "Ana Li")
}

impl Watch {
    pub(crate) fn show_return_visit(&mut self, feed: &Feed, view: &mut View) -> bool {
        let events = &feed.view.events;
        let Some((welcome, invite)) = events.iter().find_map(|welcome| {
            if !pia_return_welcome(&feed.data, welcome) {
                return None;
            }
            let (invite, _) = news::visit_links(events, welcome);
            Some((welcome, invite?))
        }) else {
            return false;
        };
        let (_, answer) = news::visit_links(events, invite);
        let room = news::place(welcome);
        if answer.map(|event| event.id) != Some(welcome.id)
            || feed.view.poses[welcome.actor].room != room
            || feed.view.poses[welcome.peer.unwrap()].room != room
        {
            return false;
        }
        show_news_story(view, feed, self, welcome, Angle::Then(room));
        true
    }

    pub(crate) fn defer_broadcast(&mut self, now: f64) {
        self.manual_until = now + 4.;
    }

    /// The tour uses the same live subjects and navigation as the player's Watch menu.
    pub(crate) fn play_stories(&mut self, view: &mut View, feed: &Feed) {
        navigation::jump(view, self, |v, w| {
            v.quiet_ui = true;
            v.ferry = None;
            v.room = None;
            v.follow = false;
            v.inspect = false;
            v.peek = None;
            v.atlas = false;
            v.finder.open = false;
            w.chronicle.open = false;
            w.news = false;
            w.island_life.open = false;
        });
        self.auto = true;
        self.broadcast_pip = false;
        self.manual_until = 0.;
        self.director = director::Director::default();
        if feed.view.speed == 0 {
            let _ = feed.input.try_send(Cmd::Rate(10));
        }
    }

    pub(crate) fn next_story(&mut self) {
        self.director.next();
        self.manual_until = 0.;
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

    pub(crate) fn story_person(&self) -> Option<usize> {
        self.auto.then(|| self.director.target())??.resident()
    }

    pub(crate) fn story_controls(&mut self, ui: &mut egui::Ui, view: &mut View, feed: &Feed) {
        if !self.auto {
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
            if ui.button("Next story").clicked() {
                self.next_story();
            }
        });
    }

    pub fn direct(&mut self, now: f64, alpha: f32, feed: &Feed, view: &mut View) {
        view.story_room = None;
        let blocked = (view.quiet_ui && !self.auto)
            || view.follow
            || (self.auto && view.room.is_some())
            || view.atlas
            || view.finder.open
            || view.keyboard
            || (!view.quiet_ui && view.history && view.event.is_some())
            || (self.news && self.story_thread.is_some())
            || self.chronicle.open;
        if (!self.auto && !self.broadcast_pip) || blocked || now < self.manual_until {
            self.director = director::Director::default();
        } else if self.broadcast_pip {
            let first = !self.director.showing();
            self.director.frame(now, feed, &mut self.pip_view);
            if first {
                self.pip_view.focus = self.pip_view.aim;
                self.pip_view.span = self.pip_view.zoom;
            } else {
                self.pip_view.focus = self.pip_view.focus.lerp(self.pip_view.aim, alpha);
                self.pip_view.span += (self.pip_view.zoom - self.pip_view.span) * alpha;
            }
        } else {
            self.director.frame(now, feed, view);
            if view.quiet_ui
                && let Some(who) = self.story_person()
                && who != view.selected
            {
                crate::panel::select_resident(view, feed, who);
            }
        }
    }

    pub(crate) fn frame_bench_news(
        &mut self,
        now: f64,
        feed: &Feed,
        view: &mut View,
        main: bool,
        pip: bool,
    ) -> bool {
        self.news = true;
        self.director = director::Director::default();
        self.director.frame(now, feed, view);
        self.auto = main;
        self.broadcast_pip = pip;
        if pip {
            self.pip_view.floor = view.floor;
            self.pip_view.aim = view.aim;
            self.pip_view.focus = view.aim;
            self.pip_view.zoom = view.zoom;
            self.pip_view.span = view.zoom;
        }
        self.director.status().is_some_and(|(_, live)| live)
    }

    pub(crate) fn broadcast_view(&self) -> Option<&View> {
        (self.broadcast_pip && self.director.showing()).then_some(&self.pip_view)
    }

    fn broadcast_controls(&mut self, ui: &mut egui::Ui, view: &mut View) {
        let mode = if self.broadcast_pip {
            2
        } else {
            u8::from(self.auto)
        };
        let mut next = mode;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut next, 0, "Broadcast off");
            ui.selectable_value(&mut next, 1, "Main camera");
            ui.selectable_value(&mut next, 2, "Picture-in-picture");
        });
        if next != mode {
            if next == 1 {
                navigation::remember(view);
            }
            self.auto = next == 1;
            self.broadcast_pip = next == 2;
            self.director = director::Director::default();
        }
        ui.horizontal(|ui| {
            let mut log = !self.hide_log;
            ui.checkbox(&mut log, "Incident log");
            self.hide_log = !log;
            let mut captions = !self.hide_captions;
            ui.checkbox(&mut captions, "Captions");
            self.hide_captions = !captions;
        });
    }

    fn broadcast_caption(&self, ctx: &egui::Context, feed: &Feed) {
        let Some(phase) = self.director.phase() else {
            return;
        };
        let bottom = if self.broadcast_pip {
            let height = ctx.content_rect().height();
            (height / 3.).max(150. / ctx.pixels_per_point()) + 18.
        } else {
            14.
        };
        egui::Area::new(egui::Id::new("island-broadcast-caption"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-12., -bottom])
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(280.);
                    ui.strong(phase);
                    if !self.hide_captions
                        && let Some((headline, _)) = self.director.compact(feed)
                    {
                        ui.label(headline);
                    }
                });
            });
    }

    /// The home routine the broadcast is showing, for `--home-routines`.
    pub(crate) fn capture_routine(&self, feed: &Feed) -> Option<serde_json::Value> {
        self.director.routine(feed)
    }

    pub(crate) fn capture_story(&self, feed: &Feed) -> (Option<u64>, &'static str, Option<String>) {
        let Some((event, live)) = self.director.status() else {
            return (None, "waiting", None);
        };
        let subject = self.director.compact(feed).map(|(_, subject)| subject);
        (Some(event), if live { "live" } else { "earlier" }, subject)
    }

    pub(crate) fn compact_story(&mut self, feed: &Feed, view: &View) -> (String, Option<String>) {
        if self.auto && view.quiet_ui {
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
        if let Some(id) = view.event
            && let Some(event) = view
                .story_events
                .iter()
                .chain(feed.view.events.iter())
                .find(|e| e.id == id)
        {
            return (news::sentence(&feed.data, event, &feed.view.vessels), None);
        }
        if let Some((headline, subject)) = self.director.compact(feed) {
            return (headline, Some(subject));
        }
        let Some(newest) = feed.view.events.first().map(|e| e.id) else {
            return ("No headlines yet".into(), None);
        };
        if self.last_headline.as_ref().map(|(id, _)| *id) != Some(newest) {
            let headline = news::stories(&feed.view.events)
                .first()
                .map(|(_, event)| news::sentence(&feed.data, event, &feed.view.vessels))
                .unwrap_or_else(|| "No headlines yet".into());
            self.last_headline = Some((newest, headline));
        }
        (self.last_headline.as_ref().unwrap().1.clone(), None)
    }

    /// Capture aid: choose the newest top story about shared help (or else the
    /// newest top story) and show it from its recorded place or its resident
    /// now, as the News buttons do. Returns whether there was a story to show.
    pub fn show_story(&mut self, feed: &Feed, view: &mut View, now: bool) -> bool {
        let (d, f) = (&feed.data, &feed.view);
        let tops: Vec<_> = news::stories(&f.events)
            .into_iter()
            .filter(|(section, _)| *section == news::Section::Highlights)
            .map(|(_, e)| e)
            .collect();
        let Some(e) = tops
            .iter()
            .find(|e| matches!(e.payload, sim_core::Payload::Exchange { aid: Some(_), .. }))
            .or(tops.first())
        else {
            return false;
        };
        let a = news::angles(d, f, e);
        let Some(angle) = (if now {
            a.now.map(Angle::Now)
        } else {
            a.then.map(Angle::Then)
        }) else {
            return false;
        };
        println!(
            "News shows event {} from minute {} as {angle:?} at minute {}",
            e.id, e.time, f.minute
        );
        show_news_story(view, feed, self, e, angle);
        true
    }

    pub fn show_local_news(&mut self) {
        self.news_filter = Some(news::Section::Local);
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

/// The bookmarks kept in `path`. A missing or unreadable file means none.
#[cfg(test)]
fn read_bookmarks(
    path: &std::path::Path,
    names: &[&str],
    keys: &[&str],
) -> (Vec<usize>, Vec<usize>) {
    std::fs::read_to_string(path)
        .map(|text| bookmarks_parse(&text, names, keys))
        .unwrap_or_default()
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
    news_filter: Option<news::Section>,
    shown: Option<std::sync::Arc<Shown>>,
    island_life: island_life::Overview,
    chronicle_open: bool,
    chronicle_trail: browse::Trail<crate::chronicle::Page>,
    chronicle_query: crate::chronicle::search::Query,
    chronicle_result: Option<u64>,
}

impl Watch {
    pub(crate) fn panel_context(&self) -> PanelContext {
        PanelContext {
            news: self.news,
            news_filter: self.news_filter,
            shown: self.shown.clone(),
            island_life: self.island_life,
            chronicle_open: self.chronicle.open,
            chronicle_trail: self.chronicle.trail.clone(),
            chronicle_query: self.chronicle.query(),
            chronicle_result: self.chronicle.search.opened,
        }
    }

    pub(crate) fn restore_panels(&mut self, context: PanelContext) {
        self.news = context.news;
        self.news_filter = context.news_filter;
        self.shown = context.shown;
        self.island_life = context.island_life;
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

/// The two viewing choices under a headline: where it happened, and who to
/// follow now. Missing places or people show as disabled, never as a guess.
/// A visit told as one exchange: the welcome being returned and the return
/// visit itself, each with a camera link to the room where it happened.
fn visit_link_buttons<'a>(
    ui: &mut egui::Ui,
    d: &sim_core::Content,
    frame: &'a Frame,
    e: &sim_core::Event,
) -> Option<(&'a sim_core::Event, Angle)> {
    let (cause, answer) = news::visit_links(&frame.events, e);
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
            let button = if linked.kind == "welcomed" && cause.is_some_and(|c| c.id == linked.id) {
                format!("First visit · {}", d.rooms[room].name)
            } else if linked.kind == "welcomed" {
                format!("Return visit · {}", d.rooms[room].name)
            } else {
                format!("Invitation · {}", d.rooms[room].name)
            };
            if ui
                .small_button(button)
                .on_hover_text("Go to the room where this part of the visit happened.")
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
                let destination = matches!(e.payload, Payload::Decision(_));
                let label = if destination { "Destination" } else { "Then" };
                let button = ui.add(egui::Button::new(format!("{label} · {}", d.rooms[room].name)).small().wrap());
                let button = if destination {
                    button.on_hover_text("Go to the destination of this trip.")
                } else {
                    button.on_hover_text(format!(
                        "Go to where this was recorded ({}). The place is shown as it is now; nothing is replayed.",
                        story_time(e.time, frame.minute)
                    ))
                };
                if button.clicked() {
                    picked = Some(Angle::Then(room));
                }
            }
            None => {
                ui.add_enabled(false, egui::Button::new("Place not recorded").small());
            }
        }
        match a.now {
            Some(who) => {
                let name = &d.people[who].name;
                let label = if a.live {
                    format!("Live · follow {name}")
                } else {
                    format!("Now · follow {name}")
                };
                if ui
                    .add(egui::Button::new(label).small().wrap())
                    .on_hover_text(format!("{name} {}", news::doing(d, frame, who)))
                    .clicked()
                {
                    picked = Some(Angle::Now(who));
                }
                if let Some(other) = a.other
                    && ui
                        .add(egui::Button::new(format!("or {}", d.people[other].name)).small().wrap())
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
            None => {
                ui.add_enabled(false, egui::Button::new("No one from this story to follow").small());
            }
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
    target: sim_preview::incidents::Target,
    zoom: f32,
) {
    use sim_preview::incidents::Target;
    let destination = match target {
        Target::Resident(who) => Destination::Follow(who, Some(30.)),
        Target::Place(room) => Destination::Room(room, zoom),
    };
    navigation::go(v, feed, watch, destination, Source::Scene);
}

fn locate_object(v: &mut View, feed: &Feed, serial: u32) {
    use crate::chronicle::{Target, storied::current_target};
    let Some(thing) = feed.view.story_object(serial) else {
        return;
    };
    match current_target(&feed.data, thing.place, thing.user) {
        Some(Target::Place(room)) => crate::panel::open_room(v, feed, room, Some(40.)),
        Some(Target::Resident(who)) => {
            crate::panel::select(v, feed, who);
            v.follow = true;
            v.zoom = 30.;
        }
        _ => {}
    }
}

fn go(v: &mut View, feed: &Feed, who: usize) {
    if !feed.data.people[who].is_active() {
        crate::panel::select(v, feed, who);
        return;
    }
    crate::navigation::remember(v);
    v.ferry = None;
    v.room = None;
    v.selected = who;
    v.inspect = true;
    v.follow = true;
    v.zoom = 30.;
    if v.peek.and_then(crate::finder::Target::resident).is_none() {
        let _ = feed.input.try_send(Cmd::Select(who));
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

    island_life::window(ctx, &feed, v, &mut watch);
    if v.quiet_ui {
        return Ok(());
    }
    watchlist::window(ctx, &feed, v, &mut watch);
    watch.chronicle.window(ctx, &feed, v);
    if watch.thread_seen != f.total {
        watch.thread_seen = f.total;
        if let Some(story) = &mut watch.story_thread {
            story.update(f.events.iter().chain(&f.lost_story_events));
        }
    }

    watch.broadcast_caption(ctx, &feed);
    if !v.atlas
        && let Some(shown) = &watch.shown
        && shown.holds(v)
        && let Some(event) = &shown.event
    {
        travel_story::marker(ctx, *camera, &feed, event, shown.angle);
    }
    let mut open = watch.news;
    egui::Window::new("Village news")
        .open(&mut open)
        .default_pos([20., 80.])
        .default_width(380.)
        .max_height((ctx.content_rect().height() - 32.).max(120.))
        .show(ctx, |ui| {
            // What the village is doing at this minute.
            // Residents only: a visitor from the mainland is not one of the village.
            let mut census = BTreeMap::new();
            for (i, a) in f.poses.iter().enumerate() {
                if feed.data.people.get(i).is_some_and(|p| p.is_tourist()) {
                    continue;
                }
                *census.entry(a.act).or_insert(0usize) += 1;
            }
            let acts = [
                (Act::Sleep, "asleep"),
                (Act::Work, "working"),
                (Act::Assist, "helping"),
                (Act::Eat, "eating"),
                (Act::Talk, "talking"),
                (Act::Personal, "at a pastime"),
                (Act::Travel, "travelling"),
                (Act::Rest, "resting"),
            ];
            let line: Vec<String> = acts
                .iter()
                .filter_map(|(a, what)| census.get(a).map(|count| format!("{count} {what}")))
                .collect();
            ui.label(format!("{}  {}", clock(f.minute), line.join(" · ")));
            ui.separator();
            watch.broadcast_controls(ui, v);
            ui.horizontal(|ui| {
                if ui.button("★ Bookmark selected").clicked() && !watch.marks.contains(&v.selected)
                {
                    watch.marks.push(v.selected);
                }
                if let Some(j) = v.room
                    && ui.button("★ Bookmark room").clicked()
                    && !watch.rooms.contains(&j)
                {
                    watch.rooms.push(j);
                }
            });
            if v.follow {
                if v.ferry.is_some() {
                    ui.strong("Camera locked to the ferry");
                } else {
                    ui.strong(format!("Camera locked to {}", d.people[v.selected].name));
                }
                if ui.small_button("Release camera lock").clicked() {
                    v.follow = false;
                    v.ferry = None;
                }
            } else if let Some(room) = v.room.filter(|_| !watch.broadcast_pip) {
                ui.strong(format!("Camera at {}", d.rooms[room].name));
                if (watch.auto || watch.broadcast_pip) && ui.small_button("Release place lock").clicked() {
                    v.room = None;
                }
            } else if watch.auto || watch.broadcast_pip {
                watch.director.news(ui, &feed, !watch.hide_captions);
                if let Some((id, _)) = watch.director.status()
                    && ui.small_button("Read this incident").clicked()
                {
                    navigation::go(v, &feed, &mut watch,
                        Destination::Chronicle(crate::chronicle::Page::Event(id)), Source::Scene);
                }
            } else {
                ui.weak("Free camera");
            }
            // Forget the choice once the viewer moves the camera elsewhere.
            if watch.shown.as_ref().is_some_and(|shown| !shown.holds(v)) {
                watch.shown = None;
            }
            if let Some(shown) = watch.shown.clone() {
                let (title, lines) = shown.lines(d, f);
                ui.colored_label(egui::Color32::from_rgb(255, 208, 114), title);
                for line in lines {
                    ui.weak(line);
                }
                if let Some(event) = &shown.event
                    && let Some((event, angle)) = travel_story::history(ui, d, f, event)
                {
                    show_news_story(v, &feed, &mut watch, event, angle);
                }
            }
            let mut drop_person = None;
            let mut drop_room = None;
            ui.horizontal_wrapped(|ui| {
                for &i in &watch.marks {
                    let name = d.people.get(i).map_or("Unknown resident", |p| &p.name);
                    if ui.button(format!("★ {name}")).clicked() && i < d.people.len() {
                        go(v, &feed, i);
                    }
                    if ui
                        .small_button("x")
                        .on_hover_text("Remove bookmark")
                        .clicked()
                    {
                        drop_person = Some(i);
                    }
                }
                for &j in &watch.rooms {
                    let name = d.rooms.get(j).map_or("Unknown place", |r| &r.name);
                    if ui.button(format!("★ {name}")).clicked() {
                        crate::panel::open_room(v, &feed, j, Some(40.));
                    }
                    if ui.small_button("x").clicked() {
                        drop_room = Some(j);
                    }
                }
            });
            if let Some(i) = drop_person {
                watch.marks.retain(|&m| m != i);
            }
            if let Some(j) = drop_room {
                watch.rooms.retain(|&m| m != j);
            }
            ui.separator();
            if watch.hide_log {
                return;
            }
            if ui.small_button("Browse past incidents").clicked() {
                navigation::go(v, &feed, &mut watch,
                    Destination::Chronicle(crate::chronicle::Page::Logbook), Source::Scene);
            }
            use news::Section;
            let views = [
                (None, "All"),
                (Some(Section::Highlights), "Top stories"),
                (Some(Section::Arrivals), "Arrivals"),
                (Some(Section::Local), "Around town"),
            ];
            ui.horizontal_wrapped(|ui| {
                for (filter, name) in views {
                    ui.selectable_value(&mut watch.news_filter, filter, name);
                }
            });
            let page = views
                .iter()
                .position(|(section, _)| *section == watch.news_filter);
            // Account for the controls above the list and the window bottom.
            // A screen-relative height alone can put the last row outside the
            // window, where it is clipped but cannot be scrolled into view.
            let screen_bottom = ctx.content_rect().bottom() - 16.;
            let visible_height = (screen_bottom - ui.cursor().top() - 12.).max(0.);
            let list_height = ui.available_height().min(visible_height).min(520.);
            let mut scroll = egui::ScrollArea::vertical()
                .id_salt(("news-feed-section", page))
                .max_height(list_height)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
            if std::mem::take(&mut watch.show_thread_top) {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            scroll.show(ui, |ui| {
                if let Some(last) = f.lost_story_events.first()
                    && ui.small_button("Read latest lost & found story").clicked()
                {
                    let mut story = thread::StoryThread::new(last);
                    story.update(f.events.iter().chain(&f.lost_story_events));
                    watch.story_thread = Some(story);
                }
                if let Some(story) = &watch.story_thread {
                    let mut destination = None;
                    let close = ui
                        .horizontal(|ui| {
                            ui.strong("Story thread");
                            ui.small_button("Close thread").clicked()
                        })
                        .inner;
                    ui.weak("Recorded events only. Follow a person or revisit where it happened.");
                    for e in story.steps() {
                        let j = news::place(e);
                        ui.label(format!(
                            "Day {} · {} · {}",
                            e.time / 1440 + 1,
                            clock(e.time),
                            thread::phase(e)
                        ));
                        ui.label(thread::sentence(d, e, &f.vessels));
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .link(format!("Follow {}", d.people[e.actor].name))
                                .clicked()
                            {
                                destination = Some(Destination::Follow(e.actor, None));
                            }
                            if let Some(peer) = e.peer.filter(|&p| p != e.actor)
                                && ui.link(format!("Follow {}", d.people[peer].name)).clicked()
                            {
                                destination = Some(Destination::Follow(peer, None));
                            }
                            if ui.link(format!("Go to {}", d.rooms[j].name)).clicked() {
                                destination = Some(Destination::Room(j, 40.));
                            }
                        });
                        ui.add_space(4.);
                    }
                    if let Some(destination) = destination {
                        navigation::go(v, &feed, &mut watch, destination, Source::Scene);
                    }
                    if close {
                        watch.story_thread = None;
                    }
                    ui.separator();
                }
                    if !watch.capture_visit
                        && let Some(moment) = &f.workshop_news
                        && matches!(watch.news_filter, None | Some(Section::Highlights))
                        && (moment.what == "tool-checkout/return"
                            || !f.events.iter().any(|e| e.id == moment.event))
                    {
                        ui.label(format!(
                            "{}   ·   {}",
                            story_time(moment.time, f.minute),
                            d.rooms[moment.room].name
                        ));
                        ui.label(
                            egui::RichText::new(&moment.detail)
                                .size(15.)
                                .color(egui::Color32::from_rgb(255, 208, 114)),
                        );
                        // Keep the workshop story navigable after the log rolls over.
                        let older = sim_core::Event {
                            actor: moment.actor,
                            peer: moment.peer,
                            room: moment.room,
                            time: moment.time,
                            id: moment.event,
                            parents: vec![],
                            links: Vec::new(),
                            system: String::new(),
                            kind: String::new(),
                            outcome: sim_core::Outcome::Fine,
                            detail: String::new(),
                            payload: sim_core::Payload::Failure,
                        };
                        let event = f.events.iter().find(|e| e.id == moment.event).unwrap_or(&older);
                        if let Some(angle) = angle_buttons(ui, d, f, event) {
                            show_news_story(v, &feed, &mut watch, event, angle);
                        }
                        ui.separator();
                    }
                    let mut incident_shown = false;
                    if !watch.capture_visit && matches!(watch.news_filter, None | Some(Section::Highlights)) {
                        incident_shown |= road_story::show(ui, &feed, v, &mut watch);
                        incident_shown |= power_story::show(ui, &feed, v, &mut watch);
                        if let Some(miss) = &f.missed_freight {
                            salt_story::show(ui, &feed, v, &mut watch, miss);
                            ui.separator();
                            incident_shown = true;
                        }
                    }
                    let mut previous = None;
                    // Rows the outage card already tells, under its own steps.
                    let power = power_story::read(&feed)
                        .filter(|_| matches!(watch.news_filter, None | Some(Section::Highlights)));
                    let mut stories: Vec<_> = news::filter_stories(&f.events, watch.news_filter, |event| {
                        sim_preview::incidents::salt_owns_event(f.missed_freight.as_ref(), event)
                            || power.as_ref().is_some_and(|p| p.owns(event))
                            || (incident_shown && !watch.capture_visit && f.road_beats.owns(event))
                            || (matches!(watch.news_filter, None | Some(Section::Highlights))
                                && f.workshop_news.as_ref().is_some_and(|moment| {
                                    moment.what == "tool-checkout/return" && moment.event == event.id
                                }))
                    }).collect();
                    stories.sort_by_cached_key(|(section, event)| {
                        let (cue, _) = director::story_subject(&feed, event);
                        (*section, std::cmp::Reverse(director::rank(cue)))
                    });
                    if watch.capture_visit
                        && let Some(welcome) = f.events.iter().find(|e| pia_return_welcome(d, e))
                    {
                        let (invite, _) = news::visit_links(&f.events, welcome);
                        stories.sort_by_key(|(_, event)| {
                            if event.id == welcome.id {
                                0
                            } else if invite.is_some_and(|invite| event.id == invite.id) {
                                1
                            } else {
                                2
                            }
                        });
                    }
                    for (section, e) in stories.into_iter().take(40) {
                        if previous != Some(section) {
                            if previous.is_some() {
                                ui.separator();
                            }
                            if watch.news_filter.is_none() {
                                ui.strong(match section {
                                    Section::Highlights => "Top stories",
                                    Section::Arrivals => "Recent arrivals",
                                    Section::Local => "Around town",
                                });
                            }
                            previous = Some(section);
                        }
                        let place = news::place(e);
                        let headline = news::sentence(d, e, &f.vessels);
                        let mut text = if section == Section::Arrivals {
                            egui::RichText::new(format!(
                                "{}   {headline}",
                                story_time(e.time, f.minute)
                            ))
                        } else {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}   ·   {}",
                                    story_time(e.time, f.minute),
                                    d.rooms[place].name
                                ))
                                .size(12.),
                            );
                            egui::RichText::new(headline)
                        };
                        if section == Section::Highlights {
                            text = text.size(15.).color(egui::Color32::from_rgb(255, 208, 114));
                        }
                        if section == Section::Highlights {
                            if ui.link(text).clicked() {
                                navigation::go(v, &feed, &mut watch,
                                    Destination::Chronicle(crate::chronicle::Page::Event(e.id)),
                                    Source::Scene);
                            }
                            if let Some(old) = news::lead_in(&f.events,e) {
                                ui.weak(format!("Earlier · {}", news::sentence(d, old, &f.vessels)));
                            }
                            if let Some(angle) = angle_buttons(ui, d, f, e) {
                                show_news_story(v, &feed, &mut watch, e, angle);
                            }
                            if let Some(origin) = news::favor_origin(&f.events, e)
                                && let Payload::Exchange { aid: Some(aid), .. } = &origin.payload
                                && ui.link(crate::why::favor_caption(d, origin, aid.helper)).clicked()
                            {
                                navigation::go(v, &feed, &mut watch,
                                    Destination::Chronicle(crate::chronicle::Page::Event(origin.id)),
                                    Source::Scene);
                            }
                            if let Some((linked, angle)) = visit_link_buttons(ui, d, f, e) {
                                show_news_story(v, &feed, &mut watch, linked, angle);
                            }
                            if let Some(report) = crate::harbor_story::report_of(e, &f.events)
                                && ui
                                    .small_button("Harbor story · fault to repair")
                                    .on_hover_text(
                                        "Open the Log on this report: the fault that was seen, who was told, and the repair it led to.",
                                    )
                                    .clicked()
                            {
                                crate::panel::open_harbor_story(v, f, report);
                            }
                        } else if ui.link(text).clicked() {
                            navigation::go(v, &feed, &mut watch,
                                Destination::Chronicle(crate::chronicle::Page::Event(e.id)),
                                Source::Scene);
                        }
                        if let sim_core::Payload::Surge { starts, ends, .. } = e.payload
                            && let Some(incident) = f
                                .chronicle
                                .incidents
                                .iter()
                                .rev()
                                .find(|i| (i.starts, i.ends) == (starts, ends))
                            && ui.small_button("Whole incident").clicked()
                        {
                            navigation::go(
                                v,
                                &feed,
                                &mut watch,
                                Destination::Chronicle(crate::chronicle::Page::Incident(incident.id)),
                                Source::Scene,
                            );
                        }
                        use crate::chronicle::logbook::Category;
                        let episode_category = match &e.payload {
                            sim_core::Payload::Potluck { .. } => Some(Category::Gatherings),
                            sim_core::Payload::FerryService { .. } => Some(Category::Disruptions),
                            _ => None,
                        };
                        if let Some(category) = episode_category
                            && let Some(story) = f.logbook().entries(category)
                                .rev()
                                .find(|row| row.event == e.id)
                                .and_then(|row| row.story)
                            && ui.small_button("Read episode").clicked()
                        {
                            navigation::go(
                                v,
                                &feed,
                                &mut watch,
                                Destination::Chronicle(crate::chronicle::Page::LogbookStory(story)),
                                Source::Scene,
                            );
                        }
                        if e.system == "potluck"
                            && matches!(
                                e.kind.as_str(),
                                "returned favor"
                                    | "cleared yard"
                                    | "called on"
                                    | "asked to co-host"
                                    | "counter short"
                            )
                            && ui.small_button("Trace the supper in the Log").clicked()
                        {
                            navigation::go(
                                v,
                                &feed,
                                &mut watch,
                                Destination::Chronicle(crate::chronicle::Page::Event(e.id)),
                                Source::Scene,
                            );
                        }
                        if let Some(rescue) = news::thanked_rescue(&f.events, e)
                            && ui
                                .small_button("The rescue")
                                .on_hover_text(rescue.detail.as_str())
                                .clicked()
                        {
                            navigation::go(
                                v,
                                &feed,
                                &mut watch,
                                Destination::Chronicle(crate::chronicle::Page::Event(rescue.id)),
                                Source::Scene,
                            );
                        }
                        if let Some(cup) = news::thanks_returned(&f.events, e)
                            && ui
                                .small_button("The bonfire that thanked them")
                                .on_hover_text(cup.detail.as_str())
                                .clicked()
                        {
                            navigation::go(
                                v,
                                &feed,
                                &mut watch,
                                Destination::Chronicle(crate::chronicle::Page::Event(cup.id)),
                                Source::Scene,
                            );
                        }
                        if let Some(plate) = news::shared_plate(&f.events, e)
                            && ui
                                .small_button("The favourite they shared")
                                .on_hover_text(plate.detail.as_str())
                                .clicked()
                        {
                            navigation::go(
                                v,
                                &feed,
                                &mut watch,
                                Destination::Chronicle(crate::chronicle::Page::Event(plate.id)),
                                Source::Scene,
                            );
                        }
                    if thread::can_open(e)
                        && ui
                            .small_button("Read the thread")
                            .on_hover_text("Pin the events behind this story")
                            .clicked()
                    {
                        let mut story = thread::StoryThread::new(e);
                        story.update(f.events.iter().chain(&f.lost_story_events));
                        watch.story_thread = Some(story);
                        watch.show_thread_top = true;
                    }
                        ui.add_space(3.);
                    }
                    if previous.is_none() && !incident_shown {
                        ui.weak(if watch.news_filter.is_some() {
                            "No recent stories here."
                        } else {
                            "All quiet for now."
                        });
                    }
                });
        });
    watch.news = open;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_dates_event_labels_at_the_calendar_boundary() {
        assert_eq!(story_time(1439, 1439), "23:59");
        assert_eq!(story_time(1439, 1440), "yesterday at 23:59");
        assert_eq!(story_time(1439, 2880), "2 days ago at 23:59");
        assert_eq!(story_time(1440, 1439), "day 2, 00:00");
    }

    #[test]
    fn news_live_story_separates_then_from_now_and_tracks_the_live_resident() {
        // Any Highlights story still under way will do: News no longer shows
        // ordinary help exchanges, and a workshop repair request is never live
        // because the asker waits instead of working alongside the repairer.
        let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let mut found = None;
        for minute in (360..3 * 1440).step_by(3) {
            sim.advance(minute);
            let frame = Frame::read(&sim, 0);
            let d = &sim.state().data;
            found = news::stories(&frame.events)
                .into_iter()
                .filter(|(section, _)| *section == news::Section::Highlights)
                .map(|(_, e)| e)
                .find(|e| news::angles(d, &frame, e).live)
                .cloned();
            if found.is_some() {
                break;
            }
        }
        let event = found.expect("a live Highlights story in the first days at seed 42");
        let d = sim.state().data.clone();
        let frame = Frame::read(&sim, 0);
        let live = news::angles(&d, &frame, &event);
        let who = director::live_resident(&frame, &event).expect("a live story has a resident");
        assert_eq!(live.now, Some(who));
        assert_eq!(live.then, Some(news::place(&event)));
        let now = Shown::of(&d, &frame, &event, Angle::Now(who));
        let (title, _) = now.lines(&d, &frame);
        assert!(title.starts_with("Live · "), "{title}");
        println!(
            "live minute {} ({}/{}): {title}",
            frame.minute, event.system, event.kind
        );

        // The action ends; the same choice now says it shows the present.
        let start = frame.minute;
        let mut minute = start;
        let (frame, after) = loop {
            minute += 3;
            assert!(
                minute < start + 2 * 1440,
                "the {}/{} story never stopped being live",
                event.system,
                event.kind
            );
            sim.advance(minute);
            let frame = Frame::read(&sim, 0);
            let after = news::angles(&d, &frame, &event);
            if !after.live {
                break (frame, after);
            }
        };
        assert!(
            after.now.is_some(),
            "someone from the story is still on the island"
        );
        assert_ne!(after.other, after.now);
        let (title, lines) = now.lines(&d, &frame);
        println!("later minute {}: {title} / {lines:?}", frame.minute);
        assert!(title.starts_with(&format!("Now, {}", clock(frame.minute))));
        assert!(lines[0].contains(&story_time(event.time, frame.minute)));
        let place = Shown::of(&d, &frame, &event, Angle::Then(news::place(&event)));
        let (title, lines) = place.lines(&d, &frame);
        println!("later minute {}: {title} / {lines:?}", frame.minute);
        assert_eq!(
            title,
            format!(
                "Then · where it happened: {}",
                story_time(event.time, frame.minute)
            )
        );
        assert!(lines[0].starts_with(&d.rooms[news::place(&event)].name));
        assert!(lines[0].ends_with("Nothing is replayed."));
    }

    #[test]
    fn news_boat_assist_live_follows_launch_and_then_frames_breakdown() {
        use crate::navigation::Destination;

        // Use the same seed-42 breakdown as Preview's --boat-assist.
        let mut sim = sim_core::Sim::boat_assist_scene(false);
        let start = Frame::read(&sim, 0).minute;
        for minute in start..start + 1440 {
            sim.advance(minute);
            let frame = Frame::read(&sim, 0);
            let Some(event) = news::stories(&frame.events)
                .into_iter()
                .map(|(_, event)| event)
                .find(|event| event.system == "boat-assist" && event.kind == "launched")
            else {
                continue;
            };
            let Payload::BoatAssist {
                water,
                occupant,
                helper: Some(helper),
                craft: Some(_),
                ..
            } = event.payload
            else {
                panic!("the launch must identify the breakdown and the crew");
            };

            let d = &sim.state().data;
            let water_name = &d.rooms[water].name;
            assert_eq!(d.rooms[water].key, "sea-south-shoals");
            assert_eq!(d.people[helper].name, "Min Wu");
            assert_eq!(d.people[occupant].name, "Tess Pike");
            assert_ne!(frame.poses[helper].room, water);

            let angles = news::angles(d, &frame, event);
            assert!(angles.live);
            assert_eq!(angles.now, Some(helper));
            assert_eq!(angles.then, Some(water));

            let live = Shown::of(d, &frame, event, Angle::Now(angles.now.unwrap()));
            assert!(matches!(live.destination(), Destination::Follow(who, _) if who == helper));
            let (title, lines) = live.lines(d, &frame);
            assert!(title.starts_with("Live · Min Wu "), "{title}");
            assert_eq!(
                lines,
                vec![format!(
                    "Showing the response, away from {water_name} where it began: {}.",
                    story_time(event.time, frame.minute)
                )]
            );

            let then = Shown::of(d, &frame, event, Angle::Then(angles.then.unwrap()));
            assert!(matches!(then.destination(), Destination::Room(room, _) if room == water));
            let (title, lines) = then.lines(d, &frame);
            assert!(title.starts_with("Then · where it happened"));
            assert!(lines[0].starts_with(water_name.as_str()));
            println!("Boat-assist launch in News at minute {}", frame.minute);
            return;
        }
        panic!("the seed-42 breakdown never showed a launch in News");
    }

    #[test]
    fn news_story_without_a_surviving_person_or_place_offers_nothing_to_show() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let frame = Frame::read(&sim, 0);
        let d = &sim.state().data;
        let gone = sim_core::Event {
            actor: d.people.len() + 3,
            peer: Some(d.people.len() + 4),
            room: d.rooms.len() + 7,
            time: 400,
            id: 1,
            parents: vec![],
            links: Vec::new(),
            system: "work".into(),
            kind: "dark".into(),
            outcome: sim_core::Outcome::Fine,
            detail: String::new(),
            payload: sim_core::Payload::Failure,
        };
        assert_eq!(
            news::angles(d, &frame, &gone),
            news::Angles {
                then: None,
                now: None,
                other: None,
                live: false
            }
        );
        let shown = Shown::of(d, &frame, &gone, Angle::Now(gone.actor));
        let (title, lines) = shown.lines(d, &frame);
        assert!(title.ends_with("Someone is not on the island"), "{title}");
        assert!(lines[0].contains("an unrecorded place"));
    }

    const NAMES: [&str; 3] = ["Eva Holt", "Mona Lim", "Ari Sand"];
    const KEYS: [&str; 2] = ["bakery", "harbor_inn"];

    /// A fresh path for one test, in the system's temporary folder.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("tango-bookmarks-{}", std::process::id()));
        let path = dir.join(name);
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn bookmarks_file_writes_one_line_per_name_and_key() {
        let path = scratch("write/preview-bookmarks.txt");
        write_bookmarks(&path, &bookmarks_text(&[1, 0], &[1], &NAMES, &KEYS)).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "resident Mona Lim\nresident Eva Holt\nroom harbor_inn\n"
        );
    }

    #[test]
    fn bookmarks_file_reads_back_what_it_wrote() {
        let path = scratch("round-trip.txt");
        write_bookmarks(&path, &bookmarks_text(&[2, 0], &[0, 1], &NAMES, &KEYS)).unwrap();
        assert_eq!(
            read_bookmarks(&path, &NAMES, &KEYS),
            (vec![2, 0], vec![0, 1])
        );
    }

    #[test]
    fn bookmarks_file_follows_names_when_content_is_reordered() {
        let path = scratch("reordered.txt");
        write_bookmarks(&path, &bookmarks_text(&[0], &[0], &NAMES, &KEYS)).unwrap();
        let names = ["Ari Sand", "Eva Holt"];
        let keys = ["harbor_inn", "bakery"];
        assert_eq!(read_bookmarks(&path, &names, &keys), (vec![1], vec![1]));
    }

    #[test]
    fn watchlist_shows_movement_after_restoring_bookmarks() {
        use crate::finder::Target;
        use sim_core::{Act, Sim, VILLAGE};

        let mut sim = Sim::new(42, VILLAGE);
        sim.advance(8 * 60);
        let before = crate::bridge::Frame::read(&sim, 0);
        let data = sim.state().data.clone();
        let names: Vec<_> = data
            .people
            .iter()
            .map(|person| person.name.as_str())
            .collect();
        let keys: Vec<_> = data.rooms.iter().map(|room| room.key.as_str()).collect();

        let (resident, after) = (8 * 60 + 5..12 * 60)
            .step_by(5)
            .find_map(|minute| {
                sim.advance(minute);
                let frame = crate::bridge::Frame::read(&sim, 0);
                let resident = before
                    .poses
                    .iter()
                    .zip(&frame.poses)
                    .position(|(old, new)| {
                        old.act != Act::Travel
                            && new.act != Act::Travel
                            && old.room != new.room
                            && old.room < keys.len()
                            && new.room < keys.len()
                    })?;
                Some((resident, frame))
            })
            .expect("a resident moves during the morning");
        let pin = Target::Resident(resident);
        let mut first = Watch::new(true);
        first.restore_bookmarks(&format!("resident {}\n", names[resident]), &names, &keys);
        assert_eq!(first.marks, vec![resident]);
        assert!(first.seen.is_empty());
        first.refresh_seen(&data, &before, &View::default());

        let path = scratch("last-seen.txt");
        write_bookmarks(&path, &first.bookmark_text(&names, &keys)).unwrap();
        let mut restarted = Watch::new(true);
        restarted.restore_bookmarks(&std::fs::read_to_string(&path).unwrap(), &names, &keys);
        restarted.refresh_seen(&data, &after, &View::default());

        let change = watchlist::row(&data, &after, pin, restarted.seen.get(&pin), false);
        assert_eq!(
            change.change,
            format!(
                "Since 08:00: moved from {} to {}",
                data.rooms[before.poses[resident].room].name,
                data.rooms[after.poses[resident].room].name,
            )
        );
        assert!(change.fresh);
    }

    #[test]
    fn bookmarks_file_skips_unknown_entries() {
        let path = scratch("unknown.txt");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "resident Nobody Here\nroom gone_room\nresident Ari Sand\n\
             junk line\nroom bakery\nresident Ari Sand\n\n",
        )
        .unwrap();
        assert_eq!(read_bookmarks(&path, &NAMES, &KEYS), (vec![2], vec![0]));
    }

    #[test]
    fn bookmarks_file_missing_means_no_bookmarks() {
        let path = scratch("never-written.txt");
        assert_eq!(read_bookmarks(&path, &NAMES, &KEYS), (vec![], vec![]));
        // A folder in the file's place cannot be read as text either.
        let dir = scratch("a-folder");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(read_bookmarks(&dir, &NAMES, &KEYS), (vec![], vec![]));
    }
}
