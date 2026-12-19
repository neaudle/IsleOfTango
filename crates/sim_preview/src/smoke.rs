//! Chimney smoke: a building's stove is going when someone is inside and the
//! island is cold, or when someone is cooking or working there. The plume
//! leans away from the wind the kernel published for the sea. Nothing is kept
//! between frames: the puffs are a pure function of kernel state and the clock.
use crate::{bridge::*, scene::center};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::Act;
use std::collections::HashMap;

const PUFFS: usize = 12;
const HEATING_BELOW: i32 = 16;

#[derive(Component)]
pub struct Puff {
    chimney: usize,
    k: usize,
    bucket: usize,
}
pub struct Chimney {
    top: Vec3,
    roof_room: usize,
    rooms: Vec<usize>,
}
#[derive(Resource, Default)]
pub struct Chimneys {
    list: Vec<Chimney>,
    shades: Vec<Handle<StandardMaterial>>,
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let mut by_building: HashMap<&str, Vec<usize>> = HashMap::new();
    for (j, r) in d.rooms.iter().enumerate() {
        if r.building != "outside" && !r.outdoor {
            by_building.entry(r.building.as_str()).or_default().push(j);
        }
    }
    let mut keys: Vec<_> = by_building.keys().copied().collect();
    keys.sort_unstable();
    let shades: Vec<_> = (0..4)
        .map(|b| {
            materials.add(StandardMaterial {
                base_color: Color::srgba(0.86, 0.87, 0.9, 0.42 - b as f32 * 0.09),
                // Lit, so the plume darkens with the evening instead of glowing.
                perceptual_roughness: 1.,
                alpha_mode: AlphaMode::Blend,
                ..default()
            })
        })
        .collect();
    let iron = materials.add(StandardMaterial {
        base_color: crate::scene::color(0x343a3d),
        perceptual_roughness: 0.9,
        ..default()
    });
    let cube = meshes.add(Cuboid::default());
    let puff = meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap());
    let mut list = vec![];
    for key in keys {
        let rooms = &by_building[key];
        // Ignore nested work stations, and fit the flue to the top storey.
        let j = *rooms
            .iter()
            .max_by(|&&a, &&b| {
                d.rooms[a]
                    .z
                    .total_cmp(&d.rooms[b].z)
                    .then_with(|| d.rooms[a].width.total_cmp(&d.rooms[b].width))
            })
            .unwrap();
        let r = &d.rooms[j];
        let role = crate::exterior::Role::of(r);
        let ridge = crate::interior::wall_height(d, j) + role.rise(r.depth as f32);
        let base =
            center(r) + crate::scene::facing(d, j) * Vec3::new(-r.width as f32 * 0.28, ridge, 0.);
        let (width, height) = if role == crate::exterior::Role::Workshop {
            (0.95, 3.6)
        } else {
            (0.56, 1.5)
        };
        let top = base + Vec3::Y * height;
        for (at, size) in [
            (
                base + Vec3::Y * (height / 2.),
                Vec3::new(width, height, width),
            ),
            (top, Vec3::new(width + 0.32, 0.22, width + 0.32)),
        ] {
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(iron.clone()),
                Transform::from_translation(at).with_scale(size),
                crate::scene::Part {
                    room: j,
                    roof: true,
                    wall: false,
                },
            ));
        }
        for k in 0..PUFFS {
            commands.spawn((
                Puff {
                    chimney: list.len(),
                    k,
                    bucket: 0,
                },
                Mesh3d(puff.clone()),
                MeshMaterial3d(shades[0].clone()),
                Transform::from_translation(top).with_scale(Vec3::ZERO),
                NotShadowCaster,
            ));
        }
        list.push(Chimney {
            top,
            roof_room: j,
            rooms: rooms.clone(),
        });
    }
    commands.insert_resource(Chimneys { list, shades });
}

/// The way the wind carries smoke, in the preview's ground plane. The sea's
/// whitecap streaks (`water::update`) follow the same direction.
pub(crate) fn drift(feed: &Feed) -> Vec2 {
    let from = feed.view.seas.iter().flatten().next().map(|s| s.from);
    let (east, south) = match from {
        Some("N") => (0., -1.),
        Some("NE") => (1., -1.),
        Some("E") => (1., 0.),
        Some("SE") => (1., 1.),
        Some("S") => (0., 1.),
        Some("SW") => (-1., 1.),
        Some("W") => (-1., 0.),
        Some("NW") => (-1., -1.),
        _ => (-1., 0.),
    };
    -Vec2::new(east, south).normalize_or_zero()
}

pub fn rise(
    feed: Res<Feed>,
    time: Res<Time>,
    view: Res<crate::View>,
    chimneys: Res<Chimneys>,
    mut puffs: Query<(
        &mut Puff,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let f = &feed.view;
    let mut lit = vec![false; chimneys.list.len()];
    for (c, chimney) in chimneys.list.iter().enumerate() {
        let roof = &feed.data.rooms[chimney.roof_room];
        if !view.roofs
            || (roof.z > 0. && view.floor == 0)
            || (view.inspect
                && feed.data.rooms[view.room.unwrap_or(f.poses[view.selected].room)].building
                    == roof.building)
        {
            continue;
        }
        lit[c] = f.poses.iter().any(|a| {
            chimney.rooms.contains(&a.room)
                && a.act != Act::Travel
                && (f.weather.celsius < HEATING_BELOW
                    || matches!(a.act, Act::Eat | Act::Work | Act::Assist))
        });
    }
    let wind = drift(&feed);
    let strength = 2. + f.weather.wind_kmh as f32 * 0.35;
    let secs = time.elapsed_secs();
    for (mut puff, mut tr, mut shade) in &mut puffs {
        let Some(chimney) = chimneys.list.get(puff.chimney) else {
            continue;
        };
        // Close in, the plume is a wall of blobs in front of the room being studied.
        if !lit[puff.chimney] || view.span < 60. {
            tr.scale = Vec3::ZERO;
            continue;
        }
        let age =
            (secs * 0.15 + puff.k as f32 / PUFFS as f32 + puff.chimney as f32 * 0.137).fract();
        let wob = (secs * 0.8 + puff.k as f32 * 2.1).sin() * 0.25;
        tr.translation = chimney.top
            + Vec3::new(
                wind.x * strength * age * age * 3. + wob,
                age * 9.,
                wind.y * strength * age * age * 3. + wob,
            );
        tr.scale = Vec3::splat(0.8 + age * 4.6);
        let bucket = ((age * 4.) as usize).min(3);
        if bucket != puff.bucket {
            puff.bucket = bucket;
            shade.0 = chimneys.shades[bucket].clone();
        }
    }
}
