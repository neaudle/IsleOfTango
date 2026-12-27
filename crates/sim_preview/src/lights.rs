//! Lit windows: a room's panes glow after dusk while someone is inside it.
//! Occupancy comes from the kernel's poses and the hour from the clock, so
//! an observer can read from outside which houses are awake.
use crate::{
    bridge::*,
    interior::Wall,
    room_cutaway::COVERED_SHOP,
    scene::{Part, center, facing, solar_elevation},
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::Act;

#[derive(Component, Clone, Copy)]
pub enum Glow {
    Occupied(usize),
    /// A public step lit after dark. A grid-fed room's step needs its feeder.
    PublicEntry(Option<usize>),
    GeneratorPilot,
    FeederOut(usize),
    FridgePilot(bool),
}

#[derive(Component)]
pub struct WindowLight;

#[derive(Component)]
pub(crate) struct PaneColors {
    normal: Handle<StandardMaterial>,
    reduced: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(crate) struct FullIntensity(f32);

const INWARD_LUMENS: f32 = 90_000.;

/// 1 for a yard wide enough to lean a corner lamp inward, 0 for a strip so
/// narrow that the lamp should hang straight down.
fn base_sign(extent: f32) -> f32 {
    if extent > 3. { 1. } else { 0. }
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    walls: Query<(Entity, &Wall, &Part, &Transform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let cube = meshes.add(Cuboid::default());
    let lamp = materials.add(StandardMaterial {
        base_color: crate::style::raw(crate::style::LAMP),
        unlit: true,
        ..default()
    });
    let dim_lamp = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.30, 0.12),
        unlit: true,
        ..default()
    });
    let mut shop_windows = Vec::new();
    // A pane inherits the visibility of its wall, including in cutaways.
    for (entity, wall, part, wall_pose) in &walls {
        let room = &d.rooms[part.room];
        let shop = room.key == COVERED_SHOP;
        let ground = room.z == 0.;
        let occupied = Glow::Occupied(part.room);
        let mut fixture = |glow, at: Vec3, size: Vec3| {
            let separate = shop && at.z > 1.;
            let pose = Transform::from_translation(at).with_scale(size);
            let mut fixture = commands.spawn((
                glow,
                Mesh3d(cube.clone()),
                MeshMaterial3d(lamp.clone()),
                PaneColors {
                    normal: lamp.clone(),
                    reduced: dim_lamp.clone(),
                },
                if separate {
                    wall_pose.mul_transform(pose)
                } else {
                    pose
                },
                Visibility::Hidden,
                NotShadowCaster,
            ));
            if !separate {
                fixture.insert(ChildOf(entity));
            }
        };
        // A door that opens to the outside, not into another room of the house.
        let outward = d
            .rooms
            .get(room.parent)
            .is_none_or(|parent| parent.building != room.building);
        let canopy = wall.canopy_x().filter(|_| ground && outward);
        // A public step remains findable even when the room itself is dark,
        // as long as its feeder (if any) is live; an outage darkens it too.
        let porch = if room.private || d.people.iter().any(|p| p.home == part.room) {
            occupied
        } else {
            Glow::PublicEntry(sim_core::power::dependent_room(&room.key).then_some(part.room))
        };
        let stoop = wall
            .door_x()
            .filter(|_| ground && canopy.is_none() && !wall.is_partition() && outward);
        if let Some(x) = canopy {
            fixture(porch, Vec3::new(x, 3.07, 1.1), Vec3::new(0.56, 0.20, 0.46));
        } else if let Some(x) = stoop {
            fixture(occupied, Vec3::new(x, 2.55, 0.36), Vec3::new(0.22, 0.16, 0.12));
        }
        let windows = wall.windows();
        for &(x, width) in &windows {
            if wall.authored_window {
                // Two panes fit between the GLB's frame and centre mullion.
                for side in [-1., 1.] {
                    fixture(
                        occupied,
                        Vec3::new(x + side * width * 0.12, 2.06, 0.253),
                        Vec3::new(width * 0.15, 1.0, 0.004),
                    );
                }
            } else if width > 0.32 {
                fixture(
                    occupied,
                    Vec3::new(x, 2.06, 0.31),
                    Vec3::new(width - 0.32, 1.5, 0.015),
                );
                if shop {
                    fixture(
                        occupied,
                        Vec3::new(x, 2.06, -0.31),
                        Vec3::new(width - 0.32, 1.5, 0.015),
                    );
                }
            }
        }
        if !ground {
            continue;
        }
        let mut beam = |glow: Glow, at, slope, intensity, range, outer_angle| {
            let pose =
                Transform::from_translation(at).looking_to(Vec3::new(0., -1., slope), Vec3::Y);
            let mut light = commands.spawn((
                glow,
                FullIntensity(intensity),
                SpotLight {
                    color: crate::style::raw(crate::style::LAMP),
                    intensity,
                    range,
                    outer_angle,
                    inner_angle: 0.15,
                    ..default()
                },
                if shop {
                    wall_pose.mul_transform(pose)
                } else {
                    pose
                },
                Visibility::Hidden,
            ));
            if !shop {
                light.insert(ChildOf(entity));
            }
        };
        if let Some(x) = canopy {
            beam(porch, Vec3::new(x, 2.94, 1.1), 0.25, 110_000., 9., 1.05);
        } else if let Some(x) = stoop {
            // A home's door lamp: on while someone is up, so a street of
            // cottages shows who is still awake and where the doors are.
            beam(occupied, Vec3::new(x, 2.45, 0.55), 0.45, 60_000., 8., 1.1);
        }
        for &(x, width) in &windows {
            if width > 0.32 {
                // Start outside the sill and aim away from the wall.
                beam(
                    occupied,
                    Vec3::new(x, 1.31, 0.47),
                    0.9,
                    // The lit room thrown out across the yard, not a
                    // patch under the sill.
                    70_000. * (width / 3.2).max(0.4),
                    7.5,
                    1.0,
                );
            }
        }
        if shop {
            shop_windows.extend(
                windows
                    .into_iter()
                    .filter(|&(_, width)| width > 0.32)
                    .map(|(x, _)| wall_pose.transform_point(Vec3::new(x, 2.65, -0.4))),
            );
        }
    }
    // An open yard's four corner posts carry lamps: squares, yards and
    // lookouts stay readable after dark, where people actually gather.
    for (j, room) in d.rooms.iter().enumerate() {
        if !room.outdoor || room.building == "outside" || crate::interior::open_station(d, j) {
            continue;
        }
        // The Icons' two places on the hill have no posts and light themselves.
        if matches!(
            room.key.as_str(),
            crate::icon_places::LOOKOUT | crate::icon_places::STRIP | crate::icon_places::PERCH | crate::icon_places::APRON
        ) {
            continue;
        }
        let (base, turn) = (center(room), facing(d, j));
        let (w, l) = (room.width as f32, room.depth as f32);
        let h = crate::interior::wall_height(d, j);
        let inward = Vec3::new(-base_sign(w), 0., -base_sign(l));
        for (sx, sz) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
            let post = Vec3::new(sx * (w / 2. - 0.5), h, sz * (l / 2. - 0.5));
            commands.spawn((
                Glow::PublicEntry(None),
                Mesh3d(cube.clone()),
                MeshMaterial3d(lamp.clone()),
                Transform::from_translation(base + turn * (post + Vec3::Y * 0.13))
                    .with_rotation(turn)
                    .with_scale(Vec3::new(0.5, 0.26, 0.5)),
                Visibility::Hidden,
                NotShadowCaster,
            ));
            let lean = Vec3::new(-sx * inward.x.abs(), 0., -sz * inward.z.abs());
            let intensity = 2_000_000. * (h / 3.5).powi(2);
            commands.spawn((
                Glow::PublicEntry(None),
                FullIntensity(intensity),
                SpotLight {
                    color: crate::style::raw(0xffcf8a),
                    intensity,
                    range: 22.,
                    inner_angle: 0.35,
                    outer_angle: 1.15,
                    ..default()
                },
                Transform::from_translation(base + turn * (post + Vec3::Y * 0.5 + lean * 0.9))
                    .looking_to(turn * (Vec3::NEG_Y + lean * 0.7), Vec3::Y),
                Visibility::Hidden,
            ));
        }
    }
    let Some(shop) = d.rooms.iter().position(|room| room.key == COVERED_SHOP) else {
        return;
    };
    let origin = center(&d.rooms[shop]);
    let rotation = facing(d, shop);
    for service in d.objects.iter().filter(|service| service.room == shop) {
        for &[x, z] in service.tables.iter().take(service.slots.div_ceil(6)) {
            let table = origin + rotation * Vec3::new(x as f32, 0., z as f32);
            let Some(&window) = shop_windows.iter().min_by(|a, b| {
                a.distance_squared(table)
                    .total_cmp(&b.distance_squared(table))
            }) else {
                continue;
            };
            // Light the dining pocket from the nearest existing window.
            // Keep its transform and switch independent of the observer's cut.
            commands.spawn((
                Glow::Occupied(shop),
                WindowLight,
                SpotLight {
                    color: crate::style::raw(crate::style::LAMP),
                    intensity: 0.,
                    range: window.distance(table) + 4.,
                    outer_angle: 0.38,
                    inner_angle: 0.22,
                    ..default()
                },
                Transform::from_translation(window).looking_at(table, Vec3::Y),
                Visibility::Hidden,
            ));
        }
    }
}

