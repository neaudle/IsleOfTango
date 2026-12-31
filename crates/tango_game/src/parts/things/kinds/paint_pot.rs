// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A tin of paint with the lid long gone: bright inside, rolled at the rim, a wire
//! handle folded down and runs all round where a brush has been wiped.

use super::*;
use std::f32::consts::{PI, TAU};
use tango_core::paint::{COLOURS, hue_of, inside};

pub struct View;

/// What is in one of them.
#[derive(Component)]
struct Fill(usize);

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let r = h.x * 0.94;
        let colour = COLOURS[hue_of(thing.tag) as usize - 1];
        let tin = materials.add(StandardMaterial { base_color: srgb(0xa9b0ae), perceptual_roughness: 0.42, metallic: 0.55, cull_mode: None, ..default() });
        let wet = paint(materials, colour, 0.28);
        let label = paint(materials, 0xe9e1cc, 0.85);
        let wall = |r: f32, tall: f32| Mesh::from(ConicalFrustum { radius_top: r, radius_bottom: r, height: tall }.mesh().resolution(28).build());
        // Open at the top, so the sides are a pipe and not a drum.
        let mut side = Mesh::from(Extrusion::new(Annulus::new(r * 0.965, r), h.y * 2.0));
        side.rotate_by(Quat::from_rotation_x(PI * 0.5));
        part(commands, meshes, root, side, tin.clone(), Transform::IDENTITY);
        part(commands, meshes, root, wall(r * 0.98, 0.006), tin.clone(), Transform::from_xyz(0.0, -h.y + 0.004, 0.0));
        for y in [-h.y + 0.005, h.y - 0.004] {
            part(commands, meshes, root, Mesh::from(Torus { minor_radius: 0.0045, major_radius: r }), tin.clone(), Transform::from_xyz(0.0, y, 0.0));
        }
        let mut band = Mesh::from(Extrusion::new(Annulus::new(r, r + 0.0012), h.y * 1.05));
        band.rotate_by(Quat::from_rotation_x(PI * 0.5));
        part(commands, meshes, root, band, label, Transform::from_xyz(0.0, -h.y * 0.16, 0.0));
        // What colour it is, for whoever sees it from the side: a square on the paper, and the runs.
        for (turn, wide, top, long) in [(0.3, 0.030, 0.3, 0.052), (0.9, 0.008, 1.0, 0.075), (1.15, 0.013, 1.0, 0.045), (2.4, 0.03, 0.3, 0.052), (3.0, 0.011, 1.0, 0.098), (3.9, 0.016, 1.0, 0.06), (4.45, 0.03, 0.3, 0.052), (5.2, 0.009, 1.0, 0.085), (5.5, 0.012, 1.0, 0.04)] {
            let way = Vec3::new(f32::sin(turn), 0.0, f32::cos(turn));
            let at = way * (r + 0.001) + Vec3::Y * (h.y * top - long * 0.5);
            part(commands, meshes, root, block(wide, long, 0.005), wet.clone(), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)));
        }
        let handle = Torus { minor_radius: 0.0022, major_radius: r * 1.04 }.mesh().angle_range(0.0..=PI).build();
        part(commands, meshes, root, handle, tin, Transform::from_xyz(0.0, h.y * 0.72, 0.0).with_rotation(Quat::from_rotation_x(0.42)));
        let fill = commands.spawn((Fill(thing.index), Mesh3d(meshes.add(Cylinder::new(r * 0.95, 0.004).mesh().resolution(24).build())), MeshMaterial3d(wet), Transform::from_rotation(Quat::from_rotation_y(TAU / 7.0)), Visibility::Inherited)).id();
        commands.entity(root).add_child(fill);
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, fill.in_set(crate::Stage::Show));
    }
}

fn fill(play: Res<crate::Play>, mut fills: Query<(&Fill, &mut Transform)>) {
    for (f, mut t) in &mut fills {
        let Some(it) = play.game.items.get(f.0) else { continue };
        // The last of it always sticks to the bottom.
        let tall = 0.012 + (it.half.y * 2.0 - 0.03) * inside(it);
        t.settle(Transform::from_xyz(0.0, -it.half.y + tall, 0.0));
    }
}
