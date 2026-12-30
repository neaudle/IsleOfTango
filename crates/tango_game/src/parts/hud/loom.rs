// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The supplies' wiring diagram: each part on the rover with one coloured
//! wire to whatever feeds it. The supplies show what they stand at now, and
//! a part that gets nothing has a dead lamp. `workbench/loom.rs` has where
//! everything is and what a click does.

use super::*;
use crate::workbench::{CARD, LoomEnd as End, SUPPLY, project};
use egui::epaint::CubicBezierShape;
use tango_core::loom::{Feed, Loom, MotorLead, Wire};
use tango_core::power::{BREAKER_W, CONVERTER_W, PACK_WH};

const PLATE: Color32 = Color32::from_rgb(38, 40, 38);
const EDGE: Color32 = Color32::from_rgb(70, 72, 68);
const OFF: Color32 = Color32::from_rgb(92, 94, 88);

/// The colour of a wire is that of what it is fed from, here and on the
/// rover itself (`loom_view.rs`).
fn colour(feed: Option<Feed>) -> Color32 {
    feed.map_or(OFF, |f| {
        let [_, r, g, b] = crate::loom_view::wire_hex(f).to_be_bytes();
        Color32::from_rgb(r, g, b)
    })
}

/// The way a wire hangs from one end to the other: with slack enough to
/// sag, but not to curl up when the ends are close.
fn hang(start: Pos2, end: Pos2, u: f32) -> [Pos2; 4] {
    let reach = V2::new((end.x - start.x).abs() * 0.5, 0.0);
    let sag = V2::new(0.0, (start.distance(end) * 0.2).min(26.0 * u));
    [start, start + reach + sag, end - reach + sag, end]
}

fn cable(p: &egui::Painter, points: [Pos2; 4], ink: Color32, u: f32) {
    for (wide, ink) in [(7.0, Color32::BLACK), (3.5, ink)] {
        p.add(CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, Stroke::new(wide * u, ink)));
    }
    p.circle(points[3], 4.5 * u, ink, Stroke::new(1.5 * u, Color32::BLACK));
}

