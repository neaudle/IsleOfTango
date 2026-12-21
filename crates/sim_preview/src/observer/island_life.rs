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

pub(super) fn window(ctx: &egui::Context, feed: &Feed, v: &mut View, watch: &mut Watch) {
    if !watch.island_life.open {
        return;
    }
    let overview = &mut watch.island_life;
    let d = &feed.data;
    let mut open = true;
    let mut go = None;
    let mut watch_now = None;
    let height = (ctx.content_rect().height() * 0.55).clamp(145., 460.);
    egui::Window::new("Island life")
        .open(&mut open)
        .default_pos([16., 112.])
        .default_width(440.)
        .show(ctx, |ui| {
            ui.collapsing("What can I watch now?", |ui| {
                watch_now = super::watch_now::links(ui, feed);
            });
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
                .max_height(height)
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
        });
    watch.island_life.open = open;
    if let Some(target) = watch_now {
        use crate::navigation::{self, Source};
        navigation::go(
            v,
            feed,
            watch,
            finder::destination(target, Action::Locate),
            Source::WatchActivity,
        );
    } else if let Some(destination) = go {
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

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{Sim, Upkeep, VILLAGE};

    #[test]
    fn road_repairs_summarize_without_hiding_the_worst_wear() {
        let minor = Fact {
            road_wear: Some(40),
            event: Some(1),
            ..Fact::default()
        };
        let major = Fact {
            road_wear: Some(72),
            event: Some(2),
            ..Fact::default()
        };
        assert_eq!(road_summary(&[]), None);
        assert_eq!(road_summary(&[&minor]), None);
        assert_eq!(
            road_summary(&[&minor, &major]).as_deref(),
            Some("2 road sections need repair · up to 72% wear"),
        );
    }

    #[test]
    fn island_life_overview() {
        let (mut state, agents) = Sim::initial_state(42, VILLAGE);
        let (counter, service) = state
            .data
            .objects
            .iter()
            .enumerate()
            .find(|(_, service)| service.supply > 0)
            .unwrap();
        let counter_room = service.room;
        state.stock[counter] = 0;

        let who = state
            .data
            .active_residents()
            .find(|person| person.machine.is_none())
            .unwrap();
        let (resident, home) = (who.id, who.home);
        state.upkeep.insert(
            home,
            Upkeep {
                dishes: 7,
                dirt: 20,
                ..Default::default()
            },
        );

        let repair = state
            .data
            .streets()
            .iter()
            .position(|edge| edge.road)
            .unwrap();
        state
            .surfaces
            .resize(state.data.streets().len(), sim_core::Surface::default());
        state.surfaces[repair].wear = 60;
        state.surfaces[repair].worn = 1;
        let sim = Sim::restore(state, agents).unwrap();
        let d = &sim.state().data;
        let frame = crate::bridge::Frame::read(&sim, resident);
        let life = &frame.island_life;

        let local = groups(
            d,
            life.facts(Section::Supplies),
            Some(Target::Place(counter_room)),
        );
        assert!(
            local[&Some(d.district(counter_room))]
                .iter()
                .any(|f| f.text.contains("run out of prepared portions"))
        );
        assert!(life.facts(Section::Harvests).iter().any(|f| {
            f.text.contains("available to gather")
                && f.text.contains("No seasonal stock reading yet")
        }));
        assert!(
            life.facts(Section::Work)
                .iter()
                .any(|f| f.road_wear == Some(60) && f.text.contains("60% wear"))
        );
        let home_facts = groups(
            d,
            life.facts(Section::Households),
            Some(Target::Resident(resident)),
        );
        let home_fact = home_facts[&Some(d.district(home))]
            .iter()
            .find(|fact| fact.text.contains("7 dishes to wash"))
            .unwrap();
        assert_eq!(home_fact.room, Some(home));
        assert!(
            life.facts(Section::Weather)
                .iter()
                .any(|f| f.text.contains("Next 12 hours"))
        );
        assert!(
            groups(
                d,
                life.facts(Section::Households),
                Some(Target::Resident(usize::MAX))
            )
            .is_empty()
        );

        let missing = Fact {
            room: Some(usize::MAX),
            people: vec![usize::MAX],
            ..Fact::default()
        };
        assert!(links(&missing, d, None).is_empty());
        let account = Fact {
            room: Some(home),
            people: vec![resident],
            event: Some(41),
            ..Fact::default()
        };
        let expected = [
            Destination::Locate(Target::Place(home)),
            Destination::Locate(Target::Resident(resident)),
            Destination::Account(41),
        ];
        assert_eq!(
            links(&account, d, None)
                .into_iter()
                .map(|(target, _)| target)
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(links(&account, d, Some(Target::Place(home))).len(), 2);

        let feed = Feed::from_sim(42, sim, 0);
        let mut view = View::default();
        let mut watch = Watch::default();
        watch.island_life.open(Section::Households);
        visit(&mut watch, &mut view, &feed, expected[0]);
        assert_eq!(view.room, Some(home));
        // The jump closes the overview and records one return stop; Back must
        // reopen it on the same section (this replaced the old `returning` flag).
        assert!(!watch.island_life.open);
        assert_eq!(view.navigation.len(), 1);
        assert!(crate::navigation::back(&mut view, &feed, &mut watch));
        assert_eq!(view.room, None);
        assert!(watch.island_life.open);
        assert_eq!(watch.island_life.section, Section::Households);
        assert!(view.navigation.is_empty());
        visit(&mut watch, &mut view, &feed, expected[1]);
        assert_eq!(view.selected, resident);
        visit(&mut watch, &mut view, &feed, expected[2]);
        assert_eq!(watch.chronicle.page(), Page::Event(41));
        assert_eq!(watch.island_life.section, Section::Households);
        assert_eq!(feed.view.speed, 0);

        view.quiet_ui = true;
        view.follow = true;
        watch.auto = true;
        watch.island_life.open(Section::Work);
        crate::navigation::go(
            &mut view,
            &feed,
            &mut watch,
            finder::destination(Target::Resident(resident), Action::Locate),
            crate::navigation::Source::WatchActivity,
        );
        assert_eq!(view.aim, crate::location(&feed, resident));
        assert!(view.quiet_ui);
        assert!(!view.inspect && !view.follow && !watch.auto && !watch.island_life.open);
        assert!(crate::navigation::back(&mut view, &feed, &mut watch));
        assert!(watch.island_life.open);
        assert_eq!(watch.island_life.section, Section::Work);

        let mut watched = Sim::new(42, VILLAGE);
        let mut control = Sim::new(42, VILLAGE);
        for time in [600, 1440, 2400, 3500] {
            watched.advance(time);
            let frame = crate::bridge::Frame::read(&watched, resident);
            for section in Section::ALL {
                let _ = groups(
                    &watched.state().data,
                    frame.island_life.facts(section),
                    None,
                );
            }
        }
        let live = crate::bridge::Frame::read(&watched, resident);
        let abundance = watched.state().ecology.stock_abundance(2, 3500 / 1440);
        assert!(
            live.island_life
                .facts(Section::Harvests)
                .iter()
                .any(|fact| fact.text.contains("fish shoals")
                    && fact.text.contains(&format!("{abundance}%")))
        );
        control.advance(3500);
        assert_eq!(
            serde_json::to_vec(&watched.save_view()).unwrap(),
            serde_json::to_vec(&control.save_view()).unwrap()
        );
    }
}
