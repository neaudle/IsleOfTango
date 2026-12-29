// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The depot's chart of the islands, on the table and clipped to a corner of
//! the view. `drawing` is the sheet as it came from the pen, `hand` the
//! lettering and the small pictures, `notes` what the driver has scribbled
//! on it since. This file lays them out and answers the pointer.

use super::*;

mod drawing;
mod hand;
mod notes;

use drawing::{Frame, Survey, draw};
use hand::{Picture, letter, picture, width};

/// Paper with nothing on it.
const CLEAN: Color32 = Color32::from_rgb(238, 227, 203);
const PENCIL: Color32 = Color32::from_rgb(92, 88, 86);
const RED: Color32 = Color32::from_rgb(182, 62, 46);
const SEA: Color32 = Color32::from_rgb(70, 124, 128);
const OCHRE: Color32 = Color32::from_rgb(214, 160, 74);

/// Thin paint. Colours meet in linear light on the screen but egui thins
/// them in gamma, which would leave pale ones grey.
fn wash(c: Color32, much: f32) -> Color32 {
    use egui::ecolor::{gamma_u8_from_linear_f32 as gamma, linear_f32_from_gamma_u8 as linear};
    let thin = |v: u8| gamma(linear(v) * much);
    Color32::from_rgba_premultiplied(thin(c.r()), thin(c.g()), thin(c.b()), (much * 255.0) as u8)
}

/// The village by the bay, drawn again larger in the empty sea: where it
/// is, how much of it, how much larger, and where on the sheet that goes.
const HARBOUR: Rect = Rect { min: Pos2::new(2430.0, 2300.0), max: Pos2::new(2780.0, 2560.0) };
const LARGER: f32 = 4.0;
const INSET: Pos2 = Pos2::new(70.0, 2985.0);
/// The working copy comes in two sheets, each this wide, m.
const HALF: f32 = WORLD_W / 2.0;

/// The drawings, made once on a thread of their own from the moment the
/// game opens, so that opening the map never waits for the ink to dry.
#[derive(Default)]
pub(super) enum Chart {
    #[default]
    Unasked,
    Drawing(std::sync::mpsc::Receiver<[egui::ColorImage; 4]>),
    Drawn([egui::TextureHandle; 4]),
}

/// The whole sheet, the west and east working copies, and the harbour.
#[derive(Clone, Copy)]
pub(super) struct Sheets {
    whole: egui::TextureId,
    near: [egui::TextureId; 2],
    harbour: egui::TextureId,
}

fn drawings(world: &World) -> [egui::ColorImage; 4] {
    let survey = Survey::new(world);
    let half = Vec2::new(HALF, WORLD_D);
    let harbour = Vec2::new(HARBOUR.width(), HARBOUR.height());
    [
        Frame::of(Vec2::ZERO, Vec2::new(WORLD_W, WORLD_D), 0.25, true),
        Frame::of(Vec2::ZERO, half, 0.5, false),
        Frame::of(Vec2::new(HALF, 0.0), half, 0.5, false),
        Frame::of(Vec2::new(HARBOUR.min.x, HARBOUR.min.y), harbour, 1.4, false),
    ].map(|frame| draw(world, &survey, frame))
}

impl Chart {
    pub(super) fn start(&mut self, world: &std::sync::Arc<World>) {
        if matches!(self, Chart::Unasked) {
            let (done, wait) = std::sync::mpsc::channel();
            let world = world.clone();
            std::thread::spawn(move || {
                let _ = done.send(drawings(&world));
            });
            *self = Chart::Drawing(wait);
        }
    }

    /// The finished drawings, if they are ready. `now` waits for them.
    pub(super) fn sheets(&mut self, ctx: &egui::Context, now: bool) -> Option<Sheets> {
        if let Chart::Drawing(wait) = self {
            let images = if now { wait.recv().ok() } else { wait.try_recv().ok() }?;
            *self = Chart::Drawn(images.map(|image| ctx.load_texture("chart", image, egui::TextureOptions::LINEAR)));
        }
        let Chart::Drawn([whole, west, east, harbour]) = self else { return None };
        Some(Sheets { whole: whole.id(), near: [west.id(), east.id()], harbour: harbour.id() })
    }
}

