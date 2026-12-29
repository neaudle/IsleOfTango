// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lines over the readings for what needs doing now. What the claw has, what
//! is aboard, the ferry and the weather are all there to be seen, or looked
//! at closely, so nothing is said about them here.

use super::*;
use crate::osd::{Slot, Tool};
use crate::pad::Btn;

const AMBER_CHARGE: f32 = 0.2;

pub(super) fn instrument(ctx: &egui::Context, play: &Play) {
    let (game, pad) = (&play.game, &play.pad);
    let rover = &game.rover;
    let mut lines: Vec<(String, Color32)> = Vec::new();
    let calling = play.recover_hold > 0.0 && play.recover_hold < 1.0;
    // Where a tool is on the controller: a button, or only in the menu.
    let on = |tool: Tool| tool.cap(play).map_or_else(|| format!("D-PAD, {}", tool.label(play)), |cap| format!("[{cap}]"));
    let warning = if calling {
        Some("TOW  30 min  ·  rover only")
    } else if rover.flooded && rover.draining {
        Some("DRIVE DRAINING")
    } else if rover.flooded {
        Some(if game.arm.foot.is_none() || play.assist.is_some() || play.mouse_arm || game.arm.bite.is_some() || (play.chomping() && game.arm.held.is_some()) {
            "DRIVE DROWNED  hold <BACKSPACE> for a tow"
        } else {
            "DRIVE DROWNED  [<Q>] claw view\nor hold <BACKSPACE> for a tow"
        })
    } else if rover.tipped() {
        Some(if game.arm.foot.is_some() {
            "OVER  [<Q>] push up with the crane\nor hold <BACKSPACE> for a tow"
        } else {
            "OVER  hold <BACKSPACE> for a tow"
        })
    } else if rover.battery_wh <= 0.0 && (rover.spec.own_pack || rover.spec.pack) {
        Some("BATTERY FLAT  limping")
    } else if game.charging {
        Some("CHARGING")
    } else if rover.drying() {
        Some("DRIVE DAMP  running rough")
    } else {
        None
    };
    if let Some(text) = warning {
        // The menu rests on the tow by itself for these two.
        let other = text.replace("[<Q>]", &on(Tool::Crane)).replace("hold <BACKSPACE>", "D-PAD, hold {A}");
        lines.push((pad.say(text, &other), AMBER));
    }
    if !calling && !rover.flooded && game.uphill_recovery() {
        lines.push((pad.say("TOW UP  hold <BACKSPACE>", "TOW UP  D-PAD, TOW"), AMBER));
    }
    if !calling && let Some(line) = charge_help(game) {
        lines.push((pad.say(&line, &line.replace("[<G>] [<G>] ask for charge", "D-PAD, NOSE SIGN to LOW: ask for charge")
            .replace("[<E>] [<E>] ask for charge", "D-PAD, NOSE SIGN to LOW: ask for charge")
            .replace("[<E>]", "D-PAD, NOSE SIGN to LOW:").replace("[<G>]", "D-PAD, NOSE SIGN to LOW:")), AMBER));
    }
    if play.bench.is_none() && game.at_post() && !game.kit.wanting().is_empty() {
        let indoors = game.world.hall_at(Vec2::new(game.rover.pos.x, game.rover.pos.z)).is_some();
        let (key, row) = if indoors { ("[<U>] spanners on the bench", "D-PAD, SPANNERS on the bench") } else { ("[<U>] spanners on the post", "D-PAD, SPANNERS on the post") };
        lines.push((pad.say(key, row), DIM));
    }
    if game.on_ferry() && game.parked() && play.rate <= 1 {
        lines.push((pad.say("[<TAB>] hold to pass the time", "D-PAD, WAIT to pass the time"), DIM));
    }
    // The shoulders belong to the arm even if cruise is already engaged.
    let busy = pad.active && (play.assist.is_some() || play.mouse_arm || game.arm.bite.is_some() || (play.chomping() && game.arm.held.is_some()));
    let device = usize::from(pad.active);
    // On a controller the gear lever has the shoulders, or the player has put
    // something else there, and the menu has the speed.
    let taken = [Btn::Lb, Btn::Rb].into_iter().any(|b| play.settings.binds.on(Slot::Pad(b)).is_some());
    let lever = play.shifts() || taken;
    if game.kit.wanting().is_empty() && !game.hints.menu[device] {
        lines.push((pad.say("[<UP>] rover menu", "[D-PAD] rover menu"), DIM));
    }
    if play.shifts() && !(taken && pad.active) && !game.hints.shifted[device] {
        lines.push((pad.say("<Z>/<X> gear down / up", "{LB}/{RB} gear down / up"), GLOW));
    }
    if !busy && play.cruise.as_ref().is_some_and(|c| c.kmh().is_none()) {
        let resume = play.last_speed.filter(|&speed| speed > rover.speed());
        let hint = if pad.active && lever {
            pad.say("", "D-PAD, CRUISE   {LT} off")
        } else if let Some(speed) = resume {
            let action = pad.say("<S> set speed   <W> resume", "{LB} set speed   {RB} resume");
            let digits = usize::from(rover.drive.mode == tango_core::rover::DriveMode::Crawl);
            format!("{action} {:.digits$} km/h", speed * 3.6)
        } else {
            pad.say("<S>/<W> set speed   SHIFT off", "{LB}/{RB} set speed   {LT} off")
        };
        lines.push((hint, GLOW));
    } else if !busy && play.cruise.is_some() && !game.hints.adjusted_speed[device] {
        lines.push((pad.say("<W>/<S> speed   SHIFT off   <SPACE> brake", if lever { "D-PAD, CRUISE   {LT} off" } else { "{LB}/{RB} speed   {LT} off" }), GLOW));
    } else if !busy && play.cruise.is_none() && !game.hints.held_speed[device] && crate::input::Cruise::available(rover)
        && play.held.throttle >= 0.0 && !play.held.handbrake
    {
        lines.push((pad.say("[SHIFT] hold throttle", &Tool::Speed.cap(play).map_or_else(|| on(Tool::Speed), |cap| format!("[{cap}] hold throttle"))), DIM));
    }

    // Stacked up from the readings, with the way to the pin nearest them.
    let (space, s) = (super::osd::space(ctx, play), super::osd::scale(ctx));
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("instrument")));
    let mut foot = super::osd::menu::top(ctx, play).unwrap_or(space.top()) - 6.0 * s;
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

