// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hosed down by a rover (`game/washer.rs`). Anybody grown takes it about as
//! well as being driven into, and a child thinks it is the best thing that
//! has happened all week.

use super::*;

/// How much of somebody's patience a second of it at close range uses up.
const SOAKS: f32 = 0.55;

/// A step of water, `by` being seconds of it at full strength.
pub(crate) fn drench(p: &mut Resident, from: Vec3, by: f32) {
    p.gaze = Some(from);
    if p.young {
        // They laugh for as long as it goes on, and a moment after.
        p.amused = p.amused.max(1.2);
        return;
    }
    p.hurt(SOAKS * by);
    p.cross = p.cross.max(balance::SORE);
    if p.free() {
        // It stops them in their tracks.
        p.doing = Doing::Pause(0.0);
    }
}
