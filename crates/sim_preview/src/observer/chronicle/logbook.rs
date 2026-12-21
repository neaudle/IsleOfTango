use super::{Go, Page, Query, book, dates};
use crate::bridge::Feed;
use crate::chronicle::logbook::{Category, Entry, Story};
use bevy_egui::egui;

#[derive(Default)]
pub(super) struct Browser {
    category: Option<Category>,
    query: Query,
}

impl Browser {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, feed: &Feed) -> Option<Go> {
        let mut go = None;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.category, None, "Highlights");
            for category in Category::ALL {
                ui.selectable_value(&mut self.category, Some(category), category.title());
            }
            if ui.link("Rare events").clicked() {
                go = Some(Go::Page(Page::Incidents));
            }
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.query.text)
                .hint_text("Find a boat, resident, place or goods"),
        );
        dates(ui, &mut self.query, feed.view.minute / book::DAY);
        ui.separator();

        let needle = self.query.text.trim().to_lowercase();
        let log = feed.view.logbook();
        let mut groups = std::collections::HashMap::<Story, Vec<&Entry>>::new();
        let mut singles = Vec::new();
        for category in Category::ALL {
            for row in log.entries(category) {
                if let Some(story) = row.story {
                    groups.entry(story).or_default().push(row);
                } else if self.category == Some(category) {
                    singles.push(row);
                }
            }
        }

        let categories = Category::ALL.into_iter().filter(|category| {
            self.category.map_or(
                !matches!(category, Category::Goods | Category::Errands),
                |selected| selected == *category,
            )
        });
        let matching = |row: &Entry| self.query.in_time(row.time) && matches(row, feed, &needle);
        let stories: std::collections::HashSet<_> = categories
            .flat_map(|category| log.entries(category))
            .filter(|row| matching(row))
            .filter_map(|row| row.story)
            .collect();
        let mut episodes: Vec<_> = groups
            .into_iter()
            .filter(|(story, rows)| {
                stories.contains(story)
                    && (self.category.is_some()
                        || !matches!(story, Story::Voyage(_))
                        || rows.iter().any(|row| row.setback))
            })
            .map(|(story, mut rows)| {
                rows.sort_unstable_by_key(|row| row.event);
                (Some(story), rows)
            })
            .chain(
                singles
                    .into_iter()
                    .filter(|row| matching(row))
                    .map(|row| (None, vec![row])),
            )
            .collect();
        episodes.sort_unstable_by_key(|(_, rows)| std::cmp::Reverse(rows.last().unwrap().event));
        if episodes.is_empty() {
            ui.label("No recorded episodes match these filters.");
        }
        for (story, rows) in episodes.iter().take(book::search::SHOWN) {
            if let Some(story) = story {
                episode(ui, feed, *story, rows, &mut go);
            } else {
                entry(ui, feed, rows[0], true, &mut go);
            }
        }
        if episodes.len() > book::search::SHOWN {
            ui.weak("Showing the latest matches. Choose an earlier date to read further back.");
        }
        go
    }
}

fn episode(ui: &mut egui::Ui, feed: &Feed, story: Story, rows: &[&Entry], go: &mut Option<Go>) {
    let first = rows[0];
    let last = rows[rows.len() - 1];
    ui.weak(if first.time == last.time {
        format!("Recorded {}", book::clock(first.time))
    } else {
        format!(
            "Recorded {} to {}",
            book::clock(first.time),
            book::clock(last.time)
        )
    });
    ui.label(&first.text);
    let turning = rows[1..]
        .iter()
        .find(|row| row.setback || !row.closes_story(story));
    if let Some(turning) = turning.filter(|row| row.event != last.event) {
        ui.label(&turning.text);
    }
    if first.event != last.event {
        ui.label(&last.text);
    }
    if !rows.iter().any(|row| row.closes_story(story)) {
        ui.weak("No ending is recorded in the kept history.");
    }
    ui.horizontal_wrapped(|ui| {
        if ui.link("Read episode").clicked() {
            *go = Some(Go::Page(Page::LogbookStory(story)));
        }
        for &room in &first.rooms {
            if ui
                .link(format!("{} now", feed.data.rooms[room].name))
                .clicked()
            {
                *go = Some(Go::Place(room));
            }
        }
    });
    ui.separator();
}

