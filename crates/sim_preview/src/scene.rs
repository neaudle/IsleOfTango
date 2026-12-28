// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sky, sun, sea and everything that stands on the island. Buildings are
//! drawn straight from the world's obstacle list, so a wall the rover can
//! bump into is exactly the wall on screen.

use bevy::light::{CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use tango_core::cargo::{Item, ItemKind};
use tango_core::world::{Look, Obstacle, WORLD_D, WORLD_W};

#[derive(Component)]
pub struct Sun;
#[derive(Component)]
pub struct SkyDome;

pub fn srgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Roof paints of the harbour village.
const ROOFS: [u32; 6] = [0xa8322d, 0x1f7a78, 0x2b5d8c, 0xc9a23a, 0x8a2f3b, 0x3f7f4f];
const WALLS: [u32; 6] = [0x8b8378, 0x6f665c, 0x9a8f7f, 0xd8d2c4, 0x7a6f63, 0xb7ad9c];

pub fn setup(
    mut commands: Commands,
    world: Res<crate::Island>,
    play: Res<crate::Play>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.spawn((
        Sun,
        DirectionalLight { illuminance: 9000.0, shadows_enabled: true, ..default() },
        Transform::from_xyz(-400.0, 660.0, 300.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder { num_cascades: 4, minimum_distance: 0.3, first_cascade_far_bound: 7.0, maximum_distance: 420.0, ..default() }.build(),
    ));
    commands.insert_resource(GlobalAmbientLight { color: srgb(0xf2f1ea), brightness: 520.0, ..default() });

    // The sky: a big unlit shell that travels with the camera.
    let sky = materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, cull_mode: None, fog_enabled: false, ..default() });
    commands.spawn((
        SkyDome,
        Mesh3d(meshes.add(sky_mesh())),
        MeshMaterial3d(sky),
        Transform::from_scale(Vec3::splat(11000.0)),
        NotShadowCaster,
    ));

    // The sea, and the tarn.
    let sea = materials.add(StandardMaterial {
        base_color: Color::srgba(0.03, 0.17, 0.28, 0.9),
        perceptual_roughness: 0.12,
        reflectance: 0.6,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(60000.0, 60000.0))),
        MeshMaterial3d(sea.clone()),
        Transform::from_xyz(WORLD_W / 2.0, 0.0, WORLD_D / 2.0),
        NotShadowCaster,
    ));
    for lake in &world.0.lakes {
        commands.spawn((
            Mesh3d(meshes.add(Circle::new(lake.radius))),
            MeshMaterial3d(sea.clone()),
            Transform::from_xyz(lake.centre.x, lake.level, lake.centre.y).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            NotShadowCaster,
        ));
    }

    // A few fair-weather clouds, far off, for depth.
    let cloud = materials.add(StandardMaterial { base_color: Color::linear_rgb(2.6, 2.6, 2.7), unlit: true, fog_enabled: false, ..default() });
    let puff = meshes.add(Sphere::new(1.0).mesh().ico(3).unwrap());
    for i in 0..26 {
        let r = |salt: u32| world.0.scatter(i, 7, salt);
        let centre = Vec3::new(r(1) * 16000.0 - 4000.0, 1100.0 + r(2) * 500.0, r(3) * 14000.0 - 5000.0);
        for k in 0..5 {
            let q = |salt: u32| world.0.scatter(i * 16 + k, 9, salt);
            let size = 220.0 + q(1) * 260.0;
            commands.spawn((
                Mesh3d(puff.clone()),
                MeshMaterial3d(cloud.clone()),
                Transform::from_translation(centre + Vec3::new((q(2) - 0.5) * 900.0, (q(3) - 0.5) * 90.0, (q(4) - 0.5) * 500.0))
                    .with_scale(Vec3::new(size * 1.7, size * 0.42, size)),
                NotShadowCaster,
            ));
        }
    }

    // Rock and willow are drawn by the hillside, in `wild`.
    for ob in world.0.obstacles.iter().filter(|o| !matches!(o.look, Look::Rock | Look::Willow)) {
        build(&mut commands, &mut meshes, &mut materials, &mut images, &world.0, ob);
    }
    for (i, item) in play.game.items.iter().enumerate() {
        let tape = play.game.errands.iter().find(|e| e.item == i).and_then(|e| play.game.people.get(e.who)).map(|p| p.build.top);
        loose(&mut commands, &mut meshes, &mut materials, i, item, tape);
    }
    cradle(&mut commands, &mut meshes, &mut materials, &world.0);
}

