// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sky, sun, sea and everything that stands on the island. Buildings are
//! drawn straight from the world's obstacle list, so a wall the rover can
//! bump into is exactly the wall on screen.

use bevy::light::{CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use tango_core::game::sun_height;
use tango_core::cargo::{Item, ItemKind};
use tango_core::world::{Look, Obstacle, WORLD_D, WORLD_W};

#[derive(Component)]
pub struct Sun;
#[derive(Component)]
pub struct SkyDome;

#[derive(Resource)]
pub struct Clouds(Handle<StandardMaterial>);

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
    commands.insert_resource(Clouds(cloud.clone()));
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
    drift(&mut commands, &mut meshes, &mut materials, &world.0);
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

/// One loose thing, drawn to its real size.
#[derive(Component)]
pub struct ItemView(usize);
/// The cloth tied over a dinner tin while dinner is in it.
#[derive(Component)]
pub struct TinCloth(usize);

/// A tin shows whether it is on its way up or on its way back.
pub fn tins(play: Res<crate::Play>, mut cloths: Query<(&TinCloth, &mut Visibility)>) {
    for (cloth, mut visibility) in &mut cloths {
        let full = play.game.tins.iter().any(|t| t.item == cloth.0 && t.full);
        visibility.set_if_neq(if full { Visibility::Inherited } else { Visibility::Hidden });
    }
}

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
        ItemKind::Float => {
            // Sea-green glass, hand blown and a little cloudy, in a sling of
            // tarred rope with the broken end of its lanyard still on.
            let glass = materials.add(StandardMaterial {
                base_color: Color::srgba(0.20, 0.62, 0.50, 0.82),
                perceptual_roughness: 0.12,
                reflectance: 0.7,
                emissive: LinearRgba::rgb(0.01, 0.07, 0.05),
                alpha_mode: AlphaMode::Blend,
                ..default()
            });
            part(commands, meshes, root, Mesh::from(Sphere::new(h.x - 0.004)), glass, Transform::IDENTITY);
            let rope = paint(materials, 0x4a3b2a, 0.95);
            for turn in 0..3 {
                let hoop = Transform::from_rotation(Quat::from_rotation_y(turn as f32 * 1.047) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
                part(commands, meshes, root, Mesh::from(Torus::new(h.x - 0.008, h.x + 0.001)), rope.clone(), hoop);
            }
            part(commands, meshes, root, Mesh::from(Torus::new(0.016, 0.026)), rope.clone(), Transform::from_xyz(0.0, h.y - 0.004, 0.0));
            part(commands, meshes, root, block(0.012, 0.012, 0.11), rope, Transform::from_xyz(0.02, h.y - 0.012, 0.06).with_rotation(Quat::from_rotation_x(0.5)));
        }
        ItemKind::Lamp => {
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
        ItemKind::Tin => {
            // A round enamel dinner tin, cream with a blue rim, chipped,
            // with a wire handle. Full, it has a red cloth knotted over it.
            let enamel = paint(materials, 0xe8e2cf, 0.45);
            let blue = paint(materials, 0x2f5d8a, 0.45);
            let wire = paint(materials, 0x4a4d50, 0.5);
            part(commands, meshes, root, Mesh::from(Cylinder::new(h.x, h.y * 2.0 - 0.03)), enamel.clone(), Transform::from_xyz(0.0, -0.015, 0.0));
            part(commands, meshes, root, Mesh::from(Cylinder::new(h.x + 0.004, 0.012)), blue.clone(), Transform::from_xyz(0.0, h.y - 0.036, 0.0));
            part(commands, meshes, root, Mesh::from(Cylinder::new(h.x - 0.004, 0.022)), enamel, Transform::from_xyz(0.0, h.y - 0.02, 0.0));
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.014, 0.012)), blue, Transform::from_xyz(0.0, h.y - 0.006, 0.0));
            part(commands, meshes, root, block(0.02, 0.016, 0.03), paint(materials, 0x23262a, 0.6), Transform::from_xyz(h.x - 0.004, 0.0, 0.03));
            for sx in [-1.0, 1.0] {
                part(commands, meshes, root, block(0.005, 0.05, 0.005), wire.clone(), Transform::from_xyz(sx * (h.x + 0.004), h.y - 0.05, 0.0));
            }
            let cloth = commands.spawn((TinCloth(index), Transform::IDENTITY, Visibility::Inherited)).id();
            commands.entity(root).add_child(cloth);
            let red = paint(materials, 0xb5382e, 0.95);
            part(commands, meshes, cloth, Mesh::from(Sphere::new(h.x + 0.012)), red.clone(), Transform::from_xyz(0.0, h.y - 0.04, 0.0).with_scale(Vec3::new(1.0, 0.42, 1.0)));
            part(commands, meshes, cloth, Mesh::from(Sphere::new(0.024)), red.clone(), Transform::from_xyz(0.0, h.y + 0.012, 0.0));
            for (sx, tilt) in [(-1.0, 0.5), (1.0, -0.5)] {
                part(commands, meshes, cloth, block(0.05, 0.006, 0.026), red.clone(), Transform::from_xyz(sx * 0.03, h.y + 0.022, 0.0).with_rotation(Quat::from_rotation_z(tilt)));
            }
            part(commands, meshes, cloth, block(h.x * 2.0 + 0.03, 0.004, 0.02), paint(materials, 0xf0e8d8, 0.95), Transform::from_xyz(0.0, h.y - 0.028, 0.03));
        }
        ItemKind::Greens => {
            // A slatted crate, damp moss showing between the slats and
            // leaves standing out of the top. DEPOT in chalk, more or less.
            let slat = paint(materials, 0xb39a6c, 0.9);
            part(commands, meshes, root, block(h.x * 2.0, 0.012, h.z * 2.0), slat.clone(), Transform::from_xyz(0.0, -h.y + 0.006, 0.0));
            part(commands, meshes, root, block(h.x * 2.0 - 0.02, h.y * 1.5, h.z * 2.0 - 0.02), paint(materials, 0x4f6a3a, 0.95), Transform::from_xyz(0.0, -h.y * 0.2, 0.0));
            for sy in [-0.55, 0.05, 0.65] {
                for sx in [-1.0, 1.0] {
                    part(commands, meshes, root, block(0.01, 0.03, h.z * 2.0), slat.clone(), Transform::from_xyz(sx * (h.x - 0.005), sy * h.y, 0.0));
                }
                for sz in [-1.0, 1.0] {
                    part(commands, meshes, root, block(h.x * 2.0, 0.03, 0.01), slat.clone(), Transform::from_xyz(0.0, sy * h.y, sz * (h.z - 0.005)));
                }
            }
            part(commands, meshes, root, block(0.09, 0.004, 0.012), paint(materials, 0xf3efe4, 0.9), Transform::from_xyz(0.0, 0.05 * h.y + 0.017, h.z + 0.001));
            let leaf = [paint(materials, 0x7fb04a, 0.8), paint(materials, 0xa6c95a, 0.8), paint(materials, 0x5f9a4e, 0.8)];
            for k in 0..9 {
                let (i, j) = ((k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0);
                part(
                    commands,
                    meshes,
                    root,
                    Mesh::from(Sphere::new(0.034)),
                    leaf[k % 3].clone(),
                    Transform::from_xyz(i * h.x * 0.6, h.y * 0.62 + 0.008 * ((k * 7) % 3) as f32, j * h.z * 0.62).with_scale(Vec3::new(1.0, 0.75, 1.15)),
                );
            }
        }
        ItemKind::Paddle => {
            // Grey weathered wood, the blade worn pale, and a streak of the
            // red the skiff used to be.
            let wood = paint(materials, 0x9a8a72, 0.95);
            part(commands, meshes, root, block(0.03, 0.028, h.z * 1.25), wood.clone(), Transform::from_xyz(0.0, 0.0, -h.z * 0.375));
            part(commands, meshes, root, block(h.x * 2.0, 0.016, h.z * 0.75), paint(materials, 0xbfb39c, 0.95), Transform::from_xyz(0.0, -0.004, h.z * 0.625));
            part(commands, meshes, root, block(0.09, 0.03, 0.035), wood, Transform::from_xyz(0.0, 0.0, -h.z + 0.018));
            part(commands, meshes, root, block(0.032, 0.03, 0.09), paint(materials, 0x8f3a30, 0.8), Transform::from_xyz(0.0, 0.0, -h.z * 0.45));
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
        Look::Rock | Look::Willow | Look::Signpost | Look::Post | Look::Hut | Look::Bench | Look::Timetable => {}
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
        Look::House | Look::Shed | Look::Depot => {
            let wall = match ob.look {
                // The Ramsfold wool shed is tarred boards under a red roof.
                Look::Depot if ob.tint == 1 => paint(materials, 0x4b4038, 0.9),
                Look::Depot => paint(materials, 0x8d9496, 0.6),
                _ => paint(materials, WALLS[tint], 0.9),
            };
            let roof = paint(materials, if ob.look == Look::Depot && ob.tint == 0 { 0x4a5a63 } else { ROOFS[if ob.look == Look::Depot { 0 } else { tint }] }, 0.7);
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
            if ob.tint == 1 {
                // Grow rooms: the door stands open on pink lamplight, day and night.
                let lamps = materials.add(StandardMaterial { base_color: srgb(0xff8ad8), emissive: LinearRgba::rgb(7.0, 1.6, 5.0), ..default() });
                part(commands, meshes, root, block(1.0, 1.7, 0.06), lamps.clone(), Transform::from_xyz(0.0, h.y - 1.3, h.z + 0.01));
                part(commands, meshes, root, block(h.x * 1.3, 0.2, 0.12), lamps, Transform::from_xyz(0.0, h.y - 0.6, h.z));
                commands.spawn((PointLight { color: srgb(0xff7ad0), intensity: 220_000.0, range: 14.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, h.y - 1.0, h.z + 1.2), ChildOf(root)));
            }
        }
        Look::Skiff => skiff(commands, meshes, materials, root, h),
        Look::Relay => relay(commands, meshes, materials, root, h),
        Look::Pier => {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, 0x6e5a44, 0.9), Transform::IDENTITY);
        }
    }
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
    clouds: Res<Clouds>,
) {
    let d = daylight(play.game.minute_of_day());
    let c = |v: [f32; 3]| Color::srgb(v[0], v[1], v[2]);
    sun.0.illuminance = 1200.0 + 13500.0 * d.strength;
    sun.0.color = c(blend([0.60, 0.72, 1.0], d.sun_colour, (d.strength * 4.0).min(1.0)));
    *sun.1 = Transform::IDENTITY.looking_to(-d.sun_dir, Vec3::Y);
    ambient.brightness = 410.0 + 990.0 * d.strength;
    ambient.color = c(blend(d.sky, [1.0, 0.98, 0.94], 0.78));
    // Distance fades to the horizon colour, bluer the farther you look.
    let haze = blend(d.horizon, d.sky, 0.2);
    fog.0.color = c(haze);
    fog.0.directional_light_color = c(d.sun_colour).with_alpha(0.35 * d.strength);
    clear.0 = c(haze);
    if let Some(material) = materials.get_mut(&dome.0.0) {
        material.base_color = c(d.sky);
    }
    if let Some(material) = materials.get_mut(&clouds.0) {
        let colour = blend(d.horizon, [1.0, 0.97, 0.98], d.strength);
        material.base_color = c(colour);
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

/// The found signal lamp's chimney and the light it throws once it is home.
#[derive(Component)]
pub struct LampGlass;
#[derive(Component)]
pub struct LampGlow;

/// Maro lights the lamp on his crate when the day goes, and it burns till morning.
pub fn lamp(
    play: Res<crate::Play>,
    glass: Query<&MeshMaterial3d<StandardMaterial>, With<LampGlass>>,
    mut glow: Query<&mut PointLight, With<LampGlow>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<Option<bool>>,
) {
    use tango_core::people::Stage;
    let home = play.game.errands.get(tango_core::island::LAMP_ERRAND).is_some_and(|e| e.stage == Stage::Done);
    let lit = home && sun_height(play.game.minute_of_day()) < tango_core::game::DUSK;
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
