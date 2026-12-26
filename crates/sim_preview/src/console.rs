//! The interface as a worn physical console.
//!
//! Controls are objects with depth: a key stands proud of the plate on its
//! own skirt, travels when pressed, bottoms out at once and springs back past
//! its rest before settling. A switched-on key stays down, lit from within. The hour
//! is a split-flap clock whose cards fall, and the speed is a detented dial
//! whose pointer swings to its stop. Movement answers the hand immediately
//! (the down stroke takes one frame) and never delays what the click does.
//!
//! Everything is drawn by the egui painter in the palette of `theme`: green
//! enamel over brass, so wear shows as gold at the edges.
use bevy_egui::egui::{self, Color32 as C, Id, Painter, Pos2, Rect, Stroke, Ui, pos2, vec2};

use crate::theme;

/// How far a latched (switched on) key sits down its travel.
pub(crate) const LATCH: f32 = 0.62;
/// The well a key sits in, and the plate around it.
const WELL: C = C::from_rgb(7, 11, 10);
const SKIRT: C = C::from_rgb(20, 31, 28);
const FACE: C = C::from_rgb(40, 60, 53);
const FACE_HOVER: C = C::from_rgb(52, 78, 68);
const BRASS: C = C::from_rgb(0xC9, 0x9A, 0x4A);

/// Where a key is in its travel: 0 at rest, 1 bottomed out, below 0 while
/// it pops above its rest on the way back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Travel {
    pub x: f32,
    v: f32,
    /// Seconds since the key last hit the bottom of its well.
    pub since_hit: f32,
    held: bool,
}

impl Travel {
    pub(crate) fn at(x: f32) -> Self {
        Self { x, v: 0., since_hit: 9., held: false }
    }

    /// Advance by `dt` seconds toward `rest` (0, or `LATCH` for a key that is
    /// switched on), or to the bottom while `held`. True while still moving.
    pub(crate) fn step(&mut self, held: bool, rest: f32, dt: f32) -> bool {
        // An underdamped spring: the key overshoots its rest by about a
        // fifth of the way it came and is still within a fifth of a second.
        self.spring(held, rest, dt, 1500., 34.)
    }

    /// The same travel on a spring of stiffness `k` and damping `damp`.
    pub(crate) fn spring(&mut self, held: bool, rest: f32, dt: f32, k: f32, damp: f32) -> bool {
        self.since_hit += dt;
        if held {
            // A finger is faster than a frame: down at once, and stay.
            if !self.held || self.x < 1. {
                self.since_hit = 0.;
            }
            self.held = true;
            self.x = 1.;
            self.v = 0.;
            return false;
        }
        self.held = false;
        let mut left = dt.clamp(0., 0.05);
        while left > 0. {
            let h = left.min(0.004);
            self.v += (k * (rest - self.x) - damp * self.v) * h;
            self.x += self.v * h;
            left -= h;
        }
        // The stop under the key: it cannot rise out of its well.
        if self.x < -0.4 {
            self.x = -0.4;
            self.v = 0.;
        }
        let moving = (self.x - rest).abs() > 0.004 || self.v.abs() > 0.05;
        if !moving {
            self.x = rest;
            self.v = 0.;
        }
        moving
    }
}

fn dt(ui: &Ui) -> f32 {
    ui.input(|i| i.stable_dt).clamp(0., 0.05)
}

/// Step the travel remembered for `id` and keep the frames coming while it moves.
fn travel(ui: &Ui, id: Id, held: bool, rest: f32) -> Travel {
    let dt = dt(ui);
    let mut t = ui.ctx().data(|d| d.get_temp::<Travel>(id)).unwrap_or(Travel::at(rest));
    let moving = t.step(held, rest, dt);
    ui.ctx().data_mut(|d| d.insert_temp(id, t));
    if moving || t.since_hit < 0.2 {
        ui.ctx().request_repaint();
    }
    t
}

/// A slide switch's knob: 0 at off, 1 at on, thrown across with a little
/// overshoot at the stop.
pub(crate) fn throw(ui: &Ui, id: Id, on: bool) -> f32 {
    travel(ui, id, false, if on { 1. } else { 0. }).x
}

