// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The driver's own panel, beside the readings: a small dial or switch for
//! each hole that has something wired to it (`tango_core::panel`), and
//! nothing for one that has not. The needles have weight, and jump when the
//! rover hits something. A relay shows beside them only while it is pulled in,
//! so that nothing on the rover goes on or off without a word.

use super::*;
use crate::switchbox::PANEL_KEYS;
use tango_core::game::Game;
use tango_core::panel::{Lead, Reading};

/// One hole's share of the screen, before scaling.
const CELL: V2 = V2::new(66.0, 72.0);
const FACE: f32 = 21.0;
/// The scale runs clockwise from lower left to lower right.
const START: f32 = 150.0;
const SWEEP: f32 = 240.0;

/// The space the panel takes up, just right of the readings.
pub(super) fn space(ctx: &egui::Context, play: &Play) -> Rect {
    let (beside, s) = (osd::space(ctx, play), osd::scale(ctx));
    let size = V2::new(CELL.x * play.game.panel.holes.len() as f32, CELL.y) * s;
    Rect::from_min_size(beside.right_bottom() - V2::new(0.0, size.y), size)
}

pub(super) fn panel(ctx: &egui::Context, play: &Play) {
    let (space, s) = (space(ctx, play), osd::scale(ctx));
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("panel")));
    for hole in 0..play.game.panel.holes.len() {
        let at = space.left_top() + V2::new((hole as f32 + 0.5) * CELL.x, FACE + 4.0) * s;
        gauge(&p, play, hole, at, s, true);
    }
    let pulled = play.game.panel.relays.iter().enumerate().filter(|(_, r)| r.shut && !r.works.is_empty());
    for (k, (relay, _)) in pulled.enumerate() {
        let at = space.right_top() + V2::new((k as f32 + 0.5) * CELL.x * 1.2, FACE + 4.0) * s;
        contact(&p, at, s, true);
        centred(&p, at + V2::new(0.0, 34.0) * s, 11.0, s, &relay_label(&play.game, relay), GLOW);
    }
}

/// A relay as it is drawn on a diagram: two studs and the arm between them,
/// down across both when it has pulled in.
pub(super) fn contact(p: &egui::Painter, c: Pos2, s: f32, shut: bool) {
    let ink = if shut { GLOW } else { DIM };
    let (left, right) = (c - V2::new(12.0, 0.0) * s, c + V2::new(12.0, 0.0) * s);
    let tip = if shut { right } else { right - V2::new(4.0, 11.0) * s };
    for (wide, ink) in [(6.5, Color32::BLACK), (3.0, ink)] {
        p.line_segment([left, tip], Stroke::new(wide * s, ink));
        for (stud, out) in [(left, -8.0), (right, 8.0)] {
            p.line_segment([stud, stud + V2::new(out, 0.0) * s], Stroke::new(wide * s, ink));
            p.circle_filled(stud, (wide * 0.5 + 2.0) * s, ink);
        }
    }
}

/// What a relay goes by and what it works, as far as there is room.
pub(crate) fn relay_label(game: &Game, relay: usize) -> String {
    let Some(r) = game.panel.relays.get(relay) else { return String::new() };
    let mut works = r.works.iter().filter(|l| game.lead_live(**l));
    let first = works.next().map_or("-", |l| l.short());
    let rest = works.count();
    let more = if rest > 0 { format!("+{rest}") } else { String::new() };
    format!("{}>{first}{more}", r.sense.map_or("-", |l| l.short()))
}

