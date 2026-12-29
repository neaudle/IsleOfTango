// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What each lead on the driver's panel (`panel.rs`) switches or measures,
//! and the relays that throw some of them by others.

use super::{Game, STEP};
use crate::kit::Fitting;
use crate::loom::Wire;
use crate::panel::{Lead, Reading};
use crate::power;
use crate::rover::{Drive, DriveMode};

/// How long a reading has to stay past the mark before a relay pulls in, and
/// back before it lets go, s. Slow to let go, it does not chatter over bumps.
const PULLS_IN: f32 = 0.12;
const LETS_GO: f32 = 1.2;
/// Fed worse than this, a coil cannot hold.
const HOLDS: f32 = 0.4;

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
            Lead::Generator | Lead::Fuel => self.kit.has(Fitting::Generator),
            _ => true,
        }
    }

    /// Run a wire with the tools off a charging post, or take one off.
    pub fn wire(&mut self, lead: Lead, hole: Option<usize>) -> Result<(), &'static str> {
        if !self.at_post() {
            return Err(super::bench::NO_SPANNERS);
        }
        let wired = self.panel.wired(lead);
        self.panel.wire(lead, hole)?;
        self.off_relay(lead);
        // Newly on a switch, it goes on doing what it was doing.
        if lead == Lead::Blower && !wired {
            self.panel.blower = self.rover.drive.fan() > 0.2;
        }
        if lead == Lead::Lock && !wired {
            self.panel.lock = self.rover.locked();
        }
        Ok(())
    }

    /// What a relay leaves behind: lamps that were waiting on one go back to
    /// the dusk relay.
    fn off_relay(&mut self, lead: Lead) {
        if lead == Lead::Lamps && self.rover.on_relay && self.panel.relay_of(lead).is_none() {
            self.rover.head_override = None;
        }
        self.feed_panel();
    }

    /// Run something that can be switched to the far side of a relay. It
    /// stands as the relay does from then on.
    pub fn wire_relay(&mut self, lead: Lead, relay: usize) -> Result<(), &'static str> {
        if !self.at_post() {
            return Err(super::bench::NO_SPANNERS);
        }
        self.panel.wire_relay(lead, relay)?;
        self.feed_panel();
        self.throw_lead(lead, self.panel.relays[relay].shut);
        Ok(())
    }

    /// Give a relay something to go by, or nothing.
    pub fn sense_with(&mut self, relay: usize, lead: Option<Lead>) -> Result<(), &'static str> {
        if !self.at_post() {
            return Err(super::bench::NO_SPANNERS);
        }
        if lead.is_some_and(Lead::switched) {
            return Err("A RELAY GOES BY A READING  that is a switch");
        }
        let Some(r) = self.panel.relays.get_mut(relay) else { return Err("THERE IS NO RELAY BOX ON THE ROVER") };
        r.sense = lead;
        Ok(())
    }

    /// What would keep a relay from doing anything, if something does.
    pub fn relay_trouble(&self, relay: usize) -> Option<String> {
        let r = self.panel.relays.get(relay)?;
        let Some(sense) = r.sense else {
            return (!r.works.is_empty()).then(|| "It has nothing to go by, and never pulls in.".into());
        };
        if self.rover.fed(Wire::Relays) < HOLDS {
            return Some("Its coil has no power to pull in with.".into());
        }
        if !self.lead_live(sense) {
            return Some(format!("Nothing on the rover reads {}.", sense.name()));
        }
        if !r.works.iter().any(|l| self.lead_live(*l)) {
            return Some("It clicks, and works nothing.".into());
        }
        None
    }

    /// Each step: every relay follows what it senses, and on pulling in or
    /// letting go throws what is wired to it. In between, a hand on the
    /// same control has its way.
    fn mind_relays(&mut self) {
        let fed = self.rover.fed(Wire::Relays) >= HOLDS;
        for k in 0..self.panel.relays.len() {
            let relay = &self.panel.relays[k];
            let able = fed && !relay.off;
            let asks = able && relay.sense.and_then(|l| self.reading(l)).is_some_and(|r| relay.asks(&r));
            let relay = &mut self.panel.relays[k];
            relay.lag = if asks == relay.shut { 0.0 } else { relay.lag + STEP };
            if relay.lag > if asks { PULLS_IN } else if able { LETS_GO } else { 0.0 } {
                (relay.shut, relay.lag) = (asks, 0.0);
                for lead in relay.works.clone() {
                    self.throw_lead(lead, asks);
                }
            }
        }
        self.rover.coils = self.panel.relays.iter().filter(|r| r.shut).count() as u8;
    }

    fn lead_on(&self, lead: Lead) -> bool {
        match lead {
            Lead::Lamps => self.lights_asked(),
            Lead::Blower => self.panel.blower,
            Lead::Lock => self.panel.lock,
            Lead::Generator => self.rover.engine.on,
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
            moved |= self.throw_lead(lead, on);
        }
        moved
    }

    fn throw_lead(&mut self, lead: Lead, on: bool) -> bool {
        if !lead.switched() || !self.lead_live(lead) || self.lead_on(lead) == on {
            return false;
        }
        match lead {
            Lead::Lamps => self.toggle_lights(),
            Lead::Blower => self.panel.blower = on,
            Lead::Lock => self.panel.lock = on,
            Lead::Generator => self.rover.engine.on = on,
            Lead::Soft => self.rover.tyres.toggle(),
            Lead::Boost if on => self.rover.drive.mode = DriveMode::Boost,
            Lead::Crawl if on => self.rover.drive.mode = DriveMode::Crawl,
            _ => self.rover.drive.mode = DriveMode::Normal,
        }
        true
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
        let (value, red) = match lead {
            Lead::Volts => (r.volts, Some((0.0, power::WEAK))),
            // The red creeps down the scale as the batteries empty.
            Lead::Watts => (r.power_w, Some((r.budget(), f32::MAX))),
            Lead::Heat => (r.drive.temperature(), Some((Drive::TRIP - 10.0, f32::MAX))),
            Lead::Air => (r.tyres.pressure(), None),
            Lead::Fuel => (r.engine.fuel() * 100.0, Some((0.0, 10.0))),
            Lead::Speed => (r.speed().abs() * 3.6, None),
            Lead::Slip => (r.scrub() * 3.6, None),
            Lead::Tilt => (r.forward().y.clamp(-1.0, 1.0).asin().to_degrees(), None),
            // The darkest night is nothing, and the brightest noon all of it.
            Lead::Light => (((self.light() + 0.2) * 100.0).clamp(0.0, 100.0), None),
            _ => (self.winch.tension, Some((crate::winch::PULL * 0.95, f32::MAX))),
        };
        Some(Reading { value, scale: lead.scale(), red })
    }

    /// Whether the lamps come on by themselves when it gets dark.
    pub fn set_dusk_relay(&mut self, on: bool) {
        self.panel.no_dusk = !on;
        self.feed_panel();
    }

    /// Each step: the blower and the locks do as whatever they are wired to
    /// says, and look after themselves if that is nothing. Lamps on a relay
    /// are not the dusk relay's any more.
    pub(super) fn feed_panel(&mut self) {
        self.rover.on_relay = self.panel.relay_of(Lead::Lamps).is_some();
        self.rover.no_dusk = self.panel.no_dusk || self.rover.on_relay;
        self.mind_relays();
        self.rover.blower_switch = self.panel.wired(Lead::Blower).then_some(self.panel.blower);
        self.rover.lock_switch = self.panel.wired(Lead::Lock).then_some(self.panel.lock);
    }
}
