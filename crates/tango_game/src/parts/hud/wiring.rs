// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wiring diagram: what is on the rover down one side, the holes of the
//! driver's panel down the other, and a coloured wire for each connection.
//! The gauges in it are the real ones, working. `workbench/wiring.rs` has
//! where everything is and what a click does.

use super::*;
use crate::switchbox::PANEL_KEYS;
use crate::workbench::{CARD, COIL, Knob, PLATE, Tip, project};
use egui::epaint::CubicBezierShape;
use tango_core::panel::{HOLES, Lead};

const PLATE_FILL: Color32 = Color32::from_rgb(38, 40, 38);

/// The colour of a lead's wire, as they come on the reel.
fn colour(lead: Lead) -> Color32 {
    let [r, g, b] = match lead {
        Lead::Lamps => [232, 200, 74],
        Lead::Blower => [96, 160, 214],
        Lead::Lock => [198, 170, 126],
        Lead::Soft => [168, 122, 84],
        Lead::Boost => [214, 84, 62],
        Lead::Crawl => [112, 176, 98],
        Lead::Generator => [120, 140, 226],
        Lead::Fuel => [204, 132, 40],
        Lead::Volts => [226, 118, 130],
        Lead::Watts => [226, 146, 62],
        Lead::Heat => [178, 124, 196],
        Lead::Air => [210, 210, 200],
        Lead::Line => [110, 190, 180],
        Lead::Speed => [146, 196, 232],
        Lead::Slip => [228, 176, 150],
        Lead::Tilt => [156, 186, 122],
        Lead::Light => [240, 226, 160],
    };
    Color32::from_rgb(r, g, b)
}

/// The way a wire hangs from one end to the other: with slack enough to
/// sag, but not to curl up when the ends are close.
pub(super) fn hang(start: Pos2, end: Pos2, u: f32) -> [Pos2; 4] {
    let reach = V2::new((end.x - start.x).abs() * 0.5, 0.0);
    let sag = V2::new(0.0, (start.distance(end) * 0.2).min(26.0 * u));
    [start, start + reach + sag, end - reach + sag, end]
}

pub(super) fn cable(p: &egui::Painter, points: [Pos2; 4], ink: Color32, u: f32) {
    strand(p, points, ink, u);
    p.circle(points[3], 4.5 * u, ink, Stroke::new(1.5 * u, Color32::BLACK));
}

fn strand(p: &egui::Painter, points: [Pos2; 4], ink: Color32, u: f32) {
    for (wide, ink) in [(7.0, Color32::BLACK), (3.5, ink)] {
        p.add(CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, Stroke::new(wide * u, ink)));
    }
}

/// A wire laid square along the card with its corners eased, from one of these
/// points to the next.
fn laid(p: &egui::Painter, corners: &[Pos2], ink: Color32, u: f32) {
    let mut points = vec![corners[0]];
    for c in corners.windows(3) {
        let (from, at, to) = (c[0], c[1], c[2]);
        let ease = |end: Pos2| at + (end - at).normalized() * (at.distance(end) * 0.5).min(12.0 * u);
        let (a, b) = (ease(from), ease(to));
        points.extend((0..=6).map(|k| k as f32 / 6.0).map(|t| a.lerp(at, t).lerp(at.lerp(b, t), t)));
    }
    let end = corners[corners.len() - 1];
    points.push(end);
    for (wide, ink) in [(7.0, Color32::BLACK), (3.5, ink)] {
        p.add(egui::Shape::line(points.clone(), Stroke::new(wide * u, ink)));
    }
    p.circle(end, 4.5 * u, ink, Stroke::new(1.5 * u, Color32::BLACK));
}

/// What a relay does as it stands, and how it stands now.
fn about_relay(game: &tango_core::game::Game, r: usize) -> (String, Color32) {
    let relay = &game.panel.relays[r];
    if let Some(why) = game.relay_trouble(r) {
        return (why, AMBER);
    }
    let Some((lead, mark)) = relay.sense.zip(relay.mark()) else {
        return ("A relay goes by a reading and works something. Bring it a wire from each side of the list.".into(), PAPER);
    };
    let now = game.reading(lead).map_or(String::new(), |now| format!(" It is {} now.", lead.figure(now.value)));
    let way = if relay.below { "under" } else { "over" };
    let works: Vec<_> = relay.works.iter().filter(|l| game.lead_live(**l)).map(|l| l.name()).collect();
    (format!("{} {way} {} puts on {}. Back past it, off again.{now}", lead.name(), lead.figure(mark), works.join(" and ")), PAPER)
}

