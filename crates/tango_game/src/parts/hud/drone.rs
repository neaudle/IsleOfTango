// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the drone sends back while it is being flown: how much it has left,
//! how high and how far off it is, and what its claw would do now. The ring
//! on the ground below it is part of the world (`drone_view.rs`).

use super::*;
use tango_core::drone::{Phase, THRUST};
use tango_core::kit::Fitting;

pub(super) fn drone(ctx: &egui::Context, play: &Play) {
    let game = &play.game;
    let d = &game.drone;
    signal::signal(ctx, d.signal, play.supply.time());
    let rect = ctx.content_rect();
    let paint = ctx.layer_painter(egui::LayerId::background());
    let line = |y: f32, size: f32, text: &str, ink: Color32| {
        let at = Pos2::new(rect.center().x, y);
        paint.text(at + V2::splat(1.5), Align2::CENTER_BOTTOM, text, mono(size), Color32::from_black_alpha(200));
        paint.text(at, Align2::CENTER_BOTTOM, text, mono(size), ink);
    };
    let floor = game.drone_mark().0.y;
    let low = d.charge < 0.2;
    line(rect.bottom() - 58.0, 15.0, &format!("DRONE {:.0}%   {:.1} m up   {:.0} m off", d.charge * 100.0, (d.pos.y - floor).max(0.0), d.pos.distance(game.rover.pos)), if low { AMBER } else { GLOW });
    let (word, ink) = doing(play);
    if !word.is_empty() {
        line(rect.bottom() - 82.0, 17.0, &word, ink);
    }
    let keys = play.pad.say("<W><A><S><D> fly   <SPACE> / CTRL up / down   <O> call it in   <V> back to the rover", "{RT} / {LT} up / down   {B} call it in   {Y} back to the rover");
    line(rect.bottom() - 36.0, 12.0, &keys, DIM);
}

fn doing(play: &Play) -> (String, Color32) {
    let game = &play.game;
    let d = &game.drone;
    if d.phase == Phase::Homing {
        let why = if d.charge < 0.2 { "LOW  coming home" } else { "TOO FAR OFF  coming home" };
        return (play.pad.say(&format!("{why}   <O> watch from the rover"), &format!("{why}   {{B}} watch from the rover")), AMBER);
    }
    if d.dazed > 0.0 {
        return ("KNOCKED".into(), AMBER);
    }
    let (key, button) = ("[CLICK]", "[{A}]");
    let act = |what: String| play.pad.say(&format!("{key} {what}"), &format!("{button} {what}"));
    if let Some(load) = d.load {
        let it = &game.items[load.item];
        if let Some(fitting) = game.drone_place(load.item).and(Fitting::of(it.kind)) {
            let price = game.owing(load.item).map(|p| format!("  {p} credit")).unwrap_or_default();
            return (act(format!("clip on the {}{price}", fitting.name())), AMBER);
        }
        if (it.mass + tango_core::drone::KG) * tango_core::rover::GRAVITY > THRUST - 1.0 {
            return (act(format!("let go   {} is too heavy, {:.0} kg", it.kind.name().to_lowercase(), it.mass)), AMBER);
        }
        return (act(format!("let go of {}", it.kind.name().to_lowercase())), GLOW);
    }
    match d.under(&game.items) {
        Some(i) => (act(format!("pick up {}", game.items[i].kind.name().to_lowercase())), AMBER),
        None => (String::new(), GLOW),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_the_claw_would_do() {
        let mut play = Play::fresh(42);
        play.game.fit(Fitting::Drone);
        play.game.launch_drone().unwrap();
        play.cam = crate::CamMode::Drone;
        let tin = play.game.tins[0].item;
        play.game.items[tin].carried = false;
        play.game.drone.pos = play.game.items[tin].pos + Vec3::Y * 0.45;
        assert!(doing(&play).0.contains("pick up"), "{:?}", doing(&play));
        play.drone_claw();
        assert!(doing(&play).0.contains("let go"));
        assert_eq!(play.game.drone_place(tin), None);
        play.drone_claw();
        // A lamp bar on the cord, held over the bumper it goes on.
        let lamps = tango_core::island::tagged(&play.game.items, "kit-lamps").unwrap();
        play.game.kit.fitted.retain(|t| t != "kit-lamps");
        let rover = &play.game.rover;
        let place = rover.pos + rover.rot * Fitting::Lamps.room(&rover.spec).0;
        play.game.items[lamps].carried = false;
        play.game.items[lamps].pos = place + Vec3::Y * 0.6;
        play.game.drone.pos = place + Vec3::Y * 0.8;
        play.drone_claw();
        assert!(doing(&play).0.contains("clip on the"), "{:?}", doing(&play));
        play.game.drone.recall();
        play.game.drone.charge = 0.1;
        assert!(doing(&play).0.starts_with("LOW"));
    }
}
