//! What is drawn over a story being shown again (`screening`): where and
//! when each scene is, the words over the speakers' heads, and the story
//! in full once the last scene has played.
use super::*;
use crate::screening::{self, Beat, Order, Screening};
use egui::Align2;

/// Draw the showing and take its keys. The rest of the interface stays
/// away meanwhile.
pub(super) fn show(
    ctx: &egui::Context,
    screening: &mut Screening,
    feed: &mut Feed,
    v: &mut View,
    watch: &mut observer::Watch,
    head: impl Fn(usize) -> Option<Pos2>,
) {
    let now = ctx.input(|i| i.time);
    let key = ctx.input(|i| {
        if i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Backspace) {
            Some(Order::Leave)
        } else if i.key_pressed(egui::Key::ArrowLeft) {
            Some(Order::Again)
        } else if i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::ArrowRight) {
            Some(Order::Skip)
        } else if i.key_pressed(egui::Key::T) {
            Some(Order::Hold)
        } else {
            None
        }
    });
    v.pointer = true;
    v.keyboard = true;
    let mut order = screening.1.take().or(key);
    // Once the story stands in words, Space is the next story.
    if order == Some(Order::Skip) && screening.showing().is_some_and(|show| show.ended) {
        order = Some(Order::Another);
    }
    screening.run(feed, v, now);
    let next = screening.showing().filter(|show| show.ended).and_then(|_| screening.another(feed));
    if let Some(show) = screening.showing() {
        draw(ctx, show, feed, now, &head, next.as_ref(), &mut order);
    }
    match order {
        Some(Order::Another) => v.screen = next,
        Some(Order::Leave) => screening.leave(feed, v, watch),
        Some(Order::Again) => screening.again(feed, v, now),
        Some(Order::Skip) => screening.skip(feed, v, now),
        Some(Order::Hold) => screening.hold(),
        None => {}
    }
}

