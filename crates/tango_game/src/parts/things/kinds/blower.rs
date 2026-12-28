// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The drive blower: a long drum fan in a dented tin shroud with a faded
//! orange cover, open along the
//! back so the drum can be seen turning. Fitted, it is this same thing
//! riding on the back of the lid, so it looks the same on and off the rover.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let tin = materials.add(StandardMaterial { base_color: srgb(0x8f989a), perceptual_roughness: 0.55, metallic: 0.5, ..default() });
        let dull = paint(materials, 0x6f7678, 0.8);
        let dark = paint(materials, 0x1d1f21, 0.9);
        let wall = 0.007;
        // The shroud: floor, ends, the wall towards the rack and a cover
        // over the front half. The back and the rest of the top stand open.
        part(commands, meshes, root, block(h.x * 2.0, wall, h.z * 2.0), tin.clone(), Transform::from_xyz(0.0, -h.y + wall * 0.5, 0.0));
        for sx in [-1.0, 1.0] {
            part(commands, meshes, root, block(wall, h.y * 2.0, h.z * 2.0), tin.clone(), Transform::from_xyz(sx * (h.x - wall * 0.5), 0.0, 0.0));
        }
        part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, wall), tin.clone(), Transform::from_xyz(0.0, 0.0, -h.z + wall * 0.5));
        // The cover wears what is left of the hut's rescue orange, with a
        // patch rubbed back to the tin and a pale band for a stores number.
        part(commands, meshes, root, block(h.x * 2.0, wall, h.z * 1.05), paint(materials, 0xc9652a, 0.85), Transform::from_xyz(0.0, h.y - wall * 0.5, -h.z * 0.475));
        part(commands, meshes, root, block(0.07, 0.002, h.z * 0.8), tin, Transform::from_xyz(-0.06, h.y + 0.0005, -h.z * 0.5).with_rotation(Quat::from_rotation_y(0.12)));
        part(commands, meshes, root, block(0.022, 0.002, h.z * 1.05), paint(materials, 0xe6dfcc, 0.85), Transform::from_xyz(0.035, h.y + 0.0006, -h.z * 0.475));
        // The motor in its can at one end, with a strap round it.
        let motor = h.x - 0.045;
        part(commands, meshes, root, block(0.062, h.y * 2.0 - 0.012, h.z * 2.0 - 0.02), dark.clone(), Transform::from_xyz(motor, 0.0, 0.004));
        part(commands, meshes, root, block(0.012, h.y * 2.0 - 0.008, h.z * 2.0 - 0.016), paint(materials, 0xd9772b, 0.7), Transform::from_xyz(motor, 0.0, 0.004));
        // A lip under the outlet.
        part(commands, meshes, root, block(h.x * 2.0 - 0.09, 0.012, 0.005), dull, Transform::from_xyz(-0.04, -h.y + 0.012, h.z - 0.0025));
        // The drum: a dark core with bright blades standing off it.
        let (radius, long) = (h.y - 0.011, h.x * 2.0 - 0.105);
        let drum = commands.spawn((Drum(0.0), Transform::from_xyz(-0.045, -0.001, h.z - radius - 0.008), Visibility::Inherited)).id();
        commands.entity(root).add_child(drum);
        part(commands, meshes, drum, Mesh::from(Cylinder::new(radius * 0.62, long)), dark, Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)));
        let blade = materials.add(StandardMaterial { base_color: srgb(0xcfd4d2), perceptual_roughness: 0.4, metallic: 0.6, ..default() });
        for k in 0..5 {
            let turn = Quat::from_rotation_x(k as f32 * std::f32::consts::TAU / 5.0);
            part(commands, meshes, drum, block(long, 0.003, radius * 0.6), blade.clone(), Transform::from_translation(turn * Vec3::new(0.0, 0.0, radius * 0.72)).with_rotation(turn * Quat::from_rotation_x(0.5)));
        }
        // The pilot lamp on the cover: dark glass, and the glow behind it.
        part(commands, meshes, root, block(0.016, 0.006, 0.016), paint(materials, 0x3a2a12, 0.4), Transform::from_xyz(motor, h.y + 0.003, -h.z * 0.5));
        let lit = materials.add(StandardMaterial { base_color: srgb(0xffb43a), emissive: LinearRgba::new(5.0, 1.9, 0.1, 1.0), ..default() });
        let glow = commands.spawn((Pilot, Mesh3d(meshes.add(block(0.013, 0.004, 0.013))), MeshMaterial3d(lit), Transform::from_xyz(motor, h.y + 0.0055, -h.z * 0.5), Visibility::Hidden)).id();
        commands.entity(root).add_child(glow);
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, (turn, ride.after(super::follow)).in_set(crate::Stage::Show));
    }
}

/// The drum, and how far round it has turned.
#[derive(Component)]
struct Drum(f32);

/// The amber glow behind the pilot lamp while the blower runs.
#[derive(Component)]
struct Pilot;

/// Fitted, it is not drawn as a part of the rover the way the bolted-down
/// fittings are: it stays this thing, in sight on its mount.
fn ride(play: Res<crate::Play>, mut views: Query<(&ItemView, &mut Visibility)>) {
    for (view, mut visibility) in &mut views {
        if play.game.items.get(view.0).is_some_and(|it| it.kind == ItemKind::Blower) {
            visibility.set_if_neq(Visibility::Visible);
        }
    }
}

/// Flat out, rad/s: slow enough that the blades are seen going round.
const FLAT_OUT: f32 = 21.0;

/// The drum turns as fast as the blower is running (`Drive::fan`), and the
/// pilot lamp burns while it does.
fn turn(time: Res<Time>, play: Res<crate::Play>, mut drums: Query<(&mut Drum, &mut Transform)>, mut pilots: Query<&mut Visibility, With<Pilot>>) {
    let fan = play.game.rover.drive.fan();
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    for (mut drum, mut t) in &mut drums {
        if fan > 0.0 && dt > 0.0 {
            drum.0 = (drum.0 + fan * FLAT_OUT * dt) % std::f32::consts::TAU;
            t.rotation = Quat::from_rotation_x(drum.0);
        }
    }
    for mut pilot in &mut pilots {
        pilot.set_if_neq(if fan > 0.05 { Visibility::Inherited } else { Visibility::Hidden });
    }
}
