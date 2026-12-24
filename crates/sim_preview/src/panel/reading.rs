use super::*;
use crate::bridge::Frame;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tab {
    Fridge,
    Find,
    Join,
    News,
    Chronicle,
    Inspector,
    Overview,
    Watchlist,
}

impl Tab {
    const ALL: [(Self, &'static str); 7] = [
        (Self::News, "News"),
        (Self::Chronicle, "Chronicle"),
        (Self::Inspector, "Looking at"),
        (Self::Overview, "Island overview"),
        (Self::Watchlist, "Pinned"),
        (Self::Join, "Join in"),
        (Self::Find, "Find on the island"),
    ];

    fn flag<'a>(self, v: &'a mut View, watch: &'a mut observer::Watch) -> &'a mut bool {
        match self {
            Self::Fridge => unreachable!("cold storage tracks its room directly"),
            Self::Find => &mut v.finder.open,
            Self::Join => &mut v.join,
            Self::News => &mut watch.news,
            Self::Chronicle => &mut watch.chronicle.open,
            Self::Inspector => &mut v.inspect,
            Self::Overview => &mut v.atlas,
            Self::Watchlist => &mut watch.list_open,
        }
    }
}

struct Edition {
    frame: Arc<Frame>,
    content: Arc<sim_core::Content>,
    subject: Option<finder::Target>,
    page: Option<crate::chronicle::Page>,
}

#[derive(Default)]
pub(crate) struct Dock {
    active: Option<Tab>,
    editions: std::collections::HashMap<Tab, Edition>,
    live: bool,
}

impl Dock {
    fn requested(&self, v: &mut View, watch: &mut observer::Watch) -> Option<Tab> {
        if v.fridge.is_some() && self.active != Some(Tab::Fridge) {
            return Some(Tab::Fridge);
        }
        let requested = Tab::ALL.map(|(tab, _)| *tab.flag(v, watch));
        // Links and toolbar buttons still use the same panel flags. A new
        // destination takes the dock from the view that was already open.
        Tab::ALL
            .into_iter()
            .zip(requested)
            .rev()
            .filter(|((tab, _), open)| {
                *open
                    && (!v.quiet_ui
                        || matches!(tab, Tab::Overview | Tab::Join | Tab::Find)
                        || (*tab == Tab::Inspector && (v.peek.is_some() || v.peek_ferry.is_some())))
            })
            .map(|((tab, _), _)| tab)
            .min_by_key(|tab| Some(*tab) == self.active)
            .or_else(|| v.fridge.map(|_| Tab::Fridge))
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        v: &mut View,
        feed: &mut Feed,
        watch: &mut observer::Watch,
        arrivals: Option<&crate::landmark::Arrivals>,
        falls: Option<&crate::falls::Sites>,
        project: impl Fn(Vec3) -> Option<Pos2>,
    ) -> bool {
        finder::shortcut(ctx, v);
        let active = self.requested(v, watch);
        let entering = active != self.active;
        if entering && self.active == Some(Tab::Join) {
            join::leave(feed);
        }
        self.active = active;
        v.reading_width = 0.;
        let Some(tab) = active else { return false };
        if tab != Tab::Fridge { v.fridge = None; }
        for (item, _) in Tab::ALL {
            *item.flag(v, watch) = item == tab;
        }

        // The fishing controls live on the water while the rod is held.
        if tab == Tab::Join && feed.view.fishing.hand.is_some() {
            return false;
        }
        let available = ctx.available_rect().width();
        let width = (available * 0.42).min(480.);
        v.reading_width = width / available.max(1.);
        let mut overview_click = false;
        egui::SidePanel::right("reading dock")
            .exact_width(width)
            .resizable(false)
            .show(ctx, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                let title = Tab::ALL.iter().find(|(item, _)| *item == tab).map_or("Cold storage", |(_, title)| *title);
                let mut close = false;
                ui.horizontal(|ui| {
                    ui.heading(RichText::new(title).color(MINT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button("Close").clicked();
                    });
                });
                if close {
                    if tab == Tab::Fridge {
                        v.fridge = None;
                    } else if tab == Tab::Overview {
                        toggle_overview(v, feed, watch);
                    } else {
                        *tab.flag(v, watch) = false;
                        if tab == Tab::Inspector && v.peek.is_some() && v.follow {
                            let _ = feed.input.try_send(Cmd::Select(v.selected));
                        }
                    }
                    return;
                }

                if tab == Tab::Overview {
                    overview_click = ecosystem::window(ui, v, feed, watch, arrivals, project);
                    return;
                }

                let can_hold =
                    matches!(tab, Tab::Chronicle | Tab::News | Tab::Inspector)
                        && !(tab == Tab::Inspector
                            && (v.ferry.is_some() || v.peek_ferry.is_some()));
                let subject = (tab == Tab::Inspector).then(|| {
                    v.peek
                        .or_else(|| v.room.map(finder::Target::Place))
                        .unwrap_or(finder::Target::Resident(v.selected))
                });
                let waiting_for_life = |edition: &Edition| {
                    tab == Tab::Chronicle
                        && matches!(watch.chronicle.page(), crate::chronicle::Page::Life { who, .. } | crate::chronicle::Page::LifeAt { who, .. }
                            if edition.frame.tales.life.as_ref().map(|life| life.who) != Some(who)
                                && feed.view.tales.life.as_ref().map(|life| life.who) == Some(who))
                };
                if can_hold && (feed.view.speed == u32::MAX || self.live) {
                    ui.horizontal_wrapped(|ui| {
                        ui.weak(format!(
                            "Island now · {}",
                            crate::chronicle::clock(feed.view.minute)
                        ));
                        if feed.view.speed != 1 && ui.small_button("Watch at 1×").clicked() {
                            let _ = feed.input.try_send(Cmd::Rate(1));
                        }
                        ui.checkbox(&mut self.live, "Live reading");
                    });
                }

                let hold = can_hold && feed.view.speed == u32::MAX && !self.live;
                let current = (feed.data.clone(), feed.view.clone());
                let mut follow = None;
                if hold {
                    let refresh = self.editions.get(&tab).is_none_or(|edition| {
                        edition.subject != subject
                            || edition.content.people.len() != feed.data.people.len()
                            || edition.content.rooms.len() != feed.data.rooms.len()
                            || (entering
                                && tab == Tab::Chronicle
                                && edition.page != Some(watch.chronicle.page()))
                            || edition.frame.minute > feed.view.minute
                            || waiting_for_life(edition)
                    });
                    if refresh {
                        self.editions.insert(
                            tab,
                            Edition {
                                frame: feed.view.clone(),
                                content: feed.data.clone(),
                                subject,
                                page: (tab == Tab::Chronicle).then(|| watch.chronicle.page()),
                            },
                        );
                    }
                    let edition = self.editions.get_mut(&tab).unwrap();
                    let unread = feed.view.total.saturating_sub(edition.frame.total);
                    ui.weak(format!(
                        "Reading · {}",
                        crate::chronicle::clock(edition.frame.minute)
                    ));
                    if ui
                        .small_button(format!("Show latest · {unread} new events"))
                        .clicked()
                    {
                        edition.frame = feed.view.clone();
                        edition.content = feed.data.clone();
                    }
                    std::mem::swap(&mut feed.view, &mut edition.frame);
                    std::mem::swap(&mut feed.data, &mut edition.content);
                } else {
                    self.editions.remove(&tab);
                }

                ui.separator();
                ui.push_id(tab, |ui| match tab {
                    Tab::Fridge => cold_store::show(ui, v, feed, watch),
                    Tab::Find => finder::show(ui, v, feed, watch, falls),
                    Tab::Join => join::read(ui, v, feed, watch),
                    Tab::Chronicle => {
                        let live = observer::chronicle::Live(&current.0, &current.1);
                        follow = watch.chronicle.read(ui, feed, v, &live);
                    }
                    Tab::Inspector => inspect(ui, v, feed, watch),
                    Tab::News | Tab::Watchlist => {
                        egui::ScrollArea::vertical().show(ui, |ui| match tab {
                            Tab::News => observer::read_news(ui, feed, v, watch),
                            Tab::Watchlist => observer::watchlist::read(ui, feed, v, watch),
                            _ => unreachable!(),
                        });
                    }
                    Tab::Overview => unreachable!(),
                });

                if hold {
                    let edition = self.editions.get_mut(&tab).unwrap();
                    std::mem::swap(&mut feed.view, &mut edition.frame);
                    std::mem::swap(&mut feed.data, &mut edition.content);
                    edition.page = (tab == Tab::Chronicle).then(|| watch.chronicle.page());
                }
                if let Some(who) = follow
                    && feed.data.people.get(who).is_some_and(|p| p.is_active())
                    && who < feed.view.poses.len()
                {
                    crate::navigation::jump(v, watch, |v, watch| {
                        watch.chronicle.open = false;
                        select_resident(v, feed, who);
                        v.follow = true;
                        v.inspect = false;
                        v.zoom = 30.;
                    });
                    if feed.view.speed > 10 {
                        let _ = feed.input.try_send(Cmd::Rate(10));
                    }
                }
            });
        overview_click
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Shape};

