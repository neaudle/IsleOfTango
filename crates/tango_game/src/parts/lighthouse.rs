// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lighthouse on the Lamp (`tango_core::island::lamp`), its light, and
//! the posts along the Strand. From dusk to dawn, and in fog, two beams go
//! round. Each time one passes over the camera the lamp flashes, however far
//! off it is, so it can be told from every other light on the island.

use crate::scene::srgb;
use crate::village::{Bag, Kit};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::{PI, TAU};
use tango_core::game::{DUSK, sun_height};
use tango_core::island::lamp::{GALLERY, STOUT};
use tango_core::world::Look;

const WHITE: u32 = 0xd6d0be;
const RED: u32 = 0x8f2f24;
const IRON: u32 = 0x2a2c2e;
/// How narrow the tower is at the gallery, m.
const NECK: f32 = 1.35;
/// The lamp's height over the gallery, m.
const LENS: f32 = 1.35;
/// Once round, in island seconds: twelve real ones.
const ROUND: f64 = 360.0;
/// How far a beam shows in the air, m.
const REACH: f32 = 300.0;

/// What goes round: the beams and what they light.
#[derive(Component)]
struct Turning;
/// The flash, seen from anywhere.
#[derive(Component)]
struct Flash;
#[derive(Component)]
struct Sweep;

#[derive(Resource)]
struct Lamp {
    lens: Handle<StandardMaterial>,
    beam: Handle<StandardMaterial>,
    flash: Handle<StandardMaterial>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, shine.in_set(crate::Stage::Surroundings).run_if(resource_exists::<Lamp>));
}

/// A length of tower, wider at the bottom.
fn drum(low: f32, high: f32, from: f32, to: f32) -> (Mesh, Transform) {
    let body = ConicalFrustum { radius_bottom: low, radius_top: high, height: to - from };
    (body.mesh().resolution(24).build(), Transform::from_xyz(0.0, (from + to) * 0.5, 0.0))
}

