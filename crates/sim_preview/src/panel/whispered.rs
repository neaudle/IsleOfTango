//! Follow a suggestion from the first thought through each attempt.
use crate::console::Keys as _;
use super::*;
use sim_core::whisper::Told;

fn current(feed: &Feed) -> Option<&Told> {
    let w = &feed.view.whisper;
    let id = w.watching?;
    w.told.iter().find(|t| t.serial == id)
}

pub(super) fn follow(v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let Some(t) = current(feed) else {
        v.whisper_scene = None;
        return;
    };
    if v.whisper_scene != Some(t.serial) {
        v.whisper_scene = Some(t.serial);
        crate::navigation::go(
            v,
            feed,
            watch,
            crate::navigation::Destination::Follow(t.who, Some(18.)),
            crate::navigation::Source::WatchActivity,
        );
        v.join = false;
        v.quiet_ui = false;
    }
}

pub(super) fn scene(
    ctx: &egui::Context,
    v: &View,
    feed: &Feed,
    project: impl Fn(Vec3) -> Option<Pos2>,
    flying: bool,
) {
    let Some(t) = current(feed) else { return };
    if v.reading_width > 0.
        || flying
        || !v.follow
        || v.selected != t.who
        || v.ferry.is_some()
        || v.menu.is_some()
        || v.inspect
        || v.join
        || v.atlas
    {
        let _ = feed.input.try_send(Cmd::EndWhisper(t.serial));
        return;
    }
    let f = &feed.view;
    let d = &feed.data;
    let bounds = ctx.available_rect();
    let feet = project(location(feed, t.who)).unwrap_or(bounds.center());
    let running = f.speed != 0;
    // Keep the controls under the same resident as the speakers alternate.
    // Advance only on a click. The summary can give away the answer.
    let cursor = egui::Id::new(("whisper words", t.serial, t.said.len()));
    let index = ctx.data_mut(|data| data.get_temp::<usize>(cursor).unwrap_or(0));
    let line = t.said.get(index).filter(|_| !running);
    let mut spoken = false;
    if let Some(line) = line
        && let Some(head) = project(location(feed, line.who) + Vec3::Y * 2.8)
    {
        let id = egui::Id::new(("whisper speech", t.serial, index));
        let painter = ctx
            .layer_painter(egui::LayerId::new(egui::Order::Foreground, id))
            .with_clip_rect(bounds);
        // The lines stepped through so far stay above the one being read.
        let said = voices::of_event(d, &t.said[..=index]);
        let heads = [(line.who, head)];
        spoken = painter.clip_rect().contains(head)
            && voices::stack(ctx, &painter, ("whisper", t.serial), &said, &heads, voices::NEAR, 1., None).is_some();
    }
    egui::Area::new(egui::Id::new(("whisper scene", t.serial)))
        .movable(false)
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(feet + egui::vec2(0., 32.))
        .constrain_to(bounds)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(10.)
                .show(ui, |ui| {
                    ui.set_width((bounds.width() - 30.).clamp(150., 310.));
                    if let Some(line) = line {
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                MINT,
                                RichText::new(&d.people[line.who].name).strong(),
                            );
                            ui.weak(format!("{} / {}", index + 1, t.said.len()));
                        });
                        if !spoken {
                            ui.label(RichText::new(&line.text).italics());
                        }
                        ui.horizontal(|ui| {
                            let next = if index + 1 == t.said.len() {
                                "See outcome"
                            } else {
                                "Next line"
                            };
                            if ui.key(RichText::new(next).color(GOLD)).clicked() {
                                ctx.data_mut(|data| data.insert_temp(cursor, index + 1));
                            }
                            if index > 0 && ui.key("Previous").clicked() {
                                ctx.data_mut(|data| data.insert_temp(cursor, index - 1));
                            }
                            if ui.key("Close").clicked() {
                                let _ = feed.input.try_send(Cmd::EndWhisper(t.serial));
                            }
                        });
                        return;
                    }
                    let first = d.people[t.who].name.split_whitespace().next().unwrap_or("");
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(
                            MINT,
                            RichText::new(format!("{first} · {}", time_of_day(f.minute))).strong(),
                        );
                        if running {
                            ui.spinner();
                            ui.weak(format!(
                                "{} min since whisper",
                                f.minute.saturating_sub(t.at)
                            ));
                        } else {
                            ui.colored_label(
                                GOLD,
                                if t.open {
                                    "Paused"
                                } else {
                                    "Outcome · paused"
                                },
                            );
                        }
                    });
                    if running {
                        ui.label(format!("{first} {}", observer::news::doing(d, f, t.who)));
                    } else {
                        let last = t.steps.last().map(|s| s.0);
                        for (_, line) in t.steps.iter().filter(|s| Some(s.0) == last) {
                            ui.label(line);
                        }
                        if !t.said.is_empty() && ui.small_button("Hear it again").clicked() {
                            ctx.data_mut(|data| data.insert_temp(cursor, 0usize));
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        if f.speed == 100 && icons::button(ui, Icon::Skip, "Skip walk").clicked() {
                            let _ = feed.input.try_send(Cmd::SkipWalk(t.serial));
                        }
                        if !running
                            && t.open
                            && icons::tinted(ui, Icon::Eye, "Watch what happens", MINT)
                                .on_hover_text("Skip the wait and pause at the next development")
                                .clicked()
                        {
                            let _ = feed
                                .input
                                .try_send(Cmd::NextWhisper(t.serial, t.steps.len()));
                        }
                        if ui
                            .button(if running { "Stop here" } else { "Close" })
                            .clicked()
                        {
                            let _ = feed.input.try_send(Cmd::EndWhisper(t.serial));
                        }
                        if !running && !t.open && icons::button(ui, Icon::Play, "Resume time").clicked() {
                            let _ = feed.input.try_send(Cmd::Rate(f.resume_speed));
                        }
                    });
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Shape};
    use std::time::{Duration, Instant};

    fn wait(feed: &mut Feed, ready: impl Fn(&Feed) -> bool) {
        let start = Instant::now();
        while !ready(feed) {
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "at {} speed {} {:?}",
                feed.view.minute,
                feed.view.speed,
                current(feed)
            );
            std::thread::sleep(Duration::from_millis(5));
            feed.refresh();
        }
    }

    #[test]
    fn watch_a_visit_from_suggestion_through_the_last_word() {
        // Find a resident whose first suggestion leads to a conversation,
        // rather than naming one whom any change to island life could keep busy.
        let people = sim_core::Sim::new(42, sim_core::VILLAGE).state().data.people.len();
        let (who, c, reference) = (0..people)
            .find_map(|who| {
                let mut reference = sim_core::Sim::new(42, sim_core::VILLAGE);
                reference.advance(600);
                let c = reference.whisper_choices(who).into_iter().next()?;
                if !reference.whisper(who, c.nudge, c.peer).ok()? {
                    return None;
                }
                while reference.whispers()[0].steps.len() == 1
                    && reference.state().clock.now < 960
                {
                    reference.advance(reference.state().clock.now + 1);
                }
                (!reference.whispers()[0].said.is_empty()).then_some((who, c, reference))
            })
            .expect("a suggestion that ends in a conversation");
        let expected = &reference.whispers()[0];
        let mut feed = Feed::at(42, 600);
        feed.input.send(Cmd::Select(who)).unwrap();
        wait(&mut feed, |f| f.view.focus.0 == who);
        let mut v = View::default();
        v.watch_whispers = true;
        // Use the actual suggestion in a narrow inspector. The picture
        // and every line of the label should share the same button.
        let inspector = egui::Context::default();
        let mut draw = |events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(175., 800.))),
                events,
                ..Default::default()
            };
            inspector.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    whisper_section(ui, &mut v, &feed, who);
                });
            }).shapes
        };
        let pos = draw(vec![]).into_iter().find_map(|s| match s.shape {
            Shape::Text(t) if t.galley.text() == c.label => {
                assert!(t.pos.x > 20. && t.pos.x + t.galley.size().x <= 175.);
                Some(pos2(t.pos.x - 10., t.visual_bounding_rect().center().y))
            }
            _ => None,
        }).expect("suggestion beside its pictogram");
        for pressed in [true, false] {
            draw(vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
        wait(&mut feed, |f| current(f).is_some());
        assert_eq!((feed.view.minute, feed.view.speed), (600, 0));
        let mut watch = observer::Watch::default();
        follow(&mut v, &feed, &mut watch);
        assert!(v.follow && !v.inspect && v.selected == who);
        let ctx = egui::Context::default();
        let draw = |feed: &Feed, events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(1024., 768.),
                )),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                scene(ctx, &v, feed, |_| Some(pos2(500., 340.)), false);
            })
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                Shape::Text(t) => Some((
                    t.galley.text().to_owned(),
                    t.visual_bounding_rect().center(),
                )),
                _ => None,
            })
            .collect::<Vec<_>>()
        };
        let click = |feed: &Feed, title: &str| {
            draw(feed, vec![Event::PointerGone]);
            let labels = draw(feed, vec![]);
            let pos = labels
                .iter()
                .find(|(s, _)| s == title)
                .unwrap_or_else(|| panic!("Missing {title} in {labels:?}"))
                .1;
            for pressed in [true, false] {
                draw(
                    feed,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
            labels
        };
        click(&feed, "Watch what happens");
        // Long walks can outlast the real-time test budget. Use the player's
        // skip control and still check the exact minute and words on arrival.
        wait(&mut feed, |f| f.view.speed == 100 || current(f).is_some_and(|t| t.steps.len() > 1));
        if feed.view.speed == 100 {
            click(&feed, "Skip walk");
        }
        wait(&mut feed, |f| current(f).is_some_and(|t| t.steps.len() > 1));
        assert_eq!(feed.view.minute, reference.state().clock.now);
        assert_eq!(feed.view.speed, 0);
        assert_eq!(current(&feed).unwrap().steps, expected.steps);
        for (i, line) in expected.said.iter().enumerate() {
            let labels = click(
                &feed,
                if i + 1 == expected.said.len() {
                    "See outcome"
                } else {
                    "Next line"
                },
            );
            assert!(labels.iter().any(|(s, _)| *s == line.text));
        }
        click(&feed, "Hear it again");
        click(&feed, "Close");
        wait(&mut feed, |f| current(f).is_none());
        assert_eq!((feed.view.speed, feed.view.resume_speed), (0, 10));
    }
}
