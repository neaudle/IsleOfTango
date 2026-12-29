// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Strips of embossing tape stuck along the bottom of the view, the same
//! tape that labels the switch box: the keys for what the rover is doing
//! right now, and nothing else.
//!
//! A strip goes on when its moment comes (a thing lying within the arm's
//! reach, something in the claw, somebody standing in front of the screen)
//! and peels off for good once the driver has plainly got the hang of it.
//! Every key is still listed in the pause menu.

use super::{EMBOSS, Play, TAPE, mono};
use bevy_egui::egui::{self, Align2, Color32, Pos2, Rect, Stroke, Vec2 as V2};
use tango_core::face::Sign;
use tango_core::game::Game;
use tango_core::kit::Fitting;

/// The strips, nearest the bottom of the stack first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strip {
    /// It is still up on blocks, or has nothing to turn its wheels.
    Build,
    Drive,
    /// Wheels turning and going nowhere: the claw can take hold of the ground.
    Bite,
    /// The claw has hold of the island.
    Haul,
    /// A wagon stands near enough to back up to.
    Hitch,
    LetGo,
    Fit,
    Carry,
    Grab,
    Sign,
    Look,
    Map,
}

const STRIPS: [Strip; 12] = [Strip::Build, Strip::Drive, Strip::Bite, Strip::Haul, Strip::Hitch, Strip::LetGo, Strip::Fit, Strip::Carry, Strip::Grab, Strip::Sign, Strip::Look, Strip::Map];

/// No more than this many strips are up at once: the first that apply.
const ROOM: usize = 3;
/// A strip nobody acts on curls off by itself after this long on show, s.
const CURLS: f32 = 45.0;

