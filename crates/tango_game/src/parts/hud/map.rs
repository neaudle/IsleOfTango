// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A bare plan of the islands: land, roads, the places the rover knows, the
//! pin and the way to it. It stands in until there is a topographic map, and
//! holds only what finding the way needs.

use super::*;

const SEA: Color32 = Color32::from_rgb(150, 180, 188);
const LAND: Color32 = Color32::from_rgb(206, 206, 176);
const RED: Color32 = Color32::from_rgb(170, 48, 34);
/// Metres to a pixel of the coastline.
const GRAIN: f32 = 8.0;

/// Which ground is dry, worked out once behind the title screen.
#[derive(Default)]
pub(super) enum Coast {
    #[default]
    Unasked,
    Coming(std::sync::mpsc::Receiver<egui::ColorImage>),
    Ready(egui::TextureHandle),
}

impl Coast {
    pub(super) fn start(&mut self, world: &std::sync::Arc<World>) {
        if matches!(self, Coast::Unasked) {
            let (done, wait) = std::sync::mpsc::channel();
            let world = world.clone();
            std::thread::spawn(move || {
                let (w, d) = ((WORLD_W / GRAIN) as usize, (WORLD_D / GRAIN) as usize);
                let bytes: Vec<u8> = (0..w * d).flat_map(|i| {
                    let (x, z) = (((i % w) as f32 + 0.5) * GRAIN, ((i / w) as f32 + 0.5) * GRAIN);
                    let c = if world.untrodden(x, z) > world.high_water(x, z) { LAND } else { SEA };
                    [c.r(), c.g(), c.b()]
                }).collect();
                let _ = done.send(egui::ColorImage::from_rgb([w, d], &bytes));
            });
            *self = Coast::Coming(wait);
        }
    }

    /// The coast, once it is ready.
    fn texture(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        if let Coast::Coming(wait) = self {
            let image = wait.try_recv().ok()?;
            *self = Coast::Ready(ctx.load_texture("coast", image, egui::TextureOptions::LINEAR));
        }
        if let Coast::Ready(coast) = self { Some(coast.id()) } else { None }
    }
}

/// The last place to go in the logbook: where the driver last knew for sure.
fn landmark(play: &Play) -> Option<(Vec2, &'static str)> {
    play.game.found.iter().zip(&play.game.world.places)
        .filter_map(|(time, place)| time.map(|t| (t, place)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, place)| (place.pos, place.name))
}

// Without GPS the mini map stays still until a pin moves or another
// landmark enters the book.
pub(crate) fn chart_focus(play: &Play) -> Vec2 {
    if play.gps {
        let r = play.game.rover.pos;
        return Vec2::new(r.x, r.z);
    }
    play.pin.or(landmark(play).map(|l| l.0)).unwrap_or(tango_core::island::START)
}

/// Part of the island as it lies on the screen.
struct View<'a> {
    painter: egui::Painter,
    play: &'a Play,
    /// Where the island's north-west corner would be.
    origin: Pos2,
    scale: f32,
    /// Where something has been written already.
    taken: Vec<Rect>,
}

