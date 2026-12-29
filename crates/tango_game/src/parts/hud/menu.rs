// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The menu, down the left of the picture: the title screen while the
//! island gets on with its day, and the pause while it stands still. Its
//! choices are strips of the same embossed tape as the labels on the rover.

use super::*;
use crate::play::{Exit, Page};
use crate::settings::Settings;
use crate::storage::island_time;

const RED: Color32 = Color32::from_rgb(196, 58, 44);
const LEFT: f32 = 56.0;
const WIDTH: f32 = 520.0;

pub(super) fn menu_panel(ctx: &egui::Context, play: &mut Play) {
    shade(ctx, matches!(play.page, Page::Controls));
    // Decided while drawing, done once the page is no longer being read.
    let mut act: Option<Box<dyn FnOnce(&mut Play)>> = None;
    egui::Area::new(egui::Id::new("menu")).order(egui::Order::Foreground).anchor(Align2::LEFT_CENTER, [LEFT, 0.0]).show(ctx, |ui| {
        ui.set_width(WIDTH.min(ctx.content_rect().width() - LEFT * 2.0));
        ui.spacing_mut().item_spacing = V2::new(12.0, 9.0);
        // The hand starts over on every page.
        ui.push_id(std::mem::discriminant(&play.page), |ui| match &play.page {
            Page::Top => top(ui, play, &mut act),
            Page::Games(games) => {
                heading(ui, "SAVED GAMES");
                if games.is_empty() {
                    note(ui, "None yet.");
                }
                let playing = play.slot.as_ref().filter(|_| !play.title).map(|s| s.number);
                egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 260.0).max(90.0)).show(ui, |ui| {
                    // Room for the ring round the first and last.
                    ui.add_space(4.0);
                    for (k, game) in games.iter().enumerate() {
                        let n = game.number;
                        ui.horizontal(|ui| {
                            if strip(ui, &format!("GAME {n}")) {
                                act = Some(Box::new(move |play| play.depart(Exit::Game(Some(n)))));
                            }
                            note(ui, &game.about());
                            if playing == Some(n) {
                                note(ui, "\u{b7}  playing");
                            } else if small(ui, "DELETE") {
                                act = Some(Box::new(move |play| {
                                    if let Page::Games(mut games) = std::mem::take(&mut play.page) {
                                        play.page = Page::Deleting(games.swap_remove(k));
                                    }
                                }));
                            }
                        });
                    }
                    ui.add_space(4.0);
                });
                if strip(ui, "NEW GAME") {
                    act = Some(Box::new(|play| play.depart(Exit::Game(None))));
                }
                back(ui, &mut act);
            }
            Page::Deleting(game) => {
                let n = game.number;
                heading(ui, &format!("DELETE GAME {n}?"));
                note(ui, &game.about());
                note(ui, "This journey cannot be brought back.");
                if strip(ui, "KEEP IT") {
                    act = Some(Box::new(Play::back));
                }
                if strip(ui, "DELETE") {
                    act = Some(Box::new(move |play| play.delete_game(n)));
                }
            }
            Page::Settings => {
                heading(ui, "SETTINGS");
                let mut s = play.settings;
                settings(ui, &mut s);
                if s != play.settings {
                    act = Some(Box::new(move |play| play.set(s)));
                }
                back(ui, &mut act);
            }
            Page::Controls => {
                heading(ui, "CONTROLS");
                controls_list(ui, play);
                back(ui, &mut act);
            }
            Page::Leaving(to) => leaving(ui, play, *to, &mut act),
        });
    });
    if let Some(act) = act {
        act(play);
    }
}

type Act = Option<Box<dyn FnOnce(&mut Play)>>;