fn mix(a: C, b: C, t: f32) -> C {
    let t = t.clamp(0., 1.);
    let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    C::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// What a key is asked to show.
#[derive(Clone, Copy, Default)]
pub(crate) struct Look {
    pub on: bool,
    pub enabled: bool,
    pub hovered: bool,
    pub held: bool,
    pub focus: bool,
    /// A lit surface of its own (the one button that matters most).
    pub fill: Option<C>,
}

/// A key drawn in `rect`. Returns the rectangle of its top face, where the
/// legend goes: it moves with the key.
pub(crate) fn key(ui: &Ui, id: Id, rect: Rect, depth: f32, radius: f32, look: Look) -> Rect {
    let rest = if !look.enabled { 0.86 } else if look.on { LATCH } else { 0. };
    let t = travel(ui, id, look.enabled && look.held, rest);
    paint_key(ui.painter(), rect, depth, radius, t, look)
}

/// The same key at a given point of its travel.
pub(crate) fn paint_key(p: &Painter, rect: Rect, depth: f32, radius: f32, t: Travel, look: Look) -> Rect {
    let lift = depth * (1. - t.x);
    // The key at the bottom of its travel fills the well; raised, its face
    // rides above on a darker skirt.
    let seat = Rect::from_min_max(pos2(rect.left(), rect.top() + depth), rect.max);
    let face = seat.translate(vec2(0., -lift));
    if look.on && look.enabled {
        // Lit from within: the lamp spills onto the plate round the key.
        for (grow, alpha) in [(5., 10), (3., 16), (1.5, 26)] {
            p.rect_filled(seat.expand(grow), radius + grow, C::from_rgba_unmultiplied(0xFF, 0xCF, 0x81, alpha));
        }
    }
    p.rect_filled(seat.expand(1.), radius + 1., if depth > 3.5 { WELL } else { WELL.gamma_multiply(0.55) });
    if lift > 0.3 {
        // The shadow the raised key throws down the plate.
        p.rect_filled(seat.translate(vec2(0., 1.5)).expand2(vec2(-1., 0.5)), radius, C::from_black_alpha(90));
        p.rect_filled(Rect::from_min_max(face.min, seat.max), radius, SKIRT);
    }
    let base = match look.fill {
        Some(fill) => fill,
        None if look.on => theme::MADDER,
        None => FACE,
    };
    let mut fill = if look.hovered && look.enabled && look.fill.is_none() && !look.on {
        FACE_HOVER
    } else if look.hovered && look.enabled {
        mix(base, C::WHITE, 0.1)
    } else {
        base
    };
    // Pushed into its well the face is in shadow; struck, it flashes once.
    fill = mix(fill, C::BLACK, 0.22 * t.x.clamp(0., 1.) * if look.on { 0.3 } else { 1. });
    if !look.enabled {
        fill = mix(fill, theme::NIGHT, 0.6);
    }
    let flash = (1. - t.since_hit / 0.11).clamp(0., 1.);
    fill = mix(fill, C::WHITE, 0.16 * flash);
    p.rect_filled(face, radius, fill);
    if look.enabled {
        // Light from above catches the top edge; brass shows where the
        // enamel has worn through at the upper corners.
        let y = face.top() + 1.;
        let (l, r) = (face.left() + radius * 0.7, face.right() - radius * 0.7);
        p.line_segment([pos2(l, y), pos2(r, y)], Stroke::new(1_f32, C::from_white_alpha(if look.on { 46 } else { 30 })));
        let wear = C::from_rgba_unmultiplied(BRASS.r(), BRASS.g(), BRASS.b(), 70);
        p.line_segment([pos2(l, y), pos2(l + 5., y)], Stroke::new(1_f32, wear));
        p.line_segment([pos2(r - 3., y), pos2(r, y)], Stroke::new(1_f32, wear));
        let y = face.bottom() - 0.5;
        p.line_segment([pos2(l, y), pos2(r, y)], Stroke::new(1_f32, C::from_black_alpha(60)));
    }
    if look.focus {
        p.rect_stroke(face, radius, Stroke::new(1.5_f32, theme::LAMP), egui::StrokeKind::Inside);
    }
    face
}

/// The plate the rail's keys are set in: enamelled steel with a turned edge
/// and a slotted screw at each corner.
pub(crate) fn plate(p: &Painter, rect: Rect) {
    let mut mesh = egui::Mesh::default();
    let (dark, light) = (C::from_rgb(13, 21, 19), C::from_rgb(23, 36, 32));
    for (pos, c) in [
        (rect.left_top(), dark),
        (rect.right_top(), light),
        (rect.right_bottom(), mix(light, dark, 0.5)),
        (rect.left_bottom(), dark),
    ] {
        mesh.colored_vertex(pos, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
    // The turned edge: a line of light, then the shadow it throws on the island.
    let x = rect.right();
    p.line_segment([pos2(x - 1.5, rect.top()), pos2(x - 1.5, rect.bottom())], Stroke::new(1_f32, C::from_white_alpha(22)));
    p.line_segment([pos2(x - 0.5, rect.top()), pos2(x - 0.5, rect.bottom())], Stroke::new(1_f32, C::from_black_alpha(150)));
    for (corner, turn) in [
        (rect.left_top() + vec2(6., 6.), 0.6_f32),
        (rect.right_top() + vec2(-7., 6.), 2.3),
        (rect.left_bottom() + vec2(6., -6.), 1.4),
        (rect.right_bottom() + vec2(-7., -6.), 0.2),
    ] {
        screw(p, corner, 2.6, turn);
    }
}

fn screw(p: &Painter, c: Pos2, r: f32, turn: f32) {
    p.circle_filled(c + vec2(0., 0.8), r + 0.6, C::from_black_alpha(120));
    p.circle_filled(c, r, C::from_rgb(92, 78, 50));
    p.circle_filled(c - vec2(0.5, 0.6), r * 0.55, C::from_rgb(128, 108, 66));
    let d = vec2(turn.cos(), turn.sin()) * r * 0.85;
    p.line_segment([c - d, c + d], Stroke::new(1_f32, C::from_rgb(28, 24, 16)));
}

/// One card of the flap clock, remembered between frames.
#[derive(Clone, Copy)]
struct Flap {
    now: char,
    was: char,
    age: f32,
}

/// How long a card takes to fall.
const FALL: f32 = 0.16;

/// A split-flap clock: one card per character of `text` (digits and a
/// colon), each falling when it changes. Returns true while a card is moving.
pub(crate) fn flap_clock(ui: &Ui, id: Id, rect: Rect, text: &str) -> bool {
    let dt = dt(ui);
    let p = ui.painter();
    let digits = text.chars().filter(|c| *c != ':').count() as f32;
    let colons = text.chars().filter(|c| *c == ':').count() as f32;
    let gap = 1.;
    let colon = 4.;
    let n = text.chars().count() as f32;
    let card = ((rect.width() - colons * colon - (n - 1.) * gap) / digits).floor();
    let total = digits * card + colons * colon + (n - 1.) * gap;
    let mut x = rect.center().x - total / 2.;
    let font = egui::FontId::proportional((rect.height() * 0.8).min(card * 1.72));
    let mut moving = false;
    for (i, ch) in text.chars().enumerate() {
        if ch == ':' {
            let cx = x + colon / 2.;
            for dy in [-0.16, 0.16] {
                p.circle_filled(pos2(cx, rect.center().y + rect.height() * dy), 1.4, theme::FADED);
            }
            x += colon + gap;
            continue;
        }
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(card, rect.height()));
        x += card + gap;
        let key = id.with(i);
        let mut flap = ui.ctx().data(|d| d.get_temp::<Flap>(key)).unwrap_or(Flap { now: ch, was: ch, age: 9. });
        if flap.now != ch {
            // A card overtaken while still falling just keeps falling: at
            // speed the minutes are a blur and the hours stay readable.
            flap = Flap { now: ch, was: flap.now, age: if flap.age < FALL { FALL * 0.35 } else { 0. } };
        } else {
            flap.age += dt;
        }
        ui.ctx().data_mut(|d| d.insert_temp(key, flap));
        moving |= flap.age < FALL;
        paint_flap(p, cell, &font, flap.now, flap.was, (flap.age / FALL).clamp(0., 1.));
    }
    if moving {
        ui.ctx().request_repaint();
    }
    moving
}

/// A card `t` of the way through its fall from `was` to `now`.
fn paint_flap(p: &Painter, cell: Rect, font: &egui::FontId, now: char, was: char, t: f32) {
    let seam = cell.center().y;
    let top = Rect::from_min_max(cell.min, pos2(cell.right(), seam));
    let bottom = Rect::from_min_max(pos2(cell.left(), seam), cell.max);
    let card_top = C::from_rgb(33, 47, 42);
    let card_bottom = C::from_rgb(26, 38, 34);
    p.rect_filled(cell.expand(0.5), 3., WELL);
    let glyph = |clip: Rect, ch: char, ink: C| {
        p.with_clip_rect(clip).text(cell.center(), egui::Align2::CENTER_CENTER, ch, font.clone(), ink);
    };
    let round_top = egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 };
    let round_bottom = egui::CornerRadius { nw: 0, ne: 0, sw: 3, se: 3 };
    // Behind the falling leaf: the new top half, and the old bottom half
    // until the leaf lands on it.
    p.rect_filled(top, round_top, card_top);
    glyph(top, now, theme::BRIGHT);
    p.rect_filled(bottom, round_bottom, card_bottom);
    glyph(bottom, if t < 1. { was } else { now }, theme::PARCHMENT);
    if t < 0.5 {
        // The leaf, still showing the old top, swings down toward the seam
        // and is seen ever more edge-on.
        let h = top.height() * (1. - t * 2.);
        let leaf = Rect::from_min_max(pos2(cell.left(), seam - h), pos2(cell.right(), seam));
        p.rect_filled(leaf, 0., mix(card_top, C::WHITE, 0.07));
        glyph(leaf, was, theme::BRIGHT);
        p.line_segment([leaf.left_top(), leaf.right_top()], Stroke::new(1_f32, C::from_white_alpha(70)));
    } else if t < 1. {
        // Past the seam it shows its other side: the new bottom half.
        let h = bottom.height() * (t * 2. - 1.);
        let leaf = Rect::from_min_max(pos2(cell.left(), seam), pos2(cell.right(), seam + h));
        p.rect_filled(leaf, 0., mix(card_bottom, C::WHITE, 0.05));
        glyph(leaf, now, theme::PARCHMENT);
        p.line_segment([leaf.left_bottom(), leaf.right_bottom()], Stroke::new(1_f32, C::from_black_alpha(150)));
    }
    // The hinge.
    p.line_segment([pos2(cell.left(), seam), pos2(cell.right(), seam)], Stroke::new(1_f32, C::from_black_alpha(170)));
}

/// A detented rotary selector with `stops` positions, its pointer at
/// `stop`, drawn in `rect`. The pointer swings to a new stop and settles.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dial(ctx: &egui::Context, p: &Painter, id: Id, rect: Rect, stops: usize, stop: usize, live: bool, ink: C) {
    let dt = ctx.input(|i| i.stable_dt).clamp(0., 0.05);
    let target = stop as f32;
    let mut t = ctx.data(|d| d.get_temp::<Travel>(id)).unwrap_or(Travel::at(target));
    if t.step(false, target, dt) {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, t));
    paint_dial(p, rect, stops, stop, t.x, live, ink);
}

