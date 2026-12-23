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
    row: usize,
}

#[derive(Clone, Copy)]
pub(crate) enum Action {
    Inspect,
    Locate,
    Follow,
}

fn rank(name: &str, detail: &str, words: &[&str]) -> Option<u8> {
    let name = name.to_lowercase();
    let detail = detail.to_lowercase();
    words
        .iter()
        .all(|word| name.contains(word) || detail.contains(word))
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

#[derive(Clone, Copy)]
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

const MAX_RESULTS: usize = 64;

struct Match<'a> {
    target: ResultTarget,
    name: Cow<'a, str>,
    detail: String,
    rank: u8,
}

fn matches<'a>(feed: &'a Feed, query: &str, falls: Option<&falls::Sites>) -> Vec<Match<'a>> {
    let folded = query.to_lowercase();
    let words: Vec<_> = folded.split_whitespace().collect();
    let mut results: Vec<_> = falls
        .into_iter()
        .flat_map(falls::Sites::landmarks)
        .filter_map(|(name, site)| {
            let rank = rank(&name, "Landmark", &words)?;
            Some(Match {
                target: ResultTarget::Waterfall(*site),
                name: Cow::Owned(name),
                detail: "Landmark".into(),
                rank,
            })
        })
        .collect();
    if words.is_empty() {
        return results;
    }
    let d = &feed.data;
    let mut add = |target, name: &'a str, detail: String, aliases: &str| {
        if let Some(rank) = rank(name, &format!("{detail} {aliases}"), &words) {
            results.push(Match {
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
        let (label, aliases) = match shop {
            Some((_, true)) => ("Available here · Shop open", "store shopping"),
            Some((_, false)) => ("Shop closed", "store shopping"),
            None => ("Place", ""),
        };
        add(
            ResultTarget::Live(Target::Place(id)),
            &room.name,
            format!("{label} · {town}"),
            aliases,
        );
    }
    for room in fishing_grounds {
        add(
            ResultTarget::Live(Target::Place(room)),
            &d.rooms[room].name,
            "Usual location · Fishing grounds".into(),
            "fish angling",
        );
    }
    use sim_core::Availability;
    for &(id, availability) in &feed.view.service_availability {
        let (service, aliases) = if d.rooms[id].key == "bay-bakery" {
            ("Meal counter", "bakery food lunch café cafe")
        } else {
            ("Ferry", "boat crossing transport")
        };
        let status = match availability {
            Availability::Available => "Available here".into(),
            Availability::Queueable { retry } => {
                format!(
                    "Full · next boarding chance at {}",
                    crate::chronicle::clock(retry)
                )
            }
            Availability::Unavailable(reason) => reason.describe(d),
            Availability::Unknown => "Availability unknown".into(),
        };
        add(
            ResultTarget::Live(Target::Place(id)),
            &d.rooms[id].name,
            format!(
                "{status} · {service} · {}",
                d.settlements[d.district(id)].name
            ),
            aliases,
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
    results.truncate(MAX_RESULTS);
    results
}

pub(crate) fn first_match(feed: &Feed, query: &str) -> Option<Target> {
    match matches(feed, query, None).first()?.target {
        ResultTarget::Live(target) => Some(target),
        ResultTarget::Object(_) | ResultTarget::Waterfall(_) => None,
    }
}

/// The first `limit` live results for `query` as (target, name, detail), the
/// same rows and order the Find window lists. Stored objects are left out
/// because they have no live target of their own.
pub(crate) fn search(feed: &Feed, query: &str, limit: usize) -> Vec<(Target, String, String)> {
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
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut state.query)
                        .hint_text("e.g. waterfall, fishing, or open shop")
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut state.focus) {
                    edit.request_focus();
                }
                if edit.changed() {
                    state.row = 0;
                }
                let results = matches(feed, &state.query, falls);
                state.row = state.row.min(results.len().saturating_sub(1));
                if down {
                    state.row = (state.row + 1).min(results.len().saturating_sub(1));
                }
                if up {
                    state.row = state.row.saturating_sub(1);
                }
                if !state.query.trim().is_empty() {
                    history = ui.button("Search past events").clicked();
                }
                if results.is_empty() {
                    ui.weak(if state.query.trim().is_empty() {
                        "Search names, activities, services or objects."
                    } else {
                        "No live matches."
                    });
                    return;
                }
                egui::ScrollArea::vertical()
                    .max_height(255.)
                    .show(ui, |ui| {
                        for (i, row) in results.iter().enumerate() {
                            let response = ui.selectable_label(
                                i == state.row,
                                format!("{}\n{}", row.name, row.detail),
                            );
                            if response.clicked() {
                                state.row = i;
                            }
                            if response.double_clicked() {
                                chosen = Some((row.target, Action::Inspect));
                            }
                            if i == state.row && (down || up || edit.changed()) {
                                response.scroll_to_me(Some(egui::Align::Center));
                            }
                        }
                    });
                let target = results[state.row].target;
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
    fn finder_distinguishes_open_shops_and_fishing_locations() {
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 480);
        let market = feed
            .data
            .rooms
            .iter()
            .position(|room| room.key == "bay-market")
            .unwrap();
        let shops = matches(&feed, "open shop", None);
        assert!(shops.iter().any(|row| {
            matches!(row.target, ResultTarget::Live(Target::Place(id)) if id == market)
                && row.detail.starts_with("Available here")
        }));
        for row in shops {
            let ResultTarget::Live(Target::Place(id)) = row.target else {
                panic!("open shop matched a row without a shop status");
            };
            assert!(feed.view.specialty_shops.contains(&(id, true)));
        }
        assert!(matches(&feed, "angling", None).iter().any(|row| {
            matches!(row.target, ResultTarget::Live(Target::Place(_)))
                && row.detail.starts_with("Usual location")
        }));
    }

    #[test]
    fn finder_ranks_partial_names_before_context_and_handles_punctuation() {
        assert_eq!(
            rank("Paz Moss", "Lantern Bay · Working", &["pa", "mo"]),
            Some(1)
        );
        assert_eq!(
            rank("Co-op shop", "Kettle Reach · Place", &["co-op"]),
            Some(1)
        );
        assert_eq!(rank("Market", "Lantern Bay · Place", &["market"]), Some(0));
        assert_eq!(rank("Paz Moss", "Lantern Bay · Working", &["bay"]), Some(2));
        assert_eq!(
            rank("Paz Moss", "Lantern Bay · Working", &["mo", "sleeping"]),
            None
        );
    }
}