fn top(ui: &mut egui::Ui, play: &Play, act: &mut Act) {
    let turn_to = |act: &mut Act, page: fn() -> Page| *act = Some(Box::new(move |play: &mut Play| play.page = page()));
    if play.title {
        tiles(ui, "ISLE OF", 30.0, PAPER, INK);
        tiles(ui, "TANGO", 74.0, RED, Color32::from_rgb(250, 240, 220));
        ui.add_space(14.0);
        if let Some(slot) = &play.slot && (play.saved.is_some() || slot.protected) {
            let n = slot.number;
            ui.horizontal(|ui| {
                if strip(ui, "CONTINUE") {
                    *act = Some(Box::new(move |play| play.go(Exit::Game(Some(n)))));
                }
                if let Some(clock) = play.saved {
                    note(ui, &format!("game {n}  \u{b7}  {}", island_time(clock)));
                }
            });
        }
        if strip(ui, "NEW GAME") {
            *act = Some(Box::new(|play| play.go(Exit::Game(None))));
        }
    } else {
        heading(ui, "PAUSED");
        if let Some(slot) = &play.slot {
            note(ui, &format!("game {}  \u{b7}  {}", slot.number, clock_text(play).to_lowercase()));
        }
        ui.add_space(6.0);
        if strip(ui, "RESUME") {
            *act = Some(Box::new(Play::back));
        }
        if strip(ui, "SAVE") {
            *act = Some(Box::new(|play| { play.save(); }));
        }
    }
    if play.slot.is_some() && strip(ui, "LOAD") {
        *act = Some(Box::new(Play::list_games));
    }
    if strip(ui, "SETTINGS") {
        turn_to(act, || Page::Settings);
    }
    if strip(ui, "CONTROLS") {
        turn_to(act, || Page::Controls);
    }
    if !play.title && strip(ui, "MAIN MENU") {
        *act = Some(Box::new(|play| play.depart(Exit::Title)));
    }
    if strip(ui, "QUIT") {
        *act = Some(Box::new(|play| play.depart(Exit::Quit)));
    }
}

fn settings(ui: &mut egui::Ui, s: &mut Settings) {
    ui.horizontal(|ui| {
        if strip(ui, if s.autosave { "AUTOSAVE: ON" } else { "AUTOSAVE: OFF" }) {
            s.autosave = !s.autosave;
        }
        note(ui, if s.autosave { "leaving a game saves it" } else { "you are asked before leaving" });
    });
    if strip(ui, if s.fullscreen { "SCREEN: FULL" } else { "SCREEN: WINDOW" }) {
        s.fullscreen = !s.fullscreen;
    }
    ui.horizontal(|ui| {
        if strip(ui, "LOOK SLOWER") {
            s.turn_speed(false);
        }
        if strip(ui, "FASTER") {
            s.turn_speed(true);
        }
        note(ui, &format!("{:.0}%", s.look_speed * 100.0));
    });
    if strip(ui, if s.inverted { "LOOK UP/DOWN: FLIPPED" } else { "LOOK UP/DOWN: NORMAL" }) {
        s.inverted = !s.inverted;
    }
}

fn leaving(ui: &mut egui::Ui, play: &Play, to: Exit, act: &mut Act) {
    let revert = play.reverting(to);
    heading(ui, if revert { "GO BACK TO THE LAST SAVE?" } else { "SAVE FIRST?" });
    note(ui, &match play.saved {
        Some(clock) if island_time(clock) == island_time(play.game.clock) => "Last saved moments ago.".into(),
        Some(clock) => format!("Last saved on {}. It is {} now.", island_time(clock), island_time(play.game.clock)),
        None => "This journey has not been saved yet.".into(),
    });
    let (verb, plain) = match to {
        Exit::Quit => ("SAVE AND QUIT", "QUIT WITHOUT SAVING"),
        _ if revert => ("", "GO BACK TO IT"),
        _ => ("SAVE AND LEAVE", "LEAVE WITHOUT SAVING"),
    };
    if !revert && strip(ui, verb) {
        *act = Some(Box::new(move |play| {
            if play.save() {
                play.go(to);
            }
        }));
    }
    if revert && strip(ui, "KEEP PLAYING") {
        *act = Some(Box::new(|play| {
            play.page = Page::Top;
            play.back();
        }));
    }
    if strip(ui, plain) {
        *act = Some(Box::new(move |play| play.go(to)));
    }
    if !revert {
        back(ui, act);
    }
}

fn back(ui: &mut egui::Ui, act: &mut Act) {
    ui.add_space(6.0);
    if strip(ui, "BACK") {
        *act = Some(Box::new(Play::back));
    }
}

