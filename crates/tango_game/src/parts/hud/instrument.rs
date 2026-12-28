// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The instrument panel and the repeater for the screen on the nose.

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
        case().show(ui, |ui| {
            ui.set_width(214.0);
            ui.spacing_mut().item_spacing.y = 5.0;
            // Warnings only when there is something to act on.
            let calling = play.recover_hold > 0.0 && play.recover_hold < 1.0;
            let warning = if calling {
                Some("TOW  30 min  ·  rover only")
            } else if rover.flooded && rover.damp < 1.0 {
                Some("DRIVE DRAINING")
            } else if rover.flooded {
                Some("DRIVE DROWNED  claw out\nor hold BACKSPACE for a tow")
            } else if rover.tipped() {
                Some("OVER  hold T to right")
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
                let pad = text.replace("BACKSPACE", "D-PAD UP").replace("hold T ", "hold D-PAD UP ");
                play.pad.say(text, &pad)
            });
            if let Some(text) = warning {
                ui.label(RichText::new(text).font(mono(13.0)).color(AMBER));
            }
            if calling {
                ui.add(egui::ProgressBar::new(play.recover_hold).fill(AMBER).desired_height(5.0));
            } else if play.game.uphill_recovery() && !rover.flooded {
                ui.label(RichText::new(play.pad.say("TOW UP  hold BACKSPACE", "TOW UP  D-PAD: TOW")).font(mono(13.0)).color(AMBER));
            }
            if play.bench.is_none() && play.game.at_post() {
                ui.label(RichText::new(play.pad.say("[U] spanners on the post", "D-PAD: SPANNERS on the post")).font(mono(13.0)).color(DIM));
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
                        play.pad.say("[TAB] time passing...", "time passing...")
                    } else {
                        play.pad.say("[TAB] hold to pass the time", "D-PAD: WAIT to pass the time")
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
                let line = play.pad.say(&line, &line.replace("[E]", "SIGN \u{25b2}").replace("[G]", "SIGN \u{25bc}"));
                ui.label(RichText::new(line).font(mono(13.0)).color(AMBER));
            }
            // Grow upward so speed and grip stay in place when a reading appears.
            if let Some(cruise) = &play.cruise {
                let hint = if cruise.adjusted { String::new() } else { play.pad.say(" -/+ SHIFT off", " {LB}/{RB} {LT} off") };
                let text = format!("HOLD {} km/h{hint}", cruise.display());
                ui.label(RichText::new(text).font(mono(13.0)).color(GLOW));
            } else if crate::input::Cruise::available(rover) && play.held.throttle >= 0.0 && !play.held.handbrake
                // The shoulder is busy with the arm.
                && !(play.pad.active && (play.assist.is_some() || play.mouse_arm))
            {
                ui.label(RichText::new(play.pad.say("[SHIFT] hold speed", "[{RB}] hold speed")).font(mono(13.0)).color(DIM));
            }
            play.dash.draw(ui, play);
            let kmh = rover.vel.length() * 3.6;
            ui.horizontal(|ui| {
                let speed = if rover.drive.mode == tango_core::rover::DriveMode::Crawl && kmh < 9.95 {
                    format!("{kmh:.1}")
                } else {
                    format!("{kmh:>3.0}")
                };
                ui.label(RichText::new(speed).font(mono(40.0)).color(GLOW));
                ui.vertical(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new("km/h").font(mono(13.0)).color(DIM));
                    let gear = if rover.throttle < -0.05 && rover.speed() < 0.3 { "REV" } else { "" };
                    ui.label(RichText::new(gear).font(mono(13.0)).color(AMBER));
                });
                play.traction.draw(ui, rover);
            });
            // Charge as a row of segments.
            let charge = rover.charge();
            ui.horizontal(|ui| {
                ui.label(RichText::new("BATT").font(mono(13.0)).color(DIM));
                let (rect, _) = ui.allocate_exact_size(V2::new(112.0, 14.0), egui::Sense::hover());
                let painter = ui.painter();
                for k in 0..12 {
                    let lit = (k as f32 + 0.5) / 12.0 <= charge;
                    let colour = if !lit {
                        Color32::from_rgb(24, 30, 24)
                    } else if charge < AMBER_CHARGE {
                        AMBER
                    } else {
                        GLOW
                    };
                    painter.rect_filled(Rect::from_min_size(rect.min + V2::new(k as f32 * 9.4, 1.0), V2::new(7.4, 12.0)), 1.0, colour);
                }
                ui.label(RichText::new(format!("{:>3.0}%", charge * 100.0)).font(mono(13.0)).color(GLOW));
            });
        });
    });
    let dy = (ctx.content_rect().bottom() - 18.0 - panel.response.rect.bottom()).max(0.0);
    ctx.transform_layer_shapes(layer, egui::emath::TSTransform::from_translation(V2::new(0.0, dy)));
    screen_mirror(ctx, play);
    if play.paused && play.panel != Panel::Menu && !play.still {
        egui::Area::new(egui::Id::new("paused")).anchor(Align2::CENTER_CENTER, [0.0, -120.0]).show(ctx, |ui| {
            case().show(ui, |ui| {
                ui.label(RichText::new("PAUSED").font(mono(22.0)).color(GLOW));
            });
        });
    }
}

