//! Two ways in: the list of things to drop in on, and the quick menu.
//!
//! "Join in" lists what residents do that is worth finding
//! (`sim_core::pursuits`). When someone is at one, a button goes to them,
//! and where the observer can take a hand it is taken at once. When nobody
//! is, the island can be run on until someone starts.
//!
//! Escape opens the quick menu, which pauses the island while it is open.
use super::*;
use crate::bridge::{CupsCmd, RangeCmd, RodCmd, StoveCmd};
use sim_core::pursuits::Pursuit;

/// The quick menu while it is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuickMenu {
    /// The island was running when the menu opened, and resumes with it.
    pub resume: bool,
    /// The list of controls is unfolded.
    pub controls: bool,
}

/// Opens the quick menu and pauses the island.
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

pub(super) fn button(ui: &mut egui::Ui, v: &mut View) {
    ui.toggle_value(&mut v.join, RichText::new("Join in").color(GOLD).strong())
        .on_hover_text(
            "Things residents are doing that you can drop in on: fish with someone's rod, \
             throw at the range, season and mind a pot, bluff at the dice cups, or just watch",
        );
}

/// Goes to a resident at a pursuit and, where there is a hand to take,
/// takes it.
fn join(v: &mut View, feed: &Feed, watch: &mut observer::Watch, pursuit: Pursuit, who: usize) {
    crate::navigation::go(
        v,
        feed,
        watch,
        crate::navigation::Destination::Follow(who, None),
        crate::navigation::Source::WatchActivity,
    );
    v.quiet_ui = false;
    v.inspect = true;
    match pursuit {
        Pursuit::Fishing => {
            let _ = feed.input.try_send(Cmd::Rod(RodCmd::Take(who)));
        }
        Pursuit::Range => {
            let _ = feed.input.try_send(Cmd::Range(RangeCmd::Take(who)));
        }
        Pursuit::Cooking => {
            let _ = feed.input.try_send(Cmd::Stove(StoveCmd::Take(who)));
        }
        Pursuit::Cups => {
            let _ = feed.input.try_send(Cmd::Cups(CupsCmd::Take(who)));
        }
        _ => {}
    }
}

fn elapsed(minutes: u64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// What the observer holds or has just been taken to, in one line.
fn status(feed: &Feed) -> Option<String> {
    let (d, f) = (&feed.data, &feed.view);
    let first = |i: usize| d.people[i].name.split(' ').next().unwrap_or("").to_string();
    if let Some(i) = f.fishing.hand {
        return Some(format!("You have {}'s rod.", first(i)));
    }
    if let Some(i) = f.range.hand {
        return Some(format!("You have {}'s throws at the range.", first(i)));
    }
    if let Some(i) = f.stove.hand {
        return Some(format!("You have {}'s spoon at the stove.", first(i)));
    }
    if let Some(i) = f.cups.hand {
        return Some(format!("You have {}'s dice cup at the Beer Hall.", first(i)));
    }
    None
}

/// The "Join in" window, and the camera's move to whoever a search found.
pub(super) fn show(ctx: &egui::Context, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let (d, f) = (&feed.data, &feed.view);
    if let Some((serial, _, who)) = f.found
        && serial != v.found_seen
    {
        v.found_seen = serial;
        crate::navigation::go(
            v,
            feed,
            watch,
            crate::navigation::Destination::Follow(who, None),
            crate::navigation::Source::WatchActivity,
        );
        v.quiet_ui = false;
        v.inspect = true;
    }
    if !v.join {
        return;
    }
    let mut open = true;
    egui::Window::new("Join in")
        .open(&mut open)
        .default_width(360.)
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12., 86.))
        .show(ctx, |ui| {
            ui.weak(
                "Residents do these in their own time. Drop in on one, take a hand where you \
                 can, and leave whenever you like: they carry on by themselves.",
            );
            if let Some(seek) = f.seek {
                ui.separator();
                ui.colored_label(
                    GOLD,
                    format!(
                        "Running the island until someone starts: {}. {} gone by.",
                        seek.pursuit.name().to_lowercase(),
                        elapsed(f.minute.saturating_sub(seek.since))
                    ),
                );
                if ui.button("Stop looking").clicked() {
                    let _ = feed.input.try_send(Cmd::Rate(0));
                }
            } else if let Some(pursuit) = f.seek_failed {
                ui.separator();
                ui.colored_label(
                    GOLD,
                    format!(
                        "Nobody got around to {} in {} days. The island is paused.",
                        pursuit.name().to_lowercase(),
                        crate::bridge::SEEK_DAYS
                    ),
                );
            } else if let Some(line) = status(feed) {
                ui.separator();
                ui.colored_label(GOLD, line);
            }
            ui.separator();
            let mut steady = f.steady;
            if ui
                .checkbox(&mut steady, "Lend everyone a steady hand")
                .on_hover_text(
                    "Help without taking over. While this is on, residents season and mind \
                     their pots, strike, reel and throw with a surer hand of their own. \
                     Nothing is guaranteed, and what happens is still theirs. Off, the \
                     island is left entirely to itself",
                )
                .changed()
            {
                let _ = feed.input.try_send(Cmd::Steady(steady));
            }
            if f.steady {
                ui.weak("Residents' own hands are surer at the stove, the rod and the range.");
            }
            for (pursuit, people) in &f.pursuits {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.strong(pursuit.name());
                    if pursuit.playable() {
                        ui.label(RichText::new("you can play").small().color(MINT));
                    }
                });
                ui.weak(pursuit.blurb());
                if people.is_empty() {
                    ui.horizontal(|ui| {
                        ui.weak("Nobody just now.");
                        if f.seek.is_none()
                            && ui
                                .button("Skip ahead to the next one")
                                .on_hover_text(
                                    "Run the island flat out until a resident starts this of \
                                     their own accord, then go to them",
                                )
                                .clicked()
                        {
                            let _ = feed.input.try_send(Cmd::Seek(*pursuit));
                        }
                    });
                    continue;
                }
                ui.horizontal_wrapped(|ui| {
                    for &who in people.iter().take(4) {
                        let Some(person) = d.people.get(who) else {
                            continue;
                        };
                        let verb = if pursuit.playable() { "Join" } else { "Watch" };
                        if ui
                            .button(format!("{verb} {}", person.name))
                            .on_hover_text(format!("{} {}", person.name, pursuit.doing()))
                            .clicked()
                        {
                            join(v, feed, watch, *pursuit, who);
                        }
                    }
                    if people.len() > 4 {
                        ui.weak(format!("and {} more", people.len() - 4));
                    }
                });
            }
        });
    v.join &= open;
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
    .rect_filled(screen, 0., C::from_rgba_unmultiplied(6, 14, 18, 150));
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
                if ui
                    .add(big("Join in..."))
                    .on_hover_text("Things residents are doing that you can drop in on")
                    .clicked()
                {
                    v.join = true;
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
