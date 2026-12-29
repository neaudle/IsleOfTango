// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The message slip over the console: a line when something needs doing or
//! somebody is involved, and no slip at all the rest of the time.

use super::*;

const AMBER_CHARGE: f32 = 0.2;

pub(super) fn instrument(ctx: &egui::Context, play: &Play) {
    let rover = &play.game.rover;
    // A bottom-anchored Area positions itself using last frame's height.
    // Lay out from the top so new rows are never clipped, then slide the
    // finished, display-only layer down to the lip in the same frame.
    let area = egui::Area::new(egui::Id::new("instrument"))
        .interactable(false)
        .anchor(Align2::LEFT_TOP, [18.0, 0.0]);
    let layer = area.layer();
    let panel = area.show(ctx, |ui| {
        let mut slip = case().begin(ui);
        {
            let ui = &mut slip.content_ui;
            // The slip is as wide as its longest line, whatever it held before.
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.spacing_mut().item_spacing.y = 5.0;
            // Warnings only when there is something to act on.
            let calling = play.recover_hold > 0.0 && play.recover_hold < 1.0;
            let warning = if calling {
                Some("TOW  30 min  ·  rover only")
            } else if rover.flooded && rover.draining {
                Some("DRIVE DRAINING")
            } else if rover.flooded {
                Some(if play.game.arm.foot.is_none() || play.assist.is_some() || play.mouse_arm || play.game.arm.bite.is_some() {
                    "DRIVE DROWNED  hold <BACKSPACE> for a tow"
                } else {
                    "DRIVE DROWNED  [<Q>] claw view\nor hold <BACKSPACE> for a tow"
                })
            } else if rover.tipped() {
                Some("OVER  hold <T> to right")
            } else if rover.battery_wh <= 0.0 {
                Some("BATTERY FLAT  limping")
            } else if play.game.charging {
                Some("CHARGING")
            } else if rover.drying() {
                Some("DRIVE DAMP  running rough")
            } else {
                None
            };
            // The D-pad takes hold of the right switch by itself for these two.
            let warning = warning.map(|text| {
                let pad = text.replace("[<Q>]", "{Y}").replace("<BACKSPACE>", "D-PAD UP").replace("<T>", "D-PAD UP");
                play.pad.say(text, &pad)
            });
            if let Some(text) = warning {
                ui.label(RichText::new(text).font(mono(13.0)).color(AMBER));
            }
            if calling {
                ui.add(egui::ProgressBar::new(play.recover_hold).fill(AMBER).desired_height(5.0));
            } else if play.game.uphill_recovery() && !rover.flooded {
                ui.label(RichText::new(play.pad.say("TOW UP  hold <BACKSPACE>", "TOW UP  D-PAD: TOW")).font(mono(13.0)).color(AMBER));
            }
            if play.bench.is_none() && play.game.at_post() {
                ui.label(RichText::new(play.pad.say("[<U>] spanners on the post", "D-PAD: SPANNERS on the post")).font(mono(13.0)).color(DIM));
            }
            // The arm: what the claw has, and when the shoulder is at its limit.
            let arm = &play.game.arm;
            if let Some(item) = arm.held.and_then(|h| play.game.items.get(h.item)) {
                let colour = if arm.strain > 0.9 { AMBER } else { GLOW };
                ui.label(RichText::new(format!("CLAW  {} {:.0} kg", item.kind.name(), item.mass)).font(mono(13.0)).color(colour));
            }
            if let Some(bite) = arm.bite {
                let (text, colour) = match bite.hold {
                    Some(_) if arm.strain >= 1.0 => ("CLAW  raking through", AMBER),
                    Some(_) => ("CLAW  dug in", GLOW),
                    None => ("CLAW  holding fast", GLOW),
                };
                ui.label(RichText::new(text).font(mono(13.0)).color(colour));
            }
            // Whose things are aboard, and which way they are.
            let mut drops: Vec<(Vec2, String)> = Vec::new();
            for i in (0..play.game.items.len()).filter(|&i| play.game.aboard(i)) {
                if let Some(e) = play.game.addressed(i).filter(|e| e.find) {
                    // Nothing on it says whose it is.
                    ui.label(RichText::new(format!("ABOARD  {}", e.what)).font(mono(13.0)).color(GLOW));
                } else if let Some(e) = play.game.addressed(i) {
                    let p = &play.game.people[e.who];
                    ui.label(RichText::new(format!("ABOARD  {} for {}", e.what, p.name.to_uppercase())).font(mono(13.0)).color(GLOW));
                    drops.push((p.at(), p.name.to_uppercase()));
                } else if let Some(hole) = play.game.wants_boards().map(|h| play.game.holes[h]).filter(|_| play.game.items[i].kind == ItemKind::Boards) {
                    let what = tango_core::walls::name(&play.game, hole.ob);
                    ui.label(RichText::new(format!("ABOARD  boards for {}", what.to_uppercase())).font(mono(13.0)).color(GLOW));
                    drops.push((hole.foot(&play.game.world).xz(), what.to_uppercase()));
                }
            }
            if arm.strain > 0.9 && arm.bite.is_none() {
                ui.label(RichText::new("ARM AT ITS LIMIT  draw it in").font(mono(13.0)).color(AMBER));
            }
            let pack = play.game.item_of(ItemKind::Battery);
            let loaded = pack.is_some_and(|i| play.game.aboard(i));
            let jetty = play.game.world.places.iter().find(|p| p.name == JETTY);
            let here = Vec2::new(rover.pos.x, rover.pos.z);
            if jetty.is_some_and(|p| p.pos.distance(here) < p.radius) {
                let (text, colour) = if play.game.jetty_powered() {
                    ("JETTY CHARGER ONLINE", GLOW)
                } else if loaded {
                    ("CHARGER DEAD  set the battery in its cradle", AMBER)
                } else {
                    ("CHARGER DEAD  its cradle is empty", AMBER)
                };
                ui.label(RichText::new(text).font(mono(13.0)).color(colour));
            }
            // The ferry, while the rover is on it or waiting at a slip.
            let ferry = play.game.ferry;
            let slip = [false, true].into_iter().find(|&east| tango_core::island::on_slip(east, 20.0, 0.0).distance(here) < 45.0);
            let minute = play.game.minute_of_day();
            let line = if play.game.on_ferry() {
                Some(match ferry.berth {
                    Some(_) => format!("FERRY  sails {}", tango_core::ferry::hhmm(ferry.next.1)),
                    None => {
                        let left = (if ferry.eastbound { 1.0 - ferry.across } else { ferry.across }) * tango_core::ferry::CROSSING;
                        format!("FERRY  under way  {:.0} min", left.ceil())
                    }
                })
            } else {
                slip.map(|east| match ferry.berth {
                    Some(side) if side == east => format!("FERRY IN  sails {}", tango_core::ferry::hhmm(ferry.next.1)),
                    _ => format!("FERRY AWAY  next from here {}", tango_core::ferry::hhmm(tango_core::ferry::next_from(east, minute))),
                })
            };
            if let Some(text) = line {
                ui.label(RichText::new(text).font(mono(13.0)).color(if ferry.warning() { AMBER } else { GLOW }));
                if play.game.parked() {
                    let text = if play.rate > 1 {
                        play.pad.say("[<TAB>] time passing...", "time passing...")
                    } else {
                        play.pad.say("[<TAB>] hold to pass the time", "D-PAD: WAIT to pass the time")
                    };
                    ui.label(RichText::new(text).font(mono(13.0)).color(DIM));
                }
            }
            let delivery = jetty.filter(|_| loaded && !play.game.jetty_powered()).map(|p| (p.pos, "JETTY".to_owned()));
            for (pin, label) in delivery.into_iter().chain(drops).chain(play.pin.map(|p| (p, "PIN".to_owned()))) {
                let to = pin - here;
                let bearing = to.x.atan2(-to.y) - rover.heading();
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(V2::splat(18.0), egui::Sense::hover());
                    let c = rect.center();
                    let dir = V2::new(bearing.sin(), -bearing.cos());
                    let side = V2::new(-dir.y, dir.x);
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![c + dir * 8.0, c - dir * 6.0 + side * 5.0, c - dir * 6.0 - side * 5.0],
                        GLOW,
                        Stroke::NONE,
                    ));
                    ui.label(RichText::new(format!("{label} {:.0} m", to.length())).font(mono(13.0)).color(GLOW));
                });
            }
            if !calling && let Some(line) = charge_help(&play.game).or_else(|| push_help(&play.game)) {
                let line = play.pad.say(&line, &line.replace("[<E>]", "SIGN \u{25b2}").replace("[<G>]", "SIGN \u{25bc}"));
                ui.label(RichText::new(line).font(mono(13.0)).color(AMBER));
            }
            let device = usize::from(play.pad.active);
            let hints = &play.game.hints;
            // The shoulders belong to the arm even if cruise is already engaged.
            let busy = play.pad.active && (play.assist.is_some() || play.mouse_arm || arm.bite.is_some());
            if play.dashboard.as_ref().is_some_and(|hand| hand.on_speedometer()) {
                let hint = if play.cruise.is_some() {
                    "DRAG ↑ ↓ SPEED   ·   CLICK OFF"
                } else if crate::input::Cruise::available(rover) && !play.held.handbrake {
                    "CLICK TO HOLD SPEED"
                } else {
                    "DRIVE TO HOLD SPEED"
                };
                ui.label(RichText::new(hint).font(mono(13.0)).color(AMBER));
            } else if !busy && play.dash != Dash::Quiet {
                if play.cruise.is_some() {
                    if !hints.adjusted_speed[device] {
                        let text = play.pad.say("<->/<+> speed   SHIFT off", "{LB}/{RB} speed   {LT} off");
                        ui.label(RichText::new(text).font(mono(13.0)).color(GLOW));
                    }
                } else if !hints.held_speed[device] && crate::input::Cruise::available(rover)
                    && play.held.throttle >= 0.0 && !play.held.handbrake
                {
                    ui.label(RichText::new(play.pad.say("[SHIFT] hold speed", "[{RB}] hold speed")).font(mono(13.0)).color(DIM));
                }
            }
            weather(ui, play);
        }
        // Nothing to say, no slip.
        if slip.content_ui.min_rect().height() > 1.0 {
            slip.end(ui);
        }
    });
    // Stood on the console, and grown with it.
    let stand = super::console::stand(ctx);
    let (slip, scale) = (panel.response.rect, stand.scale.max(1.0));
    let origin = super::console::remote_origin(ctx, play, stand.scale).unwrap_or(stand.cluster);
    let to = V2::new(slip.left() * (1.0 - scale), origin.y - 4.0 - slip.bottom() * scale);
    ctx.transform_layer_shapes(layer, egui::emath::TSTransform::new(to, scale));
    if play.paused && play.panel != Panel::Menu && !play.still {
        egui::Area::new(egui::Id::new("paused")).anchor(Align2::CENTER_CENTER, [0.0, -120.0]).show(ctx, |ui| {
            case().show(ui, |ui| {
                ui.label(RichText::new("PAUSED").font(mono(22.0)).color(GLOW));
            });
        });
    }
}