fn dial_angle(stops: usize, at: f32) -> f32 {
    // Seven o'clock round the top to five o'clock.
    let sweep = 1.5 * std::f32::consts::PI;
    -std::f32::consts::FRAC_PI_2 - sweep / 2. + sweep * at / (stops.max(2) - 1) as f32
}

fn paint_dial(p: &Painter, rect: Rect, stops: usize, stop: usize, at: f32, live: bool, ink: C) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) / 2.;
    let dir = |a: f32| vec2(a.cos(), a.sin());
    for i in 0..stops {
        let d = dir(dial_angle(stops, i as f32));
        let lit = i == stop && live;
        p.circle_filled(c + d * (r - 0.5), if lit { 1.9 } else { 1.1 }, if lit { theme::LAMP } else { ink.gamma_multiply(0.45) });
    }
    let knob = r * 0.62;
    p.circle_filled(c + vec2(0., 1.2), knob + 0.8, C::from_black_alpha(130));
    p.circle_filled(c, knob, C::from_rgb(70, 62, 44));
    p.circle_filled(c - vec2(0., 0.7), knob - 1.2, C::from_rgb(104, 90, 58));
    let d = dir(dial_angle(stops, at));
    p.line_segment([c + d * (knob * 0.15), c + d * (knob - 0.6)], Stroke::new(2_f32, if live { theme::BRIGHT } else { ink }));
}