/// One loose thing, drawn to its real size.
#[derive(Component)]
pub struct ItemView(usize);

fn loose(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, index: usize, item: &Item, tape: Option<u32>) {
    let h = item.half;
    let root = commands.spawn((ItemView(index), Transform::from_translation(item.pos).with_rotation(item.rot), Visibility::Visible)).id();
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    match item.kind {
        ItemKind::Battery => {
            // A scuffed grey case with a hazard band, two terminals and a
            // carry strap: plainly heavy.
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0 - 0.02, h.z * 2.0), paint(materials, 0x3a3f45, 0.6), Transform::from_xyz(0.0, -0.01, 0.0));
            part(commands, meshes, root, block(h.x * 2.0 + 0.004, 0.02, h.z * 2.0 + 0.004), paint(materials, 0x24272b, 0.5), Transform::from_xyz(0.0, h.y - 0.01, 0.0));
            part(commands, meshes, root, block(h.x * 2.0 + 0.003, 0.035, h.z * 2.0 + 0.003), paint(materials, 0xe0a81c, 0.6), Transform::from_xyz(0.0, -0.01, 0.0));
            for (sz, hex) in [(-1.0, 0xb0362c), (1.0, 0x1c1d20)] {
                part(commands, meshes, root, Mesh::from(Cylinder::new(0.012, 0.016)), paint(materials, hex, 0.4), Transform::from_xyz(0.035, h.y + 0.006, sz * h.z * 0.6));
            }
            part(commands, meshes, root, block(0.02, 0.006, h.z * 1.1), paint(materials, 0xeb792a, 0.85), Transform::from_xyz(-0.03, h.y + 0.004, 0.0));
        }
        ItemKind::Parcel => {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, 0xb08a5a, 0.9), Transform::IDENTITY);
            // Tape in the colour of whoever it is for.
            part(commands, meshes, root, block(0.035, h.y * 2.0 + 0.002, h.z * 2.0 + 0.002), paint(materials, tape.unwrap_or(0xd8cfb8), 0.6), Transform::IDENTITY);
            part(commands, meshes, root, block(0.07, 0.002, 0.05), paint(materials, 0xf3efe4, 0.8), Transform::from_xyz(0.045, h.y + 0.001, 0.05));
        }
        ItemKind::Tote => {
            let shell = paint(materials, 0x2f6f8f, 0.7);
            part(commands, meshes, root, block(h.x * 2.0, 0.012, h.z * 2.0), shell.clone(), Transform::from_xyz(0.0, -h.y + 0.006, 0.0));
            for sx in [-1.0, 1.0] {
                part(commands, meshes, root, block(0.012, h.y * 2.0, h.z * 2.0), shell.clone(), Transform::from_xyz(sx * (h.x - 0.006), 0.0, 0.0));
            }
            for sz in [-1.0, 1.0] {
                part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, 0.012), shell.clone(), Transform::from_xyz(0.0, 0.0, sz * (h.z - 0.006)));
            }
            // A coil of line left in the bottom.
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.06, 0.03)), paint(materials, 0xd9c9a0, 0.95), Transform::from_xyz(0.01, -h.y + 0.027, 0.03));
        }
    }
}

/// The battery cradle beside the jetty's charger: a steel tray wired to the post.
fn cradle(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, world: &tango_core::world::World) {
    let c = tango_core::island::JETTY_CRADLE;
    let y = world.height(c.x, c.y);
    let root = commands.spawn((Transform::from_xyz(c.x, y, c.y), Visibility::Visible)).id();
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    let steel = paint(materials, 0x2b2d30, 0.6);
    let yellow = paint(materials, 0xd9a520, 0.5);
    part(commands, meshes, root, block(0.5, 0.008, 0.5), steel.clone(), Transform::from_xyz(0.0, 0.004, 0.0));
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        part(commands, meshes, root, block(0.07, 0.012, 0.07), yellow.clone(), Transform::from_xyz(sx * 0.215, 0.012, sz * 0.215));
    }
    // Two sprung contacts and the cable run to the post.
    for sz in [-0.08, 0.08] {
        part(commands, meshes, root, block(0.03, 0.012, 0.03), paint(materials, 0xb87333, 0.3), Transform::from_xyz(0.0, 0.011, sz));
    }
    part(commands, meshes, root, block(1.1, 0.02, 0.03), paint(materials, 0x17181a, 0.9), Transform::from_xyz(0.78, 0.01, 0.0));
}

