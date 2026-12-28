// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The setup card shown while the spanners are out.

use super::*;

/// The spanners are out: four settings, five holes each, and what the
/// machine measures at with them. It says what changed, not what to choose.
pub(super) fn bench(ctx: &egui::Context, game: &tango_core::game::Game, row: usize) {
    use tango_core::setup::{Dial, REACH};
    let spec = &game.rover.spec;
    let here = game.rover.pos.xz();
    let post = game.world.places.iter().filter(|p| p.charger || p.name == JETTY).min_by(|a, b| a.pos.distance(here).total_cmp(&b.pos.distance(here)));
    egui::Area::new(egui::Id::new("bench")).anchor(Align2::RIGHT_BOTTOM, [-18.0, -18.0]).show(ctx, |ui| {
        case().show(ui, |ui| {
            ui.set_width(372.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new("SETUP").font(mono(16.0)).color(GLOW));
                if let Some(p) = post {
                    ui.label(RichText::new(p.name.to_uppercase()).font(mono(13.0)).color(DIM));
                }
            });
            for (k, dial) in Dial::ALL.into_iter().enumerate() {
                let chosen = k == row;
                let colour = if chosen { GLOW } else { DIM };
                let hole = game.setup.get(dial);
                let (low, high) = dial.ends();
                // What a tape measure or a spring balance would say right now.
                let measure = match dial {
                    Dial::Ride => format!("{:>3.0} cm belly", (spec.ride_height() + spec.body_offset.y - spec.body_half.y) * 100.0),
                    Dial::Springs => format!("{:>3.1} N/mm", spec.spring / 1000.0),
                    Dial::Wheelbase => format!("{:>3.0} cm axles", (spec.wheels[2].attach.z - spec.wheels[0].attach.z) * 100.0),
                    Dial::Gearing => format!("{:>3.0} N {:>2.0} km/h", spec.stall_torque * 4.0 / spec.wheel_radius, spec.free_speed * spec.wheel_radius * 3.6 * 0.91),
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if chosen { ">" } else { " " }).font(mono(13.0)).color(GLOW));
                    ui.label(RichText::new(format!("{:<11}", dial.name())).font(mono(13.0)).color(colour));
                    ui.label(RichText::new(format!("{low:>5}")).font(mono(11.0)).color(DIM));
                    let (rect, _) = ui.allocate_exact_size(V2::new(62.0, 14.0), egui::Sense::hover());
                    let painter = ui.painter();
                    for (n, v) in (-REACH..=REACH).enumerate() {
                        let cell = Rect::from_min_size(rect.min + V2::new(n as f32 * 12.6, 1.0), V2::new(10.0, 12.0));
                        if v == hole {
                            painter.rect_filled(cell, 1.0, colour);
                        } else {
                            painter.rect_filled(cell, 1.0, Color32::from_rgb(24, 30, 24));
                            if v == 0 {
                                // The hole it left the depot in.
                                painter.rect_filled(Rect::from_center_size(cell.center(), V2::splat(3.0)), 0.0, DIM);
                            }
                        }
                    }
                    ui.label(RichText::new(format!("{high:<5}")).font(mono(11.0)).color(DIM));
                    ui.label(RichText::new(measure).font(mono(13.0)).color(colour));
                });
            }
            let (text, colour) = if game.fitting { ("WINDING...", AMBER) } else { ("W S choose   A D a hole   U hang them up", DIM) };
            ui.label(RichText::new(text).font(mono(13.0)).color(colour));
        });
    });
}

