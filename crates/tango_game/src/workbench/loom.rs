// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wiring what is on the rover to its supplies (`tango_core::loom`) as a
//! diagram: the parts down one side, the supplies down the other. The
//! converter and the second pack have a stud of their own on the far side,
//! for the wire that joins one supply to another. Where everything is lives
//! here, for the picture of it (`hud/loom.rs`) and the pointer alike.

use crate::Play;
use bevy::prelude::*;
use tango_core::kit::Fitting;
use tango_core::loom::{Feed, Loom, MotorLead, Wire};

/// The size of the card, and how far it stands off the edge of the screen,
/// in screen heights.
pub const CARD: Vec2 = Vec2::new(0.6, 0.94);
const MARGIN: f32 = 0.02;
/// From one part to the next down the card, in screen heights.
const PITCH: f32 = 0.07;
/// Half the size of a supply's case.
pub const SUPPLY: Vec2 = Vec2::new(0.088, 0.062);
/// How far round a stud the pointer still means it.
const STUD: f32 = 0.022;

/// What the pointer can be on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
    Wire(Wire),
    Feed(Feed),
    Motor(MotorLead),
}

/// Where the diagram is, in screen heights from the centre, down positive.
#[derive(Clone, Copy)]
pub struct Board {
    pub corner: Vec2,
}

impl Board {
    /// The left end of a part's row. A supply has its stud and no row.
    pub fn row(&self, wire: Wire) -> Vec2 {
        self.corner + Vec2::new(0.02, 0.17 + wire as usize as f32 * PITCH)
    }

    pub fn supply(&self, feed: Feed) -> Vec2 {
        self.corner + Vec2::new(CARD.x - 0.165, 0.18 + feed as usize as f32 * 0.176)
    }

    /// Where a wire comes out of what it belongs to.
    pub fn stud(&self, wire: Wire) -> Vec2 {
        match wire {
            Wire::Converter => self.supply(Feed::Converter) + SUPPLY * Vec2::new(1.0, 0.45),
            Wire::Pack => self.supply(Feed::Pack) + SUPPLY * Vec2::new(1.0, 0.45),
            _ => self.row(wire) + Vec2::new(0.2, 0.0),
        }
    }

    /// Where it goes in: parts on the near side of a supply, one under
    /// another, and the wire of another supply on the far side.
    pub fn socket(&self, wire: Wire, feed: Feed) -> Vec2 {
        let at = self.supply(feed);
        if wire.supplies() {
            return at + SUPPLY * Vec2::new(1.0, if wire == Wire::Converter { -0.3 } else { -0.7 });
        }
        at + Vec2::new(-SUPPLY.x, (wire as usize as f32 - 3.0) * 0.018)
    }

    pub fn motor(&self, lead: MotorLead) -> Vec2 {
        self.corner + Vec2::new(0.285 + lead as usize as f32 * 0.115, 0.63)
    }

    /// What is under the pointer. With a wire in hand only a supply will do.
    pub fn tip(&self, cursor: Vec2, holding: bool) -> Option<End> {
        let feed = Feed::ALL.into_iter().find(|f| (cursor - self.supply(*f)).abs().cmple(SUPPLY + 0.008).all()).map(End::Feed);
        if holding {
            return feed;
        }
        for lead in MotorLead::ALL {
            if (cursor - self.motor(lead)).abs().cmple(Vec2::new(0.056, 0.024)).all() {
                return Some(End::Motor(lead));
            }
        }
        let on = |w: &Wire| {
            let d = cursor - self.row(*w);
            if w.supplies() { cursor.distance(self.stud(*w)) < STUD } else { d.y.abs() < PITCH * 0.5 && (-0.01..0.225).contains(&d.x) }
        };
        Wire::ALL.into_iter().find(on).map(End::Wire).or(feed)
    }
}

impl Play {
    /// The wiring diagram is up.
    pub fn wiring(&self) -> bool {
        self.bench.is_some() && matches!(self.hand.angle, super::Angle::Supplies)
    }

    /// There is a wire in hand.
    pub fn wire_held(&self) -> bool {
        self.hand.strand.is_some()
    }

    /// Leave the wire in hand as it was. False if there was none.
    pub fn wire_drop(&mut self) -> bool {
        self.hand.strand.take().is_some()
    }