/// A round instrument: a needle over a marked face in a brass bezel.
/// `value` is 0 at the first mark and 1 at the last; the needle has weight,
/// so it lags a sudden change, swings past and settles. `red` marks a part
/// of the scale as trouble, and `shake` (0 to 1) makes the needle tremble.
#[allow(clippy::too_many_arguments)]
pub(crate) fn gauge(ui: &Ui, id: Id, rect: Rect, value: f32, red: Option<(f32, f32)>, shake: f32, marks: usize, legend: &str) {
    let dt = dt(ui);
    let time = ui.input(|i| i.time) as f32;
    let tremble = shake.clamp(0., 1.) * 0.035 * ((time * 61.).sin() + (time * 37.).sin() * 0.6);
    let target = value.clamp(0., 1.04) + tremble;
    let mut t = ui.ctx().data(|d| d.get_temp::<Travel>(id)).unwrap_or(Travel::at(target));
    if t.spring(false, target, dt, 240., 13.) || shake > 0. {
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, t));
    paint_gauge(ui.painter(), rect, t.x, red, marks, legend);
}

fn paint_gauge(p: &Painter, rect: Rect, at: f32, red: Option<(f32, f32)>, marks: usize, legend: &str) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) / 2.;
    let angle = |v: f32| dial_angle(2, v);
    let dir = |a: f32| vec2(a.cos(), a.sin());
    // Bezel, then the face sunk inside it.
    p.circle_filled(c + vec2(0., 1.5), r, C::from_black_alpha(120));
    p.circle_filled(c, r, C::from_rgb(96, 80, 48));
    p.circle_filled(c - vec2(0., 0.6), r - 1., C::from_rgb(142, 118, 68));
    p.circle_filled(c, r - 2.6, WELL);
    p.circle_filled(c + vec2(0., 0.8), r - 3.4, C::from_rgb(16, 25, 23));
    if let Some((from, to)) = red {
        let points: Vec<Pos2> = (0..=10).map(|i| c + dir(angle(from + (to - from) * i as f32 / 10.)) * (r - 5.5)).collect();
        p.add(egui::Shape::line(points, Stroke::new(2.4_f32, theme::TROUBLE.gamma_multiply(0.85))));
    }
    for i in 0..marks {
        let d = dir(angle(i as f32 / (marks.max(2) - 1) as f32));
        p.line_segment([c + d * (r - 4.), c + d * (r - 8.)], Stroke::new(1.5_f32, theme::PARCHMENT));
    }
    if !legend.is_empty() {
        p.text(c + vec2(0., r * 0.5), egui::Align2::CENTER_CENTER, legend, egui::FontId::proportional((r * 0.38).max(9.)), theme::FADED);
    }
    let d = dir(angle(at.clamp(-0.06, 1.06)));
    let alarm = red.is_some_and(|(from, to)| at >= from && at <= to);
    let ink = if alarm { theme::TROUBLE } else { theme::LAMP };
    p.line_segment([c - d * (r * 0.16), c + d * (r - 6.)], Stroke::new(2_f32, ink));
    p.circle_filled(c, r * 0.17, C::from_rgb(104, 90, 58));
    p.circle_filled(c - vec2(0.4, 0.5), r * 0.08, C::from_rgb(150, 130, 84));
    // Glass: one soft glint across the top.
    p.circle_filled(c - vec2(r * 0.22, r * 0.34), r * 0.3, C::from_white_alpha(9));
}