/// The last place to go in the logbook: where the driver last knew for sure.
fn landmark(play: &Play) -> Option<(Vec2, &'static str)> {
    play.game.found.iter().zip(&play.game.world.places)
        .filter_map(|(time, place)| time.map(|t| (t, place)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, place)| (place.pos, place.name))
}

// Without GPS the clipping stays still until a pin moves or another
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
    /// What there is to read under the pointer: where, how near, what.
    slips: Vec<(Pos2, f32, String, Vec<String>)>,
}

impl View<'_> {
    fn new(painter: egui::Painter, play: &Play, origin: Pos2, scale: f32) -> View<'_> {
        View { painter, play, origin, scale, taken: Vec::new(), slips: Vec::new() }
    }

    fn on(&self, p: Vec2) -> Pos2 {
        self.origin + V2::new(p.x, p.y) * self.scale
    }

    fn sheet(&self, id: egui::TextureId, from: Pos2, span: V2) {
        let at = Rect::from_min_size(self.origin + from.to_vec2() * self.scale, span * self.scale);
        self.painter.image(id, at, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }

    /// Letter a name beside a picture, on whichever side has room.
    fn name(&mut self, at: Pos2, gap: f32, text: &str, cap: f32, ink: Color32) {
        let size = V2::new(width(text, cap), cap * 1.3);
        let clip = self.painter.clip_rect().shrink(4.0);
        let sides = [V2::new(gap, 0.0), V2::new(-gap - size.x, 0.0), V2::new(-size.x * 0.5, -gap - cap * 0.6), V2::new(-size.x * 0.5, gap + cap * 0.6)];
        let boxed = |by: V2| Rect::from_min_size(at + by - V2::new(0.0, size.y * 0.5), size);
        let free = |r: &Rect| clip.contains_rect(*r) && !self.taken.iter().any(|t| t.intersects(*r));
        let spot = sides.into_iter().map(boxed).find(free).unwrap_or_else(|| {
            let r = boxed(sides[0]);
            let by = V2::new((clip.right() - r.right()).min(0.0), (clip.bottom() - r.bottom()).min(0.0) + (clip.top() - r.top()).max(0.0));
            r.translate(by)
        });
        letter(&self.painter, spot.left_center(), text, cap, ink);
        self.taken.push(spot);
    }

    /// The places the rover has been to in ink, and in pencil the ones it
    /// has only read of on a signpost or been pointed to.
    fn places(&mut self, cap: f32, shown: impl Fn(Vec2) -> bool) {
        let play = self.play;
        let carrying = play.game.item_of(ItemKind::Battery).is_some_and(|i| play.game.aboard(i));
        let clip = self.painter.clip_rect();
        let known: Vec<(usize, Pos2, bool)> = play.game.world.places.iter().enumerate().filter_map(|(i, place)| {
            let been = play.game.found[i].is_some() || (carrying && place.name == JETTY);
            let at = self.on(place.pos);
            ((been || play.game.heard[i]) && shown(place.pos) && clip.contains(at)).then_some((i, at, been))
        }).collect();
        let r = cap * 0.95;
        for &(_, at, _) in &known {
            self.taken.push(Rect::from_center_size(at, V2::splat(r * 2.2)));
        }
        for (i, at, been) in known {
            let place = &play.game.world.places[i];
            let ink = if been { INK } else { PENCIL };
            if been {
                self.painter.circle_filled(at, r * 1.25, wash(CLEAN, 0.75));
                picture(&self.painter, at, picture_of(place), r, ink);
                if place.charger {
                    picture(&self.painter, at + V2::new(-r * 1.2, r * 0.9), Picture::Bolt, r * 0.55, ink);
                }
            } else {
                self.painter.circle(at, r * 0.45, wash(CLEAN, 0.7), Stroke::new(1.3_f32, ink));
            }
            self.name(at, r * 1.35, place.name, cap, ink);
            let (when, line) = match play.game.found[i] {
                Some(t) => (tango_core::inspect::stamp(t), place.note),
                None => ("Not been there yet.".into(), ""),
            };
            let mut lines = vec![when];
            lines.extend((!line.is_empty()).then(|| line.to_owned()));
            if place.charger && been {
                lines.push("There is a charging post.".into());
            }
            self.slips.push((at, r * 1.4, place.name.into(), lines));
        }
    }

    fn scribbles(&mut self, notes: &[notes::Note], shown: impl Fn(Vec2) -> bool) {
        for note in notes.iter().filter(|n| shown(n.at)) {
            // Beside the spot, so that whatever is there can still be read.
            let mut at = self.on(note.at);
            let r = 8.0;
            for by in [V2::ZERO, V2::new(17.0, 14.0), V2::new(-17.0, 14.0), V2::new(17.0, -16.0), V2::new(-17.0, -16.0), V2::new(0.0, 26.0), V2::new(0.0, -28.0)] {
                let there = Rect::from_center_size(at + by, V2::splat(r * 2.0));
                if !self.taken.iter().any(|t| t.intersects(there)) {
                    at += by;
                    break;
                }
            }
            self.taken.push(Rect::from_center_size(at, V2::splat(r * 2.0)));
            self.painter.circle_filled(at, r * 1.15, wash(CLEAN, 0.7));
            picture(&self.painter, at, note.picture, r, PENCIL);
            self.slips.push((at, r * 1.3, String::new(), note.lines.clone()));
        }
    }

    fn dashes(&self, points: &[Pos2], ink: Stroke) {
        self.painter.extend(egui::Shape::dashed_line(points, ink, 5.0, 4.0));
    }

    /// The ferry's line across the Narrows, once the rover knows of it.
    fn ferry(&mut self) {
        let play = self.play;
        let world = &play.game.world;
        let slip = |name: &str| name == tango_core::island::WEST_SLIP || name == tango_core::island::EAST_SLIP;
        let heard = world.places.iter().enumerate().any(|(i, p)| slip(p.name) && (play.game.found[i].is_some() || play.game.heard[i]));
        let Some(deck) = world.deck.as_ref().filter(|_| heard) else { return };
        self.dashes(&[self.on(deck.west), self.on(deck.east)], Stroke::new(1.4_f32, INK.gamma_multiply(0.7)));
        let boat = self.on(deck.centre());
        picture(&self.painter, boat, Picture::Slip, 9.0, INK);
        let ferry = play.game.ferry;
        let word = match ferry.berth {
            Some(_) => format!("Ferry sails {}", tango_core::ferry::hhmm(ferry.next.1)),
            None => "Ferry".to_string(),
        };
        let wide = width(&word, 9.0);
        self.taken.push(Rect::from_center_size(boat, V2::splat(20.0)));
        letter(&self.painter, boat + V2::new(-wide * 0.5, -19.0), &word, 9.0, INK);
    }

    /// Whoever is waiting for something the rover has aboard, the pin, and
    /// the rover itself if it carries a GPS.
    fn business(&mut self, cap: f32, shown: impl Fn(Vec2) -> bool) {
        let play = self.play;
        for i in (0..play.game.items.len()).filter(|&i| play.game.aboard(i)) {
            let Some(e) = play.game.addressed(i).filter(|e| !e.find) else { continue };
            let p = &play.game.people[e.who];
            if !shown(p.at()) {
                continue;
            }
            let at = self.on(p.at());
            self.painter.circle(at, cap * 0.7, OCHRE, Stroke::new(1.8_f32, RED));
            self.taken.push(Rect::from_center_size(at, V2::splat(cap * 1.6)));
            self.name(at, cap * 1.2, &format!("{}, {}", p.name, e.what), cap, RED);
        }
        if let Some(pin) = play.pin.filter(|p| shown(*p)) {
            let at = self.on(pin);
            let head = at + V2::new(3.0, -17.0);
            self.painter.line_segment([at, at + V2::new(9.0, -9.0)], Stroke::new(3.0_f32, INK.gamma_multiply(0.25)));
            self.painter.line_segment([at, head], Stroke::new(1.8_f32, INK));
            self.painter.circle(head, 5.5, RED, Stroke::new(1.0_f32, INK));
            self.painter.circle_filled(head + V2::new(-1.8, -1.8), 1.6, Color32::from_rgb(240, 170, 150));
        }
        let rover = &play.game.rover;
        let here = Vec2::new(rover.pos.x, rover.pos.z);
        if play.gps && shown(here) {
            let at = self.on(here);
            let h = rover.heading();
            let dir = V2::new(h.sin(), -h.cos());
            let side = V2::new(-dir.y, dir.x);
            let ink = Stroke::new(1.5_f32, CLEAN);
            for side in [side, -side] {
                self.painter.add(egui::Shape::convex_polygon(vec![at + dir * 11.0, at - dir * 3.0, at - dir * 7.0 + side * 7.0], Color32::from_rgb(20, 120, 116), ink));
            }
        }
    }
}

