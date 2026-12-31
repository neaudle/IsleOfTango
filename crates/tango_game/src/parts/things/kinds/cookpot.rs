// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cookpot: black iron with a lip gone bright from the ladle, a hoop to carry it by, and as
//! much stew in it as there is. It steams for as long as there is any.

use super::*;
use bevy::light::NotShadowCaster;
use std::f32::consts::PI;
use tango_core::cargo::ADRIFT;

pub struct View;

#[derive(Component)]
struct Stew(usize);

/// One puff of steam off it.
#[derive(Component)]
struct Puff(usize);

const PUFFS: usize = 9;
/// How long one lasts, s, and how fast it goes up, m/s.
const LASTS: f32 = 2.6;
const RISES: f32 = 0.34;
/// How far up the lip is, and how deep a full one is, in the pot's own frame, m.
const LIP: f32 = 0.055;
const FLOOR: f32 = -0.095;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let iron = materials.add(StandardMaterial { base_color: srgb(0x35343a), perceptual_roughness: 0.62, metallic: 0.25, double_sided: true, cull_mode: None, ..default() });
        let bright = materials.add(StandardMaterial { base_color: srgb(0x8f8878), perceptual_roughness: 0.4, metallic: 0.6, ..default() });
        let body = [(0.001, -0.12), (0.095, -0.12), (0.142, -0.092), (0.163, -0.045), (0.16, 0.002), (0.143, 0.036), (0.152, LIP), (0.166, LIP + 0.006), (0.16, LIP + 0.013), (0.136, 0.04), (0.146, 0.0), (0.148, -0.045), (0.128, -0.085), (0.085, -0.107), (0.001, -0.108)];
        part(commands, meshes, root, turned(&body, 36), iron.clone(), Transform::IDENTITY);
        part(commands, meshes, root, Mesh::from(Torus { minor_radius: 0.0045, major_radius: 0.161 }), bright, Transform::from_xyz(0.0, LIP + 0.011, 0.0));
        // An ear on either side, and the hoop through them.
        for side in [-1.0, 1.0] {
            part(commands, meshes, root, Mesh::from(Torus { minor_radius: 0.007, major_radius: 0.018 }), iron.clone(), Transform::from_xyz(side * 0.168, 0.034, 0.0).with_rotation(Quat::from_rotation_x(PI * 0.5)));
        }
        let hoop = Torus { minor_radius: 0.006, major_radius: 0.17 }.mesh().angle_range(0.0..=PI).build();
        part(commands, meshes, root, hoop, iron, Transform::from_xyz(0.0, 0.036, 0.0).with_rotation(Quat::from_rotation_x(-PI * 0.5 + 0.22)));
        let wood = paint(materials, 0x9a6b3e, 0.8);
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.0115, 0.11)), wood.clone(), Transform::from_xyz(0.0, 0.036 + 0.17 * f32::cos(0.22), 0.17 * f32::sin(0.22)).with_rotation(Quat::from_rotation_z(PI * 0.5)));
        // The ladle stays in it.
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.0065, 0.27)), wood, Transform::from_xyz(-0.075, 0.045, -0.085).with_rotation(Quat::from_euler(EulerRot::XYZ, -0.42, 0.0, 0.36)));

        let stew = commands.spawn((Stew(thing.index), Transform::IDENTITY, Visibility::Hidden)).id();
        commands.entity(root).add_child(stew);
        let broth = materials.add(StandardMaterial { base_color: srgb(0xd8932f), perceptual_roughness: 0.28, reflectance: 0.5, ..default() });
        part(commands, meshes, stew, Mesh::from(Cylinder::new(1.0, 0.004).mesh().resolution(32).build()), broth, Transform::from_scale(Vec3::new(0.142, 1.0, 0.142)));
        // Fish, something green and something orange, half under.
        let bits = [0xf0e3cb, 0x6f8f3f, 0xd5622b].map(|hex| paint(materials, hex, 0.55));
        for k in 0..11 {
            let (turn, off) = (k as f32 * 2.4, 0.118 * ((k as f32 + 0.6) / 11.0).sqrt());
            let size = [Vec3::new(0.038, 0.016, 0.028), Vec3::new(0.024, 0.008, 0.009), Vec3::new(0.018, 0.013, 0.018)][k % 3];
            let at = Transform::from_xyz(off * turn.cos(), 0.003, off * turn.sin()).with_rotation(Quat::from_euler(EulerRot::YXZ, turn * 1.7, 0.16, 0.1));
            part(commands, meshes, stew, block(size.x, size.y, size.z), bits[k % 3].clone(), at);
        }
    }

    fn plugin(app: &mut App) {
        app.add_systems(Startup, steam).add_systems(Update, (stew.in_set(crate::Stage::Show), rise.in_set(crate::Stage::Surroundings)));
    }
}

