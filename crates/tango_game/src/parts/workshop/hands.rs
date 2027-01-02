// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Click to select, drag to move. The controller locks focus before picking up a part.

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
            self.pending = None;
            if self.hand.is_some() {
                self.cancel();
            } else if self.selected {
                self.selected = false;
                self.message.clear();
            } else {
                return false;
            }
            return true;
        }
        self.lens.orbit(on.pad.look() * h.dt * 3.);
        self.lens.nearer(h.scroll);
        // One jump per tilt. Require a return towards neutral before another.
        let stick = on.pad.walk() * Vec2::new(1., -1.);
        let tilt = !self.stick_held && stick.length() >= 0.5;
        self.stick_held = tilt || self.stick_held && stick.length() > 0.25;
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
        if !on.mouse.pressed(left) {
            self.pending = None;
            if self.hand.as_ref().is_some_and(|hand| hand.dragging) {
                self.cancel(); // Released outside the window.
            }
        }

        let axis = |a: bool, b: bool| f32::from(a) - f32::from(b);
        let keys = Vec2::new(axis(on.tapped(Act::Right), on.tapped(Act::Left)), axis(on.tapped(Act::Ahead), on.tapped(Act::Back)));
        let pad = Vec2::new(axis(on.pad.tapped(Btn::Right), on.pad.tapped(Btn::Left)), axis(on.pad.tapped(Btn::Up), on.pad.tapped(Btn::Down)));
        let way = if tilt {
            if stick.x.abs() > stick.y.abs() { Vec2::X * stick.x.signum() } else { Vec2::Y * stick.y.signum() }
        } else if pad != Vec2::ZERO { pad } else { keys };
        if on.tapped(Act::SwitchSide) && self.hand.is_none() {
            self.switch_side(game);
        } else if on.tapped(Act::Fit) {
            self.pointer = None;
            self.pending = None;
            match self.spot {
                _ if self.hand.is_some() => self.drop_it(game),
                Some(spot @ (Spot::Shelf(_) | Spot::On(_))) => {
                    let pick_up = self.selected || on.key_tapped(Act::Fit);
                    self.selected = true;
                    self.message.clear();
                    if pick_up { self.grab(game, spot, false); }
                }
                Some(spot) => self.press(game, spot),
                None => self.switch_side(game),
            }
        } else if on.tapped(Act::Stow) && self.hand.is_none() {
            self.pending = None;
            self.stow(game);
        } else if way != Vec2::ZERO && (!self.selected || self.hand.is_some()) {
            self.pointer = None;
            self.go(game, way, tilt || pad != Vec2::ZERO);
        } else if on.tapped(Act::Undo) {
            self.cancel();
            self.selected = false;
            self.pending = None;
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
            Some(spot @ Spot::On(grip @ (Grip::Part(_) | Grip::Load(_)))) => {
                let from = self.view.middle(grip);
                if self.grab(game, spot, false) {
                    self.aim(game, None);
                    self.drop_it(game);
                    if self.stale {
                        self.set(game, game.current_build());
                        self.spot = from.and_then(|at| self.beside(at));
                    }
                }
            }
            Some(Spot::Build(n) | Spot::Pack(n)) => {
                self.press(game, Spot::Forget(n));
                if self.doubt.is_some() { self.spot = Some(Spot::Forget(n)); }
            }
            Some(Spot::Forget(n)) => self.press(game, Spot::Forget(n)),
            _ => {}
        }
    }

    /// Something else on the rover, now that what was pointed at has gone.
    fn beside(&self, from: Vec3) -> Option<Spot> {
        let off = |g: &Grip| self.view.middle(*g).map_or(f32::MAX, |p| p.distance(from));
        self.view.grips().into_iter().min_by(|a, b| off(a).total_cmp(&off(b))).map(Spot::On)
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
        if let Some(start) = self.pending {
            // Only movement while held can start a drag. A release may arrive
            // with the pointer already on its way to the next part.
            if release { self.pending = None; return; }
            if self.lens.to_dots(start).distance(self.lens.to_dots(at)) < CLICK { return; }
            self.pending = None;
            if let Some(spot) = self.spot { self.grab(game, spot, true); }
        }
        if let Some(hand) = &self.hand {
            let drop = if hand.dragging { release } else { press };
            self.aim(game, self.nearest(at));
            if drop {
                self.drop_it(game);
                self.spot = self.under(game, at);
            }
            return;
        }
        if self.selected && !press { return; }
        let spot = self.under(game, at);
        if spot != self.spot {
            self.spot = spot;
            self.doubt = None;
            self.message.clear();
        }
        if !press { return; }
        self.selected = matches!(spot, Some(Spot::Shelf(_) | Spot::On(_)));
        match spot {
            _ if self.selected => self.pending = Some(at),
            Some(spot) => self.press(game, spot),
            None => self.turning = true,
        }
    }

    fn switch_side(&mut self, game: &Game) {
        self.pointer = None;
        self.pending = None;
        self.selected = false;
        self.doubt = None;
        self.message.clear();
        if let Some(Spot::On(grip)) = self.spot {
            self.last_rover = Some(grip);
            self.spot = self.shelf.get(self.last_shelf).map(|_| Spot::Shelf(self.last_shelf))
                .or_else(|| glass::slips(self, game).first().map(|(spot, _)| *spot));
        } else {
            if let Some(Spot::Shelf(n)) = self.spot { self.last_shelf = n; }
            // A saved-build preview can show parts that aren't installed.
            if self.shown != game.current_build() { self.set(game, game.current_build()); }
            let first = || {
                let (from, dir) = self.lens.sight(Vec2::ZERO);
                self.view.pick(from, dir).or_else(|| self.view.grips().into_iter().next())
            };
            self.spot = self.last_rover.filter(|g| self.view.middle(*g).is_some()).or_else(first).map(Spot::On);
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
    fn go(&mut self, game: &Game, way: Vec2, by_pad: bool) {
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
        let all: Vec<(Spot, Vec2)> = self.spots(game).into_iter()
            .filter(|(spot, _)| !by_pad || matches!(spot, Spot::On(_)) == matches!(self.spot, Some(Spot::On(_))))
            .map(|(spot, at)| (spot, dots(at))).collect();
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