impl View<'_> {
    fn on(&self, p: Vec2) -> Pos2 {
        self.origin + V2::new(p.x, p.y) * self.scale
    }

    /// Write beside a mark, wherever there is room, or not at all.
    fn name(&mut self, at: Pos2, text: &str, ink: Color32) {
        let words = self.painter.layout_no_wrap(text.into(), FontId::proportional(13.0), ink);
        let size = words.size();
        let clip = self.painter.clip_rect();
        for from in [
            V2::new(7.0, -size.y / 2.0),
            V2::new(-7.0 - size.x, -size.y / 2.0),
            V2::new(-size.x / 2.0, -7.0 - size.y),
            V2::new(-size.x / 2.0, 7.0),
        ] {
            let spot = Rect::from_min_size(at + from, size);
            if clip.contains_rect(spot) && !self.taken.iter().any(|t| t.intersects(spot)) {
                self.painter.rect_filled(spot, 2.0, PAPER.gamma_multiply(0.7));
                self.painter.galley(spot.min, words, ink);
                self.taken.push(spot);
                return;
            }
        }
    }

    /// Everything there is. What lies nearest `pointer` is named first.
    fn draw(&mut self, coast: Option<egui::TextureId>, pointer: Option<Pos2>) {
        let play = self.play;
        let world = &play.game.world;
        self.painter.rect_filled(self.painter.clip_rect(), 0.0, SEA);
        if let Some(coast) = coast {
            let at = Rect::from_min_size(self.origin, V2::new(WORLD_W, WORLD_D) * self.scale);
            self.painter.image(coast, at, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        for road in &world.roads {
            let line: Vec<Pos2> = road.pts.iter().map(|p| self.on(Vec2::new(p.x, p.z))).collect();
            match road.kind {
                Surface::Asphalt => { self.painter.line(line, Stroke::new(3.0_f32, INK)); }
                Surface::Gravel => { self.painter.line(line, Stroke::new(1.5_f32, INK)); }
                _ => self.painter.extend(egui::Shape::dashed_line(&line, Stroke::new(1.0_f32, INK), 4.0, 3.0)),
            }
        }
        self.ferry();
        if let Some(pin) = play.pin {
            self.way(pin);
            self.painter.circle(self.on(pin), 5.0, RED, Stroke::new(1.5_f32, INK));
        }
        // Whoever is waiting for something the rover has aboard.
        for i in (0..play.game.items.len()).filter(|&i| play.game.aboard(i)) {
            let Some(e) = play.game.addressed(i).filter(|e| !e.find) else { continue };
            let p = &play.game.people[e.who];
            let at = self.on(p.at());
            self.painter.circle_stroke(at, 6.0, Stroke::new(2.0_f32, RED));
            self.name(at, &format!("{}, {}", p.name, e.what), RED);
        }
        let carrying = play.game.item_of(ItemKind::Battery).is_some_and(|i| play.game.aboard(i));
        let mut known: Vec<_> = world.places.iter().enumerate().filter_map(|(i, place)| {
            let been = play.game.found[i].is_some() || (carrying && place.name == JETTY);
            (been || play.game.heard[i]).then(|| (self.on(place.pos), place, been))
        }).collect();
        if let Some(pointer) = pointer {
            known.sort_by(|a, b| a.0.distance(pointer).total_cmp(&b.0.distance(pointer)));
        }
        for (at, place, been) in known {
            // Hollow until the rover has been there.
            self.painter.circle(at, 3.5, if been { INK } else { PAPER }, Stroke::new(1.5_f32, INK));
            let charger = if place.charger && been { " (charger)" } else { "" };
            self.name(at, &format!("{}{charger}", place.name), INK);
        }
        if play.gps {
            let rover = &play.game.rover;
            let at = self.on(Vec2::new(rover.pos.x, rover.pos.z));
            let h = rover.heading();
            let dir = V2::new(h.sin(), -h.cos());
            let side = V2::new(-dir.y, dir.x) * 6.0;
            let arrow = vec![at + dir * 14.0,at - dir * 7.0 + side, at - dir * 7.0 - side];
            self.painter.add(egui::Shape::convex_polygon(arrow, Color32::from_rgb(20, 120, 116), Stroke::new(1.5_f32, PAPER)));
        }
    }

    /// The ferry's line across the Narrows, once the rover knows of it.
    fn ferry(&mut self) {
        let play = self.play;
        let slip = |name: &str| name == tango_core::island::WEST_SLIP || name == tango_core::island::EAST_SLIP;
        let heard = play.game.world.places.iter().enumerate().any(|(i, p)| slip(p.name) && (play.game.found[i].is_some() || play.game.heard[i]));
        let Some(deck) = play.game.world.deck.as_ref().filter(|_| heard) else { return };
        self.painter.extend(egui::Shape::dashed_line(&[self.on(deck.west), self.on(deck.east)], Stroke::new(1.5_f32, INK), 5.0, 4.0));
        let boat = self.on(deck.centre());
        self.painter.rect_filled(Rect::from_center_size(boat, V2::new(10.0, 6.0)), 1.0, INK);
        let ferry = play.game.ferry;
        let word = if ferry.berth.is_some() { format!("Ferry sails {}", tango_core::ferry::hhmm(ferry.next.1)) } else { "Ferry".into() };
        self.name(boat, &word, INK);
    }

    /// The way to the pin by road, from the last landmark, or from the rover
    /// itself if it carries a GPS.
    fn way(&mut self, pin: Vec2) {
        let (from, whence) = if self.play.gps {
            ((chart_focus(self.play) / 40.0).round() * 40.0, "here")
        } else {
            let Some(from) = landmark(self.play) else { return };
            from
        };
        // Nobody drives across the Narrows.
        if (from.x < WORLD_W / 2.0) != (pin.x < WORLD_W / 2.0) || from.distance(pin) < 120.0 {
            return;
        }
        type Way = (Vec2, Vec2, std::sync::Arc<Vec<Vec2>>);
        let (id, ctx) = (egui::Id::new("way"), self.painter.ctx().clone());
        let kept: Option<Way> = ctx.data(|d| d.get_temp(id));
        let road = kept.filter(|k| k.0 == from && k.1 == pin).map(|k| k.2).unwrap_or_else(|| {
            let mut road = self.play.game.world.route(from, pin);
            road.pop();
            let road = std::sync::Arc::new(road);
            ctx.data_mut(|d| d.insert_temp::<Way>(id, (from, pin, road.clone())));
            road
        });
        let Some(&end) = road.last() else { return };
        let line: Vec<Pos2> = road.iter().chain([&pin]).map(|p| self.on(*p)).collect();
        self.painter.line(line, Stroke::new(3.0_f32, RED));
        let far: f32 = road.windows(2).map(|w| w[0].distance(w[1])).sum();
        let rough = end.distance(pin);
        let mut word = format!("{:.1} km by road from {whence}", far / 1000.0);
        if rough > 80.0 {
            word += &format!(", {:.0} m off it", (rough / 50.0).round() * 50.0);
        }
        self.name(self.on(pin), &word, RED);
    }
}

/// A north-up piece of the plan beside the road.
pub(super) fn mini_map(ctx: &egui::Context, play: &Play, coast: &mut Coast) {
    let screen = ctx.content_rect();
    let wide = (screen.width() * 0.25).min(screen.height() * 0.45).clamp(160.0, 320.0);
    egui::Area::new(egui::Id::new("minimap")).anchor(Align2::RIGHT_TOP, [-18.0, 18.0]).interactable(false).show(ctx, |ui| {
        sheet().inner_margin(5.0).show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(V2::new(wide, wide * 0.68), egui::Sense::hover());
            let scale = wide / 800.0;
            let focus = chart_focus(play);
            let origin = rect.center() - V2::new(focus.x, focus.y) * scale;
            View { painter: ui.painter_at(rect), play, origin, scale, taken: Vec::new() }.draw(coast.texture(ctx), None);
            let about = if play.gps { "GPS" } else if play.pin.is_some() { "Pin" } else { "Landmark" };
            ui.label(RichText::new(about).font(FontId::proportional(13.0)).color(INK));
        });
    });
}

