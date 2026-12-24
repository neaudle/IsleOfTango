use super::Watch;
use crate::{
    View,
    bridge::{
        Feed,
        island_life::{Fact, Section},
    },
    chronicle::Page,
    finder::{self, Action, Target},
};
use bevy_egui::egui;
use sim_core::{Content, Id};
use std::collections::BTreeMap;

pub(crate) use crate::bridge::island_life::Section as IslandSection;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Overview {
    pub(crate) open: bool,
    section: Section,
    subject: Option<Target>,
    district: Option<Id>,
}

impl Watch {
    pub(crate) fn island_life_button(&mut self, ui: &mut egui::Ui) {
        ui.toggle_value(&mut self.island_life.open, "Island life")
            .on_hover_text("Supplies, harvests, work, households and weather");
    }
}

impl Overview {
    pub(crate) fn open(&mut self, section: Section) {
        self.open = true;
        self.section = section;
        self.subject = None;
        self.district = None;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Destination {
    Locate(Target),
    Account(u64),
}

fn links<'a>(fact: &Fact, d: &'a Content, here: Option<Target>) -> Vec<(Destination, &'a str)> {
    let rooms = [
        fact.room,
        fact.other_room.filter(|room| Some(*room) != fact.room),
    ]
    .into_iter()
    .flatten()
    .filter_map(|room| {
        Some((
            Destination::Locate(Target::Place(room)),
            d.rooms.get(room)?.name.as_str(),
        ))
    });
    let people = fact.people.iter().filter_map(|&who| {
        Some((
            Destination::Locate(Target::Resident(who)),
            d.people.get(who)?.name.as_str(),
        ))
    });
    rooms
        .chain(people)
        .filter(|(target, _)| here.is_none_or(|here| *target != Destination::Locate(here)))
        .chain(
            fact.event
                .map(|id| (Destination::Account(id), "Recorded account")),
        )
        .collect()
}

fn draw_fact(
    ui: &mut egui::Ui,
    fact: &Fact,
    d: &Content,
    here: Option<Target>,
) -> Option<Destination> {
    ui.label(&fact.text);
    let mut go = None;
    ui.horizontal_wrapped(|ui| {
        for (destination, name) in links(fact, d, here) {
            if ui.link(name).clicked() {
                go = Some(destination);
            }
        }
    });
    go
}

fn groups<'a>(
    d: &Content,
    facts: &'a [Fact],
    subject: Option<Target>,
) -> BTreeMap<Option<Id>, Vec<&'a Fact>> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for fact in facts.iter().filter(|fact| match subject {
        Some(Target::Place(id)) => fact.concerns(Some(id), None),
        Some(Target::Resident(id)) => fact.concerns(None, Some(id)),
        None => true,
    }) {
        let town = fact
            .room
            .filter(|&room| room < d.rooms.len())
            .map(|room| d.district(room));
        groups.entry(town).or_default().push(fact);
    }
    groups
}

fn road_summary(facts: &[&Fact]) -> Option<String> {
    if facts.len() < 2 {
        return None;
    }
    let max_wear = facts.iter().filter_map(|fact| fact.road_wear).max()?;
    Some(format!(
        "{} road sections need repair · up to {max_wear}% wear",
        facts.len()
    ))
}

fn visit(watch: &mut Watch, v: &mut View, feed: &Feed, destination: Destination) {
    use crate::navigation::{self, Source};
    let destination = match destination {
        Destination::Locate(target) => finder::destination(target, Action::Locate),
        Destination::Account(event) => navigation::Destination::Chronicle(Page::Event(event)),
    };
    navigation::go(v, feed, watch, destination, Source::IslandLife);
}

