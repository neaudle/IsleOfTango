// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The brass signal lamp, and the light it throws once it is home.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        // A brass storm lamp gone green at the seams: base, glass
        // chimney in a wire guard, a vented cap and a carrying hoop.
        let brass = materials.add(StandardMaterial { base_color: srgb(0xa98538), perceptual_roughness: 0.45, metallic: 0.7, ..default() });
        let verdigris = paint(materials, 0x5f8f7c, 0.8);
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x, 0.05)), brass.clone(), Transform::from_xyz(0.0, -h.y + 0.025, 0.0));
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x * 0.8, 0.012)), verdigris.clone(), Transform::from_xyz(0.0, -h.y + 0.056, 0.0));
        let glass = materials.add(StandardMaterial { base_color: srgb(0x6a6250), perceptual_roughness: 0.15, ..default() });
        let chimney = commands.spawn((LampGlass, Mesh3d(meshes.add(Cylinder::new(h.x * 0.62, 0.1))), MeshMaterial3d(glass), Transform::from_xyz(0.0, -h.y + 0.11, 0.0))).id();
        commands.entity(root).add_child(chimney);
        let light = PointLight { color: Color::srgb(1.0, 0.72, 0.38), intensity: 0.0, range: 14.0, radius: 0.04, shadows_enabled: false, ..default() };
        let glow = commands.spawn((LampGlow, light, Transform::from_xyz(0.0, 0.04, 0.0))).id();
        commands.entity(root).add_child(glow);
        for k in 0..4 {
            let a = k as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
            part(commands, meshes, root, block(0.006, 0.1, 0.006), brass.clone(), Transform::from_xyz(a.cos() * h.x * 0.74, -h.y + 0.11, a.sin() * h.x * 0.74));
        }
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x * 0.8, 0.03)), brass.clone(), Transform::from_xyz(0.0, -h.y + 0.175, 0.0));
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x * 0.45, 0.02)), verdigris, Transform::from_xyz(0.0, -h.y + 0.2, 0.0));
        part(commands, meshes, root, Mesh::from(Torus::new(0.022, 0.03)), brass, Transform::from_xyz(0.0, h.y - 0.012, 0.0).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, light.in_set(crate::Stage::Show));
    }
}

/// The found signal lamp's chimney and the light it throws once it is home.
#[derive(Component)]
struct LampGlass;
#[derive(Component)]
struct LampGlow;

/// Maro lights the lamp on his crate when the day goes, and it burns till morning.
fn light(
    play: Res<crate::Play>,
    glass: Query<&MeshMaterial3d<StandardMaterial>, With<LampGlass>>,
    mut glow: Query<&mut PointLight, With<LampGlow>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<Option<bool>>,
) {
    use tango_core::people::Stage;
    let home = play.game.errands.get(tango_core::island::LAMP_ERRAND).is_some_and(|e| e.stage == Stage::Done);
    let lit = home && play.game.light() < tango_core::game::DUSK;
    if *last == Some(lit) {
        return;
    }
    *last = Some(lit);
    for handle in &glass {
        if let Some(m) = materials.get_mut(&handle.0) {
            m.base_color = srgb(if lit { 0xffd890 } else { 0x6a6250 });
            m.emissive = if lit { LinearRgba::rgb(9.0, 4.6, 1.4) } else { LinearRgba::BLACK };
        }
    }
    for mut light in &mut glow {
        light.intensity = if lit { 60_000.0 } else { 0.0 };
    }
}
