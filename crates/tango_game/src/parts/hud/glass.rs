// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Dirt and rain on the mounted camera.

use super::*;

pub(super) fn glass(ctx: &egui::Context, rover: &tango_core::rover::Rover, pad: &crate::pad::Pad) {
    let glass = &rover.glass;
    let rect = ctx.content_rect();
    let pivot = rect.center_bottom();
    let paint = ctx.layer_painter(egui::LayerId::background());
    let scale = rect.height();
    for spot in &glass.spots {
        let centre = pivot + V2::new(spot.x * rect.width(), -spot.y * scale);
        let r = spot.radius * scale;
        if spot.rain {
            // A clear bead: a pale rim, a dark lower lip and a glint.
            paint.circle_filled(centre, r, Color32::from_rgba_unmultiplied(205, 220, 228, 40));
            paint.circle_stroke(centre, r, Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(225, 236, 242, 52)));
            paint.circle_filled(centre + V2::new(0.0, 0.3) * r, r * 0.62, Color32::from_rgba_unmultiplied(24, 34, 42, 42));
            paint.circle_filled(centre - V2::new(0.3, 0.38) * r, r * 0.2, Color32::from_white_alpha(150));
            continue;
        }
        let [red, green, blue] = if spot.snow { [222, 237, 242] } else { [66, 42, 29] };
        // Soft defocused fringes, a trailing bead and flecks around the impact.
        let seed = (spot.x * 71.0 + spot.y * 13.0).abs();
        let mut mesh = egui::Mesh::default();
        let pigment = Color32::from_rgba_unmultiplied(red, green, blue, 196);
        let mut bead = |at: Pos2, radius: f32| {
            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(at, pigment);
            for i in 0..20 {
                let angle = i as f32 * std::f32::consts::TAU / 20.0;
                let edge = radius * (1.25 + 0.18 * (3.0 * angle + seed).sin());
                mesh.colored_vertex(at + V2::angled(angle) * edge, Color32::TRANSPARENT);
                mesh.add_triangle(base, base + 1 + i, base + 1 + (i + 1) % 20);
            }
        };
        bead(centre, r);
        for i in 0..5 {
            let phase = seed * (i + 1) as f32;
            let offset = V2::angled(phase) * r;
            let size = 0.12 + 0.64 * (i as f32 / 4.0).powi(2);
            bead(centre + offset * (1.48 - size + 0.27 * phase.sin()), r * size);
        }
        paint.add(mesh);
        paint.circle_filled(centre - V2::new(0.12, 0.43) * r, r * 0.1, Color32::from_white_alpha(40));
    }
    if let Some(angle) = glass.angle() {
        let axis = V2::new(rect.width() * angle.cos(), -scale * angle.sin());
        let span = [pivot, pivot + axis * 1.2];
        paint.line_segment(span, Stroke::new(scale * 0.034, Color32::from_black_alpha(90)));
        paint.line_segment(span, Stroke::new(scale * 0.022, CASE));
        paint.line_segment(span, Stroke::new(scale * 0.009, Color32::from_rgb(60, 67, 64)));
        paint.circle_filled(pivot + axis * 0.31, scale * 0.019, CASE);
    } else if !glass.spots.is_empty() && rover.battery_wh > 0.0 && !rover.flooded {
        let at = rect.center_top() + V2::new(0., 15.);
        paint.rect_filled(Rect::from_center_size(at, V2::new(if pad.active { 160. } else { 92. }, 24.)), 4., CASE);
        paint.text(at, Align2::CENTER_CENTER, pad.say("<K>  WIPE", "D-PAD, LENS"), mono(15.), GLOW);
    }
}