pub(crate) fn read(ui: &mut egui::Ui, feed: &Feed, v: &mut View, watch: &mut Watch) {
    if !watch.island_life.open {
        return;
    }
    let overview = &mut watch.island_life;
    let d = &feed.data;
    let mut go = None;
    ui.horizontal_wrapped(|ui| {
        for section in Section::ALL {
            ui.selectable_value(&mut overview.section, section, section.label());
        }
    });
    if let Some(subject) = overview.subject {
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("All island").clicked() {
                overview.subject = None;
            }
            let name = match subject {
                Target::Place(id) => d.rooms.get(id).map(|r| r.name.as_str()),
                Target::Resident(id) => d.people.get(id).map(|p| p.name.as_str()),
            };
            if let Some(name) = name {
                ui.strong(name);
            }
        });
    }
    ui.separator();
    let facts = feed.view.island_life.facts(overview.section);
    let mut groups = groups(d, facts, overview.subject);
    if overview.subject.is_none() && overview.section != Section::Weather {
        let selected = overview.district.and_then(|id| d.town_sites().get(id));
        egui::ComboBox::from_id_salt("island life settlement")
            .selected_text(selected.map_or("All settlements", |site| site.name.as_str()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut overview.district, None, "All settlements");
                for (id, site) in d.town_sites().iter().enumerate() {
                    ui.selectable_value(&mut overview.district, Some(id), &site.name);
                }
            });
        if let Some(district) = overview.district {
            groups.retain(|town, _| *town == Some(district));
        }
    }
    egui::ScrollArea::vertical()
        .id_salt((
            overview.section.label(),
            overview.subject,
            overview.district,
        ))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if groups.is_empty() {
                ui.weak(if overview.subject.is_some() {
                    "Nothing in this section for the current selection."
                } else {
                    overview.section.empty()
                });
            }
            for (town, facts) in groups {
                if let Some(site) = town.and_then(|id| d.town_sites().get(id)) {
                    ui.heading(&site.name);
                }
                let (roads, other): (Vec<_>, Vec<_>) =
                    facts.into_iter().partition(|fact| fact.road_wear.is_some());
                for fact in other {
                    go = draw_fact(ui, fact, d, overview.subject).or(go);
                    ui.add_space(5.);
                }
                if let Some(summary) = road_summary(&roads) {
                    egui::CollapsingHeader::new(summary)
                        .id_salt(("island life road repairs", town))
                        .show(ui, |ui| {
                            for fact in roads {
                                go = draw_fact(ui, fact, d, overview.subject).or(go);
                                ui.add_space(5.);
                            }
                        });
                } else if let Some(fact) = roads.first() {
                    go = draw_fact(ui, fact, d, overview.subject).or(go);
                    ui.add_space(5.);
                }
            }
        });

    if let Some(destination) = go {
        visit(watch, v, feed, destination);
    }
}

/// Surface only facts that concern the place or resident already being read.
pub(crate) fn inspector(
    ui: &mut egui::Ui,
    watch: &mut Watch,
    feed: &Feed,
    v: &mut View,
    subject: Target,
) {
    let mut go = None;
    // Weather belongs to the overview, with the posted account in Chronicle.
    let sections = [
        Section::Supplies,
        Section::Harvests,
        Section::Work,
        Section::Households,
    ];
    let local = sections
        .into_iter()
        .filter_map(|section| {
            let facts: Vec<_> = feed
                .view
                .island_life
                .facts(section)
                .iter()
                .filter(|fact| match subject {
                    Target::Place(id) => fact.concerns(Some(id), None),
                    Target::Resident(id) => fact.concerns(None, Some(id)),
                })
                .collect();
            (!facts.is_empty()).then_some((section, facts))
        })
        .collect::<Vec<_>>();
    if local.is_empty() {
        return;
    }
    ui.collapsing("Island life here", |ui| {
        for (section, facts) in local {
            if ui.link(section.label()).clicked() {
                watch.island_life.open(section);
                watch.island_life.subject = Some(subject);
            }
            for fact in facts.iter().take(3) {
                go = draw_fact(ui, fact, &feed.data, Some(subject)).or(go);
            }
        }
    });
    if let Some(destination) = go {
        visit(watch, v, feed, destination);
    }
}