enum Bit {
    Key(&'static str),
    Word(&'static str),
}
use Bit::{Key, Word};

impl Strip {
    fn bits(self, chase: bool, arm: bool) -> &'static [Bit] {
        match self {
            Strip::Build => &[Key("<U>"), Word("FINISH PUTTING THE ROVER TOGETHER")],
            Strip::Drive if arm => &[Key("<W>"), Key("<A>"), Key("<S>"), Key("<D>"), Word("DRIVE"), Key("ESC"), Word("ALL KEYS")],
            Strip::Drive => &[Key("<W><A><S><D>"), Word("DRIVE"), Key("MOUSE"), Word("LOOK"), Key("ESC"), Word("ALL KEYS")],
            Strip::Bite if arm => &[Word("STUCK?"), Key("<Q>"), Key("<Q>"), Word("AIM AT GROUND OR POST"), Key("LMB"), Word("BITE")],
            Strip::Bite => &[Word("STUCK?"), Key("<Q>"), Word("AIM AT GROUND OR POST"), Key("LMB"), Word("BITE")],
            Strip::Haul => &[Key("<F>"), Word("HAUL IN"), Key("<R>"), Word("PUSH OFF"), Key("RMB"), Word("LET GO")],
            Strip::Hitch => &[Key("<S>"), Word("BACK UP TO THE WAGON'S NOSE TO HITCH IT")],
            Strip::LetGo => &[Key("<ENTER>"), Word("LET THE WAGON GO")],
            Strip::Fit => &[Key("<U>"), Word("AT A CHARGING POST TO FIT IT")],
            Strip::Carry => &[Key("RMB"), Word("LET GO"), Key("<R>"), Key("<F>"), Word("BOOM"), Key("<Z>"), Key("<X>"), Word("TURN")],
            Strip::Grab if !arm && chase => &[Key("<1>"), Word("ARM"), Key("LMB"), Word("GRAB"), Key("MMB"), Word("CLAW VIEW"), Key("<Q>"), Word("AIM")],
            Strip::Grab if !arm => &[Key("<1>"), Word("ARM"), Key("LMB"), Word("GRAB"), Key("<Q>"), Word("POINT AT IT")],
            Strip::Grab if chase => &[Key("MOUSE"), Word("ARM"), Key("LMB"), Word("GRAB"), Key("MMB"), Word("CLAW VIEW"), Key("<Q>"), Word("LOOK")],
            Strip::Grab => &[Key("MOUSE"), Word("ARM"), Key("LMB"), Word("GRAB"), Key("<Q>"), Word("LOOK")],
            Strip::Sign => &[Key("<E>"), Key("<G>"), Word("SHOW A SIGN")],
            Strip::Look => &[Word("HOLD"), Key("<I>"), Key("MOUSE"), Word("INSPECT")],
            Strip::Map => &[Key("<M>"), Word("MAP")],
        }
    }

    /// The same for somebody with a controller in their hands.
    fn pad_bits(self, arm: bool) -> &'static [Bit] {
        match self {
            Strip::Build => &[Key("D-PAD"), Word("SPANNERS: FINISH THE ROVER")],
            // The right stick has the arm, which the strip below says.
            Strip::Drive if arm => &[Key("{LT}"), Key("{RT}"), Word("DRIVE"), Key("LS"), Word("STEER"), Key("{MENU}"), Word("ALL BUTTONS")],
            Strip::Drive => &[Key("{LT}"), Key("{RT}"), Word("DRIVE"), Key("LS"), Word("STEER"), Key("RS"), Word("LOOK"), Key("{MENU}"), Word("ALL BUTTONS")],
            Strip::Bite if arm => &[Word("STUCK?"), Key("{Y}"), Key("{Y}"), Word("AIM AT GROUND OR POST"), Key("{A}"), Word("BITE")],
            Strip::Bite => &[Word("STUCK?"), Key("{Y}"), Word("AIM AT GROUND OR POST"), Key("{A}"), Word("BITE")],
            Strip::Haul => &[Key("{LB}"), Word("HAUL IN"), Key("{RB}"), Word("PUSH OFF"), Key("{A}"), Word("LET GO")],
            Strip::Hitch => &[Key("{LT}"), Word("BACK UP TO THE WAGON'S NOSE TO HITCH IT")],
            Strip::LetGo => &[Key("D-PAD"), Word("HITCH: LET THE WAGON GO")],
            Strip::Fit => &[Key("D-PAD"), Word("AT A CHARGING POST TO FIT IT")],
            Strip::Carry if arm => &[Key("{A}"), Word("LET GO")],
            Strip::Carry => &[Key("{Y}"), Word("AIM"), Key("{A}"), Word("LET GO")],
            Strip::Grab if arm => &[Key("{A}"), Word("GRAB")],
            Strip::Grab => &[Key("{Y}"), Word("POINT AT IT"), Key("{A}"), Word("GRAB")],
            Strip::Sign => &[Key("D-PAD"), Word("SHOW A SIGN")],
            Strip::Look => &[Word("HOLD"), Key("{X}"), Key("RS"), Word("INSPECT")],
            Strip::Map => &[Key("{VIEW}"), Word("MAP")],
        }
    }
}

/// What the driver is doing with the game besides driving it.
#[derive(Clone, Copy, Default)]
pub struct Hands {
    /// Time away from the controls does not wear out reminders.
    pub hidden: bool,
    /// The driver's own hand is on the throttle.
    pub throttle: bool,
    /// A card is open on something looked at closely.
    pub looking: bool,
    /// The planning map is open.
    pub map: bool,
}

#[derive(Default)]
pub struct Tape {
    /// How firmly each strip is stuck on, 0..1, in the order of [`STRIPS`].
    stuck: [f32; STRIPS.len()],
    /// How long the rover has stood still.
    parked: f32,
    /// How long the driver has held the throttle and got nowhere.
    bogged: f32,
    /// Last frame: the claw had hold of the island.
    bitten: bool,
    /// Last frame: there was a wagon on the hook.
    towing: bool,
    /// Last frame: what was in the claw, and how many fittings were on.
    was: Option<(bool, usize)>,
}

