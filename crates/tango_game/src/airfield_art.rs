// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reusable airfield models. Place each transform at ground level.
//! The aircraft points along local +Z. Wind is local XZ in metres per second.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

const ORANGE: u32 = 0xe2622b;
const CREAM: u32 = 0xe9e4d6;

fn block(x: f32, y: f32, z: f32) -> Mesh {
    Mesh::from(Cuboid::new(x, y, z))
}

fn drum(radius: f32, tall: f32) -> Mesh {
    Mesh::from(Cylinder::new(radius, tall))
}

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct AirfieldArt<'w, 's> {
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
}

impl AirfieldArt<'_, '_> {
    fn paint(&mut self, hex: u32, rough: f32) -> Handle<StandardMaterial> {
        self.materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, ..default() })
    }

    fn put(&mut self, root: Entity, mesh: Mesh, paint: &Handle<StandardMaterial>, at: Transform) {
        self.commands.spawn((Mesh3d(self.meshes.add(mesh)), MeshMaterial3d(paint.clone()), at, ChildOf(root)));
    }

    /// Wren's unfinished aircraft, with exposed wing ribs and a bare engine.
    pub fn plane(&mut self, transform: Transform) -> Entity {
        let root = self.commands.spawn((transform, Visibility::Visible)).id();
        plane(self, root);
        root
    }

    /// The returned entity carries the animated [Windsock].
    pub fn windsock(&mut self, transform: Transform) -> Entity {
        let root = self.commands.spawn((transform, Visibility::Visible)).id();
        let sock = windsock(self, root, 5.4);
        self.commands.entity(root).insert(sock);
        root
    }
}

fn srgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// How many rings the sock has, how long each length of it is and how wide
/// it is at the mouth and at the tail, m.
const RINGS: usize = 6;
const STEP: f32 = 0.42;
const MOUTH: (f32, f32) = (0.3, 0.13);

/// A length of cone lying along +z from its own origin, seen from both sides.
fn sleeve(r0: f32, r1: f32) -> Mesh {
    const ROUND: u32 = 14;
    let (mut pos, mut normals, mut index) = (Vec::new(), Vec::new(), Vec::<u32>::new());
    for k in 0..=ROUND {
        let (s, c) = (k as f32 / ROUND as f32 * TAU).sin_cos();
        for (r, z) in [(r0, 0.0), (r1, STEP + 0.02)] {
            pos.push([c * r, s * r, z]);
            normals.push([c, s, 0.0]);
        }
    }
    for k in 0..ROUND {
        let a = k * 2;
        index.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(index))
}

fn windsock(shop: &mut AirfieldArt, root: Entity, top: f32) -> Windsock {
    let (white, iron) = (shop.paint(0xd8d2c4, 0.7), shop.paint(0x2a2c2e, 0.7));
    shop.put(root, drum(0.055, top), &white, at(0.0, top * 0.5, 0.0));
    let red = shop.paint(ORANGE, 0.8);
    for y in [0.3, 0.6] {
        shop.put(root, drum(0.06, 0.6), &red, at(0.0, top * y, 0.0));
    }
    shop.put(root, Mesh::from(Sphere::new(0.08)), &iron, at(0.0, top + 0.03, 0.0));
    let cloth = [ORANGE, CREAM].map(|hex| shop.materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 0.9, cull_mode: None, double_sided: true, ..default() }));
    let mut hung = shop.commands.spawn((at(0.0, top - 0.32, 0.0), Visibility::Visible, ChildOf(root))).id();
    let arm = block(0.03, 0.03, 0.3);
    shop.put(hung, arm, &iron, at(0.0, 0.0, 0.15));
    shop.put(hung, Mesh::from(Torus::new(MOUTH.0 - 0.015, MOUTH.0 + 0.015)), &iron, at(0.0, 0.0, 0.3).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    let wide = |k: usize| MOUTH.0 + (MOUTH.1 - MOUTH.0) * k as f32 / RINGS as f32;
    let swivel = hung;
    let rings = std::array::from_fn(|k| {
        // Each hangs off the end of the one before.
        let out = if k == 0 { 0.3 } else { STEP };
        let ring = shop.commands.spawn((at(0.0, 0.0, out), Visibility::Visible, ChildOf(hung))).id();
        shop.put(ring, sleeve(wide(k), wide(k + 1)), &cloth[k % 2], Transform::IDENTITY);
        hung = ring;
        ring
    });
    Windsock { swivel, rings, set: None }
}

/// Keep one pose per pole so nearby socks can follow different winds.
#[derive(Component)]
pub struct Windsock {
    swivel: Entity,
    rings: [Entity; RINGS],
    set: Option<(f32, f32)>,
}

