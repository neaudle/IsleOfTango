// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's electrics: what the batteries can give, not only how much is
//! in them. The harder they are drawn on, and the emptier they are, the lower
//! the voltage falls. The motors weaken first of all. Then the little
//! converter that feeds the lamps, the camera, the blower and the tyre pump
//! runs short, and everything on it suffers until something is switched off.
//!
//! A stock cooler on a decent charge never gets there. Boost up a hill on
//! half a battery does, and so do six wheels or a winch on top. A second
//! pack (`kit.rs`) shares the load, so both sag far less.

/// What the cooler's own battery holds, and the second pack, Wh.
pub const OWN_WH: f32 = 120.0;
pub const PACK_WH: f32 = 150.0;
/// What is left in the second pack when it is found, Wh.
pub const FOUND_WH: f32 = 90.0;

/// Below this the motors get less than they ask for, V.
pub const WEAK: f32 = 19.0;
/// And at this, next to nothing.
const DEAD: f32 = 16.5;
/// The converter gives this much, W, down to `STEADY` volts, less and less
/// below that, and drops out altogether at `OUT`. Weakened motors hold a low
/// battery near 18 V, and there it still feeds the camera, but not the lamps
/// as well.
pub const CONVERTER_W: f32 = 110.0;
const STEADY: f32 = 19.5;
const OUT: f32 = 17.85;
/// The motors turn as fast as they ever do above this, V.
const FULL_SPEED: f32 = 21.0;

/// What the batteries stand at with nothing drawing on them, V: a steep fall
/// at the very end, and a long gentle one before it.
pub fn rested(charge: f32) -> f32 {
    18.0 + 3.2 * (1.0 - (-12.0 * charge).exp()) + 4.0 * charge
}

/// Resistance of the batteries, ohm. Two side by side share the current.
fn resistance(pack: bool) -> f32 {
    if pack { 0.07 } else { 0.16 }
}

/// What they stand at while giving this many watts, V.
pub fn under(charge: f32, pack: bool, watts: f32) -> f32 {
    let open = rested(charge);
    let spare = open * open - 4.0 * resistance(pack) * watts.max(0.0);
    // Past half the voltage they can give no more, whatever is asked.
    0.5 * (open + spare.max(0.0).sqrt())
}

/// The most they can give before the motors go weak, W.
pub fn budget(charge: f32, pack: bool) -> f32 {
    (WEAK * (rested(charge) - WEAK) / resistance(pack)).max(0.0)
}

/// The share of their torque the motors can still make.
pub fn vigour(volts: f32) -> f32 {
    ((volts - DEAD) / (WEAK - DEAD)).clamp(0.2, 1.0)
}

/// The share of their speed the motors can still reach.
pub fn pace(volts: f32) -> f32 {
    (volts / FULL_SPEED).min(1.0)
}

/// How well the converter feeds what is switched on, 0..1.
pub fn rail(volts: f32, watts: f32) -> f32 {
    let gives = CONVERTER_W * ((volts - OUT) / (STEADY - OUT)).clamp(0.0, 1.0);
    // There is always enough left to see and steer by.
    (gives / watts.max(1.0)).clamp(0.25, 1.0)
}