/// Whatever is in a hole, its face centred on `at`.
pub(super) fn gauge(p: &egui::Painter, play: &Play, hole: usize, at: Pos2, s: f32, caps: bool) {
    let game = &play.game;
    if let Some((lead, reading)) = game.panel.meter(hole).and_then(|l| Some((l, game.reading(l)?))) {
        let needle = swing(p.ctx(), hole, reading.along(reading.value), game.rover.knock, play.frame_dt);
        let target = (lead == Lead::Air && game.rover.spec.pump).then(|| game.rover.tyres.target());
        // A dip in the volts as the motors take up is nothing to mention.
        let bad = if lead == Lead::Volts { play.supply.sagging() } else { reading.bad() };
        meter(p, at, s, lead, &reading, needle, target, bad);
    } else if let Some(on) = game.switch_on(hole) {
        toggle(p, at, s, on, working(game, hole), &switch_label(game, hole));
        if caps && !play.pad.active && let Some(key) = PANEL_KEYS.get(hole) {
            centred(p, at + V2::new(-21.0, -9.0) * s, 12.0, s, play.pad.map.cap(*key), DIM);
        }
    }
}

/// What is lettered on a switch: everything on it, as far as there is room.
pub(crate) fn switch_label(game: &Game, hole: usize) -> String {
    let on_it = game.panel.holes.get(hole).map_or(&[][..], Vec::as_slice);
    let words: Vec<_> = on_it.iter().filter(|l| game.lead_live(**l)).map(|l| l.short()).collect();
    match &words[..] {
        [first, rest @ ..] if rest.len() > 1 => format!("{first}+{}", rest.len()),
        _ => words.join("+"),
    }
}

/// Whether what is switched on is really going.
fn working(game: &Game, hole: usize) -> bool {
    game.panel.holes[hole].iter().filter(|l| game.lead_live(**l)).all(|l| match l {
        Lead::Lamps => game.rover.lamps(game.light()).0,
        Lead::Blower => game.rover.drive.fan() > 0.05,
        Lead::Lock => game.rover.locked(),
        Lead::Boost => !game.rover.drive.limited(),
        _ => true,
    })
}

/// Where a needle is on its way to `to`: it has weight, and a spring.
fn swing(ctx: &egui::Context, hole: usize, to: f32, knock: f32, dt: f32) -> f32 {
    const STEP: f32 = 1.0 / 240.0;
    let id = egui::Id::new(("needle", hole));
    let (mut at, mut speed) = ctx.data(|d| d.get_temp::<(f32, f32)>(id)).unwrap_or((to, 0.0));
    if knock > 0.4 {
        speed += (knock * 0.5).min(1.5) * if hole % 2 == 0 { 1.0 } else { -1.0 };
    }
    let mut left = dt.clamp(0.0, 0.1);
    while left > 0.0 {
        let h = left.min(STEP);
        speed += ((to - at) * 180.0 - speed * 14.0) * h;
        at += speed * h;
        left -= h;
    }
    // The pins at either end.
    if !(-0.04..=1.04).contains(&at) {
        (at, speed) = (at.clamp(-0.04, 1.04), -speed * 0.3);
    }
    ctx.data_mut(|d| d.insert_temp(id, (at, speed)));
    at
}

fn way(along: f32) -> V2 {
    V2::angled((START + SWEEP * along).to_radians())
}

fn arc(p: &egui::Painter, c: Pos2, r: f32, (from, to): (f32, f32), stroke: Stroke) {
    let n = ((to - from) * 32.0).ceil().max(1.0) as usize;
    let points = (0..=n).map(|k| c + way(from + (to - from) * k as f32 / n as f32) * r).collect();
    p.add(egui::Shape::line(points, stroke));
}

#[allow(clippy::too_many_arguments)]
fn meter(p: &egui::Painter, c: Pos2, s: f32, lead: Lead, reading: &Reading, needle: f32, target: Option<f32>, bad: bool) {
    let r = FACE * s;
    let ink = if bad { AMBER } else { GLOW };
    arc(p, c, r, (0.0, 1.0), Stroke::new(5.5 * s, Color32::BLACK));
    arc(p, c, r, (0.0, 1.0), Stroke::new(2.0 * s, GLOW));
    if let Some((from, to)) = reading.red {
        let (from, to) = (reading.along(from), reading.along(to));
        if to > from {
            arc(p, c, r, (from, to), Stroke::new(3.5 * s, AMBER));
        }
    }
    if let Some(target) = target {
        let out = way(reading.along(target));
        p.line_segment([c + out * (r - 5.0 * s), c + out * (r + 3.5 * s)], Stroke::new(5.0 * s, Color32::BLACK));
        p.line_segment([c + out * (r - 4.0 * s), c + out * (r + 2.5 * s)], Stroke::new(2.0 * s, GLOW));
    }
    let tip = c + way(needle) * (r - 4.0 * s);
    p.line_segment([c, tip], Stroke::new(5.5 * s, Color32::BLACK));
    p.circle_filled(c, 4.0 * s, Color32::BLACK);
    p.line_segment([c, tip], Stroke::new(2.4 * s, ink));
    p.circle_filled(c, 2.6 * s, ink);
    centred(p, c + V2::new(0.0, 34.0) * s, 13.0, s, &lead.figure(reading.value), ink);
}

