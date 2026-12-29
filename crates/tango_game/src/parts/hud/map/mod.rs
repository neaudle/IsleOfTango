// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The map: both islands as they really lie, filling the screen, to be moved
//! about and looked into. `sheet` draws the ground and `view` what is ruled
//! and lettered over it. This holds where the player is looking and what they
//! can do there. The mini map is a small window on the same thing.

mod sheet;
mod view;

pub use sheet::Sheets;

use super::*;
use view::{View, Way};

/// Metres across the map from edge to edge, at its closest and when it is
/// first opened. It goes out until both islands are in sight.
const CLOSEST: f32 = 150.0;
const OPENED: f32 = 4600.0;

/// Which part of the map is open, and what the hands are doing to it.
pub struct Chart {
    pub centre: Vec2,
    /// Metres from one side of the screen to the other, and what the player
    /// has asked for: it gets there in a moment.
    pub across: f32,
    pub goal: f32,
    /// Moving over it, in shares of a second at full speed, and closer in, in
    /// doublings. The hands add to these, and drawing the map spends them.
    pub push: Vec2,
    pub zoom: f32,
    /// Sheets not drawn yet, for a playtest to wait on.
    pub owed: usize,
    /// What it was opened on, and the pin it has shown.
    focus: Option<Vec2>,
    pin: Option<Vec2>,
    pass: u64,
}

impl Default for Chart {
    fn default() -> Chart {
        Chart { centre: tango_core::island::START, across: OPENED, goal: OPENED, push: Vec2::ZERO, zoom: 0.0, owed: 0, focus: None, pin: None, pass: 0 }
    }
}

impl Chart {
    /// Go straight to a piece of the island.
    pub fn show(&mut self, at: Vec2, across: f32) {
        (self.centre, self.across, self.goal, self.focus) = (at, across, across, Some(at));
        self.pass = u64::MAX;
    }

    /// How near on the ground is near enough to mean the same thing, m.
    fn near(&self) -> f32 {
        (self.across * 0.014).clamp(3.0, 110.0)
    }

    /// Move and zoom as asked, keeping what is under `anchor` there.
    fn settle(&mut self, rect: Rect, anchor: Pos2, dt: f32) {
        let whole = WORLD_W.max(WORLD_D * rect.aspect_ratio());
        self.goal = (self.goal * (-std::mem::take(&mut self.zoom)).exp2()).clamp(CLOSEST, whole);
        let out = anchor - rect.center();
        let out = Vec2::new(out.x, out.y) / rect.width();
        let held = self.centre + out * self.across;
        self.across = self.goal * (self.across / self.goal).powf((-dt * 16.0).exp());
        if (self.across / self.goal - 1.0).abs() < 0.002 {
            self.across = self.goal;
        }
        self.centre = held - out * self.across + std::mem::take(&mut self.push) * self.across * 0.7;
        self.stay_in(rect);
    }

    /// The sea does not go on for ever.
    fn stay_in(&mut self, rect: Rect) {
        let half = Vec2::new(self.across, self.across / rect.aspect_ratio()) * 0.5;
        let all = Vec2::new(WORLD_W, WORLD_D);
        let least = half.min(all * 0.5);
        self.centre = self.centre.clamp(least, all - least);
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

/// Drop a pin, or lift the one that is there. Close to a place the rover
/// knows, it goes on the place.
pub(crate) fn pin_at(play: &mut Play, at: Vec2) {
    let near = play.chart.near();
    if play.pin.is_some_and(|old| old.distance(at) < near) {
        play.pin = None;
        return;
    }
    let game = &play.game;
    let named = game.world.places.iter().enumerate()
        .filter(|(i, _)| game.found[*i].is_some() || game.heard[*i])
        .map(|(_, p)| p.pos)
        .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
        .filter(|p| p.distance(at) < near);
    play.pin = Some(named.unwrap_or(at));
    // It is where the player is looking already.
    play.chart.pin = play.pin;
}

/// A north-up piece of the map beside the road.
pub(super) fn mini_map(ctx: &egui::Context, play: &Play, sheets: &mut Sheets) {
    let screen = ctx.content_rect();
    let wide = (screen.width() * 0.25).min(screen.height() * 0.45).clamp(160.0, 320.0);
    egui::Area::new(egui::Id::new("minimap")).anchor(Align2::RIGHT_TOP, [-18.0, 18.0]).interactable(false).show(ctx, |ui| {
        sheet().inner_margin(5.0).show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(V2::new(wide, wide * 0.68), egui::Sense::hover());
            let scale = wide / 800.0;
            let focus = chart_focus(play);
            let origin = rect.center() - V2::new(focus.x, focus.y) * scale;
            let way = Way::to_pin(ctx, play);
            View { painter: ui.painter_at(rect), play, sheets, origin, scale, taken: Vec::new() }.draw(way.as_ref(), None);
            let about = if play.gps { "GPS" } else if play.pin.is_some() { "Pin" } else { "Landmark" };
            ui.label(RichText::new(about).font(FontId::proportional(13.0)).color(INK));
        });
    });
}