impl Windsock {
    /// Pass gust-adjusted wind and simulation time in seconds.
    pub fn blow(&mut self, wind: Vec2, t: f32, dt: f32, transforms: &mut Query<&mut Transform>) {
        let strength = wind.length();
        // Hanging straight down is 0, straight out is 1.
        let fill = 1.0 - (-(strength / 4.5).powi(2)).exp();
        let heading = wind.x.atan2(wind.y);

        let (way, full) = self.set.unwrap_or((heading, fill));
        let turn = (heading - way + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
        let ease = 1.0 - (-dt * 1.6).exp();
        let (way, full) = (way + turn * ease, full + (fill - full) * ease);
        self.set = Some((way, full));
        let flap = 0.05 + 0.1 * full;
        if let Ok(mut swivel) = transforms.get_mut(self.swivel) {
            swivel.rotation = Quat::from_rotation_y(way + 0.12 * (t * 1.3).sin() * full);
        }
        for (ring, entity) in self.rings.into_iter().enumerate() {
            let Ok(mut now) = transforms.get_mut(entity) else { continue };
            let k = ring as f32;
            // Most of the droop is at the mouth, and the rest further along.
            let droop = (1.0 - full) * 1.45 * if ring == 0 { 0.55 } else { 0.09 };
            let wave = flap * (t * (5.0 + 3.0 * full) - k * 1.1).sin() * (0.3 + 0.18 * k);
            now.rotation = Quat::from_rotation_x(droop + wave * 0.5) * Quat::from_rotation_y(wave);
        }
    }
}

/// A tube of flat panels through sections given as (z, half width, bottom,
/// top), nose at +z.
fn body(sections: &[[f32; 4]]) -> Mesh {
    let (mut pos, mut normals, mut index) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 3]>::new(), Vec::<u32>::new());
    let ring = |[z, w, lo, hi]: [f32; 4]| {
        let cut = 0.28;
        let (x, y) = (w * (1.0 - cut), (hi - lo) * cut * 0.5);
        [(x, lo), (w, lo + y), (w, hi - y), (x, hi), (-x, hi), (-w, hi - y), (-w, lo + y), (-x, lo)].map(|(x, y)| Vec3::new(x, y, z))
    };
    let mut quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| {
        let n = (b - a).cross(d - a) + (d - c).cross(b - c);
        let base = pos.len() as u32;
        for p in [a, b, c, d] {
            pos.push(p.to_array());
            normals.push(n.normalize_or_zero().to_array());
        }
        index.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    for w in sections.windows(2) {
        let (a, b) = (ring(w[0]), ring(w[1]));
        for k in 0..8 {
            let j = (k + 1) % 8;
            quad(a[k], a[j], b[j], b[k]);
        }
    }
    let (tail, nose) = (ring(sections[0]), ring(sections[sections.len() - 1]));
    for k in [0, 2, 4] {
        quad(tail[0], tail[(k + 3) % 8], tail[k + 2], tail[k + 1]);
        quad(nose[0], nose[k + 1], nose[k + 2], nose[(k + 3) % 8]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(index))
}

/// Wren's plane, nose to +z: a high wing over a boxy cabin, a round engine
/// with its cowl off and no propeller, and tyres off something much bigger.
fn plane(shop: &mut AirfieldArt, root: Entity) {
    let skin = shop.materials.add(StandardMaterial { base_color: srgb(0xd8b24a), perceptual_roughness: 0.75, cull_mode: None, double_sided: true, ..default() });
    let (teal, cream, bare) = (shop.paint(0x2f7d78, 0.7), shop.paint(CREAM, 0.8), shop.paint(0xb9a27c, 0.95));
    let (iron, steel, rubber) = (shop.paint(0x2a2c2e, 0.6), shop.paint(0x9aa1a0, 0.4), shop.paint(0x24262a, 0.95));
    let glass = shop.paint(0x2c4450, 0.15);
    // It sits back on its tail wheel.
    let tilt = shop.commands.spawn((at(0.0, 1.18, 0.9).with_rotation(Quat::from_rotation_x(-0.13)), Visibility::Visible, ChildOf(root))).id();
    shop.put(tilt, body(&[[-5.1, 0.07, 0.02, 0.24], [-3.6, 0.22, -0.18, 0.36], [-1.5, 0.46, -0.42, 0.62], [0.2, 0.56, -0.5, 0.95], [1.1, 0.56, -0.5, 0.95], [1.35, 0.54, -0.5, 0.42], [2.25, 0.44, -0.4, 0.32]]), &skin, Transform::IDENTITY);
    // A stripe down each side, and the glass of the cabin.
    for s in [-1.0, 1.0] {
        shop.put(tilt, block(0.02, 0.11, 2.3), &teal, at(s * 0.56, -0.06, 0.9));
        shop.put(tilt, block(0.03, 0.42, 0.62), &glass, at(s * 0.555, 0.52, 0.72));
        shop.put(tilt, block(0.03, 0.36, 0.5), &glass, at(s * 0.545, 0.52, 0.08));
        shop.put(tilt, block(0.03, 0.9, 0.02), &iron, at(s * 0.565, 0.1, 0.38));
    }
    shop.put(tilt, block(0.92, 0.6, 0.02), &glass, at(0.0, 0.68, 1.235).with_rotation(Quat::from_rotation_x(-0.44)));
    // The engine: seven cylinders round a crankcase, and a bare shaft.
    let nose = Quat::from_rotation_x(FRAC_PI_2);
    shop.put(tilt, drum(0.2, 0.36), &iron, at(0.0, -0.04, 2.42).with_rotation(nose));
    for k in 0..7 {
        let turn = Quat::from_rotation_z(k as f32 / 7.0 * TAU);
        let out = Vec3::new(0.0, -0.04, 2.42) + turn * Vec3::Y * 0.33;
        shop.put(tilt, drum(0.085, 0.28), &steel, Transform::from_translation(out).with_rotation(turn));
        shop.put(tilt, block(0.15, 0.06, 0.16), &iron, Transform::from_translation(out + turn * Vec3::Y * 0.15).with_rotation(turn));
    }
    shop.put(tilt, drum(0.045, 0.3), &steel, at(0.0, -0.04, 2.7).with_rotation(nose));
    // One wing covered and painted, the other still ribs at its end.
    let wing = 1.02;
    let slab = |x0: f32, x1: f32| (block(x1 - x0, 0.13, 1.45), at((x0 + x1) * 0.5, wing, 0.5));
    let (mesh, place) = slab(-5.4, 3.3);
    shop.put(tilt, mesh, &skin, place);
    let (mesh, place) = (block(0.9, 0.135, 1.46), at(-4.95, wing, 0.5));
    shop.put(tilt, mesh, &teal, place);
    for z in [0.95, -0.02] {
        shop.put(tilt, block(2.1, 0.07, 0.05), &bare, at(4.35, wing, z));
    }
    for k in 0..6 {
        shop.put(tilt, block(0.025, 0.11, 1.4), &bare, at(3.5 + k as f32 * 0.375, wing, 0.5));
    }
    shop.put(tilt, block(2.1, 0.05, 0.04), &bare, at(4.35, wing, 1.2));
    for s in [-1.0, 1.0] {
        let (a, b) = (Vec3::new(s * 0.54, -0.36, 0.62), Vec3::new(s * 2.7, wing - 0.05, 0.62));
        let way = b - a;
        shop.put(tilt, block(0.05, way.length(), 0.1), &teal, Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, way.normalize())));
    }
    // The tail.
    shop.put(tilt, block(2.9, 0.06, 0.8), &skin, at(0.0, 0.2, -4.75));
    shop.put(tilt, block(0.06, 0.95, 0.85), &teal, at(0.0, 0.66, -4.8));
    shop.put(tilt, block(0.065, 0.24, 0.86), &cream, at(0.0, 0.8, -4.8));
    let axle = Quat::from_rotation_z(FRAC_PI_2);
    shop.put(root, drum(0.12, 0.08), &rubber, at(0.0, 0.12, -3.9).with_rotation(axle));
    shop.put(root, block(0.05, 0.34, 0.05), &iron, at(0.0, 0.3, -3.85));
    // The big wheels, a leg to each, and chocks.
    for s in [-1.0, 1.0] {
        let hub = Vec3::new(s * 0.98, 0.42, 1.6);
        shop.put(root, Mesh::from(Torus::new(0.16, 0.42)), &rubber, Transform::from_translation(hub).with_rotation(axle).with_scale(Vec3::new(1.0, 1.35, 1.0)));
        shop.put(root, drum(0.17, 0.2), &cream, Transform::from_translation(hub).with_rotation(axle));
        let leg = Vec3::new(s * 0.45, 0.86, 1.5) - hub;
        shop.put(root, block(0.09, leg.length(), 0.12), &iron, Transform::from_translation(hub + leg * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, leg.normalize())));
        for z in [-0.42, 0.42] {
            shop.put(root, block(0.34, 0.12, 0.14), &bare, at(hub.x, 0.05, 1.6 + z));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windsocks_follow_their_own_wind() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_systems(Startup, |mut art: AirfieldArt, mut commands: Commands| {
                for wind in [Vec2::ZERO, Vec2::X * 12.0] {
                    let root = art.windsock(Transform::IDENTITY);
                    commands.entity(root).insert(Wind(wind));
                }
            })
            .add_systems(Update, |mut socks: Query<(&mut Windsock, &Wind)>, mut transforms: Query<&mut Transform>| {
                for (mut sock, wind) in &mut socks {
                    sock.blow(wind.0, 0.0, 0.1, &mut transforms);
                }
            });
        app.update();

        let world = app.world_mut();
        let mut socks = world.query::<(&Windsock, &Wind)>();
        assert_eq!(socks.iter(world).count(), 2);
        for (sock, wind) in socks.iter(world) {
            let rotation = |id| world.get::<Transform>(id).unwrap().rotation;
            let tip = sock.rings.iter().fold(rotation(sock.swivel), |q, id| q * rotation(*id)) * Vec3::Z;
            let expected = if wind.0 == Vec2::ZERO { Vec3::NEG_Y } else { Vec3::X };
            assert!(tip.dot(expected) > 0.95, "{tip:?}");
        }
    }

    #[derive(Component)]
    struct Wind(Vec2);
}
