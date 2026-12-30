// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is lettered and ruled over the ground: burns, roads, buildings, the
//! places the rover knows, the ferry, the pin and the way to it. All of it is
//! drawn at the size of the screen, so it stays sharp at any scale, and
//! small things wait until there is room for them.

use super::sheet::Sheets;
use super::*;
use std::sync::Arc;
use tango_core::world::PlaceKind;

const HALO: Color32 = Color32::from_rgb(246, 241, 222);
const RED: Color32 = Color32::from_rgb(196, 34, 44);
const ASPHALT: Color32 = Color32::from_rgb(240, 172, 62);
const GRAVEL: Color32 = Color32::from_rgb(250, 240, 208);
const TRACK: Color32 = Color32::from_rgb(112, 70, 42);
const BURN: Color32 = Color32::from_rgb(74, 128, 158);
const WATER_INK: Color32 = Color32::from_rgb(38, 82, 110);

/// Points to a metre from which each kind of detail is drawn.
const BUILDINGS: f32 = 0.16;
const TOPS: f32 = 0.24;
const NAMES: f32 = 0.42;
const FENCES: f32 = 0.9;

/// The road to the pin, and what driving it asks of the rover.
#[derive(Clone)]
pub(super) struct Way {
    from: Vec2,
    pin: Vec2,
    whence: &'static str,
    road: Arc<Vec<Vec2>>,
    /// The height of the road every `STRIDE` metres.
    pub heights: Arc<Vec<f32>>,
    pub far: f32,
    pub climb: f32,
    /// The steepest stretch either way, rise over run.
    pub steep: f32,
}

const STRIDE: f32 = 10.0;

impl Way {
    /// By road from the last landmark, or from the rover itself if it
    /// carries a GPS. Nobody drives across the Narrows.
    pub fn to_pin(ctx: &egui::Context, play: &Play) -> Option<Way> {
        let pin = play.pin?;
        let (from, whence) = if play.gps { ((chart_focus(play) / 40.0).round() * 40.0, "here") } else { landmark(play)? };
        if (from.x < WORLD_W / 2.0) != (pin.x < WORLD_W / 2.0) || from.distance(pin) < 120.0 {
            return None;
        }
        let id = egui::Id::new("way");
        if let Some(kept) = ctx.data(|d| d.get_temp::<Way>(id)).filter(|w| w.from == from && w.pin == pin) {
            return Some(kept);
        }
        let world = &play.game.world;
        let mut road = world.route(from, pin);
        road.pop();
        let far: f32 = road.windows(2).map(|w| w[0].distance(w[1])).sum();
        let mut heights = Vec::new();
        let mut next = 0.0;
        for w in road.windows(2) {
            let len = w[0].distance(w[1]);
            while next < len {
                let p = w[0].lerp(w[1], next / len);
                heights.push(world.survey(p.x, p.y).height);
                next += STRIDE;
            }
            next -= len;
        }
        let climb = heights.windows(2).map(|w| (w[1] - w[0]).max(0.0)).sum();
        let steep = heights.windows(3).map(|w| (w[2] - w[0]).abs() / (2.0 * STRIDE)).fold(0.0, f32::max);
        let way = Way { from, pin, whence, road: Arc::new(road), heights: Arc::new(heights), far, climb, steep };
        ctx.data_mut(|d| d.insert_temp(id, way.clone()));
        Some(way)
    }

    pub fn words(&self) -> String {
        let mut word = format!("{:.1} km by road from {}, {:.0} m of climbing", self.far / 1000.0, self.whence, (self.climb / 5.0).round() * 5.0);
        if self.steep > 0.05 {
            word += &format!(", 1 in {:.0} at worst", (1.0 / self.steep).max(1.0));
        }
        let rough = self.road.last().map_or(0.0, |end| end.distance(self.pin));
        if rough > 80.0 {
            word += &format!(", then {:.0} m off it", (rough / 50.0).round() * 50.0);
        }
        word
    }
}

