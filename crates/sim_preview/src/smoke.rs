//! Chimney smoke: a building's stove is going when someone is inside and the
//! island is cold, or when someone is cooking or working there. The plume
//! leans away from the wind the kernel published for the sea. Nothing is kept
//! between frames: the puffs are a pure function of kernel state and the clock.
use crate::{
    bridge::*,
    exterior::Role,
    scene::{Part, center},
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::Act;
use std::collections::HashMap;

// Smoke is a quiet sign that a stove is in use, not a row of opaque beads
// competing with the house silhouette. Keep the plume sparse and light.
const PUFFS: usize = 8;
const PUFF_ALPHA: [f32; 4] = [0.26, 0.19, 0.12, 0.06];
const HEATING_BELOW: i32 = 16;
const HOME_CHIMNEY: &str = "models/tango/home/home_chimney.glb#Scene0";
const HOME_CHIMNEY_HEIGHT: f32 = 1.4;

fn authored_chimney(role: Role) -> Option<(&'static str, f32)> {
    (role == Role::Home).then_some((HOME_CHIMNEY, HOME_CHIMNEY_HEIGHT))
}

#[derive(Component)]
pub struct Puff {
    chimney: usize,
    k: usize,
    bucket: usize,
}
pub struct Chimney {
    top: Vec3,
    cabinet: bool,
    roof_room: usize,
    rooms: Vec<usize>,
}
#[derive(Component)]
pub struct SmokehouseStock {
    room: usize,
    loaded: bool,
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
    assets: Option<Res<AssetServer>>,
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
                base_color: Color::srgba(0.86, 0.87, 0.9, PUFF_ALPHA[b]),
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
        let role = crate::exterior::Role::of(d, j);
        let ridge = crate::interior::wall_height(d, j) + role.rise(r);
        let base =
            center(r) + crate::scene::facing(d, j) * Vec3::new(-r.width as f32 * 0.28, ridge, 0.);
        // A loft can own the roof without carrying the home's bed definition.
        let building_role = if rooms.iter().any(|&room| Role::of(d, room) == Role::Home) {
            Role::Home
        } else {
            role
        };
        let roof_part = || Part {
            room: j,
            roof: true,
            wall: false,
        };
        let cabinet = r.key == crate::furniture::SMOKEHOUSE;
        let top = if cabinet {
            use crate::furniture::*;
            let size = Vec2::new(r.width as f32, r.depth as f32);
            let facing = crate::scene::facing(d, j);
            let floor = center(r) + crate::interior::FLOOR * Vec3::Y;
            if let Some(server) = &assets {
                for (loaded, point) in [
                    (true, smoker_anchor(size, Vec3::new(0.06, 0.94, -0.293))),
                    (
                        false,
                        Vec3::new(
                            SMOKE_DISPATCH.x,
                            crate::furniture::STORE_BOARDS[1],
                            SMOKE_DISPATCH.y - 1.6,
                        ),
                    ),
                ] {
                    commands.spawn((
                        SmokehouseStock { room: j, loaded },
                        SceneRoot(server.load(crate::household_goods::SMOKED_FISH_MODEL)),
                        Transform::from_translation(floor + facing * point)
                            .with_rotation(facing)
                            .with_scale(Vec3::ZERO),
                        Part {
                            room: j,
                            roof: false,
                            wall: false,
                        },
                    ));
                }
            }
            floor + facing * smoker_anchor(size, Vec3::new(0.06, 2.42, -0.513))
        } else if let Some(server) = &assets
            && let Some((path, height)) = authored_chimney(building_role)
        {
            commands.spawn((
                SceneRoot(server.load(path)),
                Transform::from_translation(base).with_rotation(crate::scene::facing(d, j)),
                Visibility::Inherited,
                roof_part(),
            ));
            base + Vec3::Y * height
        } else {
            let (width, height) = if role == Role::Workshop {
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
                    roof_part(),
                ));
            }
            top
        };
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
            cabinet,
            roof_room: j,
            rooms: rooms.clone(),
        });
    }
    commands.insert_resource(Chimneys { list, shades });
}