/// The light inside a room: daylight from its windows while the sun is up
/// and its lamp while someone is awake in it after dark. Without one a room
/// had only the island's even fill, so every interior was a grey box at
/// noon and its people flat shapes.
#[derive(Component)]
pub(crate) struct RoomLamp {
    room: usize,
    lumens: f32,
    /// False until it has first been set, which happens at once.
    begun: bool,
}

const DAYLIGHT: u32 = 0xfff0dc;
/// How near the eye must be for a room's light to be worth drawing.
const LAMP_SIGHT: f32 = 160.;

pub fn hang_lamps(mut commands: Commands, feed: Res<Feed>) {
    let d = &feed.data;
    for (j, room) in d.rooms.iter().enumerate() {
        if room.outdoor || room.building == "outside" || crate::interior::open_station(d, j) {
            continue;
        }
        let (width, depth) = (room.width as f32, room.depth as f32);
        let height = crate::interior::wall_height(d, j);
        let turn = facing(d, j);
        // A long room has a row of them, each over its own stretch of floor.
        let (across, along) = ((width / 7.).ceil().max(1.), (depth / 7.).ceil().max(1.));
        let cell = (width / across).max(depth / along);
        for (i, k) in (0..across as usize).flat_map(|i| (0..along as usize).map(move |k| (i, k))) {
            let at = Vec3::new(
                width * ((i as f32 + 0.5) / across - 0.5),
                height - 0.8,
                depth * ((k as f32 + 0.5) / along - 0.5),
            );
            commands.spawn((
                RoomLamp {
                    room: j,
                    lumens: 70_000. * (cell / 4.5).clamp(0.7, 1.6).powi(2) * (height / 2.8).powi(2),
                    begun: false,
                },
                PointLight {
                    color: crate::style::raw(DAYLIGHT),
                    intensity: 0.,
                    // It dies away about where the walls are.
                    range: (cell * 0.75 + 1.2).max(height + 0.5),
                    radius: 0.25,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_translation(center(room) + turn * at),
                Visibility::Hidden,
            ));
        }
    }
}

pub(crate) fn light_rooms(
    feed: Res<Feed>,
    view: Res<crate::View>,
    time: Option<Res<Time>>,
    eye: Query<&GlobalTransform, With<crate::scene::MainCam>>,
    mut lamps: Query<(&mut RoomLamp, &mut PointLight, &mut Visibility, &Transform)>,
) {
    let f = &feed.view;
    let elevation = solar_elevation(f.minute);
    let day = if view.atmosphere {
        let t = (elevation / 0.2).clamp(0., 1.);
        t * t * (3. - 2. * t) * if f.weather.fog { 0.6 } else { 1. }
    } else {
        1.
    };
    let mut awake = vec![false; feed.data.rooms.len()];
    for a in &f.poses {
        if a.act != Act::Travel && a.act != Act::Sleep {
            awake[a.room] = true;
        }
    }
    let eye = eye.iter().next().map(GlobalTransform::translation);
    let step = time.as_ref().map_or(1., |time| time.delta_secs().min(0.1) / 0.45);
    for (mut lamp, mut light, mut vis, at) in &mut lamps {
        let j = lamp.room;
        let service = if f.breaker_dark.get(j).copied().unwrap_or(false) {
            // The house's own breaker is off (`cords.rs`).
            sim_core::power::Service::Unavailable
        } else if f.home_circuit.get(j).copied().unwrap_or(false) {
            f.reach_power.home_service()
        } else {
            f.reach_power.room_service(&feed.data.rooms[j].key)
        };
        let lit = match service {
            _ if !awake[j] => 0.,
            sim_core::power::Service::Unavailable => 0.,
            sim_core::power::Service::Reduced => 0.3,
            _ => 1.,
        };
        // The lamp matters less the more daylight there is.
        let lamp_share = lit * (1. - 0.7 * day);
        let window_share = 0.62 * day;
        let near = eye.is_none_or(|eye| eye.distance_squared(at.translation) < LAMP_SIGHT * LAMP_SIGHT);
        let target = if near { lamp.lumens * (lamp_share + window_share) } else { 0. };
        if lamp.begun {
            light.intensity += (target - light.intensity).clamp(-lamp.lumens * step, lamp.lumens * step);
        } else {
            light.intensity = target;
            lamp.begun = true;
        }
        if lamp_share + window_share > 0. {
            let warm = lamp_share / (lamp_share + window_share);
            light.color = crate::style::raw(DAYLIGHT).mix(&crate::style::raw(crate::style::LAMP), warm);
        }
        vis.set_if_neq(if light.intensity > 0. { Visibility::Inherited } else { Visibility::Hidden });
    }
}

pub(crate) fn shine(
    feed: Res<Feed>,
    view: Res<crate::View>,
    time: Option<Res<Time>>,
    mut panes: Query<(
        &Glow,
        &mut Visibility,
        Option<&mut SpotLight>,
        Has<WindowLight>,
        Option<&FullIntensity>,
        Option<(&PaneColors, &mut MeshMaterial3d<StandardMaterial>)>,
    )>,
) {
    let f = &feed.view;
    let dark = view.atmosphere && (solar_elevation(f.minute) < 0.14 || f.weather.fog);
    let mut awake = vec![false; feed.data.rooms.len()];
    if dark {
        for a in &f.poses {
            if a.act != Act::Travel && a.act != Act::Sleep {
                awake[a.room] = true;
            }
        }
    }
    let step = time
        .as_ref()
        .map_or(1., |time| time.delta_secs().min(0.1) / 0.45);
    for (glow, mut vis, light, inward, full, pane) in &mut panes {
        // A Reach home's lamps share the Workshop feeder with its fridge.
        let service = |j: usize| {
            if f.breaker_dark.get(j).copied().unwrap_or(false) {
                sim_core::power::Service::Unavailable
            } else if f.home_circuit.get(j).copied().unwrap_or(false) {
                f.reach_power.home_service()
            } else {
                f.reach_power.room_service(&feed.data.rooms[j].key)
            }
        };
        let dim = match *glow {
            Glow::Occupied(room) | Glow::PublicEntry(Some(room)) => {
                service(room) == sim_core::power::Service::Reduced
            }
            _ => false,
        };
        let brightness = if dim { 0.25 } else { 1. };
        if let Some((colors, mut material)) = pane {
            let target = if dim { &colors.reduced } else { &colors.normal };
            if &material.0 != target {
                material.0 = target.clone();
            }
        }
        let on = match glow {
            Glow::Occupied(j) => awake[*j] && service(*j) != sim_core::power::Service::Unavailable,
            Glow::GeneratorPilot => f.reach_power.generator_running(f.charging_docks),
            Glow::FeederOut(room) => crate::power::room_state(&feed, *room, false)
                .is_some_and(|state| state.interrupted()),
            Glow::FridgePilot(cafe) => f.reach_power.cold_store(*cafe).0 != "unpowered",
            Glow::PublicEntry(room) => {
                dark && room.is_none_or(|j| f.reach_power.room_powered(&feed.data.rooms[j].key))
            }
        };
        let mut visible = on;
        if let Some(mut light) = light {
            if inward {
                let target = if on { INWARD_LUMENS * brightness } else { 0. };
                light.intensity +=
                    (target - light.intensity).clamp(-INWARD_LUMENS * step, INWARD_LUMENS * step);
                visible = light.intensity > 0.;
            } else if let Some(full) = full {
                light.intensity = full.0 * brightness;
            }
        }
        vis.set_if_neq(if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// A hand lamp for whoever is out of doors after dark. The unlit island is
/// dark now, so someone walking home between two street lamps would vanish;
/// instead each carries a small warm pool with them, and from far off a
/// lane shows its walkers as lights going along it.
#[derive(Component)]
pub(crate) struct HandLamp(usize);

const HAND_LAMP_LUMENS: f32 = 34_000.;

pub(crate) fn carry_lamps(
    mut commands: Commands,
    feed: Res<Feed>,
    view: Res<crate::View>,
    hands: Query<(&crate::household_goods::LeftHouseholdGrip, &GlobalTransform)>,
    figures: Query<(&crate::scene::Figure, &InheritedVisibility)>,
    mut lamps: Query<(&HandLamp, &mut Transform, &mut Visibility, &mut PointLight)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    lit: Res<crate::evening::Lit>,
    mut made: Local<Vec<bool>>,
) {
    let f = &feed.view;
    let d = &feed.data;
    let dark = view.atmosphere && !view.atlas && solar_elevation(f.minute) < 0.02;
    made.resize(d.people.len(), false);
    let mut shown = vec![true; d.people.len()];
    for (&crate::scene::Figure(i), seen) in &figures {
        if let Some(shown) = shown.get_mut(i) {
            *shown = seen.get();
        }
    }
    let mut at = vec![None; d.people.len()];
    for (hand, pose) in &hands {
        if let Some(slot) = at.get_mut(hand.0) {
            *slot = Some(pose.translation());
        }
    }
    // Under the pitch lamps or a string of bulbs, or with a lantern stood
    // on the sand, nobody carries one (`evening.rs`).
    let out = |i: usize| {
        dark && shown[i]
            && !at[i].is_some_and(|hand: Vec3| lit.spares(i, hand))
            && f.poses.get(i).is_some_and(|pose| {
                pose.act != Act::Sleep
                    && !pose.springs_soak
                    && pose.voyage.is_none()
                    && (pose.act == Act::Travel || d.rooms.get(pose.room).is_some_and(|r| r.outdoor))
            })
    };
    let mut parts = None;
    for i in 0..d.people.len() {
        if made[i] || !out(i) || at[i].is_none() {
            continue;
        }
        made[i] = true;
        let (cube, glass, cap) = parts.get_or_insert_with(|| {
            (
                meshes.add(Cuboid::default()),
                materials.add(StandardMaterial {
                    base_color: crate::style::raw(0xffe2a0),
                    unlit: true,
                    ..default()
                }),
                materials.add(crate::style::raw(0x2b2f35)),
            )
        });
        commands
            .spawn((
                HandLamp(i),
                PointLight {
                    color: crate::style::raw(crate::style::LAMP),
                    intensity: 0.,
                    range: 7.5,
                    radius: 0.05,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|lamp| {
                for (material, y, size) in [
                    (glass.clone(), 0., Vec3::new(0.085, 0.12, 0.085)),
                    (cap.clone(), 0.075, Vec3::new(0.11, 0.03, 0.11)),
                    (cap.clone(), -0.07, Vec3::new(0.10, 0.02, 0.10)),
                    (cap.clone(), 0.14, Vec3::new(0.015, 0.10, 0.015)),
                ] {
                    lamp.spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(material),
                        Transform::from_xyz(0., y, 0.).with_scale(size),
                        NotShadowCaster,
                    ));
                }
            });
    }
    for (&HandLamp(i), mut pose, mut vis, mut light) in &mut lamps {
        let on = out(i);
        if let (true, Some(hand)) = (on, at.get(i).copied().flatten()) {
            // It hangs plumb from the fist however the arm swings, until
            // its owner goes over and lets go of it (`dropped`).
            let hung = hand - Vec3::Y * 0.2;
            let (at, turn) = crate::dropped::lamp(&feed, i, hung).unwrap_or((hung, Quat::IDENTITY));
            pose.translation = at;
            pose.rotation = turn;
        }
        let target = if on { HAND_LAMP_LUMENS } else { 0. };
        if light.intensity != target {
            light.intensity = target;
        }
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}