/// How full it is, 0 to 1. What it weighs over an empty one is what is in it.
fn full(it: &tango_core::cargo::Item) -> f32 {
    ((it.mass - ItemKind::Cookpot.build().1) / tango_core::feast::FULL).clamp(0.0, 1.0)
}

fn stew(play: Res<crate::Play>, mut all: Query<(&Stew, &mut Transform, &mut Visibility)>) {
    for (s, mut t, mut seen) in &mut all {
        let Some(it) = play.game.items.get(s.0) else { continue };
        let full = full(it);
        seen.set_if_neq(if full > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        // It draws in towards the bottom.
        let wide = 0.8 + 0.2 * (full * 2.0).min(1.0);
        t.settle(Transform::from_xyz(0.0, FLOOR + (LIP - 0.02 - FLOOR) * full, 0.0).with_scale(Vec3::new(wide, 1.0, wide)));
    }
}

fn steam(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    if play.game.item_of(ItemKind::Cookpot).is_none() {
        return;
    }
    let soft = images.add(crate::hearth_view::wisp());
    let sheet = meshes.add(Rectangle::new(2.0, 2.0));
    for n in 0..PUFFS {
        let vapour = materials.add(StandardMaterial { base_color: Color::srgba(0.95, 0.96, 0.97, 0.0), base_color_texture: Some(soft.clone()), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
        commands.spawn((Puff(n), Mesh3d(sheet.clone()), MeshMaterial3d(vapour), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster));
    }
}

/// It goes by the island's clock, so a picture of a minute is always the same one.
fn rise(play: Res<crate::Play>, eye: Single<&Transform, (With<crate::MainCam>, Without<Puff>)>, mut materials: ResMut<Assets<StandardMaterial>>, mut puffs: Query<(&Puff, &mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>)>) {
    let game = &play.game;
    let Some(it) = game.item_of(ItemKind::Cookpot).map(|i| &game.items[i]) else { return };
    let full = full(it);
    let shown = full > 0.0 && it.pos != ADRIFT && eye.translation.distance(it.pos) < 70.0;
    let wind = if shown { game.sky_at(it.pos.xz()).wind } else { Vec2::ZERO };
    for (Puff(n), mut t, mut seen, paint) in &mut puffs {
        seen.set_if_neq(if shown { Visibility::Visible } else { Visibility::Hidden });
        if !shown {
            continue;
        }
        let age = ((game.clock / tango_core::game::TIME_RATE / LASTS as f64) + *n as f64 / PUFFS as f64).fract() as f32;
        let (gone, turn) = (age * LASTS, *n as f32 * 2.4);
        let sway = (gone * 2.1 + turn).sin() * 0.05 * age;
        let from = Vec3::new(turn.cos() * 0.07, LIP, turn.sin() * 0.07);
        let off = Vec3::new(wind.x * 0.06 * gone * age + sway, RISES * gone, wind.y * 0.06 * gone * age - sway);
        *t = Transform::from_translation(it.pos + it.rot * from + off).with_rotation(eye.rotation).with_scale(Vec3::splat(0.05 + 0.17 * age));
        if let Some(m) = materials.get_mut(&paint.0) {
            m.base_color.set_alpha(0.34 * (0.4 + 0.6 * full) * (age * 7.0).min(1.0) * (1.0 - age).powf(1.4));
        }
    }
}
