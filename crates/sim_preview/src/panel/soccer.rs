//! The score and camera controls stay together below play.
use super::*;

pub(super) fn strip(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let Some(game) = feed.view.field_game else { return };
    let (score, detail) = crate::field_game::caption(feed, game);
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(MINT, if game.after_school { "After-school soccer" } else { "Tango TV  /  Soccer" });
        ui.label(theme::headline(score));
        if ui.key(if feed.view.speed == 0 { "Resume" } else { "Pause" }).clicked() {
            let _ = feed.input.try_send(feed.view.pause_or_resume());
        }
        if let Some(camera) = &mut watch.soccer {
            let wide = camera.wide();
            if ui.key(if wide { "Follow ball" } else { "Whole pitch" }).clicked() {
                camera.angle(v, !wide);
            }
        }
        if ui.key("Stories").clicked() {
            watch.play_stories(v, feed);
        }
        if ui.key("Leave").clicked() {
            watch.stop_tour(v);
            v.quiet_ui = false;
        }
    });
    ui.horizontal(|ui| {
        ui.menu_button("Players", |ui| {
            ui.label("Follow a player on and off the pitch");
            use sim_core::field_game::FieldPhase;
            let picked = matches!(game.phase, FieldPhase::Play | FieldPhase::Finished);
            for (side, color) in [GOLD, BLUE].into_iter().enumerate() {
                if picked {
                    ui.colored_label(color, format!("{} · {}", sim_core::field_game::SIDES[side], game.play.count(side as u8)));
                } else if side == 0 {
                    ui.colored_label(MINT, "Kick-about · no sides");
                } else {
                    break;
                }
                for (slot, &who) in game.players.iter().enumerate() {
                    let Some(who) = who.filter(|_| !picked || game.side(slot) == side) else { continue };
                    let name = &feed.data.people[who].name;
                    let role = if picked && game.play.keeper(slot) {
                        Some("keeper")
                    } else {
                        crate::field_game::habit(&game, slot)
                    };
                    let label = role.map_or_else(|| name.clone(), |role| format!("{name} · {role}"));
                    if ui.button(label).clicked() {
                        watch.tune(v, feed, who);
                        ui.close();
                    }
                }
            }
            if let Some((who, _)) = game.waiting {
                ui.label(format!("{} · waiting to come on", feed.data.people[who].name));
            }
            for &(adult, child, _) in game.touchline.iter().flatten() {
                let label = format!("{} watching {}", feed.data.people[adult].name, feed.data.people[child].name);
                if ui.button(label).clicked() {
                    watch.tune(v, feed, adult);
                    ui.close();
                }
            }
        });
        ui.add(egui::Label::new(detail).truncate());
    });
}

#[test]
fn soccer_from_tv_through_kickoff_and_back() {
    use egui::{Event, PointerButton, Shape};
    use std::time::{Duration, Instant};
    let mut feed = Feed::at(5, 600);
    let mut v = View::default();
    let mut watch = observer::Watch::default();
    watch.play_stories(&mut v, &feed);
    watch.cinema = true;
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let start = Instant::now();
    let click = |label: &str, feed: &Feed, watch: &mut observer::Watch, v: &mut View| {
        let mut draw = |events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(800., 600.))),
                events,
                ..default()
            };
            ctx.run(input, |ctx| {
                watch_strip(ctx, "Hill path", "", watch, v, feed);
            }).shapes.into_iter().filter_map(|s| match s.shape {
                Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect().center())),
                _ => None,
            }).collect::<std::collections::HashMap<_, _>>()
        };
        draw(vec![]);
        let strip = draw(vec![]);
        let pos = *strip.get(label).unwrap_or_else(|| panic!("missing {label}: {strip:?}"));
        assert!(pos.x < 800. && pos.y < 600.);
        for pressed in [true, false] {
            draw(vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: default(),
            }]);
        }
    };
    click("Skip to soccer", &feed, &mut watch, &mut v);
    assert!(!watch.cinema);
    while feed.view.found.is_none() {
        assert!(start.elapsed() < Duration::from_secs(30) && feed.view.seek_failed.is_none());
        std::thread::sleep(Duration::from_millis(5));
        feed.refresh();
    }
    quick_menu::found(&mut v, &feed, &mut watch);
    assert!(watch.cinema && watch.auto && v.quiet_ui);
    assert_eq!(feed.view.speed, 1);
    let close = v.zoom;
    click("Whole pitch", &feed, &mut watch, &mut v);
    assert!(v.zoom > close);
    click("Follow ball", &feed, &mut watch, &mut v);
    assert_eq!(v.zoom, close);
    click("Players", &feed, &mut watch, &mut v);
    let game = feed.view.field_game.unwrap();
    let slot = (0..game.players.len()).find(|&i| game.play.keeper(i)).unwrap();
    let who = game.players[slot].unwrap();
    click(&format!("{} · keeper", feed.data.people[who].name), &feed, &mut watch, &mut v);
    assert!(v.follow && v.selected == who && watch.soccer.is_none());
    click("Soccer live", &feed, &mut watch, &mut v);
    click("Leave", &feed, &mut watch, &mut v);
    assert!(!watch.auto && !v.quiet_ui && watch.soccer.is_none());
    click("Soccer live", &feed, &mut watch, &mut v);
    assert!(watch.soccer.is_some());
    click("Stories", &feed, &mut watch, &mut v);
    assert!(watch.auto && watch.soccer.is_none());
}