/// An ordinary button as a key: the words on a face that travels.
pub(crate) struct Key {
    text: egui::WidgetText,
    fill: Option<C>,
    ink: Option<C>,
    icon: Option<(crate::icons::Icon, Option<C>)>,
    on: bool,
}

impl Key {
    pub(crate) fn new(text: impl Into<egui::WidgetText>) -> Self {
        Self { text: text.into(), fill: None, ink: None, icon: None, on: false }
    }

    /// The one button that matters most: a lit lamp with dark ink.
    pub(crate) fn lit(text: impl Into<String>) -> Self {
        let text = egui::RichText::new(text).size(15.5);
        Self { fill: Some(theme::LAMP), ink: Some(theme::ON_LAMP), ..Self::new(text) }
    }

    /// A pictogram before the words, in their colour or its own.
    pub(crate) fn icon(mut self, icon: crate::icons::Icon, tint: Option<C>) -> Self {
        self.icon = Some((icon, tint));
        self
    }

    /// A face of another colour, with the words as they come.
    pub(crate) fn fill(mut self, fill: C) -> Self {
        self.fill = Some(fill);
        self
    }

    /// Switched on: the key stays down, lit.
    pub(crate) fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
}

impl egui::Widget for Key {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        let depth = 3.;
        let pad = ui.spacing().button_padding;
        let name = self.text.text().to_owned();
        let side = ui.text_style_height(&egui::TextStyle::Button);
        let lead = if self.icon.is_some() { side + 7. } else { 0. };
        let room = (ui.available_width() - pad.x * 2. - lead).max(60.);
        let words = self.text.into_galley(ui, None, room, egui::TextStyle::Button);
        let size = vec2(
            words.size().x + pad.x * 2. + lead,
            words.size().y.max(ui.spacing().interact_size.y - pad.y * 2.) + pad.y * 2. + depth,
        );
        let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
        r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), self.on, &name));
        if ui.is_rect_visible(rect) {
            let enabled = ui.is_enabled();
            let look = Look {
                on: self.on,
                enabled,
                hovered: r.hovered(),
                held: r.is_pointer_button_down_on(),
                focus: r.has_focus(),
                fill: self.fill,
            };
            let face = key(ui, r.id.with("travel"), rect, depth, 7., look);
            let mut ink = self.ink.unwrap_or(if self.on {
                theme::LAMP
            } else if r.hovered() {
                theme::BRIGHT
            } else {
                theme::PARCHMENT
            });
            if !enabled {
                ink = ink.gamma_multiply(0.45);
            }
            let left = face.left() + pad.x;
            if let Some((icon, tint)) = self.icon {
                let at = Rect::from_min_size(pos2(left, face.center().y - side / 2.), vec2(side, side));
                ui.painter().extend(crate::icons::shapes(icon, at, tint.unwrap_or(ink)));
            }
            ui.painter().galley(pos2(left + lead, face.center().y - words.size().y / 2.), words, ink);
        }
        r
    }
}

