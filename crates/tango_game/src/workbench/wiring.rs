// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wiring the driver's panel (`tango_core::panel`) as a diagram: pick up the
//! wire of something on the rover and put its end in a hole of the panel, or
//! on a relay, which has a dial to turn as well.
//! Where everything in the diagram is lives here, so that the picture of it
//! (`hud/wiring.rs`) and the pointer always agree.

use crate::Play;
use bevy::prelude::*;
use tango_core::kit::Fitting;
use tango_core::panel::{HOLES, Lead};

/// The card the diagram is on, in screen heights.
pub const CARD: Vec2 = Vec2::new(0.6, 0.94);
const MARGIN: f32 = 0.02;
/// From one lead to the next down the card.
const PITCH: f32 = 0.033;
/// Half the size of a hole's plate.
pub const PLATE: Vec2 = Vec2::new(0.052, 0.054);
/// And of a relay's.
pub const COIL: Vec2 = Vec2::new(0.068, 0.056);

/// What the pointer can be on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tip {
    Lead(Lead),
    Hole(usize),
    Relay(usize, Knob),
}

/// What there is to get hold of on a relay.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Knob {
    /// The wire from what it goes by.
    Sense,
    /// Over the mark, or under it.
    Way,
    /// Where the mark is.
    Dial,
    /// The wires to what it throws.
    Works,
}

/// The ones the keys go to, down the card after the leads.
const KNOBS: [Knob; 3] = [Knob::Sense, Knob::Way, Knob::Dial];

/// Where the wire of something that can be switched ends.
#[derive(Clone, Copy, PartialEq)]
enum Jack {
    Off,
    Hole(usize),
    Relay(usize),
}

/// Where the diagram is, in screen heights from the centre, down positive.
#[derive(Clone, Copy)]
pub struct Diagram {
    pub corner: Vec2,
}

impl Diagram {
    /// For a screen this many times as wide as it is high.
    pub fn new(aspect: f32) -> Diagram {
        Diagram { corner: Vec2::new(aspect * 0.5 - MARGIN - CARD.x, -CARD.y * 0.5) }
    }

    /// The left end of a lead's row. The meters stand apart from the switches.
    pub fn row(&self, lead: Lead) -> Vec2 {
        let k = Lead::ALL.iter().position(|l| *l == lead).unwrap_or(0) as f32;
        let gap = if lead.switched() { 0.0 } else { 0.04 };
        self.corner + Vec2::new(0.02, 0.135 + k * PITCH + gap)
    }

    /// The terminal its wire comes out of.
    pub fn terminal(&self, lead: Lead) -> Vec2 {
        self.row(lead) + Vec2::new(0.2, 0.0)
    }

    pub fn hole(&self, hole: usize) -> Vec2 {
        // The meter box's stand in a row of their own under the rest.
        let at = if hole < HOLES { Vec2::new(0.0, 0.16 + hole as f32 * 0.115) } else { Vec2::new((hole - HOLES) as f32 * 0.125 - 0.235, 0.766) };
        self.corner + Vec2::new(CARD.x - 0.085, 0.0) + at
    }

    pub fn relay(&self, relay: usize) -> Vec2 {
        self.corner + Vec2::new(0.345 + relay as f32 * 0.145, 0.632)
    }

    /// Where a wire goes into a relay: what it goes by on the left, what it
    /// works on the right, one beside another.
    pub fn coil_end(&self, relay: usize, works: Option<usize>) -> Vec2 {
        self.relay(relay) + Vec2::new(works.map_or(-0.058, |k| 0.005 + k as f32 * 0.014), -COIL.y)
    }

    fn knob(&self, cursor: Vec2, relay: usize) -> Option<Knob> {
        let d = cursor - self.relay(relay);
        d.abs().cmple(COIL + 0.004).all().then_some(match d.y {
            y if y < -0.001 => Knob::Sense,
            y if y > 0.026 => Knob::Works,
            _ if d.x < -0.012 => Knob::Way,
            _ => Knob::Dial,
        })
    }

