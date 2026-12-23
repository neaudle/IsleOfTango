//! The Chronicle window: the island's history as the observer browses it,
//! from an overview of eras and recent notable moments down through seasons,
//! weeks and days to one moment and the people and place in it. It reads the
//! shared [`Book`] from the frame and formats only the page on screen.
mod logbook;
mod people;

use super::browse::{Pages, Trail};
use crate::chronicle::search::{self as find, Found, Link, Query, Record};
use crate::chronicle::stories::{Tales, one_based};
use crate::chronicle::{self as book, Book, Coverage, Entry, Page};
use crate::{
    View,
    bridge::{Cmd, Feed},
};
use bevy_egui::egui::{self, Color32, RichText};
use sim_core::narrative::{Beat, hm};
use sim_core::stories::Told;
use sim_core::{Content, DayRecord, Id};

const GOLD: Color32 = Color32::from_rgb(255, 208, 114);
const TROUBLE: Color32 = Color32::from_rgb(232, 150, 132);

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
    /// What the incident search is looking for.
    query: String,
    /// The history search, kept while the observer follows causes.
    pub(super) search: Finder,
    people: people::Browser,
    logbook: logbook::Browser,
    /// The page drawn last frame, to notice a return to the search.
    shown: Option<Page>,
    /// The resident whose days were last asked of the simulation.
    asked: Option<Id>,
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
    Ferry(Id),
    /// Open this event in the Log at the bottom of the screen.
    Event(u64),
    /// Open a search result on its own page, remembering the row.
    Result(u64),
    /// Back to the search the observer came from.
    Results,
    /// Start a new search for this phrase.
    Search(String),
}

impl Chronicle {
    /// Open the window on one resident's moments.
    pub(crate) fn open_person(&mut self, who: Id) {
        self.open = true;
        self.trail.open(Page::Person(who));
    }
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
    pub(crate) fn page(&self) -> Page {
        self.trail.current()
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

    pub(crate) fn read(&mut self, ui: &mut egui::Ui, feed: &Feed, v: &mut View) {
        if !self.open {
            return;
        }
        let (d, f) = (&feed.data, &feed.view);
        let b: &Book = &f.chronicle;
        let name = |i: Id| {
            d.people
                .get(i)
                .map_or_else(|| "Someone".to_string(), |p| p.name.clone())
        };
        let title = |page| match page {
            Page::Place(room) => room_name(d, room).to_owned(),
            Page::Object(serial) => f
                .story_object(serial)
                .map_or_else(|| book::title(b, page, name), |thing| thing.name.clone()),
            _ => book::title(b, page, name),
        };
        let mut go = None;
        // A resident's days are folded on the simulation thread; ask for
        // the one on screen once.
        if let Page::Life { who, .. } | Page::LifeAt { who, .. } = self.trail.current()
            && f.tales.life.as_ref().map(|l| l.who) != Some(who)
            && self.asked != Some(who)
            && feed.input.try_send(Cmd::Life(who)).is_ok()
        {
            self.asked = Some(who);
        }
        ui.weak(format!(
            "{} moments remembered{} · now {}",
            b.total,
            if b.total > b.kept as u64 {
                format!(", the latest {} kept in full", b.kept)
            } else {
                String::new()
            },
            book::clock(b.now),
        ));
        self.trail.bar(ui, title);
        self.arrive();
        let page = self.trail.current();
        let steps = b.neighbours(page);
        if steps != (None, None) {
            self.trail.steps(ui, steps, title);
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt(("chronicle", format!("{page:?}")))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                go = match page {
                    Page::Overview => overview(ui, d, b, &f.tales),
                    Page::Season(s) => season(ui, d, b, s),
                    Page::Week(w) => week(ui, d, b, w),
                    Page::Day(n) => day(ui, d, b, n),
                    Page::Moment { day, event } => moment(ui, d, feed, b, day, event),
                    Page::People => self.people.show(ui, feed, people::View::Village),
                    Page::Relationships(who) => {
                        self.people.show(ui, feed, people::View::Resident(who))
                    }
                    Page::Pair(a, b) => self.people.show(ui, feed, people::View::Pair(a, b)),
                    Page::News(origin) => self.people.show(ui, feed, people::View::News(origin)),
                    Page::Person(who) => person(ui, d, b, &f.tales, who),
                    Page::Places => places(ui, d, b),
                    Page::Place(room) => place(ui, d, b, room),
                    Page::Object(serial) => object(ui, feed, serial),
                    Page::Incidents => incidents(ui, d, b, &mut self.query),
                    Page::Incident(id) => incident(ui, d, feed, b, id),
                    Page::Search => search(ui, d, feed, &mut self.search),
                    Page::Logbook => self.logbook.show(ui, feed),
                    Page::LogbookStory(story) => logbook::related(ui, feed, story),
                    Page::Event(id) => event(ui, d, feed, id, &self.search),
                    Page::Stories(who) => stories(ui, d, &f.tales, who),
                    Page::Story { category, opening } => {
                        let mut link = None;
                        if let Some(story) = f
                            .tales
                            .published()
                            .find(|t| t.category == category && t.opening == opening)
                        {
                            told(ui, d, story, &mut link);
                        } else {
                            ui.weak("This story is no longer in the published collection.");
                        }
                        link
                    }
                    Page::Life { who, day } => life(ui, d, feed, b, who, day),
                    Page::LifeAt { who, time, event } => life_at(ui, d, &f.tales, who, time, event),
                };
            });

        match go {
            Some(Go::Page(p)) => self.trail.open(p),
            Some(Go::Result(id)) => self.open_result(id),
            Some(Go::Results) => self.back_to_results(),
            Some(Go::Search(text)) => {
                self.search.query = Query {
                    text,
                    ..Query::default()
                };
                self.search.opened = None;
                self.trail.open(Page::Search);
            }
            Some(Go::Resident(who)) => super::go(v, feed, who),
            Some(Go::Place(room)) => crate::panel::open_room(v, feed, room, Some(40.)),
            Some(Go::LocateObject(serial)) => super::locate_object(v, feed, serial),
            Some(Go::Ferry(room)) => crate::panel::open_ferry_at(v, feed, room),
            Some(Go::Event(id)) => {
                v.history = true;
                v.event_back.clear();
                v.event = Some(id);
            }
            None => {}
        }
    }
}

