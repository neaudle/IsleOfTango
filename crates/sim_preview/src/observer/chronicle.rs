//! The Chronicle: the island's finished stories first, then its days, a
//! resident's diary and single moments. It reads the shared [`Book`] from the
//! frame and formats only the page on screen.
mod people;

use crate::console::Keys as _;
use super::browse::{Pages, Trail};
use crate::chronicle::search::{self as find, Found, Query, Record};
use crate::chronicle::stories::Tales;
use crate::chronicle::{self as book, Book, Entry, Page};
use crate::{
    View,
    bridge::{Cmd, Feed},
};
use bevy_egui::egui::{self, Color32, RichText};
use sim_core::narrative::{Beat, hm};
use sim_core::stories::Told;
use sim_core::{Content, Id};

const GOLD: Color32 = crate::theme::LAMP;
const TROUBLE: Color32 = crate::theme::TROUBLE;

impl Pages for Page {
    fn home() -> Self {
        Page::Overview
    }
    fn parent(self) -> Option<Self> {
        Book::parent(self)
    }
}

/// Whether the window is open and where in the chronicle it is.
#[derive(Default)]
pub(crate) struct Chronicle {
    pub(crate) open: bool,
    pub(super) trail: Trail<Page>,
    /// The history search, kept while the observer follows causes.
    pub(super) search: Finder,
    /// The page drawn last frame, to notice a return to the search.
    shown: Option<Page>,
    /// The resident whose days were last asked of the simulation.
    asked: Option<Id>,
    programme: Programme,
    highlights: bool,
    resident: Option<Id>,
}

/// The history search: what was asked and which result was opened last, so
/// coming back to the list finds the same search at the same row.
#[derive(Default)]
pub(crate) struct Finder {
    pub(crate) query: Query,
    /// The result last opened from the list; marked and scrolled to on return.
    pub(crate) opened: Option<u64>,
    /// Scroll the opened row into view on the next draw.
    reveal: bool,
    /// The last result, for this query and this read of the book.
    cache: Option<(Query, usize, usize, Found)>,
}

/// What a click in the chronicle asks for, handled after drawing.
enum Go {
    Page(Page),
    Resident(Id),
    Place(Id),
    LocateObject(u32),
    /// Open a search result on its own page, remembering the row.
    Result(u64),
    /// Back to the search the observer came from.
    Results,
    /// Show this story again where it happened (`screening`).
    Screen(Box<Told>),
}

/// Keep the diary tied to the day on the page, even as the live scene changes.
fn resident_row(
    ui: &mut egui::Ui,
    feed: &Feed,
    who: Id,
    diary_day: Option<u64>,
    go: &mut Option<Go>,
) {
    use crate::icons::{self, Icon};

    let (d, f) = (&feed.data, &feed.view);
    let Some(p) = d.people.get(who) else { return };
    let live = p.is_active() && who < f.poses.len();
    ui.horizontal_wrapped(|ui| {
        if live {
            let hint = if f.speed > 10 {
                "Follow on the island at 10×. Back returns to this page."
            } else {
                "Follow on the island at the current speed. Back returns to this page."
            };
            if icons::button(ui, Icon::Follow, "Follow now").on_hover_text(hint).clicked() {
                *go = Some(Go::Resident(who));
            }
        }
        if let Some(day) = diary_day {
            if ui.link(&p.name)
                .on_hover_text(format!("{}’s diary · Day {}", p.name, book::day_number(day)))
                .clicked()
            {
                *go = Some(Go::Page(Page::Life { who, day: Some(day) }));
            }
        } else {
            ui.strong(&p.name);
        }
        if live {
            ui.weak(super::news::doing(d, f, who));
        }
    });
}

impl Chronicle {
    /// Open the window on one resident's own days, latest first.
    pub(crate) fn open_life(&mut self, who: Id) {
        self.open = true;
        self.trail.open(Page::Life { who, day: None });
    }
    /// Open the window on a page (captures and tests).
    pub(crate) fn open_page(&mut self, page: Page) {
        self.open = true;
        self.trail.open(page);
    }
    /// Open the history search with this phrase.
    pub(crate) fn open_search(&mut self, text: &str) {
        self.open = true;
        self.search.query = Query {
            text: text.to_owned(),
            ..Query::default()
        };
        self.search.opened = None;
        self.trail.open(Page::Search);
    }
    /// The history search as it stands.
    pub(crate) fn query(&self) -> Query {
        self.search.query.clone()
    }
    /// Open one search result, remembering which row it was.
    pub(crate) fn open_result(&mut self, id: u64) {
        self.search.opened = Some(id);
        self.trail.open(Page::Event(id));
    }
    /// Return to the search the observer last opened a result from.
    fn back_to_results(&mut self) {
        if !self.trail.back_to(Page::Search) {
            self.trail.open(Page::Search);
        }
    }
    /// Call once per drawn frame: arriving back on the search scrolls to the
    /// row opened last.
    fn arrive(&mut self) {
        let page = self.trail.current();
        if page == Page::Search && self.shown != Some(Page::Search) {
            self.search.reveal = self.search.opened.is_some();
        }
        self.shown = Some(page);
    }

