use crate::{Feed, scene::color, terrain};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::thermal::SPRINGS_ROOM;

const RADIUS: f32 = 6.;
const POOL_OFFSET: f32 = 10.;

fn bank(feed: &Feed, room: usize) -> Vec3 {
    let r = &feed.data.rooms[room];
    Vec3::new(
        r.x as f32,
        terrain::surface(&feed.ground, r.x, r.y) as f32,
        r.y as f32,
    )
}

fn pool(feed: &Feed, room: usize) -> Vec3 {
    let at = bank(feed, room) + Vec3::X * POOL_OFFSET;
    at.with_y(terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32 + 0.7)
}

#[derive(Component)]
pub struct Steam(Vec3, f32);

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let Some(room) = feed.data.rooms.iter().position(|r| r.key == SPRINGS_ROOM) else {
        return;
    };
    let centre = pool(&feed, room);
    let approach = bank(&feed, room);
    let stone = materials.add(color(0x55554e));
    let gravel = materials.add(color(0x9a8972));
    let water = materials.add(StandardMaterial {
        base_color: color(0x478980),
        perceptual_roughness: 0.24,
        ..default()
    });
    // Carry the spill on the side opposite the footpath.
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.4, 0.12, 0.8))),
        MeshMaterial3d(water.clone()),
        Transform::from_translation(centre + Vec3::new(6.25, -0.14, 0.))
            .with_rotation(Quat::from_rotation_z(-0.28)),
    ));
    let rock = meshes.add(Sphere::new(1.).mesh().ico(1).unwrap());
    for (at, radius, count) in [
        (centre, RADIUS, 24),
        (centre + Vec3::new(8., -0.35, 0.), 2.7, 12),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(Cylinder::new(radius, 0.15))),
            MeshMaterial3d(water.clone()),
            Transform::from_translation(at),
        ));
        for i in 0..count {
            let angle = i as f32 * std::f32::consts::TAU / count as f32;
            let p = at + Vec3::new(angle.cos(), 0., angle.sin()) * radius;
            let ground = terrain::surface(&feed.ground, p.x.into(), p.z.into()) as f32;
            let bottom = ground.min(p.y) - 0.3;
            if count == 24 && i == 12 {
                continue;
            }
            let spill = (count == 24 && i == 0) || (count == 12 && (i == 0 || i == 6));
            let top = p.y
                + if spill {
                    0.
                } else {
                    0.35 + 0.12 * (i % 3) as f32
                };
            commands.spawn((
                Mesh3d(rock.clone()),
                MeshMaterial3d(stone.clone()),
                Transform::from_xyz(p.x, (top + bottom) * 0.5, p.z)
                    .with_rotation(Quat::from_rotation_y(-angle))
                    .with_scale(Vec3::new(1.05, (top - bottom) * 0.65, 1.)),
            ));
        }
    }
    for i in 0..5 {
        let at = approach + Vec3::X * i as f32;
        let y = terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32;
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(1.15, 0.22, 1.8))),
            MeshMaterial3d(gravel.clone()),
            Transform::from_translation(at.with_y(y + 0.04)),
        ));
    }
    let seat = approach + Vec3::Z * 2.;
    commands.spawn((
        SceneRoot(server.load("models/tango/stool.glb#Scene0")),
        Transform::from_translation(seat.with_y(terrain::surface(
            &feed.ground,
            seat.x.into(),
            seat.z.into(),
        ) as f32)),
    ));
    let mist = materials.add(StandardMaterial {
        base_color: Color::srgba(0.87, 0.94, 0.91, 0.13),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    for i in 0..8 {
        let angle = i as f32 * std::f32::consts::TAU / 8.;
        let at = centre + Vec3::new(angle.cos(), 0., angle.sin()) * 4.;
        commands.spawn((
            Steam(at, i as f32 / 8.),
            Mesh3d(rock.clone()),
            MeshMaterial3d(mist.clone()),
            Transform::from_translation(at),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

pub fn steam(
    feed: Res<Feed>,
    time: Res<Time>,
    mut wisps: Query<(&Steam, &mut Transform, &mut Visibility)>,
) {
    for (Steam(at, offset), mut transform, mut visibility) in &mut wisps {
        *visibility = if feed.view.weather.celsius <= 8 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let rise = (time.elapsed_secs() * 0.19 + offset).fract();
        transform.translation = *at + Vec3::new(rise * 2., 0.5 + rise * 3., 0.);
        transform.scale = Vec3::new(1.5 + rise, 0.45 + rise * 0.5, 0.85 + rise);
    }
}

pub fn pose(feed: &Feed, i: usize, progress: f32) -> (Vec3, Option<f64>, bool) {
    let room = feed.view.poses[i].room;
    let at = pool(feed, room);
    let slot = feed
        .view
        .poses
        .iter()
        .take(i)
        .filter(|p| p.room == room && p.springs_soak)
        .count();
    let spot = at + Vec3::new(-3., -0.85, (slot as f32 - 1.5) * 0.85);
    let fraction = (progress.min(1. - progress) / 0.16).clamp(0., 1.);
    let entry = bank(feed, room) + Vec3::X * 4.;
    let point = if fraction < 0.5 {
        bank(feed, room).lerp(entry, fraction * 2.)
    } else {
        entry.lerp(spot, fraction * 2. - 1.)
    };
    (
        point,
        Some(if progress < 0.84 {
            0.
        } else {
            std::f64::consts::PI
        }),
        fraction < 1.,
    )
}