/// The whole screen of map, with the pointer to move it and drop a pin.
pub(super) fn map_panel(ctx: &egui::Context, play: &mut Play, sheets: &mut Sheets) {
    let screen = ctx.content_rect();
    let pass = ctx.cumulative_pass_nr();
    let opened = play.chart.pass != u64::MAX && pass > play.chart.pass + 1;
    play.chart.pass = pass;
    // It opens where it was left, unless the rover or the pin has moved on.
    let focus = chart_focus(play);
    if play.chart.focus.is_none() {
        // Most of the island is in the picture the first time.
        play.chart.centre = Vec2::new(focus.x, (focus.y + WORLD_D * 0.5) * 0.5);
        play.chart.focus = Some(focus);
    } else if opened && play.chart.focus.is_some_and(|f| f.distance(focus) > 150.0) {
        (play.chart.centre, play.chart.focus) = (focus, Some(focus));
    }
    if std::mem::replace(&mut play.chart.pin, play.pin) != play.pin && let Some(pin) = play.pin {
        play.chart.centre = pin;
    }
    egui::Area::new(egui::Id::new("map")).fixed_pos(screen.min).show(ctx, |ui| {
        let (rect, response) = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
        let cross = play.pad.chart.filter(|_| play.pad.active);
        let on = |chart: &Chart, p: Vec2| rect.center() + V2::new(p.x - chart.centre.x, p.y - chart.centre.y) * rect.width() / chart.across;
        let anchor = cross.map(|c| on(&play.chart, c)).or(response.hover_pos()).unwrap_or(rect.center());
        let drag = response.drag_delta() * play.chart.across / rect.width();
        play.chart.centre -= Vec2::new(drag.x, drag.y);
        play.chart.settle(rect, anchor, ui.input(|i| i.stable_dt).min(0.05));
        // The map follows the crosshair out towards its edges.
        if let Some(c) = cross {
            let half = Vec2::new(play.chart.across, play.chart.across / rect.aspect_ratio()) * 0.32;
            play.chart.centre = play.chart.centre.clamp(c - half, c + half);
            play.chart.stay_in(rect);
        }
        let scale = rect.width() / play.chart.across;
        let origin = rect.center() - V2::new(play.chart.centre.x, play.chart.centre.y) * scale;
        let ground = |p: Pos2| { let p = (p - origin) / scale; Vec2::new(p.x, p.y) };
        let cross = cross.map(|c| on(&play.chart, c));
        let pointer = cross.or(response.hover_pos());
        let way = Way::to_pin(ctx, play);
        let mut view = View { painter: ui.painter_at(rect), play, sheets, origin, scale, taken: Vec::new() };
        let under = view.draw(way.as_ref(), pointer);
        if let Some(c) = cross {
            for (wide, ink) in [(5.0_f32, PAPER), (2.0, INK)] {
                view.painter.circle_stroke(c, 10.0, Stroke::new(wide, ink));
                for way in [V2::X, V2::Y, -V2::X, -V2::Y] {
                    view.painter.line_segment([c + way * 6.0, c + way * 17.0], Stroke::new(wide, ink));
                }
            }
        }
        play.chart.owed = sheets.owed();
        if response.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if response.clicked() && let Some(at) = response.interact_pointer_pos() {
            pin_at(play, ground(at));
        }
        reading(ui, play, rect, scale, pointer.map(ground));
        if let (Some(under), Some(at)) = (under, pointer) {
            known(ui, play, rect, under, at);
        }
        strip(ui, play, rect, way.as_ref());
    });
}

/// What the rover knows of a place, beside its mark.
fn known(ui: &mut egui::Ui, play: &Play, rect: Rect, place: usize, at: Pos2) {
    const WIDE: f32 = 300.0;
    let place_ = &play.game.world.places[place];
    let note = if play.game.found[place].is_some() { place_.note } else { "Only heard of so far." };
    let right = at.x + WIDE + 60.0 < rect.max.x;
    let left = if right { at.x + 22.0 } else { at.x - 48.0 - WIDE };
    let job = ui.painter().layout(note.into(), FontId::proportional(14.0), INK, WIDE);
    let title = ui.painter().layout_no_wrap(place_.name.into(), FontId::proportional(18.0), INK);
    let size = V2::new(job.size().x.max(title.size().x), title.size().y + 4.0 + job.size().y);
    let top = (at.y + 14.0).min(rect.max.y - size.y - 110.0).max(rect.min.y + 20.0);
    let card = Rect::from_min_size(Pos2::new(left, top), size);
    ui.painter().rect(card.expand(12.0), 3.0, PAPER, Stroke::new(1.5_f32, INK), egui::StrokeKind::Middle);
    let under = card.min + V2::new(0.0, title.size().y + 4.0);
    ui.painter().galley(card.min, title, INK);
    ui.painter().galley(under, job, INK);
}