fn picture_of(place: &tango_core::world::Place) -> Picture {
    use tango_core::world::PlaceKind::*;
    match place.kind {
        Depot => Picture::Depot,
        Village => Picture::Village,
        Shelter => Picture::Hut,
        Lookout | Ruin => Picture::Cairn,
        Summit => Picture::Summit,
        Water => Picture::Water,
        Shore if place.name == JETTY => Picture::Jetty,
        Shore if place.name == tango_core::island::WEST_SLIP || place.name == tango_core::island::EAST_SLIP => Picture::Slip,
        Shore => Picture::Shore,
    }
}

pub(super) fn map_panel(ctx: &egui::Context, play: &mut Play, sheets: Sheets) {
    if play.panel == Panel::None {
        clipping(ctx, play, sheets);
    } else {
        table(ctx, play, sheets);
    }
}

/// A north-up piece of the working copy beside the road.
fn clipping(ctx: &egui::Context, play: &Play, sheets: Sheets) {
    let screen = ctx.content_rect();
    let wide = (screen.width() * 0.25).min(screen.height() * 0.45).clamp(160.0, 320.0);
    egui::Area::new(egui::Id::new("minimap")).anchor(Align2::RIGHT_TOP, [-18.0, 18.0]).interactable(false).show(ctx, |ui| {
        sheet().inner_margin(5.0).show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(V2::new(wide, wide * 0.68), egui::Sense::hover());
            let scale = wide / 800.0;
            let focus = chart_focus(play);
            let mut view = View::new(ui.painter_at(rect), play, rect.center() - V2::new(focus.x, focus.y) * scale, scale);
            for (n, id) in sheets.near.into_iter().enumerate() {
                view.sheet(id, Pos2::new(HALF * n as f32, 0.0), V2::new(HALF, WORLD_D));
            }
            view.ferry();
            view.places(8.5, |_| true);
            view.business(8.5, |_| true);
            let footer = ui.allocate_space(V2::new(wide, 15.0)).1;
            let mode = if play.gps { "GPS" } else if play.pin.is_some() { "Pin" } else { "Landmark" };
            north(ui.painter(), footer.left_center() + V2::new(6.0, 0.0), 6.0);
            letter(ui.painter(), footer.left_center() + V2::new(18.0, 0.0), mode, 8.5, INK);
            scale_bar(ui.painter(), footer.right_center() - V2::X * 2.0, 200.0 * scale, "200 m");
        });
    });
}

