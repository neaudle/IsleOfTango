// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What each lead on the driver's panel (`panel.rs`) switches or measures.

use super::Game;
use crate::kit::Fitting;
use crate::panel::{Lead, Reading};
use crate::power;
use crate::rover::{Drive, DriveMode};

impl Game {
    /// Whether what the lead belongs to is on the rover.
    pub fn lead_live(&self, lead: Lead) -> bool {
        match lead {
            Lead::Lamps => self.kit.has(Fitting::Lamps),
            Lead::Blower => self.kit.has(Fitting::Blower),
            Lead::Lock => self.kit.has(Fitting::Locks),
            Lead::Soft => self.rover.spec.pump,
            Lead::Air => self.rover.spec.gauge,
            Lead::Line => self.kit.has(Fitting::Winch),
            _ => true,
        }
    }

    /// Run a wire with the tools off a charging post, or take one off.
    pub fn wire(&mut self, lead: Lead, hole: Option<usize>) -> Result<(), &'static str> {
        if !self.at_post() {
            return Err(super::bench::NO_SPANNERS);
        }
        let wired = self.panel.hole_of(lead).is_some();
        self.panel.wire(lead, hole)?;
        // Newly on a switch, it goes on doing what it was doing.
        if lead == Lead::Blower && !wired {
            self.panel.blower = self.rover.drive.fan() > 0.2;
        }
        if lead == Lead::Lock && !wired {
            self.panel.lock = self.rover.locked();
        }
        Ok(())
    }

    fn lead_on(&self, lead: Lead) -> bool {
        match lead {
            Lead::Lamps => self.lights_asked(),
            Lead::Blower => self.panel.blower,
            Lead::Lock => self.panel.lock,
            Lead::Soft => self.rover.tyres.soft,
            Lead::Boost => self.rover.drive.mode == DriveMode::Boost,
            Lead::Crawl => self.rover.drive.mode == DriveMode::Crawl,
            _ => false,
        }
    }

    /// How the switch in a hole stands: up only when everything on it is on.
    /// `None` where there is no switch, or nothing left on the end of it.
    pub fn switch_on(&self, hole: usize) -> Option<bool> {
        let mut leads = self.panel.holes.get(hole)?.iter().filter(|l| l.switched() && self.lead_live(**l)).peekable();
        leads.peek()?;
        Some(leads.all(|l| self.lead_on(*l)))
    }

    /// Throw the switch in a hole one way. False if that moved nothing.
    pub fn throw_switch(&mut self, hole: usize, on: bool) -> bool {
        let leads = self.panel.holes.get(hole).cloned().unwrap_or_default();
        let mut moved = false;
        for lead in leads {
            if !lead.switched() || !self.lead_live(lead) || self.lead_on(lead) == on {
                continue;
            }
            moved = true;
            match lead {
                Lead::Lamps => self.toggle_lights(),
                Lead::Blower => self.panel.blower = on,
                Lead::Lock => self.panel.lock = on,
                Lead::Soft => self.rover.tyres.toggle(),
                Lead::Boost if on => self.rover.drive.mode = DriveMode::Boost,
                Lead::Crawl if on => self.rover.drive.mode = DriveMode::Crawl,
                _ => self.rover.drive.mode = DriveMode::Normal,
            }
        }
        moved
    }

    pub fn flip_switch(&mut self, hole: usize) -> bool {
        self.switch_on(hole).is_some_and(|on| self.throw_switch(hole, !on))
    }

    /// What the meter on a lead shows.
    pub fn reading(&self, lead: Lead) -> Option<Reading> {
        if lead.switched() || !self.lead_live(lead) {
            return None;
        }
        let r = &self.rover;
        let (value, scale, red) = match lead {
            Lead::Volts => (r.volts, (16.0, 26.0), Some((0.0, power::WEAK))),
            // The red creeps down the scale as the batteries empty.
            Lead::Watts => (r.power_w, (0.0, 1000.0), Some((r.budget(), f32::MAX))),
            Lead::Heat => (r.drive.temperature(), (10.0, 100.0), Some((Drive::TRIP - 10.0, f32::MAX))),
            Lead::Air => (r.tyres.pressure(), (0.0, 110.0), None),
            _ => (self.winch.tension, (0.0, 400.0), Some((crate::winch::PULL * 0.95, f32::MAX))),
        };
        Some(Reading { value, scale, red })
    }

    /// Whether the lamps come on by themselves when it gets dark.
    pub fn set_dusk_relay(&mut self, on: bool) {
        self.panel.no_dusk = !on;
        self.feed_panel();
    }

    /// Each step: the blower and the locks do as their switches say, if they have them.
    pub(super) fn feed_panel(&mut self) {
        self.rover.no_dusk = self.panel.no_dusk;
        self.rover.blower_switch = self.panel.hole_of(Lead::Blower).map(|_| self.panel.blower);
        self.rover.lock_switch = self.panel.hole_of(Lead::Lock).map(|_| self.panel.lock);
    }
}
