// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What Chompy would go for, or where it would put what it has.

use super::*;
use tango_core::chompy::{Balk, Task};

/// `look` finds a point of the world on the screen.
pub(super) fn marks(ctx: &egui::Context, play: &Play, look: impl Fn(Vec3) -> Option<Pos2>) {
    let (game, pad) = (&play.game, &play.pad);
    let device = usize::from(pad.active);
    // The rover's panel has the A button while it is open.
    let taught = |once: [bool; 2]| once[device] || (pad.active && play.osd.open);
    let s = super::osd::scale(ctx);
    let p = ctx.layer_painter(egui::LayerId::background());
    let lines = |points: Vec<Pos2>, ink: Color32, closed: bool| {
        for stroke in [Stroke::new(3.5_f32, CASE), Stroke::new(1.5_f32, ink)] {
            p.add(if closed { egui::Shape::closed_line(points.clone(), stroke) } else { egui::Shape::line(points.clone(), stroke) });
        }
    };
    if game.washer.out {
        // A ring where the water would land, no wider than it would wash, and
        // the tank as an arc round it.
        let w = &game.washer;
        let (from, _) = game.nozzle();
        let Some(aim) = w.aim else { return };
        let far = aim.distance(from);
        // Looking just over the top of a wall, the far hill is out of reach and
        // the wall the water is landing on is not.
        let landing = w.jet > 0.0 && w.hit.is_some_and(|h| matches!(h.on, tango_core::grime::On::Wall(..)));
        let reaches = landing || far < tango_core::game::washer::RANGE;
        let Some(at) = look(aim) else { return };
        let edge = look(aim + Vec3::Y * tango_core::game::washer::spread(far)).map_or(12.0, |e| e.distance(at)).clamp(9.0 * s, 60.0 * s);
        let share = (w.water / tango_core::game::washer::TANK).clamp(0.0, 1.0);
        let ink = if !reaches || share < 0.1 { AMBER } else { GLOW };
        let ring = edge + 5.0 * s;
        let arc = |share: f32| (0..=40).map(|k| at + V2::angled(-std::f32::consts::FRAC_PI_2 + k as f32 / 40.0 * share * std::f32::consts::TAU) * ring).collect::<Vec<_>>();
        p.circle_stroke(at, ring, Stroke::new(3.0_f32, CASE));
        if share > 0.0 {
            p.add(egui::Shape::line(arc(share), Stroke::new(1.8_f32, ink)));
        }
        p.circle_filled(at, 2.5 * s, CASE);
        p.circle_filled(at, 1.5 * s, ink);
        let word = if share <= 0.0 {
            "TANK EMPTY   stop in water or at a charging post".to_owned()
        } else if game.rover.fed(tango_core::loom::Wire::Washer) <= 0.0 {
            "NO POWER TO THE PUMP".to_owned()
        } else if !reaches {
            "TOO FAR".to_owned()
        } else if !taught(game.hints.sprayed) {
            pad.say("hold [CLICK] to spray", "hold [{A}] to spray")
        } else {
            return;
        };
        super::osd::letter(&p, at + V2::new(ring + 8.0 * s, -4.0 * s), 14.0, s, &word, ink);
        return;
    }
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
        let mut name = match game.addressed(i) {
            Some(e) => format!("{} for {}", it.kind.name(), game.people[e.who].name.to_uppercase()),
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
    // With the hammer: a cross where it would come down, and how far on the job is.
    if let Some(mark) = play.chomp.mark.filter(|_| matches!(game.arm.chompy.task, Task::Carry | Task::Strike(..)))
        && let Some(at) = look(mark.at)
    {
        use tango_core::game::hammer::Work;
        let ink = if mark.reach && mark.wants.is_none() { GLOW } else { AMBER };
        let job = mark.on != Work::Knock;
        let arm = if job { 8.0 } else { 4.0 } * s;
        for way in [V2::new(1.0, 1.0), V2::new(1.0, -1.0)] {
            lines(vec![at - way * arm, at + way * arm], ink, false);
        }
        let say = || pad.say("hold [CLICK] to hammer", "hold [{A}] to hammer");
        let how = match mark.on {
            Work::Wall(h) if game.holes[h].progress > 0.0 => format!("{:.0}% boarded over", game.holes[h].progress * 100.0),
            Work::Wall(_) => "hole in the boards".into(),
            Work::Wheel(i) => format!("wheel {:.0}\u{b0} out of true", game.rover.wheels[i].bent.abs().to_degrees().max(1.0)),
            Work::Thing(i) => game.items[i].kind.name().to_lowercase(),
            Work::Knock => String::new(),
        };
        let word = match mark.wants {
            _ if !mark.reach => if job { format!("{how}   out of reach, move the rover") } else { String::new() },
            Some(wants) => wants.to_lowercase(),
            None if !taught(game.hints.hammered) => format!("{}   {how}", say()),
            None => how,
        };
        if !word.trim().is_empty() {
            super::osd::letter(&p, at + V2::new(16.0 * s, -4.0 * s), 14.0, s, &word, ink);
        }
        if job || matches!(game.arm.chompy.task, Task::Strike(..)) {
            return;
        }
    }
    if let Some(spot) = &play.chomp.spot {
        let ink = if spot.caution { AMBER } else { GLOW };
        if let Some(points) = spot.corners.and_then(|c| c.into_iter().map(&look).collect::<Option<Vec<_>>>()) {
            lines(points, ink, true);
        } else if let Some(at) = look(spot.point) {
            p.circle_stroke(at, 9.0 * s, Stroke::new(3.5_f32, CASE));
            p.circle_stroke(at, 9.0 * s, Stroke::new(1.5_f32, ink));
        }
    }
    if game.arm.chompy.task == Task::Carry && !taught(game.hints.laid) && !game.hammering() && let Some(at) = look(game.arm.grip(&game.rover)) {
        let text = pad.say("[CLICK] set down   hold to swing it, let go to throw", "[{A}] set down   hold to swing it, let go to throw");
        super::osd::letter(&p, at + V2::new(40.0, -40.0) * s, 14.0, s, &text, GLOW);
    }
}
