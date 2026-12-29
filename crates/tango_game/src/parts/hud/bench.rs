// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The setup card shown while the spanners are out, and the pointer that
//! picks parts up off the rover and the ground (`workbench.rs`).

use super::*;
use crate::workbench::{Mark, project};
use tango_core::game::Game;
use tango_core::frame::{Cut, Frame};
use tango_core::kit::{End, Fitting, Mount, Spot, pennant_colour};
use tango_core::setup::{Dial, REACH};

const DARK: Color32 = Color32::from_rgb(34, 34, 32);

/// The spanners are out: settings of five holes each, the parts within
/// reach, and what the machine measures at with them. It says what changed,
/// not what to choose.
pub(super) fn bench(ctx: &egui::Context, play: &Play) {
    let Some(row) = play.bench else { return };
    if play.stringing() {
        return super::loom::loom(ctx, play);
    }
    if play.wiring() {
        return super::wiring::wiring(ctx, play);
    }
    let game = &play.game;
    outlines(ctx, play);
    let here = game.rover.pos.xz();
    let post = game.world.places.iter().filter(|p| p.charger || p.name == JETTY).min_by(|a, b| a.pos.distance(here).total_cmp(&b.pos.distance(here)));
    egui::Area::new(egui::Id::new("bench")).anchor(Align2::RIGHT_BOTTOM, [-18.0, -18.0]).show(ctx, |ui| {
        case().show(ui, |ui| {
            ui.set_width(372.0);
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new("WORKSHOP").font(mono(16.0)).color(GLOW));
                if let Some(p) = post {
                    ui.label(RichText::new(p.name.to_uppercase()).font(mono(13.0)).color(DIM));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("STORES BOOK {}", game.stores.credit)).font(mono(13.0)).color(PAPER));
                });
            });
            let next = match play.hand.angle {
                crate::workbench::Angle::Quarter => "lid",
                crate::workbench::Angle::Lid => "wheels",
                crate::workbench::Angle::Wheels => "power wiring",
                crate::workbench::Angle::Supplies => "panel",
                crate::workbench::Angle::Wiring => "overview",
            };
            let key = play.pad.say("<V>", "{Y}");
            let orbit = play.pad.say("Alt + mouse orbit   wheel zoom", "right stick orbit   {LT} {RT} zoom");
            ui.label(RichText::new(format!("{key} {next}    {orbit}")).font(mono(12.0)).color(PAPER));
            let dials = play.bench_dials();
            for (k, dial) in dials.iter().enumerate() {
                setting(ui, game, *dial, k == row);
            }
            let cuts = play.bench_cuts();
            for (k, cut) in cuts.iter().enumerate() {
                size(ui, play, *cut, dials.len() + k == row);
            }
            if let Some(hose) = play.bench_pressure() {
                let selected = row == hose;
                let pressure = game.rover.tyres.pressure();
                let mark = if selected { ">" } else { " " };
                let line = format!("{mark} PRESSURE      SOFT  <   >  ROAD   {pressure:>3.0} kPa");
                ui.label(RichText::new(line).font(mono(13.0)).color(if selected { GLOW } else { DIM }));
            }
            ui.add_space(3.0);
            // Keep the selected fitting and its instructions together even
            // when every loose part in the yard is within reach.
            let parts = game.bench_parts();
            let room = (ctx.content_rect().height() - 320.0) / 21.0;
            let count = (room as usize).saturating_sub(play.bench_first()).max(3);
            let index = row.saturating_sub(play.bench_first());
            let first = index.saturating_sub(count / 2).min(parts.len().saturating_sub(count));
            if parts.len() > count {
                let last = first + count;
                let line = format!("PARTS   {}–{} / {}", first + 1, last, parts.len());
                ui.label(RichText::new(line).font(mono(12.0)).color(DIM));
            }
            for (k, i) in parts.into_iter().enumerate().skip(first).take(count) {
                part(ui, game, i, play.bench_first() + k == row);
            }
            let wanting = game.kit.wanting();
            if wanting.is_empty() {
                balance(ui, game);
            } else {
                let names: Vec<_> = wanting.iter().map(|f| f.name()).collect();
                ui.label(RichText::new(format!("To drive it, bolt on: {}.", names.join(", "))).font(mono(13.0)).color(AMBER));
            }
            let chosen = play.bench_part().and_then(|i| Fitting::of(game.items[i].kind));
            if let Some(does) = play.bench_part().and_then(|i| Fitting::does_with(game.items[i].kind)) {
                ui.label(RichText::new(does).font(mono(12.0)).color(PAPER));
                if let Some(price) = play.bench_part().and_then(|i| game.owing(i)) {
                    let short = price.saturating_sub(game.stores.credit);
                    let (words, ink) = if short > 0 { (format!("Costs {price} from the stores book, {short} more than you have. Jobs off the boards pay in."), AMBER) } else { (format!("Costs {price} from the stores book, paid as it goes on."), GLOW) };
                    ui.label(RichText::new(words).font(mono(12.0)).color(ink));
                }
            }
            if let Some(cut) = play.bench_cut() {
                ui.label(RichText::new(cut.does()).font(mono(12.0)).color(PAPER));
                if let Some(to) = play.hand.marked {
                    let (words, ink) = quote(game, to);
                    ui.label(RichText::new(words).font(mono(12.0)).color(ink));
                }
            }
            let instructions = if play.hand.marked.is_some() {
                play.pad.say("<A> <D> mark out  <ENTER> cut and weld  ESC leave it", "D-pad mark out  {A} cut and weld")
            } else if play.bench_cut().is_some() {
                play.pad.say("<W> <S> choose  <A> <D> mark out a new size  <U> done", "D-pad choose / mark out a new size  {B} done")
            } else if play.bench_held().is_some() {
                play.pad.say("<W> <A> <S> <D> slide  <Z> <X> turn  <ENTER> bolt down\nor point and click  ESC put it back", "D-pad slide  {LB} {RB} turn\n{A} bolt down  {B} put it back")
            } else if chosen.is_some_and(Fitting::movable) {
                play.pad.say("<ENTER> pick up  <A> take off  <D> put on\n<W> <S> choose  or click a part  <U> done", "{A} pick up  D-pad left off / right on\nD-pad choose  {B} done")
            } else {
                play.pad.say("<W> <S> choose  <A> <D> move  or click a part  <U> done", "D-pad choose / move  {A} cycle part  {B} done")
            };
            let (text, colour) = if game.fitting {
                ("WINDING...", AMBER)
            } else if play.bench_held().is_some() || play.hand.marked.is_some() {
                (instructions.as_str(), GLOW)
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
        Dial::Width => format!("{:>3.0} mm tread", 74.0 * spec.tyre_scale),
        Dial::Diameter => format!("{:>3.0} mm wheel", 2000.0 * spec.wheel_radius),
        Dial::Gearing => format!("{:>3.0} N {:>2.0} km/h", (0..spec.wheels.len()).map(|i| spec.pull(i)).sum::<f32>() / spec.wheel_radius, spec.free_speed * spec.wheel_radius * 3.6 * 0.91),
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

/// What it would come to: the steel, and what the stores book asks.
fn quote(game: &Game, to: Frame) -> (String, Color32) {
    let steel = to.steel() - game.setup.frame.steel();
    let price = game.weld_price(to);
    let short = price.saturating_sub(game.stores.credit);
    let kg = format!("{:.1} kg {}", steel.abs(), if steel < 0.0 { "lighter" } else { "heavier" });
    if price == 0 {
        (format!("{kg}. Nothing to pay here."), GLOW)
    } else if short > 0 {
        (format!("{kg}. Costs {price} from the stores book, {short} more than you have. Jobs off the boards pay in."), AMBER)
    } else {
        (format!("{kg}. Costs {price} from the stores book, paid when it is cut."), GLOW)
    }
}

/// One way of cutting the frame: a notch for every size, the one it is and
/// the one that is marked out.
fn size(ui: &mut egui::Ui, play: &Play, cut: Cut, chosen: bool) {
    let colour = if chosen { GLOW } else { DIM };
    let (now, marked) = (play.game.setup.frame.get(cut), play.bench_frame().get(cut));
    let (low, high) = cut.ends();
    ui.horizontal(|ui| {
        ui.label(RichText::new(if chosen { ">" } else { " " }).font(mono(13.0)).color(GLOW));
        ui.label(RichText::new(format!("{:<12}", cut.name())).font(mono(13.0)).color(colour));
        ui.label(RichText::new(format!("{low:>5}")).font(mono(11.0)).color(DIM));
        let (rect, _) = ui.allocate_exact_size(V2::new(62.0, 14.0), egui::Sense::hover());
        for (n, v) in (Cut::LEAST..=Cut::MOST).enumerate() {
            let cell = Rect::from_min_size(rect.min + V2::new(n as f32 * 8.9, 1.0), V2::new(7.4, 12.0));
            let ink = if v == marked && marked != now { AMBER } else if v == now { colour } else { DARK };
            ui.painter().rect_filled(cell, 1.0, ink);
            if v == 0 && ink == DARK {
                // How the depot made it.
                ui.painter().rect_filled(Rect::from_center_size(cell.center(), V2::splat(3.0)), 0.0, DIM);
            }
        }
        ui.label(RichText::new(format!("{high:<5}")).font(mono(11.0)).color(DIM));
        let cm = |f: Frame| f.size(cut) * 100.0;
        let ink = if marked != now { AMBER } else { colour };
        ui.label(RichText::new(format!("{:>3.0} cm", cm(play.bench_frame()))).font(mono(13.0)).color(ink));
    });
}

fn title(game: &Game, i: usize) -> String {
    let it = &game.items[i];
    match Fitting::of(it.kind) {
        Some(Fitting::Pennant) => format!("{} pennant", pennant_colour(it.tag)).to_uppercase(),
        // Two different things go in the same place.
        Some(Fitting::Gearbox | Fitting::Controller) => it.kind.name().to_owned(),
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
    let colour = if chosen { GLOW } else if on { Color32::from_rgb(200, 202, 194) } else { DIM };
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
                p.rect_filled(Rect::from_center_size(Pos2::new(x, y), V2::new(10.0, 3.0)), 1.0, Color32::from_rgb(56, 56, 54));
            }
        }
        p.rect_filled(body, 2.0, DARK);
        let third = body.width() / 3.0;
        let cell = |a: f32, b: f32| Rect::from_min_max(Pos2::new(body.left() + a * third, body.top()), Pos2::new(body.left() + b * third, body.bottom())).shrink(1.5);
        let fitting = Fitting::of(game.items[i].kind);
        let spec = &game.rover.spec;
        let (rack, long, short) = (spec.rack(), spec.end(End::Tail), spec.body_half.z);
        let along = |z: f32| (long - z) / (long + short) * 3.0;
        // One that goes anywhere is drawn the size it is, where it stands.
        let movable = fitting.filter(|f| f.movable());
        if let Some(f) = movable.filter(|_| on) {
            let ((c, half), wide) = (f.room(spec), spec.body_half.x);
            // One on a bumper sticks out past the end.
            let x = (body.left() + along(c.z) * third).clamp(body.left() - 1.0, body.right() + 1.0);
            let at = Pos2::new(x,body.center().y + c.x / wide * body.height() * 0.5);
            let size = V2::new(half.z * 2.0 / (long + short) * body.width(), half.x / wide * body.height());
            p.rect_filled(Rect::from_center_size(at, size), 1.0, colour);
        }
        let places = fitting.filter(|_| movable.is_none()).map_or(&[][..], Fitting::spots);
        for s in places.iter().filter(|s| **s != Spot::Ground) {
            let at = match (s, fitting) {
                (Spot::On, Some(Fitting::Screen | Fitting::Lamps)) => cell(2.0, 3.0),
                (Spot::On, Some(Fitting::Axle)) => cell(0.0, 0.5),
                (Spot::On, Some(Fitting::Motors | Fitting::Pump | Fitting::Gauge)) => cell(0.0, 0.5),
                (Spot::On, Some(Fitting::Rear)) => cell(0.2, 1.0),
                (Spot::On, Some(Fitting::Locks)) => cell(2.1, 2.8),
                (Spot::On, Some(Fitting::Meters | Fitting::Controller)) => cell(1.1, 1.9),
                (Spot::On, Some(Fitting::Gearbox)) if spec.layout.drive == End::Nose => cell(1.5, 2.2),
                (Spot::On, Some(Fitting::Gearbox)) => cell(0.8, 1.5),
                (Spot::On, Some(Fitting::Front)) => cell(2.3, 2.9),
                (Spot::On, Some(Fitting::Back)) => cell(0.1, 0.7),
                (Spot::On, Some(Fitting::Battery)) => cell(1.1, 1.9),
                (Spot::Front, _) => cell(2.0, 3.0),
                (Spot::Back, _) => cell(0.0, 1.0),
                (Spot::Steer, _) => cell(0.5, 1.0),
                (Spot::On, Some(Fitting::Pennant)) => cell(0.0, 1.0),
                _ => cell(along(rack.1), along(rack.0)),
            };
            if *s == spot {
                p.rect_filled(at, 1.0, colour);
            } else {
                p.rect_stroke(at, 1.0, Stroke::new(1.0_f32, Color32::from_rgb(52, 66, 42)), egui::StrokeKind::Inside);
            }
        }
        let price = game.owing(i).map(|p| format!("pay {p}"));
        let place = match spot {
            Spot::Ground => price.as_deref().unwrap_or("off"),
            Spot::On if fitting == Some(Fitting::Axle) => "fixed",
            Spot::Steer => "steer",
            Spot::Front => "front",
            Spot::Back => "back",
            Spot::On => "on",
            Spot::At(m) => m.on_bumper().map_or(m.turn.name(), |end| if end == End::Nose { "front" } else { "rear" }),
        };
        ui.label(RichText::new(format!("{place:<6}{:>4.1} kg", game.items[i].mass)).font(mono(13.0)).color(colour));
    });
}

