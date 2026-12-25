//! Shared controls for the island and the story tour.
use super::*;

fn pause_button(ui: &mut egui::Ui, feed: &Feed) {
    let active = feed.view.speed != 0;
    let (icon, label) = if active { (Icon::Pause, "Pause") } else { (Icon::Play, "Resume") };
    if icons::only(ui, icon, false, label)
        .on_hover_text(if active {
            "Pause the island and cancel any automatic run (T)".to_owned()
        } else {
            format!("Resume at {} (T)", rate_text(feed.view.resume_speed))
        })
        .clicked()
    {
        let _ = feed.input.try_send(feed.view.pause_or_resume());
    }
}

fn speed_menu(ui: &mut egui::Ui, feed: &Feed) {
    let speed = feed.view.speed;
    let menu = ui.menu_button(icons::pad(rate_text(speed)), |ui| {
        for (_, n) in SPEED_KEYS {
            if ui.selectable_label(n == speed, rate_text(n)).clicked() {
                let _ = feed.input.try_send(Cmd::Rate(n));
                ui.close();
            }
        }
        ui.separator();
        if ui
            .button("Step one minute")
            .on_hover_text("Advance one simulated minute (Right arrow)")
            .clicked()
        {
            let _ = feed.input.try_send(Cmd::Step);
        }
    })
    .response;
    icons::mark(ui, &menu, Icon::Speed, false, None);
    menu.on_hover_text("Simulation speed (keys 1 to 9)");
}

fn play_stories(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    if watch.auto {
        if ui.button("Stop tour").on_hover_text("Keep this view and let the island run").clicked() {
            watch.stop_tour(v);
        }
    } else if icons::button(ui, Icon::Lamp, "Play stories")
        .on_hover_text("The camera follows live events and everyday life. Starts time at 10× if paused. Back returns to your view.")
        .clicked() {
        watch.play_stories(v, feed);
    }
}

fn feedback_button(ui: &mut egui::Ui, feedback: &mut feedback::Feedback) {
    if ui
        .button("Feedback")
        .on_hover_text("Save a private note about this moment")
        .clicked()
    {
        feedback.open();
    }
}

fn ambience_toggle(_ui: &mut egui::Ui, _v: &mut View) {
    #[cfg(target_os = "macos")]
    {
        _ui.checkbox(&mut _v.ambience, "Island ambience")
            .on_hover_text("Wind, water and nearby actions. Fades out above 10× speed.");
        if _v.ambience {
            _ui.add(egui::Slider::new(&mut _v.ambience_gain, 0. ..=1.).text("Volume"));
        }
    }
}

fn camera_controls(ui: &mut egui::Ui, v: &mut View, flight: &mut crate::free_camera::Flight) {
    if v.embodiment.is_none() {
        let flying = flight.active();
        if icons::only(ui, Icon::Gull, flying, "Free camera")
            .on_hover_text(if flying {
                "Free camera: return to the previous view (C)"
            } else {
                "Free camera: fly with WASD, Space and Ctrl. Hold right mouse to look. (C)"
            })
            .clicked()
        {
            flight.request = Some(!flying);
        }
    }
    icons::switch(ui, &mut v.roofs, Icon::Roof, "Roofs", "show roofs except on the open building");
    icons::switch(ui, &mut v.cut, Icon::Cutaway, "Cutaway", "hide the roof and near walls of the selected building");
    icons::switch(ui, &mut v.show_upper, Icon::Stairs, "Upper floor", "turn off to see only the ground floor");
}

pub(super) fn bar(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut crate::observer::Watch,
    feedback: &mut feedback::Feedback,
    arrivals: Option<&crate::landmark::Arrivals>,
    flight: &mut crate::free_camera::Flight,
) {
    let f = &feed.view;
    ui.horizontal_wrapped(|ui| {
        // The bar counts days the way the Chronicle does; the date, season
        // and weather are on hover.
        let date = calendar(f.minute);
        let clock = format!(
            "Day {} · {}",
            crate::chronicle::day_number(f.minute / crate::chronicle::DAY),
            time_of_day(f.minute),
        );
        ui.label(RichText::new(clock).color(theme::BRIGHT)).on_hover_text(format!(
            "{} · {}\n{} °C · {}{}",
            date.split(' ').next().unwrap_or_default(),
            date.rsplit(" · ").next().unwrap_or_default(),
            f.weather.celsius, why::wind_label(f.weather.wind_kmh, f.bulletin_kmh),
            if f.weather.fog { " · fog" } else { "" }
        ));
        pause_button(ui, feed);
        speed_menu(ui, feed);
        run_until::menu(ui, feed, v, watch);
        ui.separator();
        view_history_buttons(ui, v, feed, watch);
        finder::button(ui, v);
        chart_button(ui, v, feed, watch);
        ui.separator();
        join::button(ui, v);
        // The two things to read are one click away, never inside a menu.
        for (flag, icon, title, hint) in [
            (&mut watch.chronicle.open, Icon::Book, "Chronicle", "Finished stories, diaries and island history"),
            (&mut watch.news, Icon::News, "News", "What is happening on the island now"),
        ] {
            if icons::toggle(ui, *flag, icon, title).on_hover_text(hint).clicked() {
                *flag = !*flag;
                v.quiet_ui = false;
            }
        }
        play_stories(ui, v, feed, watch);
        let count = watch.marks.len() + watch.rooms.len();
        if count > 0 && ui.selectable_label(watch.list_open, format!("★ {count}"))
            .on_hover_text("Pinned people and places").clicked()
        {
            watch.list_open = !watch.list_open;
            v.quiet_ui = false;
        }
        ui.separator();
        camera_controls(ui, v, flight);
        view_menu(ui, v, feed, watch, arrivals, feedback);
        if v.embodiment.is_some() {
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
            let button = ui.button(&town.name);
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
    arrivals: Option<&crate::landmark::Arrivals>, feedback: &mut feedback::Feedback) {
    let menu = ui.menu_button(icons::pad("View"), |ui| {
        go_to_menu(ui, v, feed, watch, arrivals);
        ui.checkbox(&mut watch.pip, "Follow view").on_hover_text("Keep a second camera on the selected resident");
        ui.separator();
        ambience_toggle(ui, v);
        ui.checkbox(&mut v.conversation_cues, "Speech");
        if ui.button("Reset camera angle").clicked() {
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
        feedback_button(ui, feedback);
    })
    .response;
    icons::mark(ui, &menu, Icon::Eye, false, None);
    menu.on_hover_text("Destinations, display settings, controls and feedback");
}
