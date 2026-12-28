// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Leaving alone what has not moved.
//!
//! The engine re-places, re-measures and re-sends to the renderer whatever
//! has had its `Transform` written this frame, and everything fixed to it,
//! whether or not the new value differs from the old. A parked rover, a
//! parcel lying asleep and a shepherd three kilometres away were each
//! costing a moving thing's worth of that work every frame. Views put
//! things where the game has them through `settle`, which only writes when
//! the place really is new, and ask `in_detail` before working a small
//! movement nobody could see from where the camera stands. What is far
//! off is moved in steps too small to see (`unseen`) rather than every
//! frame.

use bevy::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// A measuring tool: with this set, everything is re-placed and posed
/// every frame as if none of this file were here. The playtest command
/// `rest off` sets it, so the same drive can be timed both ways.
pub static RESTLESS: AtomicBool = AtomicBool::new(false);

/// A machine at rest still trembles: its springs and tyres never quite
/// finish settling. Less than this, a tenth of a millimetre, is not a move.
const HAIR: f32 = 1e-4;
/// The same for a turn, as a change in any part of the rotation: a
/// hundredth of a degree or so, which moves the rover's far corner by
/// less than a hair.
const TURN: f32 = 5e-5;

pub trait Settle {
    /// Put this where `to` says, unless it is as good as there already.
    fn settle(&mut self, to: Transform) {
        self.settle_within(to, 0.0);
    }

    /// The same, for something that may be left up to `slack` metres from
    /// where it belongs because nobody could tell from here.
    fn settle_within(&mut self, to: Transform, slack: f32);
}

impl Settle for Mut<'_, Transform> {
    fn settle_within(&mut self, to: Transform, slack: f32) {
        if RESTLESS.load(Relaxed) || !rests(self, &to, slack) {
            **self = to;
        }
    }
}

fn rests(now: &Transform, to: &Transform, slack: f32) -> bool {
    // What is too far off to see a stride of is too far off to see a
    // few degrees of turn.
    let turn = if slack > HAIR { 0.03 } else { TURN };
    let slack = slack.max(HAIR);
    // The same turn can be written with every sign flipped.
    let turned = (now.rotation - to.rotation).length().min((now.rotation + to.rotation).length());
    now.translation.distance(to.translation) <= slack && (now.scale - to.scale).abs().max_element() <= slack && turned <= turn
}

/// How far out of place something `metres` away may be left before it
/// shows: a fifth of a pixel in a 900 pixel picture.
pub fn unseen(eye: &Transform, lens: &Projection, at: Vec3) -> f32 {
    let fov = match lens {
        Projection::Perspective(lens) => lens.fov,
        _ => 1.0,
    };
    if RESTLESS.load(Relaxed) { 0.0 } else { eye.translation.distance(at) * fov / 4500.0 }
}

/// Upright picture height divided by this is the smallest a thing can be
/// drawn and still have the movement of its parts show: about eight
/// pixels of a 900 pixel picture.
const SHOWS: f32 = 110.0;

/// Whether something `size` metres across at `at` is drawn large enough,
/// through this lens, for its smaller movements to be seen.
pub fn in_detail(eye: &Transform, lens: &Projection, at: Vec3, size: f32) -> bool {
    let fov = match lens {
        Projection::Perspective(lens) => lens.fov,
        _ => 1.0,
    };
    RESTLESS.load(Relaxed) || size * SHOWS > eye.translation.distance(at) * fov
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tremble_is_not_a_move_and_a_creep_is() {
        let at = Transform::from_xyz(2596.0, 22.76, 2372.0).with_rotation(Quat::from_rotation_y(2.6));
        let mut tremble = at;
        tremble.translation.y += 2e-5;
        tremble.rotation = (Quat::from_scaled_axis(Vec3::new(2e-5, 0.0, 2e-5)) * at.rotation).normalize();
        assert!(rests(&at, &tremble, 0.0));
        // A wheel turning a hair, a millimetre of creep and a slow lean all show.
        assert!(!rests(&at, &at.with_rotation(at.rotation * Quat::from_rotation_x(1e-3)), 0.0));
        assert!(!rests(&at, &at.with_translation(at.translation + Vec3::Y * 1e-3), 0.0));
        assert!(!rests(&at, &at.with_scale(Vec3::new(1.0, 1.001, 1.0)), 0.0));
        // The trembles never add up: each is measured from where it was last put.
        let far = Transform::from_xyz(2596.0, 22.76 + 3e-4, 2372.0).with_rotation(at.rotation);
        assert!(!rests(&at, &far, 0.0));
        // Across the bay, half a metre is nothing; here it is a stride.
        assert!(rests(&at, &at.with_translation(at.translation + Vec3::X * 0.5), 0.8));
    }

    #[test]
    fn a_neighbour_is_posed_across_the_yard_and_not_across_the_bay() {
        let eye = Transform::from_xyz(0.0, 1.0, 0.0);
        let wide = Projection::Perspective(PerspectiveProjection { fov: 1.05, ..default() });
        assert!(in_detail(&eye, &wide, Vec3::new(0.0, 0.0, -60.0), 1.8));
        assert!(!in_detail(&eye, &wide, Vec3::new(0.0, 0.0, -400.0), 1.8));
        // Zoomed in on the same neighbour, the movement shows again.
        let long = Projection::Perspective(PerspectiveProjection { fov: 0.3, ..default() });
        assert!(in_detail(&eye, &long, Vec3::new(0.0, 0.0, -400.0), 1.8));
    }
}