/// Keys in place of egui's flat buttons. Inside a menu a row stays a row.
pub(crate) trait Keys {
    fn key(&mut self, text: impl Into<egui::WidgetText>) -> egui::Response;
    /// A key that stays down, lit, while `on`.
    fn latch(&mut self, on: bool, text: impl Into<egui::WidgetText>) -> egui::Response;
}

impl Keys for Ui {
    fn key(&mut self, text: impl Into<egui::WidgetText>) -> egui::Response {
        if egui::containers::menu::is_in_menu(self) {
            self.button(text.into())
        } else {
            self.add(Key::new(text))
        }
    }

    fn latch(&mut self, on: bool, text: impl Into<egui::WidgetText>) -> egui::Response {
        if egui::containers::menu::is_in_menu(self) {
            self.selectable_label(on, text.into())
        } else {
            self.add(Key::new(text).on(on))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run the travel for `seconds` at 120 frames a second.
    fn run(t: &mut Travel, held: bool, rest: f32, seconds: f32) -> (f32, f32) {
        let (mut lo, mut hi) = (t.x, t.x);
        for _ in 0..(seconds * 120.) as usize {
            t.step(held, rest, 1. / 120.);
            lo = lo.min(t.x);
            hi = hi.max(t.x);
        }
        (lo, hi)
    }

    #[test]
    fn a_key_bottoms_out_at_once_and_springs_back_past_its_rest() {
        let mut t = Travel::default();
        t.step(true, 0., 1. / 60.);
        assert_eq!(t.x, 1., "the down stroke is one frame");
        assert_eq!(t.since_hit, 0.);
        let (lo, _) = run(&mut t, false, 0., 0.5);
        assert!(lo < -0.08 && lo > -0.4, "it pops above its rest: {lo}");
        assert_eq!(t.x, 0., "and settles exactly");
        // It is still within a quarter of a second, so nothing lingers.
        let mut t = Travel::at(1.);
        run(&mut t, false, 0., 0.25);
        assert!(t.x.abs() < 0.05, "{}", t.x);
    }

    #[test]
    fn a_switched_on_key_stays_down_and_a_slow_frame_does_not_throw_it() {
        let mut t = Travel::at(1.);
        run(&mut t, false, LATCH, 0.5);
        assert_eq!(t.x, LATCH);
        // One long hitch (a save, a window drag) must not explode the spring.
        let mut t = Travel::at(1.);
        for _ in 0..40 {
            t.step(false, 0., 0.5);
            assert!(t.x.is_finite() && (-0.4..=1.).contains(&t.x), "{}", t.x);
        }
        assert_eq!(t.x, 0.);
    }

    #[test]
    fn holding_a_key_strikes_once() {
        let mut t = Travel::default();
        t.step(true, 0., 0.016);
        t.step(true, 0., 0.016);
        t.step(true, 0., 0.016);
        assert!(t.since_hit > 0.03, "the flash is for the strike, not the hold");
    }

    #[test]
    fn a_needle_lags_swings_past_and_settles() {
        let mut t = Travel::at(0.);
        let mut hi: f32 = 0.;
        t.spring(false, 1., 1. / 60., 240., 13.);
        assert!(t.x < 0.2, "it has weight: {}", t.x);
        for _ in 0..240 {
            t.spring(false, 1., 1. / 120., 240., 13.);
            hi = hi.max(t.x);
        }
        assert!(hi > 1.05 && hi < 1.4, "{hi}");
        assert_eq!(t.x, 1.);
    }

    #[test]
    fn the_dial_sweeps_from_seven_to_five_o_clock() {
        let first = dial_angle(9, 0.);
        let last = dial_angle(9, 8.);
        let middle = dial_angle(9, 4.);
        assert!((middle + std::f32::consts::FRAC_PI_2).abs() < 1e-5, "the middle stop points up");
        assert!((last - first - 1.5 * std::f32::consts::PI).abs() < 1e-5);
        assert!(first.sin() > 0. && last.sin() > 0., "both ends point down and out");
    }

    /// Keys, the clock and the dial paint in a headless pass, and a pressed
    /// key's face is lower than a resting one.
    #[test]
    fn the_console_paints() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut faces = Vec::new();
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let rect = Rect::from_min_size(pos2(10., 10.), vec2(60., 46.));
                    plate(ui.painter(), rect.expand(8.));
                    let look = Look { enabled: true, ..Default::default() };
                    let up = paint_key(ui.painter(), rect, 4., 8., Travel::at(0.), look);
                    let down = paint_key(ui.painter(), rect, 4., 8., Travel::at(1.), look);
                    faces = vec![up, down];
                    flap_clock(ui, Id::new("clock"), rect, "12:20");
                    dial(ui.ctx(), ui.painter(), Id::new("dial"), rect, 9, 2, true, theme::PARCHMENT);
                    gauge(ui, Id::new("gauge"), rect, 0.4, Some((0., 0.2)), 0.5, 7, "km/h");
                    ui.add(Key::new("Step one minute"));
                    ui.add(Key::lit("Drive delivery bot"));
                });
            });
        }
        assert_eq!(faces[1].top() - faces[0].top(), 4.);
        assert_eq!(faces[0].height(), faces[1].height());
    }
}