/// What the screen on the nose is showing, since the driver sits behind it:
/// a small round repeater beside the instrument, with the dial's five
/// detents round its rim.
fn screen_mirror(ctx: &egui::Context, play: &Play) {
    use tango_core::face::{DIAL, GRID, Sign};
    // No screen on the nose, nothing to repeat.
    if !play.game.kit.has(tango_core::kit::Fitting::Screen) {
        return;
    }
    let face = &play.game.face;
    egui::Area::new(egui::Id::new("face")).anchor(Align2::LEFT_BOTTOM, [270.0, -18.0]).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(V2::new(84.0, 118.0), egui::Sense::hover());
        let painter = ui.painter();
        let c = rect.center_top() + V2::new(0.0, 42.0);
        painter.circle_filled(c, 41.0, Color32::from_rgb(52, 58, 50));
        painter.circle_filled(c, 37.0, CASE);
        // A sign glows full once it has been up long enough to be read.
        let read = face.sign == Sign::Eyes || face.showing().is_some();
        let colour = if read { GLOW } else { DIM };
        let pitch = 4.6;
        let origin = c - V2::splat(pitch * (GRID as f32 - 1.0) * 0.5);
        for (y, row) in play.game.face_glyph().iter().enumerate() {
            for x in 0..GRID {
                let at = origin + V2::new(x as f32, y as f32) * pitch;
                if (at - c).length() > 33.0 {
                    continue;
                }
                let lit = row >> (GRID - 1 - x) & 1 == 1;
                painter.circle_filled(at, if lit { 2.1 } else { 0.9 }, if lit { colour } else { Color32::from_rgb(24, 30, 24) });
            }
        }
        // The dial: a notch for each detent, the lit one where it rests.
        let at = DIAL.iter().position(|s| *s == face.sign).unwrap_or(0);
        for k in 0..DIAL.len() {
            let x = c.x + (k as f32 - (DIAL.len() as f32 - 1.0) * 0.5) * 13.0;
            let notch = Rect::from_center_size(Pos2::new(x, c.y + 51.0), V2::new(9.0, 5.0));
            painter.rect_filled(notch, 1.0, if k == at { GLOW } else { Color32::from_rgb(52, 58, 50) });
        }
        // The switch row says so when there is a pad.
        if !play.pad.active && (face.sign != Sign::Eyes || play.age < 20.0) {
            let keys = Rect::from_center_size(Pos2::new(c.x, c.y + 67.0), V2::new(74.0, 17.0));
            painter.rect_filled(keys, 3.0, CASE);
            painter.text(keys.center(), Align2::CENTER_CENTER, "G <  > E", mono(13.0), GLOW);
        }
    });
}

/// Somebody is coming to push, or has their hands on: they only push a
/// machine that is trying, so say which way to hold the throttle.
fn push_help(game: &tango_core::game::Game) -> Option<String> {
    use tango_core::people::Doing;
    game.people.iter().find_map(|p| {
        let way = if p.push_way < 0.0 { "reverse" } else { "throttle" };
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
        Sign::Eyes => "[G] [G] ask for charge",
        Sign::Hello => "[E] [E] ask for charge",
        Sign::Thanks => "[E] ask for charge",
        Sign::Ask => "[G] ask for charge",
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
                    "[E]" => game.face.turn(1),
                    "[G]" => game.face.turn(-1),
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