fn draw(
    ctx: &egui::Context,
    show: &screening::Showing,
    feed: &Feed,
    now: f64,
    head: &impl Fn(usize) -> Option<Pos2>,
    next: Option<&sim_core::stories::Told>,
    order: &mut Option<Order>,
) {
    let screen = ctx.content_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let event = &show.scene().event;
    let clock = show.clock(now);
    let beat = show.beat(now);
    let ended = show.ended;

    // Each scene comes up out of the dark, which is also the cut.
    let dark = (1. - clock / screening::FADE).clamp(0., 1.) as f32;
    if dark > 0. && !ended {
        painter.rect_filled(screen, 0., theme::scrim((255. * dark.sqrt()) as u8));
    }

    // The words, where the people are.
    let upto = match beat {
        _ if ended || show.aside.is_some() || show.parting.is_some() => None,
        Beat::Slug | Beat::Over => None,
        Beat::Line(at, _) => Some(at),
        Beat::Held => event.said.len().checked_sub(1),
    };
    if let Some(at) = upto {
        let said = voices::of_event(&feed.data, &event.said[..=at]);
        let heads: Vec<(usize, Pos2)> =
            show.cast().into_iter().filter_map(|who| head(who).map(|p| (who, p))).collect();
        let lines = painter.with_clip_rect(screen.shrink2(egui::vec2(10., 64.)));
        voices::stack(ctx, &lines, ("shown again", event.id), &said, &heads, voices::FILM, 1., None);
        if let Beat::Line(at, _) = beat
            && !show.held
        {
            let line = &event.said[at];
            let other = if line.who == event.actor { event.peer } else { Some(event.actor) };
            mark_line(ctx, event.id, at, line, other);
        }
    }

    // Where and when: large while it stands alone, then out of the way.
    let place = feed.data.rooms.get(event.room).map_or("Somewhere on the island", |r| r.name.as_str());
    let when = format!(
        "Day {} · {}",
        crate::chronicle::day_number(event.time / 1440),
        crate::chronicle::short(event.time)
    );
    let strength = if clock < screening::SLUG { 1. } else { (1. - (clock - screening::SLUG) / 0.8).clamp(0., 1.) } as f32;
    let at = pos2(screen.left() + 56., screen.bottom() - 120.);
    let apart = show.parting.map(|who| (who, "Afterwards")).or(show.aside.map(|who| (who, "Meanwhile")));
    if let Some((other, heading)) = apart.filter(|_| !ended) {
        // The same minute somewhere else, or this place a few minutes on:
        // who, and what they were doing.
        let frame = if show.parting.is_some() { &feed.view } else { &show.scene().frame };
        let doing = format!(
            "{} {}",
            feed.data.people[other].name,
            observer::news::doing(&feed.data, frame, other)
        );
        let wrap = (screen.width() - 120.).min(900.);
        let words = painter.layout(doing, FontId::proportional(30.), theme::BRIGHT, wrap);
        let top = at.y - words.size().y;
        painter.rect_filled(
            egui::Rect::from_min_size(pos2(at.x - 16., top - 38.), words.size() + egui::vec2(32., 52.)),
            10.,
            theme::scrim(150),
        );
        painter.text(pos2(at.x, top - 6.), Align2::LEFT_BOTTOM, heading, FontId::proportional(20.), theme::LAMP);
        painter.galley(pos2(at.x, top), words, theme::BRIGHT);
    } else if strength > 0. && !ended {
        let ink = |c: C| c.gamma_multiply(strength);
        for (offset, colour) in [(egui::vec2(1.5, 2.), theme::scrim(200)), (egui::Vec2::ZERO, theme::BRIGHT)] {
            painter.text(at + offset, Align2::LEFT_BOTTOM, place, FontId::proportional(40.), ink(colour));
        }
        for (offset, colour) in [(egui::vec2(1., 1.5), theme::scrim(200)), (egui::Vec2::ZERO, theme::LAMP)] {
            painter.text(at + egui::vec2(2., 30.) + offset, Align2::LEFT_BOTTOM, &when, FontId::proportional(22.), ink(colour));
        }
    }

    // What this is, always: a past moment, not the island now.
    let many = show.scenes.len() > 1;
    egui::Area::new(egui::Id::new("shown again title"))
        .anchor(Align2::LEFT_TOP, [14., 12.])
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new().fill(theme::scrim(170)).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.set_max_width((screen.width() - 60.).min(620.));
                ui.label(RichText::new("From the Chronicle").size(13.).color(theme::FADED));
                ui.label(RichText::new(&show.told.headline).size(20.).color(theme::LAMP));
                if !ended {
                    let part = if many {
                        format!("{when} · {place} · scene {} of {}", show.at + 1, show.scenes.len())
                    } else {
                        format!("{when} · {place}")
                    };
                    ui.label(RichText::new(part).size(14.).color(theme::PARCHMENT));
                }
            });
        });

    if ended {
        // Low on the screen: the last shot, whoever heard the last line,
        // stays in the picture above the story.
        painter.rect_filled(screen, 0., theme::scrim(70));
        egui::Area::new(egui::Id::new("shown again end"))
            .anchor(Align2::CENTER_BOTTOM, [0., -36.])
            .show(ctx, |ui| {
                egui::Frame::new().fill(theme::PANEL).corner_radius(12).inner_margin(22).show(ui, |ui| {
                    ui.set_max_width((screen.width() - 80.).min(640.));
                    let about = format!("Day {} · {}", crate::chronicle::day_number(show.told.day), show.told.category);
                    ui.label(RichText::new(about).size(14.).color(theme::FADED));
                    ui.add_space(4.);
                    ui.label(RichText::new(&show.told.story).size(18.).color(theme::PARCHMENT));
                    if show.missing > 0 {
                        ui.add_space(6.);
                        ui.label(RichText::new(if show.missing == 1 {
                            "One moment of this story was not kept to show.".to_string()
                        } else {
                            format!("{} moments of this story were not kept to show.", show.missing)
                        }).size(13.).color(theme::FADED));
                    }
                    ui.add_space(12.);
                    ui.horizontal(|ui| {
                        if ui.add(theme::primary("Back to the island")).on_hover_text("Esc").clicked() {
                            *order = Some(Order::Leave);
                        }
                        if ui.button("Watch again").on_hover_text("Left arrow").clicked() {
                            *order = Some(Order::Again);
                        }
                        if let Some(next) = next
                            && ui.button("Another story").on_hover_text(format!("Space · {}", next.headline)).clicked()
                        {
                            *order = Some(Order::Another);
                        }
                    });
                });
            });
    } else {
        egui::Area::new(egui::Id::new("shown again keys"))
            .anchor(Align2::RIGHT_BOTTOM, [-14., -12.])
            .show(ctx, |ui| {
                egui::Frame::new().fill(theme::scrim(150)).corner_radius(8).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button(if show.held { "Go on" } else { "Hold" }).on_hover_text("T").clicked() {
                            *order = Some(Order::Hold);
                        }
                        if ui.button("Skip on").on_hover_text("Space: the next line, then the next scene").clicked() {
                            *order = Some(Order::Skip);
                        }
                        if ui.button("Back to the island").on_hover_text("Esc").clicked() {
                            *order = Some(Order::Leave);
                        }
                    });
                });
            });
    }
}
