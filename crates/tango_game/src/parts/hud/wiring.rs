// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wiring diagram: what is on the rover down one side, the holes of the
//! driver's panel down the other, and a coloured wire for each connection.
//! The gauges in it are the real ones, working. `workbench/wiring.rs` has
//! where everything is and what a click does.

use super::*;
use crate::switchbox::PANEL_KEYS;
use crate::workbench::{CARD, PLATE, Tip, project};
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
        Lead::Volts => [226, 118, 130],
        Lead::Watts => [226, 146, 62],
        Lead::Heat => [178, 124, 196],
        Lead::Air => [210, 210, 200],
        Lead::Line => [110, 190, 180],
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
    for (wide, ink) in [(7.0, Color32::BLACK), (3.5, ink)] {
        p.add(CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, Stroke::new(wide * u, ink)));
    }
    p.circle(points[3], 4.5 * u, ink, Stroke::new(1.5 * u, Color32::BLACK));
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
    let chosen = hand.wire.unwrap_or(match tip {
        Some(Tip::Lead(lead)) => lead,
        Some(Tip::Hole(h)) => game.panel.holes[h].last().copied().unwrap_or(hand.lead),
        None => hand.lead,
    });

    // From the lead in question to where it starts on the rover.
    let card = Rect::from_min_size(on(d.corner), V2::new(CARD.x, CARD.y) * screen.height());
    if game.lead_live(chosen)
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

    for lead in Lead::ALL {
        let row = on(d.row(lead));
        let live = game.lead_live(lead);
        let ink = if lead == chosen { GLOW } else if live { DIM } else { Color32::from_rgb(92, 94, 88) };
        if lead == chosen {
            let bar = Rect::from_min_max(row - V2::new(8.0, 17.0) * u, on(d.terminal(lead)) + V2::new(14.0, 17.0) * u);
            p.rect_filled(bar, 3.0, PLATE_FILL);
        }
        let name = if live { lead.name().to_owned() } else { format!("{} (none)", lead.name()) };
        text(row, Align2::LEFT_CENTER, 13.0, &name, ink);
        let end = on(d.terminal(lead));
        p.circle(end, 5.5 * u, if live { colour(lead) } else { PLATE_FILL }, Stroke::new(1.5 * u, DIM));
    }
    // The wires last, over everything, with the one in question on top.
    let mut leads = Lead::ALL;
    leads.sort_by_key(|l| *l == chosen);
    for lead in leads {
        let start = on(d.terminal(lead));
        // The row of the meter box is wired from above, clear of the leads.
        let mut over = false;
        let end = if hand.wire == Some(lead) {
            on(hand.cursor)
        } else if let Some(hole) = game.panel.hole_of(lead) {
            over = hole >= HOLES;
            // Side by side down the edge of the plate.
            let beside = &game.panel.holes[hole];
            let k = beside.iter().position(|l| *l == lead).unwrap_or(0) as f32 - (beside.len() as f32 - 1.0) * 0.5;
            if over { on(d.hole(hole) - Vec2::Y * PLATE.y) } else { on(d.hole(hole) - Vec2::X * PLATE.x) + V2::new(0.0, k * 12.0 * u) }
        } else {
            continue;
        };
        let ink = if lead == chosen || hand.wire.is_none() { colour(lead) } else { colour(lead).gamma_multiply(0.6) };
        let mut points = hang(start, end, u);
        if over {
            let reach = V2::new(((end.x - start.x).abs() * 0.5).max(70.0 * u), points[1].y - start.y);
            (points[1], points[2]) = (start + reach, end - V2::new(0.0, (end.y - start.y) * 0.5));
        }
        cable(&p, points, ink, u);
    }

    let does = p.layout(chosen.does().to_owned(), mono(13.0 * u), PAPER, card.width() - 36.0 * u);
    let foot = Pos2::new(left, card.top() + (if holes > HOLES { 712.0 } else { 640.0 }) * u);
    p.galley(foot, does, PAPER);
    let how = if hand.wire.is_some() {
        play.pad.say("click a hole to connect it, or nothing to take it off\nright click leaves it as it was", "{B} leaves it as it was")
    } else {
        play.pad.say("click a lead, then a hole   or <W> <S> choose  <A> <D> move\n<4> <5> <6> <7> try the switches   <U> done", "D-pad up / down choose   left / right move its wire\n{B} done")
    };
    text(Pos2::new(left, card.bottom() - 16.0 * u), Align2::LEFT_BOTTOM, 12.0, &how, if hand.wire.is_some() { GLOW } else { DIM });
    if hand.pointing {
        super::bench::pointer(&p, on(hand.cursor), hand.wire.is_some(), GLOW);
    }
}