/// Bottom right: how long a kilometre is, and what lies under the pointer.
fn reading(ui: &egui::Ui, play: &Play, rect: Rect, scale: f32, at: Option<Vec2>) {
    let long = [20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0].into_iter().rfind(|m| m * scale < 170.0).unwrap_or(20.0);
    let word = if long < 1000.0 { format!("{long:.0} m") } else { format!("{:.0} km", long / 1000.0) };
    let ground = at.filter(|p| (0.0..WORLD_W).contains(&p.x) && (0.0..WORLD_D).contains(&p.y)).map(|p| {
        let g = play.game.world.survey(p.x, p.y);
        match g.water {
            Some(level) if level > 0.0 => "Lake".to_string(),
            Some(_) if g.height > -tango_core::tide::RANGE => "Bare at low tide".into(),
            Some(_) => "Sea".into(),
            None => {
                let mut name = g.surface.name().to_lowercase();
                name[..1].make_ascii_uppercase();
                format!("{name}, {:.0} m up", g.height)
            }
        }
    });
    let p = ui.painter();
    let ink = |text: String| p.layout_no_wrap(text, FontId::proportional(14.0), INK);
    let (word, ground) = (ink(word), ink(ground.unwrap_or_default()));
    let bar = long * scale;
    let size = V2::new(bar.max(ground.size().x), if at.is_some() { 44.0 } else { 23.0 });
    let plate = Rect::from_min_size(rect.max - V2::new(30.0, 28.0) - size, size);
    p.rect_filled(plate.expand2(V2::new(12.0, 8.0)), 3.0, PAPER.gamma_multiply(0.93));
    p.galley(Pos2::new(plate.max.x - ground.size().x, plate.min.y), ground, INK);
    let (a, b) = (Pos2::new(plate.max.x - bar, plate.max.y), plate.max);
    let tick = V2::new(0.0, -6.0);
    p.line(vec![a + tick, a, b, b + tick], Stroke::new(1.8_f32, INK));
    p.galley(Pos2::new(b.x - bar * 0.5 - word.size().x * 0.5, b.y - 3.0 - word.size().y), word, INK);
}

/// Bottom left: the road to the pin, and what can be done with the map.
fn strip(ui: &mut egui::Ui, play: &mut Play, rect: Rect, way: Option<&Way>) {
    // It stands on the lower edge, as tall as it turned out to be last time.
    let id = egui::Id::new("map-strip");
    let tall = ui.data(|d| d.get_temp(id)).unwrap_or(34.0);
    let room = Rect::from_min_max(Pos2::new(rect.min.x + 18.0, rect.max.y - 18.0 - tall), rect.max - V2::new(260.0, 18.0));
    let strip = ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| {
        egui::Frame::new().fill(PAPER.gamma_multiply(0.93)).corner_radius(3.0).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.visuals_mut().override_text_color = Some(INK);
            if let Some(way) = way {
                profile(ui, way);
                ui.label(RichText::new(way.words()).size(15.0));
                ui.add_space(4.0);
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(clock_text(play)).font(mono(13.0)));
                ui.separator();
                ui.label(play.pad.say("Drag or <W><A><S><D> move   Scroll zoom   Click pin   <L> logbook   <M> close", "LS move   {LT} {RT} zoom   {A} pin   {RB} logbook   {B} close"));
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
        });
    });
    ui.data_mut(|d| d.insert_temp(id, strip.response.rect.height()));
}

