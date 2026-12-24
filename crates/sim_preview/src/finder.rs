//! Search current island state and hand recorded searches off to Chronicle.
use crate::egui::{self, Context, Key, Modifiers, Ui};
use crate::{View, bridge::Feed, falls, observer::Watch};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Target {
    Resident(usize),
    Place(usize),
}

impl Target {
    pub(crate) fn resident(self) -> Option<usize> {
        match self {
            Self::Resident(id) => Some(id),
            Self::Place(_) => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Finder {
    pub(crate) open: bool,
    focus: bool,
    pub(crate) query: String,
    filter: Filter,
    selected: Option<ResultTarget>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    People,
    Places,
    Services,
    Objects,
}

impl Filter {
    const TABS: [(Self, &'static str); 5] = [
        (Self::All, "All"),
        (Self::People, "People"),
        (Self::Places, "Places"),
        (Self::Services, "Services"),
        (Self::Objects, "Objects"),
    ];

    fn includes(self, row: &Match<'_>) -> bool {
        self == Self::All
            || self == row.category
            || (self == Self::Places && row.category == Self::Services)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Action {
    Inspect,
    Locate,
    Follow,
}

fn rank(name: &str, detail: &str, aliases: &str, words: &[&str]) -> Option<u8> {
    if words.is_empty() {
        return Some(1);
    }
    let name = name.to_lowercase();
    let detail = detail.to_lowercase();
    let aliases = aliases.to_lowercase();
    words
        .iter()
        .all(|word| name.contains(word) || detail.contains(word) || aliases.contains(word))
        .then(|| {
            if name == words.join(" ") {
                0
            } else if words.iter().all(|word| name.contains(word)) {
                1
            } else {
                2
            }
        })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ResultTarget {
    Live(Target),
    Object(u32),
    Waterfall(falls::Site),
}

fn object_target(feed: &Feed, thing: &sim_core::ThingRecord) -> Option<Target> {
    use crate::chronicle::{Target as StoryTarget, storied::current_target};
    match current_target(&feed.data, thing.place, None)? {
        StoryTarget::Resident(id) => Some(Target::Resident(id)),
        StoryTarget::Place(id) => Some(Target::Place(id)),
        _ => None,
    }
}

const PAGE_SIZE: usize = 32;

struct Match<'a> {
    category: Filter,
    target: ResultTarget,
    name: Cow<'a, str>,
    detail: String,
    rank: u8,
}

impl Finder {
    // The simulation can reorder the list between selecting a row and pressing Enter.
    fn selection(&self, rows: &[Match<'_>]) -> usize {
        rows.iter()
            .position(|row| Some(row.target) == self.selected)
            .unwrap_or(0)
    }
}

fn service_status(feed: &Feed, availability: sim_core::Availability) -> String {
    use sim_core::Availability;
    match availability {
        Availability::Available => "Available here".into(),
        Availability::Queueable { retry } => format!(
            "Full · next boarding chance at {}",
            crate::chronicle::clock(retry)
        ),
        Availability::Unavailable(reason) => reason.describe(&feed.data),
        Availability::Unknown => "Availability unknown".into(),
    }
}

fn matches<'a>(feed: &'a Feed, query: &str, falls: Option<&falls::Sites>) -> Vec<Match<'a>> {
    let folded = query.to_lowercase();
    let words: Vec<_> = folded.split_whitespace().collect();
    let mut results: Vec<_> = falls
        .into_iter()
        .flat_map(falls::Sites::landmarks)
        .filter_map(|(name, site)| {
            let rank = if words.is_empty() {
                0
            } else {
                rank(&name, "Landmark", "", &words)?
            };
            Some(Match {
                category: Filter::Places,
                target: ResultTarget::Waterfall(*site),
                name: Cow::Owned(name),
                detail: "Landmark".into(),
                rank,
            })
        })
        .collect();

    let d = &feed.data;
    let mut add = |category, target, name: &'a str, detail: String, aliases: &str| {
        if let Some(rank) = rank(name, &detail, aliases, &words) {
            results.push(Match {
                category,
                target,
                name: Cow::Borrowed(name),
                detail,
                rank,
            });
        }
    };
    let fishing_grounds = d
        .resources
        .iter()
        .filter(|resource| matches!(resource.key.as_str(), "groundfish" | "kitt-groundfish"))
        .filter_map(|resource| resource.field)
        .filter(|&room| matches!(d.rooms[room].portal, sim_core::Portal::Sea));
    for p in d.active_residents() {
        let i = p.id;
        let pose = &feed.view.poses[i];
        let place = &d.rooms[pose.room];
        let town = &d.settlements[d.district(pose.room)].name;
        let hobby = pose.hobby.filter(|_| pose.act == sim_core::Act::Personal);
        let fishing = pose.voyage.is_some_and(|voyage| {
            voyage.stage == sim_core::VoyageStage::Working
                && fishing_grounds.clone().any(|room| room == voyage.water)
        });
        let (action, aliases) = if fishing {
            ("Fishing", "fish angling")
        } else if let Some(hobby) = hobby {
            let hobby = d.hobby(hobby);
            (
                hobby.name.as_str(),
                if hobby.key == "fishing" {
                    "fish angling"
                } else {
                    ""
                },
            )
        } else if pose.chisel_lesson.is_some() {
            ("Chisel lesson", "carving training")
        } else {
            (
                crate::panel::transit_activity(feed, i)
                    .unwrap_or_else(|| crate::panel::finder_activity(pose.act)),
                "",
            )
        };
        add(
            Filter::People,
            ResultTarget::Live(Target::Resident(i)),
            &p.name,
            format!("Happening now · {action} · {} · {town}", place.name),
            aliases,
        );
    }
    for (id, room) in d.rooms.iter().enumerate() {
        let town = &d.settlements[d.district(id)].name;
        let shop = feed
            .view
            .specialty_shops
            .iter()
            .find(|&&(room, _)| room == id);
        let mut labels = Vec::new();
        let mut aliases = Vec::new();
        if let Some((_, open)) = shop {
            labels.push(
                if *open {
                    "Available here · Shop open"
                } else {
                    "Shop closed"
                }
                .to_owned(),
            );
            aliases.push("store shopping");
        }
        if let Some(&(_, status)) = feed
            .view
            .meal_availability
            .iter()
            .find(|&&(room, _)| room == id)
        {
            labels.push(format!("Meal counter · {}", service_status(feed, status)));
            aliases.push("food lunch dinner supper");
            if room.key == "reach-cafe" {
                aliases.push("café cafe");
            }
        }
        for &(_, status) in feed
            .view
            .ferry_availability
            .iter()
            .filter(|&&(room, _)| room == id)
        {
            labels.push(format!("Ferry · {}", service_status(feed, status)));
            aliases.push("boat crossing transport");
        }
        let category = if labels.is_empty() {
            Filter::Places
        } else {
            Filter::Services
        };
        if fishing_grounds.clone().any(|ground| ground == id) {
            labels.push("Usual location · Fishing grounds".to_owned());
            aliases.push("fish angling");
        }
        if labels.is_empty() {
            labels.push("Place".to_owned());
        }
        add(
            category,
            ResultTarget::Live(Target::Place(id)),
            &room.name,
            format!("{} · {town}", labels.join(" · ")),
            &aliases.join(" "),
        );
    }
    for thing in feed.view.storied_objects.iter().chain(&feed.view.vessels) {
        let location = match object_target(feed, thing) {
            Some(Target::Resident(id)) => match thing.place {
                sim_core::Place::Stored(container) => {
                    format!(
                        "Stowed in {} · with {}",
                        d.containers[container].name, d.people[id].name
                    )
                }
                _ => format!("With {}", d.people[id].name),
            },
            Some(Target::Place(id)) => format!("At {}", d.rooms[id].name),
            None => "Current location unavailable".into(),
        };
        let class = &d.thing_kinds[thing.kind].class;
        let item = thing.item.map_or("", |id| d.items[id].name.as_str());
        add(
            Filter::Objects,
            ResultTarget::Object(thing.serial),
            &thing.name,
            format!("Object #{} · {location}", thing.serial),
            &format!("{class} {item}"),
        );
    }
    results.sort_by(|a, b| {
        a.rank
            .cmp(&b.rank)
            .then_with(|| {
                matches!(b.target, ResultTarget::Live(Target::Resident(_)))
                    .cmp(&matches!(a.target, ResultTarget::Live(Target::Resident(_))))
            })
            .then_with(|| a.name.cmp(&b.name))
    });

    results
}

pub(crate) fn first_match(feed: &Feed, query: &str) -> Option<Target> {
    if query.trim().is_empty() {
        return None;
    }
    match matches(feed, query, None).first()?.target {
        ResultTarget::Live(target) => Some(target),
        ResultTarget::Object(_) | ResultTarget::Waterfall(_) => None,
    }
}

/// The first `limit` live results for `query` as (target, name, detail), the
/// same rows and order the Find window lists. Stored objects are left out
/// because they have no live target of their own.
pub(crate) fn search(feed: &Feed, query: &str, limit: usize) -> Vec<(Target, String, String)> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    matches(feed, query, None)
        .into_iter()
        .filter_map(|row| match row.target {
            ResultTarget::Live(target) => Some((target, row.name.to_string(), row.detail)),
            ResultTarget::Object(_) | ResultTarget::Waterfall(_) => None,
        })
        .take(limit)
        .collect()
}

pub(crate) fn open(v: &mut View) {
    v.finder.open = true;
    v.finder.focus = true;
}

pub(crate) fn button(ui: &mut Ui, v: &mut View) {
    if ui
        .button("Find")
        .on_hover_text("Find people, places, activities, services and objects (Ctrl/⌘+F)")
        .clicked()
    {
        open(v);
    }
}

pub(crate) fn show(
    ctx: &Context,
    v: &mut View,
    feed: &Feed,
    watch: &mut Watch,
    falls: Option<&falls::Sites>,
) {
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
        open(v);
    }
    let state = &mut v.finder;
    if !state.open {
        return;
    }
    let mut open = true;
    let mut chosen = None;
    let mut history = false;
    let esc = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    if !esc {
        egui::Window::new("Find on the island")
            .open(&mut open)
            .collapsible(false)
            .default_width(410.)
            .show(ctx, |ui| {
                let key = |ui: &Ui, key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
                let (down, up, enter) = (
                    key(ui, Key::ArrowDown),
                    key(ui, Key::ArrowUp),
                    key(ui, Key::Enter),
                );
                let next = key(ui, Key::PageDown);
                let previous = key(ui, Key::PageUp);
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut state.query)
                        .hint_text("e.g. waterfall, fishing, or open shop")
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut state.focus) {
                    edit.request_focus();
                }
                let mut results = matches(feed, &state.query, falls);
                let mut reset = edit.changed();
                ui.horizontal_wrapped(|ui| {
                    for (filter, label) in Filter::TABS {
                        let count = results.iter().filter(|row| filter.includes(row)).count();
                        if ui
                            .selectable_value(&mut state.filter, filter, format!("{label} {count}"))
                            .changed()
                        {
                            reset = true;
                            edit.request_focus();
                        }
                    }
                });
                results.retain(|row| state.filter.includes(row));
                let mut index = if reset { 0 } else { state.selection(&results) };
                let last = results.len().saturating_sub(1);
                if down {
                    index = (index + 1).min(last);
                }
                if up {
                    index = index.saturating_sub(1);
                }
                if !state.query.trim().is_empty() {
                    history = ui.button("Search past events").clicked();
                }
                if results.is_empty() {
                    state.selected = None;
                    ui.weak(if state.filter == Filter::All {
                        "No live matches."
                    } else {
                        "No matches in this category. Try All."
                    });
                    return;
                }
                if results.len() > PAGE_SIZE {
                    ui.horizontal(|ui| {
                        let start = index / PAGE_SIZE * PAGE_SIZE;
                        if ui
                            .add_enabled(start > 0, egui::Button::new("Previous"))
                            .on_hover_text("Page Up")
                            .clicked()
                            || (previous && start > 0)
                        {
                            index = start - PAGE_SIZE;
                            reset = true;
                        }
                        ui.label(format!(
                            "{}–{} of {}",
                            start + 1,
                            (start + PAGE_SIZE).min(results.len()),
                            results.len()
                        ));
                        if ui
                            .add_enabled(start + PAGE_SIZE <= last, egui::Button::new("Next"))
                            .on_hover_text("Page Down")
                            .clicked()
                            || (next && start + PAGE_SIZE <= last)
                        {
                            index = start + PAGE_SIZE;
                            reset = true;
                        }
                    });
                }
                let start = index / PAGE_SIZE * PAGE_SIZE;
                egui::ScrollArea::vertical()
                    .max_height(255.)
                    .show(ui, |ui| {
                        for (i, row) in results.iter().enumerate().skip(start).take(PAGE_SIZE) {
                            let response = ui.selectable_label(
                                i == index,
                                format!("{}\n{}", row.name, row.detail),
                            );
                            if response.clicked() {
                                index = i;
                            }
                            if response.double_clicked() {
                                chosen = Some((row.target, Action::Inspect));
                            }
                            if i == index && (down || up || reset) {
                                response.scroll_to_me(Some(egui::Align::Center));
                            }
                        }
                    });
                state.selected = Some(results[index].target);
                let target = results[index].target;
                ui.horizontal_wrapped(|ui| {
                    let inspect = match target {
                        ResultTarget::Live(_) => Some("Inspect"),
                        ResultTarget::Object(_) => Some("Object history"),
                        ResultTarget::Waterfall(_) => None,
                    };
                    if let Some(inspect) = inspect
                        && (ui
                            .button(inspect)
                            .on_hover_text("Open details without moving the camera · Enter")
                            .clicked()
                            || enter)
                    {
                        chosen = Some((target, Action::Inspect));
                    }
                    let can_locate = match target {
                        ResultTarget::Live(_) | ResultTarget::Waterfall(_) => true,
                        ResultTarget::Object(serial) => feed
                            .view
                            .story_object(serial)
                            .and_then(|thing| object_target(feed, thing))
                            .is_some(),
                    };
                    if ui
                        .add_enabled(can_locate, egui::Button::new("Locate"))
                        .clicked()
                        || (inspect.is_none() && enter)
                    {
                        chosen = Some((target, Action::Locate));
                    }
                    if matches!(target, ResultTarget::Live(Target::Resident(_)))
                        && ui.button("Follow").clicked()
                    {
                        chosen = Some((target, Action::Follow));
                    }
                });
            });
    }
    if esc || !open {
        state.open = false;
    }
    use crate::navigation::{Destination, Source};
    let destination = if history {
        Some(Destination::ChronicleSearch(state.query.trim().to_owned()))
    } else {
        chosen.and_then(|(target, action)| match target {
            ResultTarget::Live(target) => Some(destination(target, action)),
            ResultTarget::Waterfall(site) => Some(Destination::Waterfall(site)),
            ResultTarget::Object(serial) if matches!(action, Action::Locate) => feed
                .view
                .story_object(serial)
                .and_then(|thing| object_target(feed, thing))
                .map(|target| destination(target, action)),
            ResultTarget::Object(serial) => Some(Destination::Chronicle(
                crate::chronicle::Page::Object(serial),
            )),
        })
    };
    if let Some(destination) = destination {
        crate::navigation::go(v, feed, watch, destination, Source::Find);
    }
}