fn room_name(d: &Content, r: Id) -> &str {
    d.rooms
        .get(r)
        .map_or("an unrecorded place", |r| r.name.as_str())
}

fn coverage(ui: &mut egui::Ui, c: Coverage) {
    if let Some(note) = c.note() {
        ui.label(RichText::new(note).italics().color(Color32::LIGHT_GRAY));
    }
}

fn facts(ui: &mut egui::Ui, r: &DayRecord) {
    for line in book::facts(r) {
        ui.label(line);
    }
}

/// The busiest residents and places of a period, as links.
fn busiest(ui: &mut egui::Ui, d: &Content, r: &DayRecord, go: &mut Option<Go>) {
    let people = DayRecord::top(&r.people, 3);
    let places = DayRecord::top(&r.places, 3);
    if !people.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.weak("Busiest:");
            for (who, n) in people {
                if let Some(p) = d.people.get(who)
                    && ui
                        .link(&p.name)
                        .on_hover_text(format!("{n} recorded events · open their chronicle"))
                        .clicked()
                {
                    *go = Some(Go::Page(Page::Person(who)));
                }
            }
        });
    }
    if !places.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.weak("Most remembered places:");
            for (room, n) in places {
                if ui
                    .link(room_name(d, room))
                    .on_hover_text(format!("{n} moments here · open its chronicle"))
                    .clicked()
                {
                    *go = Some(Go::Page(Page::Place(room)));
                }
            }
        });
    }
}

/// One moment as a row: when, and the sentence as a link to its page.
fn entry(ui: &mut egui::Ui, e: &Entry, dated: bool, go: &mut Option<Go>) {
    ui.horizontal_wrapped(|ui| {
        ui.weak(if dated {
            book::clock(e.time)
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

fn overview(ui: &mut egui::Ui, d: &Content, b: &Book, tales: &Tales) -> Option<Go> {
    let mut go = None;
    if ui.link("Recent island episodes").clicked() {
        go = Some(Go::Page(Page::Logbook));
    }

    if ui
        .button("People")
        .on_hover_text("Friendships, falling-outs and how news travels")
        .clicked()
    {
        go = Some(Go::Page(Page::People));
    }
    if ui.button("Places").clicked() {
        go = Some(Go::Page(Page::Places));
    }
    if !tales.island.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Stories");
            if ui
                .small_button("All stories")
                .on_hover_text("Gifts, favours, feuds, storms and more, told whole")
                .clicked()
            {
                go = Some(Go::Page(Page::Stories(None)));
            }
        });
        for t in tales.island.iter().rev().take(2) {
            told(ui, d, t, &mut go);
        }
        ui.add_space(4.);
    }
    if b.is_empty() {
        ui.label("Nothing has been remembered yet.");
        ui.weak(
            "Quarrels, new friendships, gifts, festivals, voyages and finds are written \
             here as they happen, by day, week and season.",
        );
        return go;
    }
    if ui
        .button("Search the island's history")
        .on_hover_text(
            "Find an event by a resident, place, activity or phrase, then follow its causes",
        )
        .clicked()
    {
        go = Some(Go::Page(Page::Search));
    }
    let today = b.now / book::DAY;
    let (week, season) = (
        today / book::WEEK_DAYS,
        today / book::WEEK_DAYS / book::SEASON_WEEKS,
    );
    ui.horizontal_wrapped(|ui| {
        ui.strong("Now:");
        for (label, page, kept) in [
            (
                format!("Season {}", season + 1),
                Page::Season(season),
                b.season(season).is_some(),
            ),
            (
                format!("Week {}", week + 1),
                Page::Week(week),
                b.week(week).is_some(),
            ),
            (
                format!("Today, day {}", book::day_number(today)),
                Page::Day(today),
                b.day(today).is_some(),
            ),
        ] {
            if ui.add_enabled(kept, egui::Button::new(label)).clicked() {
                go = Some(Go::Page(page));
            }
        }
    });
    if !b.incidents.is_empty() {
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.strong("Incidents");
            if ui.small_button("Search incidents").clicked() {
                go = Some(Go::Page(Page::Incidents));
            }
        });
        for i in b.incidents.iter().rev().take(3) {
            incident_line(ui, i, &mut go);
        }
    }
    ui.add_space(6.);
    ui.strong("Seasons and eras");
    for s in b.seasons.iter().rev() {
        let name = s
            .era
            .as_deref()
            .map_or("still unfolding".into(), |e| e.to_string());
        let link = ui.link(
            RichText::new(format!("Season {} · {name}", s.index + 1))
                .size(15.)
                .color(GOLD),
        );
        if link.clicked() {
            go = Some(Go::Page(Page::Season(s.index)));
        }
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!(
                "{} moments · {} things recorded",
                s.totals.moments(),
                s.totals.events
            ));
            for w in &s.weeks {
                if ui.small_button(format!("Week {}", w.index + 1)).clicked() {
                    go = Some(Go::Page(Page::Week(w.index)));
                }
            }
        });
        coverage(ui, s.coverage);
    }
    if !b.places.is_empty() || !b.namings.is_empty() {
        ui.add_space(6.);
        ui.strong("Places the island talks about");
        for p in b.places.iter().take(3) {
            place_line(ui, d, p, &mut go);
        }
    }
    go
}

fn place_line(ui: &mut egui::Ui, d: &Content, p: &book::PlaceLine, go: &mut Option<Go>) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .link(room_name(d, p.room))
            .on_hover_text("Open its chronicle")
            .clicked()
        {
            *go = Some(Go::Page(Page::Place(p.room)));
        }
        if let Some(n) = &p.nickname {
            ui.label(RichText::new(format!("\"{n}\"")).color(GOLD));
        }
        let known = p.known_for.map_or(String::new(), |(m, n)| {
            format!(" · known for {n} {}", m.word())
        });
        ui.weak(format!("{}{known}", p.reputation));
    });
}