/// Loose things are drawn wherever the game says they are.
pub fn cargo(play: Res<crate::Play>, mut views: Query<(&ItemView, &mut Transform)>) {
    for (view, mut t) in &mut views {
        if let Some(item) = play.game.items.get(view.0) {
            t.translation = item.pos;
            t.rotation = item.rot;
        }
    }
}

/// A sphere whose colour brightens from the zenith down to the horizon.
/// The material carries the zenith colour; these vertex colours multiply it.
fn sky_mesh() -> Mesh {
    use bevy::mesh::VertexAttributeValues;
    let mut mesh = Sphere::new(1.0).mesh().uv(48, 24);
    let colours: Vec<[f32; 4]> = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(points)) => points
            .iter()
            .map(|p| {
                let t = 1.0 - (p[1].max(0.0) / 0.55).clamp(0.0, 1.0);
                let t = t * t;
                [1.0 + 2.6 * t, 1.0 + 1.1 * t, 1.0 + 0.32 * t, 1.0]
            })
            .collect(),
        _ => Vec::new(),
    };
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    mesh
}

/// A gable roof over a `2a x 2b` footprint, ridge along z, `rise` high.
pub fn gable(a: f32, b: f32, rise: f32) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut face = |pts: &[Vec3]| {
        let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalize();
        let base = positions.len() as u32;
        for p in pts {
            positions.push(p.to_array());
            normals.push(n.to_array());
        }
        for k in 1..pts.len() as u32 - 1 {
            indices.extend([base, base + k, base + k + 1]);
        }
    };
    let (l, r, top) = (-a, a, rise);
    face(&[Vec3::new(l, 0.0, b), Vec3::new(0.0, top, b), Vec3::new(0.0, top, -b), Vec3::new(l, 0.0, -b)]);
    face(&[Vec3::new(r, 0.0, -b), Vec3::new(0.0, top, -b), Vec3::new(0.0, top, b), Vec3::new(r, 0.0, b)]);
    face(&[Vec3::new(l, 0.0, b), Vec3::new(r, 0.0, b), Vec3::new(0.0, top, b)]);
    face(&[Vec3::new(r, 0.0, -b), Vec3::new(l, 0.0, -b), Vec3::new(0.0, top, -b)]);
    face(&[Vec3::new(l, 0.0, -b), Vec3::new(r, 0.0, -b), Vec3::new(r, 0.0, b), Vec3::new(l, 0.0, b)]);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(indices))
}

pub fn paint(materials: &mut Assets<StandardMaterial>, hex: u32, rough: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, ..default() })
}

pub fn part(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, mesh: Mesh, material: Handle<StandardMaterial>, at: Transform) {
    let child = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), at)).id();
    commands.entity(root).add_child(child);
}

fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, world: &tango_core::world::World, ob: &Obstacle) {
    let h = ob.half;
    let tint = ob.tint as usize % 6;
    let root = commands
        .spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible))
        .id();
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    if crate::roadside::build(commands, meshes, materials, images, world, root, ob) {
        return;
    }
    match ob.look {
        Look::Rock | Look::Willow | Look::Signpost | Look::Post | Look::Hut | Look::Bench => {}
        Look::House | Look::Shed | Look::Depot => {
            let wall = match ob.look {
                Look::Depot => paint(materials, 0x8d9496, 0.6),
                _ => paint(materials, WALLS[tint], 0.9),
            };
            let roof = paint(materials, if ob.look == Look::Depot { 0x4a5a63 } else { ROOFS[tint] }, 0.7);
            let dark = paint(materials, 0x23262b, 0.4);
            let trim = paint(materials, 0xe9e4d6, 0.8);
            let base = paint(materials, 0x5c5852, 0.95);
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), wall, Transform::IDENTITY);
            // A stone footing that shows where the ground falls away.
            part(commands, meshes, root, block(h.x * 2.0 + 0.12, 0.5, h.z * 2.0 + 0.12), base, Transform::from_xyz(0.0, -h.y + 0.25, 0.0));
            let rise = if ob.look == Look::Shed { h.x * 0.45 } else { h.x * 0.75 };
            part(commands, meshes, root, gable(h.x + 0.35, h.z + 0.4, rise), roof, Transform::from_xyz(0.0, h.y, 0.0));
            // Door on the south end, windows either side of it and along the walls.
            let door_h = if ob.look == Look::Depot { 3.0 } else { 1.9 };
            let door_w = if ob.look == Look::Depot { 3.4 } else { 0.9 };
            let wall_h = match ob.look {
                Look::Depot => 4.4,
                Look::Shed => 2.2,
                _ => 3.0,
            };
            part(commands, meshes, root, block(door_w, door_h, 0.08), dark.clone(), Transform::from_xyz(0.0, h.y - wall_h + door_h * 0.5, h.z));
            if ob.look == Look::House {
                for sx in [-1.0, 1.0] {
                    part(commands, meshes, root, block(0.95, 0.85, 0.08), trim.clone(), Transform::from_xyz(sx * h.x * 0.58, h.y - 1.45, h.z));
                    part(commands, meshes, root, block(0.75, 0.65, 0.1), dark.clone(), Transform::from_xyz(sx * h.x * 0.58, h.y - 1.45, h.z + 0.01));
                    for sz in [-0.45, 0.45] {
                        part(commands, meshes, root, block(0.08, 0.85, 0.95), trim.clone(), Transform::from_xyz(sx * h.x, h.y - 1.45, sz * h.z));
                        part(commands, meshes, root, block(0.1, 0.65, 0.75), dark.clone(), Transform::from_xyz(sx * (h.x + 0.01), h.y - 1.45, sz * h.z));
                    }
                }
                // Chimney.
                part(commands, meshes, root, block(0.45, 1.1, 0.45), paint(materials, 0x4f4a45, 0.9), Transform::from_xyz(h.x * 0.4, h.y + h.x * 0.6, -h.z * 0.4));
            }
        }
        Look::Charger | Look::JettyCharger => {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, 0xd9a520, 0.5), Transform::IDENTITY);
            let lamp = materials.add(StandardMaterial { base_color: srgb(0xc8ff5a), emissive: LinearRgba::rgb(1.6, 3.2, 0.5), ..default() });
            let cap = commands.spawn((
                Mesh3d(meshes.add(block(0.39, 0.15, 0.39))),
                MeshMaterial3d(lamp),
                Transform::from_xyz(0.0, h.y + 0.075, 0.0),
                ChildOf(root),
            )).id();
            if ob.look == Look::JettyCharger {
                commands.entity(cap).insert(JettyLamp);
            }
            for y in [0.16, 0.31] {
                part(commands, meshes, root, block(0.45, 0.065, 0.45), paint(materials, 0x322e29, 0.75), Transform::from_xyz(0.0, y, 0.0));
            }
        }
        Look::Crate => {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, [0x8a6a45, 0x2f6f73, 0x9c8f7a][tint % 3], 0.85), Transform::IDENTITY);
        }
        Look::Mast => {
            let steel = paint(materials, 0x9b3a2e, 0.6);
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), steel.clone(), Transform::IDENTITY);
            part(commands, meshes, root, block(2.6, 0.12, 0.12), steel.clone(), Transform::from_xyz(0.0, h.y - 0.8, 0.0));
            part(commands, meshes, root, block(0.12, 0.12, 1.8), steel, Transform::from_xyz(0.0, h.y - 1.6, 0.0));
            let lamp = materials.add(StandardMaterial { base_color: srgb(0xff5040), emissive: LinearRgba::rgb(6.0, 0.6, 0.3), ..default() });
            part(commands, meshes, root, Mesh::from(Sphere::new(0.22)), lamp, Transform::from_xyz(0.0, h.y + 0.2, 0.0));
        }
        Look::Cairn => {
            let stone = paint(materials, 0x6b6964, 0.95);
            part(commands, meshes, root, block(h.x * 2.0, h.y * 1.1, h.z * 2.0), stone.clone(), Transform::from_xyz(0.0, -h.y * 0.45, 0.0));
            part(commands, meshes, root, block(h.x * 1.4, h.y * 0.7, h.z * 1.4), stone.clone(), Transform::from_xyz(0.05, h.y * 0.45, -0.03).with_rotation(Quat::from_rotation_y(0.5)));
            part(commands, meshes, root, block(h.x * 0.8, h.y * 0.4, h.z * 0.8), stone, Transform::from_xyz(-0.03, h.y * 0.95, 0.02).with_rotation(Quat::from_rotation_y(1.1)));
        }
        Look::Bunker => {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, 0x7d8078, 0.95), Transform::IDENTITY);
            part(commands, meshes, root, block(h.x * 1.3, 0.28, 0.1), paint(materials, 0x15171a, 0.5), Transform::from_xyz(0.0, h.y - 0.6, h.z));
            part(commands, meshes, root, block(h.x * 2.2, 0.25, h.z * 2.2), paint(materials, 0x5d6a4a, 0.95), Transform::from_xyz(0.0, h.y + 0.1, 0.0));
        }
        Look::Skiff => skiff(commands, meshes, materials, root, h),
        Look::Relay => relay(commands, meshes, materials, root, h),
        Look::Pier => {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, 0x6e5a44, 0.9), Transform::IDENTITY);
        }
    }
}

