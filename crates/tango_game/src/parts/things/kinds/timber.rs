// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

pub struct View;

impl Rigid for View {
    const MODEL: crate::models::Model = crate::models::model!("timber.glb");

    fn orientation(tag: &str) -> Quat {
        // Turn boards over and end for end without changing the grip or collision box.
        match tag.bytes().last().unwrap_or_default() % 4 {
            0 => Quat::IDENTITY,
            1 => Quat::from_rotation_x(std::f32::consts::PI),
            2 => Quat::from_rotation_y(std::f32::consts::PI),
            _ => Quat::from_rotation_z(std::f32::consts::PI),
        }
    }
}
