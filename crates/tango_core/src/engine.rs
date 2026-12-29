// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The generator: a small petrol engine with a dynamo on its shaft, bolted to
//! the lid like any other part (`kit.rs`). It turns fuel into current for
//! whichever battery its wire runs to (`loom.rs`), standing still or on the
//! move. The motors get theirs first and the battery what is left over.
//!
//! It costs its weight, high up, and a tank to keep filled, and it is by far
//! the loudest thing on the rover. How far it can be heard, and what that
//! does, is in `hearing.rs`. It stops with water in it, or on its side.

use serde::{Deserialize, Serialize};

/// What the tank holds, ml, and what it gets out of each, Wh.
pub const TANK_ML: f32 = 500.0;
const WH_PER_ML: f32 = 0.9;
/// What it burns just turning over, as a share of what it burns hard at work.
const IDLES: f32 = 0.3;
/// Seconds on the starter before it catches.
pub const CATCHES: f32 = 1.4;
/// Seconds out of the water before it will start again.
const DRIES: f32 = 20.0;
/// Leaning over further than this, its fuel does not reach it (how much of up is left).
const LEANS: f32 = 0.5;
/// How fast a battery takes a charge from it, W, and the share of a charge
/// over which that tails off.
const TAKES_W: f32 = 400.0;
const TAILS: f32 = 0.08;

/// How its lever stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lever {
    #[default]
    Off,
    Low,
    Full,
}

impl Lever {
    pub const ALL: [Lever; 3] = [Lever::Off, Lever::Low, Lever::Full];

    /// So many notches along, to a stop at either end.
    pub fn notch(self, by: i32) -> Lever {
        Lever::ALL[(self as i32 + by).clamp(0, 2) as usize]
    }

    pub fn name(self) -> &'static str {
        match self {
            Lever::Off => "OFF",
            Lever::Low => "LOW",
            Lever::Full => "FULL",
        }
    }

    /// The most it gives there, W.
    pub fn watts(self) -> f32 {
        match self {
            Lever::Off => 0.0,
            Lever::Low => 130.0,
            Lever::Full => 320.0,
        }
    }

    /// How fast it turns there, as a share of flat out.
    fn revs(self) -> f32 {
        match self {
            Lever::Off => 0.0,
            Lever::Low => 0.45,
            Lever::Full => 1.0,
        }
    }

    /// How far off it can be heard there on open ground, m.
    pub fn carries(self) -> f32 {
        match self {
            Lever::Off => 0.0,
            Lever::Low => 15.0,
            Lever::Full => 45.0,
        }
    }
}

/// Why it will not run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    Wet,
    Over,
    Dry,
}

impl Fault {
    pub fn name(self) -> &'static str {
        match self {
            Fault::Wet => "WET",
            Fault::Over => "ON ITS SIDE",
            Fault::Dry => "NO FUEL",
        }
    }

    pub fn why(self) -> &'static str {
        match self {
            Fault::Wet => "There is water in the generator. It will start once that has dried out.",
            Fault::Over => "The generator gets no fuel leaning over like that.",
            Fault::Dry => "The generator's tank is empty. The drum in either workshop fills it.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Engine {
    /// Its driver wants it running, and with the lever right up.
    pub on: bool,
    pub full: bool,
    /// How fast it is turning, 0 .. 1.
    pub revs: f32,
    /// Seconds since the starter was pulled.
    pub age: f32,
    /// Seconds until it is dry enough to start.
    soaked: f32,
    /// What it is putting out, W.
    pub gives_w: f32,
    /// Only for the step: `Kit::fuel_ml` keeps it.
    #[serde(skip)]
    pub(crate) fuel_ml: f32,
    #[serde(skip)]
    over: bool,
}

/// How much a battery this full will take from it, W.
pub fn takes(charge: f32) -> f32 {
    TAKES_W * ((1.0 - charge) / TAILS).clamp(0.0, 1.0)
}

impl Engine {
    pub fn lever(&self) -> Lever {
        match (self.on, self.full) {
            (false, _) => Lever::Off,
            (_, false) => Lever::Low,
            _ => Lever::Full,
        }
    }

    /// Off, it keeps in mind which way it was last run.
    pub fn set(&mut self, lever: Lever) {
        self.on = lever != Lever::Off;
        if self.on {
            self.full = lever == Lever::Full;
        }
    }

    pub fn fault(&self) -> Option<Fault> {
        if self.soaked > 0.0 {
            Some(Fault::Wet)
        } else if self.over {
            Some(Fault::Over)
        } else {
            (self.fuel_ml <= 0.0).then_some(Fault::Dry)
        }
    }

    /// It has caught, and is not only being cranked.
    pub fn running(&self) -> bool {
        self.age > CATCHES
    }

    /// It has only just burst into life.
    pub fn barks(&self) -> bool {
        self.running() && self.age < CATCHES + 2.5
    }

    /// How far off it can be heard on open ground, m.
    pub fn carries(&self) -> f32 {
        if self.running() { self.lever().carries() } else { 0.0 }
    }

    /// The share of a tank that is left.
    pub fn fuel(&self) -> f32 {
        self.fuel_ml / TANK_ML
    }

    /// One step of it. `wants` is what the far end of its wire would take, W,
    /// and `up` how upright it stands.
    pub(crate) fn step(&mut self, wants: f32, up: f32, under: bool, dt: f32) {
        self.soaked = if under { DRIES } else { (self.soaked - dt).max(0.0) };
        self.over = up < LEANS;
        self.gives_w = 0.0;
        if !self.on || self.fault().is_some() {
            self.age = 0.0;
            self.revs = (self.revs - 1.6 * dt).max(0.0);
            return;
        }
        self.age += dt;
        let lever = self.lever();
        let to = if self.running() { lever.revs() } else { 0.12 };
        self.revs += (to - self.revs).clamp(-1.2 * dt, 1.2 * dt);
        if !self.running() {
            return;
        }
        self.gives_w = wants.clamp(0.0, lever.watts() * (self.revs / to).min(1.0));
        let burns = IDLES * lever.watts() + (1.0 - IDLES) * self.gives_w;
        self.fuel_ml = (self.fuel_ml - burns / WH_PER_ML * dt / 3600.0).max(0.0);
    }
}