fn controls_list(ui: &mut egui::Ui, play: &Play) {
    let pad = [
        ("{RT} / {LT}", "go / brake and reverse"),
        ("LEFT STICK", "steer"),
        ("RIGHT STICK", "look, or aim the arm"),
        ("{RB}", "hold speed, then {LB} slower {RB} faster"),
        ("{A}", "claw: close / let go"),
        ("{B}", "handbrake, put away"),
        ("{X}", "inspect / close, hold + RS to point"),
        ("{Y}", "arm: pointer / by hand / away"),
        ("{LB} / {RB} with arm", "turn the claw, or run the boom"),
        ("{LB} / {RB} with a hold", "haul in / push off"),
        ("CLICK LEFT STICK", "chase / nose camera"),
        ("CLICK RIGHT STICK", "claw view, or orbit while aiming"),
        ("D-PAD LEFT / RIGHT", "choose one of the rover's switches"),
        ("D-PAD UP / DOWN", "throw it"),
        ("{VIEW}", "map"),
        ("{MENU}", "pause"),
    ];
    let keys = [
        ("W A S D / arrows", "drive"),
        ("SHIFT", "hold speed / release"),
        ("− / + or mouse sides", "adjust held speed"),
        ("SPACE", "handbrake"),
        ("hold CTRL + mouse", "speed dial and switches"),
        ("Y", "drive / crawl / boost"),
        ("O", "dash: drive / trail / quiet"),
        ("B", "tyres: road / soft ground"),
        ("H", "headlamps until dawn or dusk"),
        ("1", "mouse: look / move arm"),
        ("middle click", "claw view in chase camera"),
        ("Q", "pointer assist / manual arm / look"),
        ("R / F", "boom out / in"),
        ("Z / X", "turn claw left / right"),
        ("click / right click", "close / open the claw"),
        ("E / G", "screen dial: hello, thanks, ?"),
        ("A D A / W S W / H H", "parked: wiggle hello, nod, flash lamps"),
        ("T (hold)", "right the rover"),
        ("BACKSPACE (hold)", "call for recovery"),
        ("S, then ENTER", "back up to a sled to hitch it / let it go"),
        ("V / C", "mounted / free camera"),
        ("J", "mounted camera damping"),
        ("K", "wipe mounted camera"),
        ("ALT + mouse", "hold view"),
        ("Scroll or Mac pinch", "zoom"),
        ("I", "inspect / close, hold + mouse to point"),
        ("N", "Cinema Tango: watch the island"),
        ("M / L", "map / logbook    Shift+M mini map"),
        ("P", "pause"),
        ("F6 / F9", "save / load"),
    ];
    // Whichever the player has in their hands.
    let room = (ui.ctx().content_rect().height() - 210.0).max(100.0);
    egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for (keys, what) in if play.pad.active { &pad[..] } else { &keys[..] } {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{:<21}", play.pad.print(keys))).font(mono(14.0)).color(PAPER));
                ui.label(RichText::new(play.pad.print(what)).font(mono(14.0)).color(EMBOSS.gamma_multiply(0.9)));
            });
        }
    });
}

/// Dusk down the left of the picture, for the words to be read against. A
/// page full of them needs it to reach further.
fn shade(ctx: &egui::Context, full: bool) {
    let screen = ctx.content_rect();
    let right = if full { LEFT + WIDTH * 2.0 } else { (LEFT + WIDTH * 1.35).min(screen.width()) };
    let mut mesh = egui::Mesh::default();
    const FALL: [u8; 9] = [205, 200, 186, 163, 132, 94, 52, 16, 0];
    for (k, dark) in FALL.into_iter().enumerate() {
        let x = right * k as f32 / (FALL.len() - 1) as f32;
        for y in [screen.top(), screen.bottom()] {
            mesh.colored_vertex(Pos2::new(screen.left() + x, y), Color32::from_rgba_unmultiplied(8, 11, 12, dark));
        }
    }
    for k in (0..FALL.len() as u32 - 1).map(|k| k * 2) {
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 2, k + 3);
    }
    ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("menu-shade"))).add(mesh);
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).font(mono(26.0)).color(PAPER));
}

fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).font(mono(14.0)).color(EMBOSS.gamma_multiply(0.8)));
}

fn strip(ui: &mut egui::Ui, text: &str) -> bool {
    label(ui, text, 19.0)
}

fn small(ui: &mut egui::Ui, text: &str) -> bool {
    label(ui, text, 13.0)
}

/// A strip of embossed tape that can be pressed. Pointed at, it lifts
/// towards the hand and shows its pale side.
fn label(ui: &mut egui::Ui, text: &str, size: f32) -> bool {
    let words = ui.painter().layout_no_wrap(text.to_owned(), mono(size), Color32::PLACEHOLDER);
    const LIFT: f32 = 7.0;
    let size_of = words.size() + V2::new(size * 1.5, size * 0.75);
    let (rect, button) = ui.allocate_exact_size(size_of + V2::new(LIFT, 0.0), egui::Sense::click());
    let rect = egui::Rect::from_min_size(rect.min, size_of);
    let lit = button.hovered() || ui.memory(|m| m.has_focus(button.id));
    let lift = ui.ctx().animate_bool_with_time(button.id, lit, 0.09);
    let rect = rect.translate(V2::new(LIFT * lift, 0.0));
    rail::mark_at(ui, &button, rect);
    let (paper, ink) = if lit { (EMBOSS, TAPE) } else { (TAPE, EMBOSS) };
    // Snipped off by hand: no two ends alike.
    let snip = |k: usize| (scatter(text, k) - 0.5) * size * 0.3;
    let outline = |by: V2| vec![
        rect.left_top() + by + V2::new(snip(0), 0.0),
        rect.right_top() + by + V2::new(snip(1), 0.0),
        rect.right_bottom() + by + V2::new(snip(2), 0.0),
        rect.left_bottom() + by + V2::new(snip(3), 0.0),
    ];
    let p = ui.painter();
    p.add(egui::Shape::convex_polygon(outline(V2::new(2.0, 3.0) * (1.0 + lift)), Color32::from_black_alpha(110), Stroke::NONE));
    p.add(egui::Shape::convex_polygon(outline(V2::ZERO), paper, Stroke::NONE));
    p.galley(rect.center() - words.size() * 0.5, words, ink);
    button.clicked()
}

/// A word in letters cut out and stuck up one at a time.
fn tiles(ui: &mut egui::Ui, word: &str, size: f32, paper: Color32, ink: Color32) {
    let tile = V2::new(size * 0.86, size * 1.12);
    let step = tile.x + size * 0.08;
    let (rect, _) = ui.allocate_exact_size(V2::new(step * word.chars().count() as f32, tile.y + size * 0.12), egui::Sense::hover());
    let p = ui.painter();
    for (k, letter) in word.chars().enumerate().filter(|(_, c)| *c != ' ') {
        let angle = (scatter(word, k) - 0.5) * 0.15;
        let turn = egui::emath::Rot2::from_angle(angle);
        let middle = Pos2::new(rect.left() + step * (k as f32 + 0.5), rect.center().y + (scatter(word, k + 9) - 0.5) * size * 0.1);
        let outline = |by: f32| [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
            .map(|(x, y)| middle + turn * V2::new(x * tile.x, y * tile.y) + V2::splat(by)).to_vec();
        p.add(egui::Shape::convex_polygon(outline(size * 0.06), Color32::from_black_alpha(110), Stroke::NONE));
        p.add(egui::Shape::convex_polygon(outline(0.0), paper, Stroke::NONE));
        let galley = p.layout_no_wrap(letter.to_string(), mono(size), ink);
        let at = middle - turn * (galley.size() * 0.5);
        p.add(egui::epaint::TextShape::new(at, galley, ink).with_angle(angle));
    }
}

/// 0 to 1, always the same for the same word and place.
fn scatter(word: &str, k: usize) -> f32 {
    let mix = word.bytes().fold(k as u32 * 977 + 13, |h, b| (h ^ u32::from(b)).wrapping_mul(16_777_619));
    ((mix ^ (mix >> 15)).wrapping_mul(2_246_822_519) >> 16) as f32 / 65535.0
}
