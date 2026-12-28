// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The planning map, the minimap and the chart they share.

use super::*;

/// Paints the island chart once: ground colour with hill shading.
pub(super) fn chart(world: &World) -> egui::ColorImage {
    let (w, h) = (1024usize, 512usize);
    let mut rgb = Vec::with_capacity(w * h * 3);
    let m = WORLD_W / w as f32;
    for py in 0..h {
        for px in 0..w {
            let (x, z) = (px as f32 * m, py as f32 * m);
            let g = world.land(x, z);
            let mut c = world.colour(x, z, &g);
            if let Some(level) = g.water {
                let deep = ((level - g.height) / 14.0).clamp(0.0, 1.0);
                c = [0.62 - 0.2 * deep, 0.74 - 0.16 * deep, 0.76 - 0.1 * deep];
            } else {
                let shade = (0.8 + (world.land_height(x - 6.0, z - 6.0) - world.land_height(x + 6.0, z + 6.0)) / 6.0 * 0.4).clamp(0.45, 1.25);
                // Washed out towards paper, like a printed chart.
                for v in &mut c {
                    *v = (*v * shade) * 0.6 + 0.36;
                }
            }
            rgb.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
    egui::ColorImage::from_rgb([w, h], &rgb)
}


// A north-up clipping of the same chart. Without GPS the paper stays
// still until a pin moves or another landmark enters the book.
pub(crate) fn chart_focus(play: &Play) -> Vec2 {
    if play.gps {
        let r = play.game.rover.pos;
        return Vec2::new(r.x, r.z);
    }
    play.pin.or_else(|| {
        play.game.found.iter().zip(&play.game.world.places)
            .filter_map(|(time, place)| time.map(|t| (t, place.pos)))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, pos)| pos)
    }).unwrap_or(tango_core::island::START)
}

pub(super) fn map_panel(ctx: &egui::Context, play: &mut Play, texture: egui::TextureId) {
    let screen = ctx.content_rect();
    if play.panel == Panel::None {
        let width = (screen.width() * 0.25).min(screen.height() * 0.45).clamp(160.0, 320.0);
        egui::Area::new(egui::Id::new("minimap")).anchor(Align2::RIGHT_TOP, [-18.0, 18.0])
            .interactable(false).show(ctx, |ui| {
                sheet().inner_margin(5.0).show(ui, |ui| {
                    let (rect, _) = ui.allocate_exact_size(V2::new(width, width * 0.68), egui::Sense::hover());
                    let scale = width / 800.0;
                    let focus = chart_focus(play);
                    let origin = rect.center() - V2::new(focus.x, focus.y) * scale;
                    draw_chart(&ui.painter_at(rect), play, texture, origin, scale, true);
                    let footer = ui.allocate_space(V2::new(width, 14.0)).1;
                    let mode = if play.gps { "GPS" } else if play.pin.is_some() { "PIN" } else { "LANDMARK" };
                    ui.painter().text(footer.left_center(), Align2::LEFT_CENTER, format!("N ↑   {mode}"), mono(12.0), INK);
                    scale_bar(ui.painter(), footer.right_center(), 200.0 * scale, "200 m");
                });
            });
        return;
    }
    let width = (screen.width() - 64.0).min((screen.height() - 100.0) * WORLD_W / WORLD_D).clamp(200.0, 1240.0);
    let size = V2::new(width, width * WORLD_D / WORLD_W);
    egui::Area::new(egui::Id::new("map")).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        sheet().show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            let painter = ui.painter_at(rect);
            let scale = rect.width() / WORLD_W;
            draw_chart(&painter, play, texture, rect.min, scale, false);
            let n = rect.right_top() + V2::new(-28.0, 54.0);
            painter.line_segment([n, n + V2::new(0.0, -24.0)], Stroke::new(2.0_f32, INK));
            painter.text(n + V2::new(0.0, -30.0), Align2::CENTER_BOTTOM, "N", FontId::proportional(14.0), INK);
            scale_bar(&painter, rect.right_bottom() - V2::new(16.0, 16.0), 1000.0 * scale, "1 km");
            if response.clicked() && let Some(pos) = response.interact_pointer_pos() {
                let p = Vec2::new((pos.x - rect.min.x) / scale, (pos.y - rect.min.y) / scale);
                play.toggle_pin(p);
            }
            // The left stick's crosshair.
            if let Some(at) = play.pad.chart.filter(|_| play.pad.active) {
                let c = rect.min + V2::new(at.x, at.y) * scale;
                for stroke in [Stroke::new(5.0_f32, PAPER), Stroke::new(2.0_f32, INK)] {
                    painter.circle_stroke(c, 10.0, stroke);
                    for way in [V2::X, V2::Y, -V2::X, -V2::Y] {
                        painter.line_segment([c + way * 6.0, c + way * 17.0], stroke);
                    }
                }
            }
            ui.set_max_width(width);
            ui.horizontal_wrapped(|ui| {
                ui.visuals_mut().override_text_color = Some(INK);
                ui.label(RichText::new(clock_text(play)).font(mono(13.0)));
                ui.separator();
                ui.label(play.pad.say("Click to drop or lift a pin", "LS move   {A} drop or lift a pin   {RB} logbook   {B} close"));
                ui.separator();
                let gps = play.gps;
                let word = if gps { "GPS on" } else { "GPS off" };
                let word = play.pad.say(word, &format!("{{X}} {word}"));
                ui.checkbox(&mut play.gps, word);
                let button = if play.minimap { "Hide mini map" } else { "Show mini map" };
                let key = play.pad.say("Shift+M", "{Y}");
                if ui.button(RichText::new(format!("{button}   {key}")).color(PAPER)).clicked() {
                    play.toggle_minimap();
                }
                ui.label(if play.gps { "Follows rover" } else if play.pin.is_some() { "Centred on pin" } else { "Centred on latest discovery" });
            });
        });
    });
}