    pub(crate) fn read(&mut self, ui: &mut egui::Ui, feed: &Feed, v: &mut View) -> Option<Id> {
        if !self.open {
            return None;
        }
        let (d, f) = (&feed.data, &feed.view);
        let b: &Book = &f.chronicle;
        let name = |i: Id| {
            d.people
                .get(i)
                .map_or_else(|| "Someone".to_string(), |p| p.name.clone())
        };
        let title = |page| match page {
            Page::Object(serial) => f
                .story_object(serial)
                .map_or_else(|| book::title(b, page, name), |thing| thing.name.clone()),
            _ => book::title(b, page, name),
        };
        let mut go = None;
        self.programme.refresh(feed);
        let available = !v.rover.active && v.embodiment.is_none();
        let empty = Filmed::new();
        // A resident's days are folded on the simulation thread; ask for
        // the one on screen once.
        if let Page::Life { who, .. } = self.trail.current()
            && f.tales.life.as_ref().map(|l| l.who) != Some(who)
            && self.asked != Some(who)
            && feed.input.try_send(Cmd::Life(who)).is_ok()
        {
            self.asked = Some(who);
        }
        if self.trail.can_go_back() {
            self.trail.bar(ui, title);
        }
        self.arrive();
        let filmed = if available { &self.programme.playable } else { &empty };
        let page = self.trail.current();
        let steps = b.neighbours(page);
        if steps != (None, None) {
            self.trail.steps(ui, steps, title);
        }
        if page == Page::Overview {
            ui.horizontal_wrapped(|ui| {
                if ui.latch(!self.highlights, format!("Replays ({})", self.programme.films.len())).clicked() {
                    self.highlights = false;
                }
                if ui.latch(self.highlights, "Highlights").clicked() {
                    self.highlights = true;
                }
                if ui.add_enabled(b.day(b.now / book::DAY).is_some(), crate::console::Key::new("Today")).clicked() {
                    go = Some(Go::Page(Page::Day(b.now / book::DAY)));
                }
                if ui.key("Search").clicked() {
                    go = Some(Go::Page(Page::Search));
                }
            });
            if !self.highlights && !self.programme.films.is_empty() {
                self.programme.choose(ui, d, &mut self.resident);
            }
        }
        let replays = page == Page::Overview && !self.highlights;
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt(("chronicle", format!("{page:?}"), replays.then_some(self.resident)))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if go.is_some() { return; }
                go = match page {
                    Page::Overview if replays => self.programme.show(ui, self.resident, available),
                    Page::Overview => overview(ui, &f.tales, filmed),
                    Page::Day(n) => day(ui, d, b, n),
                    Page::Pair(a, b) => people::pair_page(ui, feed, a, b),
                    Page::Object(serial) => object(ui, feed, serial),
                    Page::Search => search(ui, d, feed, &mut self.search),
                    Page::Event(id) => event(ui, d, feed, id, &self.search),
                    Page::Stories(who) => stories(ui, d, &f.tales, who, filmed),
                    Page::Story { category, opening } => {
                        let mut link = None;
                        if let Some(story) = f
                            .tales
                            .published()
                            .find(|t| t.category == category && t.opening == opening)
                        {
                            told(ui, feed, story, filmed, &mut link);
                        } else {
                            ui.weak("This story is no longer in the published collection.");
                        }
                        link
                    }
                    Page::Life { who, day } => life(ui, d, feed, b, who, day, filmed),
                };
            });

        match go {
            Some(Go::Page(p)) => self.trail.open(p),
            Some(Go::Result(id)) => self.open_result(id),
            Some(Go::Results) => self.back_to_results(),
            Some(Go::Resident(who)) => return Some(who),
            Some(Go::Screen(told)) => {
                v.screen_subject = match page {
                    Page::Overview if replays => self.resident,
                    Page::Stories(who) => who,
                    Page::Life { who, .. } => Some(who),
                    _ => None,
                };
                v.screen = Some(*told);
            }
            Some(Go::Place(room)) => crate::panel::open_room(v, feed, room, Some(40.)),
            Some(Go::LocateObject(serial)) => super::locate_object(v, feed, serial),
            None => {}
        }
        None
    }
}

fn room_name(d: &Content, r: Id) -> &str {
    d.rooms
        .get(r)
        .map_or("an unrecorded place", |r| r.name.as_str())
}

/// One moment as a row: when, and the sentence as a link to its page.
fn entry(ui: &mut egui::Ui, e: &Entry, dated: bool, go: &mut Option<Go>) {
    ui.horizontal_wrapped(|ui| {
        // What the island reckons up as the day turns (who woke up ill, what
        // the weather cost) did not happen on the stroke of midnight.
        ui.weak(if dated {
            book::clock(e.time)
        } else if e.time % book::DAY == 0 {
            "overnight".to_string()
        } else {
            book::short(e.time)
        });
        let text = RichText::new(&e.sentence).color(if e.good() { GOLD } else { TROUBLE });
        if ui
            .link(text)
            .on_hover_text("Open this moment: who, where and what came of it")
            .clicked()
        {
            *go = Some(Go::Page(e.page()));
        }
    });
}

/// The guide includes personal stories that never made the weekly highlights.
/// Keep only text and IDs here so browsing cannot pin old simulation frames.
#[derive(Default)]
struct Programme {
    source: std::sync::Weak<Tales>,
    recorded: Filmed,
    population: usize,
    playable: Filmed,
    films: Vec<Told>,
    cast: Vec<Id>,
}

