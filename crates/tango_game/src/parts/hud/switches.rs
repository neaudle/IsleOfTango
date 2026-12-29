// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the console's levers, needles and lamps are doing. `console.rs`
//! paints them.
//!
//! A control shows two things and keeps them apart. The knob or lever is
//! where the driver's hand put it, and goes there at once. The needle and
//! the jewel lamp beside it are what the machine has actually done about
//! it: the pressure creeping up while the pump lamp burns, the drive
//! warming after a spell in Boost, the lamps staying dark on a flat pack.

use tango_core::game::Game;
use tango_core::power;
use crate::switchbox::Control;

/// How long the box stays up on the Quiet dashboard after a switch is thrown.
const LINGER: f32 = 4.0;

/// Something sprung that is thrown from one stop to another: it gets there
/// in about a tenth of a second and bounces once against the stop.
#[derive(Default, Clone, Copy)]
struct Lever {
    at: f32,
    vel: f32,
}

impl Lever {
    fn step(&mut self, to: f32, dt: f32) {
        let mut left = dt.min(0.1);
        while left > 0.0 {
            let h = left.min(1.0 / 240.0);
            self.vel += ((to - self.at) * 900.0 - self.vel * 34.0) * h;
            self.at += self.vel * h;
            left -= h;
        }
    }
}

/// A needle on a hairspring: it swings past its mark once and settles.
#[derive(Default, Clone, Copy)]
struct Needle {
    at: f32,
    vel: f32,
}

impl Needle {
    fn step(&mut self, to: f32, dt: f32) {
        let mut left = dt.min(0.1);
        while left > 0.0 {
            let h = left.min(1.0 / 240.0);
            self.vel += ((to - self.at) * 260.0 - self.vel * 15.0) * h;
            self.at += self.vel * h;
            left -= h;
        }
    }
}

/// The needle on the draw dial is hard over at this, W.
const FULL_DRAW: f32 = 1200.0;

/// What the machine is doing about its switches, read off the rover.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Reading {
    /// -1 Crawl, 0 Normal, 1 Boost.
    pub knob: f32,
    /// 1 for road pressure, -1 for soft.
    pub valve: f32,
    /// 1 with the lamps asked for, -1 without.
    pub lamps: f32,
    pub kpa: f32,
    pub celsius: f32,
    pub pumping: bool,
    /// Asked for road pressure with nothing to run the compressor.
    pub starved: bool,
    pub limited: bool,
    pub lit: bool,
    pub kmh: f32,
    /// Share of the pack left.
    pub charge: f32,
    /// How hard the pack is being drawn on, as a share of the dial. By its
    /// root, so lamps and wipers still show beside the motors.
    pub draw: f32,
    /// Where on that dial the motors start to go weak. It comes down as the
    /// pack empties.
    pub budget: f32,
    pub volts: f32,
}

/// How far round the draw dial this much is, W.
pub(super) fn on_dial(watts: f32) -> f32 {
    (watts.max(0.0) / FULL_DRAW).sqrt().min(1.0)
}

impl Reading {
    pub fn of(game: &Game) -> Reading {
        let rover = &game.rover;
        let live = !rover.flooded && rover.battery_wh > 0.0;
        let low = !rover.tyres.soft && rover.tyres.pressure() < rover.tyres.target();
        Reading {
            knob: Control::Drive.position(game) as f32,
            valve: Control::Tyres.position(game) as f32,
            lamps: Control::Lamps.position(game) as f32,
            kpa: rover.tyres.pressure(),
            celsius: rover.drive.temperature(),
            pumping: low && live,
            starved: low && !live,
            limited: rover.drive.limited(),
            lit: rover.lamps(game.light()).0,
            kmh: rover.vel.length() * 3.6,
            charge: rover.charge(),
            draw: on_dial(rover.power_w),
            budget: on_dial(rover.budget()),
            volts: rover.volts,
        }
    }
}

/// Eight seconds of load at four samples per second. Integrate across
/// frame boundaries so short bursts cost the same at any frame rate.
#[derive(Default)]
pub(super) struct Scope {
    pub samples: std::collections::VecDeque<(f32, f32)>,
    elapsed: f32,
    joules: f32,
}

impl Scope {
    fn record(&mut self, watts: f32, budget: f32, mut dt: f32) {
        const PERIOD: f32 = 0.25;
        while dt > 0.0 {
            let part = dt.min(PERIOD - self.elapsed);
            self.joules += watts * part;
            self.elapsed += part;
            dt -= part;
            if self.elapsed >= PERIOD {
                if self.samples.len() == 32 {
                    self.samples.pop_front();
                }
                self.samples.push_back((self.joules / PERIOD, budget));
                self.elapsed = 0.0;
                self.joules = 0.0;
            }
        }
    }
}

