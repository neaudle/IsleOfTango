//! Open and shut from the street. A shop or workshop is open while one of its
//! residents is at work inside the building (the kernel's `Work` or `Assist`
//! pose). Open, its window shutters fold away, an "open" flag flies from a pole
//! by the porch and its stall or sawhorses stand out front. Shut, the shutters
//! cover every window, the flag comes down and the street front is bare.
//! Bay specialty shops and the Reach café use the kernel’s service state.
use crate::{bridge::*, exterior::Role, interior::Wall, scene::Part};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::{Act, Availability, Content, ServiceReason};
use std::collections::HashSet;

#[derive(Component, Clone, Copy)]
pub enum Sign {
    /// Covers a window while nobody works in the room's building.
    Shutter(usize),
    /// Stands out front while somebody does.
    Open(usize),
    BakeryStock {
        room: usize,
        counter: usize,
    },
    MarketStock {
        room: usize,
        shelf: usize,
        item: usize,
    },
    SaltDisplay(usize),
    ForgeSteel {
        room: usize,
        resource: usize,
    },
}

/// The cloth on the pole sways in the wind while the room is open.
#[derive(Component)]
pub struct Flag {
    room: usize,
    pivot: Vec3,
    base: Quat,
    phase: f32,
}

const POLE: f32 = 7.;
const FLAG: Vec2 = Vec2::new(2.6, 1.6);

fn trade(role: Role) -> bool {
    matches!(role, Role::Shop | Role::Workshop)
}

