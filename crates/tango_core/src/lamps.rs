// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Street lamps, and the cells they burn on. Each has a cradle on its pole for
//! one, and with nothing in that it stays dark. Every lamp is a `Work` with one
//! place in it (`works.rs`), so Chompy can put a cell in, and one left on the
//! ground near by is put in by whoever is nearest.
//!
//! What a light is good for is not decided here. Ask `Game::lamplit` whether
//! there is one to see by, wherever the dark would put a stop to something.

use crate::cargo::ItemKind;
use crate::game::{DUSK, Game};
use crate::people::Put;
use crate::works::Work;
use crate::world::{Look, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// Where the middle of a cell in the cradle is: in front of the pole, under the
/// arm, and up from the ground, m. That is the side the road is, where it is seen
/// and there is somewhere level to stop.
pub const CRADLE: Vec2 = Vec2::new(0.17, 0.42);
/// Where somebody stands to put one in, m in front of the pole.
const STAND: f32 = 0.85;
/// How long it takes them to do up the clamps, s.
const CLAMPS: f32 = 1.4;
/// How near a cell has to be left before anybody takes it to be for the lamp, m.
pub(crate) const LEFT_BY: f32 = 12.0;
/// How far a lamp is light enough to do anything by, m.
const LIGHTS: f32 = 18.0;

/// Every lamp there is, as somewhere for a cell to go.
pub(crate) fn all(world: &World) -> impl Iterator<Item = Work> {
    world.obstacles.iter().filter(|o| o.look == Look::StreetLamp).map(|pole| {
        let (x, z) = (pole.centre.x, pole.centre.z);
        let before = |far: f32| Vec2::new(x, z) + pole.dir_to_world(Vec3::Z).xz() * far;
        let (at, foot) = (before(CRADLE.x), world.height(x, z));
        let put = Put { at: Vec3::new(at.x, foot + CRADLE.y, at.y), stand: before(STAND), lie: Quat::from_rotation_y(pole.yaw), fix: CLAMPS };
        Work { centre: Vec2::new(x, z), wants: ItemKind::Cell, places: vec![put] }
    })
}

impl Game {
    /// Which lamps are burning just now.
    pub(crate) fn see_lamps(&mut self) {
        self.lamplight.clear();
        if self.light() < DUSK {
            let burning = self.works.iter().filter(|w| w.wants == ItemKind::Cell && w.up(&self.items) > 0);
            self.lamplight.extend(burning.map(|w| w.centre));
        }
    }

    /// Whether there is a street lamp to see by here.
    pub fn lamplit(&self, at: Vec2) -> bool {
        near(&self.lamplight, at)
    }
}

/// The same, for whoever has only got the lamps.
pub(crate) fn near(burning: &[Vec2], at: Vec2) -> bool {
    burning.iter().any(|l| l.distance(at) < LIGHTS)
}