#[derive(Default)]
pub struct Switches {
    pub(super) scope: Scope,
    primed: bool,
    last: Option<Reading>,
    knob: Lever,
    valve: Lever,
    lamps: Lever,
    kpa: Needle,
    celsius: Needle,
    speed: Needle,
    charge: Needle,
    draw: Needle,
    pump_glow: f32,
    limit_glow: f32,
    lamp_glow: f32,
    /// How long the voltage has been too low, or has been back up, s.
    sag: f32,
    sagging: bool,
    /// The plate jumps a hair when something on it is thrown.
    kick: f32,
    awake: f32,
    time: f32,
    /// How far the box is up in view, 0..1.
    raised: f32,
}

impl Switches {
    /// The console as it is found: everything already where it rests.
    pub fn found(game: &Game) -> Self {
        let mut found = Self { raised: 1.0, ..Default::default() };
        found.step(game, 0.0);
        found
    }

    /// Once a displayed frame. Levers follow the hand, needles follow the machine.
    pub fn step(&mut self, game: &Game, dt: f32) {
        let now = Reading::of(game);
        if !self.primed {
            // The box opens as the rover stands: nothing was thrown.
            self.primed = true;
            self.knob.at = now.knob;
            self.valve.at = now.valve;
            self.lamps.at = now.lamps;
            self.kpa.at = now.kpa;
            self.celsius.at = now.celsius;
            self.speed.at = now.kmh;
            self.charge.at = now.charge;
            self.draw.at = now.draw;
            self.lamp_glow = now.lit as u8 as f32;
        } else if self.last.is_some_and(|was| (was.knob, was.valve, was.lamps) != (now.knob, now.valve, now.lamps)) {
            self.kick = 1.0;
            self.awake = LINGER;
        }
        self.scope.record(game.rover.power_w, now.budget, dt);
        self.last = Some(now);
        self.time += dt;
        self.knob.step(now.knob, dt);
        self.valve.step(now.valve, dt);
        self.lamps.step(now.lamps, dt);
        let ease = |shown: &mut f32, to: f32, tau: f32| *shown += (to - *shown) * (dt / tau).min(1.0);
        self.kpa.step(now.kpa, dt);
        self.celsius.step(now.celsius, dt);
        self.speed.step(now.kmh, dt);
        self.charge.step(now.charge, dt);
        self.draw.step(now.draw, dt);
        // A filament warms quicker than it cools.
        let glow = |shown: &mut f32, on: bool| ease(shown, on as u8 as f32, if on { 0.06 } else { 0.22 });
        glow(&mut self.pump_glow, now.pumping);
        glow(&mut self.limit_glow, now.limited);
        glow(&mut self.lamp_glow, now.lit);
        // A dip as the motors take up is nothing to mention.
        let turning = if self.sagging { now.volts > power::WEAK + 0.4 || now.charge <= 0.0 } else { now.charge > 0.0 && now.volts < power::WEAK - 0.2 };
        self.sag = if turning { self.sag + dt } else { 0.0 };
        if self.sag > if self.sagging { 0.25 } else { 0.5 } {
            (self.sagging, self.sag) = (!self.sagging, 0.0);
        }
        self.kick = (self.kick - dt * 9.0).max(0.0);
        self.awake = (self.awake - dt).max(0.0);
    }

    /// Whether there is anything on the box worth a glance on the Quiet
    /// dashboard: a switch just thrown, air on the move or a hot drive.
    pub fn busy(&self) -> bool {
        self.last.is_none_or(|r| self.awake > 0.0 || r.kpa != if r.valve > 0.0 { 90.0 } else { 30.0 } || r.celsius >= 65.0)
    }

    /// Slide the box up into view, or down out of it.
    pub fn raise(&mut self, up: bool, dt: f32) {
        self.raised += (up as u8 as f32 - self.raised) * (dt * 11.0).min(1.0);
    }

    pub(super) fn raised(&self) -> f32 {
        self.raised
    }

    pub(super) fn now(&self) -> Option<Reading> {
        self.last
    }

    pub(super) fn kick(&self) -> f32 {
        self.kick
    }

    /// The batteries are being asked for more than they have (`power.rs`).
    pub(super) fn sagging(&self) -> bool {
        self.sagging
    }

    /// How long the console has been going, s.
    pub(super) fn time(&self) -> f32 {
        self.time
    }

    /// The flasher every blinking lamp is wired to.
    pub(super) fn beat(&self) -> bool {
        self.time.fract() < 0.5
    }

    /// Drive knob, tyre valve, lamp switch.
    pub(super) fn levers(&self) -> [f32; 3] {
        [self.knob.at, self.valve.at, self.lamps.at]
    }