/// The whole sheet, unfolded.
fn table(ctx: &egui::Context, play: &mut Play, sheets: Sheets) {
    let screen = ctx.content_rect();
    let wide = (screen.width() - 64.0).min((screen.height() - 100.0) * WORLD_W / WORLD_D).clamp(200.0, 1240.0);
    egui::Area::new(egui::Id::new("map")).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        sheet().inner_margin(10.0).show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(V2::new(wide, wide * WORLD_D / WORLD_W), egui::Sense::click());
            let scale = rect.width() / WORLD_W;
            let inset = Rect::from_min_size(rect.min + INSET.to_vec2() * scale, HARBOUR.size() * scale * LARGER);
            let cap = (rect.width() / 125.0).clamp(6.5, 10.0);
            let notes = notes::notes(&play.game);
            let in_harbour = |p: Vec2| HARBOUR.contains(Pos2::new(p.x, p.y));

            let mut view = View::new(ui.painter_at(rect), play, rect.min, scale);
            view.sheet(sheets.whole, Pos2::ZERO, V2::new(WORLD_W, WORLD_D));
            margin(&view.painter, rect, scale, cap);
            let village = Rect::from_min_max(rect.min + HARBOUR.min.to_vec2() * scale, rect.min + HARBOUR.max.to_vec2() * scale);
            view.taken.extend([village, inset]);
            view.painter.rect_stroke(village, 1.0, Stroke::new(1.2_f32, INK), egui::StrokeKind::Middle);
            for (from, to) in [(village.left_top(), inset.left_top()), (village.right_bottom(), inset.right_bottom())] {
                view.dashes(&[from, to], Stroke::new(1.0_f32, PENCIL.gamma_multiply(0.7)));
            }
            view.ferry();
            if let Some(pin) = play.pin {
                view.way(ui.ctx(), pin, cap);
            }
            view.places(cap, |p| !in_harbour(p));
            view.business(cap, |p| !in_harbour(p));
            view.scribbles(&notes, |p| !in_harbour(p));

            // The harbour, on a slip of its own.
            let close = scale * LARGER;
            let mut near = View::new(ui.painter_at(inset.expand(2.0)), play, inset.min - HARBOUR.min.to_vec2() * close, close);
            near.sheet(sheets.harbour, HARBOUR.min, HARBOUR.size());
            near.painter.rect_stroke(inset, 0.0, Stroke::new(2.0_f32, INK), egui::StrokeKind::Middle);
            // Its name lies in the bay, clear of the houses.
            let foot = inset.left_bottom() + V2::new(8.0, -cap * 1.3);
            letter(&near.painter, foot, "Saltgrass", cap * 1.15, INK);
            near.taken.push(Rect::from_min_size(foot - V2::Y * cap, V2::new(width("Saltgrass", cap * 1.15) + 4.0, cap * 2.0)));
            near.places(cap, in_harbour);
            near.business(cap, in_harbour);
            near.scribbles(&notes, in_harbour);

            let mut slips = std::mem::take(&mut view.slips);
            slips.append(&mut near.slips);
            // The left stick's crosshair reads the chart as a pointer does.
            let cross = play.pad.chart.filter(|_| play.pad.active).map(|at| {
                let (view, painter) = if in_harbour(at) { (&near, &near.painter) } else { (&view, &view.painter) };
                let c = view.on(at);
                for stroke in [Stroke::new(5.0_f32, CLEAN), Stroke::new(2.0_f32, INK)] {
                    painter.circle_stroke(c, 10.0, stroke);
                    for way in [V2::X, V2::Y, -V2::X, -V2::Y] {
                        painter.line_segment([c + way * 6.0, c + way * 17.0], stroke);
                    }
                }
                c
            });
            if let Some(at) = cross.or(response.hover_pos()) {
                let near = slips.iter().filter(|s| s.0.distance(at) < s.1 + 4.0).min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)));
                if let Some((at, r, title, lines)) = near {
                    slip(ctx, rect, *at, *r, title, lines);
                }
            }
            if response.clicked() && let Some(at) = response.interact_pointer_pos() {
                play.toggle_pin(under(rect, at));
            }
            strip(ui, play, wide);
        });
    });
}

