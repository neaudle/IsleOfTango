// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A canvas rucksack with a rolled blanket on top, on the back of anybody
//! who is between islands or over on the one they do not live on.

use crate::people_view::{Bone, Puppet};
use bevy::prelude::*;

/// On whose back it is.
#[derive(Component)]
struct Rucksack(usize);

/// Canvas, by turns.
const CANVAS: [u32; 4] = [0xb08a4a, 0x5f7a5a, 0x9a5a48, 0x56708a];

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (pack, show).chain().in_set(crate::Stage::Show));
}

/// Make one for each of them, once their body is there to hang it on.
fn pack(mut commands: Commands, play: Res<crate::Play>, puppets: Query<(&Puppet, &Children), Added<Puppet>>, bones: Query<&Bone>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for (puppet, children) in &puppets {
        let Some(torso) = children.iter().find(|c| bones.get(*c).is_ok_and(|b| *b == Bone::Torso)) else { continue };
        let Some(p) = play.game.people.get(puppet.who) else { continue };
        let (h, k) = (p.build.height, p.build.bulk);
        let mut paint = |hex: u32| materials.add(StandardMaterial { base_color: crate::scene::srgb(hex), perceptual_roughness: 0.95, ..default() });
        let (canvas, strap, wool) = (paint(CANVAS[puppet.who % CANVAS.len()]), paint(0x4a3626), paint(0xc8bca0));
        let root = commands
            .spawn((Rucksack(puppet.who), Transform::from_xyz(0.0, 0.17 * h, (0.075 * k + 0.055) * h), Visibility::Hidden, ChildOf(torso)))
            .id();
        let mut part = |mesh: Mesh, paint: &Handle<StandardMaterial>, at: Transform| {
            commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint.clone()), at, ChildOf(root)));
        };
        // Rounded sack, a flap over the top of it, a pocket and two buckles.
        part(Capsule3d::new(0.062 * h, 0.08 * h).into(), &canvas, Transform::from_scale(Vec3::new(1.35, 1.0, 0.85)));
        part(Cuboid::new(0.15 * h, 0.05 * h, 0.1 * h).into(), &canvas, Transform::from_xyz(0.0, 0.07 * h, 0.008 * h).with_rotation(Quat::from_rotation_x(0.2)));
        part(Cuboid::new(0.09 * h, 0.055 * h, 0.03 * h).into(), &canvas, Transform::from_xyz(0.0, -0.035 * h, 0.055 * h));
        for side in [-1.0, 1.0] {
            part(Cuboid::new(0.012 * h, 0.1 * h, 0.008 * h).into(), &strap, Transform::from_xyz(side * 0.04 * h, 0.03 * h, 0.06 * h));
        }
        // The blanket, rolled and strapped across the top.
        part(Capsule3d::new(0.032 * h, 0.16 * h).into(), &wool, Transform::from_xyz(0.0, 0.122 * h, 0.0).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)));
        for side in [-1.0, 1.0] {
            part(Cylinder::new(0.034 * h, 0.014 * h).into(), &strap, Transform::from_xyz(side * 0.04 * h, 0.122 * h, 0.0).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)));
        }
    }
}

fn show(play: Res<crate::Play>, mut sacks: Query<(&Rucksack, &mut Visibility)>) {
    for (sack, mut seen) in &mut sacks {
        let on = play.game.people.get(sack.0).is_some_and(|p| p.travelling());
        seen.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}