impl Programme {
    fn refresh(&mut self, feed: &Feed) {
        let source = std::sync::Arc::downgrade(&feed.view.tales);
        let recorded = feed.takes.lock().map(|takes| takes.filmed()).unwrap_or_default();
        let population = feed.data.people.len();
        if self.source.ptr_eq(&source) && self.recorded == recorded && self.population == population {
            return;
        }
        let (films, playable) = crate::screening::programme(&feed.view.tales, feed, None);
        let mut cast: Vec<_> = films.iter().flat_map(|t| t.people.iter().copied())
            .filter(|&id| id < population).collect();
        cast.sort_unstable();
        cast.dedup();
        cast.sort_by_key(|&id| &feed.data.people[id].name);
        *self = Self { source, recorded, population, playable, films: films.into_iter().cloned().collect(), cast };
    }

    fn choose(&self, ui: &mut egui::Ui, d: &Content, resident: &mut Option<Id>) {
        let name = |who: Option<Id>| who.and_then(|id| d.people.get(id))
            .map_or("Everyone", |p| p.name.as_str());
        egui::ComboBox::from_id_salt("film-cast")
            .selected_text(name(*resident))
            .show_ui(ui, |ui| {
                ui.selectable_value(resident, None, "Everyone");
                for &id in &self.cast {
                    ui.selectable_value(resident, Some(id), name(Some(id)));
                }
            });
    }

    fn show(&self, ui: &mut egui::Ui, resident: Option<Id>, available: bool) -> Option<Go> {
        let mut go = None;
        if self.films.is_empty() {
            ui.label("No replays yet. Films appear as stories finish.");
            ui.weak("Try Highlights for written stories or Today for recent events.");
        } else if !available {
            ui.label("Leave the controls to watch a replay.");
        } else if resident.is_some_and(|id| !self.cast.contains(&id)) {
            ui.label("No replays left for this resident. Choose Everyone to see other films.");
        }
        for t in self.films.iter().filter(|t| resident.is_none_or(|id| t.involves(id))) {
            ui.push_id((t.category, t.opening), |ui| {
                ui.add_enabled_ui(available, |ui| play_title(ui, t, &mut go));
                ui.horizontal_wrapped(|ui| {
                    ui.weak(format!("Day {} · {}", book::day_number(t.day), t.category));
                    read_link(ui, t, &mut go);
                });
                ui.add_space(6.);
            });
        }
        go
    }
}

fn overview(ui: &mut egui::Ui, tales: &Tales, filmed: &Filmed) -> Option<Go> {
    const SHOWN: usize = 8;
    let mut go = None;
    // The finished stories are what the Chronicle is for; they come first.
    if tales.island.is_empty() {
        ui.label("No story has come to an end yet.");
        ui.weak(
            "Favors returned, feuds and their mending, storms and new pastimes \
             are told here once they have played out.",
        );
    }
    for t in tales.island.iter().rev().take(SHOWN) {
        story_link(ui, t, filmed, &mut go);
    }
    if tales.island.len() > SHOWN
        && ui
            .button(format!("All {} stories", tales.island.len()))
            .clicked()
    {
        go = Some(Go::Page(Page::Stories(None)));
    }
    go
}

/// A day's moments, latest first. Everyone the weather kept from the sea is
/// one line for the whole day, and everyday life is left out.
fn day(ui: &mut egui::Ui, d: &Content, b: &Book, n: u64) -> Option<Go> {
    let mut go = None;
    let Some(page) = b.day(n) else {
        ui.weak("This day is no longer in the record.");
        return None;
    };
    // The same thing happening to the same resident again is told once.
    let mut told = std::collections::HashSet::new();
    let mut held_up = std::collections::BTreeSet::new();
    let mut entries: Vec<&Entry> = Vec::new();
    for e in &page.entries {
        if e.what == "resources/rough_seas" {
            held_up.insert(e.actor);
        } else if told.insert(e.sentence.as_str()) {
            entries.push(e);
        }
    }
    if entries.is_empty() && held_up.is_empty() {
        ui.weak("A quiet day: nothing out of the ordinary was remembered.");
    }
    if !held_up.is_empty() {
        let names: Vec<&str> = held_up
            .iter()
            .filter_map(|&who| d.people.get(who))
            .map(|p| p.name.as_str())
            .collect();
        ui.label(RichText::new(weather_line(&names)).color(TROUBLE));
        ui.add_space(4.);
    }
    entries.reverse();
    // Keep the island-wide damage reports together, so a single storm
    // doesn't displace the people caught in it. Keep every moment link.
    let storm = entries.iter().any(|e| e.what == "weather/damage");
    let (damage, entries): (Vec<_>, Vec<_>) = entries.into_iter().partition(|e| {
        storm && matches!(
            e.what.as_str(),
            "weather/damage" | "weather/battered" | "weather/spoiled" | "nature/scarce"
        )
    });
    const VISIBLE_MOMENTS: usize = 12;
    let (first, more) = entries.split_at(entries.len().min(VISIBLE_MOMENTS));
    for e in first {
        entry(ui, e, false, &mut go);
    }
    for (label, group) in [
        ("Earlier that day", more),
        ("Damage around the island", damage.as_slice()),
    ] {
        if !group.is_empty() {
            ui.collapsing(label, |ui| {
                for e in group {
                    entry(ui, e, false, &mut go);
                }
            });
        }
    }
    go
}

