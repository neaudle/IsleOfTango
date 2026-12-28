// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The line winch: a cord drum between two steel cheeks on a rescue-orange
//! plate, its motor in a can at one side, a roller where the cord leaves
//! and a lever with a pale knob that stands where the driver put it. Fitted,
//! it is this same thing on the front of the lid. The hook hangs under the
//! roller while it is home; off the drum it is out in the world on its cord
//! (`winch_view.rs`).

use super::*;
use tango_core::winch::Lever;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let steel = materials.add(StandardMaterial { base_color: srgb(0x7d8587), perceptual_roughness: 0.5, metallic: 0.6, ..default() });
        let dark = paint(materials, 0x1d1f21, 0.9);
        let orange = paint(materials, 0xc9652a, 0.85);
        let cord = paint(materials, 0xe2702c, 0.9);
        let across = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        // The plate it is bolted to, with a worn stores band.
        part(commands, meshes, root, block(h.x * 2.0, 0.008, h.z * 2.0), orange.clone(), Transform::from_xyz(0.0, -h.y + 0.004, 0.0));
        part(commands, meshes, root, block(0.02, 0.002, h.z * 2.0), paint(materials, 0xe6dfcc, 0.85), Transform::from_xyz(-h.x + 0.02, -h.y + 0.009, 0.0));
        // Two cheeks and the drum of cord between them.
        let radius = h.y - 0.008;
        let wide = 0.07;
        let drum_x = -0.022;
        for side in [-1.0, 1.0] {
            part(commands, meshes, root, block(0.006, h.y * 2.0 - 0.006, h.z * 1.5), steel.clone(), Transform::from_xyz(drum_x + side * (wide * 0.5 + 0.003), 0.001, 0.008));
        }
        let drum = commands.spawn((Drum(0.0), Transform::from_xyz(drum_x, 0.002, 0.008), Visibility::Inherited)).id();
        commands.entity(root).add_child(drum);
        part(commands, meshes, drum, Mesh::from(Cylinder::new(radius * 0.86, wide)), cord.clone(), Transform::from_rotation(across));
        // A lashing across the coil, so the drum is seen to turn.
        part(commands, meshes, drum, block(wide * 0.9, radius * 1.78, 0.006), paint(materials, 0x8c7f5c, 0.95), Transform::IDENTITY);
        part(commands, meshes, drum, Mesh::from(Cylinder::new(radius * 0.3, wide + 0.016)), dark.clone(), Transform::from_rotation(across));
        // The motor in its can, strapped down.
        let motor = h.x - 0.026;
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.022, 0.044)), dark.clone(), Transform::from_xyz(motor, -h.y + 0.032, 0.012).with_rotation(across));
        part(commands, meshes, root, block(0.01, 0.05, 0.05), orange, Transform::from_xyz(motor, -h.y + 0.032, 0.012));
        // The roller the cord leaves over, at the front.
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.007, wide + 0.012)), steel.clone(), Transform::from_xyz(drum_x, -h.y + 0.022, -h.z + 0.008).with_rotation(across));
        // The lever, pivoting on the motor side.
        let lever = commands.spawn((Handle, Transform::from_xyz(motor, -h.y + 0.058, 0.012), Visibility::Inherited)).id();
        commands.entity(root).add_child(lever);
        part(commands, meshes, lever, block(0.006, 0.05, 0.006), steel.clone(), Transform::from_xyz(0.0, 0.025, 0.0));
        part(commands, meshes, lever, Mesh::from(Sphere::new(0.011)), paint(materials, 0xe9e2cf, 0.6), Transform::from_xyz(0.0, 0.054, 0.0));
        // The hook at home under the roller: a shank and three flukes.
        let home = commands.spawn((AtHome, Transform::from_xyz(drum_x, -h.y + 0.02, -h.z - 0.012).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)), Visibility::Inherited)).id();
        commands.entity(root).add_child(home);
        crate::winch_view::grapnel(commands, meshes, materials, home);
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, work.in_set(crate::Stage::Show));
    }
}

/// The drum, and how far round it has turned.
#[derive(Component)]
struct Drum(f32);

#[derive(Component)]
struct Handle;

/// The hook where it hangs when it is on the drum.
#[derive(Component)]
struct AtHome;

fn work(
    time: Res<Time>,
    play: Res<crate::Play>,
    mut drums: Query<(&mut Drum, &mut Transform), (Without<Handle>, Without<AtHome>)>,
    mut levers: Query<&mut Transform, (With<Handle>, Without<Drum>)>,
    mut hooks: Query<&mut Visibility, With<AtHome>>,
) {
    let winch = &play.game.winch;
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    for (mut drum, mut t) in &mut drums {
        if winch.turning != 0.0 && dt > 0.0 {
            drum.0 = (drum.0 + winch.turning / 0.03 * dt) % std::f32::consts::TAU;
            t.rotation = Quat::from_rotation_x(drum.0);
        }
    }
    let lean = match winch.lever {
        Lever::In => 0.6,
        Lever::Hold => 0.0,
        Lever::Out => -0.6,
    };
    for mut t in &mut levers {
        let to = Quat::from_rotation_x(lean);
        if t.rotation.angle_between(to) > 0.01 {
            t.rotation = t.rotation.slerp(to, (dt * 14.0).min(1.0));
        }
    }
    for mut hook in &mut hooks {
        hook.set_if_neq(if winch.stowed() { Visibility::Inherited } else { Visibility::Hidden });
    }
}
