// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Making something of what the rover has just done in front of them
//! (`leaps`): arms up and jumping, or doubled up laughing.

use super::*;

/// Seconds of making a fuss, and of laughing.
const FUSS: f32 = 2.6;
pub(super) const LAUGH: f32 = 2.6;
/// One this near the best they have seen is as good as that, as a part of it.
const AS_GOOD: f32 = 0.93;

/// Jumping up and down over something other than a goal.
pub(super) fn at_it(p: &Resident) -> bool {
    matches!(p.doing, Doing::Cheering(_)) && p.game.is_none()
}

impl Resident {
    /// It flew this far. A shorter one gets a wave, unless it went upside down.
    pub(crate) fn cheer(&mut self, at: Vec3, long: f32, inverted: bool) {
        let best = self.news.flown;
        self.news.flown = best.max(long);
        thanks::wave(self);
        self.gaze = Some(at);
        let could = self.free() || matches!(self.doing, Doing::Football | Doing::Cheering(_));
        if could && self.carrying.is_none() && (inverted || long >= best * AS_GOOD) {
            self.doing = Doing::Cheering(0.0);
        }
    }

    pub(crate) fn laugh_at(&mut self, at: Vec3) {
        self.gaze = Some(at);
        if self.free() || self.doing == Doing::Football {
            self.laugh = LAUGH;
        }
    }

    /// How far through a laugh they are, 0 to 1, if something they saw has set them off.
    pub fn laughs(&self) -> Option<f32> {
        (self.laugh > 0.0).then(|| 1.0 - self.laugh / LAUGH)
    }
}

/// One step of it, and then back to whatever they were at.
pub(super) fn step(p: &mut Resident, rover: Vec3, t: f32, dt: f32) {
    p.speed = (p.speed - 5.0 * dt).max(0.0);
    p.gaze = Some(rover);
    p.turn(heading_to(rover.xz() - p.at()), dt);
    p.doing = if t + dt > FUSS { Doing::Walking } else { Doing::Cheering(t + dt) };
}

/// Eyes on the rover, or on the stake. How far down on their haunches they want to be.
pub(super) fn attend(p: &mut Resident, rover: Vec3) -> f32 {
    match p.doing {
        Doing::At(Act::Watch) if p.talk.is_none() => p.gaze = Some(rover),
        Doing::At(Act::Plant) => {
            let foot = p.pos + p.forward() * 0.5;
            (p.gaze, p.reach) = (Some(foot + Vec3::Y * 0.2), Some(foot + Vec3::Y * 0.38 * p.build.height));
            return 0.75;
        }
        // A stone is set down, and not pushed in.
        Doing::At(Act::Stone) => {
            let foot = p.pos + p.forward() * 0.5;
            (p.gaze, p.reach) = (Some(foot), Some(foot + Vec3::Y * 0.2));
            return 0.85;
        }
        _ => {}
    }
    0.0
}