/// "The weather held up Bo Vale, Pia Vale and 6 others."
fn weather_line(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [a] => format!("The weather held up {a}."),
        [a, b] => format!("The weather held up {a} and {b}."),
        [a, b, c] => format!("The weather held up {a}, {b} and {c}."),
        [a, b, rest @ ..] => format!("The weather held up {a}, {b} and {} others.", rest.len()),
    }
}

fn object_links(ui: &mut egui::Ui, feed: &Feed, event: u64, go: &mut Option<Go>) {
    for (&serial, moments) in &feed.view.chronicle.accounts.objects {
        if moments.iter().any(|e| e.event == event) {
            let label = feed.view.story_object(serial).map_or_else(
                || format!("Object #{serial}"),
                |thing| format!("{} #{}", thing.name, serial),
            );
            if ui.link(label).clicked() {
                *go = Some(Go::Page(Page::Object(serial)));
            }
        }
    }
}

fn object(ui: &mut egui::Ui, feed: &Feed, serial: u32) -> Option<Go> {
    use crate::chronicle::storied::current_target;
    let (d, f) = (&feed.data, &feed.view);
    let mut go = None;
    if let Some(thing) = f.story_object(serial) {
        let legend = f.legends.iter().find(|l| l.thing == serial);
        match legend.and_then(|l| l.name.as_deref()) {
            Some(name) => {
                let mut c = name.chars();
                let name = c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str());
                ui.heading(name);
            }
            None => {
                ui.heading(format!("{} · #{}", thing.name, thing.serial));
            }
        }
        if let Some(l) = legend {
            let blamed = l.marks.iter().filter(|m| m.ill).count();
            if l.ill {
                ui.label(match blamed {
                    0 => "Nothing has been laid at its door lately. People are watching it.".to_string(),
                    1 => "One thing has been laid at its door lately.".to_string(),
                    n => format!("{n} things have been laid at its door lately."),
                });
            } else if let Some(who) = l.named_by {
                ui.label(format!(
                    "{} swears by it: it was on them for {} good things.",
                    d.people[who].name,
                    l.marks.iter().filter(|m| !m.ill).count()
                ));
            }
            if f.mug == Some(serial) {
                ui.add_space(4.);
                ui.weak("Why it is called that, depending on whom you ask:");
                for tale in sim_core::legends::TALES {
                    ui.label(format!("“{tale}”"));
                }
                ui.add_space(4.);
            }
        }
        if let Some(e) = f
            .chronicle
            .accounts
            .objects
            .get(&serial)
            .into_iter()
            .flatten()
            .find(|e| {
                matches!(
                    e.what.as_str(),
                    "lost/returned"
                        | "lost/collected"
                        | "lost/recovered"
                        | "lost/left behind"
                        | "objects/return"
                ) && !e.detail.is_empty()
            })
            && ui.link(&e.detail).clicked()
        {
            go = Some(Go::Page(e.page()));
        }
        if d.thing_kinds[thing.kind].class != "vessel" {
            use sim_core::{Owner, Place};
            let owner = match thing.owner {
                Owner::Nobody => "Unowned".into(),
                Owner::Person(who) => format!("Owned by {}", d.people[who].name),
                Owner::Household(home) => format!("Owned by the {} household", d.rooms[home].name),
                Owner::Workplace(work) => format!("Owned by {}", d.rooms[work].name),
            };
            ui.label(owner);
            let holder = thing.place.holder(d);
            let holder_location = holder.map(|who| {
                let pose = &f.poses[who];
                if pose.act == sim_core::Act::Travel {
                    format!(
                        "from {} to {}",
                        d.rooms[pose.room].name, d.rooms[pose.target].name
                    )
                } else {
                    d.rooms[pose.room].name.clone()
                }
            });
            if let Some(holder) = holder {
                let status = if matches!(thing.place, Place::Stored(_)) {
                    "Stowed with"
                } else {
                    "Carried by"
                };
                ui.label(format!("{status} {}", d.people[holder].name));
            }
            let location = match thing.place {
                Place::Room(room) => d.rooms[room].name.clone(),
                Place::Worn(_) => {
                    format!("Worn · {}", holder_location.as_deref().unwrap_or_default())
                }
                Place::Carried(_) => format!(
                    "On their person · {}",
                    holder_location.as_deref().unwrap_or_default()
                ),
                Place::Stored(id) => {
                    let container = &d.containers[id];
                    let room = container
                        .room
                        .map(|room| d.rooms[room].name.as_str())
                        .or(holder_location.as_deref());
                    match room {
                        Some(room) => format!("{} · {room}", container.name),
                        None => container.name.clone(),
                    }
                }
            };
            ui.label(format!("Whereabouts · {location}"));
            if let Some(loan) = thing.loan {
                ui.label(format!("On loan to {}", d.people[loan.to].name));
            }
            if f.reserved_objects.contains(&serial) {
                ui.label("Reserved for an order or commission");
            }
        }
        if current_target(d, thing.place, thing.user).is_some() && ui.link("Find it now").clicked()
        {
            go = Some(Go::LocateObject(serial));
        }
    } else {
        ui.heading(format!("Object #{serial}"));
    }
    let accounts = &f.chronicle.accounts;
    let mut moments = std::collections::BTreeMap::new();
    if let Some(entries) = accounts.objects.get(&serial) {
        for entry in entries {
            let text = if entry.detail.is_empty() {
                entry.sentence.clone()
            } else {
                entry.detail.clone()
            };
            moments.insert(entry.event, (entry.time, entry.actor, entry.room, text));
        }
    }
    for (id, (time, actor, room, text)) in moments.into_iter().rev() {
        ui.separator();
        ui.weak(book::clock(time));
        if ui.link(text).clicked() {
            go = Some(Go::Page(Page::Event(id)));
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(person) = d.people.get(actor)
                && ui.link(&person.name).clicked()
            {
                go = Some(Go::Page(Page::Life { who: actor, day: Some(time / book::DAY) }));
            }
            if let Some(place) = d.rooms.get(room)
                && ui.link(&place.name).clicked()
            {
                go = Some(Go::Place(room));
            }
        });
    }
    go
}

