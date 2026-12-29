// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cinema Tango's keys. The picture speaks for itself, and inspecting says
//! who somebody is, so these are all the lettering there is.

use super::*;

/// How long the keys stay up after switching on, and how long they take to go, s.
const UP: f32 = 7.0;
const GOING: f32 = 1.0;

pub(super) fn show_cinema(ctx: &egui::Context, play: &Play, elapsed: f32) {
    if play.panel != Panel::None || play.title {
        return;
    }
    let shown = ((UP + GOING - elapsed) / GOING).clamp(0.0, 1.0);
    if shown == 0.0 {
        return;
    }
    egui::Area::new(egui::Id::new("cinema-keys")).default_width(ctx.content_rect().width() - 44.0).anchor(Align2::RIGHT_BOTTOM, [-22.0, -26.0]).show(ctx, |ui| {
        let plate = egui::Frame::new().fill(Color32::from_black_alpha(150).gamma_multiply(shown)).corner_radius(3.0).inner_margin(egui::Margin::symmetric(10, 5));
        plate.show(ui, |ui| {
            let keys = play.pad.say("<A> <D> pick somebody   <W> let the island choose   <I> inspect   <TAB> faster   <N> rover", "{LB} {RB} pick somebody   {A} let the island choose   {X} inspect   {RT} faster   {Y} fly   {B} rover");
            ui.add(egui::Label::new(RichText::new(keys).font(mono(13.0)).color(GLOW.gamma_multiply(0.85 * shown))).wrap());
        });
    });
}
