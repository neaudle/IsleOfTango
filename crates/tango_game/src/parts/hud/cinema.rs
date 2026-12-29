// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cinema Tango: the station mark and the lower third.

use super::*;

/// Cinema Tango's dressing: a station mark, and a lower third that says who is
/// on and what they are doing. The picture itself is left alone.
pub(super) fn show_cinema(ctx: &egui::Context, play: &Play) {
    let Some(cinema) = &play.cinema else {
        return;
    };
    let white = Color32::from_rgb(244, 240, 228);
    let shade = Color32::from_black_alpha(150);
    let plate = |fill: Color32| egui::Frame::new().fill(fill).corner_radius(3.0).inner_margin(egui::Margin::symmetric(10, 5));
    // The menu has the left of the picture and the keys to itself.
    let menu = play.panel == Panel::Menu;
    if !menu {
        egui::Area::new(egui::Id::new("cinema-mark")).anchor(Align2::LEFT_TOP, [22.0, 20.0]).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                plate(Color32::from_rgb(196, 58, 44)).show(ui, |ui| {
                    ui.label(RichText::new("CINEMA TANGO").font(mono(15.0)).color(white).strong());
                });
                plate(shade).show(ui, |ui| {
                    let state = if play.paused { "PAUSED" } else if play.rate > 1 { "LIVE  \u{00bb}" } else { "LIVE" };
                    ui.label(RichText::new(format!("{state}  \u{00b7}  {}", clock_text(play))).font(mono(15.0)).color(white));
                });
            });
        });
    }
    if let Some(story) = &cinema.now {
        let (corner, inset) = if menu { (Align2::RIGHT_BOTTOM, -22.0) } else { (Align2::LEFT_BOTTOM, 22.0) };
        egui::Area::new(egui::Id::new("cinema-third")).anchor(corner, [inset, -26.0]).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            // A change of subject fades its name in.
            let fade = (cinema.with_for / 0.5).clamp(0.0, 1.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                plate(PAPER.gamma_multiply(fade)).show(ui, |ui| {
                    ui.label(RichText::new(story.name.to_uppercase()).font(mono(22.0)).color(INK.gamma_multiply(fade)).strong());
                });
                if !story.role.is_empty() {
                    plate(shade).show(ui, |ui| {
                        ui.label(RichText::new(&story.role).font(mono(14.0)).color(white.gamma_multiply(0.85 * fade)));
                    });
                }
            });
            plate(shade).show(ui, |ui| {
                ui.set_max_width(640.0);
                ui.label(RichText::new(&story.line).font(mono(16.0)).color(white.gamma_multiply(fade)));
            });
        });
    }
    if menu {
        return;
    }
    egui::Area::new(egui::Id::new("cinema-keys")).anchor(Align2::RIGHT_BOTTOM, [-22.0, -26.0]).show(ctx, |ui| {
        plate(shade).show(ui, |ui| {
            let staying = if cinema.pinned { "<A> <D> someone else   <W> let the island choose" } else { "<A> <D> pick somebody" };
            let keys = format!("{staying}   <TAB> faster   <N> rover");
            let staying = if cinema.pinned { "{LB} {RB} someone else   {A} let the island choose" } else { "{LB} {RB} pick somebody" };
            let keys = play.pad.say(&keys, &format!("{staying}   {{RT}} faster   {{Y}} fly   {{B}} rover"));
            ui.label(RichText::new(keys).font(mono(13.0)).color(white.gamma_multiply(0.8)));
        });
    });
}

