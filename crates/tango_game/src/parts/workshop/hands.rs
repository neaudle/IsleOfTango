// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The player's hands in the workshop. With a mouse, press and drag, or click to pick up and click
//! again to let go. By key or controller, go from one thing to the next, pick it up,
//! and choose between its mounts on the rover. The keys come from `binds`. The mouse, B, the D-pad and
//! Escape stay put.

use super::{From, Spot, To, Workshop, glass};
use crate::binds::{self, Act, Held};
use crate::pad::Btn;
use crate::rover_view::bench::Grip;
use bevy::prelude::*;
use tango_core::game::Game;

/// How near the pointer has to come to a mount for the part to jump to it, and how
/// far it has to go before it lets go again, in dots.
const CATCH: f32 = 30.;
const LOSE: f32 = 42.;
/// A press that has gone no further than this was a click, dots.
const CLICK: f32 = 4.;

pub struct Hands<'a> {
    pub on: Held<'a>,
    /// Escape or Menu.
    pub esc: bool,
    /// How far the mouse went this frame, and the wheel.
    pub moved: Vec2,
    pub scroll: f32,
    /// Where the pointer is on the picture, from the top left corner, 0 to 1.
    pub cursor: Option<Vec2>,
    pub glass: Vec2,
    pub dt: f32,
}

impl Workshop {
    /// A frame of it. False once the player has driven away.
    pub fn hands(&mut self, game: &mut Game, h: Hands) -> bool {
        self.lens.glass = h.glass;
        let stays = self.work(game, &h);
        self.settle(game, h.dt.max(1e-4));
        stays
    }

    fn work(&mut self, game: &mut Game, h: &Hands) -> bool {
        let on = h.on;
        let (left, right) = (MouseButton::Left, MouseButton::Right);
        if h.esc || on.pad.tapped(Btn::B) || on.mouse.just_pressed(right) && self.hand.is_some() {
            if self.hand.is_none() { return false; }
            self.cancel();
            return true;
        }
        self.lens.orbit(on.pad.look() * h.dt * 3.);
        self.lens.nearer(h.scroll);
        let step = |act, button| i32::from(on.tapped(act) || on.pad.tapped(button));
        let round = i32::from(on.tapped(Act::TurnRight)) - i32::from(on.tapped(Act::TurnLeft));
        self.lens.orbit(Vec2::X * round as f32 * std::f32::consts::FRAC_PI_4);

        let was = self.pointer;
        let at = h.cursor.map(|c| (c * 2. - 1.) * Vec2::new(1., -1.));
        let (press, release) = (on.mouse.just_pressed(left), on.mouse.just_released(left));
        if let Some(at) = at && (at != was.unwrap_or(at) || h.moved != Vec2::ZERO || press || release) {
            self.pointer = Some(at);
            self.point(game, at, press, release);
        }
        if on.mouse.just_pressed(right) { self.turning = true; }
        if self.turning {
            if on.mouse.pressed(left) || on.mouse.pressed(right) {
                self.lens.orbit(h.moved * Vec2::new(-0.007, 0.007));
            } else {
                self.turning = false;
            }
        }
        // Let go of outside the window.
        if let Some(hand) = &self.hand && hand.pressed.is_some() && !on.mouse.pressed(left) && !release {
            self.drop_it(game);
        }

        let way = IVec2::new(step(Act::Right, Btn::Right) - step(Act::Left, Btn::Left), step(Act::Ahead, Btn::Up) - step(Act::Back, Btn::Down));
        if way != IVec2::ZERO {
            self.pointer = None;
            self.go(game, way.as_vec2());
        } else if on.tapped(Act::Fit) {
            self.pointer = None;
            match self.spot {
                _ if self.hand.is_some() => self.drop_it(game),
                Some(spot @ (Spot::Shelf(_) | Spot::On(_))) => _ = self.grab(game, spot, None),
                Some(spot) => self.press(game, spot),
                None => {}
            }
        } else if on.tapped(Act::Stow) {
            self.stow(game);
        } else if on.tapped(Act::Undo) {
            self.cancel();
            self.press(game, Spot::Undo);
        } else if on.tapped(Act::Mirror) {
            self.cancel();
            self.press(game, Spot::Mirror);
        } else if on.tapped(Act::Ride) {
            self.cancel();
            self.press(game, Spot::Ride);
        } else if on.tapped(Act::Pack) && let Some(hand) = &self.hand {
            // Between its mounts and the bed.
            let bed = |to: &To| matches!(to, To::Rack(_));
            let now = hand.to.as_ref().is_some_and(bed);
            let to = hand.targets.iter().map(|(to, _)| *to).find(|to| bed(to) != now);
            if to.is_some() {
                self.pointer = None;
                self.aim(game, to);
            }
        } else if on.tapped(Act::Pack) && !self.roadside && let Some(Spot::Build(n) | Spot::Forget(n)) = self.spot {
            self.press(game, Spot::Pack(n));
        } else if self.hand.is_none() && (Held { place: binds::WHEEL, ..on }).tapped(Act::Hitch) {
            // What opened it puts it away, unless the player has given it other work here.
            return false;
        }
        true
    }

    /// Whatever this is, put it away.
    fn stow(&mut self, game: &mut Game) {
        match self.spot {
            _ if self.hand.is_some() => {
                let chompy = self.hand.as_ref().is_some_and(|h| h.from == From::Chompy);
                if chompy { return self.cancel(); }
                self.aim(game, None);
                self.drop_it(game);
            }
            Some(spot @ Spot::On(Grip::Part(_) | Grip::Load(_))) => if self.grab(game, spot, None) {
                self.aim(game, None);
                self.drop_it(game);
                self.spot = self.beside();
            },
            Some(Spot::Build(n) | Spot::Pack(n)) => {
                self.press(game, Spot::Forget(n));
                if self.doubt.is_some() { self.spot = Some(Spot::Forget(n)); }
            }
            Some(Spot::Forget(n)) => self.press(game, Spot::Forget(n)),
            _ => {}
        }
    }

