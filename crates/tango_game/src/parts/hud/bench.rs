// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The setup card shown while the spanners are out, and the pointer that
//! picks parts up off the rover and the ground (`workbench.rs`).

use super::*;
use crate::workbench::{Mark, project};
use tango_core::game::Game;
use tango_core::kit::{Fitting, Spot, pennant_colour};
use tango_core::setup::{Dial, REACH};

const DARK: Color32 = Color32::from_rgb(24, 30, 24);

/// The spanners are out: four settings of five holes each, the parts within
/// reach, and what the machine measures at with them. It says what changed,
/// not what to choose.
pub(super) fn bench(ctx: &egui::Context, play: &Play) {
    let Some(row) = play.bench else { return };
    let game = &play.game;
    outlines(ctx, play);
    let here = game.rover.pos.xz();
    let post = game.world.places.iter().filter(|p| p.charger || p.name == JETTY).min_by(|a, b| a.pos.distance(here).total_cmp(&b.pos.distance(here)));
    egui::Area::new(egui::Id::new("bench")).anchor(Align2::RIGHT_BOTTOM, [-18.0, -18.0]).show(ctx, |ui| {
        case().show(ui, |ui| {
            ui.set_width(372.0);
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new("SETUP").font(mono(16.0)).color(GLOW));
                if let Some(p) = post {
                    ui.label(RichText::new(p.name.to_uppercase()).font(mono(13.0)).color(DIM));
                }
            });
            for (k, dial) in Dial::ALL.into_iter().enumerate() {
                setting(ui, game, dial, k == row);
            }
            ui.add_space(3.0);
            for (k, i) in game.bench_parts().into_iter().enumerate() {
                part(ui, game, i, Dial::ALL.len() + k == row);
            }
            balance(ui, game);
            if let Some(f) = play.bench_part().and_then(|i| Fitting::of(game.items[i].kind)) {
                ui.label(RichText::new(f.does()).font(mono(12.0)).color(PAPER));
            }
            let instructions = play.pad.say("<W> <S> choose  <A> <D> move  or click a part  <U> done", "D-pad choose / move  {A} cycle part  {B} done");
            let (text, colour) = if game.fitting {
                ("WINDING...", AMBER)
            } else if play.hand.part.is_some() {
                ("click a place to bolt it on, or the ground", GLOW)
            } else {
                (instructions.as_str(), DIM)
            };
            ui.label(RichText::new(text).font(mono(12.0)).color(colour));
        });
    });
}

