// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wiring the driver's panel (`tango_core::panel`) as a diagram: pick up the
//! wire of something on the rover and put its end in a hole of the panel.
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
const PITCH: f32 = 0.045;
/// Half the size of a hole's plate.
pub const PLATE: Vec2 = Vec2::new(0.052, 0.054);

/// What the pointer can be on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tip {
    Lead(Lead),
    Hole(usize),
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
        let gap = if lead.switched() { 0.0 } else { 0.045 };
        self.corner + Vec2::new(0.02, 0.135 + k * PITCH + gap)
    }

    /// The terminal its wire comes out of.
    pub fn terminal(&self, lead: Lead) -> Vec2 {
        self.row(lead) + Vec2::new(0.2, 0.0)
    }

    pub fn hole(&self, hole: usize) -> Vec2 {
        // The meter box's stand in a row of their own under the rest.
        let at = if hole < HOLES { Vec2::new(0.0, 0.165 + hole as f32 * 0.135) } else { Vec2::new((hole - HOLES) as f32 * 0.135 - 0.27, 0.72) };
        self.corner + Vec2::new(CARD.x - 0.085, 0.0) + at
    }

    pub fn tip(&self, cursor: Vec2, holes: usize) -> Option<Tip> {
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
        (self.hand.wire, self.hand.strand) = (None, None);
        held
    }

    pub fn diagram(&self) -> Diagram {
        // Nothing has been drawn yet in the first frame.
        Diagram::new(if self.hand.aspect > 0.0 { self.hand.aspect } else { 1.6 })
    }

    /// What is under the pointer.
    pub fn wiring_tip(&self) -> Option<Tip> {
        self.diagram().tip(self.hand.cursor, self.game.panel.holes.len()).filter(|_| self.hand.pointing)
    }

    /// The keys: down the leads, or up them.
    pub fn wiring_step(&mut self, by: i32) {
        if self.stringing() {
            return self.loom_step(by);
        }
        let at = Lead::ALL.iter().position(|l| *l == self.hand.lead).unwrap_or(0) as i32;
        self.hand.lead = Lead::ALL[(at + by).rem_euclid(Lead::ALL.len() as i32) as usize];
        (self.hand.pointing, self.hand.wire) = (false, None);
    }

    /// The keys: this lead's wire to the next hole it can go in, round by
    /// way of none at all. It never pushes another meter out.
    pub fn wiring_move(&mut self, by: i32) {
        if self.stringing() {
            return self.loom_move(by);
        }
        let lead = self.hand.lead;
        (self.hand.pointing, self.hand.wire) = (false, None);
        let panel = &self.game.panel;
        let now = panel.hole_of(lead);
        let free = |h: &usize| Some(*h) == now || (panel.clash(lead, *h).is_none() && (lead.switched() || panel.holes[*h].is_empty()));
        let mut stops = vec![None];
        stops.extend((0..panel.holes.len()).filter(free).map(Some));
        if stops.len() == 1 {
            return self.say("NO FREE HOLE  take a wire off one first");
        }
        let at = stops.iter().position(|s| *s == now).unwrap_or(0) as i32;
        self.wiring_put(lead, stops[(at + by).rem_euclid(stops.len() as i32) as usize]);
    }

    /// Pick up the wire pointed at, or put down the end of the one in hand.
    /// Put down on nothing, it comes off the panel.
    pub(super) fn wiring_click(&mut self) {
        if self.stringing() {
            return self.loom_click();
        }
        let tip = self.wiring_tip();
        match (self.hand.wire.take(), tip) {
            (Some(lead), Some(Tip::Hole(hole))) => {
                // One that will not go there stays in hand.
                if !self.wiring_put(lead, Some(hole)) {
                    self.hand.wire = Some(lead);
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
        (self.hand.lead, self.hand.wire) = (lead, Some(lead));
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
            assert_eq!(d.tip(d.terminal(lead), 7), Some(Tip::Lead(lead)));
        }
        for hole in 0..7 {
            assert_eq!(d.tip(d.hole(hole), 7), Some(Tip::Hole(hole)));
            assert!(d.hole(hole).y + PLATE.y < d.corner.y + CARD.y);
        }
    }
}