fn scale_bar(painter: &egui::Painter, end: Pos2, length: f32, label: &str) {
    let start = end - V2::new(length, 0.0);
    painter.line_segment([start, end], Stroke::new(2.0_f32, INK));
    for p in [start, end] {
        painter.line_segment([p - V2::Y * 3.0, p + V2::Y * 3.0], Stroke::new(1.5_f32, INK));
    }
    painter.text(start - V2::X * 6.0, Align2::RIGHT_CENTER, label, mono(12.0), INK);
}

fn draw_chart(painter: &egui::Painter, play: &Play, texture: egui::TextureId, origin: Pos2, scale: f32, small: bool) {
    let bounds = Rect::from_min_size(origin, V2::new(WORLD_W, WORLD_D) * scale);
    painter.image(texture, bounds, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    let to_map = |p: Vec2| origin + V2::new(p.x * scale, p.y * scale);
    let world = &play.game.world;
    for road in &world.roads {
        let (colour, width) = match road.kind {
            Surface::Asphalt => (Color32::from_rgb(60, 56, 52), 2.4),
            Surface::Gravel => (Color32::from_rgb(120, 96, 66), 1.8_f32),
            _ => (Color32::from_rgb(150, 110, 70), 1.0),
        };
        let points: Vec<Pos2> = road.pts.iter().step_by(3).map(|p| to_map(Vec2::new(p.x, p.z))).collect();
        painter.add(egui::Shape::line(points, Stroke::new(width, colour)));
    }
    // The ferry's line across the Narrows, and the boat on it, once
    // the rover knows there is one.
    if let Some(deck) = world.deck.as_ref().filter(|_| {
        world.places.iter().enumerate().any(|(i, p)| (p.name == tango_core::island::WEST_SLIP || p.name == tango_core::island::EAST_SLIP) && (play.game.found[i].is_some() || play.game.heard[i]))
    }) {
        let (a, b) = (to_map(deck.west), to_map(deck.east));
        let dashes = 34;
        for k in 0..dashes {
            let (t0, t1) = (k as f32 / dashes as f32, (k as f32 + 0.55) / dashes as f32);
            painter.line_segment([a + (b - a) * t0, a + (b - a) * t1], Stroke::new(1.4_f32, INK.gamma_multiply(0.7)));
        }
        let boat = to_map(deck.centre());
        painter.rect_filled(Rect::from_center_size(boat, V2::new(11.0, 6.0)), 1.5, INK);
        painter.rect_filled(Rect::from_center_size(boat, V2::new(7.0, 3.0)), 1.0, PAPER);
        let ferry = play.game.ferry;
        let word = match ferry.berth {
            Some(_) => format!("Ferry, sails {}", tango_core::ferry::hhmm(ferry.next.1)),
            None => "Ferry".to_string(),
        };
        painter.text(boat + V2::new(0.0, -10.0), Align2::CENTER_BOTTOM, word, FontId::proportional(12.0), INK);
    }
    // Places the rover has been to are named. So, fainter, are the
    // ones a signpost has told it about.
    for (i, place) in world.places.iter().enumerate() {
        let target = place.name == JETTY && play.game.item_of(ItemKind::Battery).is_some_and(|i| play.game.aboard(i));
        let at = to_map(place.pos);
        let known = play.game.found[i].is_some() || target;
        if (!known && !play.game.heard[i]) || !painter.clip_rect().contains(at) {
            continue;
        }
        let ink = if known { INK } else { INK.gamma_multiply(0.85) };
        if known {
            painter.circle_filled(at, 4.0, INK);
            painter.circle_filled(at, 2.0, if target { AMBER } else { PAPER });
        } else {
            painter.circle_stroke(at, 4.0, Stroke::new(1.5_f32, ink));
        }
        let font = FontId::proportional(if known { 14.0 } else { 13.0 });
        let label = painter.layout_no_wrap(place.name.to_owned(), font, ink);
        let clip = painter.clip_rect();
        let left = at.x + label.size().x + 10.0 > clip.right();
        let x = if left { at.x - label.size().x - 8.0 } else { at.x + 8.0 };
        let y = (at.y - label.size().y * 0.5 - 2.0).clamp(clip.top(), (clip.bottom() - label.size().y).max(clip.top()));
        let pos = Pos2::new(x, y);
        if small {
            painter.rect_filled(Rect::from_min_size(pos, label.size()).expand2(V2::new(3.0, 0.0)), 2.0, PAPER.gamma_multiply(0.78));
        }
        painter.galley(pos, label, ink);
    }
    // Whoever is waiting for something the rover has aboard.
    for i in (0..play.game.items.len()).filter(|&i| play.game.aboard(i)) {
        if let Some(e) = play.game.addressed(i).filter(|e| !e.find) {
            let p = &play.game.people[e.who];
            let at = to_map(p.at());
            painter.circle_filled(at, 5.0, INK);
            painter.circle_filled(at, 3.0, AMBER);
            painter.text(at + V2::new(8.0, 10.0), Align2::LEFT_CENTER, format!("{}, for the {}", p.name, e.what), FontId::proportional(13.0), INK);
        }
    }
    if let Some(pin) = play.pin {
        let at = to_map(pin);
        painter.line_segment([at, at + V2::new(0.0, -16.0)], Stroke::new(2.0_f32, Color32::from_rgb(190, 40, 30)));
        painter.circle_filled(at + V2::new(0.0, -18.0), 5.0, Color32::from_rgb(190, 40, 30));
    }
    if play.gps {
        // The rover: an arrow pointing where its nose points.
        let rover = &play.game.rover;
        let at = to_map(Vec2::new(rover.pos.x, rover.pos.z));
        let h = rover.heading();
        let dir = V2::new(h.sin(), -h.cos());
        let side = V2::new(-dir.y, dir.x);
        painter.add(egui::Shape::convex_polygon(
            vec![at + dir * 11.0, at - dir * 7.0 + side * 7.0, at - dir * 3.0, at - dir * 7.0 - side * 7.0],
            Color32::from_rgb(20, 120, 116),
            Stroke::new(1.5_f32, PAPER),
        ));
    }
}