    /// Something else on the rover, now that what was pointed at has gone.
    fn beside(&self) -> Option<Spot> {
        let was = self.spot?;
        let Spot::On(grip) = was else { return Some(was) };
        let from = self.view.middle(grip)?;
        let off = |g: &Grip| self.view.middle(*g).map_or(f32::MAX, |p| p.distance(from));
        self.view.grips().into_iter().filter(|g| *g != grip).min_by(|a, b| off(a).total_cmp(&off(b))).map(Spot::On)
    }

    fn under(&self, game: &Game, at: Vec2) -> Option<Spot> {
        let dots = self.lens.to_dots(at).as_ivec2();
        let slip = glass::slips(self, game).into_iter().find(|(_, r)| r.x.contains(&dots.x) && r.y.contains(&dots.y));
        if let Some((spot, _)) = slip { return Some(spot); }
        if self.lens.over_shelf(at) { return self.lens.cell_under(at, self.shelf.len()).map(Spot::Shelf); }
        let (from, dir) = self.lens.sight(at);
        self.view.pick(from, dir).map(Spot::On)
    }

    fn point(&mut self, game: &mut Game, at: Vec2, press: bool, release: bool) {
        if self.turning { return; }
        if self.hand.is_some() {
            let to = self.nearest(at);
            self.aim(game, to);
            let hand = self.hand.as_mut().unwrap();
            let from = hand.pressed;
            let still = from.is_some_and(|from| self.lens.to_dots(from).distance(self.lens.to_dots(at)) < CLICK);
            if release && still {
                // Only clicked. It comes along until the next one.
                hand.pressed = None;
            } else if release && from.is_some() || press {
                self.drop_it(game);
                self.spot = self.under(game, at);
            }
            return;
        }
        let spot = self.under(game, at);
        if spot != self.spot {
            self.spot = spot;
            self.doubt = None;
            self.message.clear();
        }
        if !press { return; }
        match spot {
            Some(spot @ (Spot::Shelf(_) | Spot::On(_))) => _ = self.grab(game, spot, Some(at)),
            Some(spot) => self.press(game, spot),
            None => self.turning = true,
        }
    }

    /// The mount this close to the pointer, if there is one.
    fn nearest(&self, at: Vec2) -> Option<To> {
        let hand = self.hand.as_ref()?;
        let chompy = hand.from == From::Chompy;
        if self.lens.over_shelf(at) && !chompy { return None; }
        let eye = self.lens.eye().translation;
        let off = |(to, pose): &(To, Transform)| {
            let on_glass = self.lens.to_dots(self.lens.see(pose.translation)).distance(self.lens.to_dots(at));
            let reach = match to {
                To::Socket(_) => f32::MAX,
                // There are a good many of these, close together.
                To::Rack(_) => CATCH * 0.5,
                _ if hand.to == Some(*to) => LOSE,
                _ => CATCH,
            };
            // Of two in line, the one on this side.
            (on_glass < reach).then_some((on_glass + pose.translation.distance(eye) * 9., *to))
        };
        hand.targets.iter().filter_map(off).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, to)| to)
    }

    /// The next thing that way.
    fn go(&mut self, game: &Game, way: Vec2) {
        let dots = |at: Vec2| self.lens.to_dots(at) * Vec2::new(1., -1.);
        if let Some(hand) = &self.hand {
            let all: Vec<(To, Vec2)> = hand.targets.iter().map(|(to, at)| (*to, dots(self.lens.see(at.translation)))).collect();
            let from = all.iter().find(|(to, _)| Some(*to) == hand.to).map(|(_, at)| *at);
            // There are a lot of places on the bed, and another button goes there.
            let bed = |to: &To| matches!(to, To::Rack(_));
            let same: Vec<_> = all.iter().copied().filter(|(to, _)| bed(to) == hand.to.as_ref().is_some_and(bed)).collect();
            let to = match from {
                Some(from) => towards(&same, from, way),
                None => all.first().map(|(to, _)| *to),
            };
            if to.is_some() { self.aim(game, to); }
            return;
        }
        self.message.clear();
        self.doubt = None;
        let all: Vec<(Spot, Vec2)> = self.spots(game).into_iter().map(|(spot, at)| (spot, dots(at))).collect();
        let from = all.iter().find(|(spot, _)| Some(*spot) == self.spot).map(|(_, at)| *at);
        let Some(from) = from else {
            self.spot = all.iter().map(|(s, _)| *s).find(|s| matches!(s, Spot::Shelf(_)));
            return;
        };
        // Along the shelf, and back round to the start of it.
        if let (Some(Spot::Shelf(n)), true) = (self.spot, way.x != 0.) {
            let count = self.shelf.len() as i32;
            self.spot = Some(Spot::Shelf((n as i32 + way.x as i32).rem_euclid(count) as usize));
        } else if let Some(spot) = towards(&all, from, way) {
            self.spot = Some(spot);
        }
    }
}

/// The nearest of these that way from here. One straight ahead is nearer than one off to the side.
fn towards<T: Copy>(all: &[(T, Vec2)], from: Vec2, way: Vec2) -> Option<T> {
    let cost = |at: Vec2| {
        let to = at - from;
        let ahead = to.dot(way);
        (ahead > 2.).then_some(ahead + to.perp_dot(way).abs() * 2.)
    };
    all.iter().filter_map(|(t, at)| Some((cost(*at)?, *t))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, t)| t)
}
