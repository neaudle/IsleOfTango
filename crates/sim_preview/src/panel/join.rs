//! Join in and the quick menu.
use crate::console::Keys as _;
use super::*;
use crate::bridge::{CupsCmd, RangeCmd, RodCmd, StoveCmd};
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
    v.join = pursuit.playable();
    v.inspect = !v.join;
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

fn join(v: &mut View, feed: &Feed, watch: &mut observer::Watch, pursuit: Pursuit, who: usize) {
    watch_activity(v, feed, watch, pursuit, who);
    match pursuit {
        Pursuit::Fishing => {
            let _ = feed.input.try_send(Cmd::Rod(RodCmd::Take(who)));
            let _ = feed.input.try_send(Cmd::Rod(RodCmd::Skip));
        }
        Pursuit::Range => {
            let _ = feed.input.try_send(Cmd::Range(RangeCmd::Take(who)));
            let _ = feed.input.try_send(Cmd::Range(RangeCmd::Skip));
        }
        Pursuit::Cooking => {
            let _ = feed.input.try_send(Cmd::Stove(StoveCmd::Take(who)));
        }
        Pursuit::Cups => {
            let _ = feed.input.try_send(Cmd::Cups(CupsCmd::Take(who)));
        }
        Pursuit::BoardGame => {
            v.join = false;
            let _ = feed.input.try_send(Cmd::Rate(60));
        }
        // A match is played in real time: ten minutes of it is ten minutes.
        Pursuit::FieldGame => {}
        Pursuit::Ring => {
            v.join = false;
            let _ = feed.input.try_send(Cmd::Rate(1));
        }
        Pursuit::Exercise | Pursuit::Conversation => {}
    }
}

fn activity_icon(pursuit: Pursuit) -> Icon {
    match pursuit {
        Pursuit::Fishing => Icon::Fish,
        Pursuit::Range => Icon::Target,
        Pursuit::Cooking => Icon::Pot,
        Pursuit::Cups => Icon::Die,
        Pursuit::BoardGame => Icon::Grid,
        Pursuit::FieldGame => Icon::Ball,
        Pursuit::Ring => Icon::Runner,
        Pursuit::Exercise => Icon::Runner,
        Pursuit::Conversation => Icon::Eye,
    }
}

fn available(feed: &Feed, i: usize) -> Option<Pursuit> {
    feed.view.pursuits.iter().find_map(|(p, people)| {
        (p.playable() && people.contains(&i)).then_some(*p)
    })
}

/// Use the same entry as the activity list, including its camera and handoff.
pub(super) fn resident(
    ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch, i: usize,
) {
    let Some(pursuit) = available(feed, i) else { return };
    let Some(title) = invitation_words(pursuit) else { return };
    let button = icons::action(ui, activity_icon(pursuit), title, Some(theme::ON_LAMP), Some(theme::LAMP));
    if button.on_hover_text(pursuit.blurb()).clicked() {
        watch.cinema = false;
        if pursuit == Pursuit::BoardGame {
            if watch.auto {
                watch_activity(v, feed, watch, pursuit, i);
            }
            if let Some(game) = feed.view.table_game {
                let _ = feed.input.try_send(Cmd::JoinTable(game.started));
            }
        } else {
            join(v, feed, watch, pursuit, i);
        }
    }
}

/// What a player's hand is for in each kind of play.
fn invitation_words(pursuit: Pursuit) -> Option<&'static str> {
    Some(match pursuit {
        Pursuit::BoardGame => "Play tic-tac-toe",
        Pursuit::Range => "Take the bow",
        Pursuit::Cooking => "Take the spoon",
        Pursuit::Cups => "Play dice cups",
        Pursuit::Fishing => "Fish together",
        _ => return None,
    })
}

/// The pursuit this resident's wish could be helped along by (`sim_core::wishes`).
fn wished(feed: &Feed, who: usize) -> Option<Pursuit> {
    feed.view.wishes.get(who)?.as_ref()?.want.pursuit()
}

