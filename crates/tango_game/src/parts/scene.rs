// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sun, sea and everything that stands on the island. (What lies
//! loose on it is drawn by `things`.) Buildings are
//! drawn straight from the world's obstacle list, so a wall the rover can
//! bump into is exactly the wall on screen.

use crate::rest::Settle;
use bevy::light::{CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use tango_core::game::sun_height;
use tango_core::noise::smoothstep;
use tango_core::weather::Sky;
use tango_core::world::{Look, Obstacle, WORLD_D, WORLD_W};

#[derive(Component)]
pub struct Sun;

pub fn srgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}


pub fn plugin(app: &mut App) {
    use crate::Stage;
    app.add_systems(Startup, setup)
        .add_systems(Update, (works, engine, float_skiff, tide).in_set(Stage::Show))
        // The light takes its colour from the sky the camera has just been shown.
        .add_systems(Update, (light.after(crate::sky::sync), jetty_power).in_set(Stage::Surroundings));
}

fn setup(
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

    // The sea, and the tarn.
    let sea = materials.add(StandardMaterial {
        // Clear enough to see the bottom through where it is shallow. The
        // deep is dark because the bottom is (`World::under`).
        base_color: Color::srgba(0.03, 0.17, 0.28, 0.84),
        perceptual_roughness: 0.12,
        reflectance: 0.6,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    commands.spawn((
        Sea,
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

    let mut kit = crate::village::Kit::default();
    // Rock and willow are drawn by the hillside, in `wild`.
    for ob in world.0.obstacles.iter().filter(|o| !matches!(o.look, Look::Rock | Look::Willow | Look::Spruce | Look::Alder)) {
        build(&mut commands, &mut meshes, &mut materials, &mut images, &world.0, &mut kit, &play.game.people, ob);
    }
    commands.insert_resource(kit);
    cradle(&mut commands, &mut meshes, &mut materials, &world.0);
    tarp(&mut commands, &mut meshes, &mut materials, &world.0);
    drift(&mut commands, &mut meshes, &mut materials, &world.0);
}

/// The sea, which stands wherever the tide has it.
#[derive(Component)]
struct Sea;

fn tide(play: Res<crate::Play>, mut sea: Query<&mut Transform, With<Sea>>) {
    for mut at in &mut sea {
        let to = Transform { translation: Vec3 { y: play.game.world.tide(), ..at.translation }, ..*at };
        at.settle(to);
    }
}

/// The flywheel of the carding engine at Ramsfold.
#[derive(Component)]
pub struct Flywheel;

/// The engine turns once its belt has been fitted.
pub fn engine(play: Res<crate::Play>, time: Res<Time>, mut wheels: Query<&mut Transform, With<Flywheel>>) {
    use tango_core::people::Stage;
    if play.paused || !play.game.errands.get(tango_core::island::BELT_ERRAND).is_some_and(|e| e.stage == Stage::Done) {
        return;
    }
    for mut t in &mut wheels {
        t.rotate_local_y(time.delta_secs() * 5.0);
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

/// The depot's parts tarp: sun-bleached canvas pegged flat on the asphalt,
/// pale enough that a rack or a rolled pennant lying on it shows from across
/// the yard. It lies on the fall of the ground and is no thicker than a hem.
fn tarp(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, world: &tango_core::world::World) {
    let (c, yaw, half) = tango_core::island::KIT_TARP;
    let on = |a: f32, b: f32| {
        let (x, z) = (c.x + a * yaw.cos() + b * yaw.sin(), c.y - a * yaw.sin() + b * yaw.cos());
        Vec3::new(x, world.height(x, z), z)
    };
    let along = (on(half.x, 0.0) - on(-half.x, 0.0)).normalize();
    let up = along.cross(on(0.0, half.y) - on(0.0, -half.y)).normalize();
    let up = if up.y < 0.0 { -up } else { up };
    let rot = Quat::from_mat3(&Mat3::from_cols(along, up, along.cross(up)));
    let root = commands.spawn((Transform::from_translation(on(0.0, 0.0)).with_rotation(rot), Visibility::Visible)).id();
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    let canvas = paint(materials, 0xd8cfae, 0.95);
    let hem = paint(materials, 0x9c8f68, 0.95);
    let brass = paint(materials, 0xb08a3c, 0.4);
    part(commands, meshes, root, block(half.x * 2.0, 0.006, half.y * 2.0), canvas, Transform::from_xyz(0.0, 0.005, 0.0));
    // A stitched hem all round, and the fold lines from years rolled up in the store.
    for side in [-1.0, 1.0] {
        part(commands, meshes, root, block(half.x * 2.0, 0.008, 0.07), hem.clone(), Transform::from_xyz(0.0, 0.006, side * (half.y - 0.035)));
        part(commands, meshes, root, block(0.07, 0.008, half.y * 2.0), hem.clone(), Transform::from_xyz(side * (half.x - 0.035), 0.006, 0.0));
        part(commands, meshes, root, block(0.012, 0.0065, half.y * 2.0 - 0.14), hem.clone(), Transform::from_xyz(side * half.x / 3.0, 0.006, 0.0));
        for end in [-1.0, 1.0] {
            part(commands, meshes, root, block(0.045, 0.012, 0.045), brass.clone(), Transform::from_xyz(end * (half.x - 0.035), 0.007, side * (half.y - 0.035)));
        }
    }
}

/// What lies flat around two of the lost things and catches the eye before
/// they do: the torn net the float came ashore in, and the two skid timbers
/// a boat was last dragged out of the tarn over. Nothing here stands higher
/// than a tyre tread.
fn drift(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, world: &tango_core::world::World) {
    use tango_core::island::{FLOAT_AT, PADDLE_AT};
    // One straight length lying on the ground from `a` to `b`, following the fall of it.
    let mut strand = |a: Vec2, b: Vec2, wide: f32, thick: f32, material: Handle<StandardMaterial>| {
        let (pa, pb) = (Vec3::new(a.x, world.height(a.x, a.y), a.y), Vec3::new(b.x, world.height(b.x, b.y), b.y));
        let mid = (a + b) * 0.5;
        let centre = Vec3::new(mid.x, world.height(mid.x, mid.y).max((pa.y + pb.y) * 0.5) + thick * 0.4, mid.y);
        let at = Transform::from_translation(centre).looking_to(pb - pa, world.normal(mid.x, mid.y));
        commands.spawn((Mesh3d(meshes.add(Cuboid::new(wide, thick, pa.distance(pb)))), MeshMaterial3d(material), at));
    };
    // The net: a square of tarred twine dragged out of true, the kelp the
    // tide left with it, and cork floats along its head rope.
    let twine = paint(materials, 0x2c241c, 0.95);
    let (o, u, v) = (FLOAT_AT + Vec2::new(0.25, 0.2), Vec2::new(0.92, 0.38), Vec2::new(-0.3, 0.95));
    let corner = |i: f32, j: f32| o + u * (i - 0.5) * 1.5 + v * (j - 0.5) * (1.5 - 0.35 * i);
    for k in 0..8 {
        let t = k as f32 / 7.0;
        for half in 0..2 {
            let (h0, h1) = (half as f32 * 0.5, half as f32 * 0.5 + 0.5);
            strand(corner(t, h0), corner(t, h1), 0.012, 0.012, twine.clone());
            strand(corner(h0, t), corner(h1, t), 0.012, 0.012, twine.clone());
        }
    }
    strand(corner(0.0, 0.0), corner(1.0, 0.0), 0.022, 0.02, paint(materials, 0x8a7a5c, 0.9));
    let kelp = paint(materials, 0x34321a, 0.5);
    for (x, z, dx, dz) in [(-0.9, 0.7, 0.5, 0.3), (-0.5, 0.95, 0.45, -0.1), (0.8, -0.7, -0.2, 0.5), (-1.2, -0.1, 0.3, 0.35), (1.1, 0.5, 0.35, 0.3)] {
        let a = FLOAT_AT + Vec2::new(x, z);
        strand(a, a + Vec2::new(dx, dz), 0.045, 0.012, kelp.clone());
        strand(a + Vec2::new(dx, dz), a + Vec2::new(dx * 1.5 + dz * 0.4, dz * 1.5 - dx * 0.4), 0.035, 0.012, kelp.clone());
    }
    // The skids: two grey split logs sunk in the turf, pointing at the
    // water, and the three rungs that held them apart.
    let down = (Vec2::new(2080.0, 2200.0) - PADDLE_AT).normalize();
    let across = Vec2::new(-down.y, down.x);
    let log = paint(materials, 0x7d766a, 0.95);
    let head = PADDLE_AT + down * 0.5 + across * 0.9;
    for side in [-0.4, 0.4] {
        for length in 0..3 {
            let a = head + across * side + down * length as f32;
            strand(a, a + down, 0.13, 0.05, log.clone());
        }
    }
    for rung in [0.4, 1.5, 2.6] {
        strand(head - across * 0.55 + down * rung, head + across * 0.55 + down * rung, 0.09, 0.07, log.clone());
    }
    let cork = meshes.add(Sphere::new(0.032));
    let orange = paint(materials, 0xd9662a, 0.8);
    for k in 0..5 {
        let p = corner(0.1 + k as f32 * 0.2, 0.0);
        let at = Transform::from_xyz(p.x, world.height(p.x, p.y) + 0.03, p.y).with_scale(Vec3::new(1.5, 0.9, 1.0));
        commands.spawn((Mesh3d(cork.clone()), MeshMaterial3d(orange.clone()), at));
    }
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

#[allow(clippy::too_many_arguments)]
fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, world: &tango_core::world::World, kit: &mut crate::village::Kit, people: &[tango_core::people::Resident], ob: &Obstacle) {
    let h = ob.half;
    let tint = ob.tint as usize % 6;
    let root = commands
        .spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible))
        .id();
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    if crate::roadside::build(commands, meshes, materials, images, world, root, ob) || crate::village::build(commands, meshes, materials, images, world, kit, people, root, ob) {
        return;
    }
    match ob.look {
        Look::Rock | Look::Willow | Look::Spruce | Look::Alder | Look::Signpost | Look::Post | Look::Gauge | Look::Hut | Look::Bench | Look::Shelter | Look::Timetable => {}
        // Drawn by `runs_view.rs`, which keeps them up to date.
        Look::JobBoard | Look::Store => {}
        // Drawn by `trials_view.rs`, with what they stand beside.
        Look::TrialPost | Look::TrialSlate => {}
        // Drawn by `light_view.rs`.
        Look::Light | Look::TideClock => {}
        // Drawn by `whale_view.rs`.
        Look::Whale => {}
        Look::GoalPost => {
            // Driftwood off the beach, a band of whatever paint was going so
            // you know which end it is, and a net float jammed on the top.
            let wood = paint(materials, 0xb3a88f, 0.95);
            let lean = Quat::from_rotation_z(if ob.centre.x.fract() > 0.5 { 0.03 } else { -0.025 });
            part(commands, meshes, root, Mesh::from(Cylinder::new(h.x, h.y * 2.0 + 0.3)), wood, Transform::from_xyz(0.0, -0.15, 0.0).with_rotation(lean));
            let band = paint(materials, if ob.tint == 0 { 0xd8452e } else { 0x2f6fb5 }, 0.7);
            for y in [0.22, 0.42] {
                part(commands, meshes, root, Mesh::from(Cylinder::new(h.x + 0.006, 0.11)), band.clone(), Transform::from_translation(lean * Vec3::Y * (h.y - y)).with_rotation(lean));
            }
            part(commands, meshes, root, Mesh::from(Sphere::new(0.085)), paint(materials, 0xf07a24, 0.55), Transform::from_translation(lean * Vec3::Y * (h.y + 0.04)));
        }
        Look::Stall => {
            // Fish-box boards on driftwood legs, a sheet of tin to keep the
            // rain off, and a coffee tin with a slot in the lid for the money.
            let wood = [paint(materials, 0xa89878, 0.95), paint(materials, 0x968667, 0.95), paint(materials, 0xb5a688, 0.95)];
            let leg = paint(materials, 0x6b5d4c, 0.95);
            let top = h.y;
            for k in 0..4 {
                part(commands, meshes, root, block(h.x * 2.0 + 0.04, 0.035, 0.155), wood[k % 3].clone(), Transform::from_xyz(0.01 * (k % 2) as f32, top - 0.018, -0.235 + 0.157 * k as f32));
            }
            // A lip along the front. It has been learned from.
            part(commands, meshes, root, block(h.x * 2.0 + 0.04, 0.085, 0.022), wood[1].clone(), Transform::from_xyz(0.0, top + 0.012, h.z + 0.02));
            for sx in [-1.0, 1.0] {
                for (z, up) in [(-h.z + 0.03, 1.18), (h.z - 0.03, 0.98)] {
                    let foot = -h.y;
                    part(commands, meshes, root, block(0.055, top + up - foot, 0.055), leg.clone(), Transform::from_xyz(sx * (h.x - 0.02), (top + up + foot) * 0.5, z));
                }
                part(commands, meshes, root, block(0.03, 0.05, h.z * 2.0), leg.clone(), Transform::from_xyz(sx * (h.x - 0.02), top - 0.42, 0.0));
            }
            part(commands, meshes, root, block(h.x * 2.0 - 0.04, 0.025, h.z * 1.7), wood[0].clone(), Transform::from_xyz(0.0, top - 0.4, 0.0));
            // The roof falls to the front, and its ribs run with the rain.
            let slope = Quat::from_rotation_x((0.2f32 / (h.z * 2.0 - 0.06)).atan());
            let roof = Transform::from_xyz(0.0, top + 1.1, 0.02).with_rotation(slope);
            part(commands, meshes, root, block(h.x * 2.0 + 0.34, 0.012, 1.0), paint(materials, 0xb5523a, 0.7), roof);
            let rib = paint(materials, 0xc9674c, 0.7);
            for k in -6..=6 {
                part(commands, meshes, root, block(0.045, 0.018, 1.004), rib.clone(), roof * Transform::from_xyz(k as f32 * 0.135, 0.01, 0.0));
            }
            // What is left of the leaves, in a fish box underneath.
            part(commands, meshes, root, block(0.5, 0.17, 0.36), paint(materials, 0x3f7f86, 0.8), Transform::from_xyz(-0.25, top - 0.3, 0.02));
            let leaf = [paint(materials, 0x7fa65a, 0.85), paint(materials, 0x9dbb6c, 0.85)];
            for k in 0..6 {
                let at = Vec3::new(-0.41 + 0.16 * (k % 3) as f32, top - 0.215, -0.06 + 0.16 * (k / 3) as f32);
                part(commands, meshes, root, Mesh::from(Sphere::new(0.085)), leaf[k % 2].clone(), Transform::from_translation(at).with_scale(Vec3::new(1.0, 0.45, 0.9)));
            }
            let tin = Vec3::new(h.x - 0.09, top + 0.06, h.z - 0.09);
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.045, 0.12)), paint(materials, 0xd9a520, 0.45), Transform::from_translation(tin));
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.048, 0.012)), paint(materials, 0xd8d4c8, 0.35), Transform::from_translation(tin + Vec3::Y * 0.063));
            part(commands, meshes, root, block(0.045, 0.002, 0.008), paint(materials, 0x22201d, 0.9), Transform::from_translation(tin + Vec3::Y * 0.07));
        }
        Look::Fence => {
            // Posts every couple of metres and two grey rails between them.
            let wood = paint(materials, 0x8f8676, 0.95);
            let posts = (h.x / 1.1).ceil().max(1.0) as i32;
            for k in -posts..=posts {
                part(commands, meshes, root, block(0.09, h.y * 2.0, 0.09), wood.clone(), Transform::from_xyz(k as f32 * h.x / posts as f32, 0.0, 0.0));
            }
            for y in [0.55, 0.2] {
                part(commands, meshes, root, block(h.x * 2.0, 0.07, 0.035), wood.clone(), Transform::from_xyz(0.0, h.y - 0.9 + y + 0.3, 0.0));
            }
        }
        Look::Engine => {
            // A stationary engine on a cast bed: green paint, a brass
            // oiler, and a spoked flywheel that turns once it has a belt.
            let green = paint(materials, 0x2f5d44, 0.6);
            let iron = paint(materials, 0x2a2c2e, 0.7);
            part(commands, meshes, root, block(h.x * 2.0, 0.16, h.z * 2.0), iron.clone(), Transform::from_xyz(0.0, -h.y + 0.08, 0.0));
            part(commands, meshes, root, block(h.x * 1.3, h.y * 1.3, h.z * 1.2), green.clone(), Transform::from_xyz(0.0, -h.y * 0.2, -h.z * 0.25));
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.035, 0.16)), paint(materials, 0xc9a23a, 0.35), Transform::from_xyz(0.0, h.y * 0.55, -h.z * 0.25));
            let wheel = commands
                .spawn((Flywheel, Transform::from_xyz(h.x + 0.05, 0.02, h.z * 0.35).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)), Visibility::Visible, ChildOf(root)))
                .id();
            part(commands, meshes, wheel, Mesh::from(Torus::new(0.25, 0.31)), iron.clone(), Transform::IDENTITY);
            for k in 0..3 {
                part(commands, meshes, wheel, block(0.56, 0.03, 0.035), iron.clone(), Transform::from_rotation(Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_3)));
            }
            part(commands, meshes, wheel, Mesh::from(Cylinder::new(0.05, 0.07)), green, Transform::IDENTITY);
        }
        Look::House | Look::Porch | Look::Shed | Look::Depot | Look::Leanto | Look::Tank | Look::Pots | Look::Woodpile | Look::DryRack | Look::Line | Look::Dinghy | Look::Barrel | Look::StreetLamp | Look::Bollard | Look::Pile | Look::Boat | Look::Brazier => {}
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
            if ob.tint == 1 {
                // Grow rooms: the door stands open on pink lamplight, day and night.
                let lamps = materials.add(StandardMaterial { base_color: srgb(0xff8ad8), emissive: LinearRgba::rgb(7.0, 1.6, 5.0), ..default() });
                part(commands, meshes, root, block(1.0, 1.7, 0.06), lamps.clone(), Transform::from_xyz(0.0, h.y - 1.3, h.z + 0.01));
                part(commands, meshes, root, block(h.x * 1.3, 0.2, 0.12), lamps, Transform::from_xyz(0.0, h.y - 0.6, h.z));
                commands.spawn((PointLight { color: srgb(0xff7ad0), intensity: 220_000.0, range: 14.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, h.y - 1.0, h.z + 1.2), ChildOf(root)));
            }
        }
        Look::Skiff => {
            // The same boat twice: on its trestles, and where it floats
            // once it has gone in. Only one of them is ever to be seen.
            commands.entity(root).insert(SkiffAshore);
            skiff(commands, meshes, materials, root, h, true);
            let afloat = commands.spawn((SkiffAfloat, Transform::IDENTITY, Visibility::Hidden)).id();
            // (A standing box is dug in below its lowest corner, so its height
            // is not the boat's. Afloat, the hull is its own size about the waterline.)
            skiff(commands, meshes, materials, afloat, Vec3::new(h.x, tango_core::skiff::HALF.y, h.z), false);
        }
        Look::Relay => relay(commands, meshes, materials, root, h),
        Look::Pier => {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, 0x6e5a44, 0.9), Transform::IDENTITY);
        }
    }
}