/// Sun height above the horizon (-1..1) for a minute of the day.
pub fn sun_height(minute: f32) -> f32 {
    // Noon at 13:00 local, a long northern summer day.
    let phase = (minute / 1440.0 - 13.0 / 24.0) * std::f32::consts::TAU;
    0.42 + 0.58 * phase.cos() - 0.18
}

fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

pub struct Daylight {
    pub sun_dir: Vec3,
    pub sky: [f32; 3],
    pub horizon: [f32; 3],
    pub sun_colour: [f32; 3],
    pub strength: f32,
}

pub fn daylight(minute: f32) -> Daylight {
    let h = sun_height(minute);
    let phase = (minute / 1440.0 - 13.0 / 24.0) * std::f32::consts::TAU;
    // The sun swings round through the south.
    let elevation = (h.clamp(-0.3, 1.0) * 0.95).asin().max(0.07);
    let azimuth = phase;
    let sun_dir = Vec3::new(-azimuth.sin() * elevation.cos(), elevation.sin(), elevation.cos() * azimuth.cos()).normalize();
    let day = ((h + 0.05) / 0.3).clamp(0.0, 1.0);
    let dusk = (1.0 - (h / 0.28).abs()).clamp(0.0, 1.0);
    let sky = blend(blend([0.02, 0.03, 0.07], [0.30, 0.52, 0.82], day), [0.42, 0.44, 0.66], dusk * 0.6);
    let horizon = blend(blend([0.05, 0.07, 0.12], [0.74, 0.85, 0.93], day), [0.98, 0.62, 0.40], dusk * 0.75);
    let sun_colour = blend([1.0, 0.97, 0.9], [1.0, 0.58, 0.32], dusk);
    Daylight { sun_dir, sky, horizon, sun_colour, strength: day }
}