/// Both islands, with the pointer to drop a pin.
pub(super) fn map_panel(ctx: &egui::Context, play: &mut Play, coast: &mut Coast) {
    let screen = ctx.content_rect();
    let wide = (screen.width() - 64.0).min((screen.height() - 100.0) * WORLD_W / WORLD_D).clamp(200.0, 1240.0);
    egui::Area::new(egui::Id::new("map")).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        sheet().inner_margin(10.0).show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(V2::new(wide, wide * WORLD_D / WORLD_W), egui::Sense::click());
            let scale = wide / WORLD_W;
            // The left stick's crosshair reads the plan as a pointer does.
            let cross = play.pad.chart.filter(|_| play.pad.active).map(|at| rect.min + V2::new(at.x, at.y) * scale);
            let mut view = View { painter: ui.painter_at(rect), play, origin: rect.min, scale, taken: Vec::new() };
            view.draw(coast.texture(ctx), cross.or(response.hover_pos()));
            if let Some(c) = cross {
                view.painter.circle_stroke(c, 10.0, Stroke::new(2.0_f32, INK));
                for way in [V2::X, V2::Y, -V2::X, -V2::Y] {
                    view.painter.line_segment([c + way * 6.0, c + way * 17.0], Stroke::new(2.0_f32, INK));
                }
            }
            if response.clicked() && let Some(at) = response.interact_pointer_pos() {
                let at = (at - rect.min) / scale;
                play.toggle_pin(Vec2::new(at.x, at.y));
            }
            strip(ui, play, wide);
        });
    });
}

/// What can be done with the map, along its lower edge.
fn strip(ui: &mut egui::Ui, play: &mut Play, wide: f32) {
    ui.set_max_width(wide);
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.visuals_mut().override_text_color = Some(INK);
        ui.label(RichText::new(clock_text(play)).font(mono(13.0)));
        ui.separator();
        ui.label(play.pad.say("Click to drop or lift a pin", "LS move   {A} drop or lift a pin   {RB} logbook   {B} close"));
        ui.separator();
        let word = if play.gps { "GPS on" } else { "GPS off" };
        let word = play.pad.say(word, &format!("{{X}} {word}"));
        ui.checkbox(&mut play.gps, word);
        let button = if play.minimap { "Hide mini map" } else { "Show mini map" };
        let key = play.pad.say("Shift+<M>", "{Y}");
        if ui.button(RichText::new(format!("{button}   {key}")).color(PAPER)).clicked() {
            play.toggle_minimap();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_pins_the_ground_beneath_it() {
        let mut play = Play::fresh(42);
        play.panel = Panel::Map;
        let ctx = egui::Context::default();
        let mut coast = Coast::default();
        let mut frame = |play: &mut Play, events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, V2::new(1440.0, 900.0))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| map_panel(ctx, play, &mut coast));
            ctx.memory(|m| m.area_rect(egui::Id::new("map"))).unwrap()
        };
        for _ in 0..2 {
            frame(&mut play, vec![]);
        }
        let map = frame(&mut play, vec![]);
        let depot = play.game.world.places[0].pos;
        let pos = map.min + V2::splat(12.0) + V2::new(depot.x, depot.y) * 1240.0 / WORLD_W;
        for pressed in [true, false] {
            frame(&mut play, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
        assert!(play.pin.unwrap().distance(depot) < 10.0, "{:?} is not {depot}", play.pin);
    }
}
