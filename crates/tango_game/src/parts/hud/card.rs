// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The card for whatever is being looked at closely.

use super::*;

/// The card for whatever is being looked at closely, and four corner
/// ticks round the thing itself so there is no doubt which it is.
pub(super) fn closer(ctx: &egui::Context, game: &tango_core::game::Game, subject: tango_core::inspect::Subject, mark: Option<(Vec2, f32)>, pad: &crate::pad::Pad) {
    let card = tango_core::inspect::card(game, subject);
    if let Some((at, size)) = mark {
        let painter = ctx.layer_painter(egui::LayerId::background());
        let r = size.clamp(16.0, 150.0);
        let tick = (r * 0.35).clamp(6.0, 22.0);
        let stroke = Stroke::new(2.0_f32, GLOW.gamma_multiply(0.85));
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = Pos2::new(at.x + sx * r, at.y + sy * r);
            painter.line_segment([corner, corner - V2::new(sx * tick, 0.0)], stroke);
            painter.line_segment([corner, corner - V2::new(0.0, sy * tick)], stroke);
        }
    }
    let soft = Color32::from_rgb(168, 196, 132);
    egui::Area::new(egui::Id::new("closer")).anchor(Align2::RIGHT_TOP, [-18.0, 18.0]).show(ctx, |ui| {
        case().show(ui, |ui| {
            ui.set_width(350.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(RichText::new(card.title.to_uppercase()).font(mono(18.0)).color(GLOW));
            ui.label(RichText::new(&card.kind).font(mono(12.0)).color(DIM));
            ui.add_space(5.0);
            for line in &card.now {
                ui.label(RichText::new(line).font(mono(13.0)).color(GLOW));
            }
            if !card.about.is_empty() {
                ui.add_space(5.0);
            }
            for line in &card.about {
                ui.label(RichText::new(line).font(mono(12.5)).color(soft));
            }
            if !card.past.is_empty() {
                ui.add_space(6.0);
                let (rect, _) = ui.allocate_exact_size(V2::new(350.0, 1.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 0.0, DIM.gamma_multiply(0.6));
                ui.add_space(3.0);
            }
            for (when, what) in &card.past {
                ui.label(RichText::new(when).font(mono(10.5)).color(DIM));
                ui.label(RichText::new(what).font(mono(12.5)).color(soft));
            }
            if card.earlier > 0 {
                ui.label(RichText::new(format!("and {} earlier", card.earlier)).font(mono(10.5)).color(DIM));
            }
            ui.add_space(5.0);
            ui.label(RichText::new(pad.say("[I] next   [ESC] put away", "[{X}] next   [{B}] put away")).font(mono(11.0)).color(DIM));
        });
    });
}