/// The spot on the island under a spot on the sheet.
fn under(sheet: Rect, at: Pos2) -> Vec2 {
    let p = (at - sheet.min) / (sheet.width() / WORLD_W);
    let inset = Rect::from_min_size(INSET, HARBOUR.size() * LARGER);
    let p = if inset.contains(p.to_pos2()) { HARBOUR.min + (p.to_pos2() - INSET) / LARGER } else { p.to_pos2() };
    Vec2::new(p.x, p.y)
}

impl View<'_> {
    /// The way to the pin by road, pencilled in from the last landmark, or
    /// from the rover itself if it carries a GPS.
    fn way(&mut self, ctx: &egui::Context, pin: Vec2, cap: f32) {
        let (from, whence) = if self.play.gps {
            ((chart_focus(self.play) / 40.0).round() * 40.0, "here")
        } else {
            let Some((at, name)) = landmark(self.play) else { return };
            (at, name)
        };
        // Nobody drives across the Narrows.
        if (from.x < HALF) != (pin.x < HALF) || from.distance(pin) < 120.0 {
            return;
        }
        let id = egui::Id::new("way");
        type Way = (Vec2, Vec2, std::sync::Arc<Vec<Vec2>>);
        let kept: Option<Way> = ctx.data(|d| d.get_temp(id));
        let road = match kept.filter(|k| k.0 == from && k.1 == pin) {
            Some(k) => k.2,
            None => {
                let mut road = self.play.game.world.route(from, pin);
                road.pop();
                let road = std::sync::Arc::new(road);
                ctx.data_mut(|d| d.insert_temp::<Way>(id, (from, pin, road.clone())));
                road
            }
        };
        let Some(&end) = road.last() else { return };
        let mut line: Vec<Pos2> = road.iter().map(|p| self.on(*p)).collect();
        line.push(self.on(pin));
        self.dashes(&line, Stroke::new(4.0_f32, wash(CLEAN, 0.8)));
        self.dashes(&line, Stroke::new(1.8_f32, RED));
        let far: f32 = road.windows(2).map(|w| w[0].distance(w[1])).sum();
        let rough = end.distance(pin);
        let mut word = format!("{:.1} km by road from {whence}", far / 1000.0);
        if rough > 80.0 {
            word += &format!(", {:.0} m off it", (rough / 50.0).round() * 50.0);
        }
        let at = self.on(pin);
        self.taken.push(Rect::from_center_size(at - V2::Y * 9.0, V2::new(16.0, 26.0)));
        self.name(at, 13.0, &word, cap * 0.9, RED);
    }
}

