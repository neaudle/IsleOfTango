// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lines over the readings for what needs doing now. What the claw has, what
//! is aboard, the ferry and the weather are all there to be seen, or looked
//! at closely, so nothing is said about them here.

use super::*;

const AMBER_CHARGE: f32 = 0.2;

pub(super) fn instrument(ctx: &egui::Context, play: &Play) {
    let (game, pad) = (&play.game, &play.pad);
    let rover = &game.rover;
    let mut lines: Vec<(String, Color32)> = Vec::new();
    let calling = play.recover_hold > 0.0 && play.recover_hold < 1.0;
    let warning = if calling {
        Some("TOW  30 min  ·  rover only")
    } else if rover.flooded && rover.draining {
        Some("DRIVE DRAINING")
    } else if rover.flooded {
        Some(if play.mouse_arm || game.arm.bite.is_some() || (play.chomping() && game.arm.held.is_some()) {
            "DRIVE DROWNED  hold <BACKSPACE> for a tow"
        } else {
            "DRIVE DROWNED  [<Q>] crane by hand\nor hold <BACKSPACE> for a tow"
        })
    } else if rover.tipped() {
        Some("OVER  [<Q>] push up with the crane\nor hold <BACKSPACE> for a tow")
    } else if rover.battery_wh <= 0.0 {
        Some("BATTERY FLAT  limping")
    } else if game.charging {
        Some("CHARGING")
    } else if rover.drying() {
        Some("DRIVE DAMP  running rough")
    } else {
        None
    };
    if let Some(text) = warning {
        let other = text.replace("<Q>", "{Y}").replace("<BACKSPACE>", "D-PAD DOWN");
        lines.push((pad.say(text, &other), AMBER));
    }
    if !calling && !rover.flooded && game.uphill_recovery() {
        lines.push((pad.say("TOW UP  hold <BACKSPACE>", "TOW UP  hold {LB}"), AMBER));
    }
    if !calling && let Some(line) = charge_help(game) {
        lines.push((pad.say(&line, &line.replace("[<A>] [<D>] [<A>]", "Wiggle the wheels:")), AMBER));
    }
    if game.on_ferry() && game.parked() && play.wait.going.is_none() {
        lines.push((pad.say("[<TAB>] wait for the ferry", "[D-PAD RIGHT] wait for the ferry"), DIM));
    }
    // Stacked up from the readings, with the way to the pin nearest them.
    let (space, s) = (super::osd::space(ctx), super::osd::scale(ctx));
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("instrument")));
    let mut foot = space.top() - 6.0 * s;
    if let Some(pin) = play.pin {
        let to = pin - Vec2::new(rover.pos.x, rover.pos.z);
        let bearing = to.x.atan2(-to.y) - rover.heading();
        let dir = V2::new(bearing.sin(), -bearing.cos()) * s;
        let side = V2::new(-dir.y, dir.x);
        let c = Pos2::new(space.left() + 9.0 * s, foot - 9.0 * s);
        p.add(egui::Shape::convex_polygon(
            vec![c + dir * 8.0, c - dir * 6.0 + side * 5.0, c - dir * 6.0 - side * 5.0],
            GLOW,
            Stroke::new(1.5_f32, Color32::BLACK),
        ));
        super::osd::letter(&p, Pos2::new(space.left() + 24.0 * s, foot), 15.0, s, &format!("PIN {:.0} m", to.length()), GLOW);
        foot -= 20.0 * s;
    }
    if calling {
        let bar = Rect::from_min_size(Pos2::new(space.left(), foot - 5.0 * s), V2::new(200.0, 5.0) * s);
        p.rect_filled(bar, 0.0, CASE);
        p.rect_filled(bar.with_max_x(bar.left() + bar.width() * play.recover_hold), 0.0, AMBER);
        foot -= 10.0 * s;
    }
    for (text, ink) in lines.iter().rev() {
        super::osd::letter(&p, Pos2::new(space.left(), foot), 15.0, s, text, *ink);
        foot -= 20.0 * s * text.lines().count() as f32;
    }
    paused(ctx, play);
}

pub(super) fn paused(ctx: &egui::Context, play: &Play) {
    if play.paused && play.panel != Panel::Menu && !play.still {
        egui::Area::new(egui::Id::new("paused")).anchor(Align2::CENTER_CENTER, [0.0, -120.0]).show(ctx, |ui| {
            case().show(ui, |ui| {
                ui.label(RichText::new("PAUSED").font(mono(22.0)).color(GLOW));
            });
        });
    }
}

/// Follow the person once they answer: the battery can cross the low mark
/// while they're working.
fn charge_help(game: &tango_core::game::Game) -> Option<String> {
    use tango_core::gesture::BODY_RANGE;
    use tango_core::people::{Doing, LOW};

    let rover = &game.rover;
    if rover.flooded || rover.tipped() || game.charging {
        return None;
    }
    for p in &game.people {
        match p.doing {
            Doing::ToCharge => return Some(format!("{} · bringing pack\nStay parked", p.name)),
            Doing::Charging(_) => return Some(format!("{} · winding charge\nStay parked", p.name)),
            _ => {}
        }
    }
    if rover.charge() >= AMBER_CHARGE.min(LOW) || game.at_post() {
        return None;
    }
    Some(format!("[<A>] [<D>] [<A>] ask for charge\nParked, beside someone <{BODY_RANGE} m"))
}

#[cfg(test)]
mod tests {
    use super::charge_help;
    use tango_core::game::Game;
    use tango_core::people::Doing;

    #[test]
    fn charge_prompt_follows_whoever_is_winding() {
        let mut game = Game::new(42);
        game.place_rover(tango_core::glam::Vec2::new(1000.0, 1000.0), 0.0);
        game.rover.battery_wh = 0.08 * game.rover.spec.battery_wh;
        assert!(charge_help(&game).unwrap().contains("ask for charge"));
        game.rover.battery_wh = 0.34 *game.rover.spec.battery_wh;
        game.people[0].doing = Doing::Charging(8.0);
        assert!(charge_help(&game).unwrap().contains(game.people[0].name));
        game.people[0].doing = Doing::Thanking(0.0);
        assert!(charge_help(&game).is_none());
    }
}