    pub fn tip(&self, cursor: Vec2, holes: usize, relays: usize) -> Option<Tip> {
        if let Some(tip) = (0..relays).find_map(|r| Some(Tip::Relay(r, self.knob(cursor, r)?))) {
            return Some(tip);
        }
        let hole = (0..holes).find(|h| (cursor - self.hole(*h)).abs().cmple(PLATE + 0.008).all());
        hole.map(Tip::Hole).or_else(|| {
            let on = |l: &Lead| {
                let d = cursor - self.row(*l);
                d.y.abs() < PITCH * 0.5 && (-0.01..0.225).contains(&d.x)
            };
            Lead::ALL.into_iter().find(on).map(Tip::Lead)
        })
    }
}

impl Play {
    /// Either of the wiring diagrams is up: this one, or `loom.rs`.
    pub fn wiring(&self) -> bool {
        self.stringing() || self.bench.is_some() && matches!(self.hand.angle, super::Angle::Wiring)
    }

    /// There is a wire in hand, in one or the other.
    pub fn wire_held(&self) -> bool {
        self.hand.wire.is_some() || self.hand.strand.is_some()
    }

    /// Leave the wire in hand as it was. False if there was none.
    pub fn wire_drop(&mut self) -> bool {
        let held = self.wire_held();
        (self.hand.wire, self.hand.strand, self.hand.pulled) = (None, None, None);
        held
    }

    pub fn diagram(&self) -> Diagram {
        // Nothing has been drawn yet in the first frame.
        Diagram::new(if self.hand.aspect > 0.0 { self.hand.aspect } else { 1.6 })
    }

    /// What is under the pointer.
    pub fn wiring_tip(&self) -> Option<Tip> {
        self.diagram().tip(self.hand.cursor, self.game.panel.holes.len(), self.game.panel.relays.len()).filter(|_| self.hand.pointing)
    }

    /// The keys: down the leads and then the relays, or up them.
    pub fn wiring_step(&mut self, by: i32) {
        if self.stringing() {
            return self.loom_step(by);
        }
        let leads = Lead::ALL.len();
        let at = match self.knob() {
            Some((relay, knob)) => leads + relay * KNOBS.len() + KNOBS.iter().position(|k| *k == knob).unwrap_or(0),
            None => Lead::ALL.iter().position(|l| *l == self.hand.lead).unwrap_or(0),
        };
        let rows = leads + self.game.panel.relays.len() * KNOBS.len();
        let to = (at as i32 + by).rem_euclid(rows as i32) as usize;
        self.hand.knob = to.checked_sub(leads).map(|k| (k / KNOBS.len(), KNOBS[k % KNOBS.len()]));
        self.hand.lead = Lead::ALL.get(to).copied().unwrap_or(self.hand.lead);
        self.hand.pointing = false;
        self.wire_drop();
    }

    /// The knob of a relay the keys are on, if the box is still there.
    pub fn knob(&self) -> Option<(usize, Knob)> {
        self.hand.knob.filter(|(relay, _)| *relay < self.game.panel.relays.len())
    }

    /// Turn a knob a click one way or the other. What a relay goes by is one
    /// of the readings the rover can give, or nothing.
    pub fn knob_turn(&mut self, relay: usize, knob: Knob, by: i32) {
        match knob {
            Knob::Way => {
                let r = &mut self.game.panel.relays[relay];
                r.below = !r.below;
            }
            Knob::Dial => self.game.panel.relays[relay].turn(by),
            Knob::Sense | Knob::Works => {
                let mut stops = vec![None];
                stops.extend(Lead::ALL.into_iter().filter(|l| !l.switched() && self.game.lead_live(*l)).map(Some));
                let at = stops.iter().position(|s| *s == self.game.panel.relays[relay].sense).unwrap_or(0) as i32;
                let to = stops[(at + by).rem_euclid(stops.len() as i32) as usize];
                if let Err(why) = self.game.sense_with(relay, to) {
                    self.say(why);
                }
            }
        }
    }

