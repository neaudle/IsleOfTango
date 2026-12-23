use super::*;
use crate::bridge::Frame;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tab {
    Life,
    News,
    Chronicle,
    Inspector,
    Overview,
    Watchlist,
    Log,
}

impl Tab {
    const ALL: [(Self, &'static str); 7] = [
        (Self::Life, "Island life"),
        (Self::News, "News"),
        (Self::Chronicle, "Chronicle"),
        (Self::Inspector, "Inspector"),
        (Self::Overview, "Island overview"),
        (Self::Watchlist, "Watchlist"),
        (Self::Log, "Event log"),
    ];

    fn flag<'a>(self, v: &'a mut View, watch: &'a mut observer::Watch) -> &'a mut bool {
        match self {
            Self::Life => &mut watch.island_life.open,
            Self::News => &mut watch.news,
            Self::Chronicle => &mut watch.chronicle.open,
            Self::Inspector => &mut v.inspect,
            Self::Overview => &mut v.atlas,
            Self::Watchlist => &mut watch.list_open,
            Self::Log => &mut v.history,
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
                        || matches!(tab, Tab::Life | Tab::Overview)
                        || (*tab == Tab::Inspector && (v.peek.is_some() || v.peek_ferry.is_some())))
            })
            .map(|((tab, _), _)| tab)
            .min_by_key(|tab| Some(*tab) == self.active)
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        v: &mut View,
        feed: &mut Feed,
        watch: &mut observer::Watch,
        arrivals: Option<&crate::landmark::Arrivals>,
        project: impl Fn(Vec3) -> Option<Pos2>,
    ) -> bool {
        let active = self.requested(v, watch);
        let entering = active != self.active;
        self.active = active;
        v.reading_width = 0.;
        let Some(tab) = active else { return false };
        for (item, _) in Tab::ALL {
            *item.flag(v, watch) = item == tab;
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
                let mut next = Some(tab);
                ui.horizontal_wrapped(|ui| {
                    for (item, label) in Tab::ALL {
                        if ui.selectable_label(item == tab, label).clicked() {
                            next = Some(item);
                        }
                    }
                    if ui.small_button("Close").clicked() {
                        next = None;
                    }
                });
                if next != Some(tab) {
                    if next == Some(Tab::Overview) {
                        toggle_overview(v, feed, watch);
                        return;
                    }
                    if tab == Tab::Overview {
                        toggle_overview(v, feed, watch);
                    }
                    for (item, _) in Tab::ALL {
                        if next.is_some() || item == tab {
                            *item.flag(v, watch) = false;
                        }
                    }
                    if let Some(next) = next {
                        v.quiet_ui = false;
                        *next.flag(v, watch) = true;
                    } else if tab == Tab::Inspector && v.peek.is_some() && v.follow {
                        let _ = feed.input.try_send(Cmd::Select(v.selected));
                    }
                    return;
                }

                if tab == Tab::Overview {
                    overview_click = ecosystem::window(ui, v, feed, watch, arrivals, project);
                    return;
                }

                let can_hold =
                    matches!(tab, Tab::Chronicle | Tab::News | Tab::Inspector | Tab::Log)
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
                if can_hold {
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
                    Tab::Life => observer::island_life::read(ui, feed, v, watch),
                    Tab::Chronicle => watch.chronicle.read(ui, feed, v),
                    Tab::Inspector => inspect(ui, v, feed, watch),
                    Tab::News | Tab::Log | Tab::Watchlist => {
                        egui::ScrollArea::vertical().show(ui, |ui| match tab {
                            Tab::News => observer::read_news(ui, feed, v, watch),
                            Tab::Log => events(ui, v, feed, watch),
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
            });
        overview_click
    }
}

#[test]
fn a_new_reading_destination_takes_the_dock() {
    let mut view = View::default();
    let mut watch = observer::Watch::new(false);
    let mut dock = Dock::default();
    watch.island_life.open = true;
    assert_eq!(dock.requested(&mut view, &mut watch), Some(Tab::Life));
    dock.active = Some(Tab::Life);
    watch.news = true;
    assert_eq!(dock.requested(&mut view, &mut watch), Some(Tab::News));
    watch.island_life.open = false;
    dock.active = Some(Tab::News);
    watch.chronicle.open_page(crate::chronicle::Page::Logbook);
    assert_eq!(dock.requested(&mut view, &mut watch), Some(Tab::Chronicle));
    assert_eq!(watch.chronicle.page(), crate::chronicle::Page::Logbook);
}
