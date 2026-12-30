// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wiring diagram, one layer at a time. Power: each part on the rover
//! with one coloured wire to whatever feeds it. The supplies show what they
//! stand at now, and a part that gets nothing has a dead lamp. Signals: each
//! window and each part that reads, with what it makes of what is on its
//! lead, and the sensors with what they measure. `workbench/loom.rs` has
//! where everything is and what a click does.

use super::*;
use crate::workbench::{BUTTON, CARD, Deed, Layer, LoomEnd as End, ROUTE, SENSOR, SUPPLY, project};
use egui::epaint::CubicBezierShape;
use tango_core::loom::{Feed, Loom, MotorLead, Wire};
use tango_core::power::{BREAKER_W, CONVERTER_W, PACK_WH};
use tango_core::sense::{Input, Measure, Sense};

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

fn cable(p: &egui::Painter, points: [Pos2; 4], ink: Color32, wide: f32, u: f32) {
    for (wide, ink) in [(wide + 3.5, Color32::BLACK), (wide, ink)] {
        p.add(CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, Stroke::new(wide * u, ink)));
    }
    p.circle(points[3], (wide * 0.5 + 2.75) * u, ink, Stroke::new(1.5 * u, Color32::BLACK));
}

/// A signal lead is the colour of what its sensor measures, so one that
/// goes to a reader of something else stands out among them.
fn tint(measure: Measure) -> Color32 {
    match measure {
        Measure::Kmh => Color32::from_rgb(150, 205, 170),
        Measure::Percent => Color32::from_rgb(216, 120, 96),
        Measure::Volts => Color32::from_rgb(232, 200, 74),
        Measure::Celsius => Color32::from_rgb(226, 146, 190),
        Measure::Watts => Color32::from_rgb(206, 206, 196),
        Measure::Kpa => Color32::from_rgb(110, 172, 220),
        Measure::Degrees => Color32::from_rgb(180, 163, 238),
    }
}

/// What there is to say under the diagram.
type Notes = Vec<(String, Color32)>;

pub(super) fn loom(ctx: &egui::Context, play: &Play) {
    let (hand, b) = (&play.hand, play.board());
    let screen = ctx.content_rect();
    let u = screen.height() / 900.0;
    let on = |v: Vec2| screen.center() + V2::new(v.x, v.y) * screen.height();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("wiring")));
    let card = Rect::from_min_size(on(b.corner), V2::new(CARD.x, CARD.y) * screen.height());
    if hand.layer == Layer::Power {
        lead_out(&p, play, card, on, u);
    }
    p.rect(card, 5.0, CASE, Stroke::new(2.0_f32, Color32::from_rgb(56, 56, 54)), egui::StrokeKind::Inside);

    // What is pointed at, or chosen with the keys.
    let tip = play.loom_tip();
    let at = tip.unwrap_or(hand.focus);
    let button = |at: Vec2, name: &str, lit: bool, focused: bool, ink: Color32| {
        let plate = Rect::from_center_size(on(at), V2::new(BUTTON.x, BUTTON.y) * 2.0 * screen.height());
        let edge = if focused { (3.0, GLOW) } else { (1.0, EDGE) };
        p.rect(plate, 3.0, if lit { ink } else { PLATE }, Stroke::new(edge.0 * u, edge.1), egui::StrokeKind::Inside);
        p.text(plate.center(), Align2::CENTER_CENTER, name, mono(14.0 * u), if lit { CASE } else { ink });
    };
    for layer in Layer::ALL {
        button(b.tab(layer), layer.name(), layer == hand.layer, tip == Some(End::Layer(layer)), GLOW);
    }
    for deed in Deed::ALL {
        let idle = deed == Deed::Undo && hand.before.is_empty();
        button(b.deed(deed), deed.name(), false, at == End::Deed(deed), if idle { OFF } else { PAPER });
    }

    let left = card.left() + 18.0 * u;
    let (foot, mut notes) = match hand.layer {
        Layer::Power => (0.69, power(&p, play, at, card, on, u)),
        Layer::Signals => (0.68, signals(&p, play, at, on, u)),
    };
    if let End::Deed(deed) = at {
        notes.insert(0, (deed.does().into(), PAPER));
    }
    let mut y = card.top() + foot * screen.height();
    for (words, ink) in notes {
        let lines = p.layout(words, mono(13.0 * u), ink, card.width() - 36.0 * u);
        let tall = lines.size().y;
        if y + tall > card.bottom() - 70.0 * u {
            break;
        }
        p.galley(Pos2::new(left, y), lines, ink);
        y += tall + 7.0 * u;
    }

    let other = if hand.layer == Layer::Power { "signals" } else { "power" };
    let how = if hand.strand.is_some() {
        play.pad.say("click where it should go, or nothing to leave it off\nright click leaves it as it was", "{B} leaves it as it was")
    } else {
        let act = if matches!(at, End::Deed(_)) { ("<A> <D> along  <ENTER> do it", "left / right along   {A} do it") } else { ("<A> <D> move its wire", "left / right move its wire") };
        play.pad.say(
            &format!("click a part, then where to wire it   or <W> <S> choose\n{}   <Z> <X> {other}   <V> overview   <U> done", act.0),
            &format!("D-pad up / down choose   {}\n{{LB}} {{RB}} {other}   {{Y}} overview   {{B}} done", act.1),
        )
    };
    p.text(Pos2::new(left, card.bottom() - 14.0 * u), Align2::LEFT_BOTTOM, &how, mono(12.0 * u), if hand.strand.is_some() { GLOW } else { DIM });
    if hand.pointing {
        super::bench::pointer(&p, on(hand.cursor), hand.strand.is_some(), GLOW);
    }
}