fn season(ui: &mut egui::Ui, d: &Content, b: &Book, s: u64) -> Option<Go> {
    let mut go = None;
    let Some(page) = b.season(s) else {
        ui.weak("This season is no longer in the record.");
        return None;
    };
    match &page.era {
        Some(era) => {
            ui.label(
                RichText::new(format!("Remembered as {era}"))
                    .size(15.)
                    .color(GOLD),
            );
        }
        None => {
            ui.weak("Still unfolding: a season is named when it ends, for what filled it.");
        }
    }
    coverage(ui, page.coverage);
    facts(ui, &page.totals);
    busiest(ui, d, &page.totals, &mut go);
    for w in &page.weeks {
        ui.separator();
        if ui
            .link(RichText::new(book::title(b, Page::Week(w.index), |_| String::new())).strong())
            .clicked()
        {
            go = Some(Go::Page(Page::Week(w.index)));
        }
        ui.weak(format!(
            "{} moments · {} things recorded",
            w.totals.moments(),
            w.totals.events
        ));
        coverage(ui, w.coverage);
        for e in w.notable.iter().take(2) {
            entry(ui, e, true, &mut go);
        }
    }
    go
}

fn week(ui: &mut egui::Ui, d: &Content, b: &Book, w: u64) -> Option<Go> {
    let mut go = None;
    let Some(page) = b.week(w) else {
        ui.weak("This week is no longer in the record.");
        return None;
    };
    coverage(ui, page.coverage);
    ui.strong("Weekly summary");
    facts(ui, &page.totals);
    busiest(ui, d, &page.totals, &mut go);
    ui.add_space(4.);
    ui.strong("Notable moments");
    if page.notable.is_empty() {
        ui.weak("Nothing notable is still kept from this week.");
    }
    for e in &page.notable {
        entry(ui, e, true, &mut go);
    }
    ui.add_space(4.);
    ui.strong("Days");
    for day in &page.days {
        ui.horizontal_wrapped(|ui| {
            if ui
                .link(format!("Day {}", book::day_number(day.index)))
                .clicked()
            {
                go = Some(Go::Page(Page::Day(day.index)));
            }
            ui.weak(match &day.record {
                Some(r) => format!("{} moments · {} things recorded", r.moments(), r.events),
                None => format!("{} moments kept · no daily summary", day.entries.len()),
            });
            if day.coverage == Coverage::Ongoing {
                ui.weak("(so far)");
            }
        });
    }
    go
}

fn day(ui: &mut egui::Ui, d: &Content, b: &Book, n: u64) -> Option<Go> {
    let mut go = None;
    let Some(page) = b.day(n) else {
        ui.weak("This day is no longer in the record.");
        return None;
    };
    coverage(ui, page.coverage);
    ui.strong("Daily summary");
    match &page.record {
        Some(r) => {
            facts(ui, r);
            busiest(ui, d, r, &mut go);
        }
        None if page.coverage != Coverage::Unrecorded => {
            ui.weak("Daily totals are unavailable.");
        }
        None => {}
    }
    ui.add_space(4.);
    ui.strong("Moments");
    if page.lost() > 0 {
        ui.label(
            RichText::new(format!(
                "{} earlier moment{} from this day are no longer kept in full; the \
                 summary above still counts them.",
                page.lost(),
                if page.lost() == 1 { "" } else { "s" }
            ))
            .italics()
            .color(Color32::LIGHT_GRAY),
        );
    }
    if page.entries.is_empty() {
        ui.weak("No notable moments.");
    }
    const VISIBLE_MOMENTS: usize = 12;
    let (first, more) = page
        .entries
        .split_at(page.entries.len().min(VISIBLE_MOMENTS));
    for e in first {
        entry(ui, e, false, &mut go);
    }
    if !more.is_empty() {
        ui.collapsing(format!("Show {} more moments", more.len()), |ui| {
            for e in more {
                entry(ui, e, false, &mut go);
            }
        });
    }
    go
}

fn moment(
    ui: &mut egui::Ui,
    d: &Content,
    feed: &Feed,
    b: &Book,
    day: u64,
    event: u64,
) -> Option<Go> {
    let mut go = None;
    let Some(e) = b
        .moment(event)
        .or_else(|| {
            b.accounts
                .objects
                .values()
                .flatten()
                .find(|e| e.event == event)
        })
        .or_else(|| {
            b.accounts
                .rooms
                .values()
                .flat_map(|account| account.naming_example.iter().chain(&account.latest))
                .find(|e| e.event == event)
        })
    else {
        ui.weak("This moment is no longer kept in the chronicle.");
        if ui.link(format!("Day {}", book::day_number(day))).clicked() {
            go = Some(Go::Page(Page::Day(day)));
        }
        return go;
    };
    ui.weak(book::clock(e.time));
    ui.label(
        RichText::new(&e.sentence)
            .size(16.)
            .color(if e.good() { GOLD } else { TROUBLE }),
    );
    if !e.detail.is_empty() {
        ui.label(format!("“{}”", e.detail));
    }
    ui.add_space(4.);
    ui.horizontal_wrapped(|ui| {
        for t in e.targets() {
            match t {
                book::Target::Resident(who) => {
                    if let Some(p) = d.people.get(who) {
                        if ui
                            .button(format!("Follow {}", p.name))
                            .on_hover_text("Follow them as they are now")
                            .clicked()
                        {
                            go = Some(Go::Resident(who));
                        }
                        if ui
                            .small_button(format!("{}'s chronicle", p.name))
                            .clicked()
                        {
                            go = Some(Go::Page(Page::Person(who)));
                        }
                    }
                }
                book::Target::Place(room) => {
                    if room < d.rooms.len()
                        && ui
                            .button(room_name(d, room))
                            .on_hover_text("Open its chronicle")
                            .clicked()
                    {
                        go = Some(Go::Page(Page::Place(room)));
                    }
                }
                book::Target::Event(id) => {
                    if ui
                        .button("What led to this")
                        .on_hover_text("Its recorded causes and what came of it")
                        .clicked()
                    {
                        go = Some(Go::Page(Page::Event(id)));
                    }
                    if feed.view.events.iter().any(|row| row.id == id) {
                        if ui
                            .button("Open the event")
                            .on_hover_text("Its causes and effects in the event log")
                            .clicked()
                        {
                            go = Some(Go::Event(id));
                        }
                    } else {
                        ui.weak("The original event has left the recent log; this is what the island kept of it.");
                    }
                }
            }
        }
    });
    ui.add_space(4.);
    object_links(ui, feed, event, &mut go);
    let rec = Record::new(b, &feed.view.events);
    kept_chain(ui, d, b, &rec, e.event, e.time, &mut go);
    let others: Vec<&Entry> = b
        .of_person(e.actor)
        .into_iter()
        .filter(|x| x.event != e.event)
        .rev()
        .take(4)
        .collect();
    if !others.is_empty() {
        ui.add_space(4.);
        ui.strong(format!(
            "Also remembered of {}",
            d.people.get(e.actor).map_or("them", |p| p.name.as_str())
        ));
        for x in others {
            entry(ui, x, true, &mut go);
        }
    }
    go
}

