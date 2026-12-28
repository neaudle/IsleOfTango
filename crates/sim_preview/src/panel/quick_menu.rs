//! The quick menu, and going to whoever a search for an activity found.
use super::*;
use sim_core::pursuits::Pursuit;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuickMenu {
    /// The island was running when the menu opened, and resumes with it.
    pub resume: bool,
    /// The list of controls is unfolded.
    pub controls: bool,
}

pub fn open_menu(v: &mut View, feed: &Feed) {
    let running = feed.view.speed != 0;
    if running {
        let _ = feed.input.try_send(Cmd::Rate(0));
    }
    v.menu = Some(QuickMenu { resume: running, controls: false });
}

/// Closes the quick menu; the island goes on if the menu stopped it.
pub fn close_menu(v: &mut View, feed: &Feed) {
    if let Some(menu) = v.menu.take()
        && menu.resume
        && feed.view.speed == 0
    {
        let _ = feed.input.try_send(Cmd::Rate(feed.view.resume_speed));
    }
}

pub(super) fn watch_activity(v: &mut View, feed: &Feed, watch: &mut observer::Watch, pursuit: Pursuit, who: usize) {
    if pursuit == Pursuit::FieldGame && let Some(game) = &feed.view.field_game {
        watch.soccer(v, feed, game);
        return;
    }
    crate::navigation::go(
        v,
        feed,
        watch,
        crate::navigation::Destination::Follow(who, None),
        crate::navigation::Source::WatchActivity,
    );
    v.quiet_ui = false;
    v.inspect = true;
    if pursuit == Pursuit::Conversation {
        v.atlas = false;
        v.inspect = false;
        v.conversation_cues = true;
    }
    if pursuit == Pursuit::Ring && let Some(ring) = feed.view.ring {
        focus(v, crate::ring::middle(&feed.data, ring.room), 13.);
        v.inspect = false;
    }
}

/// A search ends on whoever it found.
pub(super) fn found(v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    if let Some((serial, pursuit, who)) = feed.view.found
        && serial != v.found_seen
    {
        v.found_seen = serial;
        watch_activity(v, feed, watch, pursuit, who);
    }
}

/// The quick menu: Escape opens it and pauses, Escape again goes back.
pub(super) fn menu(
    ctx: &egui::Context,
    v: &mut View,
    feed: &Feed,
    flight: &mut crate::free_camera::Flight,
) {
    let Some(mut state) = v.menu else {
        return;
    };
    let screen = ctx.content_rect();
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new("quick menu shade"),
    ))
    .rect_filled(screen, 0., theme::NIGHT.gamma_multiply(0.6));
    let mut close = false;
    egui::Window::new("Paused")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0., 0.))
        .show(ctx, |ui| {
            ui.set_width(if state.controls { 520. } else { 300. });
            ui.vertical_centered_justified(|ui| {
                ui.label(RichText::new("ISLE OF TANGO").color(MINT).strong());
                ui.weak(format!("Paused · {}", calendar(feed.view.minute)));
                ui.add_space(6.);
                let big = |text: &str| {
                    egui::Button::new(RichText::new(text).size(16.)).min_size(egui::vec2(0., 30.))
                };
                if ui.add(big("Resume (Esc)")).clicked() {
                    close = true;
                }
                if v.embodiment.is_none() {
                    let flying = flight.active();
                    if ui
                        .add(big(if flying {
                            "Switch to the overhead map (C)"
                        } else {
                            "Switch to the free camera (C)"
                        }))
                        .clicked()
                    {
                        flight.request = Some(!flying);
                        close = true;
                    }
                }
                if ui
                    .add(big(if state.controls { "Hide controls" } else { "Controls" }))
                    .clicked()
                {
                    state.controls = !state.controls;
                }
                if v.saves.enabled && ui.add(big("Save / Load   (F5)")).clicked() {
                    crate::saves::open(v, feed);
                }
                if ui.add(big("Quit")).clicked() {
                    v.quit = true;
                }
            });
            if state.controls {
                ui.separator();
                egui::ScrollArea::vertical().max_height(360.).show(ui, |ui| {
                    egui::Grid::new("quick menu controls")
                        .num_columns(2)
                        .spacing([14., 4.])
                        .show(ui, |ui| {
                            for (key, meaning) in SHORTCUTS {
                                ui.label(RichText::new(*key).color(GOLD));
                                ui.add(egui::Label::new(*meaning).wrap());
                                ui.end_row();
                            }
                        });
                });
            }
        });
    if v.menu.is_some() {
        v.menu = Some(state);
    }
    if close {
        close_menu(v, feed);
    }
}
