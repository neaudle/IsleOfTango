//! The Chronicle window: the island's history as the observer browses it,
//! from an overview of eras and recent notable moments down through seasons,
//! weeks and days to one moment and the people and place in it. It reads the
//! shared [`Book`] from the frame and formats only the page on screen.
use super::browse::{Pages, Trail};
use crate::chronicle::{self as book, Book, Coverage, Entry, Page};
use crate::{View, bridge::Feed};
use bevy_egui::egui::{self, Color32, RichText};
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
    trail: Trail<Page>,
    /// What the incident search is looking for.
    query: String,
}

/// What a click in the chronicle asks for, handled after drawing.
enum Go {
    Page(Page),
    Resident(Id),
    Place(Id),
    Event(u64),
}

impl Chronicle {
    /// Open the window on one resident's moments.
    pub(crate) fn open_person(&mut self, who: Id) {
        self.open = true;
        self.trail.open(Page::Person(who));
    }
    /// Open the window on a page (captures and tests).
    pub(crate) fn open_page(&mut self, page: Page) {
        self.open = true;
        self.trail.open(page);
    }

    pub(crate) fn window(&mut self, ctx: &egui::Context, feed: &Feed, v: &mut View) {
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
        let mut open = self.open;
        let mut go = None;
        egui::Window::new("Island chronicle")
            .open(&mut open)
            .default_pos([420., 80.])
            .default_width(430.)
            .max_height((ctx.content_rect().height() - 32.).max(160.))
            .show(ctx, |ui| {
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
                self.trail.bar(ui, |p| book::title(b, p, name));
                let page = self.trail.current();
                let steps = b.neighbours(page);
                if steps != (None, None) {
                    self.trail.steps(ui, steps, |p| book::title(b, p, name));
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt(("chronicle", format!("{page:?}")))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        go = match page {
                            Page::Overview => overview(ui, d, b),
                            Page::Season(s) => season(ui, d, b, s),
                            Page::Week(w) => week(ui, d, b, w),
                            Page::Day(n) => day(ui, d, b, n),
                            Page::Moment { day, event } => moment(ui, d, feed, b, day, event),
                            Page::Person(who) => person(ui, d, b, who),
                            Page::Places => places(ui, d, b),
                            Page::Incidents => incidents(ui, d, b, &mut self.query),
                            Page::Incident(id) => incident(ui, d, feed, b, id),
                        };
                    });
            });
        self.open = open;
        match go {
            Some(Go::Page(p)) => self.trail.open(p),
            Some(Go::Resident(who)) => super::go(v, feed, who),
            Some(Go::Place(room)) => crate::panel::open_room(v, feed, room, Some(40.)),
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
                    .on_hover_text(format!("{n} moments here · go there now"))
                    .clicked()
                {
                    *go = Some(Go::Place(room));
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

fn overview(ui: &mut egui::Ui, d: &Content, b: &Book) -> Option<Go> {
    let mut go = None;
    if b.is_empty() {
        ui.label("Nothing has been remembered yet.");
        ui.weak(
            "Quarrels, new friendships, gifts, festivals, voyages and finds are written \
             here as they happen, by day, week and season.",
        );
        return None;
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
                format!("Today, day {}", today + 1),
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
    if let Some(w) = b.latest_notable() {
        ui.add_space(4.);
        ui.strong(format!(
            "Notable lately · week {}{}",
            w.index + 1,
            if w.coverage == Coverage::Ongoing {
                " (so far)"
            } else {
                ""
            }
        ));
        for e in &w.notable {
            entry(ui, e, true, &mut go);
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
        ui.horizontal_wrapped(|ui| {
            ui.strong("Places the island talks about");
            if ui.small_button("All places").clicked() {
                go = Some(Go::Page(Page::Places));
            }
        });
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
            .on_hover_text("Go there now")
            .clicked()
        {
            *go = Some(Go::Place(p.room));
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
            if ui.link(format!("Day {}", day.index + 1)).clicked() {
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
        None => {
            ui.weak("No summary was kept for this day.");
        }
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
    for e in &page.entries {
        entry(ui, e, false, &mut go);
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
    let Some(e) = b.moment(event) else {
        ui.weak("This moment is no longer kept in the chronicle.");
        if ui.link(format!("Day {}", day + 1)).clicked() {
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
                            .button(format!("Go to {}", room_name(d, room)))
                            .on_hover_text("Visit this place now")
                            .clicked()
                    {
                        go = Some(Go::Place(room));
                    }
                }
                book::Target::Event(id) => {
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

fn person(ui: &mut egui::Ui, d: &Content, b: &Book, who: Id) -> Option<Go> {
    let mut go = None;
    let Some(p) = d.people.get(who) else {
        ui.weak("No such resident.");
        return None;
    };
    if ui.button(format!("Follow {}", p.name)).clicked() {
        go = Some(Go::Resident(who));
    }
    let mine = b.of_person(who);
    if mine.is_empty() {
        ui.weak(format!("Nothing about {} is in the chronicle yet.", p.name));
    }
    let mut last = None;
    for e in mine.iter().rev() {
        let day = e.time / book::DAY;
        if last != Some(day) {
            if ui
                .link(RichText::new(format!("Day {}", day + 1)).strong())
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
    for p in &b.places {
        place_line(ui, d, p, &mut go);
    }
    if !b.namings.is_empty() {
        ui.add_space(6.);
        ui.strong("Names given and lost");
        for n in b.namings.iter().rev() {
            let said = match (&n.was, &n.now) {
                (None, Some(new)) => format!("came to be called \"{new}\""),
                (Some(old), Some(new)) => format!("went from \"{old}\" to \"{new}\""),
                (Some(old), None) => format!("is no longer called \"{old}\""),
                (None, None) => continue,
            };
            ui.horizontal_wrapped(|ui| {
                ui.weak(book::clock(n.time));
                if ui.link(room_name(d, n.room)).clicked() {
                    go = Some(Go::Place(n.room));
                }
                ui.label(said);
            });
        }
    }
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
    let sections: [(&str, Vec<&sim_core::SurgeStep>, &str); 7] = [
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
        ("Ferry gangway", i.gangway_steps().collect(), ""),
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