/// Both beams, along -Z and Z: sheets of light through one line, bright at
/// the lamp and down the middle and nothing at the edges and the end.
fn beams() -> Mesh {
    const SHEETS: usize = 4;
    const LONG: usize = 12;
    let (mut points, mut colours, mut order) = (Vec::new(), Vec::new(), Vec::<u32>::new());
    for way in [-1.0, 1.0] {
        for sheet in 0..SHEETS {
            let side = Vec2::from_angle(PI * sheet as f32 / SHEETS as f32);
            let first = points.len() as u32;
            for k in 0..=LONG {
                let t = (k as f32 / LONG as f32).powi(2);
                let (z, wide) = (0.9 + REACH * t, 0.42 + 8.0 * t);
                for (edge, much) in [(-1.0, 0.0), (0.0, 0.13 * (1.0 - t.sqrt()).powi(2)), (1.0, 0.0)] {
                    points.push([side.x * edge * wide, side.y * edge * wide, z * way]);
                    colours.push([1.0, 1.0, 1.0, much]);
                }
            }
            for k in 0..LONG as u32 {
                for s in 0..2 {
                    let a = first + k * 3 + s;
                    order.extend([a, a + 1, a + 3, a + 1, a + 4, a + 3]);
                }
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; points.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(order))
}

/// A bright middle with a soft edge.
fn glow() -> Image {
    const ACROSS: usize = 64;
    let mid = (ACROSS - 1) as f32 / 2.0;
    let data = (0..ACROSS * ACROSS)
        .flat_map(|n| {
            let r = Vec2::new((n % ACROSS) as f32 - mid, (n / ACROSS) as f32 - mid).length() / mid;
            let v = (1.0 - r).max(0.0).powi(3) + 1.6 * (1.0 - r * 4.0).max(0.0);
            [255, 255, 255, (v.min(1.0) * 255.0) as u8]
        })
        .collect();
    Image::new(Extent3d { width: ACROSS as u32, height: ACROSS as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let world = &play.game.world;
    let mut kit = Kit::default();
    let [white, red, iron, grey, wood, glass, stone] = [WHITE, RED, IRON, 0x9a988e, 0x4d5f52, 0x38505a, 0x77756f].map(|hex| kit.flat(&mut materials, hex));

    for ob in world.obstacles.iter().filter(|o| o.look == Look::Withy) {
        // A pole with a ring of paint for every half metre, and a bundle of
        // twigs or a tin can on top by which side of the way it stands.
        let h = ob.half;
        let mut bag = Bag::default();
        bag.round(&wood, h.x, h.y * 2.0, Transform::IDENTITY);
        for k in 1..5 {
            bag.round(&white, h.x + 0.008, 0.07, Transform::from_xyz(0.0, h.y - 0.5 * k as f32, 0.0));
        }
        if ob.tint == 0 {
            bag.round(&red, 0.15, 0.32, Transform::from_xyz(0.0, h.y, 0.0));
        } else {
            for k in 0..7 {
                let lean = Quat::from_rotation_y(k as f32 * TAU / 7.0) * Quat::from_rotation_x(0.42);
                bag.turned(&white, Vec3::new(0.022, 0.5, 0.022), Transform::from_translation(Vec3::Y * h.y + lean * Vec3::Y * 0.2).with_rotation(lean));
            }
        }
        let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        bag.spawn(&mut commands, &mut meshes, root);
    }

    let Some(ob) = world.obstacles.iter().find(|o| o.look == Look::Lighthouse && o.tint == 0) else { return };
    let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
    let (top, foot) = (ob.half.y, -ob.half.y);
    // The ground at the door is this far under the gallery.
    let ground = top - GALLERY;
    let mut bag = Bag::default();
    let at = |y: f32| STOUT + (NECK - STOUT) * ((y - ground) / GALLERY).clamp(0.0, 1.0);
    let bands = [(ground, &white), (ground + 3.4, &red), (ground + 6.2, &white), (ground + 9.0, &red), (ground + 11.4, &white)];
    for (k, (from, paint)) in bands.iter().enumerate() {
        let to = bands.get(k + 1).map_or(top, |b| b.0);
        let (mesh, place) = drum(at(*from), at(to), *from, to);
        bag.add(paint, mesh, place);
    }
    let (mesh, place) = drum(STOUT + 0.3, STOUT + 0.22, foot, ground + 0.32);
    bag.add(&stone, mesh, place);

    // The door is on local +z, with a step and a little roof over it.
    let front = STOUT + 0.05;
    bag.block(&white, Vec3::new(1.36, 2.5, 0.24), Vec3::new(0.0, ground + 1.45, front - 0.06));
    bag.block(&wood, Vec3::new(1.02, 2.2, 0.1), Vec3::new(0.0, ground + 1.38, front + 0.06));
    bag.block(&iron, Vec3::new(0.05, 0.16, 0.06), Vec3::new(0.36, ground + 1.3, front + 0.13));
    bag.block(&stone, Vec3::new(1.5, 0.3, 0.9), Vec3::new(0.0, ground + 0.13, front + 0.34));
    bag.turned(&red, Vec3::new(1.8, 0.07, 0.95), Transform::from_xyz(0.0, ground + 2.86, front + 0.3).with_rotation(Quat::from_rotation_x(0.32)));
    // Windows up the stair, each a bit further round.
    for (k, y) in [3.0, 5.4, 7.8, 10.2].into_iter().enumerate() {
        let y = ground + y + 1.0;
        let turn = Quat::from_rotation_y(0.5 + 1.25 * k as f32);
        let out = |far: f32| Transform::from_translation(turn * Vec3::Z * (at(y) + far) + Vec3::Y * y).with_rotation(turn);
        bag.turned(&white, Vec3::new(0.66, 1.02, 0.16), out(-0.03));
        bag.turned(&glass, Vec3::new(0.44, 0.8, 0.1), out(0.03));
        bag.turned(&white, Vec3::new(0.05, 0.8, 0.12), out(0.035));
    }

    // The gallery: brackets, a floor and two rails.
    let wide = NECK + 0.85;
    let (mesh, place) = drum(NECK, wide - 0.1, top - 0.55, top - 0.02);
    bag.add(&white, mesh, place);
    bag.add(&grey, Cylinder::new(wide, 0.12).mesh().resolution(24).build(), Transform::from_xyz(0.0, top + 0.04, 0.0));
    const POSTS: usize = 14;
    for k in 0..POSTS {
        let turn = Quat::from_rotation_y(k as f32 * TAU / POSTS as f32);
        let out = turn * Vec3::Z * (wide - 0.09);
        bag.turned(&iron, Vec3::new(0.05, 1.0, 0.05), Transform::from_translation(out + Vec3::Y * (top + 0.58)).with_rotation(turn));
        for y in [0.55, 1.06] {
            let span = 2.0 * (wide - 0.09) * (PI / POSTS as f32).tan() + 0.03;
            let half = Quat::from_rotation_y((k as f32 + 0.5) * TAU / POSTS as f32);
            bag.turned(&iron, Vec3::new(span, 0.045, 0.045), Transform::from_translation(half * Vec3::Z * (wide - 0.09) * (PI / POSTS as f32).cos() + Vec3::Y * (top + y)).with_rotation(half));
        }
    }
    // The lantern: a low wall, eight bars with nothing between them, a cap.
    let room = 0.95;
    bag.add(&red, Cylinder::new(room, 0.6).mesh().resolution(24).build(), Transform::from_xyz(0.0, top + 0.4, 0.0));
    for k in 0..8 {
        let turn = Quat::from_rotation_y(k as f32 * TAU / 8.0);
        bag.turned(&iron, Vec3::new(0.055, 1.5, 0.055), Transform::from_translation(turn * Vec3::Z * (room - 0.05) + Vec3::Y * (top + 1.42)).with_rotation(turn));
    }
    let eave = top + 2.12;
    bag.add(&iron, Cylinder::new(room + 0.16, 0.1).mesh().resolution(24).build(), Transform::from_xyz(0.0, eave, 0.0));
    for (low, high, from, to) in [(room + 0.12, 0.72, 0.04, 0.42), (0.72, 0.16, 0.42, 0.74)] {
        let (mesh, place) = drum(low, high, eave + from, eave + to);
        bag.add(&red, mesh, place);
    }
    bag.add(&iron, Sphere::new(0.19).mesh().build(), Transform::from_xyz(0.0, eave + 0.86, 0.0));
    bag.round(&iron, 0.025, 1.2, Transform::from_xyz(0.0, eave + 1.5, 0.0));
    bag.spawn(&mut commands, &mut meshes, root);

    let lens = materials.add(StandardMaterial { base_color: srgb(0x9fb0a8), perceptual_roughness: 0.15, reflectance: 0.8, ..default() });
    let light = |colour: Color| StandardMaterial { base_color: colour, unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Add, cull_mode: None, double_sided: true, ..default() };
    let beam = materials.add(light(Color::BLACK));
    let flash = materials.add(StandardMaterial { base_color_texture: Some(images.add(glow())), ..light(Color::BLACK) });
    let lamp = commands.spawn((Transform::from_xyz(0.0, top + LENS, 0.0), Visibility::Visible, ChildOf(root))).id();
    commands.spawn((Mesh3d(meshes.add(Capsule3d::new(0.34, 0.42))), MeshMaterial3d(lens.clone()), Transform::IDENTITY, NotShadowCaster, ChildOf(lamp)));
    let turning = commands.spawn((Turning, Transform::IDENTITY, Visibility::Hidden, ChildOf(lamp))).id();
    commands.spawn((Mesh3d(meshes.add(beams())), MeshMaterial3d(beam.clone()), Transform::IDENTITY, NotShadowCaster, ChildOf(turning)));
    for way in [0.0, PI] {
        // It dips a little, to the water and whatever is on it.
        let dip = Transform::from_rotation(Quat::from_rotation_y(way) * Quat::from_rotation_x(-0.17));
        commands.spawn((Sweep, SpotLight { color: Color::srgb(1.0, 0.93, 0.78), intensity: 0.0, range: 420.0, radius: 0.2, inner_angle: 0.03, outer_angle: 0.11, shadows_enabled: false, ..default() }, dip, ChildOf(turning)));
    }
    commands.spawn((Flash, Mesh3d(meshes.add(Rectangle::new(1.0, 1.0))), MeshMaterial3d(flash.clone()), Transform::from_translation(ob.centre + Vec3::Y * (top + LENS)), Visibility::Hidden, NotShadowCaster));
    commands.insert_resource(Lamp { lens, beam, flash });
}

/// Which way the first beam points, and whether the lamp is lit: 0..1.
fn turned(clock: f64) -> f32 {
    ((clock / ROUND).rem_euclid(1.0) * std::f64::consts::TAU) as f32
}

/// How squarely either beam, `turn` round from -Z, is on somebody off along `to`.
fn caught(turn: f32, to: Vec3) -> f32 {
    let along = Quat::from_rotation_y(turn) * Vec3::NEG_Z;
    let off = Vec2::new(along.x, along.z).perp_dot(Vec2::new(to.x, to.z).normalize_or(Vec2::X));
    (-(off / 0.09).powi(2)).exp()
}

#[allow(clippy::type_complexity)]
fn shine(
    play: Res<crate::Play>,
    lamp: Res<Lamp>,
    cam: Single<&Transform, (With<crate::MainCam>, Without<Turning>, Without<Flash>)>,
    mut turning: Single<(&mut Transform, &mut Visibility, &ChildOf), (With<Turning>, Without<Flash>)>,
    mut flash: Single<(&mut Transform, &mut Visibility), (With<Flash>, Without<Turning>)>,
    mut sweeps: Query<&mut SpotLight, With<Sweep>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    places: Query<&GlobalTransform>,
    mut was: Local<Option<bool>>,
) {
    let height = sun_height(play.game.minute_of_day()) - play.game.sky.gloom();
    let lit = height < DUSK;
    // By daylight in a fog there is a lamp to see but no beam to speak of.
    let dark = ((DUSK + 0.06 - height) / 0.2).clamp(0.0, 1.0);
    if *was != Some(lit) {
        *was = Some(lit);
        let shown = if lit { Visibility::Visible } else { Visibility::Hidden };
        (*turning.1, *flash.1) = (shown, shown);
        if let Some(lens) = materials.get_mut(&lamp.lens) {
            lens.emissive = if lit { LinearRgba::rgb(14.0, 11.0, 6.5) } else { LinearRgba::BLACK };
        }
    }
    if !lit {
        return;
    }
    let turn = turned(play.game.clock);
    let stands = places.get(turning.2.parent()).map_or(Quat::IDENTITY, |g| g.rotation());
    turning.0.rotation = stands.inverse() * Quat::from_rotation_y(turn);
    for mut sweep in &mut sweeps {
        sweep.intensity = 9.0e8 * dark;
    }
    if let Some(beam) = materials.get_mut(&lamp.beam) {
        beam.base_color = Color::linear_rgba(1.0 * dark, 0.9 * dark, 0.68 * dark, 1.0);
    }
    let to = cam.translation - flash.0.translation;
    let on = caught(turn, to);
    // Never smaller than a star, however far off.
    flash.0.scale = Vec3::splat(2.2 + to.length() * (0.012 + 0.05 * on));
    flash.0.rotation = cam.rotation;
    if let Some(material) = materials.get_mut(&lamp.flash) {
        let much = (0.2 + 0.8 * on) * (0.35 + 0.65 * dark);
        material.base_color = Color::linear_rgba(much, much * 0.9, much * 0.68, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_flashes_twice_a_turn_whoever_is_looking() {
        for to in [Vec3::X, Vec3::new(-3.0, 1.0, 8.0), Vec3::NEG_Z] {
            let seen: Vec<bool> = (0..720).map(|k| caught(turned(ROUND * k as f64 / 720.0), to) > 0.5).collect();
            let flashes = (0..720).filter(|&k| seen[k] && !seen[(k + 719) % 720]).count();
            assert_eq!(flashes, 2, "seen from {to}");
        }
    }
}