/// Quick time ranges the search offers, as (label, from, to) in 0-based days.
fn spans(today: u64) -> [(&'static str, Option<u64>, Option<u64>); 4] {
    [
        ("Any time", None, None),
        ("Today", Some(today), Some(today)),
        ("Last 3 days", Some(today.saturating_sub(2)), Some(today)),
        ("Last 7 days", Some(today.saturating_sub(6)), Some(today)),
    ]
}

fn dates(ui: &mut egui::Ui, query: &mut Query, today: u64) {
    ui.horizontal_wrapped(|ui| {
        ui.weak("When:");
        for (label, from, to) in spans(today) {
            let on = (query.from_day, query.to_day) == (from, to);
            if ui.latch(on, label).clicked() {
                query.from_day = from;
                query.to_day = to;
            }
        }
    });
}

/// The history search: a phrase, an optional time range and the newest
/// matches, each opening its causes and consequences.
fn search(ui: &mut egui::Ui, d: &Content, feed: &Feed, s: &mut Finder) -> Option<Go> {
    let mut go = None;
    let b: &Book = &feed.view.chronicle;
    let today = b.now / book::DAY;
    ui.horizontal(|ui| {
        ui.label("Find");
        ui.add(
            egui::TextEdit::singleline(&mut s.query.text)
                .hint_text("a resident, place, activity or phrase")
                .desired_width(250.),
        );
    });
    dates(ui, &mut s.query, today);
    ui.horizontal_wrapped(|ui| {
        if !s.query.is_blank()
            && ui
                .button("Reset search")
                .on_hover_text("Clear the phrase and the time range")
                .clicked()
        {
            s.query.reset();
            s.opened = None;
        }
    });
    let key = (
        std::sync::Arc::as_ptr(&feed.view.chronicle) as usize,
        d.people.len(),
    );
    let fresh = s
        .cache
        .as_ref()
        .is_some_and(|(q, k, n, _)| *q == s.query && (*k, *n) == key);
    if !fresh {
        let found = Record::new(b, &feed.view.events).search(d, &s.query);
        s.cache = Some((s.query.clone(), key.0, key.1, found));
    }
    let found = &s.cache.as_ref().expect("filled above").3;
    ui.separator();
    if s.query.is_blank() {
        ui.weak(
            "Type a name, a place, something people do (fishing, a quarrel, a gift) or \
             words from what happened. Pick a time range to narrow it.",
        );
        ui.weak(find::reach(found));
        return None;
    }
    if found.total == 0 {
        ui.label(RichText::new(find::nothing(&s.query, found)).italics());
        return None;
    }
    let span = s.query.span().map_or(String::new(), |t| format!(" {t}"));
    ui.strong(if found.total > found.hits.len() {
        format!(
            "{} matches{span} · showing the newest {}",
            found.total,
            found.hits.len()
        )
    } else {
        format!(
            "{} match{}{span}",
            found.total,
            if found.total == 1 { "" } else { "es" }
        )
    });
    ui.weak(find::reach(found));
    for h in &found.hits {
        let mine = s.opened == Some(h.event);
        let row = ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.weak(book::clock(h.time));
                let mut text = RichText::new(&h.text);
                if h.moment {
                    text = text.color(GOLD);
                }
                if mine {
                    text = text.strong().underline();
                }
                let tip = format!(
                    "Event #{} · {}\nOpen what led to it and what came of it",
                    h.event,
                    h.what.as_deref().unwrap_or("remembered by the chronicle")
                );
                if ui.link(text).on_hover_text(tip).clicked() {
                    go = Some(Go::Result(h.event));
                }
            });
            ui.weak(find::who_and_where(d, h));
            ui.add_space(4.);
        });
        if mine && s.reveal {
            row.response.scroll_to_me(Some(egui::Align::Center));
            s.reveal = false;
        }
    }
    go
}

