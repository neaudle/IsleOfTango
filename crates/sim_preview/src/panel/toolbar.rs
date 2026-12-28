//! Shared controls for the island and the story tour.
use crate::console::Keys as _;
use super::*;


fn ambience_toggle(_ui: &mut egui::Ui, _v: &mut View) {
    #[cfg(target_os = "macos")]
    {
        theme::tick(_ui, &mut _v.ambience, "Island ambience")
            .on_hover_text("Wind, water and nearby actions. Fades out above 10× speed.");
        if _v.ambience {
            _ui.add(egui::Slider::new(&mut _v.ambience_gain, 0. ..=1.).text("Volume"));
        }
    }
}

fn menu_beside<'a>(r: &'a egui::Response) -> egui::Popup<'a> {
    egui::Popup::menu(r).align(egui::RectAlign::RIGHT_START).gap(8.)
}

/// The day and the hour at the head of the rail; the date, season and
/// weather open beside it.
fn clock(ui: &mut egui::Ui, feed: &Feed) {
    let f = &feed.view;
    let day = format!("Day {}", crate::chronicle::day_number(f.minute / crate::chronicle::DAY));
    let (rect, r) = ui.allocate_exact_size(egui::vec2(icons::RAIL, 50.), egui::Sense::hover());
    ui.painter().text(rect.center_top(), egui::Align2::CENTER_TOP, &day, egui::FontId::proportional(11.5), theme::FADED);
    // The hour on falling cards, like a station clock.
    let cards = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.top() + 17.), egui::pos2(rect.right(), rect.bottom() - 4.));
    crate::console::flap_clock(ui, egui::Id::new("rail clock"), cards, &time_of_day(f.minute));
    if r.hovered() {
        let date = calendar(f.minute);
        icons::flyout(
            ui.ctx(),
            rect,
            &format!("{} · {}", date.split(' ').next().unwrap_or_default(), date.rsplit(" · ").next().unwrap_or_default()),
            &format!(
                "{day} · {} °C · {}{}",
                f.weather.celsius,
                why::wind_label(f.weather.wind_kmh, f.bulletin_kmh),
                if f.weather.fog { " · fog" } else { "" }
            ),
            theme::BRIGHT,
        );
    }
}

fn time_controls(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let running = feed.view.speed != 0;
    let (icon, name, hint) = if running {
        (Icon::Pause, "Pause", "Pause the island and cancel any automatic run (T)".to_owned())
    } else {
        (Icon::Play, "Resume", format!("Resume at {} (T)", rate_text(feed.view.resume_speed)))
    };
    // Like the pause key of a tape deck: down and lit while the island is held.
    if icons::rail_button(ui, Some(icon), None, name, &hint, !running, true, None).clicked() {
        let _ = feed.input.try_send(feed.view.pause_or_resume());
    }

    let speed = feed.view.speed;
    // Paused is the latched Resume key above; the dial keeps the rate.
    let shown = if speed == 0 { feed.view.resume_speed } else { speed };
    let stop = SPEED_KEYS.iter().position(|(_, n)| *n == shown);
    let ctx = ui.ctx().clone();
    let r = icons::rail_key(
        ui, Some(&rate_text(shown)), "Speed", "Simulation speed (keys 1 to 9, or turn it with the mouse wheel)", false, true, None,
        |p, rect, ink| {
            crate::console::dial(&ctx, p, egui::Id::new("speed dial"), rect.expand(2.5).translate(egui::vec2(0., 1.)), SPEED_KEYS.len(), stop.unwrap_or(0), running && stop.is_some(), ink);
            true
        },
    );
    // The wheel turns the dial a stop at a time.
    if r.hovered() && running {
        let turn = ui.input(|i| i.raw_scroll_delta.y);
        let at = stop.unwrap_or(0) as i32;
        let to = (at + turn.signum() as i32).clamp(0, SPEED_KEYS.len() as i32 - 1);
        if turn != 0. && to != at {
            let _ = feed.input.try_send(Cmd::Rate(SPEED_KEYS[to as usize].1));
        }
    }
    menu_beside(&r).show(|ui| {
        for (_, n) in SPEED_KEYS {
            if ui.latch(n == speed, rate_text(n)).clicked() {
                let _ = feed.input.try_send(Cmd::Rate(n));
                ui.close();
            }
        }
        ui.separator();
        if ui.key("Step one minute").on_hover_text("Advance one simulated minute (Right arrow)").clicked() {
            let _ = feed.input.try_send(Cmd::Step);
        }
    });

    // A run in progress says what it waits for beside its own button.
    let status = run_until::status(feed);
    let busy = status.as_ref().is_some_and(|s| s.2);
    let hint = if busy { "Pause or choose a speed to cancel" } else { "Run the island flat out to a later moment, then pause" };
    let r = icons::rail(ui, Icon::Skip, "Skip ahead", hint, busy);
    if let Some((words, who, _)) = &status {
        if !r.hovered() {
            icons::flyout(ui.ctx(), r.rect, words, "", if busy { theme::LAMP } else { theme::GLASS });
        }
        if busy && r.clicked() && let Some(who) = *who {
            navigation::go(v, feed, watch, navigation::Destination::Follow(who, None), navigation::Source::WatchActivity);
        }
    }
    if !busy {
        menu_beside(&r).show(|ui| run_until::choices(ui, feed, v));
    }
}