fn person(ui: &mut egui::Ui, d: &Content, b: &Book, tales: &Tales, who: Id) -> Option<Go> {
    let mut go = None;
    if ui.link("Relationships and news").clicked() {
        go = Some(Go::Page(Page::Relationships(who)));
    }
    let Some(p) = d.people.get(who) else {
        ui.weak("No such resident.");
        return None;
    };
    ui.horizontal_wrapped(|ui| {
        if ui.button(format!("Follow {}", p.name)).clicked() {
            go = Some(Go::Resident(who));
        }
        if ui
            .button(format!("Search everything about {}", p.name))
            .on_hover_text("Every recorded event they were part of, not only the notable ones")
            .clicked()
        {
            go = Some(Go::Search(p.name.clone()));
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(format!("{}'s days", p.name))
            .on_hover_text("Where they went, what they chose and why, whom they met")
            .clicked()
        {
            go = Some(Go::Page(Page::Life { who, day: None }));
        }
        let n = tales.of_person(who).len();
        if ui
            .add_enabled(n > 0, egui::Button::new(format!("Stories ({n})")))
            .on_hover_text("The longer stories they are part of")
            .clicked()
        {
            go = Some(Go::Page(Page::Stories(Some(who))));
        }
    });
    let mine = b.of_person(who);
    if mine.is_empty() {
        ui.weak(format!("Nothing about {} is in the chronicle yet.", p.name));
    }
    let mut last = None;
    for e in mine.iter().rev() {
        let day = e.time / book::DAY;
        if last != Some(day) {
            if ui
                .link(RichText::new(format!("Day {}", book::day_number(day))).strong())
                .clicked()
            {
                go = Some(Go::Page(Page::Day(day)));
            }
            last = Some(day);
        }
        entry(ui, e, false, &mut go);
    }
    go
}

fn places(ui: &mut egui::Ui, d: &Content, b: &Book) -> Option<Go> {
    let mut go = None;
    if b.places.is_empty() {
        ui.weak("No place has earned a name or a strong standing yet.");
    }
    for (settlement, places) in b.places_by_settlement(d) {
        ui.separator();
        ui.heading(&d.settlements[settlement].name);
        for p in places {
            place_line(ui, d, p, &mut go);
        }
    }
    if !b.namings.is_empty() {
        ui.add_space(6.);
        ui.strong("Names given and lost");
        for n in b.namings.iter().rev() {
            ui.horizontal_wrapped(|ui| {
                ui.weak(book::clock(n.time));
                if ui.link(room_name(d, n.room)).clicked() {
                    go = Some(Go::Page(Page::Place(n.room)));
                }
                ui.label(naming(n));
            });
        }
    }
    go
}

fn naming(n: &book::NamingLine) -> String {
    match (&n.was, &n.now) {
        (None, Some(new)) => format!("Came to be called “{new}”"),
        (Some(old), Some(new)) => format!("Went from “{old}” to “{new}”"),
        (Some(old), None) => format!("Stopped being called “{old}”"),
        (None, None) => String::new(),
    }
}

fn place(ui: &mut egui::Ui, d: &Content, b: &Book, room: Id) -> Option<Go> {
    ui.heading(room_name(d, room));
    let mut go = ui.link("Find it now").clicked().then_some(Go::Place(room));
    if let Some(account) = b.accounts.rooms.get(&room) {
        for line in account.summary() {
            ui.label(line);
        }
    }
    ui.separator();
    ui.strong("Naming history");
    let mut names = b.namings.iter().rev().filter(|n| n.room == room).peekable();
    if names.peek().is_none() {
        ui.weak("No name changes are recorded.");
    }
    for name in names {
        ui.label(format!("{} · {}", book::clock(name.time), naming(name)));
    }
    ui.separator();
    ui.strong("Kept moments");
    let mut moments = std::collections::BTreeMap::new();
    for e in b.entries().filter(|e| e.room == room) {
        moments.insert(e.event, e);
    }
    if let Some(account) = b.accounts.rooms.get(&room) {
        for e in account.naming_example.iter().chain(&account.latest) {
            moments.insert(e.event, e);
        }
    }
    if moments.is_empty() {
        ui.weak("No moments are kept for this place.");
    }
    for e in moments.into_values().rev() {
        entry(ui, e, true, &mut go);
    }
    go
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
        ui.heading(format!("{} · #{}", thing.name, thing.serial));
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
    // Prefer the logbook's fuller account when both records contain a moment.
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
    for row in f.logbook().object_entries(serial) {
        if let Some(&room) = row.rooms.first() {
            moments.insert(row.event, (row.time, row.actor, room, row.text.clone()));
        }
    }
    for (id, (time, actor, room, text)) in moments.into_iter().rev() {
        ui.separator();
        ui.weak(book::clock(time));
        let target = if accounts
            .objects
            .get(&serial)
            .is_some_and(|rows| rows.iter().any(|e| e.event == id))
            || f.chronicle.moment(id).is_some()
        {
            Some(Page::Moment {
                day: time / book::DAY,
                event: id,
            })
        } else {
            f.events
                .iter()
                .any(|e| e.id == id)
                .then_some(Page::Event(id))
        };
        if let Some(page) = target {
            if ui.link(text).clicked() {
                go = Some(Go::Page(page));
            }
        } else {
            ui.label(text);
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(person) = d.people.get(actor)
                && ui.link(&person.name).clicked()
            {
                go = Some(Go::Page(Page::Person(actor)));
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
            if ui.selectable_label(on, label).clicked() {
                query.from_day = from;
                query.to_day = to;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let day = |ui: &mut egui::Ui, label: &str, v: &mut Option<u64>, default: u64| {
            let mut on = v.is_some();
            if ui.checkbox(&mut on, label).changed() {
                *v = on.then_some(default);
            }
            if let Some(n) = v {
                let mut shown = book::day_number(*n);
                ui.add(
                    egui::DragValue::new(&mut shown)
                        .range(1..=book::day_number(today))
                        .prefix("day "),
                );
                *n = shown - 1;
            }
        };
        day(ui, "From", &mut query.from_day, today.saturating_sub(2));
        day(ui, "to", &mut query.to_day, today);
        if query.timed() && ui.small_button("Any time").clicked() {
            query.reset_time();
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
             words from what happened. Pick a time range to narrow it, or list a day by \
             itself.",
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

/// What led to a moment and what came of it, as its day's record kept them.
/// Returns false when the day kept no chain for it.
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
    ui.strong("What led to this");
    if c.earlier {
        ui.weak("…after earlier steps the record no longer holds:");
    }
    for s in &c.before {
        kept_step(ui, d, rec, s, go);
    }
    if !c.after.is_empty() {
        ui.add_space(4.);
        ui.strong("What came of it");
        for s in &c.after {
            kept_step(ui, d, rec, s, go);
        }
    }
    true
}

/// One event with its recorded causes and what came of it.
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
    ui.weak(format!("Recorded · {}", book::clock(h.time)));
    ui.label(
        RichText::new(&h.text)
            .size(16.)
            .color(if h.moment { GOLD } else { Color32::WHITE }),
    );
    ui.horizontal_wrapped(|ui| {
        for who in [Some(h.actor), h.peer.filter(|p| *p != h.actor)]
            .into_iter()
            .flatten()
        {
            if let Some(p) = d.people.get(who) {
                if ui
                    .button(format!("Follow {}", p.name))
                    .on_hover_text("Follow them as they are now")
                    .clicked()
                {
                    go = Some(Go::Resident(who));
                }
            }
        }
        if h.room < d.rooms.len()
            && ui
                .button(room_name(d, h.room))
                .on_hover_text("Open its chronicle")
                .clicked()
        {
            go = Some(Go::Page(Page::Place(h.room)));
        }
        object_links(ui, feed, id, &mut go);
        if h.moment
            && ui
                .small_button("Chronicle moment")
                .on_hover_text("How the chronicle remembers it")
                .clicked()
        {
            go = Some(Go::Page(Page::Moment {
                day: h.time / book::DAY,
                event: id,
            }));
        }
        if feed.view.events.iter().any(|row| row.id == id)
            && ui
                .small_button("Open in the event log")
                .on_hover_text("Show it in the Log at the bottom of the screen")
                .clicked()
        {
            go = Some(Go::Event(id));
        }
    });
    ui.add_space(4.);
    if rec.causes(id).is_none() && kept_chain(ui, d, b, &rec, id, h.time, &mut go) {
        // The ring has let it go, but its day kept the chain in words.
        ui.add_space(2.);
        ui.weak("These events have left the detailed record; the day's record kept them in words.");
        return go;
    }
    ui.strong("What led to this");
    match rec.causes(id) {
        None => {
            ui.weak(rec.status(id).explain(since));
        }
        Some(c) if c.is_empty() => {
            ui.weak("No earlier event is recorded as its cause: it started here.");
        }
        Some(causes) => {
            let mut gone = 0;
            for c in &causes {
                match c {
                    Link::Kept(p, c) => {
                        if let Some(why) = find::because(d, c) {
                            ui.label(RichText::new(why).small().color(GOLD));
                        }
                        linked(ui, d, p, &mut go)
                    }
                    Link::Gone(..) => gone += 1,
                }
            }
            if gone > 0 {
                let why = causes.iter().find_map(|c| match c {
                    Link::Gone(_, st) => Some(st.explain(since)),
                    Link::Kept(..) => None,
                });
                ui.label(
                    RichText::new(format!(
                        "{gone} earlier cause{} no longer kept. {}",
                        if gone == 1 { " is" } else { "s are" },
                        why.unwrap_or_default()
                    ))
                    .italics()
                    .color(Color32::LIGHT_GRAY),
                );
            }
            let (chain, lost) = rec.chain(id);
            if chain.len() > 2 {
                egui::CollapsingHeader::new(format!(
                    "Trace back {} steps to the first kept cause",
                    chain.len() - 1
                ))
                .id_salt(("chain", id))
                .show(ui, |ui| {
                    for step in &chain {
                        if let Some(h) = rec.hit(*step) {
                            if *step == id {
                                ui.horizontal_wrapped(|ui| {
                                    ui.weak(book::clock(h.time));
                                    ui.strong(&h.text);
                                });
                            } else {
                                linked(ui, d, &h, &mut go);
                            }
                        }
                    }
                    if lost {
                        ui.weak("Before that, the record has run out.");
                    }
                });
            }
        }
    }
    ui.add_space(4.);
    ui.strong("What came of it");
    let effects = rec.effects(id);
    if effects.is_empty() {
        ui.weak(if h.traced {
            "Nothing recorded since lists this as its cause."
        } else {
            "Its consequences have left the record with the events around it."
        });
    }
    for e in &effects {
        linked(ui, d, e, &mut go);
    }
    ui.add_space(4.);
    egui::CollapsingHeader::new("Details")
        .id_salt(("event-details", id))
        .show(ui, |ui| {
            ui.weak(format!(
                "Event #{id} · {} · simulation minute {}",
                h.what.as_deref().unwrap_or("chronicle moment"),
                h.time
            ));
            if let Some(c) = rec.causes(id) {
                let ids: Vec<String> = c
                    .iter()
                    .map(|l| match l {
                        Link::Kept(p, c) => format!("#{} ({:?})", p.event, c.why),
                        Link::Gone(c, _) => format!("#{} ({:?}, gone)", c.event, c.why),
                    })
                    .collect();
                if !ids.is_empty() {
                    ui.weak(format!("Recorded causes: {}", ids.join(", ")));
                }
            }
            if !h.traced {
                ui.weak(rec.status(id).explain(since));
            }
        });
    go
}

fn incident_line(ui: &mut egui::Ui, i: &sim_core::SurgeIncident, go: &mut Option<Go>) {
    let colour = if i.reopened().is_some() {
        GOLD
    } else {
        TROUBLE
    };
    if ui
        .link(RichText::new(i.headline()).color(colour))
        .on_hover_text("Who moved which crates, what got wet and who reopened the apron")
        .clicked()
    {
        *go = Some(Go::Page(Page::Incident(i.id)));
    }
}

/// Every kept incident, newest first, narrowed by a search over its places,
/// people, crates and wording.
fn incidents(ui: &mut egui::Ui, d: &Content, b: &Book, query: &mut String) -> Option<Go> {
    let mut go = None;
    ui.horizontal(|ui| {
        ui.label("Search");
        ui.add(
            egui::TextEdit::singleline(query)
                .hint_text("a resident, crate or place")
                .desired_width(220.),
        );
        if !query.is_empty() && ui.small_button("Clear").clicked() {
            query.clear();
        }
    });
    let found: Vec<_> = b
        .incidents
        .iter()
        .rev()
        .filter(|i| i.matches(d, query.as_str()))
        .collect();
    if b.incidents.is_empty() {
        ui.weak("No incidents yet. A Lantern Bay surge is kept here whole once it is warned.");
    } else if found.is_empty() {
        ui.weak("No incident mentions that.");
    }
    for i in found {
        incident_line(ui, i, &mut go);
        let hands: Vec<_> = i
            .hands()
            .into_iter()
            .filter_map(|who| d.people.get(who).map(|p| p.name.as_str()))
            .collect();
        if !hands.is_empty() {
            ui.weak(format!("{}: {}", book::clock(i.starts), hands.join(", ")));
        }
    }
    go
}

/// One incident told in order: the warning, the crates the crew moved, the
/// flood and what it caught, the inspection and the reopening, each linked to
/// the people and places in it.
fn incident(ui: &mut egui::Ui, d: &Content, feed: &Feed, b: &Book, id: u64) -> Option<Go> {
    let mut go = None;
    let Some(i) = b.incident(id) else {
        ui.weak("This incident is no longer kept.");
        return go;
    };
    let colour = if i.reopened().is_some() {
        GOLD
    } else {
        TROUBLE
    };
    ui.label(RichText::new(i.headline()).size(16.).color(colour));
    ui.weak(format!(
        "Gale from {} to {}",
        book::clock(i.starts),
        book::clock(i.ends)
    ));
    ui.horizontal_wrapped(|ui| {
        for (label, room) in [("Apron", i.apron), ("Dry yard", i.yard)] {
            if room < d.rooms.len()
                && ui
                    .button(format!("{label}: {}", room_name(d, room)))
                    .on_hover_text("Visit this place now")
                    .clicked()
            {
                go = Some(Go::Place(room));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.weak("Ferry crew:");
        for &who in &i.crew {
            if let Some(p) = d.people.get(who)
                && ui
                    .link(&p.name)
                    .on_hover_text("Follow them as they are now")
                    .clicked()
            {
                go = Some(Go::Resident(who));
            }
        }
    });
    if let Some(dispatch) = feed
        .view
        .gangway_dispatch
        .as_ref()
        .filter(|offer| offer.incident == id)
    {
        ui.collapsing(
            format!("Rush survey with {}", d.people[dispatch.pilot].name),
            |ui| match &dispatch.offer {
                Ok(offer) => {
                    let pilot = dispatch.pilot;
                    if ui.link(format!("Follow {}", d.people[pilot].name)).clicked() {
                        go = Some(Go::Resident(pilot));
                    }
                    let start = feed.view.poses[pilot].room;
                    let route = std::iter::once(start)
                        .chain(offer.route.iter().copied())
                        .map(|room| room_name(d, room))
                        .collect::<Vec<_>>()
                        .join(" → ");
                    ui.label(format!("{route} → flight over the gangway → airstrip"));
                    ui.label(format!(
                        "Arrives around {} · survey ready around {} · {} charge units above return reserve",
                        book::clock(offer.arrival),
                        book::clock(offer.survey_ready),
                        offer.margin
                    ));
                    if let Some(routine) = &offer.routine {
                        ui.label(format!("Pauses {routine}"));
                    }
                    let error_id = ui.id();
                    if ui.button("Confirm rush survey").clicked() {
                        let failed = feed
                            .input
                            .try_send(crate::bridge::Cmd::DispatchGangway(id))
                            .is_err();
                        ui.memory_mut(|m| m.data.insert_temp(error_id, failed));
                    }
                    if ui
                        .memory(|m| m.data.get_temp::<bool>(error_id))
                        .unwrap_or(false)
                    {
                        ui.weak("The request could not be sent. Try confirming again.");
                    }
                }
                Err(reason) => {
                    ui.label(*reason);
                }
            },
        );
    }
    if let Some((incident, reason)) = feed.view.dispatch_feedback
        && incident == id
    {
        ui.weak(reason);
    }
    let mut step = |ui: &mut egui::Ui, s: &sim_core::SurgeStep| {
        ui.horizontal_wrapped(|ui| {
            ui.weak(book::clock(s.time));
            if let Some(p) = d.people.get(s.actor)
                && ui.link(&p.name).clicked()
            {
                go = Some(Go::Resident(s.actor));
            }
            ui.label(&s.detail);
            if feed.view.events.iter().any(|row| row.id == s.event) {
                if ui
                    .small_button("Event")
                    .on_hover_text("Its causes and effects in the event log")
                    .clicked()
                {
                    go = Some(Go::Event(s.event));
                }
            }
        });
    };
    let sections: [(&str, Vec<&sim_core::SurgeStep>, &str); 8] = [
        (
            "Warning",
            i.warning().into_iter().collect(),
            "No warning kept.",
        ),
        (
            "Moved to the dry yard",
            i.secured().collect(),
            if i.flooded().is_some() {
                "Nobody moved a crate before the water came."
            } else {
                "No crates moved yet."
            },
        ),
        (
            "Flooding",
            i.flooded().into_iter().chain(i.wet()).collect(),
            "The water has not reached the apron yet.",
        ),
        (
            "Inspection",
            i.inspection().into_iter().chain(i.recovered()).collect(),
            "Nobody has inspected the apron yet.",
        ),
        (
            "Back in service",
            i.reopened().into_iter().collect(),
            if i.flooded().is_some() {
                "The apron is still closed."
            } else {
                "The crew is preparing for the surge."
            },
        ),
        (
            "Ferry gangway",
            i.gangway_steps()
                .filter(|s| !s.kind.starts_with("gangway_rush_"))
                .collect(),
            "",
        ),
        (
            "Observer intervention",
            i.gangway_steps()
                .filter(|s| s.kind.starts_with("gangway_rush_"))
                .collect(),
            "",
        ),
        (
            "Crates set back",
            i.returned().collect(),
            "No crate has gone back to the apron yet.",
        ),
    ];
    for (title, steps, none) in sections {
        if steps.is_empty() && none.is_empty() {
            continue;
        }
        ui.add_space(4.);
        ui.strong(title);
        if steps.is_empty() {
            ui.weak(none);
        }
        for s in steps {
            step(ui, s);
        }
    }
    go
}

/// One story: its day and kind, the sentence, and links to the residents,
/// places and recorded events it stands on.
fn told(ui: &mut egui::Ui, d: &Content, t: &Told, go: &mut Option<Go>) {
    ui.weak(format!("Day {} · {}", book::day_number(t.day), t.category));
    ui.label(RichText::new(one_based(&t.story)).color(GOLD));
    ui.horizontal_wrapped(|ui| {
        for &who in &t.people {
            if let Some(p) = d.people.get(who)
                && ui
                    .small_button(&p.name)
                    .on_hover_text(format!("{}'s days and stories", p.name))
                    .clicked()
            {
                *go = Some(Go::Page(Page::Life {
                    who,
                    day: Some(t.day),
                }));
            }
        }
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
    ui.horizontal_wrapped(|ui| {
        ui.weak("Recorded as");
        for &id in &t.cited {
            if ui
                .small_button(format!("#{id}"))
                .on_hover_text("This event: what led to it and what came of it")
                .clicked()
            {
                *go = Some(Go::Page(Page::Event(id)));
            }
        }
    });
    ui.add_space(6.);
}

/// The island's stories, newest first, or one resident's.
fn stories(ui: &mut egui::Ui, d: &Content, t: &Tales, who: Option<Id>) -> Option<Go> {
    let mut go = None;
    let name = |i: Id| d.people.get(i).map_or("Someone", |p| p.name.as_str());
    match who {
        None => {
            ui.weak(
                "Longer stories told whole from what was recorded: the fullest of each \
                 kind each week, and every storm.",
            );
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
                told(ui, d, x, &mut go);
            }
        }
        Some(w) => {
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("{}'s days", name(w))).clicked() {
                    go = Some(Go::Page(Page::Life { who: w, day: None }));
                }
                if ui.button("Everyone's stories").clicked() {
                    go = Some(Go::Page(Page::Stories(None)));
                }
            });
            let mine = t.of_person(w);
            if mine.is_empty() {
                ui.label(format!("No story names {} yet.", name(w)));
            }
            for x in mine.iter().rev() {
                told(ui, d, x, &mut go);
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
            Color32::WHITE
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
                RichText::new(format!("Why: {}", b.why))
                    .italics()
                    .color(Color32::LIGHT_GRAY),
            );
        }
        if b.legs > 0 {
            ui.weak(format!(
                "Walked {} stretch{}, there by {}",
                b.legs,
                if b.legs == 1 { "" } else { "es" },
                hm(b.arrived)
            ));
        }
        for n in &b.notes {
            ui.horizontal_wrapped(|ui| {
                let text = RichText::new(n.line()).color(if n.bad {
                    TROUBLE
                } else {
                    Color32::LIGHT_GRAY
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

/// Open the recorded hour directly, with the rest of the day one click away.
fn life_at(
    ui: &mut egui::Ui,
    d: &Content,
    tales: &Tales,
    who: Id,
    time: sim_core::Minute,
    event: u64,
) -> Option<Go> {
    let day = time / book::DAY;
    let mut go = None;
    ui.strong(format!("Day {} · {}", book::day_number(day), hm(time)));
    ui.horizontal_wrapped(|ui| {
        if ui.link("Read the full day").clicked() {
            go = Some(Go::Page(Page::Life {
                who,
                day: Some(day),
            }));
        }
        if ui.link("Read the News event").clicked() {
            go = Some(Go::Page(Page::Event(event)));
        }
    });
    match tales.life.as_ref().filter(|life| life.who == who) {
        None => {
            ui.weak("Reading this resident's day…");
        }
        Some(life) => {
            let beat = life
                .day(day)
                .and_then(|day| day.beats.iter().rev().find(|beat| beat.time <= time));
            if let Some(beat) = beat {
                stretch(ui, d, beat, who, day, &mut go);
            } else {
                ui.weak("No stretch of this resident's day was kept for that time.");
            }
        }
    }
    go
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
) -> Option<Go> {
    let mut go = None;
    let Some(p) = d.people.get(who) else {
        ui.weak("No such resident.");
        return None;
    };
    let t: &Tales = &feed.view.tales;
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(format!("Follow {}", p.name))
            .on_hover_text("Follow them as they are now")
            .clicked()
        {
            go = Some(Go::Resident(who));
        }
        let n = t.of_person(who).len();
        if ui
            .add_enabled(n > 0, egui::Button::new(format!("Stories ({n})")))
            .on_hover_text("The longer stories they are part of")
            .clicked()
        {
            go = Some(Go::Page(Page::Stories(Some(who))));
        }
        if ui
            .button(format!("Remembered ({})", b.of_person(who).len()))
            .on_hover_text("The island chronicle's moments with them")
            .clicked()
        {
            go = Some(Go::Page(Page::Person(who)));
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
            if ui.selectable_label(x.index == shown.index, label).clicked() {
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
        ui.label(RichText::new(note).italics().color(Color32::LIGHT_GRAY));
    }
    if !shown.shape.is_empty() {
        let h: Vec<String> = shown
            .shape
            .iter()
            .map(|(w, m)| format!("{}h{:02} {w}", m / 60, m % 60))
            .collect();
        ui.label(format!(
            "By the clock, they spent: {} (walks included).",
            h.join(", ")
        ));
    }
    let needs: Vec<String> = shown
        .needs
        .iter()
        .take(3)
        .map(|(k, v)| format!("{k} ×{v}"))
        .collect();
    let choices = match shown.decisions {
        0 => "No choices recorded".to_string(),
        1 => "1 choice".to_string(),
        n => format!("{n} choices"),
    };
    let reasons = if needs.is_empty() {
        if shown.decisions == 0 {
            "No decision reasons were recorded.".to_string()
        } else {
            "The record gives no motive for those choices.".to_string()
        }
    } else {
        format!("Most often for: {}.", needs.join(", "))
    };
    let journeys = match shown.legs {
        0 => "No journeys recorded".to_string(),
        1 => "1 journey".to_string(),
        n => format!("{n} journeys"),
    };
    let wages = match shown.wages {
        0 => "No pay arrived".to_string(),
        1 => "Pay arrived once".to_string(),
        n => format!("Pay arrived {n} times"),
    };
    let setbacks = match shown.wrong {
        0 => "No recorded setbacks".to_string(),
        1 => "1 setback".to_string(),
        n => format!("{n} setbacks"),
    };
    ui.label(format!(
        "{choices}. {reasons} {journeys}. {wages}. {setbacks}."
    ));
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
            told(ui, d, x, &mut go);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_and_object_pages_return_to_their_origin() {
        let mut chronicle = Chronicle::default();
        let moment = Page::Moment { day: 1, event: 42 };
        chronicle.open_page(moment);
        chronicle.open_page(Page::Place(7));
        chronicle.trail.back();
        assert_eq!(chronicle.page(), moment);
        chronicle.open_page(Page::Object(12));
        chronicle.trail.back();
        assert_eq!(chronicle.page(), moment);
        chronicle.open_person(2);
        chronicle.open_page(Page::Object(12));
        chronicle.trail.back();
        assert_eq!(chronicle.page(), Page::Person(2));
    }

    #[test]
    fn resident_life_story_pages_nest_under_the_person() {
        let mut c = Chronicle::default();
        c.open_life(4);
        assert!(c.open);
        assert_eq!(c.page(), Page::Life { who: 4, day: None });
        assert_eq!(
            c.trail.crumbs(),
            [
                Page::Overview,
                Page::Person(4),
                Page::Life { who: 4, day: None }
            ]
        );
        assert_eq!(Book::parent(Page::Stories(Some(4))), Some(Page::Person(4)));
        assert_eq!(Book::parent(Page::Stories(None)), Some(Page::Overview));
    }

    #[test]
    fn chronicle_search_returns_to_the_same_search_and_row() {
        let mut c = Chronicle::default();
        c.open_search("Harbor");
        c.search.query.from_day = Some(2);
        c.arrive();
        assert_eq!(c.page(), Page::Search);
        assert!(!c.search.reveal, "nothing opened yet, nothing to scroll to");
        // Open a result, then follow two causes back.
        c.open_result(40);
        c.arrive();
        c.trail.open(Page::Event(31));
        c.arrive();
        c.trail.open(Page::Event(12));
        c.arrive();
        assert_eq!(c.page(), Page::Event(12));
        assert_eq!(
            c.trail.crumbs(),
            [Page::Overview, Page::Search, Page::Event(12)]
        );
        // One step back is the previous cause, not the list.
        c.trail.back();
        c.arrive();
        assert_eq!(c.page(), Page::Event(31));
        // "Back to the search" skips the rest of the chain in one click.
        c.back_to_results();
        c.arrive();
        assert_eq!(c.page(), Page::Search);
        assert_eq!(c.search.query.text, "Harbor");
        assert_eq!(c.search.query.from_day, Some(2));
        assert_eq!(c.search.opened, Some(40), "the opened row is remembered");
        assert!(c.search.reveal, "and scrolled back into view");
        // Back again leaves the search for where the observer started.
        c.trail.back();
        c.arrive();
        assert_eq!(c.page(), Page::Overview);
        // With no search on the trail, Back to results opens it fresh.
        c.trail.open(Page::Event(5));
        c.back_to_results();
        assert_eq!(c.page(), Page::Search);
    }
}