/// What goes round the outside of any chart: whose it is, which way up,
/// how far, and what the lines mean.
fn margin(painter: &egui::Painter, rect: Rect, scale: f32, cap: f32) {
    let on = |x: f32, y: f32| rect.min + V2::new(x, y) * scale;
    let at = on(230.0, 290.0);
    letter(painter, at, "Tango", cap * 2.7, INK);
    letter(painter, at + V2::new(1.0, cap * 2.7), "and the low island", cap * 1.05, INK);
    letter(painter, at + V2::new(1.0, cap * 4.7), "Depot copy. Put it back.", cap * 0.8, RED);
    // The roads, in the order a driver would choose them.
    for (n, word) in ["Made road", "Gravel", "Rough track"].into_iter().enumerate() {
        let y = at.y + cap * (7.4 + 1.8 * n as f32);
        let (a, b) = (Pos2::new(at.x, y), Pos2::new(at.x + cap * 3.4, y));
        match n {
            0 => {
                painter.line_segment([a, b], Stroke::new(4.2_f32, INK));
                painter.line_segment([a, b], Stroke::new(2.0_f32, OCHRE));
            }
            1 => {
                painter.line_segment([a, b], Stroke::new(2.8_f32, INK));
                painter.line_segment([a, b], Stroke::new(0.9_f32, CLEAN));
            }
            _ => painter.extend(egui::Shape::dashed_line(&[a, b], Stroke::new(1.4_f32, INK), 4.0, 3.0)),
        }
        letter(painter, Pos2::new(b.x + cap, y), word, cap * 0.85, INK);
    }
    north(painter, on(4480.0, 620.0), cap * 3.0);
    scale_bar(painter, rect.right_bottom() - V2::new(cap * 2.6, cap * 2.4), 1000.0 * scale, "1 km");
}

/// A compass needle, inked on its dark side.
fn north(painter: &egui::Painter, at: Pos2, r: f32) {
    let ink = Stroke::new((r * 0.05).max(1.0), INK);
    let p = |x: f32, y: f32| at + V2::new(x, y) * r;
    if r > 12.0 {
        painter.circle_stroke(at, r * 0.72, ink);
        painter.circle_stroke(at, r * 0.8, ink);
        for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0)] {
            painter.line_segment([p(x * 0.62, y * 0.62), p(x, y)], ink);
        }
        let wide = width("N", r * 0.42);
        letter(painter, p(0.0, -1.42) - V2::X * wide * 0.35, "N", r * 0.42, INK);
    }
    painter.add(egui::Shape::convex_polygon(vec![p(0.0, -1.1), p(0.0, 0.7), p(-0.26, 0.0)], CLEAN, ink));
    painter.add(egui::Shape::convex_polygon(vec![p(0.0, -1.1), p(0.26, 0.0), p(0.0, 0.7)], INK, ink));
}

/// Black and white by turns, as on a surveyor's staff.
fn scale_bar(painter: &egui::Painter, end: Pos2, length: f32, label: &str) {
    let start = end - V2::new(length, 0.0);
    for k in 0..4 {
        let at = Rect::from_min_size(start + V2::new(length * k as f32 / 4.0, -2.5), V2::new(length / 4.0, 5.0));
        painter.rect(at, 0.0, if k % 2 == 0 { INK } else { CLEAN }, Stroke::new(1.0_f32, INK), egui::StrokeKind::Middle);
    }
    letter(painter, start - V2::X * (width(label, 8.0) + 8.0), label, 8.0, INK);
}

