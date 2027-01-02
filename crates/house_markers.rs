// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The on-disk format shared by the importer and simulation. Keep prop names
// here so adding a file never renumbers slots in other assets.
use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub enum Marker {
    Wall(Vec3, Vec3, bool),
    Furniture(Vec3, Vec3),
    Vault(Vec3, Vec3, bool),
    Floor(Vec2, Vec2),
    Door(Vec3),
    Stand(Vec3, Vec2),
    Sit(Vec3, Vec2),
    Lie(Vec3, Vec2),
    Pane(Vec3, Vec3, Vec2),
    Flue(Vec3),
    Prop(Vec3, Quat, Vec<String>),
}
