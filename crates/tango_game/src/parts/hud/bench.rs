// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is said of each part while the spanners are out, the list of what is
//! in the stores, the card of settings, and the pointer that picks parts up
//! (`workbench.rs`).

use super::*;
use crate::workbench::{Mark, ROW, project};
use tango_core::game::Game;
use tango_core::frame::{Cut, Frame};
use tango_core::kit::{End, Fitting, Mount, Spot, pennant_colour};
use tango_core::setup::{Dial, REACH};

const DARK: Color32 = Color32::from_rgb(34, 34, 32);
/// How wide a note on a part runs before it wraps.
const NOTE: f32 = 340.0;

/// The spanners are out. Parts on the rover or lying by it are told of where
/// they are ([`outlines`]), and those in the stores are in a [`list`]. The card
/// is for the rest: what keeps it from driving, and the settings.
pub(super) fn bench(ctx: &egui::Context, play: &Play) {
    if play.bench.is_none() {
        return;
    }
    let game = &play.game;
    outlines(ctx, play);
    egui::Area::new(egui::Id::new("bench")).anchor(Align2::RIGHT_BOTTOM, [-18.0, -18.0]).show(ctx, |ui| {
        case().show(ui, |ui| {
            ui.set_width(372.0);
            ui.spacing_mut().item_spacing.y = 5.0;
            let next = match play.hand.angle {
                crate::workbench::Angle::Quarter => "lid",
                crate::workbench::Angle::Lid => "settings",
                crate::workbench::Angle::Wheels => "overview",
            };
            let key = play.pad.say("<V>", "{Y}");
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{key} {next}")).font(mono(13.0)).color(GLOW));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("STORES BOOK {}", game.stores.credit)).font(mono(13.0)).color(PAPER));
                });
            });
            if play.bench_setting() {
                settings(ui, play);
            } else {
                piles(ui, play);
            }
            let wanting = game.kit.wanting();
            if !wanting.is_empty() {
                let names: Vec<_> = wanting.iter().map(|f| f.name()).collect();
                ui.label(RichText::new(format!("To drive it, bolt on: {}.", names.join(", "))).font(mono(13.0)).color(AMBER));
            }
            let chosen = play.bench_part().and_then(|i| Fitting::of(game.items[i].kind));
            let instructions = if play.hand.marked.is_some() {
                play.pad.say("<A> <D> mark out  <ENTER> cut and weld  ESC leave it", "D-pad mark out  {A} cut and weld")
            } else if play.bench_held().is_some() {
                play.pad.say("<W> <A> <S> <D> slide  <Z> <X> turn  <ENTER> bolt down\nor point and click  ESC put it back", "D-pad slide  {LB} {RB} turn\n{A} bolt down  {B} put it back")
            } else if play.bench_setting() {
                play.pad.say("<W> <S> choose  <A> <D> change  <U> done", "D-pad choose / change  {B} done")
            } else if play.bench_part().is_some_and(|i| game.in_store(i) && game.owing(i).is_none()) {
                play.pad.say("<W> <S> next part  <ENTER> select\n<A> set beside rover  <D> fit  <U> done", "D-pad up/down choose  {A} select\nLeft set beside rover  Right fit  {B} done")
            } else if play.bench_part().is_some_and(|i| game.at_stores() && game.spot_of(i) == Spot::Ground && !game.in_store(i)) {
                play.pad.say("<W> <S> next part  <ENTER> select\n<A> store  <D> fit  <U> done", "D-pad up/down choose  {A} select\nLeft store  Right fit  {B} done")
            } else if chosen.is_some_and(Fitting::movable) {
                play.pad.say("<W> <S> next part  <ENTER> pick up\n<A> take off  <D> put on  <U> done", "D-pad next part, left off / right on\n{A} pick up  {B} done")
            } else {
                play.pad.say("<W> <S> next part  <A> <D> move\nor click a part  <U> done", "D-pad next part / move\n{A} cycle part  {B} done")
            };
            let (text, colour) = if game.fitting {
                ("WINDING...", AMBER)
            } else if play.bench_held().is_none() && play.hand.part.is_some() {
                ("click a place to bolt it on, or beside the rover", GLOW)
            } else {
                (instructions.as_str(), PAPER)
            };
            ui.label(RichText::new(text).font(mono(12.0)).color(colour));
        });
    });
}

