// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pause menu.

use super::*;

pub(super) fn menu_panel(ctx: &egui::Context, play: &mut Play) {
    egui::Area::new(egui::Id::new("menu")).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        case().show(ui, |ui| {
            ui.set_width(430.0);
            ui.label(RichText::new("ISLE OF TANGO").font(mono(24.0)).color(GLOW));
            ui.label(RichText::new("paused").font(mono(13.0)).color(DIM));
            ui.add_space(10.0);
            let button = |ui: &mut egui::Ui, text: &str| {
                let button = ui.add(egui::Button::new(RichText::new(text).font(mono(15.0)).color(CASE)).fill(GLOW));
                rail::mark(ui, &button);
                button.clicked()
            };
            if let Some(games) = &play.games {
                let Some(current) = &play.slot else { return };
                let mut choice = None;
                let back = button(ui, "BACK");
                ui.add_space(8.0);
                if current.protected {
                    ui.colored_label(AMBER, "Save protected · Switching leaves unsaved changes behind.");
                } else {
                    ui.label(format!("Switching saves Game {} first.", current.number));
                }
                ui.label("A new game leaves your other saves available here.");
                if button(ui, "NEW GAME") {
                    choice = Some(None);
                }
                egui::ScrollArea::vertical().max_height(ctx.content_rect().height() * 0.45).show(ui, |ui| {
                    for (n, age) in games {
                        if button(ui, &format!("CONTINUE GAME {n}   {age}")) {
                            choice = Some(Some(*n));
                        }
                    }
                });
                if back {
                    play.games = None;
                } else if let Some(number) = choice {
                    play.change_game(number);
                }
                return;
            }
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
                ("hold CTRL + mouse", "click or drag dash switches"),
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
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 205.0).max(100.0)).show(ui, |ui| {
                for (keys, what) in if play.pad.active { &pad[..] } else { &keys[..] } {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{:<20}", play.pad.print(keys))).font(mono(14.0)).color(GLOW));
                        ui.label(RichText::new(play.pad.print(what)).font(mono(14.0)).color(DIM));
                    });
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if button(ui, "RESUME") {
                    play.panel = Panel::None;
                    play.paused = false;
                }
                if button(ui, "SAVE") {
                    play.save();
                }
                if button(ui, "LOAD") {
                    play.load(false);
                }
                if button(ui, "SAVE & QUIT") && play.save() {
                    play.quit = true;
                }
                if let Some(slot) = &play.slot && button(ui, "GAMES") {
                    match slot.games() {
                        Ok(games) => play.games = Some(games),
                        Err(e) => play.storage_error = Some(format!("COULD NOT LIST GAMES: {e}")),
                    }
                }
            });
            ui.horizontal(|ui| {
                if let Some(slot) = &play.slot {
                    ui.label(RichText::new(format!("GAME {}  ·  GAMES to start fresh or switch", slot.number)).font(mono(13.0)).color(DIM));
                }
            });
            if play.storage_error.is_some() && button(ui, "QUIT UNSAVED") {
                play.quit = true;
            }
        });
    });
}