fn setting(ui: &mut egui::Ui, game: &Game, dial: Dial, chosen: bool) {
    let spec = &game.rover.spec;
    let colour = if chosen { GLOW } else { DIM };
    let hole = game.setup.get(dial);
    let (low, high) = dial.ends();
    // What a tape measure or a spring balance would say right now.
    let measure = match dial {
        Dial::Ride => format!("{:>3.0} cm belly", (spec.ride_height() + spec.body_offset.y - spec.body_half.y) * 100.0),
        Dial::Springs => format!("{:>3.1} N/mm", spec.spring / 1000.0),
        Dial::Wheelbase => format!("{:>3.0} cm axles", (spec.wheels[2].attach.z - spec.wheels[0].attach.z) * 100.0),
        Dial::Gearing => format!("{:>3.0} N {:>2.0} km/h", spec.stall_torque * spec.wheels.len() as f32 / spec.wheel_radius, spec.free_speed * spec.wheel_radius * 3.6 * 0.91),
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
                painter.rect_filled(cell, 1.0, DARK);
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

fn title(game: &Game, i: usize) -> String {
    let it = &game.items[i];
    match Fitting::of(it.kind) {
        Some(Fitting::Pennant) => format!("{} pennant", pennant_colour(it.tag)).to_uppercase(),
        Some(f) => f.name().to_uppercase(),
        None => it.kind.name().to_owned(),
    }
}

/// A part, and the rover from above with its nose to the right, as the
/// camera beside it has it: a lit block where the part is on it, or a lit
/// pip beside it for one on the ground.
fn part(ui: &mut egui::Ui, game: &Game, i: usize, chosen: bool) {
    let spot = game.spot_of(i);
    let on = spot != Spot::Ground;
    let colour = if chosen { GLOW } else if on { Color32::from_rgb(142, 186, 70) } else { DIM };
    ui.horizontal(|ui| {
        ui.label(RichText::new(if chosen { ">" } else { " " }).font(mono(13.0)).color(GLOW));
        ui.label(RichText::new(format!("{:<15}", title(game, i))).font(mono(13.0)).color(colour));
        let (rect, _) = ui.allocate_exact_size(V2::new(78.0, 15.0), egui::Sense::hover());
        let p = ui.painter();
        let ground = Rect::from_center_size(Pos2::new(rect.left() + 7.0, rect.center().y), V2::splat(8.0));
        p.rect_filled(ground, 1.0, if on { DARK } else { colour });
        let body = Rect::from_min_max(Pos2::new(rect.left() + 24.0, rect.top() + 2.0), Pos2::new(rect.right() - 4.0, rect.bottom() - 2.0));
        for x in [body.left() + 9.0, body.right() - 9.0] {
            for y in [body.top() - 1.0, body.bottom() + 1.0] {
                p.rect_filled(Rect::from_center_size(Pos2::new(x, y), V2::new(10.0, 3.0)), 1.0, Color32::from_rgb(52, 58, 50));
            }
        }
        p.rect_filled(body, 2.0, DARK);
        let third = body.width() / 3.0;
        let cell = |a: f32, b: f32| Rect::from_min_max(Pos2::new(body.left() + a * third, body.top()), Pos2::new(body.left() + b * third, body.bottom())).shrink(1.5);
        let fitting = Fitting::of(game.items[i].kind);
        let (rack, long) = (game.rover.spec.rack(), game.rover.spec.end(tango_core::kit::End::Tail));
        let short = game.rover.spec.body_half.z;
        let along = |z: f32| (long - z) / (long + short) * 3.0;
        let places = fitting.map_or(&[][..], Fitting::spots);
        for s in places.iter().filter(|s| **s != Spot::Ground) {
            let at = match (s, fitting) {
                (Spot::Nose, _) | (Spot::On, Some(Fitting::Screen | Fitting::Lamps)) => cell(2.0, 3.0),
                (Spot::On, Some(Fitting::Axle)) => cell(0.0, 0.5),
                (Spot::Steer, _) => cell(0.5, 1.0),
                (Spot::Tail, _) | (Spot::On, Some(Fitting::Pennant)) => cell(0.0, 1.0),
                _ => cell(along(rack.1), along(rack.0)),
            };
            if *s == spot {
                p.rect_filled(at, 1.0, colour);
            } else {
                p.rect_stroke(at, 1.0, Stroke::new(1.0_f32, Color32::from_rgb(52, 66, 42)), egui::StrokeKind::Inside);
            }
        }
        let place = match spot {
            Spot::Ground => "off",
            Spot::On if fitting == Some(Fitting::Axle) => "fixed",
            Spot::Steer => "steer",
            Spot::On => "on",
            Spot::Nose => "nose",
            Spot::Tail => "tail",
        };
        ui.label(RichText::new(format!("{place:<5}{:>4.1} kg", game.items[i].mass)).font(mono(13.0)).color(colour));
    });
}

/// How the weight sits on the axles, as scales under the wheels read it: the
/// front pair against whatever is behind them.
fn balance(ui: &mut egui::Ui, game: &Game) {
    let load = |wheels: &[tango_core::rover::Wheel]| wheels.iter().map(|w| w.load).sum::<f32>();
    let (front, behind) = game.rover.wheels.split_at(2);
    let (nose, tail) = (load(front), load(behind));
    if nose + tail < 1.0 {
        return;
    }
    let share = nose / (nose + tail);
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("  TAIL {:>4.1} kg", tail / 9.81)).font(mono(13.0)).color(PAPER));
        let (rect, _) = ui.allocate_exact_size(V2::new(92.0, 12.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(Rect::from_center_size(rect.center(), V2::new(rect.width(), 3.0)), 1.0, DARK);
        p.rect_filled(Rect::from_center_size(rect.center(), V2::new(1.5, 9.0)), 0.0, DIM);
        p.circle_filled(Pos2::new(rect.left() + share * rect.width(), rect.center().y), 4.5, PAPER);
        ui.label(RichText::new(format!("{:>4.1} kg NOSE", nose / 9.81)).font(mono(13.0)).color(PAPER));
    });
}

