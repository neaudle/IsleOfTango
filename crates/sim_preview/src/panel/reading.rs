use crate::console::Keys as _;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tab {
    Fridge,
    Find,
    Join,
    Chronicle,
    Inspector,
    Overview,
    Watchlist,
}

impl Tab {
    const ALL: [(Self, &'static str); 6] = [
        (Self::Chronicle, "Chronicle"),
        (Self::Inspector, "Looking at"),
        (Self::Overview, "Island map"),
        (Self::Watchlist, "Pinned"),
        (Self::Join, "Join in"),
        (Self::Find, "Find on the island"),
    ];

    fn flag<'a>(self, v: &'a mut View, watch: &'a mut observer::Watch) -> &'a mut bool {
        match self {
            Self::Fridge => unreachable!("cold storage tracks its room directly"),
            Self::Find => &mut v.finder.open,
            Self::Join => &mut v.join,
            Self::Chronicle => &mut watch.chronicle.open,
            Self::Inspector => &mut v.inspect,
            Self::Overview => &mut v.atlas,
            Self::Watchlist => &mut watch.list_open,
        }
    }
}

#[derive(Default)]
pub(crate) struct Dock {
    active: Option<Tab>,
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
        // The map keeps most of the window: its dock is a short index.
        let width = (available * 0.42).min(if tab == Tab::Overview { MAP_DOCK } else { 480. });
        v.reading_width = width / available.max(1.);
        let mut overview_click = false;
        egui::SidePanel::right("reading dock")
            .exact_width(width)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin { left: 14, right: 10, top: 9, bottom: 8 }))
            .show(ctx, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                let title = Tab::ALL.iter().find(|(item, _)| *item == tab).map_or("Cold storage", |(_, title)| *title);
                let mut close = false;
                ui.horizontal(|ui| {
                    ui.heading(RichText::new(title).color(theme::BRIGHT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.key("Close").clicked();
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

                let mut follow = None;
                ui.separator();
                ui.push_id(tab, |ui| match tab {
                    Tab::Fridge => cold_store::show(ui, v, feed, watch),
                    Tab::Find => finder::show(ui, v, feed, watch, falls),
                    Tab::Join => join::read(ui, v, feed, watch),
                    Tab::Chronicle => follow = watch.chronicle.read(ui, feed, v),
                    Tab::Inspector => inspect(ui, v, feed, watch),
                    Tab::Watchlist => {
                        egui::ScrollArea::vertical().show(ui, |ui| observer::watchlist::read(ui, feed, v, watch));
                    }
                    Tab::Overview => unreachable!(),
                });

                if let Some(who) = follow {
                    navigation::go(
                        v, feed, watch,
                        navigation::Destination::Follow(who, Some(30.)),
                        navigation::Source::Chronicle,
                    );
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
            Shape::Text(t) => Some((t.galley.text().trim().to_owned(), t.visual_bounding_rect().center())),
            _ => None,
        }).collect()
    }

    #[test]
    fn place_dock_keeps_supplies_with_their_room() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let room = |key: &str| sim.state().data.rooms.iter().position(|r| r.key == key).unwrap();
        let greenhouse = room("reach-greenhouse");
        let frame = crate::bridge::Frame::read_cached(&sim, 0, &mut Default::default());
        let mut feed = Feed::from_sim(42, sim, 0);
        feed.view = std::sync::Arc::new(frame);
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
    }

    /// Run with --ignored --nocapture to inspect the dock text.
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
        {
            use crate::chronicle::Page;
            let moments = feed.view.chronicle.days.iter().filter_map(|d| d.entries.last());
            let moments: Vec<Page> = moments.map(|e| e.page()).collect();
            let pages = [Page::Day(2), Page::Day(3), Page::Life { who, day: None }];
            for page in pages.into_iter().chain(moments) {
                watch.chronicle.open_page(page);
                show(&format!("{page:?}"), &mut v, &mut watch, &mut feed, None);
            }
        }
        watch.chronicle.open = false;
    }

    fn clicks(mut frame: impl FnMut(Vec<Event>) -> Vec<(String, Pos2)>) -> impl FnMut(&str) -> Vec<String> {
        move |title| {
            let labels = frame(vec![]);
            let pos = labels.iter().rev().find(|(s, _)| s == title)
                .unwrap_or_else(|| panic!("Missing {title} in {labels:?}")).1;
            for pressed in [true, false] {
                frame(vec![Event::PointerMoved(pos), Event::PointerButton {
                    pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
                }]);
            }
            frame(vec![Event::PointerGone]).into_iter().map(|(s, _)| s).collect::<Vec<_>>()
        }
    }

    #[test]
    fn island_chart_is_one_sheet_and_follows_a_live_scene() {
        let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 750);
        let mut watch = observer::Watch::default();
        let mut v = View::default();
        frame_overview(&mut v, &feed);
        let mut dock = Dock::default();
        let ctx = egui::Context::default();
        let who = ecosystem::scenes(&feed).into_iter().flatten().next().unwrap();
        let caption = ecosystem::invitation(&feed, who);
        let mut frame = |events| draw_labels(&ctx, 1000., events, |ctx| {
            dock.show(ctx, &mut v, &mut feed, &mut watch, None, None, |_| None);
        });
        frame(vec![]);
        let mut click = clicks(frame);
        // One sheet: the key, the wildlife and every town's scene together.
        let shown = click("KEY");
        assert!(shown.iter().any(|label| label == "Ferry route"));
        assert!(shown.iter().any(|label| label == "WILDLIFE"));
        assert!(shown.contains(&caption));
        click(&caption);
        drop(click);
        assert!(v.follow && !v.atlas && !v.inspect);
        assert_eq!(v.selected, who);
        assert!(navigation::back(&mut v, &feed, &mut watch));
        assert!(v.atlas);
    }

    #[test]
    fn chronicle_plays_the_chosen_film_and_returns_to_its_cast_filter() {
        let mut feed = Feed::from_sim_filmed(42, sim_core::Sim::new(42, sim_core::VILLAGE), 4320);
        let films = crate::screening::films(&feed.view.tales, &feed, None);
        // The cast list shows its first few names without scrolling: take a
        // film whose channel is one of them, whatever else the day told.
        let mut cast: Vec<String> = films.iter().flat_map(|f| &f.people).map(|&i| feed.data.people[i].name.clone()).collect();
        cast.sort_unstable();
        cast.dedup();
        cast.truncate(4);
        let at = films
            .iter()
            .skip(1)
            .position(|f| cast.contains(&feed.data.people[*f.people.last().unwrap()].name))
            .expect("a film with someone at the head of the cast list");
        let chosen = films[at + 1].clone();
        let who = *chosen.people.last().unwrap();
        let name = feed.data.people[who].name.clone();
        let title = format!("Play · {}", chosen.headline);
        let mut watch = observer::Watch::default();
        watch.chronicle.open = true;
        let mut v = View::default();
        let mut dock = Dock::default();
        let mut player = crate::screening::Screening::default();
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        ctx.style_mut(|style| style.animation_time = 0.);
        let mut frame = |events| draw_labels(&ctx, 600., events, |ctx| {
            if let Some(told) = v.screen.take() {
                // Two rounds at one table can share a headline; the button
                // is found by its words, so either is the chosen film.
                assert_eq!((told.category, &told.headline), (chosen.category, &chosen.headline));
                assert!(player.start(told, &mut feed, &mut v, &mut watch, ctx.input(|i| i.time)));
                assert_eq!(player.showing().unwrap().channel, who);
            }
            if player.showing().is_some() {
                super::super::screened::show(ctx, &mut player, &mut feed, &mut v, &mut watch, |_| None);
            } else {
                dock.show(ctx, &mut v, &mut feed, &mut watch, None, None, |_| None);
            }
        });
        frame(vec![]);
        let mut click = clicks(frame);
        click("Everyone");
        assert!(click(&name).contains(&title));
        click(&title);
        let back = click("Back");
        drop(click);
        assert!(player.showing().is_none() && watch.chronicle.open);
        assert!(back.contains(&title) && back.contains(&name));
    }

    #[test]
    fn follow_from_a_finished_story_and_return_to_the_same_page() {
        use crate::chronicle::Page;

        let mut feed = Feed::at(42, 1440);
        let story = feed.view.tales.published().find(|t| t.people.len() >= 2).unwrap();
        let page = Page::Story { category: story.category, opening: story.opening };
        let who = *story.people.last().unwrap();
        let headline = story.headline.clone();
        let mut watch = observer::Watch::default();
        watch.chronicle.open_page(page);
        let mut v = View::default();
        v.selected = story.people[0];
        let mut dock = Dock::default();
        let ctx = egui::Context::default();
        let mut frame = |events| draw_labels(&ctx, 1000., events, |ctx| {
            dock.show(ctx, &mut v, &mut feed, &mut watch, None, None, |_| None);
        });
        frame(vec![]);
        // The click helper picks the last matching button.
        clicks(frame)("Follow now");
        assert!(v.follow && !v.inspect && !watch.chronicle.open);
        assert_eq!(v.selected, who);
        assert!(navigation::back(&mut v, &feed, &mut watch));
        assert!(watch.chronicle.open);
        let labels = draw_labels(&ctx, 1000., vec![], |ctx| {
            dock.show(ctx, &mut v, &mut feed, &mut watch, None, None, |_| None);
        });
        assert!(labels.iter().any(|(label, _)| label == &headline));
    }

    #[test]
    fn dish_history_opens_under_its_servings() {
        let feed = Feed::at(42, 840);
        let pot = feed.view.kitchen.tables.values().flat_map(|t| &t.pots)
            .find(|p| p.done.is_none() && p.ready <= feed.view.minute).unwrap();
        let room = feed.data.objects[pot.counter].room;
        let dish = sim_core::kitchen::dish_name(&feed.data, pot.dish);
        let row = format!("{dish} · {} left", pot.left);
        let story = pot.story(&feed.data, feed.view.minute);
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.animation_time = 0.);
        let frame = |events| draw_labels(&ctx, 1200., events, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                place::place_kitchen(ui, &feed, room);
            });
        });
        let closed = frame(vec![]);
        assert!(!closed.iter().any(|(s, _)| story.contains(s)));
        let mut click = clicks(frame);
        let open = click(&row);
        assert!(story.iter().all(|line| open.contains(line)), "{open:?}");
        assert!(!click(&row).iter().any(|s| story.contains(s)));
    }

    #[test]
    fn pin_survives_closing_inspector_and_links_back() {
        let mut feed = Feed::at(42, 0);
        let mut watch = observer::Watch::default();
        let mut v = View::default();
        v.inspect = true;
        let name = feed.data.people[v.selected].name.clone();
        let mut dock = Dock::default();
        let mut flight = crate::free_camera::Flight::default();
        let ctx = egui::Context::default();
        let mut click = clicks(|events| draw_labels(&ctx, 850., events, |ctx| {
            egui::SidePanel::left("control rail").show(ctx, |ui| {
                toolbar::bar(ui, &mut v, &feed, &mut watch, None, &mut flight);
            });
            dock.show(ctx, &mut v, &mut feed, &mut watch, None, None, |_| None);
        }));
        assert!(click("Pin").contains(&"Unpin".into()));
        assert!(click("Close").contains(&"★ 1".into()));
        assert!(click("★ 1").contains(&name));
        assert!(click(&name).contains(&"Unpin".into()));
        assert!(!click("Unpin").contains(&"★ 1".into()));
        drop(click);
        assert!(v.inspect && watch.marks.is_empty());
    }

    #[test]
    fn find_clicks_frame_the_result_and_back_restores_search() {
        let mut feed = Feed::at(1, 0);
        let mut watch = observer::Watch::default();
        let mut v = View::default();
        let mut dock = Dock::default();
        let ctx = egui::Context::default();
        let site = falls::Site {
            kind: falls::Kind::Falls, pool: Vec3::X, face: Vec3::Y * 15.,
            dir: Vec2::X, drop: 15.,
        };
        let sites = falls::Sites(vec![site]);
        let person = &feed.data.people[0];
        let name = person.name.clone();
        let (serial, item, room) = feed.view.storied_objects.iter().chain(&feed.view.vessels)
            .find_map(|thing| match thing.place {
                sim_core::Place::Room(id) => Some((thing.serial, thing.name.clone(), id)),
                _ => None,
            }).unwrap();
        let mut click = |v: &mut View, feed: &mut Feed, watch: &mut observer::Watch, query: &str, label: &str| {
            finder::open(v);
            v.finder.query = query.into();
            let mut frame = |events| draw_labels(&ctx, 680., events, |ctx| {
                dock.show(ctx, v, feed, watch, None, Some(&sites), |_| None);
            });
            frame(vec![]);
            clicks(frame)(label);
        };
        for (query, label, aim) in [
            (name.clone(), format!("👤  {name}"), crate::location(&feed, 0)),
            (format!("#{serial}"), format!("📦  {item}"), room_cutaway::room_aim(&feed.data, room)),
            ("waterfall".into(), "💧  Waterfall 1".into(), site.shot(60.).0),
        ] {
            click(&mut v, &mut feed, &mut watch, &query, &label);
            assert_eq!(v.aim, aim);
            assert!(!v.inspect && !v.finder.open && !v.follow);
            assert!(navigation::back(&mut v, &feed, &mut watch));
            assert!(v.finder.open);
            assert_eq!(v.finder.query, query);
        }
        let aim = v.aim;
        click(&mut v, &mut feed, &mut watch, &name, "Inspect");
        assert!(v.inspect);
        assert_eq!(v.aim, aim);
        click(&mut v, &mut feed, &mut watch, &name, "Follow");
        assert!(v.follow && !v.inspect && !v.finder.open);
    }

    #[test]
    fn camera_controls_share_one_row_and_work_without_a_menu() {
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::VILLAGE), 0);
        let mut watch = observer::Watch::default();
        let mut v = View::default();
        let ctx = egui::Context::default();
        let mut flight = crate::free_camera::Flight::default();
        let mut frame = |events: Vec<Event>| {
            draw_labels(&ctx, 680., events, |ctx| {
                egui::SidePanel::left("control rail").show(ctx, |ui| {
                    toolbar::bar(ui, &mut v, &feed, &mut watch, None, &mut flight);
                });
            })
        };
        let labels = frame(vec![]);
        let y = |name: &str| labels.iter().find(|(s, _)| s == name)
            .unwrap_or_else(|| panic!("no {name} in {labels:?}")).1.y;
        // One column, top to bottom, and all of it inside a 680-point window.
        let x = |name: &str| labels.iter().find(|(s, _)| s == name).unwrap().1.x;
        assert!((x("Back") - x("View")).abs() < 1., "{labels:?}");
        assert!(y("Back") < y("View") && y("View") < 680., "{labels:?}");
        let mut click = clicks(frame);
        click("Cutaway");
        click("Roofs");
        click("Upper floor");
        click("Free camera");
        drop(click);
        assert!(!v.roofs && !v.show_upper && v.cut);
        assert_eq!(flight.request, Some(true));
    }

    #[test]
    fn one_dock_from_search_to_resident_to_activity() {
        let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::VILLAGE), 0);
        let mut dock = Dock::default();
        let mut watch = observer::Watch::default();
        let mut v = View::default();
        let ctx = egui::Context::default();
        let mut flight = crate::free_camera::Flight::default();
        let frame = |events: Vec<Event>| {
            draw_labels(&ctx, 680., events, |ctx| {
                egui::SidePanel::left("control rail").show(ctx, |ui| {
                    toolbar::bar(ui, &mut v, &feed, &mut watch, None, &mut flight);
                });
                dock.show(ctx, &mut v, &mut feed, &mut watch, None, None, |_| None);
            })
        };
        let mut click = clicks(frame);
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
        drop(click);
        assert_eq!(dock.active, None);
        assert_eq!(v.reading_width, 0.);
    }
}