/// For every room: is it a shop or workshop with someone at work in its
/// building right now?
fn open(d: &Content, frame: &Frame) -> Vec<bool> {
    let busy: HashSet<&str> = frame
        .poses
        .iter()
        .filter(|a| matches!(a.act, Act::Work | Act::Assist))
        .filter_map(|a| d.rooms.get(a.room))
        .filter(|r| r.building != "outside" && !r.outdoor)
        .map(|r| r.building.as_str())
        .collect();
    let mut open: Vec<_> = d
        .rooms
        .iter()
        .enumerate()
        .map(|(j, r)| trade(Role::of(d, j)) && busy.contains(r.building.as_str()))
        .collect();
    for &(room, serving) in &frame.specialty_shops {
        open[room] = serving;
    }
    for &(room, status) in &frame.service_availability {
        if d.rooms[room].key == sim_core::table_game::VENUE {
            open[room] = matches!(
                status,
                Availability::Available | Availability::Unavailable(ServiceReason::NoSeats)
            );
        }
    }
    open
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    walls: Query<(Entity, &Wall, &Part, &Transform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let cube = meshes.add(Cuboid::default());
    let mut paint = |c: u32| {
        materials.add(StandardMaterial {
            base_color: crate::scene::color(c),
            perceptual_roughness: 0.85,
            ..default()
        })
    };
    let shop_shutter = paint(0x24514f);
    let work_shutter = paint(0x3a2c22);
    let batten = paint(0x1d2224);
    let pole = paint(0x3b3f42);
    let shop_flag = paint(0xe8b33a);
    let work_flag = paint(0xd8642c);
    let wood = paint(0x8a6a48);
    let fresh = paint(0xc9a067);
    let crate_wood = paint(0x9c7a52);
    let produce = [paint(0xd99a2b), paint(0x6d9a3c), paint(0xb4432f)];
    let board = paint(0x2b2f35);
    let chalk = paint(0xece4d2);
    for (entity, wall, part, wall_pose) in &walls {
        let room = &d.rooms[part.room];
        let role = wall.role();
        if !trade(role) {
            continue;
        }
        let j = part.room;
        // Shutters, one pair of leaves per pane; they go with the wall in cutaways.
        let leaf = if role == Role::Shop {
            &shop_shutter
        } else {
            &work_shutter
        };
        for (x, width) in wall.windows() {
            for side in [-1., 1.] {
                commands.spawn((
                    Sign::Shutter(j),
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(leaf.clone()),
                    Transform::from_xyz(x + side * (width + 0.12) / 4., 2.06, 0.36)
                        .with_scale(Vec3::new((width + 0.12) / 2. - 0.03, 1.9, 0.06)),
                    Visibility::Hidden,
                    ChildOf(entity),
                ));
            }
            // A dark rail across both leaves, read as the bar that locks them.
            commands.spawn((
                Sign::Shutter(j),
                Mesh3d(cube.clone()),
                MeshMaterial3d(batten.clone()),
                Transform::from_xyz(x, 2.06, 0.41).with_scale(Vec3::new(width + 0.3, 0.16, 0.05)),
                Visibility::Hidden,
                ChildOf(entity),
            ));
        }
        // The street front: only the public ground-floor entrance carries it.
        let Some(door) = wall.canopy_x() else {
            continue;
        };
        let public = !room.private && !d.people.iter().any(|p| p.home == j);
        let entrance = room.z == 0.
            && d.rooms
                .get(room.parent)
                .is_none_or(|parent| parent.building != room.building);
        if !public || !entrance {
            continue;
        }
        let (porch_width, porch_depth) = role.porch(room);
        let half = wall.length() / 2. - 0.6;
        let at = |x: f32, z: f32| wall_pose.mul_transform(Transform::from_xyz(x, 0., z));
        // The flag pole stands just past the porch, away from the signboard.
        let pole_x = [-1., 1.]
            .map(|s| door + s * (porch_width / 2. + 0.6))
            .into_iter()
            .find(|x| x.abs() < half)
            .unwrap_or(door - porch_width / 2. + 0.6);
        let foot = at(pole_x, porch_depth * 0.5);
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(pole.clone()),
            foot.mul_transform(
                Transform::from_xyz(0., POLE / 2., 0.).with_scale(Vec3::new(0.14, POLE, 0.14)),
            ),
        ));
        let cloth = if role == Role::Shop {
            &shop_flag
        } else {
            &work_flag
        };
        commands.spawn((
            Flag {
                room: j,
                pivot: foot.transform_point(Vec3::Y * (POLE - FLAG.y / 2. - 0.1)),
                base: foot.rotation,
                phase: j as f32 * 1.37,
            },
            Mesh3d(cube.clone()),
            MeshMaterial3d(cloth.clone()),
            Transform::from_scale(Vec3::new(FLAG.x, FLAG.y, 0.05)),
            Visibility::Hidden,
            NotShadowCaster,
        ));
        let specialty = d.specialty_proprietor(j).is_some();
        // What is set out in front while work goes on: a goods stall either
        // side of a shop door, sawhorses and fresh timber by a workshop.
        let sides: &[f32] = if room.key == "bay-forge" {
            &[1.]
        } else if specialty {
            &[-1.]
        } else if role == Role::Shop {
            &[-1., 1.]
        } else {
            &[1.]
        };
        for &s in sides {
            let x = door + s * 3.8;
            if x.abs() > half - 1.2 || (x - pole_x).abs() < 1.6 {
                continue;
            }
            let base = at(x, porch_depth + 1.1);
            let parts: Vec<(&Handle<StandardMaterial>, Vec3, Vec3)> =
                if specialty || role == Role::Shop {
                    let mut v = vec![(&wood, Vec3::new(0., 0.85, 0.), Vec3::new(2.4, 0.1, 0.9))];
                    for lx in [-1.05, 1.05] {
                        for lz in [-0.35, 0.35] {
                            v.push((&wood, Vec3::new(lx, 0.4, lz), Vec3::new(0.08, 0.8, 0.08)));
                        }
                    }
                    for (k, goods) in produce.iter().enumerate().filter(|_| !specialty) {
                        let cx = (k as f32 - 1.) * 0.78;
                        v.push((
                            &crate_wood,
                            Vec3::new(cx, 1.05, 0.),
                            Vec3::new(0.7, 0.3, 0.6),
                        ));
                        v.push((goods, Vec3::new(cx, 1.24, 0.), Vec3::new(0.62, 0.12, 0.52)));
                    }
                    // A chalk board on the street side.
                    v.push((&board, Vec3::new(1.7, 0.55, 0.5), Vec3::new(0.7, 1.1, 0.06)));
                    v.push((
                        &chalk,
                        Vec3::new(1.7, 0.72, 0.54),
                        Vec3::new(0.5, 0.08, 0.02),
                    ));
                    v.push((
                        &chalk,
                        Vec3::new(1.7, 0.5, 0.54),
                        Vec3::new(0.42, 0.08, 0.02),
                    ));
                    v
                } else {
                    let mut v = vec![];
                    for hx in [-0.9, 0.9] {
                        v.push((&wood, Vec3::new(hx, 0.38, 0.), Vec3::new(0.12, 0.76, 0.7)));
                    }
                    v.push((&fresh, Vec3::new(0., 0.82, 0.), Vec3::new(2.8, 0.1, 0.36)));
                    for (k, y) in [0.12, 0.36, 0.6].into_iter().enumerate() {
                        v.push((
                            &fresh,
                            Vec3::new(0.15 * k as f32, y, 1.0),
                            Vec3::new(2.4, 0.22, 0.8 - 0.2 * k as f32),
                        ));
                    }
                    v
                };
            let mut display = |path: &'static str, sign, x, y, scale| {
                commands.spawn((
                    SceneRoot(server.load(path)),
                    base.mul_transform(
                        Transform::from_xyz(x, y, 0.).with_scale(Vec3::splat(scale)),
                    ),
                    sign,
                    Visibility::Hidden,
                ));
            };
            match room.key.as_str() {
                "bay-bakery" => {
                    if let Some(counter) = d.objects.iter().position(|o| o.room == j) {
                        let stock = Sign::BakeryStock { room: j, counter };
                        display(
                            "models/tango/food/meal_loaf.glb#Scene0",
                            stock,
                            -0.63,
                            0.91,
                            2.8,
                        );
                        display(
                            "models/tango/food/meal_bake.glb#Scene0",
                            stock,
                            0.54,
                            0.91,
                            2.6,
                        );
                    }
                }
                "bay-market" => {
                    display(
                        "models/tango/food/coarse_salt.glb#Scene0",
                        Sign::SaltDisplay(j),
                        1.38,
                        0.91,
                        2.5,
                    );
                    if let Some(shelf) = d.containers.iter().position(|c| c.key == "bay-pantry") {
                        for (key, path, x) in [
                            ("rye-flour", "models/tango/food/rye_flour.glb#Scene0", -0.78),
                            ("tool-oil", "models/tango/goods/tool_oil.glb#Scene0", 0.05),
                            (
                                "smoked-fish",
                                "models/tango/food/smoked_fish.glb#Scene0",
                                0.68,
                            ),
                        ] {
                            if let Some(item) = d.item_id(key) {
                                display(
                                    path,
                                    Sign::MarketStock {
                                        room: j,
                                        shelf,
                                        item,
                                    },
                                    x,
                                    0.91,
                                    2.2,
                                );
                            }
                        }
                    }
                }
                "bay-forge" => {
                    display(
                        "models/tango/workshop/bench_vise.glb#Scene0",
                        Sign::Open(j),
                        -0.48,
                        0.91,
                        1.6,
                    );
                    if let Some(resource) =
                        d.resources.iter().position(|r| r.key == "reclaimed-steel")
                    {
                        commands.spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(batten.clone()),
                            base.mul_transform(
                                Transform::from_xyz(0.64, 0.99, 0.)
                                    .with_scale(Vec3::new(0.78, 0.16, 0.48)),
                            ),
                            Sign::ForgeSteel { room: j, resource },
                            Visibility::Hidden,
                        ));
                    }
                }
                _ => {}
            }
            commands
                .spawn((Sign::Open(j), base, Visibility::Hidden))
                .with_children(|set| {
                    for (material, at, size) in parts {
                        set.spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(material.clone()),
                            Transform::from_translation(at).with_scale(size),
                        ));
                    }
                });
        }
    }
}