/// How the weight sits on the wheels, as scales under them read it: the
/// front pair against whatever is behind them, and one side against the other.
fn balance(ui: &mut egui::Ui, game: &Game) {
    let load = |on: &dyn Fn(usize) -> bool| game.rover.wheels.iter().enumerate().filter(|(i, _)| on(*i)).map(|(_, w)| w.load).sum::<f32>();
    let left = |i: usize| game.rover.spec.wheels[i].attach.x < 0.0;
    scales(ui, ("TAIL", load(&|i| i >= 2)), ("NOSE", load(&|i| i < 2)));
    scales(ui, ("LEFT", load(&left)), ("RIGHT", load(&|i| !left(i))));
}

fn scales(ui: &mut egui::Ui, (a, tail): (&str, f32), (b, nose): (&str, f32)) {
    if nose + tail < 1.0 {
        return;
    }
    let share = nose / (nose + tail);
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("  {a} {:>4.1} kg", tail / 9.81)).font(mono(13.0)).color(PAPER));
        let (rect, _) = ui.allocate_exact_size(V2::new(92.0, 12.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(Rect::from_center_size(rect.center(), V2::new(rect.width(), 3.0)), 1.0, DARK);
        p.rect_filled(Rect::from_center_size(rect.center(), V2::new(1.5, 9.0)), 0.0, DIM);
        p.circle_filled(Pos2::new(rect.left() + share * rect.width(), rect.center().y), 4.5, PAPER);
        ui.label(RichText::new(format!("{:>4.1} kg {b}", nose / 9.81)).font(mono(13.0)).color(PAPER));
    });
}