/// Weather that has a name, and Boost cut off with what brings it back. The
/// needles carry everything that only wants keeping an eye on.
fn weather(ui: &mut egui::Ui, play: &Play) {
    if let Some(word) = play.game.sky.word() {
        ui.label(RichText::new(format!("{word}  VIS {}", visibility_text(play.game.sky.visibility()))).font(mono(13.0)).color(DIM));
    }
    if play.switches.sagging() {
        let rover = &play.game.rover;
        let lit = rover.rail < 0.97 && rover.lamps(play.game.light()).0;
        let cure = if lit { "ease off, or put the lamps out" } else { "ease off" };
        ui.label(RichText::new(format!("LOW VOLTS {:.1}  {cure}", rover.volts)).font(mono(13.0)).color(AMBER));
    }
    if play.game.rover.drive.limited() {
        ui.label(RichText::new(format!("BOOST OFF  cooling to {:.0}°C", tango_core::rover::Drive::RESET)).font(mono(13.0)).color(AMBER));
    }
}

/// Somebody is coming to push, or has their hands on: they only push a
/// machine that is trying, so say which way to hold the throttle.
fn push_help(game: &tango_core::game::Game) -> Option<String> {
    use tango_core::people::Doing;
    game.people.iter().find_map(|p| {
        let way = if p.push.way < 0.0 { "reverse" } else { "throttle" };
        match p.doing {
            Doing::ToPush => Some(format!("{} · coming to push", p.name)),
            Doing::Pushing(_) => Some(format!("{} · pushing\nKeep the {way} on", p.name)),
            _ => None,
        }
    })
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