/// "Help Mako land the big one": what taking a hand means to someone who
/// has been wishing for exactly this.
fn help_words(pursuit: Pursuit, name: &str) -> Option<String> {
    Some(match pursuit {
        Pursuit::Fishing => format!("Help {name} land the big one"),
        Pursuit::Cups => format!("Help {name} win at dice cups"),
        Pursuit::Range => format!("Help {name} win at the range"),
        Pursuit::Cooking => format!("Help {name} cook one worth praising"),
        _ => return None,
    })
}

/// The one thing worth doing right now: something `prefer` is in the middle
/// of, else the first thing anyone on the island is doing that a visitor can
/// take a hand in.
pub(super) fn opportunity(feed: &Feed, prefer: Option<usize>) -> Option<(Pursuit, usize)> {
    if feed.view.seek.is_some() {
        return None;
    }
    let playable = |p: &Pursuit| p.playable() && invitation_words(*p).is_some();
    prefer
        .and_then(|who| available(feed, who).filter(playable).map(|p| (p, who)))
        // Somebody at the very thing they have been wishing for comes first.
        .or_else(|| {
            feed.view.pursuits.iter().filter(|(p, _)| playable(p)).find_map(|(p, people)| {
                people.iter().copied().find(|&who| wished(feed, who) == Some(*p)).map(|who| (*p, who))
            })
        })
        .or_else(|| {
            feed.view.pursuits.iter().find_map(|(p, people)| {
                people.first().filter(|_| playable(p)).map(|&who| (*p, who))
            })
        })
}

/// The lit button for [`opportunity`]: goes to whoever it is and takes a
/// hand. Returns whether there was anything to offer.
pub(super) fn offer(
    ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch, prefer: Option<usize>,
) -> bool {
    let Some((pursuit, who)) = opportunity(feed, prefer) else { return false };
    let Some(words) = invitation_words(pursuit) else { return false };
    let name = feed.data.people[who].name.split_whitespace().next().unwrap_or_default();
    let wish = (wished(feed, who) == Some(pursuit)).then(|| help_words(pursuit, name)).flatten();
    let title = match wish {
        Some(help) => help,
        None if prefer == Some(who) => words.to_owned(),
        None => format!("{words} with {name}"),
    };
    let button = icons::action(ui, activity_icon(pursuit), &title, Some(theme::ON_LAMP), Some(theme::LAMP));
    if button.on_hover_text(pursuit.blurb()).clicked() {
        watch.cinema = false;
        if pursuit == Pursuit::BoardGame {
            watch_activity(v, feed, watch, pursuit, who);
            if let Some(game) = feed.view.table_game {
                let _ = feed.input.try_send(Cmd::JoinTable(game.started));
            }
        } else {
            join(v, feed, watch, pursuit, who);
        }
    }
    true
}

/// A follower can enter play from the scene even with the inspector closed.
pub(super) fn invitation(
    ctx: &egui::Context, v: &mut View, feed: &Feed, watch: &mut observer::Watch,
    project: impl Fn(Vec3) -> Option<Pos2>,
) {
    let i = v.selected;
    if !v.follow || v.reading_width > 0. || v.join || v.menu.is_some()
        || v.ferry.is_some() || v.embodiment.is_some() || available(feed, i).is_none()
    {
        return;
    }
    let Some(at) = project(location(feed, i)) else { return };
    if !ctx.available_rect().contains(at) { return; }
    egui::Area::new(egui::Id::new(("join at feet", i)))
        .movable(false)
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(at + egui::vec2(0., 26.))
        .constrain_to(ctx.available_rect())
        .show(ctx, |ui| resident(ui, v, feed, watch, i));
}

