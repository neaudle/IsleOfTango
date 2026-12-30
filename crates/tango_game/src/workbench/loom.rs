// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wiring what is on the rover (`tango_core::loom`) as one diagram in two
//! layers: what feeds each part, and which sensor (`tango_core::sense`) each
//! reader is on. In both the parts are down one side and what they are wired
//! to down the other. The converter and the second pack have a stud of their
//! own on the far side, for the wire that joins one supply to another. Where
//! everything is lives here, for the picture of it (`hud/loom.rs`) and the
//! pointer alike.

use crate::Play;
use bevy::prelude::*;
use tango_core::kit::Fitting;
use tango_core::loom::{Feed, Loom, MotorLead, Wire};
use tango_core::sense::{Input, Lead, Sense};

/// The size of the card, and how far it stands off the edge of the screen,
/// in screen heights.
pub const CARD: Vec2 = Vec2::new(0.6, 0.94);
const MARGIN: f32 = 0.02;
/// From one part to the next down the card, in screen heights.
const PITCH: f32 = 0.066;
const INPUT_PITCH: f32 = 0.054;
/// Half the size of a supply's case, and of a sensor's.
pub const SUPPLY: Vec2 = Vec2::new(0.088, 0.062);
pub const SENSOR: Vec2 = Vec2::new(0.088, 0.0235);
/// Half the size of a button across the top, or of a motor route.
pub const BUTTON: Vec2 = Vec2::new(0.09, 0.018);
pub const ROUTE: Vec2 = Vec2::new(0.048, 0.02);
/// How far round a stud the pointer still means it.
const STUD: f32 = 0.022;
/// How many changes can be taken back.
const KEPT: usize = 40;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Layer {
    #[default]
    Power,
    Signals,
}

impl Layer {
    pub const ALL: [Layer; 2] = [Layer::Power, Layer::Signals];

    pub fn name(self) -> &'static str {
        match self {
            Layer::Power => "POWER + DRIVE",
            Layer::Signals => "SIGNALS",
        }
    }
}

/// Something done to all of the wiring at once, on both layers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deed {
    Auto,
    Clear,
    Undo,
}

impl Deed {
    pub const ALL: [Deed; 3] = [Deed::Auto, Deed::Clear, Deed::Undo];

    pub fn name(self) -> &'static str {
        match self {
            Deed::Auto => "AUTO-WIRE",
            Deed::Clear => "CLEAR ALL",
            Deed::Undo => "UNDO",
        }
    }

    pub fn does(self) -> &'static str {
        match self {
            Deed::Auto => "Wires everything on the rover, power and signals, the way the depot does.",
            Deed::Clear => "Pulls every wire off, power and signals. The rover will not drive until the motor command is wired.",
            Deed::Undo => "Puts the wiring back as it was before the last change made here.",
        }
    }
}

/// What the pointer can be on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
    Wire(Wire),
    Feed(Feed),
    Motor(MotorLead),
    Input(Input),
    Sense(Sense),
    Layer(Layer),
    Deed(Deed),
}

impl Default for End {
    fn default() -> Self {
        End::Wire(Wire::default())
    }
}

