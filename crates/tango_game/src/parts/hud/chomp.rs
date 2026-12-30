// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What Chompy would go for, or where it would put what it has.

use super::*;
use tango_core::chompy::{Balk, Task};

/// How near where a thing is wanted counts as there, m.
const BY: f32 = 3.0;

/// `look` finds a point of the world on the screen.
pub(super) fn marks(ctx: &egui::Context, play: &Play, look: impl Fn(Vec3) -> Option<Pos2>) {
    let (game, pad) = (&play.game, &play.pad);
    let device = usize::from(pad.active);
    let taught = |once: [bool; 2]| once[device];
    let s = super::osd::scale(ctx);
    let p = ctx.layer_painter(egui::LayerId::background());
    let lines = |points: Vec<Pos2>, ink: Color32, closed: bool| {
        for stroke in [Stroke::new(3.5_f32, CASE), Stroke::new(1.5_f32, ink)] {
            p.add(if closed { egui::Shape::closed_line(points.clone(), stroke) } else { egui::Shape::line(points.clone(), stroke) });
        }
    };
    if let Some((i, balk)) = play.chomp.item.filter(|_| game.arm.chompy.task == Task::Rest) {
        let it = &game.items[i];
        let Some(corners) = (0..8).map(|k| look(it.corner(k))).collect::<Option<Vec<_>>>() else { return };
        let bounds = Rect::from_points(&corners).expand(5.0 * s);
        // Out of its reach, only a dot: enough to know to drive closer.
        if balk == Some(Balk::Far) {
            p.circle_filled(bounds.center(), 4.0 * s, CASE);
            p.circle_filled(bounds.center(), 2.5 * s, AMBER);
            return;
        }
        let ink = if balk.is_some() { AMBER } else { GLOW };
        let tick = (bounds.size().min_elem() * 0.3).clamp(6.0, 16.0);
        for (corner, x, y) in [(bounds.left_top(), 1.0, 1.0), (bounds.right_top(), -1.0, 1.0), (bounds.right_bottom(), -1.0, -1.0), (bounds.left_bottom(), 1.0, -1.0)] {
            lines(vec![corner + V2::new(x * tick, 0.0), corner, corner + V2::new(0.0, y * tick)], ink, false);
        }
        let mut name = match game.wanted_at(i).map(|w| w.0) {
            Some(who) => format!("{} for {}", it.kind.name(), game.people[who].name.to_uppercase()),
            None => it.kind.name().to_owned(),
        };
        match balk {
            Some(Balk::Wide) => name += "  too wide",
            Some(Balk::Heavy) => name += "  too heavy from here",
            Some(Balk::Blocked) => name += "  something in the way",
            _ if !taught(game.hints.chomped) => name = format!("{}  {name}", pad.say("[CLICK] fetch", "[{A}] fetch")),
            _ => {}
        }
        super::osd::letter(&p, bounds.left_top() - V2::new(0.0, 5.0 * s), 14.0, s, &name, ink);
    }
    if let Some(spot) = &play.chomp.spot {
        let ink = if spot.caution { AMBER } else { GLOW };
        if let Some(points) = spot.corners.and_then(|c| c.into_iter().map(&look).collect::<Option<Vec<_>>>()) {
            lines(points, ink, true);
        } else if let Some(at) = look(spot.point) {
            p.circle_stroke(at, 9.0 * s, Stroke::new(3.5_f32, CASE));
            p.circle_stroke(at, 9.0 * s, Stroke::new(1.5_f32, ink));
        }
        // Near where it is wanted, say whose it will be.
        let wanted = game.arm.held.and_then(|h| game.wanted_at(h.item));
        if let Some((who, _, there)) = wanted.filter(|w| Vec2::new(w.2.x - spot.point.x, w.2.z - spot.point.z).length() < BY)
            && let Some(at) = look(there)
        {
            let text = format!("for {}", game.people[who].name.to_uppercase());
            super::osd::letter(&p, at + V2::new(16.0, 26.0) * s, 14.0, s, &text, ink);
        }
    }
    if game.arm.chompy.task == Task::Carry && !taught(game.hints.laid) && let Some(at) = look(game.arm.grip(&game.rover)) {
        let text = pad.say("[CLICK] set down   hold to swing it, let go to throw", "[{A}] set down   hold to swing it, let go to throw");
        super::osd::letter(&p, at + V2::new(40.0, -40.0) * s, 14.0, s, &text, GLOW);
    }
}