    /// The keys: this lead's wire to the next hole or relay it can go to,
    /// round by way of none at all. It never pushes another meter out.
    pub fn wiring_move(&mut self, by: i32) {
        if self.stringing() {
            return self.loom_move(by);
        }
        self.hand.pointing = false;
        self.wire_drop();
        if let Some((relay, knob)) = self.knob() {
            return self.knob_turn(relay, knob, by);
        }
        let lead = self.hand.lead;
        let panel = &self.game.panel;
        let now = panel.hole_of(lead);
        let free = |h: &usize| Some(*h) == now || (panel.clash(lead, *h).is_none() && (lead.switched() || panel.holes[*h].is_empty()));
        let mut stops = vec![Jack::Off];
        stops.extend((0..panel.holes.len()).filter(free).map(Jack::Hole));
        stops.extend((0..panel.relays.len()).filter(|r| panel.relay_clash(lead, *r).is_none()).map(Jack::Relay));
        if stops.len() == 1 {
            return self.say("NO FREE HOLE  take a wire off one first");
        }
        let now = panel.relay_of(lead).map(Jack::Relay).or(now.map(Jack::Hole)).unwrap_or(Jack::Off);
        let at = stops.iter().position(|s| *s == now).unwrap_or(0) as i32;
        match stops[(at + by).rem_euclid(stops.len() as i32) as usize] {
            Jack::Off => self.wiring_put(lead, None),
            Jack::Hole(hole) => self.wiring_put(lead, Some(hole)),
            Jack::Relay(relay) => self.relay_put(lead, relay),
        };
    }

    /// Pick up the wire pointed at, or put down the end of the one in hand.
    /// Put down on nothing, it comes off the panel.
    pub(super) fn wiring_click(&mut self) {
        if self.stringing() {
            return self.loom_click();
        }
        let tip = self.wiring_tip();
        let pulled = self.hand.pulled.take();
        match (self.hand.wire.take(), tip) {
            (Some(lead), Some(Tip::Relay(relay, _))) => {
                if !self.relay_put(lead, relay) {
                    (self.hand.wire, self.hand.pulled) = (Some(lead), pulled);
                } else if pulled != Some(relay) {
                    self.relay_free(pulled);
                }
            }
            (Some(_), None) if pulled.is_some() => self.relay_free(pulled),
            // Back where it starts from, it is left as it was.
            (Some(lead), Some(Tip::Lead(back))) if pulled.is_some() && lead == back => {}
            (None, Some(Tip::Relay(relay, knob))) => self.relay_click(relay, knob),
            (Some(lead), Some(Tip::Hole(hole))) => {
                // One that will not go there stays in hand.
                if self.wiring_put(lead, Some(hole)) {
                    self.relay_free(pulled);
                } else {
                    (self.hand.wire, self.hand.pulled) = (Some(lead), pulled);
                }
            }
            (Some(lead), None) => _ = self.wiring_put(lead, None),
            (Some(held), Some(Tip::Lead(lead))) if held == lead => {}
            (_, Some(Tip::Lead(lead))) => self.wiring_take(lead),
            (None, Some(Tip::Hole(hole))) => {
                if let Some(lead) = self.game.panel.holes[hole].last().copied() {
                    self.wiring_take(lead);
                }
            }
            (None, None) => {}
        }
    }

    fn wiring_take(&mut self, lead: Lead) {
        (self.hand.lead, self.hand.wire, self.hand.knob) = (lead, Some(lead), None);
    }

    /// With nothing in hand: pull a wire off a relay, or work its dial.
    fn relay_click(&mut self, relay: usize, knob: Knob) {
        self.hand.knob = Some((relay, if knob == Knob::Works { Knob::Sense } else { knob }));
        let there = &self.game.panel.relays[relay];
        match knob {
            Knob::Sense => {
                if let Some(lead) = there.sense {
                    self.wiring_take(lead);
                    self.hand.pulled = Some(relay);
                }
            }
            Knob::Works => {
                if let Some(lead) = there.works.last().copied() {
                    self.wiring_take(lead);
                }
            }
            Knob::Way => self.knob_turn(relay, knob, 1),
            Knob::Dial => {
                // Either side of the figure.
                let middle = self.diagram().relay(relay).x + 0.028;
                self.knob_turn(relay, knob, if self.hand.cursor.x < middle { -1 } else { 1 });
            }
        }
    }

    /// The wire is off the near side of this relay for good.
    fn relay_free(&mut self, relay: Option<usize>) {
        if let Some(why) = relay.and_then(|r| self.game.sense_with(r, None).err()) {
            self.say(why);
        }
    }

