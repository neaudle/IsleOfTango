// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The depot's parts sheet, up beside the rover while it stands in the bay.
//! A press puts a part on the rover there and then, and another takes it off.
//! The camera (`camera.rs`) goes round to whatever the hand is on.

use super::*;
use tango_core::kit::{PARTS, Slot};
use tango_core::rover::RoverSpec;

/// What the sheet has the player's hand on, for the camera.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Bay {
    pub at: Option<Slot>,
}

const GREEN: Color32 = Color32::from_rgb(58, 104, 74);
const RUST: Color32 = Color32::from_rgb(158, 62, 40);
const FAINT: Color32 = Color32::from_rgb(120, 112, 96);

/// Along the foot of the picture, while there is a bay to work in.
pub(super) fn hint(ctx: &egui::Context, play: &Play) {
    if !play.at_the_wheel() || !play.game.in_bay() || play.look.is_some() {
        return;
    }
    let s = super::osd::scale(ctx);
    let text = play.pad.say("[<B>] fit parts", "[D-PAD DOWN] fit parts");
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("bay-hint")));
    let wide = p.layout_no_wrap(text.clone(), mono(18.0 * s), GLOW).size().x;
    let foot = ctx.content_rect().center_bottom() - V2::new(wide * 0.5, 64.0 * s);
    super::osd::letter(&p, foot, 18.0, s, &text, GLOW);
}

pub fn bay(ctx: &egui::Context, play: &mut Play) {
    hand::walk(ctx, play);
    if !play.game.in_bay() {
        play.panel = Panel::None;
        return;
    }
    let mut chosen = None;
    let mut at = play.bay.at;
    egui::Area::new(egui::Id::new("bay")).order(egui::Order::Foreground).anchor(Align2::RIGHT_CENTER, [-36.0, 0.0]).show(ctx, |ui| {
        egui::Frame::new().fill(PAPER).stroke(Stroke::new(2.0_f32, FAINT)).corner_radius(3.0).inner_margin(18.0).show(ui, |ui| {
            ui.set_width(430.0);
            ui.spacing_mut().item_spacing = V2::new(8.0, 5.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("DEPOT PARTS").font(mono(22.0)).color(INK));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("{} credit", play.game.stores.credit)).font(mono(16.0)).color(INK));
                });
            });
            ui.label(RichText::new("Signed out against your work. Bring one back and the credit is yours again.").font(mono(12.0)).color(FAINT));
            ui.add_space(4.0);
            for part in PARTS {
                let on = play.game.parts.has(part);
                let short = if on { 0 } else { play.game.short_of(part) };
                let (rect, row) = ui.allocate_exact_size(V2::new(430.0, 84.0), egui::Sense::click());
                hand::mark(ui, &row);
                let held = row.hovered() || ui.memory(|m| m.has_focus(row.id));
                if held {
                    at = Some(part.slot);
                }
                let p = ui.painter();
                p.rect_filled(rect, 3.0, if on { Color32::from_rgb(206, 216, 190) } else if held { Color32::from_rgb(248, 242, 226) } else { Color32::from_rgb(226, 216, 192) });
                let ink = if short > 0 { FAINT } else { INK };
                p.text(rect.min + V2::new(12.0, 8.0), Align2::LEFT_TOP, part.name, mono(17.0), ink);
                let (word, tone) = if on {
                    ("ON THE ROVER".to_owned(), GREEN)
                } else if short > 0 {
                    (format!("{}  \u{b7}  {short} short", part.price), RUST)
                } else {
                    (part.price.to_string(), INK)
                };
                p.text(rect.right_top() + V2::new(-12.0, 9.0), Align2::RIGHT_TOP, word, mono(15.0), tone);
                for (k, (sign, line)) in [("+", part.gives), ("-", part.takes)].into_iter().enumerate() {
                    let y = 34.0 + k as f32 * 22.0;
                    p.text(rect.min + V2::new(12.0, y), Align2::LEFT_TOP, sign, mono(13.0), if k == 0 { GREEN } else { RUST });
                    p.text(rect.min + V2::new(28.0, y), Align2::LEFT_TOP, line, mono(12.0), ink);
                }
                if row.clicked() {
                    chosen = Some(part);
                }
            }
            ui.add_space(4.0);
            ui.label(RichText::new(figures(&play.game.rover.spec)).font(mono(14.0)).color(INK));
            let way_out = play.pad.say("[ESC] drive", "[{B}] drive");
            ui.label(RichText::new(way_out).font(mono(13.0)).color(FAINT));
        });
    });
    play.bay.at = at;
    if let Some(part) = chosen {
        if play.game.parts.has(part) {
            play.game.take_off(part);
        } else {
            play.game.fit(part);
        }
    }
}

/// What it all comes to, off the machine itself.
fn figures(spec: &RoverSpec) -> String {
    let belly = (spec.ride_height() + spec.body_offset.y - spec.body_half.y) * 100.0;
    let top = spec.free_speed * spec.wheel_radius * 3.6;
    format!("{:.0} kg  \u{b7}  {top:.0} km/h  \u{b7}  {belly:.0} cm clear", spec.mass)
}