fn travel_controls(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let can_go_back = v.embodiment.is_some() || !v.navigation.is_empty();
    if icons::rail_button(ui, Some(Icon::Back), None, "Back", "Previous view or panel (Backspace)", false, can_go_back, None).clicked() {
        crate::navigation::back(v, feed, watch);
    }
    if !v.forward.is_empty() && icons::rail(ui, Icon::Forward, "Forward", "Next view or panel (Shift+Backspace)", false).clicked() {
        crate::navigation::forward(v, feed, watch);
    }
    if icons::rail(ui, Icon::Find, "Find", "Find people, places, activities, services and objects (Ctrl/⌘+F)", v.finder.open).clicked() {
        finder::open(v);
    }
    let (icon, name) = if v.atlas { (Icon::Back, "Return") } else { (Icon::Map, "Map") };
    if icons::rail(ui, icon, name, "Island map / Return (M)", v.atlas).clicked() {
        toggle_overview(v, feed, watch);
    }
}

/// The things to do and read: one click each, never inside a menu.
fn story_controls(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    if icons::rail_button(
        ui, Some(Icon::Spirit), None, "Join in",
        "Play along with residents or watch them",
        v.join, true, (!v.join).then_some(GOLD),
    ).clicked() {
        v.join = !v.join;
    }
    if icons::rail(ui, Icon::Book, "Chronicle", "Finished stories, diaries and island history", watch.chronicle.open).clicked() {
        watch.chronicle.open = !watch.chronicle.open;
        v.quiet_ui = false;
    }
    if watch.auto {
        if icons::rail(ui, Icon::Lamp, "Tango TV", "Leave Tango TV and keep this view", true).clicked() {
            watch.stop_tour(v);
        }
    } else if icons::rail(
        ui, Icon::Lamp, "Tango TV",
        "Watch live stories or choose a replay. Starts time at 10× if paused. Back returns to your view.",
        false,
    ).clicked() {
        watch.play_stories(v, feed);
    }
    crate::wiki::rail(ui, v, feed);
    let count = watch.marks.len() + watch.rooms.len();
    if count > 0 && icons::rail_button(
        ui, None, None, &format!("★ {count}"), "Pinned people and places", watch.list_open, true, None,
    ).clicked() {
        watch.list_open = !watch.list_open;
        v.quiet_ui = false;
    }
}

/// The delivery bot: find it, drive it, leave it working or direct it.
fn bot_control(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    if feed.view.salt_stops.is_empty() {
        return;
    }
    let status = crate::rover::status(feed);
    let trouble = status.as_ref().is_some_and(|s| s.1);
    let hint = match &status {
        Some((text, _)) => format!("Your delivery bot · {text}"),
        None => "Your delivery bot: click to go to it, then drive it, direct it from above, or leave it working".to_string(),
    };
    let tint = if trouble { Some(theme::TROUBLE) } else { status.is_some().then_some(theme::GLASS) };
    let r = icons::rail_button(ui, Some(Icon::Bot), None, "Bot", &hint, v.rover.active, true, tint);
    // The click that opens the bot's menu also brings the camera to the bot.
    if r.clicked() {
        crate::rover::Rover::find(v, watch);
    }
    menu_beside(&r).show(|ui| {
        if crate::rover::menu(ui, v, feed, watch) {
            ui.close();
        }
    });
}