pub fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

pub struct Daylight {
    pub sun_dir: Vec3,
    pub sky: [f32; 3],
    pub horizon: [f32; 3],
    pub sun_colour: [f32; 3],
    pub strength: f32,
    /// How near it is to sunrise or sunset, 0..1.
    pub dusk: f32,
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
    Daylight { sun_dir, sky, horizon, sun_colour, strength: day, dusk }
}

/// The grey a lid of cloud turns the sky at this hour.
fn lid(d: &Daylight) -> [f32; 3] {
    let day = 0.07 + 0.93 * d.strength;
    blend([0.60 * day, 0.64 * day, 0.69 * day], d.horizon, 0.12)
}

/// What distance fades to: the horizon's colour, greyer under cloud and
/// paler in fog.
pub fn haze(d: &Daylight, sky: &Sky) -> [f32; 3] {
    let clear = blend(d.horizon, d.sky, 0.2);
    let grey = lid(d);
    let pale = blend(grey, [grey[0] * 1.22, grey[1] * 1.2, grey[2] * 1.17], 1.0);
    blend(blend(clear, grey, smoothstep(0.5, 0.95, sky.cover)), pale, sky.fog)
}

pub fn light(
    play: Res<crate::Play>,
    seen: Res<crate::sky::Seen>,
    mut sun: Single<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut fog: Single<&mut DistanceFog, With<crate::MainCam>>,
    mut earths: ResMut<Assets<crate::terrain::Earth>>,
    air: Res<crate::grain::Air>,
    mut clear: ResMut<ClearColor>,
    soil: Res<crate::terrain::Soil>,
) {
    let d = daylight(play.game.minute_of_day());
    let sky = seen.0;
    let c = |v: [f32; 3]| Color::srgb(v[0], v[1], v[2]);
    // A lid of cloud takes the sun off the ground and the shadows with it;
    // what is left comes from the whole grey sky at once.
    let shade = smoothstep(0.42, 0.9, sky.cover).max(sky.fog);
    sun.0.illuminance = (1200.0 + 13500.0 * d.strength) * (1.0 - 0.92 * shade);
    sun.0.color = c(blend([0.60, 0.72, 1.0], d.sun_colour, (d.strength * 4.0).min(1.0)));
    *sun.1 = Transform::IDENTITY.looking_to(-d.sun_dir, Vec3::Y);
    ambient.brightness = (410.0 + 990.0 * d.strength) * (1.0 + 0.42 * shade * d.strength - 0.22 * sky.rain);
    ambient.color = c(blend(blend(d.sky, [1.0, 0.98, 0.94], 0.78), [0.86, 0.9, 0.96], shade * 0.7));
    // Distance fades to the horizon colour, bluer the farther you look.
    let haze = haze(&d, &sky);
    fog.color = c(haze);
    fog.directional_light_color = c(d.sun_colour).with_alpha(0.35 * d.strength * (1.0 - shade));
    let far = blend([0.35, 0.5, 0.66], [0.6, 0.62, 0.64], shade);
    fog.falloff = FogFalloff::from_visibility_colors(sky.visibility(), c(far), c(blend([0.8, 0.84, 0.9], haze, shade)));
    clear.0 = c(haze);
    // Wet ground is darker and has a shine on it.
    if let Some(earth) = earths.get_mut(&soil.0) {
        earth.extension.air = *air;
        let material = &mut earth.base;
        let k = 1.0 - 0.34 * sky.wet;
        material.base_color = Color::srgb(k, k, k * 1.03);
        material.perceptual_roughness = 0.95 - 0.33 * sky.wet;
        material.reflectance = 0.12 + 0.14 * sky.wet;
    }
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

/// The skiff as it stands on the green, and as it lies in the water.
#[derive(Component)]
pub struct SkiffAshore;
#[derive(Component)]
pub struct SkiffAfloat;

/// The boat is on the green until Tove puts it in the water, and from
/// then on it is wherever she has taken it.
fn float_skiff(play: Res<crate::Play>, mut ashore: Query<&mut Visibility, (With<SkiffAshore>, Without<SkiffAfloat>)>, mut afloat: Query<(&mut Visibility, &mut Transform), With<SkiffAfloat>>) {
    let skiff = &play.game.skiff;
    let away = skiff.afloat();
    for mut seen in &mut ashore {
        seen.set_if_neq(if away { Visibility::Hidden } else { Visibility::Visible });
    }
    for (mut seen, mut at) in &mut afloat {
        seen.set_if_neq(if away { Visibility::Visible } else { Visibility::Hidden });
        if away {
            *at = Transform::from_translation(skiff.pos).with_rotation(skiff.rot());
        }
    }
}

fn skiff(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, h: Vec3, trestles: bool) {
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
    // Bottom boards, clear of the bilge: something dry to put feet on.
    part(commands, meshes, root, block(0.84, 0.03, h.z * 1.15), wood.clone(), Transform::from_xyz(0.0, top - 0.345, h.z * 0.275));
    part(commands, meshes, root, block(0.46, 0.03, h.z * 0.4), wood.clone(), Transform::from_xyz(0.0, top - 0.345, -h.z * 0.5));
    if !trestles {
        return;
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