/// Boxes round what is pointed at, or round every place the part in hand
/// goes, and the pointer itself with a word on what a click does.
fn outlines(ctx: &egui::Context, play: &Play) {
    let game = &play.game;
    let rect = ctx.content_rect();
    let paint = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("bench-marks")));
    let screen = |p: Vec3| project(play.view, p).map(|(q, _)| rect.center() + V2::new(q.x, q.y) * rect.height());
    let draw = |m: &Mark, stroke: Stroke| {
        let corners = m.corners().map(screen);
        for a in 0..8usize {
            for bit in [1, 2, 4] {
                if a & bit == 0 && let (Some(p), Some(q)) = (corners[a], corners[a | bit]) {
                    paint.line_segment([p, q], Stroke::new(stroke.width + 2.0, CASE.gamma_multiply(0.7)));
                    paint.line_segment([p, q], stroke);
                }
            }
        }
    };
    let marks = play.bench_marks();
    let over = play.bench_over().filter(|_| play.hand.pointing);
    let is_over = |m: &Mark| over.is_some_and(|o| o.item == m.item && o.spot == m.spot);
    for m in &marks {
        if is_over(m) {
            draw(m, Stroke::new(2.0_f32, GLOW));
        } else if play.hand.part.is_some() || (!play.hand.pointing && play.bench_part() == Some(m.item)) {
            draw(m, Stroke::new(1.2_f32, AMBER));
        }
    }
    if !play.hand.pointing {
        return;
    }
    let at = rect.center() + V2::new(play.hand.cursor.x, play.hand.cursor.y) * rect.height();
    let (text, colour) = match (play.hand.part, over) {
        (Some(i), Some(m)) if m.spot == game.spot_of(i) => (format!("{}\nleave it where it is", title(game, i)), PAPER),
        (Some(i), Some(m)) => {
            let place = match m.spot {
                Spot::Steer => "unlock rear steering",
                Spot::On if Fitting::of(game.items[i].kind) == Some(Fitting::Axle) => "pin rear wheels straight",
                Spot::Nose => "bolt it on the nose",
                Spot::Tail => "bolt it on the tail",
                _ => "bolt it on",
            };
            (format!("{}\n{place}", title(game, i)), GLOW)
        }
        (Some(i), None) => (format!("{}\nput it on the ground", title(game, i)), AMBER),
        (None, Some(m)) => (title(game, m.item), GLOW),
        (None, None) => (String::new(), PAPER),
    };
    paint.circle_stroke(at, 7.0, Stroke::new(4.5_f32, CASE));
    paint.circle_stroke(at, 7.0, Stroke::new(2.0_f32, colour));
    if play.hand.part.is_some() {
        paint.circle_filled(at, 4.0, colour);
    }
    if !text.is_empty() {
        let words = paint.layout_no_wrap(text, mono(14.0), colour);
        let bubble = Rect::from_min_size(at + V2::new(16.0, -words.size().y - 10.0), words.size());
        paint.rect_filled(bubble.expand(5.0), 4.0, CASE);
        paint.galley(bubble.min, words, colour);
    }
}