/// Whose the parts within reach are, with the pile the chosen one is in lit.
fn piles(ui: &mut egui::Ui, play: &Play) {
    let [on, off, sale] = play.bench_count();
    let selling = play.bench_part().is_some_and(|i| play.game.owing(i).is_some());
    ui.horizontal(|ui| {
        let ink = |lit: bool| if lit { GLOW } else { DIM };
        ui.label(RichText::new(format!("YOURS {on} on, {off} off")).font(mono(13.0)).color(ink(!selling)));
        if sale > 0 {
            ui.label(RichText::new(format!("[{}]", play.pad.say("<X>", "{RB}"))).font(mono(13.0)).color(PAPER));
            ui.label(RichText::new(format!("FOR SALE {sale}")).font(mono(13.0)).color(ink(selling)));
        }
    });
}

/// Five holes each, the size of the frame where there is a welder, the hose,
/// and what the wheels weigh at with all that.
fn settings(ui: &mut egui::Ui, play: &Play) {
    let (game, row) = (&play.game, play.hand.setting);
    let dials = play.bench_dials();
    for (k, dial) in dials.iter().enumerate() {
        setting(ui, game, *dial, k == row);
    }
    if matches!(dials.get(row), Some(Dial::Gearing | Dial::Range)) {
        let hint = if dials.contains(&Dial::Range) {
            let spec = &game.rover.spec;
            let crawl = spec.free_speed * spec.wheel_radius * 3.6
                / (spec.reduction() * spec.ratios[0] * tango_core::rover::Drive::CRAWL_REDUCTION);
            format!("Crawl {crawl:.1} km/h · No-load speeds in 1 / 2 / 3")
        } else {
            "Pull at rest · No-load speed".to_owned()
        };
        ui.label(RichText::new(hint).font(mono(12.0)).color(PAPER));
    }
    for (k, cut) in play.bench_cuts().iter().enumerate() {
        size(ui, play, *cut, dials.len() + k == row);
    }
    if let Some(hose) = play.bench_pressure() {
        let selected = row == hose;
        let mark = if selected { ">" } else { " " };
        let line = format!("{mark} PRESSURE      SOFT  <   >  ROAD   {:>3.0} kPa", game.rover.tyres.pressure());
        ui.label(RichText::new(line).font(mono(13.0)).color(if selected { GLOW } else { DIM }));
    }
    balance(ui, game);
    if let Some(cut) = play.bench_cut() {
        ui.label(RichText::new(cut.does()).font(mono(12.0)).color(PAPER));
        if let Some(to) = play.hand.marked {
            let (words, ink) = quote(game, to);
            ui.label(RichText::new(words).font(mono(12.0)).color(ink));
        }
    }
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
        Dial::Gearing | Dial::Range => {
            let fixed = spec.gearbox == tango_core::gearing::Gearbox::Fixed;
            let [first, second, third] = if fixed { [1.0; 3] } else { spec.ratios };
            let speed = spec.free_speed * spec.controller.manner().revs * spec.wheel_radius * 3.6 / spec.reduction();
            if dial == Dial::Range {
                format!("{:.0}/{:.0}/{:.0} km/h", speed / first, speed / second, speed / third)
            } else {
                let torque: f32 = (0..spec.wheels.len()).map(|i| {
                    spec.pull(i) * if i < 4 { first * spec.gearbox.keeps() } else { 1.0 }
                }).sum();
                let pull = torque / spec.wheel_radius;
                if fixed { format!("{pull:.0} N {speed:.0} km/h") } else { format!("{pull:.0} N in 1st") }
            }
        }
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
    if game.beyond_bed(to) {
        ("Too long or wide for the welding bed here. Ramsfold Works, across the water, takes any size.".into(), AMBER)
    } else if price == 0 {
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

/// What there is to know of a part, beside it: where it is, what it weighs,
/// what it costs and what it is for.
fn about(game: &Game, i: usize) -> (String, Color32) {
    let kind = game.items[i].kind;
    let place = match game.spot_of(i) {
        Spot::Ground if game.owing(i).is_some() => "for sale".to_owned(),
        Spot::Ground if game.in_store(i) => "in the stores".to_owned(),
        Spot::Ground => "off".to_owned(),
        Spot::On if Fitting::of(kind) == Some(Fitting::Axle) => "fixed".to_owned(),
        Spot::At(m) => m.name().to_owned(),
        spot => spot.name().to_lowercase(),
    };
    let head = format!("{}  {place}  {:.1} kg", title(game, i), game.items[i].mass);
    let does = Fitting::does_with(kind).unwrap_or_default();
    let Some(price) = game.owing(i) else { return (format!("{head}\n{does}"), GLOW) };
    let short = price.saturating_sub(game.stores.credit);
    if short > 0 {
        (format!("{head}\nIt costs {price}, {short} more than you have. Jobs off the boards pay in.\n{does}"), AMBER)
    } else {
        (format!("{head}\nIt costs {price}, paid as it goes on.\n{does}"), GLOW)
    }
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

/// What is in the stores, a line each with its price if it has one, and the
/// chosen one lit. Says where to put a word about that one.
fn list(paint: &egui::Painter, rect: Rect, play: &Play) -> Option<(usize, Pos2)> {
    let game = &play.game;
    let rows = play.bench_list();
    let on = |at: Vec2| rect.center() + V2::new(at.x, at.y) * rect.height();
    let size = V2::new(ROW.x, ROW.y) * rect.height();
    let chosen = if play.hand.pointing { play.hand.part.or(play.bench_listed()) } else { play.bench_part() };
    let font = || mono(size.y * 0.56);
    let mut told = None;
    let mut under = None;
    for &(i, at) in &rows {
        let row = Rect::from_center_size(on(at), size);
        let price = game.owing(i);
        if under != Some(price.is_some()) {
            under = Some(price.is_some());
            let group = rows.iter().filter(|(k, _)| game.owing(*k).is_some() == price.is_some()).count();
            let head = row.translate(V2::new(0.0, -size.y));
            let plate = Rect::from_min_size(head.min, V2::new(size.x, size.y * (group + 1) as f32));
            paint.rect_filled(plate.expand(5.0), 4.0, CASE);
            let name = if price.is_some() { "FOR SALE" } else { "YOURS, IN THE STORES" };
            paint.text(head.left_center() + V2::new(6.0, 0.0), Align2::LEFT_CENTER, name, font(), DIM);
        }
        let lit = chosen == Some(i);
        if lit {
            paint.rect_filled(row, 2.0, DARK);
            told = Some((i, row.right_center()));
        }
        let ink = match price {
            _ if lit => GLOW,
            Some(p) if p > game.stores.credit => DIM,
            _ => PAPER,
        };
        paint.text(row.left_center() + V2::new(6.0, 0.0), Align2::LEFT_CENTER, title(game, i), font(), ink);
        if let Some(price) = price {
            paint.text(row.right_center() - V2::new(6.0, 0.0), Align2::RIGHT_CENTER, price.to_string(), font(), ink);
        }
    }
    told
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
    let told = list(&paint, rect, play);
    if let Some((i, f)) = play.bench_held() {
        return held(play, &paint, rect, i, f, &marks);
    }
    let listed = play.bench_listed();
    let over = play.bench_over().filter(|_| play.hand.pointing && listed.is_none());
    let is_over = |m: &Mark| over.is_some_and(|o| o.item == m.item && o.spot == m.spot);
    for m in &marks {
        if is_over(m) {
            draw(m, Stroke::new(2.0_f32, GLOW));
        } else if play.hand.part.is_some() || (!play.hand.pointing && play.bench_part() == Some(m.item)) {
            draw(m, Stroke::new(1.2_f32, AMBER));
        }
    }
    if !play.hand.pointing {
        if let Some(m) = marks.iter().find(|m| play.bench_part() == Some(m.item)) {
            // One out of the picture is still told of, at the edge.
            let at = on_screen(play, rect, m.centre).unwrap_or(rect.center_bottom());
            let (words, ink) = about(game, m.item);
            say(&paint, rect, at, words, ink);
        } else if let Some((i, at)) = told {
            let (words, ink) = about(game, i);
            say(&paint, rect, at, words, ink);
        }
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
        (Some(i), None) => (format!("{}\n{}", title(game, i), put_by(play, i)), AMBER),
        (None, Some(m)) => about(game, m.item),
        (None, None) => listed.map_or((String::new(), PAPER), |i| about(game, i)),
    };
    pointer(&paint, at, play.hand.part.is_some(), ink);
    // Clear of the rest of the list.
    let at = told.filter(|_| listed.is_some()).map_or(at, |(_, row)| row);
    say(&paint, rect, at, words, ink);
}

/// Where a part goes that is let go of away from the rover.
fn put_by(play: &Play, i: usize) -> &'static str {
    let game = &play.game;
    if game.in_store(i) {
        return if game.owing(i).is_some() || play.bench_listed().is_some() { "leave in stores" } else { "set beside rover" };
    }
    match game.at_stores() {
        true => "put it in the stores",
        false => "put it on the ground",
    }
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
        None if hand.off => put_by(play, i).to_owned(),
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
    say(paint, rect, at + V2::new(50.0, -80.0), format!("{}\n{what}", title(game, i)), colour);
}

pub(super) fn pointer(paint: &egui::Painter, at: Pos2, full: bool, colour: Color32) {
    paint.circle_stroke(at, 7.0, Stroke::new(4.5_f32, CASE));
    paint.circle_stroke(at, 7.0, Stroke::new(2.0_f32, colour));
    if full {
        paint.circle_filled(at, 4.0, colour);
    }
}

/// Words beside a point, kept on the screen and clear of the card below.
fn say(paint: &egui::Painter, screen: Rect, at: Pos2, text: String, colour: Color32) {
    if !text.is_empty() {
        let words = paint.layout(text, mono(14.0), colour, NOTE);
        let room = Rect::from_min_max(screen.min + V2::splat(14.0), screen.max - words.size() - V2::new(14.0, 130.0));
        let bubble = Rect::from_min_size(room.clamp(at + V2::new(16.0, -words.size().y - 10.0)), words.size());
        paint.rect_filled(bubble.expand(5.0), 4.0, CASE);
        paint.galley(bubble.min, words, colour);
    }
}

#[test]
fn every_part_in_a_full_workshop_is_named_on_the_screen_when_it_is_chosen() {
    let mut play = Play::fresh(42);
    crate::workbench::test_yard(&mut play);
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, V2::new(1280.0, 720.0));
    let frame = |play: &Play| {
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        ctx.run(input, |ctx| bench(ctx, play))
    };
    for _ in 0..play.bench_rows() {
        let name = title(&play.game, play.bench_part().unwrap());
        let output = frame(&play);
        assert!(output.shapes.iter().any(|s| {
            let egui::Shape::Text(t) = &s.shape else { return false };
            t.galley.text().starts_with(&name) && screen.contains_rect(Rect::from_min_size(t.pos, t.galley.size()))
        }), "{name}");
        play.bench_step(1);
    }
}