fn toggle(p: &egui::Painter, c: Pos2, s: f32, on: bool, working: bool, label: &str) {
    let ink = if !on { DIM } else if working { GLOW } else { AMBER };
    let tip = c + V2::new(0.0, if on { -14.0 } else { 14.0 }) * s;
    p.circle_filled(c, 10.0 * s, Color32::BLACK);
    p.circle_stroke(c, 8.0 * s, Stroke::new(2.0 * s, GLOW));
    p.line_segment([c, tip], Stroke::new(10.0 * s, Color32::BLACK));
    p.circle_filled(tip, 6.5 * s, Color32::BLACK);
    p.line_segment([c, tip], Stroke::new(5.0 * s, ink));
    p.circle_filled(tip, 4.5 * s, ink);
    // A pilot light, lit when it is on.
    let pilot = c + V2::new(20.0, -9.0) * s;
    p.circle_filled(pilot, 5.0 * s, Color32::BLACK);
    if on {
        p.circle_filled(pilot, 3.5 * s, ink);
    } else {
        p.circle_stroke(pilot, 3.0 * s, Stroke::new(1.2 * s, DIM));
    }
    let size = if label.len() > 7 { 11.0 } else { 13.0 };
    centred(p, c + V2::new(0.0, 34.0) * s, size, s, label, if on { ink } else { GLOW });
}

fn centred(p: &egui::Painter, at: Pos2, size: f32, s: f32, text: &str, ink: Color32) {
    let wide = p.layout_no_wrap(text.to_owned(), mono(size * s), ink).size();
    osd::letter(p, at + V2::new(-wide.x, wide.y) * 0.5, size, s, text, ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_needle_swings_past_and_comes_to_rest_on_its_reading() {
        let ctx = egui::Context::default();
        assert_eq!(swing(&ctx, 0, 0.2, 0.0, 1.0 / 60.0), 0.2);
        let path: Vec<f32> = (0..120).map(|_| swing(&ctx, 0, 0.7, 0.0, 1.0 / 60.0)).collect();
        assert!(path[0] < 0.4 && path.iter().any(|a| *a > 0.71));
        assert!((path[119] - 0.7).abs() < 0.002);
        // A knock shakes it, and it settles again.
        assert!((swing(&ctx, 0, 0.7, 2.0, 1.0 / 60.0) - 0.7).abs() > 0.005);
        for _ in 0..120 {
            swing(&ctx, 0, 0.7, 0.0, 1.0 / 60.0);
        }
        assert!((swing(&ctx, 0, 0.7, 0.0, 1.0 / 60.0) - 0.7).abs() < 0.002);
    }

    #[test]
    fn a_switch_is_lettered_with_what_is_on_it() {
        let mut game = Game::new(42);
        assert_eq!(switch_label(&game, 0), "LAMPS");
        game.panel.wire(Lead::Boost, Some(0)).unwrap();
        assert_eq!(switch_label(&game, 0), "LAMPS+BOOST");
        game.panel.wire(Lead::Soft, Some(0)).unwrap();
        assert_eq!(switch_label(&game, 0), "LAMPS+BOOST");
        game.fit(tango_core::kit::Fitting::Pump);
        assert_eq!(switch_label(&game, 0), "LAMPS+2");
    }
}