/// The way the wind carries smoke, in the preview's ground plane. The sea's
/// whitecap streaks (`water::update`) follow the same direction.
pub(crate) fn drift(feed: &Feed) -> Vec2 {
    sector_drift(sector(feed))
}

/// The compass sector the wind blows from, as an index into
/// N, NE, E, SE, S, SW, W, NW; a west wind when no sea reports one.
pub(crate) fn sector(feed: &Feed) -> usize {
    const FROM: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    feed.view
        .seas
        .iter()
        .flatten()
        .next()
        .and_then(|s| FROM.iter().position(|&f| f == s.from))
        .unwrap_or(6)
}

/// Where a wind from sector `k` carries things, in the ground plane (x east,
/// z south).
pub(crate) fn sector_drift(k: usize) -> Vec2 {
    let (east, south) = [
        (0., -1.),
        (1., -1.),
        (1., 0.),
        (1., 1.),
        (0., 1.),
        (-1., 1.),
        (-1., 0.),
        (-1., -1.),
    ][k % 8];
    -Vec2::new(east, south).normalize_or_zero()
}

pub fn rise(
    feed: Res<Feed>,
    time: Res<Time>,
    view: Res<crate::View>,
    chimneys: Res<Chimneys>,
    mut puffs: Query<
        (
            &mut Puff,
            &mut Transform,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        Without<SmokehouseStock>,
    >,
    mut stock: Query<(&SmokehouseStock, &mut Transform), Without<Puff>>,
) {
    use crate::furniture::{SMOKE_LOADED, SMOKE_SHELVED, SMOKE_UNLOAD};
    let f = &feed.view;
    let framed = crate::room_cutaway::framed_room(&feed.data, &view, &f.poses);
    let progress = |room| {
        f.poses
            .iter()
            .find_map(|a| (a.room == room).then_some(a.smokehouse_progress).flatten())
    };
    for (batch, mut tr) in &mut stock {
        let shown = progress(batch.room).is_some_and(|p| {
            if batch.loaded {
                (SMOKE_LOADED..SMOKE_UNLOAD).contains(&p)
            } else {
                p >= SMOKE_SHELVED
            }
        });
        tr.scale = if shown { Vec3::ONE } else { Vec3::ZERO };
    }
    let mut lit = vec![false; chimneys.list.len()];
    for (c, chimney) in chimneys.list.iter().enumerate() {
        if chimney.cabinet {
            lit[c] = progress(chimney.roof_room)
                .is_some_and(|p| (SMOKE_LOADED..SMOKE_UNLOAD).contains(&p));
            continue;
        }
        let roof = &feed.data.rooms[chimney.roof_room];
        if crate::roof_cutaway::roof_hidden(
            roof.z > 0.,
            view.floor == 0,
            true,
            view.roofs,
            crate::roof_cutaway::same_building(&feed.data, framed, chimney.roof_room),
        ) {
            continue;
        }
        // The wash-house flue steams while the copper is hot, whoever is in.
        if let Some(wash) = f.wash_house.filter(|w| chimney.rooms.contains(&w.room)) {
            lit[c] = wash.hot || wash.stoking.is_some();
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
        if !lit[puff.chimney] || (!chimney.cabinet && view.span < 60.) {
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
        tr.scale = Vec3::splat(0.55 + age * 2.95);
        if chimney.cabinet {
            tr.translation = chimney.top + (tr.translation - chimney.top) * 0.22;
            tr.scale *= 0.28;
        }
        let bucket = ((age * 4.) as usize).min(3);
        if bucket != puff.bucket {
            puff.bucket = bucket;
            shade.0 = chimneys.shades[bucket].clone();
        }
    }
}

#[test]
fn authored_home_chimney_vents_at_the_model_cap() {
    let (path, vent_height) = authored_chimney(Role::Home).unwrap();
    let relative = path.strip_prefix("models/tango/").unwrap();
    let mesh = crate::tango_models::read(relative.strip_suffix("#Scene0").unwrap());
    assert_eq!(mesh.min[1], 0.);
    assert!((mesh.max[1] - vent_height).abs() < 0.01);
    assert!(authored_chimney(Role::Workshop).is_none());
    assert!(authored_chimney(Role::Shop).is_none());
}