/// One linked event in a cause or effect list: when, what, who and where.
fn linked(ui: &mut egui::Ui, d: &Content, h: &find::Hit, go: &mut Option<Go>) {
    ui.horizontal_wrapped(|ui| {
        ui.weak(book::clock(h.time));
        let mut text = RichText::new(&h.text);
        if h.moment {
            text = text.color(GOLD);
        }
        if ui
            .link(text)
            .on_hover_text(format!("Event #{} · open it", h.event))
            .clicked()
        {
            *go = Some(Go::Page(Page::Event(h.event)));
        }
        ui.weak(find::who_and_where(d, h));
    });
}

/// One step of a chain the day ledger kept: when, why, what (a link while
/// the event is still in the record), who and where.
fn kept_step(
    ui: &mut egui::Ui,
    d: &Content,
    rec: &Record,
    s: &sim_core::history::Step,
    go: &mut Option<Go>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.weak(book::clock(s.time));
        if s.why.typed() {
            ui.label(RichText::new(s.why.phrase()).small().color(GOLD));
        }
        if rec.hit(s.event).is_some() {
            if ui
                .link(&s.said)
                .on_hover_text(format!("Event #{} · open it", s.event))
                .clicked()
            {
                *go = Some(Go::Page(Page::Event(s.event)));
            }
        } else {
            ui.label(&s.said)
                .on_hover_text("Kept in words with the day's record; the event itself has gone");
        }
        let who = d.people.get(s.actor).map_or("someone", |p| p.name.as_str());
        ui.weak(format!("{who} · {}", room_name(d, s.room)));
    });
}

/// What led to a moment and what came of it, as its day's record kept them
/// in words. Returns false when the day kept nothing readable for it.
fn kept_chain(
    ui: &mut egui::Ui,
    d: &Content,
    b: &Book,
    rec: &Record,
    event: u64,
    time: sim_core::Minute,
    go: &mut Option<Go>,
) -> bool {
    let Some(c) = b.chain(event, time) else {
        return false;
    };
    let mut any = false;
    for (title, steps) in [("What led to this", &c.before), ("What came of it", &c.after)] {
        let told: Vec<_> = steps.iter().filter(|s| find::worded(&s.said)).collect();
        if !told.is_empty() {
            any = true;
            ui.strong(title);
            for s in told {
                kept_step(ui, d, rec, s, go);
            }
            ui.add_space(4.);
        }
    }
    any
}

/// One event: how it is remembered, who and where, then its recorded causes
/// and what came of it.
fn event(ui: &mut egui::Ui, d: &Content, feed: &Feed, id: u64, s: &Finder) -> Option<Go> {
    let mut go = None;
    let b: &Book = &feed.view.chronicle;
    let rec = Record::new(b, &feed.view.events);
    let since = b.log.first().map(|l| l.time);
    if s.opened.is_some() && !s.query.is_blank() {
        let what = s.query.text.trim();
        let label = if what.is_empty() {
            "◀ Back to the search results".to_string()
        } else {
            format!("◀ Back to the search for “{what}”")
        };
        if ui.small_button(label).clicked() {
            go = Some(Go::Results);
        }
    }
    let Some(h) = rec.hit(id) else {
        ui.label(RichText::new(rec.status(id).explain(since)).italics());
        return go;
    };
    // How the chronicle remembers it, when it does: its sentence leads.
    let kept = b.moment(id);
    ui.weak(book::clock(h.time));
    ui.label(RichText::new(&h.text).size(16.).color(match kept {
        Some(m) if m.good() => GOLD,
        Some(_) => TROUBLE,
        None => crate::theme::PARCHMENT,
    }));
    if let Some(spoken) = feed.view.events.iter().find(|row| row.id == id) {
        super::news::show_words(ui, d, &spoken.said);
    }
    for who in std::iter::once(h.actor).chain(h.peer.filter(|&who| who != h.actor)) {
        resident_row(ui, feed, who, Some(h.time / book::DAY), &mut go);
    }
    ui.horizontal_wrapped(|ui| {
        if h.room < d.rooms.len()
            && ui
                .small_button(room_name(d, h.room))
                .on_hover_text("Go there now")
                .clicked()
        {
            go = Some(Go::Place(h.room));
        }
        object_links(ui, feed, id, &mut go);
    });
    ui.add_space(4.);
    if rec.causes(id).is_none() {
        // The ring has let it go; its day may have kept the chain in words.
        if !kept_chain(ui, d, b, &rec, id, h.time, &mut go) {
            ui.weak("It was too long ago for what led to it to be on record.");
        }
        return go;
    }
    for (title, rows) in [
        ("What led to this", rec.told_causes(id)),
        ("What came of it", rec.told_effects(id)),
    ] {
        if !rows.is_empty() {
            ui.strong(title);
            for row in &rows {
                linked(ui, d, row, &mut go);
            }
            ui.add_space(4.);
        }
    }
    go
}

fn play_title(ui: &mut egui::Ui, t: &Told, go: &mut Option<Go>) {
    if crate::icons::tinted(ui, crate::icons::Icon::Play, format!("Play · {}", t.headline), GOLD)
        .on_hover_text("Watch on Tango TV while the island waits").clicked()
    {
        *go = Some(Go::Screen(Box::new(t.clone())));
    }
}

fn read_link(ui: &mut egui::Ui, t: &Told, go: &mut Option<Go>) {
    if ui.link("Read").on_hover_text("Open the story and its recorded events").clicked() {
        *go = Some(Go::Page(Page::Story { category: t.category, opening: t.opening }));
    }
}