/// From the wire in question to what it belongs to on the rover.
fn lead_out(p: &egui::Painter, play: &Play, card: Rect, on: impl Fn(Vec2) -> Pos2, u: f32) {
    let End::Wire(wire) = play.hand.strand.or(play.loom_tip()).unwrap_or(play.hand.focus) else { return };
    if !play.game.wire_live(wire) {
        return;
    }
    let Some((q, _)) = project(play.view, play.wire_place(wire)) else { return };
    let (part, edge) = (on(q), Pos2::new(card.left(), on(play.board().stud(wire)).y));
    for (wide, ink) in [(5.0, CASE), (2.0, colour(play.game.kit.loom.feed(wire)))] {
        p.line_segment([part, edge], Stroke::new(wide * u, ink));
        p.circle_stroke(part, 9.0 * u, Stroke::new(wide * u, ink));
    }
}

fn signals(p: &egui::Painter, play: &Play, at: End, on: impl Fn(Vec2) -> Pos2, u: f32) -> Notes {
    let (game, hand, b) = (&play.game, &play.hand, play.board());
    let (rover, spec) = (&game.rover, &game.rover.spec);
    let text = |at: Pos2, align: Align2, size: f32, words: &str, ink: Color32| p.text(at, align, words, mono(size * u), ink);
    let chosen = match hand.strand.unwrap_or(at) {
        End::Input(input) => Some(input),
        _ => None,
    };
    // Everything that reads this one is picked out with it.
    let pointed = if let End::Sense(sense) = at { Some(sense) } else { None };

    for sense in Sense::ALL {
        let there = sense.fitted(spec);
        let plate = Rect::from_center_size(on(b.sensor(sense)), V2::new(SENSOR.x, SENSOR.y) * 2.0 * 900.0 * u);
        let ink = tint(sense.measure());
        let edge = if pointed == Some(sense) { (3.0, if there { GLOW } else { AMBER }) } else { (1.5, if there { ink } else { EDGE }) };
        p.rect(plate, 3.0, PLATE, Stroke::new(edge.0 * u, edge.1), egui::StrokeKind::Inside);
        text(plate.center() - V2::new(0.0, 9.0 * u), Align2::CENTER_CENTER, 13.0, sense.name(), if there { PAPER } else { OFF });
        let now = rover.sensed(sense).map_or("not fitted".to_owned(), |v| sense.measure().show(v));
        text(plate.center() + V2::new(0.0, 8.0 * u), Align2::CENTER_CENTER, 13.0, &now, if there { ink } else { OFF });
    }

    let trouble = |input: Input| game.sense_trouble(input);
    for input in Input::ALL {
        let (row, stud, live) = (on(b.reader(input)), on(b.reader_stud(input)), input.fitted(spec));
        let bad = live && trouble(input).is_some();
        if chosen == Some(input) {
            p.rect_filled(Rect::from_min_max(row - V2::new(8.0, 22.0) * u, stud + V2::new(14.0, 22.0) * u), 3.0, PLATE);
        }
        let ink = if !live { OFF } else if chosen == Some(input) { GLOW } else { PAPER };
        text(row - V2::new(0.0, 9.0 * u), Align2::LEFT_CENTER, 14.0, input.name(), ink);
        let reads = if live { rover.reading(input).unwrap_or("--".into()) } else if input == Input::Thermostat { "no blower".into() } else { "fit survey OSD".into() };
        text(row + V2::new(0.0, 9.0 * u), Align2::LEFT_CENTER, 13.0, &reads, if !live { OFF } else if bad { AMBER } else { DIM });
        let fed = live && rover.reads(input).is_some();
        p.circle(stud, 5.0 * u, if fed { GLOW } else { PLATE }, Stroke::new(1.5 * u, if live { DIM } else { OFF }));
    }

    let mut order = Input::ALL;
    order.sort_by_key(|i| Some(*i) == chosen || (pointed.is_some() && spec.source(*i) == pointed));
    for input in order.into_iter().filter(|i| i.fitted(spec)) {
        let start = on(b.reader_stud(input));
        let held = hand.strand == Some(End::Input(input));
        let source = spec.source(input);
        let points = match source {
            _ if held => hang(start, on(hand.cursor), u),
            // Side by side, so two on one sensor can be told apart.
            Some(sense) => hang(start, on(b.sensor(sense) + Vec2::new(-SENSOR.x, (input as usize as f32 - 4.0) * 0.005)), u),
            None => hang(start, start + V2::new(22.0, 18.0) * u, u),
        };
        let ink = if held { GLOW } else { source.map_or(OFF, |s| if s.fitted(spec) { tint(s.measure()) } else { OFF }) };
        let picked = held || chosen == Some(input) || (pointed.is_some() && source == pointed);
        let plain = chosen.is_none() && pointed.is_none();
        cable(p, points, if picked || plain { ink } else { ink.gamma_multiply(0.55) }, if picked { 3.0 } else { 2.0 }, u);
    }

    let mut notes = Notes::new();
    if let Some(input) = chosen {
        notes.push((input.does().into(), PAPER));
    }
    if let Some(sense) = pointed.or(chosen.and_then(|i| spec.source(i))) {
        notes.push((sense.does().into(), if pointed.is_some() { PAPER } else { DIM }));
    }
    let mut faults = Input::ALL;
    faults.sort_by_key(|i| Some(*i) != chosen);
    notes.extend(faults.into_iter().filter_map(trouble).map(|t| (t, AMBER)));
    notes
}