/// The ups and downs of the road to the pin, start to end.
fn profile(ui: &mut egui::Ui, way: &Way) {
    let (rect, _) = ui.allocate_exact_size(V2::new(360.0_f32.min(ui.available_width()), 46.0), egui::Sense::hover());
    let heights = &way.heights;
    if heights.len() < 2 {
        return;
    }
    let (low, high) = heights.iter().fold((f32::MAX, f32::MIN), |(a, b), h| (a.min(*h), b.max(*h)));
    // A flat road looks flat: no less than 60 m from bottom to top.
    let tall = (high - low).max(60.0);
    let steps = 120.min(heights.len());
    let line: Vec<Pos2> = (0..steps).map(|k| {
        let share = k as f32 / (steps - 1) as f32;
        let h = heights[(share * (heights.len() - 1) as f32) as usize];
        Pos2::new(rect.min.x + share * rect.width(), rect.max.y - 2.0 - (h - low) / tall * (rect.height() - 8.0))
    }).collect();
    // The hill under it is one piece, or the joins would show.
    let mut hill = egui::Mesh::default();
    for (k, p) in line.iter().enumerate() {
        let k = k as u32 * 2;
        hill.colored_vertex(*p, Color32::from_rgb(214, 190, 142));
        hill.colored_vertex(Pos2::new(p.x, rect.max.y), Color32::from_rgb(214, 190, 142));
        if k > 0 {
            hill.add_triangle(k - 2, k - 1, k);
            hill.add_triangle(k - 1, k, k + 1);
        }
    }
    ui.painter().add(hill);
    ui.painter().line(line, Stroke::new(2.0_f32, Color32::from_rgb(112, 70, 42)));
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1440.0, 900.0));

    fn frame(ctx: &egui::Context, play: &mut Play, sheets: &mut Sheets, events: Vec<egui::Event>) {
        let input = egui::RawInput { screen_rect: Some(SCREEN), events, ..Default::default() };
        let _ = ctx.run(input, |ctx| map_panel(ctx, play, sheets));
    }

    fn where_is(play: &Play, p: Vec2) -> Pos2 {
        let off = (p - play.chart.centre) * SCREEN.width() / play.chart.across;
        SCREEN.center() + V2::new(off.x, off.y)
    }

    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    #[test]
    fn a_click_pins_the_ground_beneath_it_and_a_drag_only_moves_the_map() {
        let mut play = Play::fresh(42);
        play.panel = Panel::Map;
        let (ctx, mut sheets) = (egui::Context::default(), Sheets::default());
        for _ in 0..3 {
            frame(&ctx, &mut play, &mut sheets, vec![]);
        }
        let hill = Vec2::new(2700.0, 1700.0);
        let pos = where_is(&play, hill);
        for pressed in [true, false] {
            frame(&ctx, &mut play, &mut sheets, vec![egui::Event::PointerMoved(pos), button(pos, pressed)]);
        }
        assert!(play.pin.unwrap().distance(hill) < 5.0, "{:?} is not {hill}", play.pin);
        let (pin, to) = (play.pin, pos + V2::new(-200.0, -90.0));
        frame(&ctx, &mut play, &mut sheets, vec![button(pos, true)]);
        frame(&ctx, &mut play, &mut sheets, vec![egui::Event::PointerMoved(to)]);
        frame(&ctx, &mut play, &mut sheets, vec![button(to, false)]);
        frame(&ctx, &mut play, &mut sheets, vec![]);
        assert_eq!(play.pin, pin);
        assert!(where_is(&play, hill).distance(to) < 1.5, "the hill comes along under the hand");
    }

    #[test]
    fn zooming_keeps_what_is_under_the_pointer() {
        let mut play = Play::fresh(42);
        let (ctx, mut sheets) = (egui::Context::default(), Sheets::default());
        frame(&ctx, &mut play, &mut sheets, vec![]);
        let hill = Vec2::new(2700.0, 1700.0);
        let pos = where_is(&play, hill);
        let before = play.chart.across;
        frame(&ctx, &mut play, &mut sheets, vec![egui::Event::PointerMoved(pos)]);
        play.chart.zoom += 2.0;
        for _ in 0..90 {
            frame(&ctx, &mut play, &mut sheets, vec![]);
        }
        assert!((play.chart.across - before / 4.0).abs() < 1.0);
        assert!(where_is(&play, hill).distance(pos) < 1.0);
        // All the way out holds both islands and goes no further.
        play.chart.zoom -= 20.0;
        for _ in 0..90 {
            frame(&ctx, &mut play, &mut sheets, vec![]);
        }
        assert!((WORLD_W..WORLD_W * 1.1).contains(&play.chart.across));
        assert!(SCREEN.contains(where_is(&play, Vec2::splat(1.0))));
    }

    /// The climb it gives is what the road climbs: the saddle is well up.
    #[test]
    fn the_way_to_a_pin_says_how_much_it_climbs() {
        let mut play = Play::fresh(42);
        let saddle = play.game.world.places.iter().find(|p| p.name == "Windy Saddle").unwrap().pos;
        play.pin = Some(saddle);
        play.game.found[0] = Some(0.0);
        let way = Way::to_pin(&egui::Context::default(), &play).unwrap();
        let rise = play.game.world.survey(saddle.x, saddle.y).height - way.heights[0];
        assert!(way.climb >= rise - 5.0 && way.climb < rise * 2.0, "{} for a rise of {rise}", way.climb);
        assert!(way.far > 800.0 && way.steep > 0.05);
    }
}