fn story_link(ui: &mut egui::Ui, t: &Told, filmed: &Filmed, go: &mut Option<Go>) {
    if crate::screening::Screening::filmed(t, filmed) {
        play_title(ui, t, go);
    } else {
        ui.label(crate::theme::headline(&t.headline));
    }
    ui.horizontal_wrapped(|ui| {
        ui.weak(format!("Day {} · {}", book::day_number(t.day), t.category));
        read_link(ui, t, go);
    });
    ui.label(&t.story);
    ui.add_space(8.);
}

/// The moments that were kept whole and can be shown again.
type Filmed = std::collections::BTreeSet<u64>;

/// The way into a story that can be shown again where it happened.
fn watch_it(ui: &mut egui::Ui, t: &Told, filmed: &Filmed, go: &mut Option<Go>) {
    if crate::screening::Screening::filmed(t, filmed)
        && crate::icons::tinted(ui, crate::icons::Icon::Play, "Play replay", crate::theme::LAMP)
            .on_hover_text("See it again where it happened: the same people, the same hour, their own words")
            .clicked()
    {
        *go = Some(Go::Screen(Box::new(t.clone())));
    }
}

/// One story: its day and kind, the sentence, and links to the residents,
/// places and recorded events it stands on.
fn told(ui: &mut egui::Ui, feed: &Feed, t: &Told, filmed: &Filmed, go: &mut Option<Go>) {
    let d = &feed.data;
    ui.label(crate::theme::headline(&t.headline));
    ui.weak(format!("Day {} · {}", book::day_number(t.day), t.category));
    ui.label(&t.story);
    watch_it(ui, t, filmed, go);
    for &who in &t.people {
        resident_row(ui, feed, who, Some(t.day), go);
    }
    ui.horizontal_wrapped(|ui| {
        for &room in &t.rooms {
            if room < d.rooms.len()
                && ui
                    .link(room_name(d, room))
                    .on_hover_text("Go there now")
                    .clicked()
            {
                *go = Some(Go::Place(room));
            }
        }
    });
    let rec = Record::new(&feed.view.chronicle, &feed.view.events);
    for hit in t.cited.iter().filter_map(|&id| rec.hit(id)) {
        if ui.link(format!("{} · {}", book::clock(hit.time), hit.text)).clicked() {
            *go = Some(Go::Page(Page::Event(hit.event)));
        }
    }
    ui.add_space(6.);
}

/// The island's stories, newest first, or one resident's.
fn stories(ui: &mut egui::Ui, d: &Content, t: &Tales, who: Option<Id>, filmed: &Filmed) -> Option<Go> {
    let mut go = None;
    let name = |i: Id| d.people.get(i).map_or("Someone", |p| p.name.as_str());
    match who {
        None => {
            let storied = t.storied();
            if !storied.is_empty() {
                egui::ComboBox::from_id_salt("stories-narrow")
                    .selected_text("Everyone")
                    .show_ui(ui, |ui| {
                        for &(w, n) in &storied {
                            if ui
                                .selectable_label(false, format!("{} ({n})", name(w)))
                                .clicked()
                            {
                                go = Some(Go::Page(Page::Stories(Some(w))));
                            }
                        }
                    });
            }
            if t.island.is_empty() {
                ui.label("No longer story has been told yet.");
                ui.weak(
                    "Gifts, favours and their return, feuds and their mending, storms, colds \
                     and new pastimes appear here once their events are recorded.",
                );
            }
            for x in t.island.iter().rev() {
                story_link(ui, x, filmed, &mut go);
            }
        }
        Some(w) => {
            ui.horizontal_wrapped(|ui| {
                if ui.key(format!("{}'s days", name(w))).clicked() {
                    go = Some(Go::Page(Page::Life { who: w, day: None }));
                }
                if ui.key("Everyone's stories").clicked() {
                    go = Some(Go::Page(Page::Stories(None)));
                }
            });
            let mine = t.of_person(w);
            if mine.is_empty() {
                ui.label(format!("No story names {} yet.", name(w)));
            }
            for x in mine.iter().rev() {
                story_link(ui, x, filmed, &mut go);
            }
        }
    }
    if let Some(t0) = t.began.filter(|t| *t > 0) {
        ui.weak(format!(
            "Told from {}, when this island began to be read.",
            book::clock(t0)
        ));
    }
    go
}