    pub fn board(&self) -> Board {
        // Nothing has been drawn yet in the first frame.
        let aspect = if self.hand.aspect > 0.0 { self.hand.aspect } else { 1.6 };
        Board { corner: Vec2::new(aspect * 0.5 - MARGIN - CARD.x, -CARD.y * 0.5) }
    }

    pub fn loom_tip(&self) -> Option<End> {
        self.board().tip(self.hand.cursor, self.hand.strand.is_some()).filter(|_| self.hand.pointing)
    }

    /// The keys: down the wires of what is on the rover, or up them.
    pub fn wiring_step(&mut self, by: i32) {
        let on: Vec<Wire> = Wire::ALL.into_iter().filter(|w| self.game.wire_live(*w)).collect();
        let at = if self.hand.motor_focus { on.len() } else { on.iter().position(|w| *w == self.hand.tail).unwrap_or(0) };
        let next = (at as i32 + by).rem_euclid(on.len() as i32 + 1) as usize;
        self.hand.motor_focus = next == on.len();
        if let Some(&wire) = on.get(next) {
            self.hand.tail = wire;
        }
        (self.hand.pointing, self.hand.strand) = (false, None);
    }

    /// The keys: this wire to the next supply that will have it, round by
    /// way of none at all.
    pub fn wiring_move(&mut self, by: i32) {
        let wire = self.hand.tail;
        (self.hand.pointing, self.hand.strand) = (false, None);
        if self.hand.motor_focus {
            let routes = MotorLead::ALL;
            let next = (self.game.kit.loom.motor as i32 + by).rem_euclid(routes.len() as i32);
            self.put_motor(routes[next as usize]);
            return;
        }
        let mut stops = vec![None];
        stops.extend(Feed::ALL.into_iter().filter(|f| Loom::clash(wire, *f).is_none() && self.feed_there(*f)).map(Some));
        let now = self.game.kit.loom.feed(wire);
        let at = stops.iter().position(|s| *s == now).unwrap_or(0) as i32;
        self.loom_put(wire, stops[(at + by).rem_euclid(stops.len() as i32) as usize]);
    }

    fn put_motor(&mut self, lead: MotorLead) {
        self.hand.motor_focus = true;
        if let Err(why) = self.game.route_motor(lead) {
            self.say(why);
        }
    }

    fn feed_there(&self, feed: Feed) -> bool {
        feed != Feed::Pack || self.game.kit.has(Fitting::Pack)
    }

    /// Pick up the wire pointed at, or put down the end of the one in hand.
    /// Put down on nothing, it is left off.
    pub(super) fn wiring_click(&mut self) {
        match (self.hand.strand, self.loom_tip()) {
            // One that will not go there stays in hand.
            (Some(wire), Some(End::Feed(feed))) => {
                if self.loom_put(wire, Some(feed)) {
                    self.hand.strand = None;
                }
            }
            (Some(wire), _) => {
                self.hand.strand = None;
                // Clicked back where it came from, nothing has changed.
                if self.board().tip(self.hand.cursor, false) != Some(End::Wire(wire)) {
                    self.loom_put(wire, None);
                }
            }
            (None, Some(End::Motor(lead))) => self.put_motor(lead),
            (None, Some(End::Wire(wire))) => {
                self.hand.motor_focus = false;
                self.hand.tail = wire;
                self.hand.strand = Some(wire).filter(|w| self.game.wire_live(*w));
            }
            (None, _) => {}
        }
    }

    pub fn loom_put(&mut self, wire: Wire, feed: Option<Feed>) -> bool {
        let done = if !self.game.wire_live(wire) {
            Err("NOT ON THE ROVER  bolt it on first")
        } else if feed.is_some_and(|f| !self.feed_there(f)) {
            Err("NO SECOND PACK ON THE ROVER  bolt one on first")
        } else {
            self.game.feed(wire, feed)
        };
        done.map_err(|why| self.say(why)).is_ok()
    }