/// Follow the person once they answer. The sign times out before a full
/// winding, and the battery can cross the low mark while they're working.
fn charge_help(game: &tango_core::game::Game) -> Option<String> {
    use tango_core::face::Sign;
    use tango_core::kit::Fitting;
    use tango_core::people::{Doing, LOW, READ_RANGE};

    let rover = &game.rover;
    if rover.flooded || rover.tipped() || game.charging || !game.kit.has(Fitting::Screen) {
        return None;
    }
    for p in &game.people {
        match p.doing {
            Doing::ToCharge => return Some(format!("{} · bringing pack\nStay parked", p.name)),
            Doing::Charging(_) => return Some(format!("{} · winding charge\nStay parked", p.name)),
            _ => {}
        }
    }
    let charge = rover.charge();
    if charge >= LOW || game.at_post() {
        return None;
    }
    let sign = game.face.sign;
    // Prompt at the amber gauge. Honour a deliberate request even before then.
    if charge >= AMBER_CHARGE && sign != Sign::Low {
        return None;
    }
    let action = match sign {
        Sign::Eyes => "[<G>] [<G>] ask for charge",
        Sign::Hello => "[<E>] [<E>] ask for charge",
        Sign::Thanks => "[<E>] ask for charge",
        Sign::Ask => "[<G>] ask for charge",
        Sign::Low => "Asking for charge",
    };
    Some(format!("{action}\nPark facing someone <{READ_RANGE} m"))
}

#[cfg(test)]
mod tests {
    use super::charge_help;
    use tango_core::face::{DIAL, Sign};
    use tango_core::game::Game;
    use tango_core::people::Doing;

    #[test]
    fn charge_prompt_tracks_the_dial_and_outlasts_the_sign() {
        let mut game = Game::new(42);
        game.place_rover(tango_core::glam::Vec2::new(1000.0, 1000.0), 0.0);
        game.rover.battery_wh = 0.08 * game.rover.spec.battery_wh;
        for sign in DIAL {
            game.face.set(sign);
            let line = charge_help(&game).unwrap();
            for key in line.split_whitespace() {
                match key {
                    "[<E>]" => game.face.turn(1),
                    "[<G>]" => game.face.turn(-1),
                    _ => {}
                }
            }
            assert_eq!(game.face.sign, Sign::Low);
        }
        game.face.step(10.0);
        game.rover.battery_wh = 0.34 * game.rover.spec.battery_wh;
        game.people[0].doing = Doing::Charging(8.0);
        assert!(charge_help(&game).unwrap().contains(game.people[0].name));
        game.people[0].doing = Doing::Thanking(0.0);
        assert!(charge_help(&game).is_none());
    }
}