impl Tape {
    /// Rebase contact tracking after a load so restoring a different
    /// claw or rack never counts as the driver's next action.
    pub fn resume(&mut self, game: &Game) {
        *self = Self { was: Some((game.arm.held.is_some(), game.kit.fitted.len())), towing: game.towing().is_some(), ..Default::default() };
    }

    fn learned(game: &Game, strip: Strip) -> bool {
        let h = &game.hints;
        match strip {
            Strip::Build => false,
            Strip::Drive => h.driven > 5.0 || h.drive_seconds > CURLS,
            Strip::Bite => h.bites >= 1 || h.bite_seconds > CURLS,
            Strip::Haul => h.bites >= 3,
            Strip::Hitch => h.hitched >= 1 || h.hitch_seconds > CURLS,
            Strip::LetGo => h.let_go >= 1 || h.let_go_seconds > CURLS,
            Strip::Fit => h.fitted,
            Strip::Carry => h.drops >= 2,
            Strip::Grab => h.grabs >= 2,
            Strip::Sign => h.signed || h.sign_seconds > CURLS,
            Strip::Look => h.looked || h.look_seconds > CURLS,
            Strip::Map => h.mapped || h.map_seconds > CURLS,
        }
    }

    /// Whether this is the moment for a strip, learned or not.
    fn moment(&self, strip: Strip, game: &Game) -> bool {
        let rover = &game.rover;
        let held = game.arm.held.and_then(|h| game.items.get(h.item));
        let slow = rover.speed().abs() < 1.0;
        match strip {
            Strip::Build => !game.kit.wanting().is_empty(),
            Strip::Drive => !rover.tipped() && game.kit.wanting().is_empty(),
            Strip::Bite => self.bogged > 2.5 && game.kit.wanting().is_empty() && held.is_none() && game.arm.bite.is_none(),
            Strip::Haul => game.arm.bite.is_some(),
            Strip::Hitch => slow && held.is_none() && game.towing().is_none() && Self::learned(game, Strip::Drive) && game.hitch.gear.iter().any(|g| game.items[g.item].pos.distance(rover.pos) < 2.6),
            Strip::LetGo => slow && game.towing().is_some(),
            Strip::Fit => held.is_some_and(|it| Fitting::of(it.kind).is_some()),
            Strip::Carry => held.is_some(),
            Strip::Grab => {
                held.is_none()
                    && slow
                    && game.items.iter().enumerate().any(|(i, it)| {
                        !it.carried && it.pos.distance(rover.pos) < 1.6 && !game.aboard(i) && game.arm.solve(rover, it.pos).is_some()
                    })
            }
            Strip::Sign => {
                let nose = rover.forward();
                slow && game.kit.has(Fitting::Screen)
                    && game.people.iter().any(|p| {
                        let to = p.at() - bevy::math::Vec2::new(rover.pos.x, rover.pos.z);
                        to.length() < 9.0 && to.normalize_or_zero().dot(bevy::math::Vec2::new(nose.x, nose.z).normalize_or_zero()) > 0.5
                    })
            }
            Strip::Look => Self::learned(game, Strip::Drive) && self.parked > 2.0 && held.is_none(),
            Strip::Map => game.hints.driven > 80.0 && held.is_none(),
        }
    }

    /// The strips that should be up now, bottom first.
    pub fn up(&self, game: &Game) -> Vec<Strip> {
        STRIPS.into_iter().filter(|s| !Self::learned(game, *s) && self.moment(*s, game)).take(ROOM).collect()
    }

