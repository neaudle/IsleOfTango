//! Observer aids that read the published frame and never write to it: the
//! wording of events, pinned residents and places, and the story tour's auto-camera.
use crate::{
    View,
    bridge::*,
    navigation::{self, Source},
};
use crate::console::Keys as _;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

pub(crate) mod browse;
pub(crate) mod chronicle;
mod director;
mod exchange;
pub(crate) mod habit;
mod home_routine;
pub(crate) mod lens;
pub(crate) mod news;
pub(crate) mod power_story;
mod shot;
pub(crate) mod sight;
pub(crate) mod watch_now;
pub(crate) mod watchlist;

#[derive(Resource, Default)]
pub struct Watch {
    /// The island chronicle window, including its physical logbook.
    pub(crate) chronicle: chronicle::Chronicle,
    pub marks: Vec<usize>,
    pub rooms: Vec<usize>,
    pub auto: bool,
    /// Keep just the subject, subtitles and entry points into the live scene.
    pub(crate) cinema: bool,
    revealing: bool,
    director: director::Director,
    pub(crate) soccer: Option<crate::field_game::broadcast::Broadcast>,
    // The director measures reading time in real seconds. A replay may
    // borrow the screen for minutes in the middle of a live sentence.
    replay_since: Option<f64>,
    replay_seconds: f64,
    /// Keeps a close shot on someone it can see.
    guard: sight::Guard,
    /// Whether bookmarks are read from and saved to `BOOKMARKS_FILE`. Off for
    /// capture runs, so a capture never depends on or changes the file.
    persist: bool,
    /// The file has been read (on the first frame), or never will be.
    loaded: bool,
    /// The bookmarks as last read or written, so the file is saved only when
    /// they change.
    saved: (Vec<usize>, Vec<usize>),
    /// The trail the viewer took from an empty place to the one who was
    /// missed (`habit.rs`).
    pub(crate) trail: Option<habit::Trail>,
    /// The watchlist is expanded. Collapsed by default.
    pub(crate) list_open: bool,
    /// How each bookmark looked when the viewer last saw it.
    seen: LastSeen,
    /// Most recent live subjects, independent of saved bookmarks.
    channels: Vec<(usize, watchlist::Seen)>,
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
            self.soccer = None;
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
        });
        self.soccer = None;
        self.auto = true;
        self.director = director::Director::default();
        if feed.view.speed == 0 {
            let _ = feed.input.try_send(Cmd::Rate(10));
        }
    }

    pub(crate) fn soccer(&mut self, v: &mut View, feed: &Feed, game: &sim_core::field_game::FieldGame) {
        navigation::jump(v, self, |v, w| {
            w.stop_tour(v);
            w.chronicle.open = false;
            v.join = false;
            v.follow = false;
            v.embodiment = None;
            v.room = None;
            v.ferry = None;
            v.peek = None;
            v.peek_ferry = None;
            v.finder.open = false;
            v.inspect = false;
            v.atlas = false;
            v.quiet_ui = true;
            v.cut = false;
            w.soccer = Some(crate::field_game::broadcast::Broadcast::start(feed, game, v));
        });
        self.director = default();
        self.auto = true;
        self.cinema = true;
        if feed.view.speed != 1 && !crate::capture_run() {
            let _ = feed.input.try_send(Cmd::Rate(1));
        }
    }

    pub(crate) fn next_story(&mut self) {
        self.director.next();
    }

    /// Switch from the director or a saved scene to a resident's live channel.
    pub(crate) fn tune(&mut self, view: &mut View, feed: &Feed, who: usize) {
        if !feed.data.people.get(who).is_some_and(|p| p.is_active()) || who >= feed.view.poses.len() {
            return;
        }
        navigation::go(view, feed, self, navigation::Destination::Follow(who, None), Source::WatchActivity);
        self.chronicle.open = false;
        view.finder.open = false;
        view.quiet_ui = true;
        view.join = false;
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

    /// The one lit button when somebody is not where they always are: go
    /// and find them; once found, see whether it gets asked. True when it
    /// drew something.
    pub(crate) fn habit_offer(&mut self, ui: &mut egui::Ui, view: &mut View, feed: &Feed) -> bool {
        use crate::finder::{Action, Target, destination};
        let (d, f) = (&feed.data, &feed.view);
        if f.seek.is_some() {
            return false;
        }
        let on_air = self.auto.then(|| self.director.noticing(f)).flatten();
        let followed = (!self.auto && view.follow && view.embodiment.is_none())
            .then(|| habit::about(f, view.selected))
            .flatten();
        let Some(m) = on_air.or(followed).cloned() else {
            return false;
        };
        let first = |who: usize| d.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
        let with_missing = !self.auto && view.selected == m.who;
        if !with_missing {
            // Nothing to find once it has been asked, the look has gone
            // stale or the two are in one room.
            let apart = f.poses.get(m.by).zip(f.poses.get(m.who)).is_some_and(|(a, b)| a.room != b.room);
            if m.asked.is_some() || f.minute > m.at + 180 || !apart {
                return false;
            }
            let label = format!("Find {} · {}", first(m.who), habit::how_far(d, &m));
            if ui
                .add(crate::theme::primary(label))
                .on_hover_text(format!(
                    "{} only knows the place is empty. Go and see where {} really is.",
                    first(m.by),
                    first(m.who)
                ))
                .clicked()
            {
                navigation::go(view, feed, self, destination(Target::Resident(m.who), Action::Follow), Source::WatchActivity);
                self.auto = false;
                self.cinema = false;
                self.director = director::Director::default();
                self.trail = Some(habit::Trail { serial: m.serial, who: m.who, by: m.by });
            }
            return true;
        }
        // With the one who was missed: will the regular ask?
        let open = m.asked.is_none() && f.missed.iter().rev().take_while(|o| o.asked.is_none()).any(|o| o.serial == m.serial)
            && f.minute < m.at + 3 * 1440;
        if open
            && ui
                .add(crate::theme::primary(format!("Will {} ask?", first(m.by))))
                .on_hover_text(format!(
                    "Run the island forward, up to three days, to the moment {} asks {} where they were.",
                    first(m.by),
                    first(m.who)
                ))
                .clicked()
        {
            self.play_stories(view, feed);
            view.join = false;
            view.conversation_cues = true;
            let _ = feed.input.try_send(Cmd::Promise(Promise::Asked(m.serial)));
            return true;
        }
        if ui.key(format!("Back to {}", first(m.by))).clicked() {
            navigation::go(view, feed, self, destination(Target::Resident(m.by), Action::Follow), Source::WatchActivity);
        }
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
        // Once the talk has turned into the work it was about, the words are
        // over and the picture carries it.
        let scene = self.director.exchange.as_ref().filter(|scene| !scene.working())?;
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
                if t.end.is_none() && ui.key("Next on this trip").clicked() {
                    let _ = feed.input.try_send(Cmd::Promise(Promise::Trip(Some((t.serial, t.steps.len())))));
                }
                if !j.others.is_empty() {
                    ui.menu_button("Other parties", |ui| {
                        for (id, title) in &j.others {
                            if ui.key(title).clicked() {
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
                            if ui.key(label)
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
                            if ui.key(advice.words()).clicked() {
                                let _ = feed.input.try_send(Cmd::AdviseTrip(t.serial, advice));
                                ui.close();
                            }
                        }
                    });
                }
                if ui.key("Back to stories").clicked() { self.next_story(); }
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
                if ui.key(label).clicked() {
                    self.stay(view, feed);
                }
            }
            if feed.view.seek.is_some() {
                if ui.key("Stop searching").clicked() {
                    let _ = feed.input.try_send(Cmd::Rate(0));
                }
            } else {
                // The searches read as one group: each runs the island
                // forward until that kind of story begins.
                ui.add_space(10.);
                ui.label(egui::RichText::new("Skip ahead to").color(crate::theme::FADED));
                if ui.key("Next talk")
                    .on_hover_text("Run the island forward to a new conversation and watch from the first line")
                    .clicked()
                {
                    view.join = false;
                    view.conversation_cues = true;
                    let _ = feed.input.try_send(Cmd::Seek(sim_core::pursuits::Pursuit::Conversation));
                }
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
                        Promise::Invitation, "A promise".into(),
                        "Skip to two residents making plans. You can then skip to see if they keep them.".into(),
                    )
                };
                let mut chosen = ui.key(label).on_hover_text(hint).clicked().then_some(action);
                if action == Promise::Invitation && ui.key("Left waiting")
                    .on_hover_text("Skip to someone giving up on a meeting. You can follow the pair to see if they make up.")
                    .clicked()
                {
                    chosen = Some(Promise::LeftWaiting);
                }
                if action == Promise::Invitation && ui.key("Someone missed")
                    .on_hover_text("Skip to someone looking round for a regular who is not where they always are. You can go and find out why.")
                    .clicked()
                {
                    chosen = Some(Promise::Missed);
                }
                if ui.key("Night away").on_hover_text("Join an outing or run the island forward up to two weeks to find one.").clicked() {
                    chosen = Some(Promise::Trip(None));
                }
                if let Some(action) = chosen {
                    view.join = false;
                    view.conversation_cues = true;
                    let _ = feed.input.try_send(Cmd::Promise(action));
                }
            }
        });
    }

    pub fn direct(&mut self, now: f64, feed: &Feed, view: &mut View) {
        if feed.screened.is_some() {
            self.replay_since.get_or_insert(now);
            return;
        }
        if let Some(start) = self.replay_since.take() {
            self.replay_seconds += now - start;
        }
        if !self.auto {
            self.soccer = None;
        } else if let Some(camera) = &mut self.soccer {
            if camera.frame(now, feed, view) {
                return;
            }
            self.stop_tour(view);
            view.quiet_ui = false;
        }
        self.frame_story(now - self.replay_seconds, feed, view);
        // A close shot of a person, the director's or the player's own
        // follow, keeps that person in sight.
        let filmed = self.director.filmed().filter(|_| self.auto && view.quiet_ui);
        let followed = (view.follow
            && view.embodiment.is_none()
            && view.ferry.is_none()
            && !view.atlas
            && view.selected < feed.view.poses.len()
            && feed.view.poses[view.selected].voyage.is_none()
            && feed.fleet.passenger(view.selected).is_none())
        .then_some((view.selected, 0));
        // Paused, nobody moves and the player is looking: leave the lens be.
        let subject = filmed.or(followed).filter(|_| feed.view.speed != 0);
        self.guard.watch(now, feed, view, subject.map(|s| s.0), filmed.is_some(), subject.map_or(0, |s| s.1));
    }

    fn frame_story(&mut self, now: f64, feed: &Feed, view: &mut View) {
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
                    Some(Promise::Missed) => "Looking for someone who is not where they always are…".into(),
                    Some(Promise::Asked(_)) => "Waiting to see if it gets asked…".into(),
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
            // On the trail of someone who was missed, or with the regular
            // who missed them (`habit.rs`).
            if let Some(m) = habit::about(f, who) {
                if m.who == who {
                    let mut found = habit::found(&feed.data, f, m);
                    if let Some(outcome) = habit::outcome(&feed.data, f, m) {
                        found.push(' ');
                        found.push_str(&outcome);
                    }
                    return (found, None);
                }
                if f.minute <= m.at + 120 {
                    return (habit::caption(&feed.data, m), None);
                }
            }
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

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PanelContext {
    list_open: bool,
    chronicle_open: bool,
    chronicle_trail: browse::Trail<crate::chronicle::Page>,
    chronicle_query: crate::chronicle::search::Query,
    chronicle_result: Option<u64>,
}

impl Watch {
    pub(crate) fn panel_context(&self) -> PanelContext {
        PanelContext {
            list_open: self.list_open,
            chronicle_open: self.chronicle.open,
            chronicle_trail: self.chronicle.trail.clone(),
            chronicle_query: self.chronicle.query(),
            chronicle_result: self.chronicle.search.opened,
        }
    }

    pub(crate) fn restore_panels(&mut self, context: PanelContext) {
        self.list_open = context.list_open;
        self.chronicle.open = context.chronicle_open;
        self.chronicle.trail = context.chronicle_trail;
        self.chronicle.search.query = context.chronicle_query;
        self.chronicle.search.opened = context.chronicle_result;
    }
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
) -> Result {
    if view.saves.open { return Ok(()); }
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
