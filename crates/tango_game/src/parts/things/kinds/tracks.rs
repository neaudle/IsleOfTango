// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tracks off the rover: both belts squashed flat side by side, with the
//! steering gear's case stowed between them, and two straps drawn in round the
//! middle for a claw to take. On the wheels they are `belt_view.rs`.

use super::*;
use crate::belt_view::{around, link, place, stand};

pub struct View;

const LINKS: usize = 26;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let mut metal = |hex: u32, rough: f32, metallic: f32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic, ..default() });
        let (case, alloy) = (metal(0x7d6a35, 0.75, 0.2), metal(0x9a9d96, 0.5, 0.5));
        let rubber = paint(materials, 0x1f1e1d, 0.95);
        let strap = paint(materials, 0xc9622f, 0.9);
        let wide = h.x - 0.022;
        let r = h.y * 0.94;
        for sx in [-1.0, 1.0] {
            let x = sx * (h.x - wide * 0.5);
            // One lies a little askew of the other.
            let (a, b) = (Vec2::new(r - h.z, sx * 0.003), Vec2::new(h.z - r - 0.01, 0.0));
            let pitch = around(a, b, r) / LINKS as f32;
            for n in 0..LINKS {
                part(commands, meshes, root, link(wide, pitch * 1.06), rubber.clone(), stand(x, place(a, b, r, (n as f32 + sx * 0.2) * pitch)));
            }
        }
        // The gear that turns one against the other.
        part(commands, meshes, root, block(h.x * 1.5, 0.07, 0.11), case, Transform::from_xyz(0.0, 0.0, 0.03));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.022, h.x * 1.9)), alloy, Transform::from_xyz(0.0, 0.0, 0.03).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)));
        for z in [-0.035, 0.035] {
            for sy in [-1.0, 1.0] {
                part(commands, meshes, root, block(h.x * 2.0 + 0.008, 0.004, 0.022), strap.clone(), Transform::from_xyz(0.0, sy * (h.y - 0.001), z));
            }
            for sx in [-1.0, 1.0] {
                part(commands, meshes, root, block(0.004, h.y * 2.0, 0.022), strap.clone(), Transform::from_xyz(sx * (h.x + 0.002), 0.0, z));
            }
        }
        tag(commands, meshes, materials, root, thing, Vec3::new(0.0, h.y + 0.004, 0.0));
    }
}