/// A slip of paper laid beside whatever is being looked at.
fn slip(ctx: &egui::Context, sheet: Rect, at: Pos2, r: f32, title: &str, lines: &[String]) {
    let right = at.x < sheet.center().x;
    let pivot = match (right, at.y < sheet.center().y) {
        (true, true) => Align2::LEFT_TOP,
        (true, false) => Align2::LEFT_BOTTOM,
        (false, true) => Align2::RIGHT_TOP,
        (false, false) => Align2::RIGHT_BOTTOM,
    };
    let by = V2::new(if right { r + 8.0 } else { -r - 8.0 }, 0.0);
    egui::Area::new(egui::Id::new("slip")).order(egui::Order::Foreground).pivot(pivot).fixed_pos(at + by).interactable(false).show(ctx, |ui| {
        egui::Frame::new().fill(Color32::from_rgb(248, 241, 222)).stroke(Stroke::new(1.5_f32, INK)).inner_margin(10.0).show(ui, |ui| {
            ui.set_max_width(300.0);
            if !title.is_empty() {
                let (row, _) = ui.allocate_exact_size(V2::new(width(title, 11.0) + 4.0, 17.0), egui::Sense::hover());
                letter(ui.painter(), row.left_center(), title, 11.0, INK);
            }
            for (n, line) in lines.iter().enumerate() {
                let faint = !title.is_empty() && n == 0;
                ui.label(RichText::new(line).font(FontId::proportional(if faint { 12.0 } else { 14.0 })).color(if faint { PENCIL } else { INK }));
            }
        });
    });
}

/// What can be done with the chart, along its lower edge.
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
    fn the_harbour_slip_pins_the_same_ground_as_the_sheet() {
        let sheet = Rect::from_min_size(Pos2::new(100.0, 60.0), V2::new(1240.0, 620.0));
        let scale = sheet.width() / WORLD_W;
        let depot = tango_core::world::World::new(42).places[0].pos;
        let plain = sheet.min + V2::new(depot.x, depot.y) * scale;
        let slipped = sheet.min + (INSET.to_vec2() + (Pos2::new(depot.x, depot.y) - HARBOUR.min) * LARGER) * scale;
        assert!(under(sheet, plain).distance(depot) < 0.1);
        assert!(under(sheet, slipped).distance(depot) < 0.1);
        // It lies on open water, all of it on the paper.
        assert!(INSET.y + HARBOUR.height() * LARGER < WORLD_D);
    }

    #[test]
    fn pointing_at_the_depot_reads_its_slip() {
        let mut play = Play::fresh(42);
        play.panel = Panel::Map;
        play.game.found[0] = Some(0.0);
        let depot = play.game.world.places[0].pos;
        let id = egui::TextureId::default();
        let sheets = Sheets { whole: id, near: [id; 2], harbour: id };
        let ctx = egui::Context::default();
        let mut look = |at: Option<Pos2>| {
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, V2::new(1440.0, 900.0))),
                    events: at.map(egui::Event::PointerMoved).into_iter().collect(),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| table(ctx, &mut play, sheets));
            }
            let shown = ctx.memory(|m| m.areas().visible_layer_ids().iter().any(|l| l.id == egui::Id::new("slip")));
            (shown, ctx.memory(|m| m.area_rect(egui::Id::new("map"))).unwrap())
        };
        let (shown, map) = look(None);
        assert!(!shown);
        let scale = 1240.0 / WORLD_W;
        let sheet = map.min + V2::splat(12.0);
        let at = sheet + (INSET.to_vec2() + (Pos2::new(depot.x, depot.y) - HARBOUR.min) * LARGER) * scale;
        assert!(look(Some(at)).0, "nothing to read at {at}");
        assert!(!look(Some(map.center())).0);
    }

    #[test]
    fn a_name_moves_aside_for_one_already_there() {
        let play = Play::fresh(42);
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let clip = Rect::from_min_size(Pos2::ZERO, V2::splat(600.0));
            let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(clip);
            let mut view = View::new(painter, &play, Pos2::ZERO, 0.1);
            for _ in 0..4 {
                view.name(Pos2::new(300.0, 300.0), 12.0, "Windy Saddle", 9.0, INK);
            }
            for (i, a) in view.taken.iter().enumerate() {
                assert!(clip.contains_rect(*a));
                assert!(view.taken[..i].iter().all(|b| !a.intersects(*b)), "{:?}", view.taken);
            }
        });
    }
}