    fn draw_labels(
        ctx: &egui::Context,
        height: f32,
        events: Vec<Event>,
        draw: impl FnMut(&egui::Context),
    ) -> Vec<(String, Pos2)> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1100., height))),
            events,
            ..Default::default()
        };
        ctx.run(input, draw).shapes.into_iter().filter_map(|s| match s.shape {
            Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect().center())),
            _ => None,
        }).collect()
    }

    #[test]
    fn follow_from_held_chronicle_returns_to_the_same_page() {
        use crate::chronicle::Page;
        let mut feed = Feed::at(42, 600);
        let mut dock = Dock::default();
        let mut watch = observer::Watch::default();
        let mut v = View::default();
        let ctx = egui::Context::default();
        let who = 3;
        watch.chronicle.open_page(Page::Person(who));
        dock.editions.insert(Tab::Chronicle, Edition {
            frame: feed.view.clone(),
            content: feed.data.clone(),
            subject: None,
            page: Some(Page::Person(who)),
        });
        let wait = |feed: &mut Feed, rate| {
            let start = std::time::Instant::now();
            while feed.view.speed != rate || feed.view.minute <= 600 {
                assert!(start.elapsed().as_secs() < 15);
                std::thread::sleep(std::time::Duration::from_millis(10));
                feed.refresh();
            }
        };
        feed.input.send(Cmd::Rate(u32::MAX)).unwrap();
        wait(&mut feed, u32::MAX);
        let activity = format!("{} {}", feed.data.people[who].name,
            observer::news::doing(&feed.data, &feed.view, who));
        let mut draw = |events| {
            draw_labels(&ctx, 680., events, |ctx| {
                dock.show(ctx, &mut v, &mut feed, &mut watch, None, None, |_| None);
            })
        };
        draw(vec![]);
        let labels = draw(vec![]);
        assert!(labels.iter().any(|(text, _)| text == &activity), "{labels:?}");
        let pos = labels.iter().find(|(text, _)| text == "Follow now").unwrap().1;
        for pressed in [true, false] {
            draw(vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
        assert_eq!(dock.editions[&Tab::Chronicle].frame.minute, 600);
        assert!(v.follow && !v.inspect && !watch.chronicle.open);
        assert_eq!(v.selected, who);
        wait(&mut feed, 10);
        assert!(crate::navigation::back(&mut v, &feed, &mut watch));
        assert!(watch.chronicle.open);
        assert_eq!(watch.chronicle.page(), Page::Person(who));
    }

    #[test]
    fn place_dock_keeps_supplies_with_their_room() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let room = |key: &str| sim.state().data.rooms.iter().position(|r| r.key == key).unwrap();
        let greenhouse = room("reach-greenhouse");
        let yard = room("reach-hall-yard");
        let mut frame = Frame::read_cached(&sim, 0, &mut Default::default());
        frame.construction = Some(sim_core::ConstructionView {
            room: yard, requester: Some(0), crew: [1, 2], lead: 1, worker: None,
            stage: sim_core::BuildStage::Stage, staged_kg: [0, 0], unloading: None,
            missing_kg: [8, 0],
        });
        let mut feed = Feed::from_sim(42, sim, 0);
        feed.view = Arc::new(frame);
        let mut dock = Dock::default();
        let mut watch = observer::Watch::default();
        let mut v = View::default();
        v.inspect = true;
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.animation_time = 0.);
        let mut draw = |room, events| {
            v.room = Some(room);
            draw_labels(&ctx, 1200., events, |ctx| {
                dock.show(ctx, &mut v, &mut feed, &mut watch, None, None, |_| None);
            })
        };
        draw(greenhouse, vec![]);
        let beds = draw(greenhouse, vec![]);
        assert_eq!(beds.iter().filter(|(t, _)| t.contains("basil bench")).count(), 2);
        assert!(!beds.iter().any(|(t, _)| t.contains("nutrient doses")));
        let pos = beds.iter().find(|(t, _)| t == "Upkeep and supply").unwrap().1;
        for pressed in [true, false] {
            draw(greenhouse, vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
        let supplies = draw(greenhouse, vec![]);
        assert_eq!(supplies.iter().filter(|(t, _)| t.contains("nutrient doses")).count(), 1);
        let shelter = draw(yard, vec![]);
        assert!(shelter.iter().any(|(t, _)| t.contains("asked for cover")));
        assert!(!shelter.iter().any(|(t, _)| t.contains("kg of timber")));
    }

    /// A reading aid: prints the text of the dock's pages. The test tool only
    /// shows output of a failing test, so to read it there, drop the ignore
    /// and end with a panic for one run.
    #[test]
    #[ignore]
    fn dump_pages() {
        let mut feed = Feed::at(42, 3 * 1440 + 740);
        let mut dock = Dock::default();
        let mut watch = observer::Watch::default();
        let mut v = View::default();
        let ctx = egui::Context::default();
        let who: usize = std::env::var("DUMP_WHO").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
        select_resident(&mut v, &feed, who);
        v.inspect = true;
        let start = std::time::Instant::now();
        while feed.view.focus.0 != who {
            assert!(start.elapsed().as_secs() < 15);
            std::thread::sleep(std::time::Duration::from_millis(10));
            feed.refresh();
        }
        let mut draw = |v: &mut View, watch: &mut observer::Watch, feed: &mut Feed, events| {
            draw_labels(&ctx, 3000., events, |ctx| {
                dock.show(ctx, v, feed, watch, None, None, |_| None);
            })
        };
        let mut show = |title: &str, v: &mut View, watch: &mut observer::Watch, feed: &mut Feed, click: Option<&str>| {
            draw(v, watch, feed, vec![]);
            if let Some(c) = click {
                let labels = draw(v, watch, feed, vec![]);
                let pos = labels.iter().find(|(s, _)| s == c).unwrap_or_else(|| panic!("no {c}")).1;
                for pressed in [true, false] {
                    draw(v, watch, feed, vec![Event::PointerMoved(pos), Event::PointerButton {
                        pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
                    }]);
                }
                draw(v, watch, feed, vec![Event::PointerGone]);
            }
            println!("===== {title}");
            for (s, _) in draw(v, watch, feed, vec![]) { println!("{s}"); }
        };
        show("NOW", &mut v, &mut watch, &mut feed, None);
        show("LIFE", &mut v, &mut watch, &mut feed, Some("Life"));
        let room = feed.view.poses[who].room;
        v.room = Some(room);
        show("PLACE", &mut v, &mut watch, &mut feed, None);
        for room in ["reach-greenhouse", "reach-hall-yard"] {
            v.room = feed.data.rooms.iter().position(|r| r.key == room);
            show(room, &mut v, &mut watch, &mut feed, None);
            show("SUPPLIES", &mut v, &mut watch, &mut feed, Some("Upkeep and supply"));
        }
        v.inspect = false;
        watch.chronicle.open = true;
        show("CHRONICLE", &mut v, &mut watch, &mut feed, None);
        if std::env::var("DUMP_OLD").is_ok() {
            use crate::chronicle::Page;
            let yard = feed.data.rooms.iter().position(|r| r.key == "reach-hall-yard").unwrap();
            for page in [Page::Day(2), Page::Day(3), Page::Place(yard), Page::Person(who)] {
                watch.chronicle.open_page(page);
                show(&format!("{page:?}"), &mut v, &mut watch, &mut feed, None);
            }
        }
        watch.chronicle.open = false;
        watch.news = true;
        show("NEWS", &mut v, &mut watch, &mut feed, None);
    }

    #[test]
    fn one_dock_from_search_to_resident_to_activity() {
        let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::VILLAGE), 0);
        let mut dock = Dock::default();
        let mut watch = observer::Watch::default();
        let mut v = View::default();
        let ctx = egui::Context::default();
        let mut feedback = feedback::Feedback::default();
        let mut flight = crate::free_camera::Flight::default();
        let mut frame = |events: Vec<Event>| {
            draw_labels(&ctx, 680., events, |ctx| {
                egui::TopBottomPanel::top("clock").show(ctx, |ui| {
                    toolbar::bar(ui, &mut v, &feed, &mut watch, &mut feedback, None, &mut flight);
                });
                dock.show(ctx, &mut v, &mut feed, &mut watch, None, None, |_| None);
            })
        };
        frame(vec![]);
        let mut click = |title: &str| {
            let labels = frame(vec![]);
            let pos = labels.iter().rev().find(|(s, _)| s == title)
                .unwrap_or_else(|| panic!("Missing {title} in {labels:?}")).1;
            for pressed in [true, false] {
                frame(vec![Event::PointerMoved(pos), Event::PointerButton {
                    pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
                }]);
            }
            frame(vec![Event::PointerGone]).into_iter().map(|(s, _)| s).collect::<Vec<_>>()
        };
        let find = click("Find");
        assert!(find.contains(&"Find on the island".to_string()));
        let now = click("Inspect");
        assert!(now.contains(&"Now".to_string()));
        assert!(!now.contains(&"Find on the island".to_string()));
        let life = click("Life");
        assert!(!life.iter().any(|s| s.starts_with("Whisper to ")));
        let join = click("Join in");
        assert!(join.contains(&"Fishing from the shore".to_string()));
        assert!(!join.contains(&"Inspector".to_string()));
        click("Close");
        assert_eq!(dock.active, None);
        assert_eq!(v.reading_width, 0.);
    }
}
