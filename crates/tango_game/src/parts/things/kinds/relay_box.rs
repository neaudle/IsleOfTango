// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The relay box: a bakelite tray with two relays under a clear lid, each
//! with a lamp over it, and a row of screws along the front for the wires.
//! `relay_view.rs` hangs the same box on the rover's tail.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        case(commands, meshes, materials, root);
        tag(commands, meshes, materials, root, thing, Vec3::new(0.0, thing.half.y, 0.008));
    }
}

/// Lying on its back. Gives the glass of the two lamps.
pub fn case(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity) -> [Handle<StandardMaterial>; 2] {
    let bakelite = paint(materials, 0x4a2a1c, 0.45);
    let steel = paint(materials, 0x9a9d96, 0.5);
    let copper = materials.add(StandardMaterial { base_color: srgb(0xb4683a), perceptual_roughness: 0.4, metallic: 0.6, ..default() });
    let card = paint(materials, 0xe4dcc0, 0.95);
    part(commands, meshes, root, block(0.084, 0.012, 0.048), bakelite.clone(), Transform::from_xyz(0.0, -0.009, 0.0));
    for x in [-0.0395, 0.0395] {
        part(commands, meshes, root, block(0.005, 0.02, 0.048), bakelite.clone(), Transform::from_xyz(x, 0.004, 0.0));
    }
    let across = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let lamps = [-0.019, 0.019].map(|x| {
        // The coil, the plate it pulls down and the number inked under it.
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.0075, 0.021)), copper.clone(), Transform::from_xyz(x, 0.004, 0.0).with_rotation(across));
        part(commands, meshes, root, block(0.027, 0.0025, 0.009), steel.clone(), Transform::from_xyz(x, 0.0125, -0.003));
        part(commands, meshes, root, block(0.018, 0.001, 0.006), card.clone(), Transform::from_xyz(x, -0.002, 0.0125));
        for dx in [-0.009, 0.0, 0.009] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.0028, 0.004)), steel.clone(), Transform::from_xyz(x + dx, -0.002, 0.0195));
        }
        let glass = paint(materials, 0x4a1d12, 0.25);
        part(commands, meshes, root, Mesh::from(Sphere::new(0.0065)), glass.clone(), Transform::from_xyz(x, 0.0085, -0.0165));
        glass
    });
    let lid = materials.add(StandardMaterial { base_color: srgb(0xdfe8e2).with_alpha(0.13), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.12, ..default() });
    part(commands, meshes, root, block(0.084, 0.0015, 0.048), lid, Transform::from_xyz(0.0, 0.0148, 0.0));
    lamps
}