/// Boxes round what is pointed at, or round every place the part in hand
/// goes, and the pointer itself with a word on what a click does.
fn outlines(ctx: &egui::Context, play: &Play) {
    let game = &play.game;
    let rect = ctx.content_rect();
    let paint = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("bench-marks")));
    let draw = |m: &Mark, stroke: Stroke| frame(play, &paint, rect, m, stroke);
    for m in play.bench_ghost() {
        draw(&m, Stroke::new(1.6_f32, AMBER));
    }
    let marks = play.bench_marks();
    if let Some((i, f)) = play.bench_held() {
        return held(play, &paint, rect, i, f, &marks);
    }
    let over =play.bench_over().filter(|_| play.hand.pointing);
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
    let (words, ink) = match (play.hand.part, over) {
        (Some(i), Some(m)) if m.spot == game.spot_of(i) => (format!("{}\nleave it where it is", title(game, i)), PAPER),
        (Some(i), Some(m)) => {
            let place = match m.spot {
                Spot::Steer => "unlock rear steering",
                Spot::Front => "drive the front wheels",
                Spot::Back => "drive the back wheels",
                Spot::On if Fitting::of(game.items[i].kind) == Some(Fitting::Axle) => "pin rear wheels straight",
                _ => "bolt it on",
            };
            (format!("{}\n{place}", title(game, i)), GLOW)
        }
        (Some(i), None) => (format!("{}\nput it on the ground", title(game, i)), AMBER),
        (None, Some(m)) => (title(game, m.item), GLOW),
        (None, None) => (String::new(), PAPER),
    };
    pointer(&paint, at, play.hand.part.is_some(), ink);
    say(&paint, at, words, ink);
}