    /// Pump, cutback, headlamps.
    pub(super) fn glows(&self) -> [f32; 3] {
        [self.pump_glow, self.limit_glow, self.lamp_glow]
    }

    pub(super) fn speed(&self) -> f32 {
        self.speed.at
    }

    pub(super) fn charge(&self) -> f32 {
        self.charge.at
    }

    pub(super) fn draw(&self) -> f32 {
        self.draw.at
    }

    pub(super) fn celsius(&self) -> f32 {
        self.celsius.at
    }

    /// The compressor shakes its needle as it works.
    pub(super) fn kpa(&self) -> f32 {
        self.kpa.at + self.pump_glow * (self.time * 46.0).sin() * 1.4
    }

    /// Where the three controls and three lamps stand, for a playtest report.
    pub fn report(&self) -> [f32; 6] {
        [self.knob.at, self.valve.at, self.lamps.at, self.pump_glow, self.limit_glow, self.lamp_glow]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::rover::Controls;

    fn frames(s: &mut Switches, game: &mut Game, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            game.tick(&Controls::default(), 1.0 / 60.0);
            s.step(game, 1.0 / 60.0);
        }
    }

    #[test]
    fn scope_preserves_short_loads_across_samples_and_rolls_off_old_data() {
        let mut scope = Scope::default();
        scope.record(0.0, 0.5, 0.125);
        scope.record(800.0, 0.5, 0.25);
        scope.record(100.0, 1.0, 0.125);
        assert_eq!(scope.samples, [(400.0, 0.5), (450.0, 1.0)]);
        scope.record(0.0, 1.0, 7.75);
        assert_eq!(scope.samples.len(), 32);
        assert_eq!(scope.samples[0], (450.0, 1.0));
    }

    #[test]
    fn the_lever_goes_at_once_and_the_needle_follows_the_pump() {
        let mut game = Game::new(42);
        let mut s = Switches::default();
        frames(&mut s, &mut game, 0.5);
        assert!(!s.busy(), "nothing has been thrown on a rover standing at road pressure");
        assert_eq!((s.valve.at, s.kick), (1.0, 0.0));

        // Down for soft ground: the lever is home in a fifth of a second,
        // the air takes three.
        game.rover.tyres.toggle();
        frames(&mut s, &mut game, 0.2);
        assert!((s.valve.at + 1.0).abs() < 0.12, "lever at {}", s.valve.at);
        assert!(s.kpa.at > 80.0 && s.busy());
        frames(&mut s, &mut game, 3.5);
        assert!((s.kpa.at - 30.0).abs() < 1.0 && s.pump_glow < 0.05);

        // Back up: the pump lamp burns until the needle is back on its mark.
        game.rover.tyres.toggle();
        frames(&mut s, &mut game, 1.0);
        assert!(s.pump_glow > 0.9 && s.kpa.at < 50.0);
        frames(&mut s, &mut game, 6.0);
        assert!(s.pump_glow < 0.1 && (s.kpa.at - 90.0).abs() < 1.0);
        frames(&mut s, &mut game, LINGER);
        assert!(!s.busy());
    }

    #[test]
    fn dead_electrics_leave_the_lever_thrown_and_the_machine_unmoved() {
        let mut game = Game::new(42);
        let mut s = Switches::default();
        game.rover.tyres.toggle();
        frames(&mut s, &mut game, 4.0);
        // Water in the electrics: the depot's post cannot help with that.
        game.rover.flooded = true;
        game.rover.tyres.toggle();
        if !game.lights_asked() {
            game.toggle_lights();
        }
        frames(&mut s, &mut game, 2.0);
        let now = Reading::of(&game);
        assert!((s.valve.at - 1.0).abs() < 0.05 && (s.lamps.at - 1.0).abs() < 0.05, "both levers are where the hand put them");
        assert!(now.starved && !now.pumping && !now.lit);
        assert!(s.kpa.at < 31.0 && s.pump_glow < 0.05 && s.lamp_glow < 0.05, "and nothing came on");
        assert!(s.busy(), "which is worth showing until it is put right");
    }

    #[test]
    fn the_knob_clicks_round_its_three_detents() {
        let mut game = Game::new(42);
        let mut s = Switches::default();
        frames(&mut s, &mut game, 0.1);
        for stop in [-1.0, 1.0, 0.0] {
            game.rover.drive.cycle();
            s.step(&game, 1.0 / 60.0);
            assert_eq!(s.kick, 1.0 - 9.0 / 60.0, "the plate jumps on the frame it is thrown");
            frames(&mut s, &mut game, 0.3);
            assert!((s.knob.at - stop).abs() < 0.05);
        }
    }
}