fn elapsed(minutes: u64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// A search follows the player even if the activity list was closed.
pub(super) fn found(v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    if let Some((serial, pursuit, who)) = feed.view.found
        && serial != v.found_seen
    {
        v.found_seen = serial;
        watch_activity(v, feed, watch, pursuit, who);
    }
}

pub(super) fn leave(feed: &Feed) {
    let f = &feed.view;
    let cmd = if f.seek.is_some() {
        Cmd::Rate(0)
    } else if f.table_hand.is_some() {
        Cmd::LeaveTable
    } else if let Some(i) = f.fishing.hand {
        Cmd::Rod(RodCmd::Drop(i))
    } else if f.range.hand.is_some() {
        Cmd::Range(RangeCmd::Drop)
    } else if f.stove.hand.is_some() {
        Cmd::Stove(StoveCmd::Drop)
    } else if f.cups.hand.is_some() {
        Cmd::Cups(CupsCmd::Drop)
    } else {
        return;
    };
    let _ = feed.input.try_send(cmd);
}

pub(super) fn read(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let f = &feed.view;
    let active = f.table_hand.or(f.fishing.hand).or(f.range.hand).or(f.stove.hand).or(f.cups.hand);
    egui::ScrollArea::vertical().id_salt(active).show(ui, |ui| {
        if let Some(i) = active {
            if f.table_hand.is_some() {
                board(ui, v, feed, i);
            } else if f.fishing.hand.is_some() {
                crate::rod::section(ui, feed, i, v, watch);
            } else if f.range.hand.is_some() {
                crate::throwing::section(ui, feed, i);
            } else if f.stove.hand.is_some() {
                crate::cooking::section(ui, feed, i);
            } else {
                crate::dice::section(ui, feed, i);
            }
            return;
        }
        if f.seek.is_none() && !f.salt_stops.is_empty() {
            ui.label(theme::headline("Your delivery bot"));
            // Lit unless something to take a hand in is lit further down.
            let quiet = opportunity(feed, None).is_some();
            let drive = if quiet { crate::console::Key::new("Drive delivery bot") } else { theme::primary("Drive delivery bot") };
            if ui.add(drive).clicked() {
                v.rover.requested = true;
            }
            ui.weak("Lantern Bay · carry salt to the shops, or a hot plate to someone who missed a meal");
            if !f.rover_favors.is_empty() || !f.rover_meals.is_empty() {
                ui.collapsing("People you’ve helped", |ui| {
                    let mut fed: Vec<_> = f.rover_meals.iter().collect();
                    fed.sort_by_key(|r| std::cmp::Reverse(r.delivery));
                    for r in fed {
                        let name = &feed.data.people[r.who].name;
                        let dish = sim_core::kitchen::dish_name(&feed.data, r.dish);
                        if ui.link(format!("{name} · {dish} × {}", r.meals)).clicked() {
                            v.join = false;
                            finder::apply(v, feed, watch, finder::Target::Resident(r.who), finder::Action::Follow);
                        }
                    }
                    let mut recent: Vec<_> = f.rover_favors.iter().collect();
                    recent.sort_by_key(|r| std::cmp::Reverse(r.delivery));
                    for r in recent {
                        let name = &feed.data.people[r.who].name;
                        let place = &feed.data.rooms[r.station].name;
                        if ui.link(format!("{name} · {place} × {}", r.runs)).clicked() {
                            v.join = false;
                            finder::apply(v, feed, watch, finder::Target::Resident(r.who), finder::Action::Follow);
                        }
                    }
                });
            }
            ui.add_space(8.);
        }
        if let Some(seek) = f.seek {
            ui.heading(seek.pursuit.name());
            let action = if seek.pursuit == Pursuit::Conversation {
                "Waiting for the first line"
            } else {
                "Looking for the next turn"
            };
            ui.label(format!("{action} · {} elapsed",
                elapsed(f.minute.saturating_sub(seek.since))));
            if icons::button(ui, Icon::Pause, "Stop and pause here").clicked() {
                let _ = feed.input.try_send(Cmd::Rate(0));
            }
            return;
        }
        if let Some(p) = f.seek_failed {
            ui.colored_label(GOLD, format!("No luck after {} days · {}. Island paused.",
                crate::bridge::SEEK_DAYS, p.name()));
        }
        talk::listen_row(ui, v, feed, watch);
        // What is on right now comes first, under its own heading; the rest
        // are searches that run the island forward.
        let mut rows: Vec<_> = f.pursuits.iter().collect();
        rows.sort_by_key(|(_, people)| people.is_empty());
        let mut heading = None;
        for (pursuit, people) in rows {
            let live = !people.is_empty();
            if heading != Some(live) {
                heading = Some(live);
                ui.add_space(8.);
                ui.label(theme::headline(if live { "Happening now" } else { "Skip ahead to" }));
            }
            ui.horizontal_wrapped(|ui| {
                let side = ui.text_style_height(&egui::TextStyle::Button);
                let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
                let color = if people.is_empty() { ui.visuals().text_color() } else { MINT };
                ui.painter().extend(icons::shapes(activity_icon(*pursuit), rect, color));
                ui.strong(pursuit.name()).on_hover_text(pursuit.blurb());
                if people.is_empty() {
                    let label = if pursuit.playable() { "Skip to play" } else { "Skip to watch" };
                    if icons::button(ui, Icon::Skip, label)
                        .on_hover_text("Run the island until someone starts, up to three days").clicked()
                    {
                        let _ = feed.input.try_send(Cmd::Seek(*pursuit));
                    }
                }
            });
            if *pursuit == Pursuit::FieldGame && let Some(tape) = &f.last_match {
                replay::button(ui, tape);
            }
            if people.is_empty() {
                if *pursuit == Pursuit::BoardGame
                    && let Some(g) = f.table_game
                {
                    use sim_core::table_game::TableStatus;
                    let (title, detail) = crate::table_game::caption(&feed.data, g);
                    ui.weak(match g.status {
                        TableStatus::Waiting => format!("{detail} · {} left", elapsed(g.deadline.saturating_sub(f.minute))),
                        TableStatus::Unfinished => detail,
                        _ => title,
                    });
                } else if *pursuit == Pursuit::FieldGame && let Some(g) = f.field_game {
                    let (title, detail) = crate::field_game::caption(feed, g);
                    ui.weak(if g.phase == sim_core::field_game::FieldPhase::Gathering { detail } else { title });
                }
            } else if *pursuit == Pursuit::BoardGame {
                if let Some(g) = f.table_game {
                    ui.horizontal_wrapped(|ui| {
                        if icons::tinted(ui, Icon::Spirit, "Join game", MINT).clicked() {
                            let _ = feed.input.try_send(Cmd::JoinTable(g.started));
                        }
                        if icons::button(ui, Icon::Eye, "Watch").on_hover_text("Follow the match at 60× · four seconds per turn").clicked() {
                            join(v, feed, watch, *pursuit, people[0]);
                        }
                    });
                    let (title, detail) = crate::table_game::caption(&feed.data, g);
                    ui.label(title);
                    ui.weak(detail);
                }
            } else if *pursuit == Pursuit::FieldGame && let Some(g) = f.field_game {
                ui.horizontal_wrapped(|ui| {
                    if icons::button(ui, Icon::Eye, "Watch").on_hover_text("Watch the match as it is played").clicked() {
                        join(v, feed, watch, *pursuit, people[0]);
                    }
                    ui.label(crate::field_game::caption(feed, g).0);
                });
            } else if *pursuit == Pursuit::Exercise {
                use sim_core::exercise::Exercise;
                // One watch button per run leaves room for other outings.
                let mut outings = people.iter().filter_map(|&who| {
                    let pose = &f.poses[who];
                    let name = &feed.data.people[who].name;
                    let label = match pose.exercise? {
                        Exercise::Run => {
                            if let Some(j) = pose.partner.filter(|&j| {
                                f.poses[j].partner == Some(who)
                                    && f.poses[j].exercise == Some(Exercise::Run)
                            }) {
                                if j < who {
                                    return None;
                                }
                                format!("{name} and {} · ridge run", feed.data.people[j].name)
                            } else {
                                format!("{name} · ridge run")
                            }
                        }
                        Exercise::Workout => format!("{name} · squats"),
                    };
                    Some((who, label))
                });
                for (who, label) in outings.by_ref().take(4) {
                    ui.horizontal_wrapped(|ui| {
                        if icons::button(ui, Icon::Eye, "Watch").clicked() {
                            join(v, feed, watch, *pursuit, who);
                        }
                        ui.label(label);
                    });
                }
                let more = outings.count();
                if more > 0 {
                    ui.weak(format!("and {more} more"));
                }
            } else {
                ui.horizontal_wrapped(|ui| {
                    for &who in people.iter().take(4) {
                        let (verb, icon) = if pursuit.playable() { ("Join", Icon::Spirit) } else { ("Watch", Icon::Eye) };
                        let text = format!("{verb} {}", feed.data.people[who].name);
                        // Something to take a hand in is lit; watching is quiet.
                        let button = if pursuit.playable() {
                            icons::action(ui, icon, &text, Some(theme::ON_LAMP), Some(theme::LAMP))
                        } else {
                            icons::button(ui, icon, &text)
                        };
                        if button.on_hover_text(pursuit.blurb()).clicked()
                        {
                            join(v, feed, watch, *pursuit, who);
                        }
                    }
                    if people.len() > 4 {
                        ui.weak(format!("and {} more", people.len() - 4));
                    }
                });
            }
            ui.add_space(3.);
        }
        ui.add_space(10.);
        let mut steady = f.steady;
        if theme::tick(ui, &mut steady, "Lend everyone a steady hand")
            .on_hover_text("Help residents fish, cook and aim when they play by themselves").changed()
        {
            let _ = feed.input.try_send(Cmd::Steady(steady));
        }
    });
}

fn board(ui: &mut egui::Ui, v: &mut View, feed: &Feed, who: usize) {
    use sim_core::table_game::TableStatus;
    let Some(g) = feed.view.table_game else { return };
    let side = usize::from(g.players[1] == Some(who));
    let marks = ["X", "O"];
    let colors = [MINT, GOLD];
    let playing = g.status == TableStatus::Playing;
    ui.heading("Café · Tic-tac-toe");
    for (seat, id) in g.players.into_iter().enumerate() {
        if let Some(i) = id {
            let you = if i == who { "  (you)" } else { "" };
            ui.colored_label(colors[seat], format!("{}   {}{you}", marks[seat], feed.data.people[i].name));
        }
    }
    ui.add_space(8.);
    if playing {
        ui.strong(format!("Your turn · Click an empty square to place {}", marks[side]));
        ui.weak("Three in a row wins. The island pauses for your move.");
    } else {
        let (title, detail) = crate::table_game::caption(&feed.data, g);
        ui.strong(title);
        ui.weak(detail);
    }
    ui.add_space(8.);
    let size = ((ui.available_width() - 20.) / 3.).clamp(32., 90.);
    egui::Grid::new("café board").spacing([5., 5.]).show(ui, |ui| {
        for (cell, owner) in g.board.into_iter().enumerate() {
            let win = matches!(g.status, TableStatus::Won { line, .. } if line.contains(&cell));
            let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(size),
                if playing && owner.is_none() { egui::Sense::click() } else { egui::Sense::hover() });
            let preview = playing && owner.is_none() && response.hovered();
            let fill = if win { theme::MADDER }
                else if preview { theme::HOVER }
                else { theme::RAISED };
            ui.painter().rect_filled(rect, 6., fill);
            if let Some(mark) = owner.or(preview.then_some(side)) {
                let color = colors[mark].gamma_multiply(if preview { 0.45 } else { 1. });
                let stroke = egui::Stroke::new(size * 0.06, color);
                let r = rect.shrink(size * 0.25);
                if mark == 0 {
                    ui.painter().line_segment([r.left_top(), r.right_bottom()], stroke);
                    ui.painter().line_segment([r.right_top(), r.left_bottom()], stroke);
                } else {
                    ui.painter().circle_stroke(rect.center(), r.width() / 2., stroke);
                }
                if g.last_move == Some(cell) {
                    ui.painter().circle_filled(rect.right_top() + egui::vec2(-9., 9.), 3., color);
                }
            }
            if response.clicked() {
                let _ = feed.input.try_send(Cmd::Square(g, cell));
            }
            if cell % 3 == 2 { ui.end_row(); }
        }
    });
    ui.add_space(10.);
    if ui.key(if playing { "Hand back and watch" } else { "Continue" }).clicked() {
        v.join = false;
        leave(feed);
        if playing {
            let _ = feed.input.try_send(Cmd::Rate(60));
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Shape};
    use std::time::{Duration, Instant};

    enum Entry {
        Dock,
        Scene,
        Story,
    }

    #[test]
    fn cafe_click_from_dock_to_first_move() {
        play_cafe(Entry::Dock);
    }

    #[test]
    fn cafe_click_from_scene_to_first_move() {
        play_cafe(Entry::Scene);
    }

    #[test]
    fn cafe_click_from_story_to_first_move() {
        play_cafe(Entry::Story);
    }

    fn play_cafe(entry: Entry) {
        let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        for m in 1..=4320 {
            sim.advance(m);
            if let Some(g) = sim.table_game() {
                if g.status == sim_core::table_game::TableStatus::Waiting {
                    assert!(sim.pursuing(Pursuit::BoardGame).is_empty());
                } else if g.status == sim_core::table_game::TableStatus::Playing {
                    break;
                }
            }
        }
        let minute = sim.state().clock.now;
        let mut feed = Feed::from_sim(42, sim, minute);
        let ctx = egui::Context::default();
        let mut v = View::default();
        let mut watch = observer::Watch::default();
        let player = feed.view.table_game.unwrap().players[0].unwrap();
        match entry {
            Entry::Dock => v.join = true,
            Entry::Scene => {
                v.selected = player;
                v.follow = true;
            }
            Entry::Story => {
                v.quiet_ui = true;
                watch.auto = true;
                watch.cinema = true;
            }
        }
        let title = if v.join { "Join game" } else { "Play tic-tac-toe" };
        let mut dock = reading::Dock::default();
        let mut render = |feed: &mut Feed, events: Vec<Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1024., 768.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                if watch.cinema {
                    egui::TopBottomPanel::bottom("story").show(ctx, |ui| {
                        resident(ui, &mut v, feed, &mut watch, player);
                    });
                    return;
                }
                found(&mut v, feed, &mut watch);
                dock.show(ctx, &mut v, feed, &mut watch, None, None, |_| None);
                invitation(ctx, &mut v, feed, &mut watch, |_| Some(pos2(500., 340.)));
            }).shapes
        };
        let click = |pos| [true, false].map(|pressed| vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
            },
        ]);
        let wait = |feed: &mut Feed, ready: fn(&crate::bridge::Frame) -> bool| {
            let start = Instant::now();
            while !ready(&feed.view) {
                assert!(start.elapsed() < Duration::from_secs(3));
                std::thread::sleep(Duration::from_millis(5));
                feed.refresh();
            }
        };
        render(&mut feed, vec![]);
        let join = render(&mut feed, vec![]).into_iter().find_map(|s| match s.shape {
            Shape::Text(t) if t.galley.text() == title => Some(t.visual_bounding_rect().center()),
            _ => None,
        }).expect("live café invitation");
        for events in click(join) {
            render(&mut feed, events);
        }
        wait(&mut feed, |f| f.table_hand.is_some());
        assert_eq!(feed.view.minute, minute);
        render(&mut feed, vec![Event::PointerGone]);
        let cells: Vec<_> = render(&mut feed, vec![]).into_iter().filter_map(|s| match s.shape {
            Shape::Rect(r) if r.fill == theme::RAISED => Some(r.rect.center()),
            _ => None,
        }).collect();
        assert_eq!(cells.len(), 9);
        for events in click(cells[4]) {
            render(&mut feed, events);
        }
        wait(&mut feed, |f| f.table_game.unwrap().board[4] == Some(0));
        assert_eq!(feed.view.table_game.unwrap().board.iter().flatten().count(), 2);
        let close = render(&mut feed, vec![]).into_iter().find_map(|s| match s.shape {
            Shape::Text(t) if t.galley.text() == "Close" => Some(t.visual_bounding_rect().center()),
            _ => None,
        }).unwrap();
        for events in click(close) {
            render(&mut feed, events);
        }
        render(&mut feed, vec![]);
        wait(&mut feed, |f| f.table_hand.is_none());
        if matches!(entry, Entry::Story) {
            assert!(!watch.auto && !watch.cinema);
            assert!(v.follow && v.selected == player);
        }
    }
}
