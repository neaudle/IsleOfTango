// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The second pack: the jetty charger's old one, its yellow gone chalky, one
//! corner taped over and a new strap round it. Four pips on the top show
//! what it stands at, so on the lid they go out one by one as the rover
//! works it hard and come back when it eases off.

use super::*;
use tango_core::power;

pub struct View;

/// The pips light at these, V.
const PIPS: [f32; 4] = [18.6, 20.0, 21.6, 23.0];

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let grey = paint(materials, 0x54585a, 0.85);
        let yellow = paint(materials, 0xb89a4a, 0.95);
        let dark = paint(materials, 0x1c1d1f, 0.8);
        let strap = paint(materials, 0xd96a2b, 0.9);
        // A case in two halves with a lip where they meet.
        part(commands, meshes, root, block(h.x * 2.0 - 0.006, h.y * 2.0 - 0.012, h.z * 2.0 - 0.006), yellow, Transform::from_xyz(0.0, -0.002, 0.0));
        part(commands, meshes, root, block(h.x * 2.0, 0.01, h.z * 2.0), grey.clone(), Transform::from_xyz(0.0, 0.012, 0.0));
        part(commands, meshes, root, block(h.x * 2.0, 0.01, h.z * 2.0), grey.clone(), Transform::from_xyz(0.0, 0.005 - h.y, 0.0));
        part(commands, meshes, root, block(h.x * 2.0 - 0.014, 0.008, h.z * 2.0 - 0.014), grey, Transform::from_xyz(0.0, h.y - 0.007, 0.0));
        // Stiffening ribs down the long sides, and tape over a split corner.
        for side in [-1.0, 1.0] {
            for z in [-0.055, 0.0, 0.055] {
                part(commands, meshes, root, block(0.004, h.y * 1.2, 0.008), dark.clone(), Transform::from_xyz(side * (h.x - 0.002), -0.012, z));
            }
        }
        part(commands, meshes, root, block(0.034, 0.05, 0.036), paint(materials, 0xa9aba6, 0.7), Transform::from_xyz(h.x - 0.0165, -0.006, h.z - 0.0175));
        // The strap goes right round, with a buckle on top.
        part(commands, meshes, root, block(h.x * 2.0 + 0.003, h.y * 2.0, 0.02), strap, Transform::from_xyz(0.0, 0.0, 0.03));
        part(commands, meshes, root, block(0.026, 0.004, 0.028), paint(materials, 0x9aa09f, 0.4), Transform::from_xyz(0.018, h.y, 0.03));
        // Two capped terminals and the lead that ties it in.
        for (x, hex) in [(-0.024, 0xb0362c), (0.024, 0x202124)] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.009, 0.012)), paint(materials, hex, 0.5), Transform::from_xyz(x, h.y + 0.001, -h.z + 0.022));
        }
        let across = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.0045, 0.048)), dark.clone(), Transform::from_xyz(0.0, h.y + 0.004, -h.z + 0.022).with_rotation(across));
        // The pips under their strip of glass.
        part(commands, meshes, root, block(0.07, 0.003, 0.014), dark, Transform::from_xyz(0.0, h.y - 0.002, -0.022));
        let lit = materials.add(StandardMaterial { base_color: srgb(0xb6f06a), emissive: LinearRgba::new(1.6, 4.2, 0.5, 1.0), ..default() });
        for (k, at) in PIPS.into_iter().enumerate() {
            let pip = commands
                .spawn((Pip { item: thing.index, at }, Mesh3d(meshes.add(block(0.01, 0.003, 0.007))), MeshMaterial3d(lit.clone()), Transform::from_xyz(-0.024 + 0.016 * k as f32, h.y, -0.022), Visibility::Hidden))
                .id();
            commands.entity(root).add_child(pip);
        }
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, show.in_set(crate::Stage::Show));
    }
}

/// One of the four lamps on the top, and the voltage it lights at.
#[derive(Component)]
struct Pip {
    item: usize,
    at: f32,
}

fn show(play: Res<crate::Play>, mut pips: Query<(&Pip, &mut Visibility)>) {
    let game = &play.game;
    for (pip, mut visibility) in &mut pips {
        let Some(item) = game.items.get(pip.item) else { continue };
        let r = &game.rover;
        let volts = if game.kit.wears(item.tag) { if r.spec.pack_apart() { r.apart_volts } else { r.volts } } else { power::rested(game.kit.pack_wh / power::PACK_WH) };
        visibility.set_if_neq(if volts > pip.at { Visibility::Inherited } else { Visibility::Hidden });
    }
}