pub fn light(
    play: Res<crate::Play>,
    mut sun: Single<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut dome: Single<(&MeshMaterial3d<StandardMaterial>, &mut Transform), (With<SkyDome>, Without<Sun>, Without<crate::MainCam>)>,
    mut fog: Single<(&mut DistanceFog, &Transform), (With<crate::MainCam>, Without<Sun>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut clear: ResMut<ClearColor>,
) {
    let d = daylight(play.game.minute_of_day());
    let c = |v: [f32; 3]| Color::srgb(v[0], v[1], v[2]);
    sun.0.illuminance = 1200.0 + 13500.0 * d.strength;
    sun.0.color = c(d.sun_colour);
    *sun.1 = Transform::IDENTITY.looking_to(-d.sun_dir, Vec3::Y);
    ambient.brightness = 150.0 + 1250.0 * d.strength;
    ambient.color = c(blend(d.sky, [1.0, 0.98, 0.94], 0.78));
    // Distance fades to the horizon colour, bluer the farther you look.
    let haze = blend(d.horizon, d.sky, 0.2);
    fog.0.color = c(haze);
    fog.0.directional_light_color = c(d.sun_colour).with_alpha(0.35);
    clear.0 = c(haze);
    if let Some(material) = materials.get_mut(&dome.0.0) {
        material.base_color = c(d.sky);
    }
    dome.1.translation = fog.1.translation;
}

pub fn fog() -> DistanceFog {
    DistanceFog {
        color: Color::srgb(0.7, 0.8, 0.9),
        directional_light_color: Color::srgba(1.0, 0.95, 0.85, 0.35),
        directional_light_exponent: 18.0,
        falloff: FogFalloff::from_visibility_colors(9000.0, Color::srgb(0.35, 0.5, 0.66), Color::srgb(0.8, 0.84, 0.9)),
    }
}

#[derive(Component)]
pub struct JettyLamp;

pub fn jetty_power(
    play: Res<crate::Play>,
    lamps: Query<&MeshMaterial3d<StandardMaterial>, With<JettyLamp>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<Option<bool>>,
) {
    let on = play.game.jetty_powered();
    if *last == Some(on) {
        return;
    }
    for handle in &lamps {
        if let Some(lamp) = materials.get_mut(&handle.0) {
            lamp.base_color = srgb(if on { 0xc8ff5a } else { 0x442820 });
            lamp.emissive = if on { LinearRgba::rgb(1.6, 3.2, 0.5) } else { LinearRgba::BLACK };
            *last = Some(on);
        }
    }
}

/// Fresh paint for the skiff on the green.
pub const SKIFF_RED: u32 = 0xb5352a;
const SKIFF_BARE: u32 = 0xb9b4a6;
const STRAKES: usize = 6;

/// One length of the skiff's hull, bow first. It is painted when the work reaches it.
#[derive(Component)]
pub struct Strake(usize);
#[derive(Component)]
pub struct RelayLamp;

/// One length of a small boat's hull between two frames: `(z, half beam,
/// depth, sheer)` each. Open on top, seen from both sides.
fn strake(a: [f32; 4], b: [f32; 4]) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let frame = |f: [f32; 4]| {
        let [z, beam, depth, sheer] = f;
        [
            Vec3::new(-beam, sheer, z),
            Vec3::new(-beam * 0.74, sheer - depth * 0.62, z),
            Vec3::new(0.0, sheer - depth, z),
            Vec3::new(beam * 0.74, sheer - depth * 0.62, z),
            Vec3::new(beam, sheer, z),
        ]
    };
    let (fa, fb) = (frame(a), frame(b));
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for k in 0..4 {
        let quad = [fa[k], fa[k + 1], fb[k + 1], fb[k]];
        let n = (quad[1] - quad[0]).cross(quad[3] - quad[0]).normalize_or_zero();
        let base = positions.len() as u32;
        for p in quad {
            positions.push(p.to_array());
            normals.push(n.to_array());
        }
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(indices))
}

fn skiff(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, h: Vec3) {
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    // Bow at -z, a flat transom at +z.
    let frames: [[f32; 4]; STRAKES + 1] = [
        [-h.z, 0.03, 0.34, 0.14],
        [-h.z * 0.72, 0.36, 0.5, 0.06],
        [-h.z * 0.38, 0.6, 0.56, 0.01],
        [0.0, 0.7, 0.58, 0.0],
        [h.z * 0.36, 0.69, 0.57, 0.0],
        [h.z * 0.7, 0.62, 0.52, 0.02],
        [h.z * 0.97, 0.54, 0.46, 0.04],
    ];
    let top = h.y - 0.14;
    for k in 0..STRAKES {
        let paint = materials.add(StandardMaterial { base_color: srgb(SKIFF_BARE), perceptual_roughness: 0.85, cull_mode: None, double_sided: true, ..default() });
        let plank = commands.spawn((Strake(k), Mesh3d(meshes.add(strake(frames[k], frames[k + 1]))), MeshMaterial3d(paint), Transform::from_xyz(0.0, top, 0.0))).id();
        commands.entity(root).add_child(plank);
    }
    let wood = paint(materials, 0x8a6a45, 0.9);
    let last = frames[STRAKES];
    part(commands, meshes, root, block(last[1] * 2.0, last[2] * 0.8, 0.03), wood.clone(), Transform::from_xyz(0.0, top + last[3] - last[2] * 0.4, last[0]));
    for z in [-h.z * 0.3, h.z * 0.35] {
        part(commands, meshes, root, block(1.3, 0.03, 0.22), wood.clone(), Transform::from_xyz(0.0, top - 0.16, z));
    }
    // Two trestles under the keel, legs down to the grass.
    let keel = top - 0.57;
    let ground = -h.y + 0.6;
    for z in [-h.z * 0.5, h.z * 0.55] {
        part(commands, meshes, root, block(1.5, 0.08, 0.1), wood.clone(), Transform::from_xyz(0.0, keel - 0.04, z));
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let leg = keel - ground + 0.5;
            part(commands, meshes, root, block(0.07, leg, 0.07), wood.clone(), Transform::from_xyz(sx * 0.62, keel - 0.08 - leg * 0.5 + 0.04, z + sz * 0.16).with_rotation(Quat::from_rotation_x(sz * 0.22)));
        }
    }
}