/// Part of the island as it lies on the screen.
pub(super) struct View<'a> {
    pub painter: egui::Painter,
    pub play: &'a Play,
    pub sheets: &'a mut Sheets,
    /// Where the island's north-west corner would be.
    pub origin: Pos2,
    /// Points to a metre.
    pub scale: f32,
    /// Where something has been written already.
    pub taken: Vec<Rect>,
}

impl View<'_> {
    pub fn on(&self, p: Vec2) -> Pos2 {
        self.origin + V2::new(p.x, p.y) * self.scale
    }

    /// Everything there is. What lies nearest `pointer` is named first, and
    /// if it is right under it, given back.
    pub fn draw(&mut self, way: Option<&Way>, pointer: Option<Pos2>) -> Option<usize> {
        self.painter.rect_filled(self.painter.clip_rect(), 0.0, sheet::SEA);
        self.sheets.paint(&self.painter, &self.play.game.world, self.origin, self.scale);
        self.burns();
        self.roads();
        if self.scale > BUILDINGS {
            self.bridges();
        }
        self.buildings();
        if let Some(way) = way {
            self.way(way);
        }
        self.ferry();
        let under = self.places(pointer);
        self.errands();
        if let Some(pin) = self.play.pin {
            let at = self.on(pin);
            // A pin stuck in the paper, leaning a little.
            let head = at + V2::new(3.0, -17.0);
            self.painter.line_segment([at, head], Stroke::new(4.0_f32, HALO));
            self.painter.line_segment([at, head], Stroke::new(2.0_f32, INK));
            self.painter.circle(head, 6.5, RED, Stroke::new(1.5_f32, INK));
            self.painter.circle_filled(head - V2::new(2.0, 2.0), 1.8, HALO);
        }
        self.rover();
        self.tops();
        self.road_names();
        under
    }

    /// The stretches of a line that are in view, no finer than can be seen.
    fn stretches(&self, line: impl Iterator<Item = Vec2>, spare: f32) -> Vec<Vec<Pos2>> {
        let clip = self.painter.clip_rect().expand(spare + 40.0);
        let mut out: Vec<Vec<Pos2>> = vec![Vec::new()];
        let mut line = line.map(|p| self.on(p)).peekable();
        let mut last: Option<Pos2> = None;
        while let Some(p) = line.next() {
            let run = out.last_mut().unwrap();
            if last.is_some_and(|l| l.distance(p) < 2.0) && line.peek().is_some() {
                continue;
            }
            if clip.contains(p) || last.is_some_and(|l| clip.intersects(Rect::from_two_pos(l, p))) {
                if run.is_empty() && let Some(l) = last {
                    run.push(l);
                }
                run.push(p);
            } else if !run.is_empty() {
                out.push(Vec::new());
            }
            last = Some(p);
        }
        out.retain(|run| run.len() > 1);
        out
    }

    fn burns(&self) {
        let world = &self.play.game.world;
        for burn in &world.burns {
            let wide = (self.scale * 2.6).clamp(0.9, 9.0);
            for run in self.stretches(burn.pts.iter().map(|p| p.xz()), wide) {
                self.painter.line(run, Stroke::new(wide, BURN));
            }
        }
    }

    fn roads(&self) {
        let world = &self.play.game.world;
        let wide = |half: f32, least: f32| (half * 2.0 * self.scale).max(least);
        let small = (self.scale / 0.25).clamp(0.6, 1.0);
        // Every edge before any surface, so that junctions run into one another.
        for (casing, kind) in [(true, None), (false, Some(Surface::Gravel)), (false, Some(Surface::Asphalt))] {
            for road in &world.roads {
                let (ink, least) = match road.kind {
                    Surface::Asphalt => (ASPHALT, 4.2 * small),
                    Surface::Gravel => (GRAVEL, 3.0 * small),
                    _ => continue,
                };
                let wide = wide(road.half_width, least);
                let (ink, wide) = if casing { (INK, wide + 2.0) } else { (ink, wide) };
                if !casing && kind != Some(road.kind) {
                    continue;
                }
                for run in self.stretches(road.pts.iter().map(|p| p.xz()), wide) {
                    // A road ends round, or a yard would look like a plank.
                    for end in [run[0], run[run.len() - 1]] {
                        self.painter.circle_filled(end, wide * 0.5, ink);
                    }
                    self.painter.line(run.clone(), Stroke::new(wide, ink));
                    // The line's soft end shows as a seam across a wide yard:
                    // a hard-edged patch, just inside the kerbs, covers it.
                    if !casing && wide > 8.0 && run.len() > 1 {
                        for (end, next) in [(run[0], run[1]), (run[run.len() - 1], run[run.len() - 2])] {
                            let along = (next - end).normalized() * 2.0;
                            let across = along.rot90() * (wide * 0.25 - 0.5);
                            let mut patch = egui::Mesh::default();
                            for corner in [end - along - across, end + along - across, end + along + across, end - along + across] {
                                patch.colored_vertex(corner, ink);
                            }
                            patch.add_triangle(0, 1, 2);
                            patch.add_triangle(0, 2, 3);
                            self.painter.add(patch);
                        }
                    }
                }
            }
        }
        for road in world.roads.iter().filter(|r| !matches!(r.kind, Surface::Asphalt | Surface::Gravel)) {
            let wide = wide(road.half_width * 0.6, 1.5);
            for run in self.stretches(road.pts.iter().map(|p| p.xz()), wide) {
                self.painter.extend(egui::Shape::dashed_line(&run, Stroke::new(wide + 1.6, HALO.gamma_multiply(0.7)), 7.0 + wide, 3.0 + wide));
                self.painter.extend(egui::Shape::dashed_line(&run, Stroke::new(wide, TRACK), 7.0 + wide, 3.0 + wide));
            }
        }
    }

    fn buildings(&self) {
        if self.scale < BUILDINGS {
            return;
        }
        let clip = self.painter.clip_rect().expand(30.0);
        if self.scale >= FENCES {
            for [a, b] in self.sheets.fences() {
                let (a, b) = (self.on(*a), self.on(*b));
                if clip.contains(a) || clip.contains(b) {
                    self.painter.line_segment([a, b], Stroke::new(1.0_f32, TRACK));
                }
            }
        }
        let edge = (self.scale * 0.9).clamp(0.5, 1.6);
        for block in self.sheets.blocks() {
            let corners = block.corners.map(|c| self.on(c));
            if clip.contains(corners[0]) {
                // The shadow of its walls, on the side the hills have theirs.
                let cast = V2::splat((self.scale * 1.8).min(5.0));
                self.painter.add(egui::Shape::convex_polygon(corners.map(|c| c + cast).to_vec(), Color32::from_black_alpha(50), Stroke::NONE));
                self.painter.add(egui::Shape::convex_polygon(corners.to_vec(), block.paint, Stroke::new(edge, INK)));
            }
        }
    }

    /// The way to the pin, over the road, and the rest of it across country.
    fn way(&self, way: &Way) {
        for run in self.stretches(way.road.iter().copied(), 8.0) {
            self.painter.line(run.clone(), Stroke::new(6.5_f32, HALO));
            self.painter.line(run, Stroke::new(3.5_f32, RED));
        }
        if let Some(&end) = way.road.last() {
            self.painter.extend(egui::Shape::dashed_line(&[self.on(end), self.on(way.pin)], Stroke::new(2.0_f32, RED), 6.0, 5.0));
        }
    }

    /// A bridge the way a map has them, or a dotted line where one is wanted.
    fn bridges(&self) {
        let game = &self.play.game;
        for span in &game.world.spans {
            let (a, b) = (self.on(span.from.xz()), self.on(span.to.xz()));
            if !span.open() {
                self.painter.extend(egui::Shape::dotted_line(&[a, b], INK, 4.0, 1.1));
                continue;
            }
            let wide = (tango_core::world::spans::HALF * 2.0 * self.scale).max(3.0);
            self.painter.line_segment([a, b], Stroke::new(wide + 2.0, HALO));
            self.painter.line_segment([a, b], Stroke::new(wide, GRAVEL));
            let along = (b - a).normalized();
            let out = along.rot90() * (wide * 0.5 + 1.2);
            for side in [-1.0, 1.0] {
                let rail = [a - along * 2.0 + out * side * 1.6, a + out * side, b + out * side, b + along * 2.0 + out * side * 1.6];
                self.painter.line(rail.to_vec(), Stroke::new(1.4_f32, INK));
            }
        }
    }

    /// The ferry's line across the Narrows, once the rover knows of it.
    fn ferry(&mut self) {
        let play = self.play;
        let slip = |name: &str| name == tango_core::island::WEST_SLIP || name == tango_core::island::EAST_SLIP;
        let heard = play.game.world.places.iter().enumerate().any(|(i, p)| slip(p.name) && (play.game.found[i].is_some() || play.game.heard[i]));
        let Some(deck) = play.game.world.deck.as_ref().filter(|_| heard) else { return };
        self.painter.extend(egui::Shape::dashed_line(&[self.on(deck.west), self.on(deck.east)], Stroke::new(1.8_f32, WATER_INK), 6.0, 5.0));
        let at = self.on(deck.centre());
        // Seen from the side: a hull with a wheelhouse.
        let hull = [(-9.0, -1.0), (9.0, -1.0), (6.5, 5.0), (-6.5, 5.0)].map(|(x, y)| at + V2::new(x, y));
        self.painter.rect(Rect::from_min_max(at + V2::new(-4.0, -6.0), at + V2::new(2.0, -1.0)), 0.0, HALO, Stroke::new(1.2_f32, INK), egui::StrokeKind::Middle);
        self.painter.add(egui::Shape::convex_polygon(hull.to_vec(), WATER_INK, Stroke::new(1.2_f32, HALO)));
        let ferry = play.game.ferry;
        let word = if ferry.berth.is_some() { format!("Ferry sails {}", tango_core::ferry::hhmm(ferry.next.1)) } else { "Ferry".into() };
        self.name(at, 11.0, &word, 13.0, WATER_INK, true);
    }

    /// Whoever is waiting for something the rover has aboard.
    fn errands(&mut self) {
        let game = &self.play.game;
        for i in (0..game.items.len()).filter(|&i| game.aboard(i)) {
            let Some(e) = game.addressed(i).filter(|e| !e.find) else { continue };
            let p = &game.people[e.who];
            let at = self.on(e.collection.as_ref().map_or(p.at(), |(spot, _)| spot.at));
            self.painter.circle_stroke(at, 7.0, Stroke::new(4.5_f32, HALO));
            self.painter.circle_stroke(at, 7.0, Stroke::new(2.0_f32, RED));
            self.name(at, 10.0, &format!("{}, {}", p.name, e.what), 13.0, RED, false);
        }
    }

    /// The places the rover has been to or heard of.
    fn places(&mut self, pointer: Option<Pos2>) -> Option<usize> {
        let play = self.play;
        let carrying = play.game.item_of(ItemKind::Battery).is_some_and(|i| play.game.aboard(i));
        let mut known: Vec<_> = play.game.world.places.iter().enumerate().filter_map(|(i, place)| {
            let been = play.game.found[i].is_some() || (carrying && place.name == JETTY);
            (been || play.game.heard[i]).then(|| (self.on(place.pos), i, been))
        }).collect();
        // The marks first, so that no name is written over one.
        let clip = self.painter.clip_rect();
        for &(at, i, been) in &known {
            if clip.expand(20.0).contains(at) {
                self.mark(at, play.game.world.places[i].kind, play.game.world.places[i].charger && been, been);
                self.taken.push(Rect::from_center_size(at, V2::splat(13.0)));
            }
        }
        if let Some(pointer) = pointer {
            known.sort_by(|a, b| a.0.distance(pointer).total_cmp(&b.0.distance(pointer)));
        }
        for &(at, i, _) in &known {
            let place = &play.game.world.places[i];
            let (size, ink, water) = match place.kind {
                PlaceKind::Village | PlaceKind::Depot => (18.0, INK, false),
                PlaceKind::Water | PlaceKind::Shore => (14.0, WATER_INK, true),
                _ => (14.0, INK, false),
            };
            self.name(at, 9.0, place.name, size, ink, water);
        }
        known.first().filter(|k| pointer.is_some_and(|p| k.0.distance(p) < 13.0)).map(|k| k.1)
    }

    /// Hollow until the rover has been there. A bolt means a charging post.
    fn mark(&self, at: Pos2, kind: PlaceKind, charger: bool, been: bool) {
        let (fill, edge) = (if been { INK } else { HALO }, Stroke::new(1.6_f32, INK));
        self.painter.circle_filled(at, 8.0, HALO.gamma_multiply(0.75));
        if charger {
            self.painter.rect(Rect::from_center_size(at, V2::splat(13.0)), 2.5, INK, Stroke::NONE, egui::StrokeKind::Middle);
            let bolt = [(1.5, -5.0), (-3.0, 1.0), (-0.2, 1.0), (-1.5, 5.0), (3.0, -1.0), (0.2, -1.0)].map(|(x, y)| at + V2::new(x, y));
            // Two triangles, for it is not convex.
            self.painter.add(egui::Shape::convex_polygon(vec![bolt[0], bolt[1], bolt[2], bolt[5]], ASPHALT, Stroke::NONE));
            self.painter.add(egui::Shape::convex_polygon(vec![bolt[3], bolt[4], bolt[5], bolt[2]], ASPHALT, Stroke::NONE));
            return;
        }
        match kind {
            PlaceKind::Summit | PlaceKind::Lookout => {
                let peak = [(0.0, -5.5), (5.0, 4.0), (-5.0, 4.0)].map(|(x, y)| at + V2::new(x, y));
                self.painter.add(egui::Shape::convex_polygon(peak.to_vec(), fill, edge));
            }
            PlaceKind::Shelter | PlaceKind::Village | PlaceKind::Depot | PlaceKind::Ruin => {
                self.painter.rect(Rect::from_center_size(at, V2::splat(8.0)), 0.0, fill, edge, egui::StrokeKind::Middle);
            }
            PlaceKind::Water | PlaceKind::Shore => {
                self.painter.circle(at, 4.2, if been { WATER_INK } else { HALO }, Stroke::new(1.6_f32, WATER_INK));
            }
        }
    }

    fn rover(&self) {
        if !self.play.gps {
            return;
        }
        let rover = &self.play.game.rover;
        let at = self.on(Vec2::new(rover.pos.x, rover.pos.z));
        let h = rover.heading();
        let dir = V2::new(h.sin(), -h.cos());
        let side = V2::new(-dir.y, dir.x) * 7.5;
        let teal = Color32::from_rgb(14, 122, 118);
        for (back, out) in [(side, -1.0), (-side, 1.0)] {
            let half = vec![at + dir * 14.0, at - dir * 8.0 + back, at - dir * 4.0];
            let ink = if out > 0.0 { teal } else { Color32::from_rgb(24, 158, 150) };
            self.painter.add(egui::Shape::closed_line(half.clone(), Stroke::new(4.0_f32, HALO)));
            self.painter.add(egui::Shape::convex_polygon(half, ink, Stroke::NONE));
        }
    }

    /// How high the hills are, where nothing with a name stands already.
    fn tops(&mut self) {
        if self.scale < TOPS {
            return;
        }
        for top in self.sheets.tops().to_vec() {
            let at = self.on(top.xz());
            let peak = [(0.0, -3.5), (3.5, 2.5), (-3.5, 2.5)].map(|(x, y)| at + V2::new(x, y)).to_vec();
            if self.painter.clip_rect().contains(at) && !self.taken.iter().any(|t| t.contains(at)) {
                self.painter.add(egui::Shape::convex_polygon(peak, TRACK, Stroke::NONE));
                self.name(at, 5.0, &format!("{:.0} m", top.y), 14.0, Color32::from_rgb(74, 40, 20), false);
            }
        }
    }

    /// The names of roads and burns, along them, where there is length enough.
    fn road_names(&mut self) {
        if self.scale < NAMES {
            return;
        }
        let world = self.play.game.world.clone();
        let named = world.roads.iter().filter(|r| r.pts.len() > 40).map(|r| (r.name, &r.pts, INK, r.half_width))
            .chain(world.burns.iter().map(|b| (b.name, &b.pts, WATER_INK, 1.3)));
        for (name, pts, ink, half) in named {
            let words = self.words(name, 15.0, ink, ink == WATER_INK);
            let size = words.size();
            let clip = self.painter.clip_rect().shrink(20.0);
            let spots: Vec<Pos2> = pts.iter().map(|p| self.on(p.xz())).collect();
            let need = size.x * 0.5;
            // The straightest piece in view long enough to write along.
            let mut best: Option<(f32, Pos2, V2)> = None;
            for i in (0..spots.len()).step_by(4) {
                let ahead = (i..spots.len()).find(|&k| spots[k].distance(spots[i]) > need);
                let behind = (0..i).rev().find(|&k| spots[k].distance(spots[i]) > need);
                let (Some(a), Some(b)) = (ahead, behind) else { continue };
                if !clip.contains(spots[a]) || !clip.contains(spots[b]) {
                    continue;
                }
                let along = (spots[a] - spots[b]).normalized();
                let bend = (b..=a).map(|k| { let d = spots[k] - spots[b]; (d.x * along.y - d.y * along.x).abs() }).fold(0.0, f32::max);
                let middle = spots[b] + (spots[a] - spots[b]) * 0.5;
                if best.is_none_or(|(least, ..)| bend < least) {
                    best = Some((bend, middle, along));
                }
            }
            let Some((bend, middle, along)) = best.filter(|b| b.0 < 14.0) else { continue };
            let along = if along.x < 0.0 { -along } else { along };
            let up = V2::new(along.y, -along.x);
            let middle = middle + up * (bend + half * self.scale + 4.0 + size.y * 0.5);
            let (w, h) = (along.x.abs() * size.x + along.y.abs() * size.y, along.y.abs() * size.x + along.x.abs() * size.y);
            let room = Rect::from_center_size(middle, V2::new(w, h));
            if self.taken.iter().any(|t| t.intersects(room)) {
                continue;
            }
            self.taken.push(room);
            self.write(middle - along * size.x * 0.5 + up * size.y * 0.5, words, ink, along.angle());
        }
    }

    fn words(&self, text: &str, size: f32, ink: Color32, water: bool) -> Arc<egui::Galley> {
        let format = egui::text::TextFormat { font_id: FontId::proportional(size), color: ink, italics: water, ..Default::default() };
        self.painter.layout_job(egui::text::LayoutJob::single_section(text.into(), format))
    }

    /// Letters with a pale edge, to be read over anything.
    fn write(&self, at: Pos2, words: Arc<egui::Galley>, ink: Color32, angle: f32) {
        let text = |at: Pos2, ink: Color32| egui::epaint::TextShape::new(at, words.clone(), ink).with_override_text_color(ink).with_angle(angle);
        // Small letters would drown in a wide one.
        let wide = (words.size().y * 0.085).clamp(1.0, 1.8);
        for k in 0..8 {
            let out = V2::angled(k as f32 * std::f32::consts::FRAC_PI_4) * wide;
            self.painter.add(text(at + out, HALO));
        }
        self.painter.add(text(at, ink));
    }

    /// Write beside a mark, wherever there is room, or not at all.
    fn name(&mut self, at: Pos2, off: f32, text: &str, size: f32, ink: Color32, water: bool) {
        let clip = self.painter.clip_rect();
        if !clip.contains(at) {
            return;
        }
        let words = self.words(text, size, ink, water);
        let size = words.size();
        for from in [
            V2::new(off, -size.y / 2.0),
            V2::new(-off - size.x, -size.y / 2.0),
            V2::new(-size.x / 2.0, -off - size.y),
            V2::new(-size.x / 2.0, off),
        ] {
            let spot = Rect::from_min_size(at + from, size);
            if clip.contains_rect(spot) && !self.taken.iter().any(|t| t.intersects(spot)) {
                self.write(spot.min, words, ink, 0.0);
                self.taken.push(spot);
                return;
            }
        }
    }
}