fn on_screen(play: &Play, rect: Rect, p: Vec3) -> Option<Pos2> {
    project(play.view, p).map(|(q, _)| rect.center() + V2::new(q.x, q.y) * rect.height())
}

fn line(paint: &egui::Painter, ends: [Option<Pos2>; 2], stroke: Stroke) {
    if let [Some(a), Some(b)] = ends {
        paint.line_segment([a, b], Stroke::new(stroke.width + 2.0, CASE.gamma_multiply(0.7)));
        paint.line_segment([a, b], stroke);
    }
}

fn frame(play: &Play, paint: &egui::Painter, rect: Rect, m: &Mark, stroke: Stroke) {
    let corners = m.corners().map(|p| on_screen(play, rect, p));
    for a in 0..8usize {
        for bit in [1, 2, 4] {
            if a & bit == 0 {
                line(paint, [corners[a], corners[a | bit]], stroke);
            }
        }
    }
}

/// A part held over the lid: every hole it could be bolted over as it is
/// turned now, the room it would fill, which way it faces, and what is in
/// the way if it will not go there.
fn held(play: &Play, paint: &egui::Painter, rect: Rect, i: usize, f: Fitting, marks: &[Mark]) {
    let (game, hand) = (&play.game, &play.hand);
    let spec = &game.rover.spec;
    let (at, rot) = game.shown_rover();
    let bumpers = [End::Nose, End::Tail].map(Mount::bumper).into_iter().filter(|_| f == Fitting::Winch);
    for hole in f.holes(hand.over.turn, spec).into_iter().chain(bumpers) {
        if let Some(p) = on_screen(play, rect, at + rot * hole.at(spec)) {
            paint.circle_filled(p, 2.2, CASE.gamma_multiply(0.7));
            paint.circle_filled(p, 1.3, GLOW.gamma_multiply(0.8));
        }
    }
    let clash = play.bench_clash();
    let colour = if clash.is_some() || hand.off { AMBER } else { GLOW };
    for m in marks {
        let stroke = Stroke::new(2.0_f32, colour);
        frame(play, paint, rect, m, stroke);
        // An arrow out of the side it faces.
        let (out, side) = (hand.over.turn.out(), hand.over.turn.by(1).out());
        let foot = out * m.half.dot(out.abs());
        let to = |along: f32, across: f32| on_screen(play, rect, m.centre + m.rot * (foot + out * along + side * across));
        for ends in [[to(0.0, 0.0), to(0.1, 0.0)], [to(0.1, 0.0), to(0.07, 0.025)], [to(0.1, 0.0), to(0.07, -0.025)]] {
            line(paint, ends, stroke);
        }
    }
    let what = match clash {
        Some(why) => why.to_lowercase(),
        None if hand.off => "put it on the ground".to_owned(),
        None if game.spot_of(i) == Spot::At(hand.over) => "leave it where it is".to_owned(),
        None if hand.over.low => format!("bolt it to the {}", hand.over.name()),
        None => format!("bolt it on here, facing {}", hand.over.turn.name()),
    };
    let at = if hand.pointing {
        let at = rect.center() + V2::new(hand.cursor.x, hand.cursor.y) * rect.height();
        pointer(paint, at, true, colour);
        at
    } else if let Some(p) = marks.first().and_then(|m| on_screen(play, rect, m.centre)) {
        p
    } else {
        return;
    };
    // Clear of the part and its arrow.
    say(paint, at + V2::new(50.0, -80.0),format!("{}\n{what}", title(game, i)), colour);
}

