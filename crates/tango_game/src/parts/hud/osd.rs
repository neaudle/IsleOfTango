// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The readout that goes along with the rover, just under it in the picture:
//! how fast, how much charge is left, and how far to the flag if there is one.
//! Heat only joins in while it matters. Parked with nothing to say it
//! fades away, and only what needs doing now (`instrument.rs`) stays.

use super::instrument::instrument;
use super::*;
use tango_core::rover::Drive;

/// How warm the drive is before it is worth a bar of its own, short of too hot.
const WARM: f32 = 30.0;
const LOW: f32 = 0.2;

/// A bigger window gets bigger lettering.
pub(super) fn scale(ctx: &egui::Context) -> f32 {
    let view = ctx.content_rect();
    (view.height() / 900.0).min(view.width() / 1440.0).clamp(0.8, 1.6)
}

/// Letters standing on `pos`, giving back how wide they are. A black edge
/// keeps them legible over snow and sky alike.
pub(super) fn letter(p: &egui::Painter, pos: Pos2, size: f32, s: f32, text: &str, ink: Color32) -> f32 {
    for (dx, dy) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2), (0.0, 1.6), (0.0, -1.6)] {
        p.text(pos + V2::new(dx, dy) * s, Align2::LEFT_BOTTOM, text, mono(size * s), Color32::BLACK);
    }
    p.text(pos, Align2::LEFT_BOTTOM, text, mono(size * s), ink).width()
}

/// Where the readout stands for a rover whose underside is at `rover` on the
/// screen, or low in the middle if it is not in the picture. It keeps to the
/// middle of the view and never runs off the bottom.
fn stand(view: Rect, s: f32, rover: Option<Pos2>) -> Pos2 {
    let low = view.bottom() - 118.0 * s;
    let at = rover.unwrap_or(Pos2::new(view.center().x, low));
    let aside = view.width() * 0.22;
    Pos2::new(at.x.clamp(view.center().x - aside, view.center().x + aside), at.y.clamp((view.top() + view.height() * 0.5).min(low), low))
}

pub(super) fn osd(ctx: &egui::Context, play: &Play, under: Option<Pos2>) {
    let rover = &play.game.rover;
    let s = scale(ctx);
    let id = egui::Id::new("osd");
    let goal = stand(ctx.content_rect(), s, under);
    // It comes along smoothly, whatever the springs are doing.
    let ease = |name: &str, to: f32| ctx.animate_value_with_time(id.with(name), to, 0.12);
    let at = Pos2::new(ease("x", goal.x), ease("y", goal.y));

    // A rover at rest still trembles on its springs.
    let kmh = Some(rover.counted_kmh()).filter(|kmh| kmh.abs() >= 0.5).unwrap_or(0.0);
    let heat = (rover.drive.temperature() - (Drive::TRIP - WARM)) / WARM;
    let hot = rover.drive.boosting() || rover.drive.limited() || heat > 0.0;
    let busy = kmh.abs() >= 1.0 || play.game.charging || hot;
    let shown = ctx.animate_bool_with_time(id.with("shown"), busy, if busy { 0.15 } else { 0.8 });

    let layer = egui::LayerId::new(egui::Order::Background, id);
    let mut p = ctx.layer_painter(layer);
    p.set_opacity(shown);
    let mut foot = at.y;
    if shown > 0.0 {
        let on = |x: f32, y: f32| at + V2::new(x, y) * s;
        let number = format!("{:.0}", kmh.round());
        let wide = p.layout_no_wrap(number.clone(), mono(28.0 * s), GLOW).size().x;
        letter(&p, on(6.0, 34.0) - V2::new(wide, 0.0), 28.0, s, &number, GLOW);
        letter(&p, on(11.0, 31.0), 13.0, s, "km/h", GLOW);
        let bar = |y: f32, tall: f32, share: f32, ink: Color32| {
            let whole = Rect::from_min_size(on(-46.0, y), V2::new(92.0, tall) * s);
            p.rect_filled(whole.expand(1.5 * s), 1.0, Color32::from_black_alpha(190));
            p.rect_filled(whole.with_max_x(whole.left() + whole.width() * share.clamp(0.0, 1.0)), 0.0, ink);
        };
        let low = rover.charge() < LOW || play.supply.sagging();
        bar(39.0, 4.0, rover.charge(), if low { AMBER } else { GLOW });
        if hot {
            bar(47.0, 2.5, heat.max(0.04), if heat > 0.65 { RED } else { AMBER });
        }
        foot = on(0.0, 52.0).y;
        if let Some(way) = &play.way {
            let words = way.distance();
            let wide = p.layout_no_wrap(words.clone(), mono(13.0 * s), GLOW).size().x;
            let left = Pos2::new(at.x - (wide - 14.0 * s) * 0.5, foot + 16.0 * s);
            letter(&p, left, 13.0, s, &words, GLOW);
            pennant(&p, left - V2::new(12.0, 2.0) * s, s);
            foot += 18.0 * s;
        }
    }

    // What needs doing now is there whether or not the rest is.
    let p = ctx.layer_painter(layer);
    for (text, ink) in instrument(play) {
        for line in text.lines() {
            foot += 20.0 * s;
            let wide = p.layout_no_wrap(line.to_owned(), mono(15.0 * s), ink).size().x;
            letter(&p, Pos2::new(at.x - wide * 0.5, foot), 15.0, s, line, ink);
        }
    }
    if play.recover_hold > 0.0 && play.recover_hold < 1.0 {
        let bar = Rect::from_min_size(Pos2::new(at.x - 100.0 * s, foot + 6.0 * s), V2::new(200.0, 5.0) * s);
        p.rect_filled(bar.expand(1.5 * s), 1.0, Color32::from_black_alpha(190));
        p.rect_filled(bar.with_max_x(bar.left() + bar.width() * play.recover_hold), 0.0, AMBER);
    }
}

/// A flag on its stick, standing on `foot`.
fn pennant(p: &egui::Painter, foot: Pos2, s: f32) {
    let on = |x: f32, y: f32| foot + V2::new(x, y) * s;
    p.line_segment([on(0.0, 0.0), on(0.0, -12.0)], Stroke::new(3.5 * s, Color32::BLACK));
    p.add(egui::Shape::convex_polygon(vec![on(0.0, -12.0), on(8.0, -9.0), on(0.0, -5.5)], RED, Stroke::new(1.0 * s, Color32::BLACK)));
    p.line_segment([on(0.0, 0.0), on(0.0, -12.0)], Stroke::new(1.5 * s, GLOW));
}

#[test]
fn it_stays_under_the_rover_and_on_the_screen() {
    let view = Rect::from_min_size(Pos2::ZERO, V2::new(1440.0, 900.0));
    let under = Pos2::new(700.0, 640.0);
    assert_eq!(stand(view, 1.0, Some(under)), under);
    for wild in [None, Some(Pos2::new(-900.0, 4000.0)), Some(Pos2::new(5000.0, -300.0))] {
        let at = stand(view, 1.0, wild);
        assert!((400.0..1040.0).contains(&at.x) && (450.0..=782.0).contains(&at.y), "{wild:?} is at {at}");
    }
}
