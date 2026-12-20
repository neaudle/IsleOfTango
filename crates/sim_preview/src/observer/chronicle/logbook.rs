use super::{Go, Page, Query, book, dates};
use crate::bridge::Feed;
use crate::chronicle::logbook::{Category, Entry, Story};
use bevy_egui::egui;

#[derive(Default)]
pub(super) struct Browser {
    category: Category,
    query: Query,
}

impl Browser {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, feed: &Feed) -> Option<Go> {
        let mut go = None;
        ui.horizontal_wrapped(|ui| {
            for category in Category::ALL {
                ui.selectable_value(&mut self.category, category, category.title());
            }
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.query.text)
                .hint_text("Find a boat, resident, place or goods"),
        );
        dates(ui, &mut self.query, feed.view.minute / book::DAY);
        ui.separator();

        let needle = self.query.text.trim().to_lowercase();
        let mut entries = feed
            .view
            .logbook()
            .entries(self.category)
            .rev()
            .filter(|e| self.query.in_time(e.time) && matches(e, feed, &needle))
            .peekable();
        if entries.peek().is_none() {
            ui.label(if self.query.is_blank() {
                "No entries in this part of the kept logbook yet."
            } else {
                "No entries match these words and dates. Try another phrase or date range."
            });
        }
        for row in entries.by_ref().take(book::search::SHOWN) {
            entry(ui, feed, row, true, &mut go);
        }
        if entries.next().is_some() {
            ui.weak("Showing the latest matches. Choose an earlier date to read further back.");
        }
        go
    }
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