fn camera_controls(ui: &mut egui::Ui, v: &mut View, flight: &mut crate::free_camera::Flight) {
    if v.embodiment.is_none() {
        let flying = flight.active();
        let hint = if flying {
            "Return to the previous view (C)"
        } else {
            "Fly with WASD, Space and Ctrl. Hold right mouse to look. (C)"
        };
        if icons::rail(ui, Icon::Camera, "Free camera", hint, flying).clicked() {
            flight.request = Some(!flying);
        }
    }
    for (flag, icon, name, hint) in [
        (&mut v.roofs, Icon::Roof, "Roofs", "Show roofs except on the open building"),
        (&mut v.cut, Icon::Cutaway, "Cutaway", "Hide the roof and near walls of the selected building"),
        (&mut v.show_upper, Icon::Stairs, "Upper floor", "Turn off to see only the ground floor"),
    ] {
        if icons::rail(ui, icon, name, hint, *flag).clicked() {
            *flag = !*flag;
        }
    }
}

fn gap(ui: &mut egui::Ui) {
    // Space alone parts the groups: no rule to catch the eye.
    let roomy = ui.ctx().content_rect().height() >= 800.;
    ui.allocate_exact_size(egui::vec2(icons::RAIL, if roomy { 11. } else { 3. }), egui::Sense::hover());
}

/// The control rail down the left edge: large pictograms, top to bottom
/// time, travel, stories and camera. Words open beside a button on hover.
pub(super) fn bar(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut crate::observer::Watch,
    arrivals: Option<&crate::landmark::Arrivals>,
    flight: &mut crate::free_camera::Flight,
) {
    ui.spacing_mut().item_spacing = egui::vec2(0., 2.);
    ui.vertical(|ui| {
        clock(ui, feed);
        time_controls(ui, v, feed, watch);
        gap(ui);
        travel_controls(ui, v, feed, watch);
        gap(ui);
        story_controls(ui, v, feed, watch);
        bot_control(ui, v, feed, watch);
        gap(ui);
        camera_controls(ui, v, flight);
        let r = icons::rail(ui, Icon::Eye, "View", "Destinations, display settings, and controls", false);
        menu_beside(&r).show(|ui| view_menu(ui, v, feed, watch, arrivals));
        if v.embodiment.is_some() {
            gap(ui);
            crate::spirit::toolbar(ui, v, feed, watch);
        }
    });
}

/// Settlements, the harbor and the whole island. A settlement with an arrival
/// view frames its station first and the wider ground on a second pick.
fn go_to_menu(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut crate::observer::Watch,
    arrivals: Option<&crate::landmark::Arrivals>,
) {
    ui.menu_button("Go to", |ui| {
        for (id, town) in feed.data.settlements.iter().enumerate() {
            let arrival = arrivals.and_then(|a| a.0.get(id).copied().flatten());
            let button = ui.key(&town.name);
            let button = if arrival.is_some() {
                button.on_hover_text("Frame the station; pick again for the wider view")
            } else {
                button
            };
            if button.clicked() {
                crate::navigation::jump(v, watch, |v, _| {
                    frame_settlement(v, feed, arrivals, id);
                });
                ui.close();
            }
        }
        ui.separator();
        if ui
            .button("Harbor")
            .on_hover_text("Frame the Kettle Reach landing")
            .clicked()
        {
            crate::navigation::remember(v);
            watch.auto = false;
            v.harbor(feed);
            ui.close();
        }
        if ui
            .button("Whole island")
            .on_hover_text("Fly out to the whole island")
            .clicked()
        {
            crate::navigation::remember(v);
            watch.auto = false;
            v.island();
            ui.close();
        }
    })
    .response
    .on_hover_text("Fly to a settlement, the harbor or the whole island");
}

/// Low-use camera and scene switches.
fn view_menu(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch,
    arrivals: Option<&crate::landmark::Arrivals>) {
    go_to_menu(ui, v, feed, watch, arrivals);
    ui.separator();
    ambience_toggle(ui, v);
    theme::tick(ui, &mut v.conversation_cues, "Speech");
    if ui.key("Reset camera angle").clicked() {
        crate::navigation::jump(v, watch, |v, watch| {
            watch.stop_tour(v);
            v.release_follow();
            v.tilt = 0.72;
            v.yaw = -0.785;
        });
        ui.close();
    }
    ui.separator();
    ui.menu_button("Controls", |ui| { ui.label(RichText::new(shortcut_help()).monospace()); });
}