/// One stretch of a day: when, what was chosen (and how many times running),
/// the recorded reason, the walk and what happened during it.
fn stretch(ui: &mut egui::Ui, d: &Content, b: &Beat, me: Id, day: u64, go: &mut Option<Go>) {
    ui.horizontal_wrapped(|ui| {
        ui.weak(hm(b.time));
        let text = RichText::new(b.title()).color(if b.troubled() {
            TROUBLE
        } else {
            crate::theme::PARCHMENT
        });
        match b.event {
            Some(id) => {
                if ui
                    .link(text)
                    .on_hover_text("The choice as recorded: what led to it and what came of it")
                    .clicked()
                {
                    *go = Some(Go::Page(Page::Event(id)));
                }
            }
            None => {
                ui.label(text);
            }
        }
        if let Some(room) = b.place.filter(|r| *r < d.rooms.len())
            && ui
                .small_button("Go there")
                .on_hover_text(format!("Visit {} now", room_name(d, room)))
                .clicked()
        {
            *go = Some(Go::Place(room));
        }
        if let Some(o) = b.peer.filter(|o| *o != me)
            && let Some(p) = d.people.get(o)
            && ui
                .small_button(&p.name)
                .on_hover_text("Their side of the day")
                .clicked()
        {
            *go = Some(Go::Page(Page::Life {
                who: o,
                day: Some(day),
            }));
        }
    });
    ui.indent(("stretch", b.time), |ui| {
        if !b.why.is_empty() {
            ui.label(
                RichText::new(&b.why)
                    .italics()
                    .color(crate::theme::FADED),
            );
        }
        if let Some(walk) = b.walk() {
            ui.weak(format!("{walk}, there by {}", hm(b.arrived)));
        }
        for n in &b.notes {
            ui.horizontal_wrapped(|ui| {
                let text = RichText::new(n.line()).color(if n.bad {
                    TROUBLE
                } else {
                    crate::theme::FADED
                });
                if ui
                    .link(text)
                    .on_hover_text("This event: what led to it and what came of it")
                    .clicked()
                {
                    *go = Some(Go::Page(Page::Event(n.event)));
                }
                if let Some(o) = n.other.filter(|o| *o != me)
                    && let Some(p) = d.people.get(o)
                    && ui
                        .small_button(&p.name)
                        .on_hover_text("Their side of the day")
                        .clicked()
                {
                    *go = Some(Go::Page(Page::Life {
                        who: o,
                        day: Some(day),
                    }));
                }
            });
        }
    });
}

/// One resident's own days: a chooser of the days kept, the shape and counts
/// of the chosen day, its stretches, and the stories and moments of that day.
fn life(
    ui: &mut egui::Ui,
    d: &Content,
    feed: &Feed,
    b: &Book,
    who: Id,
    day: Option<u64>,
    filmed: &Filmed,
) -> Option<Go> {
    let mut go = None;
    let Some(p) = d.people.get(who) else {
        ui.weak("No such resident.");
        return None;
    };
    let t: &Tales = &feed.view.tales;
    resident_row(ui, feed, who, None, &mut go);
    ui.horizontal_wrapped(|ui| {
        let n = t.of_person(who).len();
        if ui
            .add_enabled(n > 0, crate::console::Key::new(format!("Stories ({n})")))
            .on_hover_text("The longer stories they are part of")
            .clicked()
        {
            go = Some(Go::Page(Page::Stories(Some(who))));
        }
    });
    let Some(life) = t.life.as_ref().filter(|l| l.who == who) else {
        ui.weak(format!("Reading {}'s days…", p.name));
        return go;
    };
    let Some(latest) = life.days.last() else {
        ui.label(format!(
            "Nothing {} did has been recorded since the island began to be read.",
            p.name
        ));
        if let Some(t0) = t.began {
            ui.weak(format!("Reading began {}.", book::clock(t0)));
        }
        return go;
    };
    let shown = day.and_then(|n| life.day(n)).unwrap_or(latest);
    let today = feed.view.minute / book::DAY;
    ui.horizontal_wrapped(|ui| {
        ui.weak("Days kept:");
        for x in &life.days {
            let label = if x.index == today {
                format!("Today, day {}", book::day_number(x.index))
            } else {
                format!("Day {}", book::day_number(x.index))
            };
            if ui.latch(x.index == shown.index, label).clicked() {
                go = Some(Go::Page(Page::Life {
                    who,
                    day: Some(x.index),
                }));
            }
        }
    });
    if day.is_some_and(|n| n != shown.index) {
        ui.weak("That day is not among the days kept; showing the latest.");
    }
    if let Some(note) = t.coverage(shown.index) {
        ui.label(RichText::new(note).italics().color(crate::theme::FADED));
    }
    if let Some(hours) = shown.hours() {
        ui.label(hours);
    }
    ui.label(shown.summary(&[]));
    ui.horizontal_wrapped(|ui| {
        ui.weak("Met:");
        if shown.met.is_empty() {
            ui.weak("nobody");
        }
        for &o in &shown.met {
            if let Some(q) = d.people.get(o)
                && ui
                    .link(&q.name)
                    .on_hover_text("Their side of the day")
                    .clicked()
            {
                go = Some(Go::Page(Page::Life {
                    who: o,
                    day: Some(shown.index),
                }));
            }
        }
    });
    ui.separator();
    for beat in &shown.beats {
        stretch(ui, d, beat, who, shown.index, &mut go);
    }
    let came: Vec<&Told> = t
        .of_person(who)
        .into_iter()
        .filter(|x| x.day == shown.index)
        .collect();
    if !came.is_empty() {
        ui.add_space(6.);
        ui.strong("Stories that came to a head this day");
        for x in came {
            story_link(ui, x, filmed, &mut go);
        }
    }
    let moments: Vec<&Entry> = b
        .of_person(who)
        .into_iter()
        .filter(|e| e.time / book::DAY == shown.index)
        .collect();
    if !moments.is_empty() {
        ui.add_space(6.);
        ui.strong("Remembered from this day");
        for e in moments {
            entry(ui, e, false, &mut go);
        }
    }
    go
}