pub(super) fn pointer(paint: &egui::Painter, at: Pos2, full: bool, colour: Color32) {
    paint.circle_stroke(at, 7.0, Stroke::new(4.5_f32, CASE));
    paint.circle_stroke(at, 7.0, Stroke::new(2.0_f32, colour));
    if full {
        paint.circle_filled(at, 4.0, colour);
    }
}

fn say(paint: &egui::Painter, at: Pos2, text: String, colour: Color32) {
    if !text.is_empty() {
        let words = paint.layout_no_wrap(text, mono(14.0), colour);
        let bubble = Rect::from_min_size(at + V2::new(16.0, -words.size().y - 10.0), words.size());
        paint.rect_filled(bubble.expand(5.0), 4.0, CASE);
        paint.galley(bubble.min, words, colour);
    }
}

#[test]
fn a_full_workshop_keeps_the_selected_air_equipment_in_view() {
    let mut play = Play::fresh(42);
    crate::workbench::test_yard(&mut play);
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, V2::new(1280.0, 720.0));
    let frame = |play: &Play| {
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        ctx.run(input, |ctx| bench(ctx, play))
    };
    for (tag, name) in [("kit-pump", "TYRE PUMP"), ("kit-gauge", "AIR GAUGE")] {
        for _ in 0..play.bench_rows() {
            if play.bench_on(tag) { break; }
            play.bench_step(1);
        }
        assert!(play.bench_on(tag));
        frame(&play);
        let output = frame(&play);
        let visible = |words: &str| output.shapes.iter().any(|s| {
            let egui::Shape::Text(t) = &s.shape else { return false };
            let bounds = Rect::from_min_size(t.pos, t.galley.size());
            t.galley.text().trim() == words && s.clip_rect.intersect(screen).contains_rect(bounds)
        });
        assert!(visible("WORKSHOP") && visible(name), "{name}");
    }
}
