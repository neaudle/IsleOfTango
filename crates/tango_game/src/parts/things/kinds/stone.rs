// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A loose stone off a bank.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        lump(commands, meshes, materials, root, thing, false);
    }
}

/// Basalt, knocked into a lump: a few rough knobs run together, all inside
/// the box the thing really is, so what a wheel meets is what is drawn.
/// Each stone is cut a little differently, by its name. Dark as the island's
/// rock is, with a pale face where it broke and yellow lichen where it
/// faced the weather, so it shows against wet gravel and against turf alike.
pub(super) fn lump(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing, broken: bool) {
    let h = thing.half;
    let seed = thing.tag.bytes().fold(17u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let r = |n: u32| ((seed.wrapping_mul(2654435761).wrapping_add(n.wrapping_mul(40503)) >> 8) & 0xff) as f32 / 255.0;
    let dark = paint(materials, 0x4f5258, 0.95);
    let mid = paint(materials, 0x686b70, 0.95);
    let pale = paint(materials, 0xb4b1a8, 0.9);
    let lichen = paint(materials, 0xc9ad3c, 1.0);
    // The body fills the box end to end; a twenty-sided knob reads as
    // broken stone, not as a ball.
    let turn = Quat::from_rotation_y(r(1) * 3.0) * Quat::from_rotation_x((r(2) - 0.5) * 0.6);
    part(commands, meshes, root, knob(), dark, Transform::from_xyz(0.0, -h.y * 0.12, 0.0).with_rotation(turn).with_scale(Vec3::new(h.x * 0.98, h.y * 0.86, h.z * 0.98)));
    // A shoulder off to one side and a crown, so no two look alike.
    let (sx, sz) = ((r(3) - 0.5) * 0.7, (r(4) - 0.5) * 0.7);
    part(commands, meshes, root, knob(), mid.clone(), Transform::from_xyz(sx * h.x, h.y * 0.18, sz * h.z).with_rotation(Quat::from_rotation_y(r(5) * 3.0) * Quat::from_rotation_z(0.5)).with_scale(Vec3::new(h.x * 0.62, h.y * 0.78, h.z * 0.6)));
    part(commands, meshes, root, knob(), mid, Transform::from_xyz(-sx * h.x * 0.8, -h.y * 0.3, -sz * h.z * 0.9).with_rotation(Quat::from_rotation_y(r(6) * 3.0)).with_scale(Vec3::new(h.x * 0.55, h.y * 0.6, h.z * 0.5)));
    if broken {
        // Where it came away from the bank: one flat, clean, pale face.
        part(commands, meshes, root, knob(), pale, Transform::from_xyz(h.x * 0.36, h.y * 0.1, h.z * 0.2).with_rotation(Quat::from_rotation_y(0.4 + r(7))).with_scale(Vec3::new(h.x * 0.6, h.y * 0.8, h.z * 0.66)));
    }
    // Lichen on the weather side.
    part(commands, meshes, root, knob(), lichen, Transform::from_xyz(-h.x * 0.3 + sx * h.x * 0.3, h.y * 0.62, -h.z * 0.25).with_rotation(Quat::from_rotation_y(r(8) * 3.0)).with_scale(Vec3::new(h.x * 0.42, h.y * 0.3, h.z * 0.36)));
}

/// A twenty-sided lump with flat faces, two units across.
fn knob() -> Mesh {
    let mut m = Sphere::new(1.0).mesh().ico(0).unwrap();
    m.duplicate_vertices();
    m.compute_flat_normals();
    m
}