fn relay(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, h: Vec3) {
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    let steel = paint(materials, 0x7f8a8c, 0.6);
    let rust = paint(materials, 0x8a5a3c, 0.9);
    part(commands, meshes, root, block(0.09, h.y * 2.0, 0.09), steel.clone(), Transform::IDENTITY);
    // A whip, two crossed aerials and a dish pointed at the village.
    part(commands, meshes, root, block(0.02, 1.4, 0.02), steel.clone(), Transform::from_xyz(0.0, h.y + 0.7, 0.0));
    for (y, len, turn) in [(h.y - 0.3, 1.5, 0.0), (h.y - 0.75, 1.1, 0.0), (h.y - 1.2, 0.8, 0.0)] {
        part(commands, meshes, root, block(len, 0.025, 0.025), steel.clone(), Transform::from_xyz(0.0, y, 0.0).with_rotation(Quat::from_rotation_y(turn)));
    }
    part(commands, meshes, root, block(0.03, 0.03, 1.2), steel.clone(), Transform::from_xyz(0.0, h.y - 0.75, 0.0));
    part(commands, meshes, root, Mesh::from(Cylinder::new(0.34, 0.05)), paint(materials, 0xd8d2c4, 0.7), Transform::from_xyz(0.0, h.y - 1.9, 0.22).with_rotation(Quat::from_rotation_x(1.35)));
    // What keeps it running: a panel tilted south and a cabinet gone to rust.
    part(commands, meshes, root, block(0.9, 0.03, 0.6), paint(materials, 0x1d2c4a, 0.25), Transform::from_xyz(0.0, 0.1, 0.5).with_rotation(Quat::from_rotation_x(0.6)));
    part(commands, meshes, root, block(0.42, 0.7, 0.3), rust, Transform::from_xyz(0.0, -h.y + 1.05, -0.24));
    let lamp = materials.add(StandardMaterial { base_color: srgb(0x332c28), ..default() });
    let bulb = commands.spawn((RelayLamp, Mesh3d(meshes.add(Sphere::new(0.11))), MeshMaterial3d(lamp), Transform::from_xyz(0.0, h.y + 0.02, 0.0), ChildOf(root))).id();
    let _ = bulb;
}

/// What the residents' work has changed: paint along the skiff, and the
/// relay's lamp once it is running again.
pub fn works(
    play: Res<crate::Play>,
    strakes: Query<(&Strake, &MeshMaterial3d<StandardMaterial>)>,
    lamps: Query<&MeshMaterial3d<StandardMaterial>, With<RelayLamp>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<(usize, u8)>,
) {
    use tango_core::island::{PAINT_ERRAND, RELAY_ERRAND};
    use tango_core::people::Stage;
    let painted = play.game.errands.get(PAINT_ERRAND).map_or(0, |e| if e.stage == Stage::Done { STRAKES } else { (e.progress * STRAKES as f32) as usize });
    // A slow double blink, the way a beacon says it is alive.
    let beat = (play.game.clock / 30.0).rem_euclid(2.4);
    let running = play.game.errands.get(RELAY_ERRAND).is_some_and(|e| e.stage == Stage::Done);
    let lit = if !running { 0 } else if beat < 0.15 || (0.4..0.55).contains(&beat) { 2 } else { 1 };
    if *last == (painted + 1, lit) {
        return;
    }
    *last = (painted + 1, lit);
    for (strake, handle) in &strakes {
        if let Some(paint) = materials.get_mut(&handle.0) {
            paint.base_color = srgb(if strake.0 < painted { SKIFF_RED } else { SKIFF_BARE });
            paint.perceptual_roughness = if strake.0 < painted { 0.35 } else { 0.85 };
        }
    }
    for handle in &lamps {
        if let Some(lamp) = materials.get_mut(&handle.0) {
            lamp.base_color = srgb([0x332c28, 0x2f6b3a, 0xb8ffb0][lit as usize]);
            lamp.emissive = [LinearRgba::BLACK, LinearRgba::rgb(0.05, 0.4, 0.1), LinearRgba::rgb(4.0, 18.0, 5.0)][lit as usize];
        }
    }
}