/// Where the diagram is, in screen heights from the centre, down positive.
#[derive(Clone, Copy)]
pub struct Board {
    pub corner: Vec2,
    pub layer: Layer,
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
        self.corner + Vec2::new(0.215 + lead as usize as f32 * 0.105, 0.63)
    }

    /// The left end of the row of something that reads, and its stud.
    pub fn reader(&self, input: Input) -> Vec2 {
        self.corner + Vec2::new(0.02, 0.157 + input as usize as f32 * INPUT_PITCH)
    }

    pub fn reader_stud(&self, input: Input) -> Vec2 {
        self.reader(input) + Vec2::new(0.2, 0.0)
    }

    pub fn sensor(&self, sense: Sense) -> Vec2 {
        self.corner + Vec2::new(CARD.x - 0.115, 0.157 + sense as usize as f32 * 0.054)
    }

    pub fn tab(&self, layer: Layer) -> Vec2 {
        self.corner + Vec2::new(0.11 + layer as usize as f32 * 0.19, 0.034)
    }

    pub fn deed(&self, deed: Deed) -> Vec2 {
        self.corner + Vec2::new(0.11 + deed as usize as f32 * 0.19, 0.082)
    }

    /// What is under the pointer. With a wire in hand only something to put
    /// it on will do.
    pub fn tip(&self, cursor: Vec2, holding: bool) -> Option<End> {
        let within = |at: Vec2, half: Vec2| (cursor - at).abs().cmple(half).all();
        let along = |at: Vec2, pitch: f32| (cursor.y - at.y).abs() < pitch * 0.5 && (-0.01..0.225).contains(&(cursor.x - at.x));
        let end = match self.layer {
            Layer::Power => Feed::ALL.into_iter().find(|f| within(self.supply(*f), SUPPLY + 0.008)).map(End::Feed),
            Layer::Signals => Sense::ALL.into_iter().find(|s| within(self.sensor(*s), SENSOR + 0.003)).map(End::Sense),
        };
        if holding {
            return end;
        }
        let part = || match self.layer {
            Layer::Power => {
                let on = |w: &Wire| if w.supplies() { cursor.distance(self.stud(*w)) < STUD } else { along(self.row(*w), PITCH) };
                let route = || MotorLead::ALL.into_iter().find(|l| within(self.motor(*l), ROUTE + 0.003)).map(End::Motor);
                Wire::ALL.into_iter().find(on).map(End::Wire).or_else(route)
            }
            Layer::Signals => Input::ALL.into_iter().find(|i| along(self.reader(*i), INPUT_PITCH)).map(End::Input),
        };
        Layer::ALL.into_iter().find(|l| within(self.tab(*l), BUTTON)).map(End::Layer)
            .or_else(|| Deed::ALL.into_iter().find(|d| within(self.deed(*d), BUTTON)).map(End::Deed))
            .or_else(part).or(end)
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
        Board { corner: Vec2::new(aspect * 0.5 - MARGIN - CARD.x, -CARD.y * 0.5), layer: self.hand.layer }
    }

    pub fn loom_tip(&self) -> Option<End> {
        self.board().tip(self.hand.cursor, self.hand.strand.is_some()).filter(|_| self.hand.pointing)
    }

    /// What there is to choose on this layer, from the top down. The buttons
    /// across the top are one row of it.
    fn wiring_rows(&self) -> Vec<End> {
        let game = &self.game;
        let mut rows = vec![End::Deed(Deed::Auto)];
        match self.hand.layer {
            Layer::Power => {
                rows.extend(Wire::ALL.into_iter().filter(|w| game.wire_live(*w)).map(End::Wire));
                rows.push(End::Motor(game.kit.loom.motor));
            }
            Layer::Signals => rows.extend(Input::ALL.into_iter().filter(|i| i.fitted(&game.rover.spec)).map(End::Input)),
        }
        rows
    }

    /// The keys: down the rows, or up them.
    pub fn wiring_step(&mut self, by: i32) {
        let rows = self.wiring_rows();
        let same = |r: &End| *r == self.hand.focus || matches!((r, self.hand.focus), (End::Deed(_), End::Deed(_)) | (End::Motor(_), End::Motor(_)));
        let at = rows.iter().position(same).unwrap_or(1);
        self.hand.focus = rows[(at as i32 + by).rem_euclid(rows.len() as i32) as usize];
        (self.hand.pointing, self.hand.strand) = (false, None);
    }

    /// The other layer of the diagram, with the first thing on it chosen.
    pub fn wiring_layer(&mut self, layer: Layer) {
        self.hand.layer = layer;
        self.hand.focus = self.wiring_rows()[1];
        (self.hand.pointing, self.hand.strand) = (false, None);
    }

    pub fn wiring_turn_over(&mut self) {
        self.wiring_layer(if self.hand.layer == Layer::Power { Layer::Signals } else { Layer::Power });
    }

    /// The keys: this wire to the next place that will have it, round by way
    /// of none at all, or along the buttons at the top.
    pub fn wiring_move(&mut self, by: i32) {
        (self.hand.pointing, self.hand.strand) = (false, None);
        let next = |at: Option<usize>, of: usize| (at.unwrap_or(0) as i32 + by).rem_euclid(of as i32) as usize;
        let loom = self.game.kit.loom;
        match self.hand.focus {
            End::Deed(deed) => self.hand.focus = End::Deed(Deed::ALL[next(Some(deed as usize), Deed::ALL.len())]),
            End::Motor(_) => self.put_motor(MotorLead::ALL[next(Some(loom.motor as usize), MotorLead::ALL.len())]),
            End::Input(input) => {
                let spec = &self.game.rover.spec;
                let stops: Vec<_> = [None].into_iter().chain(Sense::ALL.into_iter().filter(|s| s.fitted(spec)).map(Some)).collect();
                let at = stops.iter().position(|s| *s == spec.source(input));
                self.lead_put(input, stops[next(at, stops.len())]);
            }
            End::Wire(wire) => {
                let fits = |f: &Feed| Loom::clash(wire, *f).is_none() && self.feed_there(*f);
                let stops: Vec<_> = [None].into_iter().chain(Feed::ALL.into_iter().filter(fits).map(Some)).collect();
                let at = stops.iter().position(|s| *s == loom.feed(wire));
                self.loom_put(wire, stops[next(at, stops.len())]);
            }
            _ => {}
        }
    }

    /// The confirm key: press the button chosen, or move the wire on.
    pub fn wiring_press(&mut self) {
        match self.hand.focus {
            End::Deed(deed) => self.wiring_deed(deed),
            _ => self.wiring_move(1),
        }
    }

    pub fn wiring_deed(&mut self, deed: Deed) {
        self.hand.strand = None;
        self.hand.focus = End::Deed(deed);
        match deed {
            Deed::Auto => _ = self.rewire(Loom::default()),
            Deed::Clear => _ = self.rewire(Loom::bare()),
            Deed::Undo => match self.hand.before.pop() {
                None => self.say("NOTHING TO UNDO"),
                Some(loom) => if let Err(why) = self.game.rewire(loom) {
                    self.hand.before.push(loom);
                    self.say(why);
                },
            },
        }
    }

    /// Every change to the wiring goes through here, so it can be taken back.
    fn rewire(&mut self, loom: Loom) -> bool {
        let was = self.game.kit.loom;
        if was == loom {
            return true;
        }
        if let Err(why) = self.game.rewire(loom) {
            self.say(why);
            return false;
        }
        if self.hand.before.len() == KEPT {
            self.hand.before.remove(0);
        }
        self.hand.before.push(was);
        true
    }

    fn put_motor(&mut self, lead: MotorLead) {
        self.hand.focus = End::Motor(lead);
        let mut loom = self.game.kit.loom;
        loom.motor = lead;
        self.rewire(loom);
    }

    fn feed_there(&self, feed: Feed) -> bool {
        feed != Feed::Pack || self.game.kit.has(Fitting::Pack)
    }

    /// Pick up the wire pointed at, or put down the end of the one in hand.
    /// Put down on nothing, it is left off.
    pub(super) fn wiring_click(&mut self) {
        let Some(held) = self.hand.strand else {
            match self.loom_tip() {
                Some(End::Motor(lead)) => self.put_motor(lead),
                Some(End::Layer(layer)) => self.wiring_layer(layer),
                Some(End::Deed(deed)) => self.wiring_deed(deed),
                Some(end @ End::Wire(wire)) => {
                    self.hand.focus = end;
                    self.hand.strand = Some(end).filter(|_| self.game.wire_live(wire));
                }
                Some(end @ End::Input(input)) => {
                    self.hand.focus = end;
                    self.hand.strand = Some(end).filter(|_| input.fitted(&self.game.rover.spec));
                }
                _ => {}
            }
            return;
        };
        let done = match (held, self.loom_tip()) {
            (End::Wire(wire), Some(End::Feed(feed))) => self.loom_put(wire, Some(feed)),
            (End::Input(input), Some(End::Sense(sense))) => self.lead_put(input, Some(sense)),
            // Clicked back where it came from, nothing has changed.
            _ if self.board().tip(self.hand.cursor, false) == Some(held) => true,
            (End::Wire(wire), _) => self.loom_put(wire, None),
            (End::Input(input), _) => self.lead_put(input, None),
            _ => true,
        };
        // One that will not go there stays in hand.
        if done {
            self.hand.strand = None;
        }
    }

    fn loom_put(&mut self, wire: Wire, feed: Option<Feed>) -> bool {
        let mut loom = self.game.kit.loom;
        let fits = if !self.game.wire_live(wire) {
            Err("NOT ON THE ROVER  bolt it on first")
        } else if feed.is_some_and(|f| !self.feed_there(f)) {
            Err("NO SECOND PACK ON THE ROVER  bolt one on first")
        } else {
            loom.wire(wire, feed)
        };
        match fits {
            Ok(()) => self.rewire(loom),
            Err(why) => {
                self.say(why);
                false
            }
        }
    }

    fn lead_put(&mut self, input: Input, sense: Option<Sense>) -> bool {
        if !input.fitted(&self.game.rover.spec) {
            return false;
        }
        if sense.is_some_and(|s| !s.fitted(&self.game.rover.spec)) {
            self.say("THAT SENSOR IS NOT ON THE ROVER");
            return false;
        }
        let mut loom = self.game.kit.loom;
        loom.connect(input, sense.map_or(Lead::Off, Lead::On));
        self.rewire(loom)
    }

    /// Where on the rover a wire starts.
    pub fn wire_place(&self, wire: Wire) -> Vec3 {
        let spec = &self.game.rover.spec;
        let (at, rot) = self.game.shown_rover();
        let part = |f: Fitting| f.room(spec).0;
        at + rot * match wire {
            Wire::Camera => spec.lens(),
            Wire::Lamps => part(Fitting::Lamps),
            Wire::Blower => part(Fitting::Blower),
            Wire::Pump => part(Fitting::Pump),
            Wire::Winch => part(Fitting::Winch),
            Wire::Converter => crate::loom_view::converter(spec),
            Wire::Washer => part(Fitting::Washer),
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
        assert_eq!(play.hand.strand, Some(End::Wire(Wire::Lamps)));
        click(&mut play, b.supply(Feed::Battery));
        assert_eq!((play.hand.strand, play.game.kit.loom.feed(Wire::Lamps)), (None, Some(Feed::Battery)));
        // There is no pack to wire it to, and it stays in hand.
        click(&mut play, b.stud(Wire::Lamps));
        click(&mut play, b.supply(Feed::Pack));
        assert_eq!((play.hand.strand, play.game.kit.loom.feed(Wire::Lamps)), (Some(End::Wire(Wire::Lamps)), Some(Feed::Battery)));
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
        assert_eq!(play.hand.focus, End::Wire(Wire::Camera));
        play.wiring_step(1);
        assert_eq!(play.hand.focus, End::Wire(Wire::Lamps));
        play.wiring_move(1);
        assert_eq!(play.game.kit.loom.feed(Wire::Lamps), None, "with no pack, off comes after the converter");
        play.wiring_move(1);
        assert_eq!(play.game.kit.loom.feed(Wire::Lamps), Some(Feed::Battery));
        // Nothing to wire on the winch, blower or pump that are not there.
        play.wiring_step(1);
        assert_eq!(play.hand.focus, End::Wire(Wire::Converter));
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
    fn a_window_is_put_on_another_sensor_with_two_clicks_or_the_keys() {
        let mut play = stringing();
        let tab = play.board().tab(Layer::Signals);
        click(&mut play, tab);
        let b = play.board();
        click(&mut play, b.reader_stud(Input::Heat));
        click(&mut play, b.sensor(Sense::Volts));
        assert_eq!((play.hand.strand, play.game.rover.spec.source(Input::Heat)), (None, Some(Sense::Volts)));
        // There is no gauge on this rover, so it stays in hand.
        click(&mut play, b.reader_stud(Input::Heat));
        click(&mut play, b.sensor(Sense::Tyres));
        assert_eq!((play.hand.strand, play.game.rover.spec.source(Input::Heat)), (Some(End::Input(Input::Heat)), Some(Sense::Volts)));
        assert!(play.wire_drop());
        // Volts, and on past it to the drive's own heat.
        play.wiring_move(1);
        assert_eq!(play.game.rover.spec.source(Input::Heat), Some(Sense::Heat));
        // With no blower there is no thermostat to come to.
        for _ in 0..Input::ALL.len() {
            play.wiring_step(1);
            assert_ne!(play.hand.focus, End::Input(Input::Thermostat));
        }
    }

    #[test]
    fn clearing_all_of_it_is_taken_back_with_one_press() {
        let mut play = stringing();
        let depot = play.game.kit.loom;
        play.wiring_move(1);
        let mine = play.game.kit.loom;
        assert_ne!(mine, depot);
        // Up to the buttons, along to the second and press it.
        play.wiring_step(-1);
        play.wiring_move(1);
        play.wiring_press();
        assert_eq!(play.game.kit.loom, Loom::bare());
        play.wiring_move(1);
        play.wiring_press();
        assert_eq!(play.game.rover.spec.loom, mine);
        play.wiring_press();
        play.wiring_press();
        assert_eq!(play.game.kit.loom, depot, "and there is no more to undo");
        let b = play.board();
        click(&mut play, b.deed(Deed::Clear));
        click(&mut play, b.deed(Deed::Auto));
        assert_eq!(play.game.kit.loom, Loom::default());
        click(&mut play, b.deed(Deed::Undo));
        assert_eq!(play.game.kit.loom, Loom::bare());
    }

    #[test]
    fn nothing_on_the_board_is_on_top_of_anything_else() {
        let mut b = stringing().board();
        let buttons = |b: Board| {
            Layer::ALL.into_iter().all(|l| b.tip(b.tab(l), false) == Some(End::Layer(l))) && Deed::ALL.into_iter().all(|d| b.tip(b.deed(d), false) == Some(End::Deed(d)))
        };
        assert!(buttons(b));
        for wire in Wire::ALL {
            assert_eq!(b.tip(b.stud(wire), false), Some(End::Wire(wire)));
        }
        for feed in Feed::ALL {
            assert_eq!((b.tip(b.supply(feed), false), b.tip(b.supply(feed), true)), (Some(End::Feed(feed)), Some(End::Feed(feed))));
        }
        for lead in MotorLead::ALL {
            assert_eq!(b.tip(b.motor(lead), false), Some(End::Motor(lead)));
        }
        b.layer = Layer::Signals;
        assert!(buttons(b));
        for input in Input::ALL {
            assert_eq!(b.tip(b.reader_stud(input), false), Some(End::Input(input)));
        }
        for sense in Sense::ALL {
            assert_eq!((b.tip(b.sensor(sense), false), b.tip(b.sensor(sense), true)), (Some(End::Sense(sense)), Some(End::Sense(sense))));
        }
    }
}