pub(super) fn loom(ctx: &egui::Context, play: &Play) {
    let (game, hand, b) = (&play.game, &play.hand, play.board());
    let (rover, loom) = (&game.rover, &game.kit.loom);
    let screen = ctx.content_rect();
    let u = screen.height() / 900.0;
    let on = |v: Vec2| screen.center() + V2::new(v.x, v.y) * screen.height();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("wiring")));
    let text = |at: Pos2, align: Align2, size: f32, words: &str, ink: Color32| p.text(at, align, words, mono(size * u), ink);
    let tip = play.loom_tip();
    let motor = matches!(tip, Some(End::Motor(_))) || (tip.is_none() && hand.motor_focus);
    let chosen = match (hand.strand, tip) {
        (Some(wire), _) | (None, Some(End::Wire(wire))) => wire,
        _ => hand.tail,
    };

    // From the wire in question to what it belongs to on the rover.
    let card = Rect::from_min_size(on(b.corner), V2::new(CARD.x, CARD.y) * screen.height());
    if !motor && game.wire_live(chosen)
        && let Some((q, _)) = project(play.view, play.wire_place(chosen))
    {
        let (part, edge) = (on(q), Pos2::new(card.left(), on(b.stud(chosen)).y));
        for (wide, ink) in [(5.0, CASE), (2.0, colour(loom.feed(chosen)))] {
            p.line_segment([part, edge], Stroke::new(wide * u, ink));
            p.circle_stroke(part, 9.0 * u, Stroke::new(wide * u, ink));
        }
    }

    p.rect(card, 5.0, CASE, Stroke::new(2.0_f32, Color32::from_rgb(56, 56, 54)), egui::StrokeKind::Inside);
    let left = card.left() + 18.0 * u;
    text(Pos2::new(left, card.top() + 16.0 * u), Align2::LEFT_TOP, 16.0, "POWER + DRIVE WIRING", GLOW);
    let view = play.pad.say("<V> overview   Alt + mouse orbit", "{Y} overview   right stick orbit");
    text(Pos2::new(left, card.top() + 40.0 * u), Align2::LEFT_TOP, 12.0, &view, PAPER);

    for feed in Feed::ALL {
        let at = on(b.supply(feed));
        let plate = Rect::from_center_size(at, V2::new(SUPPLY.x, SUPPLY.y) * 2.0 * screen.height());
        let there = feed != Feed::Pack || rover.spec.pack;
        let pointed = tip == Some(End::Feed(feed));
        let fits = hand.strand.map(|wire| there && Loom::clash(wire, feed).is_none());
        let edge = match fits {
            Some(false) if pointed => AMBER,
            Some(false) => EDGE,
            _ if pointed => GLOW,
            _ if there => colour(Some(feed)),
            _ => EDGE,
        };
        p.rect(plate, 4.0, PLATE, Stroke::new(if pointed { 3.0 } else { 2.0 } * u, edge), egui::StrokeKind::Inside);
        let (name, now, ink) = match feed {
            Feed::Battery if rover.spec.battery_wh <= 0.0 => ("BATTERY", "none".into(), DIM),
            Feed::Battery => ("BATTERY", format!("{:.1} V  {:.0}%", rover.volts, rover.charge() * 100.0), if rover.volts < tango_core::power::WEAK { AMBER } else { GLOW }),
            Feed::Converter if rover.tripped() => ("CONVERTER", "BREAKER OUT".into(), AMBER),
            Feed::Converter if !rover.powered(Wire::Converter) => ("CONVERTER", "dead".into(), AMBER),
            Feed::Converter => ("CONVERTER", format!("{:.0} of {CONVERTER_W:.0} W", rover.converter_w), if rover.rail < 0.97 { AMBER } else { GLOW }),
            Feed::Pack if !there => ("SECOND PACK", "none".into(), DIM),
            Feed::Pack if loom.joined() => ("SECOND PACK", "with battery".into(), GLOW),
            Feed::Pack => ("SECOND PACK", format!("{:.1} V  {:.0}%", rover.apart_volts, game.kit.pack_wh / PACK_WH * 100.0), GLOW),
        };
        text(at - V2::new(0.0, 22.0 * u), Align2::CENTER_CENTER, 14.0, name, if there { PAPER } else { DIM });
        text(at + V2::new(0.0, 2.0 * u), Align2::CENTER_CENTER, 14.0, &now, ink);
        // How much of what it has is being asked for.
        if feed == Feed::Converter {
            let bar = Rect::from_center_size(at + V2::new(0.0, 25.0 * u), V2::new(108.0, 7.0) * u);
            let full = (rover.converter_w / BREAKER_W).min(1.0);
            p.rect_filled(bar, 1.0, Color32::BLACK);
            p.rect_filled(bar.with_max_x(bar.left() + bar.width() * full), 1.0, ink);
            let mark = bar.left() + bar.width() * CONVERTER_W / BREAKER_W;
            p.vline(mark, bar.y_range(), Stroke::new(2.0 * u, AMBER));
        }
    }

    let bad = |wire: Wire| game.wire_live(wire) && game.wire_trouble(wire).is_some();
    for wire in Wire::ALL {
        let (stud, live) = (on(b.stud(wire)), game.wire_live(wire));
        if !wire.supplies() {
            let row = on(b.row(wire));
            if !motor && wire == chosen {
                let bar = Rect::from_min_max(row - V2::new(8.0, 20.0) * u, stud + V2::new(14.0, 20.0) * u);
                p.rect_filled(bar, 3.0, PLATE);
            }
            let ink = if !live { OFF } else if bad(wire) { AMBER } else if !motor && wire == chosen { GLOW } else { DIM };
            let name = if live { wire.name().to_owned() } else { format!("{} (none)", wire.name()) };
            text(row, Align2::LEFT_CENTER, 14.0, &name, ink);
        } else if !motor && wire == chosen {
            p.circle_stroke(stud, 11.0 * u, Stroke::new(1.5 * u, GLOW));
        }
        // Its stud is lit while anything comes down the wire. The generator's
        // comes the other way.
        let fed = live && match wire {
            Wire::Pack => true,
            Wire::Generator => rover.engine.running(),
            _ => rover.fed(wire) > 0.0,
        };
        p.circle(stud, 6.0 * u, if fed { GLOW } else { PLATE }, Stroke::new(1.5 * u, if live && !fed { AMBER } else { DIM }));
    }

    // The wires last, with the one in question on top.
    let mut wires = Wire::ALL;
    wires.sort_by_key(|w| *w == chosen);
    for wire in wires.into_iter().filter(|w| game.wire_live(*w)) {
        let start = on(b.stud(wire));
        let held = hand.strand == Some(wire);
        let (end, ink) = match loom.feed(wire) {
            _ if held => (on(hand.cursor), GLOW),
            Some(feed) => (on(b.socket(wire, feed)), colour(Some(feed))),
            // Off everything, it hangs down with its end bare.
            None => {
                let out = if wire.supplies() { 26.0 } else { 22.0 };
                (start + V2::new(out, 20.0) * u, OFF)
            }
        };
        let ink = if wire == chosen || hand.strand.is_none() { ink } else { ink.gamma_multiply(0.6) };
        // From one supply to another it goes round the outside.
        let round = wire.supplies() && !held && loom.feed(wire).is_some();
        let points = if round {
            let out = V2::new(if wire == Wire::Pack { 62.0 } else { 40.0 } * u, 0.0);
            [start, start + out, end + out, end]
        } else {
            hang(start, end, u)
        };
        cable(&p, points, ink, u);
    }

    let active = rover.spec.drive_controller();
    let ink = if active.is_none() { AMBER } else if motor { GLOW } else { PAPER };
    let y = on(b.motor(loom.motor)).y;
    text(Pos2::new(left, y), Align2::LEFT_CENTER, 14.0, "MOTOR COMMAND", ink);
    for lead in MotorLead::ALL {
        let at = on(b.motor(lead));
        let button = Rect::from_center_size(at, V2::new(96.0, 36.0) * u);
        let selected = lead == loom.motor;
        let focused = tip == Some(End::Motor(lead)) || (motor && tip.is_none() && selected);
        let border = if focused { GLOW } else { EDGE };
        p.rect(button, 3.0, if selected { ink } else { PLATE }, Stroke::new(if focused { 3.0 } else { 1.0 } * u, border), egui::StrokeKind::Inside);
        text(at, Align2::CENTER_CENTER, 14.0, &lead.key().to_uppercase(), if selected { CASE } else { PAPER });
    }
    use tango_core::gearing::Controller;
    let path = match active {
        None if !rover.spec.motor_on => "MOTOR MISSING     NO DRIVE",
        None => "COMPUTER  ->  ESC MISSING     NO DRIVE",
        Some(Controller::Own) => "COMPUTER  ->  MOTOR",
        Some(Controller::Race) => "COMPUTER  ->  RACE ESC  ->  MOTOR",
        Some(Controller::Field) => "COMPUTER  ->  FIELD ESC  ->  MOTOR",
    };
    text(Pos2::new(left, y + 35.0 * u), Align2::LEFT_CENTER, 14.0, path, ink);

    // What is pointed at, or what is wrong with it.
    let mut y = card.top() + 0.69 * screen.height();
    let mut say = |words: &str, ink: Color32| {
        let lines = p.layout(words.to_owned(), mono(13.0 * u), ink, card.width() - 36.0 * u);
        let tall = lines.size().y;
        if y + tall > card.bottom() - 54.0 * u { return; }
        p.galley(Pos2::new(left, y), lines, ink);
        y += tall + 7.0 * u;
    };
    match tip {
        _ if motor => {
            say("Auto uses a fitted speed controller (ESC). Direct bypasses it. ESC needs one fitted.", PAPER);
            if let Some(controller) = active {
                let m = controller.manner();
                say(&format!("Full throttle in {:.2} s    Boost x{:.2}    Revs x{:.2}", 1.0 / m.follows, m.boost, m.revs), GLOW);
            }
        }
        Some(End::Feed(feed)) => say(feed.does(), PAPER),
        _ => {
            say(chosen.does(), PAPER);
            if let Some(feed) = loom.feed(chosen).filter(|_| game.wire_live(chosen)) {
                say(feed.does(), DIM);
            }
        }
    }
    // Keep the selected fault visible even with several loose wires.
    let mut faults = Wire::ALL;
    faults.sort_by_key(|w| *w != chosen);
    for trouble in faults.into_iter().filter_map(|w| game.wire_trouble(w)) {
        say(&trouble, AMBER);
    }

    let how = if hand.strand.is_some() {
        play.pad.say("click a supply to connect it, or nothing to leave it off\nright click leaves it as it was", "{B} leaves it as it was")
    } else if motor {
        play.pad.say("click a route or <A> <D> change   <W> <S> choose   <U> done", "D-pad left / right route   up / down choose   {B} done")
    } else {
        play.pad.say("click a part, then a supply   or <W> <S> choose  <A> <D> move\n<U> done", "D-pad up / down choose   left / right move its wire\n{B} done")
    };
    text(Pos2::new(left, card.bottom() - 16.0 * u), Align2::LEFT_BOTTOM, 12.0, &how, if hand.strand.is_some() { GLOW } else { DIM });
    if hand.pointing {
        super::bench::pointer(&p, on(hand.cursor), hand.strand.is_some(), GLOW);
    }
}