pub(crate) fn destination(target: Target, action: Action) -> crate::navigation::Destination {
    use crate::navigation::Destination;
    match (target, action) {
        (target, Action::Inspect) => Destination::Inspect(target),
        (Target::Resident(id), Action::Follow) => Destination::Follow(id, None),
        (Target::Resident(id), Action::Locate) => Destination::LocateResident(id),
        (Target::Place(id), _) => Destination::Room(id, 52.),
    }
}

pub(crate) fn apply(v: &mut View, feed: &Feed, watch: &mut Watch, target: Target, action: Action) {
    crate::navigation::go(
        v,
        feed,
        watch,
        destination(target, action),
        crate::navigation::Source::Scene,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browse_and_search_the_whole_island() {
        let feed = Feed::at(1, 0);
        let mut rows = matches(&feed, "", None);
        assert!(rows.len() > 64);
        assert_eq!(
            rows.iter()
                .filter(|row| Filter::People.includes(row))
                .count(),
            feed.data.active_residents().count()
        );
        assert_eq!(
            rows.iter()
                .filter(|row| Filter::Places.includes(row))
                .count(),
            feed.data.rooms.len()
        );
        assert_eq!(
            rows.iter()
                .filter(|row| Filter::Objects.includes(row))
                .count(),
            feed.view.storied_objects.len() + feed.view.vessels.len()
        );
        let finder = Finder {
            selected: Some(rows[64].target),
            ..Default::default()
        };
        assert_eq!(finder.selection(&rows), 64);
        rows.remove(0);
        assert_eq!(finder.selection(&rows), 63);
        rows.remove(63);
        assert_eq!(finder.selection(&rows), 0);
        let meals = matches(&feed, "meal counter", None);
        for counter in &feed.data.objects {
            let target = ResultTarget::Live(Target::Place(counter.room));
            let row = meals
                .iter()
                .find(|row| row.target == target)
                .expect("missing meal counter");
            assert!(Filter::Services.includes(row));
            assert!(!row.detail.contains("Ferry"), "{}", row.name);
        }
        assert!(!feed.view.ferry_availability.is_empty());
        for &(room, _) in &feed.view.ferry_availability {
            assert!(rows.iter().any(
                |row| matches!(row.target, ResultTarget::Live(Target::Place(id)) if id == room)
                    && row.detail.contains("Ferry")
            ));
        }
        assert!(matches!(
            first_match(&feed, "paz mo"),
            Some(Target::Resident(_))
        ));
        assert!(matches!(
            first_match(&feed, "co-op shop"),
            Some(Target::Place(_))
        ));
        assert!(first_match(&feed, " ").is_none());
    }

    #[test]
    fn keyboard_pages_past_the_old_cutoff_and_inspects_the_highlight() {
        let feed = Feed::from_sim(1, sim_core::Sim::new(1, sim_core::ISLAND), 0);
        let ctx = Context::default();
        let mut view = View::default();
        let mut watch = Watch::default();
        open(&mut view);
        view.finder.filter = Filter::Places;
        let places: Vec<_> = matches(&feed, "", None)
            .into_iter()
            .filter(|row| Filter::Places.includes(row))
            .collect();
        let mut frame = |view: &mut View, key: Option<Key>| {
            let mut input = egui::RawInput::default();
            if let Some(key) = key {
                input.events.push(egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                });
            }
            let _ = ctx.run(input, |ctx| show(ctx, view, &feed, &mut watch, None));
        };
        frame(&mut view, None);
        for (key, index) in [
            (Key::PageDown, 32),
            (Key::PageDown, 64),
            (Key::ArrowUp, 63),
            (Key::ArrowDown, 64),
            (Key::PageUp, 32),
        ] {
            frame(&mut view, Some(key));
            assert_eq!(view.finder.selected, Some(places[index].target));
        }
        frame(&mut view, Some(Key::Enter));
        assert!(!view.finder.open);
        assert_eq!(view.peek.map(ResultTarget::Live), Some(places[32].target));
    }
}