pub fn show(
    feed: Res<Feed>,
    time: Option<Res<Time>>,
    mut signs: Query<(&Sign, &mut Visibility), Without<Flag>>,
    mut flags: Query<(&Flag, &mut Transform, &mut Visibility), Without<Sign>>,
) {
    let open = open(&feed.data, &feed.view);
    let is_open = |j: usize| open.get(j).copied().unwrap_or(false);
    let shown = |on: bool| {
        if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    let serving_salt = feed.view.salt_counter.and_then(|counter| {
        feed.view
            .salt_server(&feed.data, counter)
            .map(|_| counter.room)
    });
    for (sign, mut vis) in &mut signs {
        let on = match *sign {
            Sign::Shutter(j) => !is_open(j),
            Sign::Open(j) => is_open(j),
            Sign::BakeryStock { room, counter } => is_open(room) && feed.view.stock[counter] > 0,
            Sign::MarketStock { room, shelf, item } => {
                is_open(room)
                    && feed
                        .view
                        .stores
                        .iter()
                        .any(|&(c, k, n)| c == shelf && k == item && n > 0)
            }
            Sign::SaltDisplay(room) => serving_salt == Some(room),
            Sign::ForgeSteel { room, resource } => {
                is_open(room)
                    && feed.view.resources[resource].stored
                        > feed.data.resources[resource].daily_use
            }
        };
        vis.set_if_neq(shown(on));
    }
    let secs = time.map_or(0., |t| t.elapsed_secs());
    let wind = 0.08 + (feed.view.weather.wind_kmh as f32 / 60.).min(0.3);
    for (flag, mut tr, mut vis) in &mut flags {
        let on = is_open(flag.room);
        vis.set_if_neq(shown(on));
        if !on {
            continue;
        }
        let sway = Quat::from_rotation_y(wind * (secs * 1.7 + flag.phase).sin());
        let rotation = flag.base * sway;
        // Hang the cloth off the pole by its near edge.
        tr.translation = flag.pivot + rotation * Vec3::X * (FLAG.x / 2. + 0.07);
        tr.rotation = rotation;
    }
}

/// Over one ordinary day, the island's shops and workshops are seen both
/// open and shut, and more of them are open in the late morning than at
/// three in the morning.
#[test]
fn trades_open_by_day_and_shut_by_night() {
    use crate::bridge::Frame;
    use sim_core::{Sim, VILLAGE};
    let mut sim = Sim::new(42, VILLAGE);
    let day = 2 * 1440;
    let mut seen_open = HashSet::new();
    let mut seen_shut = HashSet::new();
    let (mut night, mut morning) = (0, 0);
    for half_hour in 0..48 {
        let minute = day + half_hour * 30;
        sim.advance(minute);
        let frame = Frame::read(&sim, 0);
        let d = &sim.state().data;
        let open = open(d, &frame);
        for j in 0..d.rooms.len() {
            if !trade(Role::of(d, j)) {
                continue;
            }
            if open[j] {
                seen_open.insert(j);
            } else {
                seen_shut.insert(j);
            }
        }
        let count = open.iter().filter(|&&o| o).count();
        match half_hour {
            6 => night = count,
            22 => morning = count,
            _ => {}
        }
    }
    let both = seen_open.intersection(&seen_shut).count();
    assert!(
        both >= 3,
        "only {both} trades both opened and shut over the day"
    );
    assert!(
        morning > night,
        "{morning} trades open at 11:00, {night} at 03:00"
    );
}