pub(super) fn wiring(ctx: &egui::Context, play: &Play) {
    let (game, hand, d) = (&play.game, &play.hand, play.diagram());
    let screen = ctx.content_rect();
    let u = screen.height() / 900.0;
    let on = |v: Vec2| screen.center() + V2::new(v.x, v.y) * screen.height();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("wiring")));
    let text = |at: Pos2, align: Align2, size: f32, words: &str, ink: Color32| p.text(at, align, words, mono(size * u), ink);
    let holes = game.panel.holes.len();
    let tip = play.wiring_tip();
    let knob = if hand.pointing { match tip { Some(Tip::Relay(r, k)) => Some((r, k)), _ => None } } else { play.knob() }.filter(|_| hand.wire.is_none());
    let chosen = hand.wire.unwrap_or(match tip {
        Some(Tip::Lead(lead)) => lead,
        Some(Tip::Hole(h)) => game.panel.holes[h].last().copied().unwrap_or(hand.lead),
        _ => hand.lead,
    });
    // With a relay in question, no lead is.
    let is_chosen = |lead: Lead| lead == chosen && knob.is_none();

    // From the lead in question to where it starts on the rover.
    let card = Rect::from_min_size(on(d.corner), V2::new(CARD.x, CARD.y) * screen.height());
    if is_chosen(chosen) && game.lead_live(chosen)
        && let Some((q, _)) = project(play.view, play.lead_place(chosen))
    {
        let (part, edge) = (on(q), Pos2::new(card.left(), on(d.row(chosen)).y));
        for (wide, ink) in [(5.0, CASE), (2.0, colour(chosen))] {
            p.line_segment([part, edge], Stroke::new(wide * u, ink));
            p.circle_stroke(part, 9.0 * u, Stroke::new(wide * u, ink));
        }
    }

    p.rect(card, 5.0, CASE, Stroke::new(2.0_f32, Color32::from_rgb(56, 56, 54)), egui::StrokeKind::Inside);
    let left = card.left() + 18.0 * u;
    text(Pos2::new(left, card.top() + 16.0 * u), Align2::LEFT_TOP, 16.0, "PANEL WIRING", GLOW);
    let view = play.pad.say("<V> overview   Alt + mouse orbit", "{Y} overview   right stick orbit");
    text(Pos2::new(left, card.top() + 40.0 * u), Align2::LEFT_TOP, 12.0, &view, PAPER);
    let heading = |lead: Lead, words: &str| text(on(d.row(lead)) - V2::new(0.0, 25.0 * u), Align2::LEFT_CENTER, 11.0, words, DIM);
    heading(Lead::Lamps, "CAN BE SWITCHED");
    heading(Lead::Volts, "CAN BE MEASURED");

    for hole in 0..holes {
        let at = on(d.hole(hole));
        let plate = Rect::from_center_size(at, V2::new(PLATE.x, PLATE.y) * 2.0 * screen.height());
        let fits = hand.wire.map(|lead| game.panel.clash(lead, hole).is_none());
        let pointed = tip == Some(Tip::Hole(hole));
        let edge = match fits {
            Some(true) if pointed => GLOW,
            Some(true) => colour(chosen).gamma_multiply(0.8),
            Some(false) if pointed => AMBER,
            None if pointed => GLOW,
            _ => Color32::from_rgb(70, 72, 68),
        };
        p.rect(plate, 4.0, PLATE_FILL, Stroke::new(if pointed { 2.5_f32 } else { 1.5 }, edge), egui::StrokeKind::Inside);
        if game.panel.meter(hole).is_none() && game.switch_on(hole).is_none() {
            p.circle(at, 9.0 * u, CASE, Stroke::new(1.5 * u, DIM));
        }
        super::panel::gauge(&p, play, hole, at - V2::new(0.0, 9.0 * u), u * 1.1, false);
        let key = PANEL_KEYS.get(hole).map_or("", |k| play.pad.map.cap(*k));
        if game.switch_on(hole).is_some() && !play.pad.active {
            text(plate.right_center() + V2::new(9.0 * u, 0.0), Align2::LEFT_CENTER, 13.0, key, PAPER);
        }
    }

    for (r, relay) in game.panel.relays.iter().enumerate() {
        let at = on(d.relay(r));
        let plate = Rect::from_center_size(at, V2::new(COIL.x, COIL.y) * 2.0 * screen.height());
        let fits = hand.wire.map(|lead| !lead.switched() || game.panel.relay_clash(lead, r).is_none());
        let pointed = matches!(tip, Some(Tip::Relay(k, _)) if k == r);
        let edge = match fits {
            Some(false) if pointed => AMBER,
            Some(true) | None if pointed => GLOW,
            Some(true) => colour(chosen).gamma_multiply(0.8),
            _ => Color32::from_rgb(70, 72, 68),
        };
        p.rect(plate, 4.0, PLATE_FILL, Stroke::new(if pointed { 2.5_f32 } else { 1.5 }, edge), egui::StrokeKind::Inside);
        let row = |dy: f32| at + V2::new(0.0, dy * u);
        super::panel::contact(&p, row(-35.0) + V2::new(34.0, 2.0) * u, u * 0.7, relay.shut);
        text(row(-34.0) - V2::new(54.0 * u, 0.0), Align2::LEFT_CENTER, 11.0, &format!("RELAY {}", r + 1), DIM);
        // The line of it that is in question, turned dark on light.
        let line = |y: f32, (from, to): (f32, f32), this: Knob, words: &str, ink: Color32| {
            let bar = Rect::from_min_max(row(y - 10.0) + V2::new(from * u, 0.0), row(y + 10.0) + V2::new(to * u, 0.0));
            let on_it = knob == Some((r, this));
            if on_it {
                p.rect_filled(bar, 2.0, GLOW);
            }
            text(bar.center(), Align2::CENTER_CENTER, if this == Knob::Dial { 11.0 } else { 12.0 }, words, if on_it { CASE } else { ink });
        };
        let sense = relay.sense.map_or("no reading", |l| l.name());
        line(-12.0, (-56.0, 56.0), Knob::Sense, sense, if relay.sense.is_some() { GLOW } else { AMBER });
        line(11.0, (-56.0, -12.0), Knob::Way, if relay.below { "UNDER" } else { "OVER" }, PAPER);
        let mark = relay.sense.zip(relay.mark()).map_or(format!("{}%", relay.dial * 5), |(l, m)| l.figure(m));
        line(11.0, (-11.0, 59.0), Knob::Dial, &format!("<{mark}>"), PAPER);
        let works: Vec<_> = relay.works.iter().map(|l| l.short()).collect();
        let works = match &works[..] {
            [] => "works nothing".into(),
            [first, _, ..] if works.len() > 2 => format!("{first}+{}", works.len() - 1),
            _ => works.join("+"),
        };
        line(36.0, (-56.0, 56.0), Knob::Works, &works, if relay.works.is_empty() { DIM } else { GLOW });
    }

    for lead in Lead::ALL {
        let row = on(d.row(lead));
        let live = game.lead_live(lead);
        let ink = if is_chosen(lead) { GLOW } else if live { DIM } else { Color32::from_rgb(92, 94, 88) };
        if is_chosen(lead) {
            let bar = Rect::from_min_max(row - V2::new(8.0, 15.0) * u, on(d.terminal(lead)) + V2::new(14.0, 15.0) * u);
            p.rect_filled(bar, 3.0, PLATE_FILL);
        }
        let name = if live { lead.name().to_owned() } else { format!("{} (none)", lead.name()) };
        text(row, Align2::LEFT_CENTER, 13.0, &name, ink);
        let end = on(d.terminal(lead));
        p.circle(end, 5.5 * u, if live { colour(lead) } else { PLATE_FILL }, Stroke::new(1.5 * u, DIM));
    }
    // Hanging in from above.
    let drop = |start: Pos2, end: Pos2| {
        let mut points = hang(start, end, u);
        let reach = V2::new(((end.x - start.x).abs() * 0.5).max(70.0 * u), points[1].y - start.y);
        (points[1], points[2]) = (start + reach, end - V2::new(0.0, ((end.y - start.y) * 0.5).max(46.0 * u)));
        points
    };
    let draw = |start: Pos2, end: Pos2, over: bool, ink: Color32| cable(&p, if over { drop(start, end) } else { hang(start, end, u) }, ink, u);
    // The wires to a relay and to what is under it go round the plates and not
    // over them: down between those and the leads, and along the gap.
    let clear = on(d.relay(0) - COIL).x;
    let round = |start: Pos2, end: Pos2, aside: f32, above: f32, ink: Color32| {
        let (x, y) = (clear - aside * u, end.y - above * u);
        laid(&p, &[start, Pos2::new(x, start.y), Pos2::new(x, y), Pos2::new(end.x, y), end], ink, u);
    };
    // What each relay goes by is a wire of its own, whatever else that is on.
    for (r, relay) in game.panel.relays.iter().enumerate() {
        if let Some(lead) = relay.sense.filter(|_| hand.pulled != Some(r)) {
            let ink = if hand.wire.is_none() { colour(lead) } else { colour(lead).gamma_multiply(0.6) };
            let (start, end) = (on(d.terminal(lead)), on(d.coil_end(r, None)));
            if start.y > end.y - 60.0 * u {
                let lane = r as f32 * 7.0 + 7.0;
                round(start, end, lane, lane + 1.0, ink);
            } else {
                draw(start, end, true, ink);
            }
        }
    }
    if let Some(lead) = hand.wire.filter(|_| hand.pulled.is_some()) {
        draw(on(d.terminal(lead)), on(hand.cursor), false, colour(lead));
    }
    // The wires last, over everything, with the one in question on top.
    let mut leads = Lead::ALL;
    leads.sort_by_key(|l| *l == chosen);
    for lead in leads {
        let start = on(d.terminal(lead));
        // The row of the meter box is wired from above, clear of the leads.
        let mut over = false;
        let ink = if lead == chosen || hand.wire.is_none() { colour(lead) } else { colour(lead).gamma_multiply(0.6) };
        let end = if hand.wire == Some(lead) && hand.pulled.is_none() {
            on(hand.cursor)
        } else if let Some(r) = game.panel.relay_of(lead) {
            over = true;
            let k = game.panel.relays[r].works.iter().position(|l| *l == lead).unwrap_or(0);
            let end = on(d.coil_end(r, Some(k)));
            // Past the plates of the panel, if it ends under them.
            let edge = on(d.hole(0) - PLATE).x;
            if end.x > edge {
                let lane = end.y - (4.0 + 3.0 * k as f32) * u;
                let x = edge - (10.0 + 6.0 * k as f32) * u;
                let turn = Pos2::new(x, lane - 60.0 * u);
                strand(&p, drop(start, turn), ink, u);
                laid(&p, &[turn, Pos2::new(x, lane), Pos2::new(end.x, lane), end], ink, u);
                continue;
            }
            end
        } else if let Some(hole) = game.panel.hole_of(lead) {
            over = hole >= HOLES;
            if over && !game.panel.relays.is_empty() {
                let k = (hole - HOLES) as f32;
                round(start, on(d.hole(hole) - Vec2::Y * PLATE.y), 33.0 - 6.0 * k, 5.0 + 5.0 * k, ink);
                continue;
            }
            // Side by side down the edge of the plate.
            let beside = &game.panel.holes[hole];
            let k = beside.iter().position(|l| *l == lead).unwrap_or(0) as f32 - (beside.len() as f32 - 1.0) * 0.5;
            if over { on(d.hole(hole) - Vec2::Y * PLATE.y) } else { on(d.hole(hole) - Vec2::X * PLATE.x) + V2::new(0.0, k * 12.0 * u) }
        } else {
            continue;
        };
        draw(start, end, over, ink);
    }

    let (words, ink) = match knob {
        Some((r, _)) => about_relay(game, r),
        None => (chosen.does().to_owned(), PAPER),
    };
    let does = p.layout(words, mono(13.0 * u), ink, card.width() - 36.0 * u);
    let foot = Pos2::new(left, card.top() + (if holes > HOLES { 748.0 } else { 660.0 }) * u);
    p.galley(foot, does, ink);
    let how = if hand.wire.is_some() {
        play.pad.say("click a hole or a relay to connect it, or nothing to take it off\nright click leaves it as it was", "{B} leaves it as it was")
    } else if matches!(knob, Some((_, Knob::Way | Knob::Dial))) {
        play.pad.say("click either side of the figure to turn the dial\n<W> <S> choose  <A> <D> turn   <U> done", "D-pad up / down choose   left / right turn it\n{B} done")
    } else {
        play.pad.say("click a lead, then where it goes   or <W> <S> choose  <A> <D> move\n<4> <5> <6> <7> try the switches   <U> done", "D-pad up / down choose   left / right move its wire\n{B} done")
    };
    text(Pos2::new(left, card.bottom() - 16.0 * u), Align2::LEFT_BOTTOM, 12.0, &how, if hand.wire.is_some() { GLOW } else { DIM });
    if hand.pointing {
        super::bench::pointer(&p, on(hand.cursor), hand.wire.is_some(), GLOW);
    }
}
