// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A glass net float: bottle glass with the maker's seal on the bottom, in what
//! is left of its netting. By somebody's door it hangs from an iron, and
//! after dark there is a light in it.

use super::*;
use std::f32::consts::{FRAC_PI_2, PI};
use tango_core::game::DUSK;

pub struct View;

/// Bottle green mostly, and now and then something else.
const GLASS: [u32; 6] = [0x5fae8c, 0x4f9fb0, 0x7fb069, 0x3f6fb8, 0xd99a3a, 0xc77a9a];

/// The glass of one, what lights the wall behind it, and what it hangs from.
#[derive(Component)]
struct Glass(usize, Handle<StandardMaterial>, LinearRgba);
#[derive(Component)]
struct Glow(usize);
#[derive(Component)]
struct Iron(usize);

/// How bright the light in one is.
const BRIGHT: f32 = 38_000.0;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let r = thing.half.x;
        let n = thing.tag.rsplit('-').next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
        let tint = srgb(GLASS[n * 5 % GLASS.len()]);
        let glass = materials.add(StandardMaterial { base_color: tint.with_alpha(0.72), perceptual_roughness: 0.08, reflectance: 0.7, alpha_mode: AlphaMode::Blend, ..default() });
        let ball = commands.spawn((Glass(thing.index, glass.clone(), tint.to_linear()), Mesh3d(meshes.add(Sphere::new(r - 0.004))), MeshMaterial3d(glass), Transform::IDENTITY)).id();
        commands.entity(root).add_child(ball);
        // The far side of the glass, seen through the near one.
        let deep = paint(materials, GLASS[n * 5 % GLASS.len()], 0.4);
        part(commands, meshes, root, Mesh::from(Sphere::new(r * 0.55)), deep.clone(), Transform::from_xyz(0.0, -r * 0.12, 0.0));
        part(commands, meshes, root, Mesh::from(Cylinder::new(r * 0.24, 0.012)), deep, Transform::from_xyz(0.0, -r + 0.004, 0.0));
        // Netting: over the top three ways, and round it twice.
        let rope = paint(materials, [0xb9a57e, 0x9c8a68, 0x6f8f86][n % 3], 0.95);
        let ring = meshes.add(Torus { minor_radius: 0.0055, major_radius: r });
        for k in 0..3 {
            let over = Quat::from_rotation_y(k as f32 * PI / 3.0) * Quat::from_rotation_x(FRAC_PI_2);
            commands.spawn((Mesh3d(ring.clone()), MeshMaterial3d(rope.clone()), Transform::from_rotation(over), ChildOf(root)));
        }
        for up in [-0.42f32, 0.42] {
            let small = (1.0 - up * up).sqrt();
            commands.spawn((Mesh3d(ring.clone()), MeshMaterial3d(rope.clone()), Transform::from_xyz(0.0, r * up, 0.0).with_scale(Vec3::new(small, 1.0, small)), ChildOf(root)));
        }
        part(commands, meshes, root, Mesh::from(Torus { minor_radius: 0.006, major_radius: 0.022 }), rope.clone(), Transform::from_xyz(0.0, r + 0.018, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
        // The iron on the wall, with a turn of cord from it.
        let iron = commands.spawn((Iron(thing.index), Transform::IDENTITY, Visibility::Hidden, ChildOf(root))).id();
        let black = paint(materials, 0x2a2c2e, 0.6);
        let (top, back) = (r + 0.2, -(r + 0.09));
        part(commands, meshes, iron, Mesh::from(Cylinder::new(0.005, 0.17)), rope, Transform::from_xyz(0.0, r + 0.115, 0.0));
        part(commands, meshes, iron, block(0.022, 0.022, -back + 0.03), black.clone(), Transform::from_xyz(0.0, top, back * 0.5));
        part(commands, meshes, iron, block(0.05, 0.16, 0.014), black, Transform::from_xyz(0.0, top - 0.04, back + 0.007));
        commands.spawn((Glow(thing.index), PointLight { color: tint.mix(&Color::srgb(1.0, 0.86, 0.6), 0.35), intensity: 0.0, range: 5.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, 0.0, 0.05), Visibility::Hidden, ChildOf(root)));
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, hang.in_set(crate::Stage::Show));
    }
}

type Lamps<'w, 's> = Query<'w, 's, (&'static Glow, &'static mut PointLight, &'static mut Visibility), Without<Iron>>;

fn hang(play: Res<crate::Play>, glasses: Query<&Glass>, mut glows: Lamps, mut irons: Query<(&Iron, &mut Visibility), Without<Glow>>, mut materials: ResMut<Assets<StandardMaterial>>, mut was: Local<Option<(bool, Vec<usize>)>>) {
    let game = &play.game;
    let dark = game.light() < DUSK;
    let up: Vec<usize> = game.wrack.hung().iter().map(|h| h.1).collect();
    if was.as_ref().is_some_and(|w| w.0 == dark && w.1 == up) {
        return;
    }
    for (iron, mut seen) in &mut irons {
        seen.set_if_neq(if up.contains(&iron.0) { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (glow, mut light, mut seen) in &mut glows {
        let on = dark && up.contains(&glow.0);
        light.intensity = if on { BRIGHT } else { 0.0 };
        seen.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    for Glass(item, glass, tint) in &glasses {
        if let Some(m) = materials.get_mut(glass) {
            m.emissive = if dark && up.contains(item) { *tint * 2.4 } else { LinearRgba::BLACK };
        }
    }
    *was = Some((dark, up));
}