    /// Run a wire to a relay: a reading for it to go by, or something for it
    /// to work.
    pub fn relay_put(&mut self, lead: Lead, relay: usize) -> bool {
        let done = if !self.game.lead_live(lead) {
            Err("NOT ON THE ROVER  bolt it on first")
        } else if lead.switched() {
            self.game.wire_relay(lead, relay)
        } else {
            self.game.sense_with(relay, Some(lead))
        };
        done.map_err(|why| self.say(why)).is_ok()
    }

    pub fn wiring_put(&mut self, lead: Lead, hole: Option<usize>) -> bool {
        let done = if hole.is_some() && !self.game.lead_live(lead) {
            Err("NOT ON THE ROVER  bolt it on first")
        } else {
            self.game.wire(lead, hole)
        };
        match done {
            Ok(()) => true,
            Err(why) => {
                self.say(why);
                false
            }
        }
    }

    /// Where on the rover a lead starts.
    pub fn lead_place(&self, lead: Lead) -> Vec3 {
        let spec = &self.game.rover.spec;
        let (at, rot) = self.game.shown_rover();
        let part = |f: Fitting| f.room(spec).0;
        at + rot * match lead {
            Lead::Lamps => part(Fitting::Lamps),
            Lead::Blower if self.game.lead_live(lead) => part(Fitting::Blower),
            Lead::Lock if self.game.lead_live(lead) => part(Fitting::Locks),
            Lead::Line if self.game.lead_live(lead) => part(Fitting::Winch),
            Lead::Generator | Lead::Fuel if self.game.lead_live(lead) => part(Fitting::Generator),
            Lead::Soft => part(Fitting::Pump),
            Lead::Air => part(Fitting::Gauge),
            Lead::Volts | Lead::Watts => spec.body_offset + Vec3::Z * spec.body_half.z * 0.5,
            _ => spec.body_offset - Vec3::Z * spec.body_half.z * 0.4,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wiring() -> Play {
        let mut play = Play::fresh(42);
        for _ in 0..90 {
            play.game.tick(&Default::default(), 1.0 / 60.0);
        }
        play.toggle_bench();
        while !play.wiring() || play.stringing() {
            play.hand.change_view();
        }
        play
    }

    fn click(play: &mut Play, at: Vec2) {
        play.bench_point(at);
        play.bench_click();
    }

    #[test]
    fn a_wire_goes_from_a_lead_to_a_hole_with_two_clicks() {
        let mut play = wiring();
        let d = play.diagram();
        // Boost joins the lamps on their switch.
        click(&mut play, d.terminal(Lead::Boost));
        assert_eq!(play.hand.wire, Some(Lead::Boost));
        click(&mut play, d.hole(0));
        assert_eq!(play.game.panel.holes[0], [Lead::Lamps, Lead::Boost]);
        // It will not go in with a meter, and stays in hand.
        click(&mut play, d.hole(0));
        click(&mut play, d.hole(1));
        assert_eq!((play.hand.wire, play.game.panel.hole_of(Lead::Boost)), (Some(Lead::Boost), Some(0)));
        // Let go of over nothing, it is off the panel.
        click(&mut play, d.corner - Vec2::splat(0.1));
        assert_eq!((play.hand.wire, play.game.panel.hole_of(Lead::Boost)), (None, None));
        // A meter takes another's place.
        click(&mut play, d.terminal(Lead::Watts));
        click(&mut play, d.hole(1));
        assert_eq!(play.game.panel.holes[1], [Lead::Watts]);
    }

    #[test]
    fn the_keys_wire_without_pushing_a_meter_out() {
        let mut play = wiring();
        while play.hand.lead != Lead::Watts {
            play.wiring_step(1);
        }
        play.wiring_move(1);
        assert_eq!(play.game.panel.hole_of(Lead::Watts), None, "every hole is taken");
        play.wiring_step(-1);
        assert_eq!(play.hand.lead, Lead::Volts);
        play.wiring_move(-1);
        assert_eq!(play.game.panel.hole_of(Lead::Volts), None);
        play.wiring_step(1);
        play.wiring_move(1);
        assert_eq!(play.game.panel.hole_of(Lead::Watts), Some(1));
    }

    fn with_relays() -> Play {
        let mut play = wiring();
        play.game.own_all();
        assert!(play.game.fit_tagged("kit-relays"));
        play.game.tick(&Default::default(), 0.1);
        play
    }

    #[test]
    fn a_relay_is_wired_and_set_with_the_pointer() {
        let mut play = with_relays();
        let d = play.diagram();
        click(&mut play, d.terminal(Lead::Heat));
        click(&mut play, d.relay(0));
        click(&mut play, d.terminal(Lead::Boost));
        click(&mut play, d.relay(0));
        let relay = play.game.panel.relays[0].clone();
        assert_eq!((relay.sense, &relay.works[..]), (Some(Lead::Heat), &[Lead::Boost][..]));
        assert_eq!(play.game.panel.hole_of(Lead::Heat), Some(2), "the meter keeps its own wire");
        click(&mut play, d.relay(0) + Vec2::new(0.055, 0.01));
        click(&mut play, d.relay(0) + Vec2::new(-0.04, 0.01));
        assert_eq!((play.game.panel.relays[0].dial, play.game.panel.relays[0].below), (relay.dial + 1, true));
        // Pulled off and let go of, only the relay has lost it.
        click(&mut play, d.relay(0) - Vec2::Y * 0.02);
        assert_eq!(play.hand.wire, Some(Lead::Heat));
        play.wire_drop();
        assert_eq!(play.game.panel.relays[0].sense, Some(Lead::Heat), "thought better of");
        click(&mut play, d.relay(0) - Vec2::Y * 0.02);
        click(&mut play, d.corner - Vec2::splat(0.1));
        assert_eq!((play.hand.wire, play.game.panel.relays[0].sense, play.game.panel.hole_of(Lead::Heat)), (None, None, Some(2)));
    }

    #[test]
    fn a_relay_is_wired_and_set_with_the_keys_alone() {
        let mut play = with_relays();
        // The lamps, off their switch and on to the second relay.
        play.wiring_move(-1);
        assert_eq!(play.game.panel.hole_of(Lead::Lamps), None);
        play.wiring_move(-1);
        assert_eq!(play.game.panel.relay_of(Lead::Lamps), Some(1));
        play.wiring_step(-1);
        assert_eq!(play.knob(), Some((1, Knob::Dial)));
        play.wiring_move(-1);
        play.wiring_step(-1);
        play.wiring_move(1);
        play.wiring_step(-1);
        play.wiring_move(1);
        let r = &play.game.panel.relays[1];
        assert_eq!((r.sense, r.below, r.dial), (Some(Lead::Volts), true, 9));
        for _ in 0..5 {
            play.wiring_step(1);
        }
        assert_eq!((play.knob(), play.hand.lead), (None, Lead::Soft), "and round to the top again");
    }

    #[test]
    fn a_wired_switch_works_from_its_key_on_the_road() {
        use crate::input::tests::{driving_desk, play, tap};
        let mut app = driving_desk();
        app.world_mut().resource_mut::<Play>().game.panel.wire(Lead::Boost, Some(0)).unwrap();
        for on in [true, false] {
            tap(&mut app, &[KeyCode::Digit4]);
            let game = &play(&app).game;
            let boost = game.rover.drive.mode == tango_core::rover::DriveMode::Boost;
            assert_eq!((game.switch_on(0), game.lights_asked(), boost), (Some(on), on, on));
        }
    }

    #[test]
    fn nothing_in_the_diagram_is_on_top_of_anything_else() {
        let d = Diagram::new(1.6);
        for lead in Lead::ALL {
            assert_eq!(d.tip(d.terminal(lead), 7, 2), Some(Tip::Lead(lead)));
        }
        for hole in 0..7 {
            assert_eq!(d.tip(d.hole(hole), 7, 2), Some(Tip::Hole(hole)));
            assert!(d.hole(hole).y + PLATE.y < d.corner.y + CARD.y);
            for relay in 0..2 {
                assert!((d.hole(hole) - d.relay(relay)).abs().cmpgt(PLATE + COIL).any(), "hole {hole} is under relay {relay}");
            }
        }
        for (off, knob) in [(Vec2::new(0.0, -0.02), Knob::Sense), (Vec2::new(-0.04, 0.01), Knob::Way), (Vec2::new(0.03, 0.01), Knob::Dial), (Vec2::new(0.0, 0.04), Knob::Works)] {
            assert_eq!(d.tip(d.relay(1) + off, 7, 2), Some(Tip::Relay(1, knob)));
        }
    }
}