fn matches(row: &Entry, feed: &Feed, needle: &str) -> bool {
    needle.is_empty()
        || row.text.to_lowercase().contains(needle)
        || [Some(row.actor), row.peer]
            .into_iter()
            .flatten()
            .any(|who| feed.data.people[who].name.to_lowercase().contains(needle))
        || row
            .rooms
            .iter()
            .any(|&room| feed.data.rooms[room].name.to_lowercase().contains(needle))
        || row.boat.or(row.object).is_some_and(|serial| {
            feed.view
                .story_object(serial)
                .is_some_and(|thing| thing.name.to_lowercase().contains(needle))
        })
}

pub(super) fn related(ui: &mut egui::Ui, feed: &Feed, story: Story) -> Option<Go> {
    let mut go = None;
    let mut stages: Vec<_> = Category::ALL
        .into_iter()
        .flat_map(|category| feed.view.logbook().entries(category))
        .filter(|row| row.story == Some(story) || row.linked_story == Some(story))
        .collect();
    stages.sort_unstable_by_key(|row| row.event);
    if stages.is_empty() {
        ui.label("These stages have passed out of the kept logbook.");
    } else if !stages.iter().any(|row| row.closes_story(story)) {
        ui.weak("No outcome is recorded in the kept logbook.");
    }
    for row in stages {
        entry(ui, feed, row, false, &mut go);
    }
    go
}

fn entry(ui: &mut egui::Ui, feed: &Feed, row: &Entry, browse: bool, go: &mut Option<Go>) {
    ui.horizontal_wrapped(|ui| {
        if ui.link(book::clock(row.time)).clicked() {
            *go = Some(Go::Page(Page::Day(row.day())));
        }
        if row.setback {
            ui.colored_label(super::TROUBLE, "Setback");
        }
    });
    ui.label(&row.text);
    ui.horizontal_wrapped(|ui| {
        if browse
            && let Some(story) = row.story
            && ui.link("Related stages").clicked()
        {
            *go = Some(Go::Page(Page::LogbookStory(story)));
        }
        if let Some(story) = row.linked_story {
            let label = match story {
                Story::Voyage(_) => "Voyage stages",
                Story::Repair(_) => "Repair stages",
                _ => "Linked stages",
            };
            if browse && ui.link(label).clicked() {
                *go = Some(Go::Page(Page::LogbookStory(story)));
            }
        }
        for who in [Some(row.actor), row.peer.filter(|&who| who != row.actor)]
            .into_iter()
            .flatten()
        {
            let name = &feed.data.people[who].name;
            if ui
                .link(name)
                .on_hover_text("Open the resident's Chronicle page")
                .clicked()
            {
                *go = Some(Go::Page(Page::Person(who)));
            }
        }
        if let Some(serial) = row.boat.or(row.object) {
            let label = feed.view.story_object(serial).map_or_else(
                || format!("Object #{serial} history"),
                |thing| format!("{} history", thing.name),
            );
            if ui.link(label).clicked() {
                *go = Some(Go::Page(Page::Object(serial)));
            }
            if row.boat.is_some()
                && feed.view.story_object(serial).is_some()
                && ui.link("Find boat").clicked()
            {
                *go = Some(Go::LocateObject(serial));
            }
        }
        for &room in &row.rooms {
            let place = &feed.data.rooms[room];
            if ui
                .link(&place.name)
                .on_hover_text("Open the room inspector")
                .clicked()
            {
                *go = Some(Go::Place(room));
            }
            if place.ferry.is_some() && ui.link("Ferry").clicked() {
                *go = Some(Go::Ferry(room));
            }
        }
        if ui.link("Event record").clicked() {
            *go = Some(Go::Page(Page::Event(row.event)));
        }
    });
    ui.separator();
}
