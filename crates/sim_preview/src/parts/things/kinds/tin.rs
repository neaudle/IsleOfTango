// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A dinner tin, and the cloth over it while dinner is inside.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        // A round enamel dinner tin, cream with a blue rim, chipped,
        // with a wire handle. Full, it has a red cloth knotted over it.
        let enamel = paint(materials, 0xe8e2cf, 0.45);
        let blue = paint(materials, 0x2f5d8a, 0.45);
        let wire = paint(materials, 0x4a4d50, 0.5);
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x, h.y * 2.0 - 0.03)), enamel.clone(), Transform::from_xyz(0.0, -0.015, 0.0));
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x + 0.004, 0.012)), blue.clone(), Transform::from_xyz(0.0, h.y - 0.036, 0.0));
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x - 0.004, 0.022)), enamel, Transform::from_xyz(0.0, h.y - 0.02, 0.0));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.014, 0.012)), blue, Transform::from_xyz(0.0, h.y - 0.006, 0.0));
        part(commands, meshes, root, block(0.02, 0.016, 0.03), paint(materials, 0x23262a, 0.6), Transform::from_xyz(h.x - 0.004, 0.0, 0.03));
        for sx in [-1.0, 1.0] {
            part(commands, meshes, root, block(0.005, 0.05, 0.005), wire.clone(), Transform::from_xyz(sx * (h.x + 0.004), h.y - 0.05, 0.0));
        }
        let cloth = commands.spawn((TinCloth(thing.index), Transform::IDENTITY, Visibility::Inherited)).id();
        commands.entity(root).add_child(cloth);
        let red = paint(materials, 0xb5382e, 0.95);
        part(commands, meshes, cloth, Mesh::from(Sphere::new(h.x + 0.012)), red.clone(), Transform::from_xyz(0.0, h.y - 0.04, 0.0).with_scale(Vec3::new(1.0, 0.42, 1.0)));
        part(commands, meshes, cloth, Mesh::from(Sphere::new(0.024)), red.clone(), Transform::from_xyz(0.0, h.y + 0.012, 0.0));
        for (sx, tilt) in [(-1.0, 0.5), (1.0, -0.5)] {
            part(commands, meshes, cloth, block(0.05, 0.006, 0.026), red.clone(), Transform::from_xyz(sx * 0.03, h.y + 0.022, 0.0).with_rotation(Quat::from_rotation_z(tilt)));
        }
        part(commands, meshes, cloth, block(h.x * 2.0 + 0.03, 0.004, 0.02), paint(materials, 0xf0e8d8, 0.95), Transform::from_xyz(0.0, h.y - 0.028, 0.03));
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, cloths.in_set(crate::Stage::Show));
    }
}

/// The cloth tied over a dinner tin while dinner is in it.
#[derive(Component)]
struct TinCloth(usize);

/// A tin shows whether it is on its way up or on its way back.
fn cloths(play: Res<crate::Play>, mut cloths: Query<(&TinCloth, &mut Visibility)>) {
    for (cloth, mut visibility) in &mut cloths {
        let full = play.game.tins.iter().any(|t| t.item == cloth.0 && t.full);
        visibility.set_if_neq(if full { Visibility::Inherited } else { Visibility::Hidden });
    }
}
