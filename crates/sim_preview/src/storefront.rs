//! Open and shut from the street. A shop or workshop is open while one of its
//! residents is at work inside the building (the kernel's `Work` or `Assist`
//! pose). Open, its window shutters fold away, an "open" flag flies from a pole
//! by the porch and its stall or sawhorses stand out front. Shut, the shutters
//! cover every window, the flag comes down and the street front is bare.
//! Staffed retail, Bay specialty shops and the Reach café use kernel service state.
//! Staffed counters that run out keep their empty stall and partly open shutters.
use crate::{bridge::*, exterior::Role, interior::Wall, scene::Part};
use bevy::{light::NotShadowCaster, prelude::*};
use bevy_egui::{EguiContexts, egui};
use sim_core::{Act, Availability, Content, ServiceReason};
use std::collections::HashSet;

#[derive(Component)]
pub struct StorefrontLabel(usize);

#[derive(Component, Clone, Copy)]
pub enum Sign {
    Shutter {
        room: usize,
        closed: Transform,
        side: f32,
    },
    ShutterBar(usize),
    Stall(usize),
    /// Stands out front while somebody does.
    Open(usize),
    CounterStock {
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

/// One third of a cloth tied to a pole, out while the room is open: the
/// "open" flag at the front, and at a workshop the canvas drop sheet hung
/// to air on a post in its back yard. The three panels stream downwind in
/// the kernel's wind (the way the smoke, sea and beach rye already show),
/// flapping harder as it rises; in calm air, or with a building wall close
/// upwind, the cloth hangs limp by the pole. Front and back of one building
/// rarely get the same wind, so a workshop usually shows both at once.
#[derive(Component)]
pub struct Flag {
    room: usize,
    /// Top of the hoist, where the cloth is tied to the pole.
    pivot: Vec3,
    phase: f32,
    /// Which panel, counted out from the pole.
    panel: usize,
    /// Length out from the pole and height of the whole cloth, metres.
    size: Vec2,
    /// Shelter from each wind sector, as `wind_grass::building_shelter`.
    shelter: u32,
}

const POLE: f32 = 7.;
const FLAG: Vec2 = Vec2::new(2.6, 1.6);
/// The yard post and the canvas sheet aired from it.
const POST: f32 = 4.2;
const SHEET: Vec2 = Vec2::new(2.1, 1.3);
const PANELS: usize = 3;

/// How much of the open-ground wind reaches a flag at each shelter level:
/// a wall within five metres upwind leaves it hanging.
const EXPOSURE: [f32; 4] = [1., 0.6, 0.2, 0.];

/// How far the cloth stands out, 0 limp to 1 straight out: the beach rye's
/// wind strength, cut by shelter from the wind's sector.
pub(crate) fn lift(wind_kmh: f32, shelter: u32, sector: usize) -> f32 {
    crate::wind_grass::strength(wind_kmh)
        * EXPOSURE[crate::wind_grass::shelter_level(shelter, sector) as usize]
}

/// The three panels' poses for a cloth of `size` tied at `pivot`, with the
/// wind blowing toward `down` (ground plane, x east, z south) and standing it
/// out by `lift`. A pure function of the clock, so nothing is kept per frame.
pub(crate) fn panels(
    pivot: Vec3,
    size: Vec2,
    down: Vec2,
    lift: f32,
    secs: f32,
    phase: f32,
) -> [Transform; PANELS] {
    let yaw = Quat::from_rotation_y((-down.y).atan2(down.x));
    let slack = 1. - lift;
    // Limp cloth bunches into a narrow hank; full wind spreads it.
    let h = 0.45 + (size.y - 0.45) * lift;
    let length = size.x / PANELS as f32;
    let hang = slack * 1.45;
    // The hanging hank sits beside the pole rather than through it.
    let mut hinge = pivot + yaw * Vec3::X * (0.09 + h * hang.sin());
    let rate = 1.4 + 7. * lift;
    std::array::from_fn(|k| {
        let out = (k + 1) as f32 / PANELS as f32;
        let wave = (secs * rate + phase - k as f32 * 1.3).sin();
        // Further out the cloth droops more when slack and ripples more in a blow.
        let droop = hang + slack * 0.09 * k as f32 + lift * 0.05 * wave;
        let ripple = wave * (0.04 + 0.34 * lift) * out;
        let turn = yaw * Quat::from_rotation_z(-droop) * Quat::from_rotation_y(ripple);
        let pose = Transform::from_translation(hinge + turn * Vec3::new(length / 2., -h / 2., 0.))
            .with_rotation(turn)
            .with_scale(Vec3::new(length + 0.03, h, 0.05));
        hinge += turn * Vec3::X * length;
        pose
    })
}

/// Where the open flag's pole stands in the front wall's frame (along the
/// wall, out from it): just past the porch, away from the signboard.
fn pole_spot(wall: &Wall, room: &sim_core::Room) -> Option<Vec2> {
    let door = wall.canopy_x()?;
    let (porch_width, porch_depth) = wall.role().porch(room);
    let half = wall.length() / 2. - 0.6;
    let x = [-1., 1.]
        .map(|s| door + s * (porch_width / 2. + 0.6))
        .into_iter()
        .find(|x| x.abs() < half)
        .unwrap_or(door - porch_width / 2. + 0.6);
    Some(Vec2::new(x, porch_depth * 0.5))
}

/// Where a workshop's yard post stands in the front wall's frame: behind the
/// back wall, near the corner on the far side from the flag.
fn yard_spot(room: &sim_core::Room, pole_x: f32) -> Vec2 {
    let x = (room.width as f32 / 2. - 3.).max(0.) * if pole_x > 0. { -1. } else { 1. };
    Vec2::new(x, -(room.depth as f32) - 2.5)
}

fn trade(role: Role) -> bool {
    matches!(role, Role::Shop | Role::Workshop)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Front {
    Shut,
    Open,
    SoldOut,
}

fn fronts(d: &Content, frame: &Frame) -> Vec<Front> {
    use Front::*;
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
        .map(|(j, r)| {
            if trade(Role::of(d, j)) && busy.contains(r.building.as_str()) {
                Open
            } else {
                Shut
            }
        })
        .collect();
    for &(room, serving) in &frame.specialty_shops {
        open[room] = if serving { Open } else { Shut };
    }
    for &(room, status) in &frame.service_availability {
        match d.rooms[room].key.as_str() {
            "bay-bakery" | "reach-cafe" | "reach-co-op-shop" if open[room] == Open => {
                open[room] = match status {
                    Availability::Unavailable(ServiceReason::NoStock) => SoldOut,
                    Availability::Unavailable(
                        ServiceReason::NoStaff
                        | ServiceReason::StaffIll { .. }
                        | ServiceReason::Gale,
                    ) => Shut,
                    _ => Open,
                };
            }
            sim_core::table_game::VENUE => {
                open[room] = if matches!(
                    status,
                    Availability::Available | Availability::Unavailable(ServiceReason::NoSeats)
                ) {
                    Open
                } else {
                    Shut
                };
            }
            _ => {}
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
    // Undyed sailcloth, the island's canvas.
    let canvas = paint(0xd6cfbb);
    let wood = paint(0x8a6a48);
    let fresh = paint(0xc9a067);
    let crate_wood = paint(0x9c7a52);
    let meals = paint(0xd99a2b);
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
                let closed = Transform::from_xyz(x + side * (width + 0.12) / 4., 2.06, 0.36)
                    .with_scale(Vec3::new((width + 0.12) / 2. - 0.03, 1.9, 0.06));
                commands.spawn((
                    Sign::Shutter {
                        room: j,
                        closed,
                        side,
                    },
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(leaf.clone()),
                    closed,
                    Visibility::Hidden,
                    ChildOf(entity),
                ));
            }
            // A dark rail across both leaves, read as the bar that locks them.
            commands.spawn((
                Sign::ShutterBar(j),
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
        let (_, porch_depth) = role.porch(room);
        let half = wall.length() / 2. - 0.6;
        let at = |x: f32, z: f32| wall_pose.mul_transform(Transform::from_xyz(x, 0., z));
        let Some(spot) = pole_spot(wall, room) else {
            continue;
        };
        let pole_x = spot.x;
        let foot = at(spot.x, spot.y);
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(pole.clone()),
            foot.mul_transform(
                Transform::from_xyz(0., POLE / 2., 0.).with_scale(Vec3::new(0.14, POLE, 0.14)),
            ),
        ));
        commands.spawn((
            StorefrontLabel(j),
            foot.mul_transform(Transform::from_xyz(0., POLE + 0.25, 0.)),
        ));
        let cloth = if role == Role::Shop {
            &shop_flag
        } else {
            &work_flag
        };
        let mut tie = |foot: Transform,
                       height: f32,
                       size: Vec2,
                       cloth: &Handle<StandardMaterial>,
                       phase: f32| {
            let shelter = crate::wind_grass::building_shelter(
                &feed,
                Vec2::new(foot.translation.x, foot.translation.z),
            );
            for panel in 0..PANELS {
                commands.spawn((
                    Flag {
                        room: j,
                        pivot: foot.transform_point(Vec3::Y * (height - 0.1)),
                        phase,
                        panel,
                        size,
                        shelter,
                    },
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(cloth.clone()),
                    Transform::from_scale(Vec3::ZERO),
                    Visibility::Hidden,
                    NotShadowCaster,
                ));
            }
        };
        tie(foot, POLE, FLAG, cloth, j as f32 * 1.37);
        if role == Role::Workshop {
            let spot = yard_spot(room, pole_x);
            let post = at(spot.x, spot.y);
            tie(post, POST, SHEET, &canvas, j as f32 * 1.37 + 2.1);
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(pole.clone()),
                post.mul_transform(
                    Transform::from_xyz(0., POST / 2., 0.).with_scale(Vec3::new(0.16, POST, 0.16)),
                ),
            ));
        }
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
            let counter = d.objects.iter().position(|o| o.room == j);
            let crate_positions: &[f32] = match room.key.as_str() {
                "bay-bakery" => &[-0.63, 0.54],
                "bay-market" => &[-0.78, 0.05, 0.68],
                _ if counter.is_some() => &[0.],
                _ => &[],
            };
            for &cx in crate_positions {
                let mut piece = |x, y, z, w, h, depth| {
                    commands.spawn((
                        Sign::Stall(j),
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(crate_wood.clone()),
                        base.mul_transform(
                            Transform::from_xyz(cx + x, y, z).with_scale(Vec3::new(w, h, depth)),
                        ),
                        Visibility::Hidden,
                    ));
                };
                piece(0., 0.94, 0., 0.62, 0.08, 0.64);
                for side in [-1., 1.] {
                    piece(side * 0.28, 1.08, 0., 0.06, 0.24, 0.64);
                    piece(0., 1.08, side * 0.29, 0.5, 0.24, 0.06);
                }
            }
            if let Some(counter) = counter.filter(|_| room.key != "bay-bakery") {
                commands.spawn((
                    Sign::CounterStock { room: j, counter },
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(meals.clone()),
                    base.mul_transform(
                        Transform::from_xyz(0., 1.12, 0.).with_scale(Vec3::new(0.49, 0.24, 0.49)),
                    ),
                    Visibility::Hidden,
                ));
            }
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
                    if let Some(counter) = counter {
                        let stock = Sign::CounterStock { room: j, counter };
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
                .spawn((Sign::Stall(j), base, Visibility::Hidden))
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
    mut signs: Query<(&Sign, &mut Transform, &mut Visibility), Without<Flag>>,
    mut flags: Query<(&Flag, &mut Transform, &mut Visibility), Without<Sign>>,
) {
    let fronts = fronts(&feed.data, &feed.view);
    let is_open = |j: usize| fronts[j] == Front::Open;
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
    for (sign, mut transform, mut vis) in &mut signs {
        let on = match *sign {
            Sign::Shutter { room, closed, side } => {
                let mut pose = closed;
                if fronts[room] == Front::SoldOut {
                    let half_leaf = Vec3::X * side * (closed.scale.x + 0.03) / 2.;
                    pose.rotation = Quat::from_rotation_y(side * std::f32::consts::FRAC_PI_4);
                    pose.translation += half_leaf - pose.rotation * half_leaf;
                }
                transform.set_if_neq(pose);
                !is_open(room)
            }
            Sign::ShutterBar(j) => fronts[j] == Front::Shut,
            Sign::Stall(j) => fronts[j] != Front::Shut,
            Sign::Open(j) => is_open(j),
            Sign::CounterStock { room, counter } => is_open(room) && feed.view.stock[counter] > 0,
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
    let sector = crate::smoke::sector(&feed);
    let down = crate::smoke::sector_drift(sector);
    let kmh = crate::water::wind_kmh(&feed);
    for (flag, mut tr, mut vis) in &mut flags {
        let on = is_open(flag.room);
        vis.set_if_neq(shown(on));
        if !on {
            continue;
        }
        let lift = lift(kmh, flag.shelter, sector);
        *tr = panels(flag.pivot, flag.size, down, lift, secs, flag.phase)[flag.panel];
    }
}

fn label_text(data: &Content, frame: &Frame, room: usize, front: Front) -> String {
    let building = &data.rooms[room].building;
    if front != Front::Shut {
        let worker = if frame.specialty_shops.iter().any(|&(id, _)| id == room) {
            frame
                .staffed_retail
                .iter()
                .find(|&&(id, _)| id == room)
                .map(|&(_, worker)| worker)
        } else {
            frame
                .poses
                .iter()
                .enumerate()
                .filter(|(_, pose)| {
                    let here = &data.rooms[pose.room];
                    !here.outdoor
                        && here.building == *building
                        && matches!(pose.act, Act::Work | Act::Assist)
                })
                .min_by_key(|&(_, pose)| (pose.room != room, pose.act != Act::Work))
                .map(|(worker, _)| worker)
        };
        return worker.map_or_else(
            || {
                if data.rooms[room].key == "bay-market" {
                    "Self-service".into()
                } else {
                    "Open".into()
                }
            },
            |worker| {
                let pose = &frame.poses[worker];
                let duty = pose.duty.map_or(
                    if pose.act == Act::Assist {
                        "Helping"
                    } else {
                        "Working"
                    },
                    |duty| data.duties[duty].name.as_str(),
                );
                if front == Front::SoldOut {
                    return format!(
                        "{} · {}",
                        data.people[worker].name,
                        ServiceReason::NoStock.describe(data)
                    );
                }
                format!("{} · {duty}", data.people[worker].name)
            },
        );
    }
    if data.rooms[room].key == "kitt-store" {
        if let Some(stack) = frame.store_stack.filter(|stack| stack.store == room) {
            if let Some(helper) = stack.helper {
                return format!(
                    "Counter shut · {} and {} stacking ferry salt",
                    data.people[stack.keeper].name, data.people[helper].name
                );
            }
            return format!(
                "Counter shut · {} stacking ferry salt",
                data.people[stack.keeper].name
            );
        }
        return "Counter shut".into();
    }
    let opening = if data.rooms[room].key == "bay-market" {
        Some(sim_core::BAY_MARKET_HOURS.start)
    } else {
        data.active_residents()
            .filter(|p| {
                p.machine.is_none()
                    && !data.rooms[p.job].outdoor
                    && data.rooms[p.job].building == *building
            })
            .map(|p| data.work_schedule(p.id, false))
            .filter(|&(_, minutes)| minutes > 0)
            .map(|(minute, _)| minute)
            .min()
    };
    opening.map_or_else(
        || "Shut".into(),
        |minute| format!("Shut · Usually opens {:02}:{:02}", minute / 60, minute % 60),
    )
}

pub fn labels(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    view: Res<crate::View>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::pip::MainCam>>,
    anchors: Query<(&StorefrontLabel, &GlobalTransform)>,
) -> Result {
    if view.span > 160. {
        return Ok(());
    }
    let fronts = fronts(&feed.data, &feed.view);
    let (camera, transform) = *camera;
    let ctx = contexts.ctx_mut()?;
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("storefront-labels"),
    ));
    let mut candidates: Vec<_> = anchors
        .iter()
        .filter_map(|(label, anchor)| {
            let at = anchor.translation();
            let point = camera.world_to_viewport(transform, at).ok()?;
            Some((
                label.0,
                egui::pos2(point.x, point.y),
                at.distance_squared(view.focus),
            ))
        })
        .collect();
    candidates.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
    let mut drawn: Vec<egui::Rect> = Vec::new();
    for (room, point, _) in candidates {
        let text = label_text(&feed.data, &feed.view, room, fronts[room]);
        let galley =
            painter.layout_no_wrap(text, egui::FontId::proportional(13.), egui::Color32::WHITE);
        let origin = point - egui::vec2(galley.size().x / 2., galley.size().y);
        let rect = egui::Rect::from_min_size(origin, galley.size()).expand(4.);
        if !ctx.content_rect().contains_rect(rect)
            || drawn.iter().any(|other| other.intersects(rect))
        {
            continue;
        }
        painter.rect_filled(rect, 4., egui::Color32::from_black_alpha(220));
        painter.galley(origin, galley, egui::Color32::WHITE);
        drawn.push(rect);
    }
    Ok(())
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
    let mut coop_staffed = false;
    let mut seen_shut = HashSet::new();
    let (mut night, mut morning) = (0, 0);
    for half_hour in 0..48 {
        let minute = day + half_hour * 30;
        sim.advance(minute);
        let frame = Frame::read(&sim, 0);
        let d = &sim.state().data;
        let now_fronts = fronts(d, &frame);
        let opened: Vec<bool> = now_fronts.iter().map(|&f| f != Front::Shut).collect();
        let coop = d
            .rooms
            .iter()
            .position(|r| r.key == "reach-co-op-shop")
            .unwrap();
        assert_eq!(opened[coop], sim.retail_open(coop).unwrap());
        let label = label_text(d, &frame, coop, now_fronts[coop]);
        if let Some(worker) = sim.shop_worker(coop) {
            if !coop_staffed {
                let (state, mut residents) = sim.snapshot();
                for person in d.active_residents().filter(|person| person.job == coop) {
                    let resident = &mut residents[person.id];
                    if resident.room == coop && matches!(resident.act, Act::Work | Act::Assist) {
                        resident.act = Act::Wait;
                        resident.duty = None;
                    }
                }
                let unstaffed = Sim::restore(state, residents).unwrap();
                let control = Frame::read(&unstaffed, 0);
                assert_eq!(unstaffed.retail_open(coop), Some(false));
                let control_front = fronts(&unstaffed.state().data, &control)[coop];
                assert!(control_front == Front::Shut);
                assert!(label_text(d, &control, coop, control_front).starts_with("Shut"));
            }
            coop_staffed = true;
            assert!(label.starts_with(&d.people[worker].name));
            if let Some(duty) = frame.poses[worker].duty {
                assert!(label.ends_with(&d.duties[duty].name));
            }
        } else {
            assert!(label.starts_with("Shut · Usually opens "));
        }
        if half_hour == 6 {
            assert!(!opened[coop]);
        }
        for j in 0..d.rooms.len() {
            if !trade(Role::of(d, j)) {
                continue;
            }
            if opened[j] {
                seen_open.insert(j);
            } else {
                seen_shut.insert(j);
            }
        }
        let count = opened.iter().filter(|&&o| o).count();
        match half_hour {
            6 => night = count,
            22 => morning = count,
            _ => {}
        }
    }
    assert!(
        coop_staffed,
        "the co-op never opened during an ordinary weekday"
    );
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

#[test]
fn staffed_counter_front_follows_stock_closure_and_refill() {
    let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
    let d = &sim.state().data;
    let mut frame = Frame::read(&sim, 0);
    for key in ["bay-bakery", "reach-cafe"] {
        let room = d.rooms.iter().position(|r| r.key == key).unwrap();
        frame.poses[0].room = room;
        frame.poses[0].act = Act::Work;
        frame.specialty_shops.retain(|&(id, _)| id != room);
        if key == "bay-bakery" {
            frame.specialty_shops.push((room, true));
        }
        frame.service_availability =
            vec![(room, Availability::Unavailable(ServiceReason::NoStock))];
        assert!(fronts(d, &frame)[room] == Front::SoldOut, "{key}");
        frame.service_availability = vec![(room, Availability::Available)];
        assert!(fronts(d, &frame)[room] == Front::Open, "{key}");

        frame.poses.clear();
        frame.specialty_shops.retain(|&(id, _)| id != room);
        frame.service_availability =
            vec![(room, Availability::Unavailable(ServiceReason::NoStock))];
        assert!(fronts(d, &frame)[room] == Front::Shut, "{key}");
        frame = Frame::read(&sim, 0);
    }
}

#[cfg(test)]
mod wind {
    use super::*;
    use crate::scene::{center, facing};

    /// The cloth's far top corner, where it shows the wind from afar.
    fn fly_end(pose: &Transform) -> Vec3 {
        pose.transform_point(Vec3::new(0.5, 0.5, 0.))
    }

    /// Validation routes this check by name: keep it in step with the scenario.
    #[test]
    fn workshop_flag_streams_west_in_the_east_wind_and_hangs_in_calm_or_lee() {
        let feed = Feed::at(42, 9480);
        let d = &feed.data;
        let sector = crate::smoke::sector(&feed);
        let kmh = feed.view.weather.wind_kmh as f32;
        assert_eq!(sector, 2, "the wind-workshop pair blows from the east");
        assert!(kmh >= 40., "{kmh} km/h");
        let down = crate::smoke::sector_drift(sector);
        // Every cloth's tie point on the island, placed as `build` places them.
        let mut ties: Vec<(usize, Vec3, Vec2)> = vec![];
        for j in 0..d.rooms.len() {
            let r = &d.rooms[j];
            let role = Role::of(d, j);
            if !trade(role)
                || r.z != 0.
                || r.private
                || d.people.iter().any(|p| p.home == j)
                || d.rooms
                    .get(r.parent)
                    .is_some_and(|parent| parent.building == r.building)
            {
                continue;
            }
            let Some(spot) = pole_spot(&crate::interior::walls(d, j)[0], r) else {
                continue;
            };
            let world = |s: Vec2, y: f32| {
                center(r) + facing(d, j) * Vec3::new(s.x, y, r.depth as f32 / 2. + s.y)
            };
            ties.push((j, world(spot, POLE - 0.1), FLAG));
            if role == Role::Workshop {
                ties.push((j, world(yard_spot(r, spot.x), POST - 0.1), SHEET));
            }
        }
        let level = |at: Vec3| {
            let mask = crate::wind_grass::building_shelter(&feed, Vec2::new(at.x, at.z));
            (mask, crate::wind_grass::shelter_level(mask, sector))
        };
        for &(j, at, size) in &ties {
            println!("{} cloth {size}: shelter {}", d.rooms[j].key, level(at).1);
        }
        let workshop: Vec<_> = ties
            .iter()
            .filter(|(j, ..)| d.rooms[*j].key == "reach-workshop")
            .collect();
        assert_eq!(
            workshop.len(),
            2,
            "the Reach Workshop flies a flag and airs a sheet"
        );
        // One of its cloths is out in the blow and streams west, standing out.
        let &&(_, pivot, size) = workshop
            .iter()
            .max_by(|a, b| {
                lift(kmh, level(a.1).0, sector).total_cmp(&lift(kmh, level(b.1).0, sector))
            })
            .unwrap();
        let windy = lift(kmh, level(pivot).0, sector);
        assert!(windy > 0.5, "a workshop cloth stands out: lift {windy}");
        let end = fly_end(&panels(pivot, size, down, windy, 3.2, 0.)[PANELS - 1]);
        assert!(
            end.x < pivot.x - size.x * 0.75,
            "streams west: {end} from {pivot}"
        );
        assert!(
            end.y > pivot.y - size.y * 0.8,
            "stands out, not down: {end}"
        );
        // The same cloth in still air hangs down beside its pole.
        assert_eq!(lift(0., level(pivot).0, sector), 0.);
        let limp = fly_end(&panels(pivot, size, down, 0., 3.2, 0.)[PANELS - 1]);
        assert!(
            limp.y < pivot.y - size.x * 0.7,
            "hangs: {limp} from {pivot}"
        );
        assert!(
            Vec2::new(limp.x - pivot.x, limp.z - pivot.z).length() < 1.,
            "beside the pole: {limp}"
        );
        // A cloth with a wall close upwind stays limp in the same blow.
        let lee = ties
            .iter()
            .find(|t| level(t.1).1 == 3)
            .expect("a cloth in a building's lee");
        assert_eq!(lift(kmh, level(lee.1).0, sector), 0.);
        let hung = fly_end(&panels(lee.1, lee.2, down, 0., 3.2, 0.)[PANELS - 1]);
        assert!(hung.y < lee.1.y - lee.2.x * 0.7);
    }
}