    /// Where on the rover a wire starts.
    pub fn wire_place(&self, wire: Wire) -> Vec3 {
        let spec = &self.game.rover.spec;
        let (at, rot) = self.game.shown_rover();
        let part = |f: Fitting| f.room(spec).0;
        at + rot * match wire {
            Wire::Camera => part(Fitting::Screen),
            Wire::Lamps => part(Fitting::Lamps),
            Wire::Blower => part(Fitting::Blower),
            Wire::Pump => part(Fitting::Pump),
            Wire::Winch => part(Fitting::Winch),
            Wire::Converter => crate::loom_view::converter(spec),
            Wire::Generator => part(Fitting::Generator),
            Wire::Pack => part(Fitting::Pack),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stringing() -> Play {
        let mut play = Play::fresh(42);
        for _ in 0..90 {
            play.game.tick(&Default::default(), 1.0 / 60.0);
        }
        play.toggle_bench();
        while !play.wiring() {
            play.hand.change_view();
        }
        play
    }

    fn click(play: &mut Play, at: Vec2) {
        play.bench_point(at);
        play.bench_click();
    }

    #[test]
    fn a_part_is_wired_to_a_supply_with_two_clicks() {
        let mut play = stringing();
        let b = play.board();
        click(&mut play, b.stud(Wire::Lamps));
        assert_eq!(play.hand.strand, Some(Wire::Lamps));
        click(&mut play, b.supply(Feed::Battery));
        assert_eq!((play.hand.strand, play.game.kit.loom.feed(Wire::Lamps)), (None, Some(Feed::Battery)));
        // There is no pack to wire it to, and it stays in hand.
        click(&mut play, b.stud(Wire::Lamps));
        click(&mut play, b.supply(Feed::Pack));
        assert_eq!((play.hand.strand, play.game.kit.loom.feed(Wire::Lamps)), (Some(Wire::Lamps), Some(Feed::Battery)));
        // Back on its own stud changes nothing, and let go of it is off.
        click(&mut play, b.stud(Wire::Lamps));
        assert_eq!(play.game.kit.loom.feed(Wire::Lamps), Some(Feed::Battery));
        click(&mut play, b.stud(Wire::Lamps));
        click(&mut play, b.corner - Vec2::splat(0.1));
        assert_eq!((play.hand.strand, play.game.kit.loom.feed(Wire::Lamps)), (None, None));
    }

    #[test]
    fn a_second_pack_is_split_off_and_given_the_converter() {
        let mut play = stringing();
        play.game.fit(Fitting::Pack);
        let b = play.board();
        click(&mut play, b.stud(Wire::Pack));
        click(&mut play, b.corner - Vec2::splat(0.1));
        click(&mut play, b.stud(Wire::Converter));
        click(&mut play, b.supply(Feed::Pack));
        assert!(play.game.rover.spec.pack_apart());
        assert_eq!(play.game.rover.bus(Wire::Camera), Some(tango_core::loom::Bus::Apart));
    }

    #[test]
    fn the_keys_go_round_the_supplies_of_what_is_on_the_rover() {
        let mut play = stringing();
        assert_eq!(play.hand.tail, Wire::Camera);
        play.wiring_step(1);
        assert_eq!(play.hand.tail, Wire::Lamps);
        play.wiring_move(1);
        assert_eq!(play.game.kit.loom.feed(Wire::Lamps), None, "with no pack, off comes after the converter");
        play.wiring_move(1);
        assert_eq!(play.game.kit.loom.feed(Wire::Lamps), Some(Feed::Battery));
        // Nothing to wire on the winch, blower or pump that are not there.
        play.wiring_step(1);
        assert_eq!(play.hand.tail, Wire::Converter);
    }

    #[test]
    fn selecting_a_motor_route_does_not_move_a_power_wire() {
        let mut play = stringing();
        let board = play.board();
        let mut expected = play.game.kit.loom;
        for lead in MotorLead::ALL {
            click(&mut play, board.motor(lead));
            expected.motor = lead;
            assert_eq!(play.game.rover.spec.loom, expected);
            assert!(!play.wire_held());
        }
    }

    #[test]
    fn nothing_on_the_board_is_on_top_of_anything_else() {
        let b = stringing().board();
        for wire in Wire::ALL {
            assert_eq!(b.tip(b.stud(wire), false), Some(End::Wire(wire)));
        }
        for feed in Feed::ALL {
            assert_eq!((b.tip(b.supply(feed), false), b.tip(b.supply(feed), true)), (Some(End::Feed(feed)), Some(End::Feed(feed))));
        }
    }
}