    /// Each frame: notice what the driver has done, and ease the strips on and off.
    pub fn step(&mut self, game: &mut Game, hands: Hands, dt: f32) {
        let now = (game.arm.held.is_some(), game.kit.fitted.len());
        let h = &mut game.hints;
        if let Some(was) = self.was {
            h.grabs = h.grabs.saturating_add((now.0 && !was.0) as u8);
            h.drops = h.drops.saturating_add((!now.0 && was.0) as u8);
            h.fitted |= now.1 > was.1;
        }
        self.was = Some(now);
        let speed = game.rover.speed().abs();
        if hands.throttle {
            h.driven += speed * dt;
        }
        self.parked = if speed < 0.15 { self.parked + dt } else { 0.0 };
        // Trying and not getting anywhere; it lingers a while after the driver lets up.
        let trying = hands.throttle && speed < 0.35 && !game.rover.tipped() && !game.rover.flooded;
        self.bogged = if trying { self.bogged + dt } else if speed > 1.5 { 0.0 } else { (self.bogged - dt * 0.25).max(0.0) };
        let bitten = game.arm.bite.is_some();
        h.bites = h.bites.saturating_add((bitten && !self.bitten) as u8);
        self.bitten = bitten;
        let towing = game.hitch.item().is_some();
        h.hitched = h.hitched.saturating_add((towing && !self.towing) as u8);
        h.let_go = h.let_go.saturating_add((!towing && self.towing) as u8);
        self.towing = towing;
        h.signed |= game.face.sign != Sign::Eyes;
        h.looked |= hands.looking;
        h.mapped |= hands.map;
        if hands.hidden {
            self.stuck.fill(0.0);
            return;
        }
        let up = self.up(game);
        let h = &mut game.hints;
        for (k, strip) in STRIPS.into_iter().enumerate() {
            let on = up.contains(&strip);
            if on {
                match strip {
                    Strip::Drive => h.drive_seconds += dt,
                    Strip::Bite => h.bite_seconds += dt,
                    Strip::Hitch => h.hitch_seconds += dt,
                    Strip::LetGo => h.let_go_seconds += dt,
                    Strip::Sign => h.sign_seconds += dt,
                    Strip::Look => h.look_seconds += dt,
                    Strip::Map => h.map_seconds += dt,
                    _ => {}
                }
            }
            // Pressed on briskly, peeled off slowly enough to be seen going.
            let rate = if on { 5.0 } else { -1.6 };
            self.stuck[k] = (self.stuck[k] + rate * dt).clamp(0.0, 1.0);
        }
    }

    /// Whether any strip is on or still coming off.
    pub fn any(&self) -> bool {
        self.stuck.iter().any(|s| *s > 0.0)
    }
}

const HEIGHT: f32 = 24.0;
const GAP: f32 = 7.0;

pub(super) fn tape(ctx: &egui::Context, play: &Play) {
    let t = &play.tape;
    if !t.any() && !play.mouse_arm {
        return;
    }
    egui::Area::new(egui::Id::new("tape")).anchor(Align2::RIGHT_BOTTOM, [-18.0, -18.0]).interactable(false).show(ctx, |ui| {
        // Keep the anchor stationary even as strips peel off or overlap.
        let rows = ROOM as f32 + 1.0;
        let (rect, _) = ui.allocate_exact_size(V2::new(430.0, rows * (HEIGHT + GAP) - GAP), egui::Sense::hover());
        let p = ui.painter();
        let mut bottom = rect.bottom();
        if play.mouse_arm {
            let bits: &[Bit] = if play.pad.active {
                &[Key("RS"), Word("ARM"), Key("{LB}"), Key("{RB}"), Word("BOOM"), Key("D-PAD"), Word("TURN"), Key("{Y}"), Word("LOOK")]
            } else {
                &[Key("MOUSE"), Word("ARM"), Key("<Q>"), Word("LOOK")]
            };
            draw(p, Pos2::new(rect.right(), bottom - HEIGHT * 0.5), bits, &play.pad, 1.0, ROOM);
            bottom -= HEIGHT + GAP;
        }
        for (k, strip) in STRIPS.into_iter().enumerate() {
            let stuck = t.stuck[k];
            if stuck <= 0.0 {
                continue;
            }
            // Smoothed, so a strip slides in from the edge and settles.
            let ease = stuck * stuck * (3.0 - 2.0 * stuck);
            let bits = if play.pad.active { strip.pad_bits(play.mouse_arm) } else { strip.bits(play.cam == crate::CamMode::Chase, play.mouse_arm) };
            draw(p, Pos2::new(rect.right() + (1.0 - ease) * 46.0, bottom - HEIGHT * 0.5), bits, &play.pad, ease, k);
            bottom -= (HEIGHT + GAP) * ease;
        }
    });
}

