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
            for (keys, what) in [
                ("W A S D / arrows", "drive"),
                ("SHIFT", "hold speed / release"),
                ("− / + or mouse sides", "adjust held speed"),
                ("SPACE", "handbrake"),
                ("Y", "drive / crawl / boost"),
                ("O", "dash: drive / trail / quiet"),
                ("B", "tyres: road / soft ground"),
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
                ("N", "Tango TV: watch the island"),
                ("M / L", "map / logbook    Shift+M mini map"),
                ("P", "pause"),
                ("F6 / F9", "save / load"),
            ] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{keys:<20}")).font(mono(14.0)).color(GLOW));
                    ui.label(RichText::new(what).font(mono(14.0)).color(DIM));
                });
            }
            ui.add_space(12.0);
            let button = |ui: &mut egui::Ui, text: &str| ui.add(egui::Button::new(RichText::new(text).font(mono(15.0)).color(CASE)).fill(GLOW)).clicked();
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
                if play.storage_error.is_some() && button(ui, "QUIT UNSAVED") {
                    play.quit = true;
                }
            });
        });
    });
}

