//! The top bar, grouped by what the observer wants to do.
//!
//! The first row always carries the layout switch, Back, Forward and the clock with
//! pause and speed, so they stay on screen however narrow the window is: the
//! row wraps, it never hides them. The second row groups the rest by intent:
//! Find (get somewhere), Watch (live and recent activity) and Inspect (a
//! person, place or road). Camera, lighting and debug switches sit in the
//! View menu so they don't compete with the observer's main actions.
use super::*;

fn layout_switch(ui: &mut egui::Ui, v: &mut View) {
    // Switching never moves the camera, so it isn't a navigation stop and
    // Back keeps whatever history was already there.
    if ui
        .selectable_label(v.quiet_ui, "Watch")
        .on_hover_text("Give the world more space and follow the island's stories")
        .clicked()
    {
        set_watch_layout(v, true);
    }
    if ui
        .selectable_label(!v.quiet_ui, "Inspect")
        .on_hover_text(
            "Show the full controls and the Inspector for the selected resident or place",
        )
        .clicked()
    {
        set_watch_layout(v, false);
    }
}

fn group(ui: &mut egui::Ui, name: &str) {
    ui.separator();
    ui.label(RichText::new(name).small().color(MINT));
}

fn pause_button(ui: &mut egui::Ui, feed: &Feed) {
    let active = feed.view.speed != 0;
    if ui
        .button(if active { "Pause" } else { "Resume" })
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

/// One control that shows the current speed and opens every choice, plus the
/// single-minute step that used to sit beside them.
fn speed_menu(ui: &mut egui::Ui, feed: &Feed) {
    let speed = feed.view.speed;
    ui.menu_button(format!("Speed · {}", rate_text(speed)), |ui| {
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
    .response
    .on_hover_text("Simulation speed (keys 1 to 9)");
}

fn play_stories(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    if watch.auto {
        if ui.button("Stop tour").on_hover_text("Keep this view and let the island run").clicked() {
            watch.stop_tour(v);
        }
    } else if ui.button(RichText::new("Play stories").color(MINT).strong())
        .on_hover_text("Follow live events and everyday life. Starts time at 10× if paused. Back returns to your view.")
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

fn watch_now_menu(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    ui.menu_button("Watch now", |ui| {
        if let Some(target) = observer::watch_now::links(ui, feed) {
            crate::navigation::go(
                v,
                feed,
                watch,
                finder::destination(target, finder::Action::Follow),
                crate::navigation::Source::WatchActivity,
            );
            ui.close();
        }
    });
}

/// The compact Watch layout: one row that still reaches Find, the chart and
/// Island life without switching layouts.
pub(super) fn watch_bar(
    ui: &mut egui::Ui,
    v: &mut View,
    feed: &Feed,
    watch: &mut crate::observer::Watch,
    feedback: &mut feedback::Feedback,
    flight: &mut crate::free_camera::Flight,
) {
    let f = &feed.view;
    ui.horizontal_wrapped(|ui| {
        layout_switch(ui, v);
        view_history_buttons(ui, v, feed, watch);
        ui.separator();
        ui.strong(calendar(f.minute));
        play_stories(ui, v, feed, watch);
        pause_button(ui, feed);
        speed_menu(ui, feed);
        run_until::menu(ui, feed, v, watch);
        ui.weak("?")
            .on_hover_text(RichText::new(shortcut_help()).monospace());
        group(ui, "FIND");
        finder::button(ui, v);
        chart_button(ui, v, feed, watch);
        group(ui, "WATCH");
        join::button(ui, v);
        watch_now_menu(ui, v, feed, watch);
        watch.island_life_button(ui);
        ui.toggle_value(&mut v.conversation_cues, "Speech");
        feedback_button(ui, feedback);
        ambience_toggle(ui, v);
        if v.embodiment.is_some() {
            crate::spirit::toolbar(ui, v, feed, watch);
        } else {
            free_camera_button(ui, flight);
        }
    });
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

/// Switches to the free camera and back, as C does.
fn free_camera_button(ui: &mut egui::Ui, flight: &mut crate::free_camera::Flight) {
    let flying = flight.active();
    if ui
        .selectable_label(
            flying,
            if flying {
                "Overhead (C)"
            } else {
                "Free camera (C)"
            },
        )
        .on_hover_text(
            "Fly the view yourself (C). WASD move, Space rises, Ctrl sinks, \
             hold right mouse to look (L keeps looking), P saves a photo. \
             C returns, Esc opens the quick menu.",
        )
        .clicked()
    {
        flight.request = Some(!flying);
    }
}

/// The full Inspect layout.
pub(super) fn inspect_bar(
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
        layout_switch(ui, v);
        view_history_buttons(ui, v, feed, watch);
        ui.separator();
        ui.strong(calendar(f.minute));
        ui.label(format!(
            "{} C   {}{}",
            f.weather.celsius,
            why::wind_label(f.weather.wind_kmh, f.bulletin_kmh),
            if f.weather.fog { "   fog" } else { "" }
        ));
        play_stories(ui, v, feed, watch);
        pause_button(ui, feed);
        speed_menu(ui, feed);
        run_until::menu(ui, feed, v, watch);
        ui.weak("?")
            .on_hover_text(RichText::new(shortcut_help()).monospace());
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("FIND").small().color(MINT));
        finder::button(ui, v);
        go_to_menu(ui, v, feed, watch, arrivals);
        chart_button(ui, v, feed, watch);

        group(ui, "WATCH");
        join::button(ui, v);
        watch_now_menu(ui, v, feed, watch);
        busiest_menu(ui, v, feed);
        watch.island_life_button(ui);
        ui.toggle_value(&mut watch.news, "News")
            .on_hover_text("What is happening on the island now");
        ui.toggle_value(&mut watch.chronicle.open, "Chronicle")
            .on_hover_text("The island's history by season, week and day");
        ui.toggle_value(&mut watch.list_open, "Watchlist");
        ui.toggle_value(&mut watch.pip, "Follow view")
            .on_hover_text("A small camera that stays on the selected resident");

        group(ui, "INSPECT");
        ui.toggle_value(&mut v.inspect, "Inspector")
            .on_hover_text("The selected resident or place (F follows and inspects)");
        ui.toggle_value(&mut v.roads, "Roads")
            .on_hover_text("Road wear and worn trails; hover a section to inspect it");

        ui.separator();
        if v.embodiment.is_some() {
            crate::spirit::toolbar(ui, v, feed, watch);
        } else {
            free_camera_button(ui, flight);
        }
        view_menu(ui, v, feed, watch);
        feedback_button(ui, feedback);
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
            v.harbor();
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

/// Jump to what is happening now: the room with the most people doing each
/// thing, read from the kernel's current poses.
fn busiest_menu(ui: &mut egui::Ui, v: &mut View, feed: &Feed) {
    let (d, f) = (&feed.data, &feed.view);
    ui.menu_button("Busiest now", |ui| {
        ui.weak(format!("{} residents on the island", f.poses.len()));
        for (label, acts) in [
            ("Gathering", &[Act::Personal, Act::Talk][..]),
            ("Working", &[Act::Work, Act::Assist][..]),
            ("Eating", &[Act::Eat][..]),
        ] {
            let mut count = vec![0usize; d.rooms.len()];
            for a in &f.poses {
                if acts.contains(&a.act) {
                    count[a.room] += 1;
                }
            }
            let best = (0..count.len())
                .max_by_key(|&j| count[j])
                .filter(|&j| count[j] > 0);
            let text = match best {
                Some(j) => format!("{label} · {} at {}", count[j], d.rooms[j].name),
                None => format!("{label} · nobody now"),
            };
            if ui
                .add_enabled(best.is_some(), egui::Button::new(text))
                .on_hover_text("Frame the room where most residents are doing this now")
                .clicked()
                && let Some(j) = best
            {
                open_room(v, feed, j, Some(40.));
                ui.close();
            }
        }
    })
    .response
    .on_hover_text("Frame the busiest place for gathering, work or meals");
}

/// Low-use camera, lighting and debug switches.
fn view_menu(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let f = &feed.view;
    ui.menu_button("View", |ui| {
        ui.horizontal(|ui| {
            ui.label("Floor");
            ui.selectable_value(&mut v.floor, 0, "Ground")
                .on_hover_text("Hide upper storeys and their roofs");
            ui.selectable_value(&mut v.floor, 1, "Upper");
        });
        ambience_toggle(ui, v);
        ui.checkbox(&mut v.conversation_cues, "Speech");
        ui.checkbox(&mut v.roofs, "Roofs");
        ui.checkbox(&mut v.cut, "Cutaway").on_hover_text(
            "Open the inspected building. Story tours can open the building they are showing.",
        );
        ui.toggle_value(&mut v.atmosphere, "World light")
            .on_hover_text("Use simulated daylight and fog; turn off for constant survey lighting");
        ui.horizontal(|ui| {
            ui.label("Camera");
            // These go through the navigation history so Back undoes them.
            if ui.button("Top").clicked() {
                crate::navigation::jump(v, watch, |v, watch| {
                    watch.stop_tour(v);
                    v.release_follow();
                    v.tilt = 1.57;
                    v.yaw = 0.;
                });
            }
            if ui.button("Iso").clicked() {
                crate::navigation::jump(v, watch, |v, watch| {
                    watch.stop_tour(v);
                    v.release_follow();
                    v.tilt = 0.72;
                    v.yaw = -0.785;
                });
            }
        });
        ui.separator();
        ui.menu_button("Diagnostics", |ui| {
            ui.weak(format!(
                "{:.0} fps   {:.1}x achieved   {:.1} us per simulated minute",
                v.fps, f.achieved, f.cost
            ));
            ui.toggle_value(&mut v.history, "Event log");
            ui.separator();
            ui.label("Overlays");
            for (j, name) in [
                "Navigation",
                "Walkable floors",
                "Room bounds + IDs",
                "Portals",
                "Destinations",
                "Planned paths",
                "Conversations",
                "Reservations",
                "Names",
                "Relationships",
                "Activity",
                "Room temperatures",
            ]
            .iter()
            .enumerate()
            {
                ui.checkbox(&mut v.options[j], *name);
            }
            ui.weak("Collision, sensory ranges and spatial partitions are not modeled.");
        });
    })
    .response
    .on_hover_text("Floors, roofs, lighting, camera angle and diagnostics");
}