/// One strip, its right-hand end at `end`.
fn draw(p: &egui::Painter, end: Pos2, bits: &[Bit], pad: &crate::pad::Pad, opacity: f32, k: usize) {
    let font = mono(13.0);
    let wide = |text: &str| p.layout_no_wrap(text.to_string(), font.clone(), EMBOSS).size().x;
    let widths: Vec<f32> = bits.iter().map(|b| match b {
        Key(text) => wide(&pad.say(text, text)) + 10.0,
        Word(text) => wide(text),
    }).collect();
    let spaces: Vec<f32> = bits.windows(2).map(|w| match w {
        [Key(_), Key(_)] => 3.0,
        [Key(_), Word(_)] => 6.0,
        _ => 14.0,
    }).collect();
    let width = widths.iter().sum::<f32>() + spaces.iter().sum::<f32>() + 20.0;
    let tape = TAPE.gamma_multiply(opacity);
    let raised = EMBOSS.gamma_multiply(opacity);
    let body = Rect::from_min_max(Pos2::new(end.x - width, end.y - HEIGHT * 0.5), Pos2::new(end.x, end.y + HEIGHT * 0.5));
    p.rect_filled(body.translate(V2::new(1.5, 2.5)), 1.0, Color32::from_black_alpha((90.0 * opacity) as u8));
    // Cut by hand: neither end is square, and no two strips are alike.
    let skew: f32 = [2.5, -2.0, 1.5, -3.0, 2.0, -1.5, 3.0][k % 7];
    p.add(egui::Shape::convex_polygon(
        vec![body.left_top() + V2::new(skew.max(0.0), 0.0), body.right_top() + V2::new(-skew.min(0.0).abs(), 0.0), body.right_bottom() - V2::new(skew.max(0.0), 0.0), body.left_bottom() + V2::new(skew.min(0.0).abs(), 0.0)],
        tape,
        Stroke::NONE,
    ));
    // The sheen along the top edge of pressed vinyl.
    p.hline(body.x_range().shrink(4.0), body.top() + 1.5, Stroke::new(1.0_f32, Color32::from_white_alpha((26.0 * opacity) as u8)));
    let mut x = body.left() + 10.0;
    for (n, bit) in bits.iter().enumerate() {
        match bit {
            Key(text) => {
                let cap = Rect::from_min_size(Pos2::new(x, end.y - 8.5), V2::new(widths[n], 17.0));
                // Keys are square and the pad's four buttons are round.
                let round = matches!(*text, "{A}" | "{B}" | "{X}" | "{Y}");
                p.rect_filled(cap, if round { 8.5 } else { 2.0 }, raised);
                p.text(cap.center(), Align2::CENTER_CENTER, pad.say(text, text), font.clone(), tape);
            }
            Word(text) => {
                p.text(Pos2::new(x, end.y), Align2::LEFT_CENTER, text, font.clone(), raised);
            }
        }
        x += widths[n] + spaces.get(n).copied().unwrap_or(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::glam::Vec3;
    use tango_core::island;
    use tango_core::rover::Controls;

    fn frames(t: &mut Tape, game: &mut Game, input: Controls, hands: Hands, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            game.tick(&input, 1.0 / 60.0);
            t.step(game, hands, 1.0 / 60.0);
        }
    }

    /// Lay a thing on the asphalt just off the nose, inside the arm's reach.
    fn lay_ahead(game: &mut Game, tag: &str) -> usize {
        let i = island::tagged(&game.items, tag).unwrap();
        let spot = game.rover.pos + game.rover.rot * Vec3::new(0.1, 0.0, -0.75);
        let it = &mut game.items[i];
        it.pos = Vec3::new(spot.x, game.world.height(spot.x, spot.z) + it.half.y + 0.01, spot.z);
        it.wake();
        i
    }

    #[test]
    fn a_rover_that_is_not_finished_says_so_before_it_says_how_to_drive() {
        let mut game = Game::new(42);
        game.begin_in_workshop();
        let mut t = Tape::default();
        let pushing = Hands { throttle: true, ..Default::default() };
        frames(&mut t, &mut game, Controls { throttle: 1.0, ..Default::default() }, pushing, 4.0);
        let up = t.up(&game);
        assert!(up.contains(&Strip::Build) && !up.iter().any(|s| matches!(s, Strip::Drive | Strip::Bite)), "{up:?}");
        for fitting in tango_core::kit::BASICS {
            game.fit(fitting);
        }
        frames(&mut t, &mut game, Controls::default(), Hands::default(), 0.2);
        let up = t.up(&game);
        assert!(up.contains(&Strip::Drive) && !up.contains(&Strip::Build), "{up:?}");
    }

    #[test]
    fn a_new_driver_is_shown_how_to_drive_until_they_have() {
        let mut game = Game::new(42);
        game.strip_kit();
        let mut t = Tape::default();
        frames(&mut t, &mut game, Controls::default(), Hands::default(), 0.5);
        assert_eq!(t.up(&game), [Strip::Drive]);
        // A stand-in at the wheel teaches the driver nothing.
        frames(&mut t, &mut game, Controls { throttle: 1.0, ..Default::default() }, Hands::default(), 2.0);
        assert!(t.up(&game).contains(&Strip::Drive));
        frames(&mut t, &mut game, Controls { throttle: 1.0, ..Default::default() }, Hands { throttle: true, ..Default::default() }, 3.0);
        assert!(!t.up(&game).contains(&Strip::Drive), "driven {} m", game.hints.driven);
        frames(&mut t, &mut game, Controls { handbrake: true, ..Default::default() }, Hands::default(), 1.5);
        assert!(!t.any());
    }

    #[test]
    fn the_arm_keys_come_up_beside_a_part_and_change_once_it_is_in_the_claw() {
        let mut game = Game::new(42);
        game.strip_kit();
        let mut t = Tape::default();
        frames(&mut t, &mut game, Controls::default(), Hands::default(), 0.5);
        assert!(!t.up(&game).contains(&Strip::Grab), "nothing is in reach of a rover parked clear of the tarp");
        let lamps = lay_ahead(&mut game, "kit-lamps");
        frames(&mut t, &mut game, Controls::default(), Hands::default(), 1.0);
        assert!(t.up(&game).contains(&Strip::Grab));

        // In the claw: how to let go, and where a fitting goes.
        let at = game.items[lamps].pos;
        for _ in 0..600 {
            let Some(boom) = game.arm.steer_to(&game.rover, at) else { break };
            frames(&mut t, &mut game, Controls { reach: boom, ..Default::default() }, Hands::default(), 1.0 / 60.0);
        }
        assert_eq!(game.claw_close(), Some(lamps));
        frames(&mut t, &mut game, Controls::default(), Hands::default(), 0.2);
        let up = t.up(&game);
        assert!(up.contains(&Strip::Fit) && up.contains(&Strip::Carry) && !up.contains(&Strip::Grab), "{up:?}");

        // Fitted by hand: nobody needs telling where a fitting goes again.
        game.claw_open();
        game.fit(Fitting::Lamps);
        frames(&mut t, &mut game, Controls::default(), Hands::default(), 0.2);
        // Reopen after the first fitting. The second grab should still
        // get a reminder, and the second fitting should not.
        game.load(&game.save()).unwrap();
        t = Tape::default();
        t.resume(&game);
        let screen = lay_ahead(&mut game, "kit-screen");
        frames(&mut t, &mut game, Controls::default(), Hands::default(), 1.0);
        assert!(t.up(&game).contains(&Strip::Grab), "one grab is not yet the hang of it");
        let at = game.items[screen].pos;
        for _ in 0..600 {
            let Some(boom) = game.arm.steer_to(&game.rover, at) else { break };
            frames(&mut t, &mut game, Controls { reach: boom, ..Default::default() }, Hands::default(), 1.0 / 60.0);
        }
        assert_eq!(game.claw_close(), Some(screen));
        frames(&mut t, &mut game, Controls::default(), Hands::default(), 0.2);
        let up = t.up(&game);
        assert!(up.contains(&Strip::Carry) && !up.contains(&Strip::Fit), "{up:?}");
        game.claw_open();
        frames(&mut t, &mut game, Controls::default(), Hands::default(), 1.0);
        assert!(!t.up(&game).iter().any(|s| matches!(s, Strip::Grab | Strip::Carry | Strip::Fit)), "{:?}", t.up(&game));
    }

    #[test]
    fn spinning_wheels_bring_up_the_bite_and_a_hold_brings_up_the_haul() {
        use std::sync::Arc;
        use tango_core::world::{Surface, World};
        // Nose up a mud bank the tyres cannot climb.
        let mut game = Game::in_world(Arc::new(World::bench(Surface::Mud, 0.0, -0.3)), tango_core::glam::Vec2::new(1000.0, 1000.0), 0.0);
        game.hints.driven = 100.0;
        let mut t = Tape::default();
        let driving = Hands { throttle: true, ..Default::default() };
        frames(&mut t, &mut game, Controls { throttle: 1.0, ..Default::default() }, driving, 1.0);
        assert!(!t.up(&game).contains(&Strip::Bite), "a moment's wheelspin is not being stuck");
        frames(&mut t, &mut game, Controls { throttle: 1.0, ..Default::default() }, driving, 4.0);
        assert!(game.rover.speed().abs() < 0.35, "the bank should beat the tyres: {} m/s", game.rover.speed());
        assert!(t.up(&game).contains(&Strip::Bite), "{:?}", t.up(&game));
        // It stays up while the driver lets go of the throttle to work the arm.
        let r = &game.rover;
        let spot = r.pos + r.rot * Vec3::new(0.0, 0.0, -0.85);
        let spot = Vec3::new(spot.x, game.world.height(spot.x, spot.z) + 0.04, spot.z);
        for _ in 0..600 {
            let Some(boom) = game.arm.steer_to(&game.rover, spot) else { break };
            frames(&mut t, &mut game, Controls { reach: boom, ..Default::default() }, Hands::default(), 1.0 / 60.0);
            if game.arm.at(&game.rover, spot, 0.02) { break; }
        }
        assert!(t.up(&game).contains(&Strip::Bite), "{:?}", t.up(&game));
        game.claw_close();
        assert!(game.arm.bite.is_some());
        frames(&mut t, &mut game, Controls::default(), Hands::default(), 0.2);
        let up = t.up(&game);
        assert!(up.contains(&Strip::Haul) && !up.contains(&Strip::Bite), "{up:?}");
        assert_eq!(game.hints.bites, 1);
        game.claw_open();
        frames(&mut t, &mut game, Controls::default(), Hands::default(), 0.2);
        assert!(!t.up(&game).iter().any(|s| matches!(s, Strip::Haul | Strip::Bite)));
    }

    #[test]
    fn a_reminder_nobody_takes_up_curls_off() {
        let mut game = Game::new(42);
        let mut t = Tape::default();
        frames(&mut t, &mut game, Controls::default(), Hands::default(), CURLS + 1.0);
        game.load(&game.save()).unwrap();
        t.resume(&game);
        assert!(!t.up(&game).contains(&Strip::Drive));
        assert!(!game.hints.looked && !game.hints.mapped);

        // Old files cannot distinguish an experienced driver from a novice.
        let mut old: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
        old.as_object_mut().unwrap().remove("hints").unwrap();
        game.load(&old.to_string()).unwrap();
        assert!(game.hints.looked && game.hints.mapped);
        assert!(!t.up(&game).contains(&Strip::Drive));
    }
}