fn power(p: &egui::Painter, play: &Play, at: End, card: Rect, on: impl Fn(Vec2) -> Pos2, u: f32) -> Notes {
    let (game, hand, b) = (&play.game, &play.hand, play.board());
    let (rover, loom) = (&game.rover, &game.kit.loom);
    let tall = 900.0 * u;
    let text = |at: Pos2, align: Align2, size: f32, words: &str, ink: Color32| p.text(at, align, words, mono(size * u), ink);
    let tip = play.loom_tip();
    let motor = hand.strand.is_none() && matches!(at, End::Motor(_));
    let chosen = match hand.strand.unwrap_or(at) {
        End::Wire(wire) => Some(wire),
        _ => None,
    };

    let left = card.left() + 18.0 * u;

    for feed in Feed::ALL {
        let at = on(b.supply(feed));
        let plate = Rect::from_center_size(at, V2::new(SUPPLY.x, SUPPLY.y) * 2.0 * tall);
        let there = feed != Feed::Pack || rover.spec.pack;
        let pointed = tip == Some(End::Feed(feed));
        let fits = chosen.filter(|_| hand.strand.is_some()).map(|wire| there && Loom::clash(wire, feed).is_none());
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
            if chosen == Some(wire) {
                let bar = Rect::from_min_max(row - V2::new(8.0, 20.0) * u, stud + V2::new(14.0, 20.0) * u);
                p.rect_filled(bar, 3.0, PLATE);
            }
            let ink = if !live { OFF } else if bad(wire) { AMBER } else if chosen == Some(wire) { GLOW } else { DIM };
            let name = if live { wire.name().to_owned() } else { format!("{} (none)", wire.name()) };
            text(row, Align2::LEFT_CENTER, 14.0, &name, ink);
        } else if chosen == Some(wire) {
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
    wires.sort_by_key(|w| Some(*w) == chosen);
    for wire in wires.into_iter().filter(|w| game.wire_live(*w)) {
        let start = on(b.stud(wire));
        let held = hand.strand == Some(End::Wire(wire));
        let (end, ink) = match loom.feed(wire) {
            _ if held => (on(hand.cursor), GLOW),
            Some(feed) => (on(b.socket(wire, feed)), colour(Some(feed))),
            // Off everything, it hangs down with its end bare.
            None => {
                let out = if wire.supplies() { 26.0 } else { 22.0 };
                (start + V2::new(out, 20.0) * u, OFF)
            }
        };
        let ink = if chosen == Some(wire) || hand.strand.is_none() { ink } else { ink.gamma_multiply(0.6) };
        // From one supply to another it goes round the outside.
        let round = wire.supplies() && !held && loom.feed(wire).is_some();
        let points = if round {
            let out = V2::new(if wire == Wire::Pack { 62.0 } else { 40.0 } * u, 0.0);
            [start, start + out, end + out, end]
        } else {
            hang(start, end, u)
        };
        cable(p, points, ink, 3.5, u);
    }

    let active = rover.spec.drive_controller();
    let ink = if active.is_none() { AMBER } else if motor { GLOW } else { PAPER };
    let y = on(b.motor(loom.motor)).y;
    text(Pos2::new(left, y), Align2::LEFT_CENTER, 14.0, "MOTOR COMMAND", ink);
    for lead in MotorLead::ALL {
        let at = on(b.motor(lead));
        let button = Rect::from_center_size(at, V2::new(ROUTE.x, ROUTE.y) * 2.0 * tall);
        let selected = lead == loom.motor;
        let focused = tip == Some(End::Motor(lead)) || (motor && tip.is_none() && selected);
        let border = if focused { GLOW } else { EDGE };
        p.rect(button, 3.0, if selected { ink } else { PLATE }, Stroke::new(if focused { 3.0 } else { 1.0 } * u, border), egui::StrokeKind::Inside);
        text(at, Align2::CENTER_CENTER, 14.0, &lead.key().to_uppercase(), if selected { CASE } else { PAPER });
    }
    use tango_core::gearing::Controller;
    let path = match active {
        None if !rover.spec.motor_on => "MOTOR MISSING     NO DRIVE",
        None if loom.motor == MotorLead::Off => "COMPUTER  ->  NOTHING     NO DRIVE",
        None => "COMPUTER  ->  ESC MISSING     NO DRIVE",
        Some(Controller::Own) => "COMPUTER  ->  MOTOR",
        Some(Controller::Race) => "COMPUTER  ->  RACE ESC  ->  MOTOR",
        Some(Controller::Field) => "COMPUTER  ->  FIELD ESC  ->  MOTOR",
    };
    text(Pos2::new(left, y + 35.0 * u), Align2::LEFT_CENTER, 14.0, path, ink);

    // What is pointed at, or what is wrong with it.
    let mut notes = Notes::new();
    if motor {
        notes.push(("Auto uses a fitted speed controller (ESC). Direct bypasses it. ESC needs one fitted.".into(), PAPER));
        if let Some(controller) = active {
            let m = controller.manner();
            notes.push((format!("Full throttle in {:.2} s    Boost x{:.2}    Revs x{:.2}", 1.0 / m.follows, m.boost, m.revs), GLOW));
        }
    } else if let Some(End::Feed(feed)) = tip {
        notes.push((feed.does().into(), PAPER));
    } else if let Some(wire) = chosen {
        notes.push((wire.does().into(), PAPER));
        if let Some(feed) = loom.feed(wire).filter(|_| game.wire_live(wire)) {
            notes.push((feed.does().into(), DIM));
        }
    }
    // Keep the selected fault visible even with several loose wires.
    let mut faults = Wire::ALL;
    faults.sort_by_key(|w| Some(*w) != chosen);
    notes.extend(faults.into_iter().filter_map(|w| game.wire_trouble(w)).map(|t| (t, AMBER)));
    notes
}
